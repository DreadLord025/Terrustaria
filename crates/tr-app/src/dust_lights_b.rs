//! The Dust `Lighting.AddLight` sources, SECOND chain (`S1-E-5`, W4-g13 —
//! the research/202 flag-a orphan closure).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:157-163`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-54`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:208-235`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the FIRST-ladder dust family
//! (`dust_lights.rs`), the projectile families (`proj_lights.rs`,
//! `proj_lights_a.rs` W4-c19, `proj_ai_lights.rs` W4-e6), the item family
//! (`entity_lights.rs::item_light`) and the NPC family (`npc_lights.rs`); the
//! tile-anchor vocabulary is shared from `entity_lights.rs` too.
//!
//! Ported here: the **52** `AddLight` arms of `Dust.UpdateDust`'s SECOND
//! chain — every site from `:1135` (the 159 glow) to `:2389` (the 272
//! cursed-flame tail), 42 + 52 = the family's 94 sites. research/202 flag-a:
//! `dust_lights.rs` deferred these to "S1-E-3's chain port" while d50's
//! `dust_physics` (`origin/task/W4-d50-dust-type-table`, `2e243a2d`) skipped
//! them ALL as "S1-E-5 (`dust_lights`)" — the circular deferral this module
//! closes. The FIRST ladder's 42 stay in `dust_lights.rs` (its 206/174
//! local-decrement retire is research/202 flag-c, recorded in research/206).
//!
//! # The collector contract (the e6/c19 `EntityLights` pattern)
//!
//! [`dust_chain_light`] is a PURE per-slot fn over the live pool's POST-move
//! record — no RNG parameter exists, so the feed cannot move any stream (the
//! `dust_lights.rs` witness rule). The C# computes each arm's colour MID-ARM
//! from the scale/position of that moment; the port's pool runs the WHOLE
//! chain (`minecart::tick` passes `tr_core::dust_physics::type_chain` as the
//! `type_arm` hook, `app/frame/world.rs::dust_phase`), so the end-of-update
//! record has already been shifted by post-AddLight writes and by the generic
//! fadeIn/burn-out/noGravity tail (`Dust.cs:2158-2206`, `:2412-2419`).
//! [`light_scale`] therefore reads [`Dust::light_scale_sample`], the
//! AddLight-time scale stamped by `type_chain` at each arm's exact C# snapshot
//! point (`Dust.cs:1135-2389`): the entry scale for the arms with no pre-light
//! write, the post-grow scale for 66/267 (+0.02), 20/21/231 (+0.005), 41
//! (+0.007), 44 (+0.0085) and 35/noGravity (+0.03), `num96` for 27/45
//! (`:1745`, before the noLight dim and the `-= 0.06` shrinks), the post-wet
//! scale for 35/gravity (`:2069`), and the arm-entry scale after the fade tail
//! (`:2209`/`:2252`/`:2282`/`:2324`/`:2359`/`:2382`) for the second-ladder arms
//! 130-133/278/219-222/226/331/272 before their own post-AddLight writes.
//! [`light_position`] is the stored position for the post-push arms (27/45
//! `:1754-1767`) and the AddLight-time `Dust::arm_light_pos` stamp for the
//! follower-tagged arms whose light precedes the follower
//! (43/219-222/226/272, `:1518-1522`, `:2316-2320`, `:2342-2346`,
//! `:2400-2409`, A05-0018; the 226 `:2352` second light stays on the
//! post-follower stored position).
//! The feed ([`feed_dust_chain_lights`]) runs in `app/frame/draw.rs`
//! immediately after `feed_dust_lights`, in `Main.dust` slot order
//! (`Dust.cs:431`), reading positions AFTER the move (d50 owns the move). It
//! emits for every slot that ran the `UpdateDust` body this tick (`d.lit`),
//! even when that body later set `active = false` (C# has no `continue` after
//! the in-body kills, `Dust.cs:2420-2468`), matching the C# `AddLight` order.
//!
//! # What stays dropped, exactly
//!
//! * **No arm here draws RNG.** The chain's `Main.rand` draws (159/164/173's
//!   velocity jitter + child spawns, 160/162, 168, 41/44, the 34/35/152 wet
//!   `Next(2)`/`Next(-10,10)`) are d50's physics column — the light itself is
//!   RNG-free in every arm, so the feed takes no draws.
//! * **`customData` is tracked by `custom_color`** (`particles.rs`'s `Dust`).
//!   The 226 `customData is Color` second light (`Dust.cs:2347-2354`) is
//!   gated on `d.custom_color`, which is set ONLY where C# writes
//!   `customData = dust.color` (`ParticleOrchestrator.cs:1175/1188/1203`,
//!   `Projectile.cs:40513`); the ported spawner
//!   `orch_dust_lightning.rs::lightning_explosion_dust` sets it alongside
//!   `d.color`. A plain coloured 226 (`StormLightningParticle.cs:107-119`,
//!   no `customData`) leaves it `None` and emits only `:2331`. The
//!   Player/NPC follower halves (43 `:1518-1522`, 267
//!   `:1675-1679`, 219-223 `:2316-2320`, 226 `:2342-2346`, 272 `:2400-2404`) are position
//!   mutations, not lights — d50's column.
//! * **The 35 wet-arm alpha kill** (`:2037-2040`, `alpha > 255 → scale = 0`):
//!   the kill and the following `-0.01` wet shrink are d50's physics writes —
//!   `type_chain` has already applied both and stamped the post-wet scale as
//!   [`Dust::light_scale_sample`], the same value `:2069`'s `num73` sees. The
//!   `alpha == 255` boundary splits on the `Next(2)` draw (d50's).
//! * **The 43 dark-kill** (`:1510-1513`) reads the PRE-ramp terms — the stamp
//!   is the pre-ramp entry scale and the collector mirrors it exactly (a dark
//!   43 emits nothing; the `active = false` write itself is d50's).
//! * **274/292 share the 15/57/58 arm but have NO AddLight branch**
//!   (`:1524-1556` covers 15/57/58 only) — dark, cited below. **134** shares
//!   the 130-133 arm with no branch (`:2207-2249`) — dark. **223** shares
//!   219-222 (`:2280-2321`) — dark.
//!
//! # The site register (all 52, in line order)
//!
//! | # | C# | type | colour (× the arm's num) | gate |
//! | - | -- | ---- | ------------------------ | ---- |
//! | 1 | `:1135` | 159 | (1, 1, 0.1), num32 = scale*1.3 cap 1 | none |
//! | 2 | `:1173` | 164 | (1, 0.1, 0.8), num34 = scale cap 1 | none |
//! | 3 | `:1211` | 173 | (0.4, 0.1, 1), num36 = scale cap 1 | none |
//! | 4 | `:1283` | 162 | (1, 0.7, 0.1), num40 = scale*1.3 cap 1 | none |
//! | 5 | `:1287` | 160 | (0.1, 1, 1), num40 | none |
//! | 6 | `:1316` | 168 | (1, 0, 0.8), num42 = scale*0.8 cap 0.55 | none |
//! | 7 | `:1474` | 244-247 | GetColor-fed (b/270+1)/2 * scale*0.9 * per-type tint * num47 | `!noLightEmittance` |
//! | 8 | `:1516` | 43 | GetColor/270 * scale*1.07 * color/255 | dark-kill else `!noLightEmittance` |
//! | 9 | `:1545` | 15 | (0.45, 0.55, 1), num54 = scale cap 1 | `!noLightEmittance` |
//! | 10 | `:1549` | 57 | (0.95, 0.95, 0.45), num54 = scale*0.8 cap 1 | `!noLightEmittance` |
//! | 11 | `:1553` | 58 | (1, 0.55, 0.75), num54 = scale*0.8 cap 1 | `!noLightEmittance` |
//! | 12 | `:1576` | 110 | (0.2, 1, 0.5), num55 = scale*0.1 cap 1 | none |
//! | 13 | `:1585` | 111 | (0.2, 0.7, 1), num56 = scale*0.125 cap 1 | none |
//! | 14 | `:1594` | 112 | (0.8, 0.2, 0.8), num57 = scale*0.1 cap 1 | none |
//! | 15 | `:1603` | 113 | (0.2, 0.3, 1.3), num58 = scale*0.1 cap 1 | none |
//! | 16 | `:1612` | 114 | (1.2, 0.5, 0.4), num59 = scale*0.1 cap 1 | none |
//! | 17 | `:1621` | 311 | torch 16 (Desert), num60 = scale*0.1 cap 1 | none |
//! | 18 | `:1630` | 312 | torch 9 (Ice), num61 = scale*0.1 cap 1 | none |
//! | 19 | `:1639` | 313 | (1, 0.8, 0.6), num62 = scale*0.25 cap 1 | none |
//! | 20 | `:1663` | 66 | color/255, num63 = (scale+0.02)*0.8 cap 1 (POST-grow) | none |
//! | 21 | `:1694` | 267 | color/255, num64 = (scale+0.02)*0.8 cap 1 | `!noLight && !noLightEmittance` (noLight lifted first) |
//! | 22 | `:1710` | 21 | (0.8, 0.3, 1), num65 = (scale+0.005)*0.4 UNCAPPED | `!noLightEmittance` (else falls to the 20 arm) |
//! | 23 | `:1715` | 231 | (1, 0.5, 0.3), num65 = (scale+0.005)*0.4 UNCAPPED | none |
//! | 24 | `:1719` | 20 | (0.3, 0.6, 1), num65 = (scale+0.005)*0.8 cap 1 | none |
//! | 25 | `:1767` | 27/45 | (0.6, 0.2, 1), num66 = post-burn scale (*0.1 if noLight) cap 1 | none |
//! | 26 | `:1781` | 55 | (1, 1, 0.6), num67 = scale*0.8 cap 1 | `!noLightEmittance` |
//! | 27 | `:1789` | 73 | (1, 0.35, 0.5), num67 = scale*0.8 cap 1 | `!noLightEmittance` |
//! | 28 | `:1797` | 74 | (0.35, 1, 0.5), num67 = scale*0.8 cap 1 | `!noLightEmittance` |
//! | 29 | `:1806` | 56 | (0.35, 0.5, 1), num67 = scale*1.2 cap 1 | `!noLightEmittance` |
//! | 30 | `:1818` | 71/72 | (0.2, 0, 0.1), num68 = scale cap 1 | none |
//! | 31 | `:1971` | 35 ng | (1, 0.3, 0.1), num69 = (scale+0.03)*0.6 cap 1, **y+1 tile** | `noGravity` |
//! | 32 | `:2001` | 67/92 | (0, 0.8, 1), num70 = scale cap 1 (*0.1 if noLight) | none |
//! | 33 | `:2014` | 185 | (0.1, 0.7, 1), num71 = scale cap 1 (*0.1 if noLight) | none |
//! | 34 | `:2025` | 107 | (0.1, 1, 0.4), num72 = scale*0.5 cap 1 | `!noLightEmittance` |
//! | 35 | `:2069` | 35 wet | (1, 0.5, 0.3), num73 = post-wet scale*0.3+0.4 cap 1 | gravity 35, wet-arm replay |
//! | 36 | `:2079` | 68 | (0.1, 0.2, 1), num74 = scale*0.3 cap 1 | none |
//! | 37 | `:2088` | 70 | (0.5, 0, 1), num75 = scale*0.3 cap 1 | none |
//! | 38 | `:2116` | 41 | (0.4, 0.9, 1), num76 = (scale+0.007)*0.7 cap 1 | none |
//! | 39 | `:2144` | 44 | (0.7, 1, 0.8), num77 = (scale+0.0085)*0.7 cap 1 | none |
//! | 40 | `:2216` | 130 | (1, 0.5, 0.4), num80 = post-ramp scale cap 1 | none |
//! | 41 | `:2220` | 131 | (0.4, 1, 0.6), num80 | none |
//! | 42 | `:2224` | 132 | (0.3, 0.5, 1), num80 | none |
//! | 43 | `:2228` | 133 | (0.9, 0.9, 0.3), num80 | none |
//! | 44 | `:2259` | 278 | color/255 * num81 (Vector2 overload), num81 = scale cap 1 | `!noLight && !noLightEmittance` |
//! | 45 | `:2291` | 219 | (1, 0.5, 0.4), num82 = scale cap 1 | `!noLight` |
//! | 46 | `:2295` | 220 | (0.4, 1, 0.6), num82 | `!noLight` |
//! | 47 | `:2299` | 221 | (0.3, 0.5, 1), num82 | `!noLight` |
//! | 48 | `:2303` | 222 | (0.9, 0.9, 0.3), num82 | `!noLight` |
//! | 49 | `:2331` | 226 | (0.2, 0.7, 1), num83 = scale cap 1 | `!noLight` |
//! | 50 | `:2352` | 226 | custom_color/255 * num114 (`customData is Color` marker) | `!noLightEmittance` + `custom_color.is_some()` |
//! | 51 | `:2376` | 331 | color/255 * num84, num84 = scale cap 1 | `!noLightEmittance` |
//! | 52 | `:2389` | 272 | (0.5, 0.2, 0.8), num85 = scale cap 1 | `!noLight` |
//!
//! The 244-247 per-type tints (`:1441-1468`): 244 (226/255, 118/255, 76/255)
//! ×0.9; 245 (131/255, 172/255, 173/255) ×1; 246 (0.8, 181/255, 72/255)
//! ×1.1; 247 (0.6, 172/255, 185/255) ×1.2. The 244-247/43 ambient sample is
//! `Lighting.GetColor(tileX, tileY)` (`Lighting.cs:216-242`) — the port's
//! [`crate::main_dust::light_color_bytes`] (the light map stores the RAW
//! engine colour; GetColor multiplies GlobalBrightness, truncates, clamps).

use glam::Vec2;
use tr_core::lighting::{LightMap, LightParams};
use tr_core::particles::{Color, DUST_SENTINEL, Dust, DustPool};
use tr_core::tile_light::torch_color;

use crate::entity_lights::{EntityLights, XAnchor, tile_x, tile_y};

/// The C# cap idiom `if (num > m) num = m;` — not `f32::min`, which resolves
/// NaN differently; the port mirrors the branch (the `dust_lights.rs` form).
#[inline]
fn cap(v: f32, m: f32) -> f32 {
    if v > m { m } else { v }
}

/// `Lighting.AddLight(int i, int j, int torchID, float lightAmount)`
/// (`Lighting.cs:145-149`): `TorchID.TorchColor(torchID)` scaled per channel.
#[inline]
fn torch_rgb(id: i32, amount: f32, p: &LightParams) -> [f32; 3] {
    let c = torch_color(id, p);
    [c[0] * amount, c[1] * amount, c[2] * amount]
}

/// The per-slot inputs the collector reads as `Main`/`Lighting` statics —
/// the d50 `DustPhysicsEnv` probe shape, narrowed to what the LIGHT column
/// needs (the physics probes stay d50's).
pub(crate) struct ChainLightEnv<'a> {
    /// `Main.player[Main.myPlayer].wet` (27/45 `:1754`).
    pub player_wet: bool,
    /// `Main.player[Main.myPlayer].velocity` (27/45 `:1756`/`:1760`).
    pub player_velocity: Vec2,
    /// `Lighting.GetColor(x, y)` as XNA bytes (244-247 `:1412`, 43 `:1480`) —
    /// the feed binds [`crate::main_dust::light_color_bytes`] over the light
    /// map + `style.brightness` (GlobalBrightness).
    pub light_color: &'a dyn Fn(i32, i32) -> (u8, u8, u8),
    /// `Collision.WetCollision` (the 35 wet-arm replay, `:2030`) — the feed
    /// binds [`crate::player::wet_collision`] (the pool's probe precedent).
    pub wet_collision: &'a dyn Fn(Vec2, f32, f32) -> bool,
}

/// The 35 gravity wet-arm's AddLight-time scale (`Dust.cs:2028-2069`). The wet
/// probe gates the whole arm: dry sets `scale = 0` (`:2032`); wet's `alpha++` /
/// `scale -= 0.01` (`:2048-2049`) has already run in `dust_physics::type_chain`
/// and the post-wet scale is stamped in [`Dust::light_scale_sample`] (before
/// the fade tail), the value the light's `num73 = scale*0.3 + 0.4` reads. The
/// alpha kill (`alpha += Next(2)`, `:2036-2037`) is d50's physics column too.
#[inline]
fn arm_35_wet_scale(d: &Dust, env: &ChainLightEnv<'_>) -> f32 {
    if !(env.wet_collision)(Vec2::new(d.position.x, d.position.y - 8.0), 4.0, 4.0) {
        return 0.0; // `:2030-2033` — dry: scale = 0
    }
    d.light_scale_sample
}
/// The scale the C# arm reads at its `AddLight` (`Dust.cs:1135-2389`), stamped
/// by `dust_physics::type_chain` into [`Dust::light_scale_sample`] at that
/// arm's exact C# snapshot point: entry scale (no pre-light write), post-grow
/// (66/267 `+0.02`, 20/21/231 `+0.005`, 41 `+0.007`, 44 `+0.0085`, 35/noGravity
/// `+0.03`), `num96` for 27/45 (`:1745`, before the noLight dim and the
/// `-= 0.06` shrinks), post-wet for 35/gravity (`:2069`) and arm-entry after
/// the fade tail (`:2209-2382`) for the second-ladder arms. The 27/45 shrink
/// inversion is gone: `num96` is carried directly.
#[inline]
fn light_scale(d: &Dust, env: &ChainLightEnv<'_>) -> f32 {
    match d.dust_type {
        // The 35 gravity wet-arm (`:2028-2069`); 35 noGravity uses the stamped
        // post-`+0.03` snapshot below.
        35 if !d.no_gravity => arm_35_wet_scale(d, env),
        // Every other arm reads the AddLight-time snapshot verbatim.
        _ => d.light_scale_sample,
    }
}

/// The position the C# arm anchors its `AddLight` at. The 27/45 player push
/// (`:1754-1761`) and the 267 follower (`:1675-1679`) run BEFORE their
/// `AddLight`, so those read the stored position; the 43/219-222/226/272 arms
/// light first and only then apply their Player/NPC follower
/// (`:1518-1522`, `:2316-2320`, `:2342-2346`, `:2400-2409`, A05-0018), so
/// they anchor on the AddLight-time stamp `Dust::arm_light_pos` (a bare test
/// record falls back to the stored position).
#[inline]
fn light_position(d: &Dust, _env: &ChainLightEnv<'_>) -> Vec2 {
    match d.dust_type {
        43 | 219..=222 | 226 | 272 => d.arm_light_pos.unwrap_or(d.position),
        _ => d.position,
    }
}

/// The `Dust.UpdateDust` SECOND-chain light contribution of one dust record
/// this tick, or `None`. Pure: no RNG, no mutation (module docs). `p` resolves
/// the animated torch colours (311 Desert / 312 Ice) exactly as the FIRST
/// ladder's torch arms do; `env` carries the ambient-light sample and the wet
/// probe. [`light_scale`] reads the AddLight-time snapshot stamped by
/// `type_chain` (the grows the C# applies before its `AddLight` are included,
/// the post-AddLight writes and the fade tail are not), and
/// [`light_position`] is the stored position (the 27/45 player push and the
/// 267 follower already ran in `type_chain`; the 43/219-222/226/272 arms
/// read the AddLight-time `Dust::arm_light_pos` stamp, A05-0018).
pub(crate) fn dust_chain_light(
    d: &Dust,
    p: &LightParams,
    env: &ChainLightEnv<'_>,
) -> Option<(i32, i32, [f32; 3])> {
    let s = light_scale(d, env);
    let rgb: [f32; 3] = match d.dust_type {
        // `:1128-1135` — 159: num32 = scale*1.3 cap 1, (1, 1, 0.1).
        159 => {
            let n = cap(s * 1.3, 1.0);
            [n, n, n * 0.1]
        }
        // `:1166-1173` — 164: num34 = scale cap 1, (1, 0.1, 0.8).
        164 => {
            let n = cap(s, 1.0);
            [n, n * 0.1, n * 0.8]
        }
        // `:1204-1211` — 173: num36 = scale cap 1, (0.4, 0.1, 1).
        173 => {
            let n = cap(s, 1.0);
            [n * 0.4, n * 0.1, n]
        }
        // `:1274-1287` — 160/162: num40 = scale*1.3 cap 1; 162 warm, 160 cyan.
        160 | 162 => {
            let n = cap(s * 1.3, 1.0);
            if d.dust_type == 162 {
                [n, n * 0.7, n * 0.1] // `:1283`
            } else {
                [n * 0.1, n, n] // `:1287`
            }
        }
        // `:1309-1316` - 168: num42 = scale*0.8 cap 0.55, (1, 0, 0.8).
        168 => {
            let n = cap(s * 0.8, 0.55);
            [n, 0.0, n * 0.8]
        }
        // `:1409-1474` — 244-247: the GetColor-fed ambient glow. num44/45/46
        // all start ((b/270)+1)/2 * scale*0.9 (PRE-ramp scale, `:1413-1419`),
        // then the per-type tint + num47 (`:1441-1468`). Gate `!noLightEmittance`.
        244..=247 => {
            if d.no_light_emittance {
                return None; // `:1472`
            }
            let (r, g, b) = (env.light_color)(
                (d.position.x / 16.0) as i32,
                (d.position.y / 16.0) as i32,
            );
            let byte = ((r as i32 + g as i32 + b as i32) / 3) as u8; // `:1413`
            let base = (byte as f32 / 270.0 + 1.0) / 2.0 * s * 0.9; // `:1413-1419`
            let (tr, tg, tb, n47) = match d.dust_type {
                244 => (226.0 / 255.0, 118.0 / 255.0, 76.0 / 255.0, 0.9),
                245 => (131.0 / 255.0, 172.0 / 255.0, 173.0 / 255.0, 1.0),
                246 => (0.8, 181.0 / 255.0, 72.0 / 255.0, 1.1),
                _ => (0.6, 172.0 / 255.0, 185.0 / 255.0, 1.2), // 247
            };
            [base * tr * n47, base * tg * n47, base * tb * n47]
        }
        // `:1477-1516` — 43: GetColor/270 * scale*1.07 * color/255 (PRE-ramp).
        // The full-dark kill (`:1510`) runs BEFORE the light's else; a dark 43
        // emits nothing (the active=false write is d50's). Gate `!noLightEmittance`.
        43 => {
            // `:1480-1483` — the ambient sample also reads the PRE-follower
            // position (it lies before `:1518-1522`, A05-0018).
            let pos = d.arm_light_pos.unwrap_or(d.position);
            let (r, g, b) = (env.light_color)(
                (pos.x / 16.0) as i32,
                (pos.y / 16.0) as i32,
            );
            // `Dust.cs:1487-1489` groups as `num78 *= dust.scale * 1.07f * num81`
            // = `(light/270) * ((scale*1.07) * color/255)`.
            let n48 = r as f32 / 270.0 * (s * 1.07 * (d.color.r as f32 / 255.0));
            let n49 = g as f32 / 270.0 * (s * 1.07 * (d.color.g as f32 / 255.0));
            let n50 = b as f32 / 270.0 * (s * 1.07 * (d.color.b as f32 / 255.0));
            if (n48 as f64) < 0.05 && (n49 as f64) < 0.05 && (n50 as f64) < 0.05 {
                return None; // `:1510-1513` — the dark kill suppresses the else light
            }
            if d.no_light_emittance {
                return None; // `:1514`
            }
            [n48, n49, n50]
        }
        // `:1524-1556` — 15/57/58 (274/292 share the arm, NO AddLight branch —
        // dark). Gate `!noLightEmittance`; num54 = scale (15) or scale*0.8, cap 1.
        15 | 57 | 58 => {
            if d.no_light_emittance {
                return None; // `:1528`
            }
            let n = cap(if d.dust_type == 15 { s } else { s * 0.8 }, 1.0);
            match d.dust_type {
                15 => [n * 0.45, n * 0.55, n], // `:1545`
                57 => [n * 0.95, n * 0.95, n * 0.45], // `:1549`
                _ => [n, n * 0.55, n * 0.75],  // 58, `:1553`
            }
        }
        // `:1569-1639` — the 110-114/311-313 light-only arms (no scale mutation).
        110 => {
            let n = cap(s * 0.1, 1.0);
            [n * 0.2, n, n * 0.5] // `:1576`
        }
        111 => {
            let n = cap(s * 0.125, 1.0);
            [n * 0.2, n * 0.7, n] // `:1585`
        }
        112 => {
            let n = cap(s * 0.1, 1.0);
            [n * 0.8, n * 0.2, n * 0.8] // `:1594`
        }
        113 => {
            let n = cap(s * 0.1, 1.0);
            [n * 0.2, n * 0.3, n * 1.3] // `:1603`
        }
        114 => {
            let n = cap(s * 0.1, 1.0);
            [n * 1.2, n * 0.5, n * 0.4] // `:1612`
        }
        311 => torch_rgb(16, cap(s * 0.1, 1.0), p), // `:1621` — Desert torch
        312 => torch_rgb(9, cap(s * 0.1, 1.0), p),  // `:1630` — Ice torch
        313 => {
            let n = cap(s * 0.25, 1.0);
            [n, n * 0.8, n * 0.6] // `:1639`
        }
        // `:1641-1663` — 66: num63 = (scale+0.02)*0.8 cap 1 (the `type != 15`
        // branch always fires for 66), × color/255. POST-grow scale.
        66 => {
            let n = cap(s * 0.8, 1.0);
            [
                n * (d.color.r as f32 / 255.0),
                n * (d.color.g as f32 / 255.0),
                n * (d.color.b as f32 / 255.0),
            ]
        }
        // `:1665-1694` — 267: num64 = (scale+0.02)*0.8 cap 1 × color/255. The
        // `noLight = false` lift (`:1688-1691`) precedes the gate, so noLight
        // never mutes it; only noLightEmittance does. POST-grow scale.
        267 => {
            if d.no_light_emittance {
                return None; // `:1692` (noLight already lifted, d50 `:603-605`)
            }
            let n = cap(s * 0.8, 1.0);
            [
                n * (d.color.r as f32 / 255.0),
                n * (d.color.g as f32 / 255.0),
                n * (d.color.b as f32 / 255.0),
            ]
        }
        // `:1697-1719` — 20/21/231: POST-grow scale (+0.005). The C# else-if is
        // `if (type==21 && !noLightEmittance)` / `else if (type==231)` / `else`:
        // a 21 WITH noLightEmittance falls to the ELSE arm (num65 = scale*0.8
        // cap 1, the 20 colour) — it does NOT go dark. 21 (no emittance) and
        // 231 use scale*0.4 UNCAPPED.
        20 | 21 | 231 => {
            if d.dust_type == 21 && !d.no_light_emittance {
                let n = s * 0.4; // `:1709` — UNCAPPED
                [n * 0.8, n * 0.3, n] // `:1710`
            } else if d.dust_type == 231 {
                let n = s * 0.4; // `:1714` — UNCAPPED
                [n, n * 0.5, n * 0.3] // `:1715`
            } else {
                // `:1717-1719` — the else arm: type 20, OR a 21 muted by
                // noLightEmittance. num65 keeps the `:1702-1706` scale*0.8 cap 1.
                let n = cap(s * 0.8, 1.0);
                [n * 0.3, n * 0.6, n]
            }
        }
        // `:1722-1767` — 27/45: num96 = the AddLight-time snapshot (pre-dim,
        // pre-shrink), ×0.1 if noLight, cap 1, (0.6, 0.2, 1). The anchor rides
        // the player push ([`light_position`]).
        27 | 45 => {
            let mut n = s; // `:1745` — num96 (stamped before the noLight dim)
            if d.no_light {
                n *= 0.1; // `:1748`
            }
            n = cap(n, 1.0); // `:1763-1766`
            [n * 0.6, n * 0.2, n]
        }
        // `:1769-1806` — 55/56/73/74: gate `!noLightEmittance`; num67 =
        // scale*0.8 cap 1 (55/73/74) or scale*1.2 cap 1 (56, the else).
        55 | 56 | 73 | 74 => {
            if d.no_light_emittance {
                return None; // `:1772`
            }
            if d.dust_type == 56 {
                let n = cap(s * 1.2, 1.0); // `:1801-1804`
                [n * 0.35, n * 0.5, n] // `:1806`
            } else {
                let n = cap(s * 0.8, 1.0);
                match d.dust_type {
                    55 => [n, n, n * 0.6],          // `:1781`
                    73 => [n, n * 0.35, n * 0.5],   // `:1789`
                    _ => [n * 0.35, n, n * 0.5],    // 74, `:1797`
                }
            }
        }
        // `:1810-1818` — 71/72: num68 = scale cap 1, (0.2, 0, 0.1).
        71 | 72 => {
            let n = cap(s, 1.0);
            [n * 0.2, 0.0, n * 0.1]
        }
        // `:1950-1971` — 35 noGravity: num99 = post-grow scale*0.6 cap 1,
        // (1, 0.3, 0.1) at **(x, y+1)** — the one y-offset anchor in the family.
        35 if d.no_gravity => {
            let n = cap(s * 0.6, 1.0);
            let pos = light_position(d, env);
            return Some((
                tile_x(pos, 0.0, XAnchor::Center),
                (pos.y / 16.0 + 1.0) as i32, // `:1971` — `(int)(Y/16f + 1f)`
                [n, n * 0.3, n * 0.1],
            ));
        }
        // `:1990-2001` — 67/92: num70 = scale cap 1, THEN ×0.1 if noLight, (0, 0.8, 1).
        67 | 92 => {
            let mut n = cap(s, 1.0); // `:1992-1996` — cap FIRST
            if d.no_light {
                n *= 0.1; // `:1997-2000` — dim AFTER the cap
            }
            [0.0, n * 0.8, n]
        }
        // `:2003-2014` — 185: num71 = scale cap 1, THEN ×0.1 if noLight, (0.1, 0.7, 1).
        185 => {
            let mut n = cap(s, 1.0); // `:2005-2009` — cap FIRST
            if d.no_light {
                n *= 0.1; // `:2010-2013` — dim AFTER the cap
            }
            [n * 0.1, n * 0.7, n]
        }
        // `:2016-2025` — 107: num72 = scale*0.5 cap 1, gate `!noLightEmittance`.
        107 => {
            if d.no_light_emittance {
                return None; // `:2023`
            }
            let n = cap(s * 0.5, 1.0);
            [n * 0.1, n, n * 0.4]
        }
        // `:2028-2069` — 35 gravity: the wet-arm replay; num73 = post-wet
        // scale*0.3 + 0.4 cap 1, (1, 0.5, 0.3). (noGravity 35 returned above.)
        35 => {
            let n = cap(s * 0.3 + 0.4, 1.0);
            [n, n * 0.5, n * 0.3]
        }
        // `:2072-2079` — 68: num74 = scale*0.3 cap 1, (0.1, 0.2, 1).
        68 => {
            let n = cap(s * 0.3, 1.0);
            [n * 0.1, n * 0.2, n]
        }
        // `:2081-2088` — 70: num75 = scale*0.3 cap 1, (0.5, 0, 1).
        70 => {
            let n = cap(s * 0.3, 1.0);
            [n * 0.5, 0.0, n]
        }
        // `:2090-2116` — 41: num76 = (scale+0.007)*0.7 cap 1, (0.4, 0.9, 1).
        41 => {
            let n = cap(s * 0.7, 1.0);
            [n * 0.4, n * 0.9, n]
        }
        // `:2118-2144` — 44: num77 = (scale+0.0085)*0.7 cap 1, (0.7, 1, 0.8).
        44 => {
            let n = cap(s * 0.7, 1.0);
            [n * 0.7, n, n * 0.8]
        }
        // `:2207-2228` — 130-133 (134 shares the arm, NO branch — dark):
        // num80 = post-ramp scale cap 1.
        130..=133 => {
            let n = cap(s, 1.0);
            match d.dust_type {
                130 => [n, n * 0.5, n * 0.4],       // `:2216`
                131 => [n * 0.4, n, n * 0.6],       // `:2220`
                132 => [n * 0.3, n * 0.5, n],       // `:2224`
                _ => [n * 0.9, n * 0.9, n * 0.3],   // 133, `:2228`
            }
        }
        // `:2250-2259` — 278: color/255 * num81 (Vector2 overload), num81 =
        // post-ramp scale cap 1. Gate `!noLight && !noLightEmittance`.
        278 => {
            if d.no_light || d.no_light_emittance {
                return None; // `:2257`
            }
            let n = cap(s, 1.0);
            [
                d.color.r as f32 / 255.0 * n,
                d.color.g as f32 / 255.0 * n,
                d.color.b as f32 / 255.0 * n,
            ]
        }
        // `:2280-2303` — 219-222 (223 shares the arm, NO branch — dark):
        // num82 = post-ramp scale cap 1. Gate `!noLight`.
        219..=222 => {
            if d.no_light {
                return None; // `:2287`
            }
            let n = cap(s, 1.0);
            match d.dust_type {
                219 => [n, n * 0.5, n * 0.4],       // `:2291`
                220 => [n * 0.4, n, n * 0.6],       // `:2295`
                221 => [n * 0.3, n * 0.5, n],       // `:2299`
                _ => [n * 0.9, n * 0.9, n * 0.3],   // 222, `:2303`
            }
        }
        // `:2322-2331` — 226: num83 = post-ramp scale cap 1, (0.2, 0.7, 1).
        // Gate `!noLight`. The second `AddLight` on the same arm
        // (`Dust.cs:2347-2354`, `:2352`, the `customData is Color` branch) is
        // emitted by [`dust_chain_extra_light`] right after this primary.
        226 => {
            if d.no_light {
                return None; // `:2329`
            }
            let n = cap(s, 1.0);
            [n * 0.2, n * 0.7, n]
        }
        // `:2357-2376` — 331: color/255 * num84, num84 = post-ramp scale cap 1.
        // Gate `!noLightEmittance`.
        331 => {
            if d.no_light_emittance {
                return None; // `:2374`
            }
            let n = cap(s, 1.0);
            [
                d.color.r as f32 / 255.0 * n,
                d.color.g as f32 / 255.0 * n,
                d.color.b as f32 / 255.0 * n,
            ]
        }
        // `:2380-2389` — 272: num85 = post-ramp scale cap 1, (0.5, 0.2, 0.8).
        // Gate `!noLight`.
        272 => {
            if d.no_light {
                return None; // `:2387`
            }
            let n = cap(s, 1.0);
            [n * 0.5, n * 0.2, n * 0.8]
        }
        _ => return None,
    };
    // Every arm anchors `(int)(position / 16f)` per axis (the Center form,
    // zero box) — except the 35 noGravity y+1, which returned above.
    let pos = light_position(d, env);
    Some((
        tile_x(pos, 0.0, XAnchor::Center),
        tile_y(pos, 0.0, XAnchor::Center),
        rgb,
    ))
}

/// The ONE extra light that follows a SECOND-chain arm's primary: the 226
/// `customData is Color` second `AddLight` (`Dust.cs:2347-2354`, `:2352`).
/// `Dust` carries the real `customData is Color` marker in `custom_color`
/// (`particles.rs`): it is set ONLY where C# writes `customData = dust.color`
/// (`ParticleOrchestrator.cs:1175/1188/1203`, `Projectile.cs:40513`), so a
/// plain coloured 226 (e.g. `StormLightningParticle.cs:107-119`, no
/// `customData`) emits the `:2331` primary only. The `:2350` gate is
/// `!noLightEmittance` ONLY — `noLight` gates the `:2331` primary, not this
/// light (`Dust.cs:2329-2333` vs `:2350`). `num114` is the same capped scale
/// snapshot as the primary arm, and the anchor is the stored position.
pub(crate) fn dust_chain_extra_light(
    d: &Dust,
    env: &ChainLightEnv<'_>,
) -> Option<(i32, i32, [f32; 3])> {
    if d.dust_type != 226 {
        return None;
    }
    // `:2347` — `customData != null && customData is Color`.
    let color = d.custom_color?;
    if d.no_light_emittance {
        return None; // `:2350`
    }
    let n = cap(light_scale(d, env), 1.0); // `:2324-2327`
    // `:2347-2352` — this Color-customData second light runs AFTER the arm's
    // Player follower (`:2342-2346`), so unlike the `:2331` primary it
    // anchors on the post-follower stored position (A05-0018).
    let pos = d.position;
    Some((
        tile_x(pos, 0.0, XAnchor::Center),
        tile_y(pos, 0.0, XAnchor::Center),
        [
            // `:2352` — `num114 * (float)(int)color3.R / 255f` (left-to-right).
            n * color.r as f32 / 255.0,
            n * color.g as f32 / 255.0,
            n * color.b as f32 / 255.0,
        ],
    ))
}

/// The SECOND-chain feed: walk the pool in `Main.dust` slot order
/// (`Dust.cs:431`) and append every active dust's contribution to the shared
/// [`EntityLights`] pair, immediately after the FIRST-ladder feed
/// (`dust_lights.rs::feed_dust_lights`). Pure over the pool — no RNG parameter
/// exists, so the feed cannot move any stream.
pub(crate) fn feed_dust_chain_lights(
    pool: &DustPool,
    p: &LightParams,
    env: &ChainLightEnv<'_>,
    lights: &mut EntityLights,
) {
    for d in &pool.slots()[..DUST_SENTINEL] {
        // Only slots that ran the `UpdateDust` body this tick emit; a body
        // that deactivated the dust mid-update still lit in C# (no `continue`).
        if !d.lit {
            continue;
        }
        if let Some((x, y, rgb)) = dust_chain_light(d, p, env) {
            lights.add(x, y, rgb);
        }
        // `:2352` — the 226 second light, in C# source order after the arm's
        // `:2331` primary.
        if let Some((x, y, rgb)) = dust_chain_extra_light(d, env) {
            lights.add(x, y, rgb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::particles::{Color, UpdateCtx};
    use tr_core::UnifiedRandom;

    fn params() -> LightParams {
        let mut p = LightParams::default();
        p.demon_torch = 1.0;
        p.disco = [255, 0, 0];
        p
    }

    fn dust(ty: i32, scale: f32, pos: Vec2) -> Dust {
        Dust {
            active: true,
            dust_type: ty,
            scale,
            // The collector tests pass the C# AddLight-time scale as `scale`;
            // the live path stamps this field in `type_chain`.
            light_scale_sample: scale,
            lit: true,
            position: pos,
            ..Default::default()
        }
    }

    /// The default probe env: bright ambient (255,255,255), dry player at
    /// rest, always-wet collision (the 35 wet-arm tests override it).
    fn with_env<R>(f: impl FnOnce(&ChainLightEnv<'_>) -> R) -> R {
        let lc = |_: i32, _: i32| (255u8, 255u8, 255u8);
        let wet = |_: Vec2, _: f32, _: f32| true;
        let env = ChainLightEnv {
            player_wet: false,
            player_velocity: Vec2::ZERO,
            light_color: &lc,
            wet_collision: &wet,
        };
        f(&env)
    }

    fn light(d: &Dust) -> Option<(i32, i32, [f32; 3])> {
        with_env(|env| dust_chain_light(d, &params(), env))
    }

    fn extra_light(d: &Dust) -> Option<(i32, i32, [f32; 3])> {
        with_env(|env| dust_chain_extra_light(d, env))
    }

    #[test]
    fn the_glowstick_trio_caps_and_colours() {
        // 159 (`:1135`): scale 1 -> num32 = 1.3 cap 1, (1, 1, 0.1).
        assert_eq!(light(&dust(159, 1.0, Vec2::ZERO)).unwrap().2, [1.0, 1.0, 0.1]);
        // 159 scale 0.5 -> 0.65, under the cap.
        let n = 0.5f32 * 1.3;
        assert_eq!(light(&dust(159, 0.5, Vec2::ZERO)).unwrap().2, [n, n, n * 0.1]);
        // 164 (`:1173`): scale 2 -> num34 cap 1, (1, 0.1, 0.8).
        assert_eq!(light(&dust(164, 2.0, Vec2::ZERO)).unwrap().2, [1.0, 0.1, 0.8]);
        // 173 (`:1211`): scale 0.5 -> num36 = 0.5, (0.2, 0.05, 0.5).
        assert_eq!(
            light(&dust(173, 0.5, Vec2::ZERO)).unwrap().2,
            [0.5 * 0.4, 0.5 * 0.1, 0.5]
        );
    }

    #[test]
    fn the_160_162_pair_splits_warm_and_cyan() {
        // num40 = scale*1.3 cap 1. Scale 1 -> 1.
        // 162 (`:1283`): (1, 0.7, 0.1).
        assert_eq!(light(&dust(162, 1.0, Vec2::ZERO)).unwrap().2, [1.0, 0.7, 0.1]);
        // 160 (`:1287`): (0.1, 1, 1).
        assert_eq!(light(&dust(160, 1.0, Vec2::ZERO)).unwrap().2, [0.1, 1.0, 1.0]);
        // The cap: scale 2 -> 2.6 -> 1.
        assert_eq!(light(&dust(160, 2.0, Vec2::ZERO)).unwrap().2, [0.1, 1.0, 1.0]);
    }

    #[test]
    fn the_168_cap_is_055_not_1() {
        // `:1309-1316`: num42 = scale*0.8 cap 0.55. Scale 1 -> 0.8 -> 0.55.
        assert_eq!(
            light(&dust(168, 1.0, Vec2::ZERO)).unwrap().2,
            [0.55, 0.0, 0.55 * 0.8]
        );
        // Scale 0.5 -> 0.4, under the cap.
        let n = 0.5f32 * 0.8;
        assert_eq!(light(&dust(168, 0.5, Vec2::ZERO)).unwrap().2, [n, 0.0, n * 0.8]);
    }

    #[test]
    fn the_244_247_ambient_tints_ride_the_cell_light() {
        // Bright ambient (255,255,255): b = 255, base = (255/270+1)/2 * scale*0.9.
        // Scale 1 -> base = (1.9444)/2 * 0.9. Per-type tint × num47.
        let base = (255.0f32 / 270.0 + 1.0) / 2.0 * 1.0 * 0.9;
        let got = light(&dust(244, 1.0, Vec2::ZERO)).unwrap().2;
        assert_eq!(
            got,
            [
                base * (226.0 / 255.0) * 0.9,
                base * (118.0 / 255.0) * 0.9,
                base * (76.0 / 255.0) * 0.9
            ]
        );
        // 247: (0.6, 172/255, 185/255) × 1.2.
        let got = light(&dust(247, 1.0, Vec2::ZERO)).unwrap().2;
        assert_eq!(
            got,
            [base * 0.6 * 1.2, base * (172.0 / 255.0) * 1.2, base * (185.0 / 255.0) * 1.2]
        );
        // 245: (131/255, 172/255, 173/255) × 1.0 (`Dust.cs:1450`).
        let got = light(&dust(245, 1.0, Vec2::ZERO)).unwrap().2;
        assert_eq!(
            got,
            [
                base * (131.0 / 255.0) * 1.0,
                base * (172.0 / 255.0) * 1.0,
                base * (173.0 / 255.0) * 1.0
            ]
        );
        // 246: (0.8, 181/255, 72/255) × 1.1 (`Dust.cs:1457`).
        let got = light(&dust(246, 1.0, Vec2::ZERO)).unwrap().2;
        assert_eq!(
            got,
            [
                base * 0.8 * 1.1,
                base * (181.0 / 255.0) * 1.1,
                base * (72.0 / 255.0) * 1.1
            ]
        );
        // The gate: noLightEmittance mutes it.
        let mut d = dust(245, 1.0, Vec2::ZERO);
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_43_dark_kill_suppresses_the_light() {
        // A white 43 in bright ambient lights; the terms are well above 0.05.
        let mut d = dust(43, 1.0, Vec2::ZERO);
        d.color = Color::new(255, 255, 255, 255);
        let n = 255.0f32 / 270.0 * 1.0 * 1.07 * 1.0;
        assert_eq!(light(&d).unwrap().2, [n, n, n]);
        // A BLACK 43 (color 0) -> all terms 0 < 0.05 -> the dark kill, no light.
        d.color = Color::new(0, 0, 0, 255);
        assert!(light(&d).is_none());
        // noLightEmittance mutes a bright 43 too.
        d.color = Color::new(255, 255, 255, 255);
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_15_57_58_arm_and_the_dark_274_292() {
        // 15 (`:1545`): num54 = scale cap 1, (0.45, 0.55, 1).
        assert_eq!(light(&dust(15, 1.0, Vec2::ZERO)).unwrap().2, [0.45, 0.55, 1.0]);
        // 57 (`:1549`): num54 = scale*0.8 cap 1. Scale 1 -> 0.8.
        let n = 0.8f32;
        assert_eq!(
            light(&dust(57, 1.0, Vec2::ZERO)).unwrap().2,
            [n * 0.95, n * 0.95, n * 0.45]
        );
        // 58 (`:1553`): (1, 0.55, 0.75) × 0.8.
        assert_eq!(
            light(&dust(58, 1.0, Vec2::ZERO)).unwrap().2,
            [n, n * 0.55, n * 0.75]
        );
        // 274/292 share the arm but have NO AddLight branch — dark.
        assert!(light(&dust(274, 1.0, Vec2::ZERO)).is_none());
        assert!(light(&dust(292, 1.0, Vec2::ZERO)).is_none());
        // The gate.
        let mut d = dust(15, 1.0, Vec2::ZERO);
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_110_114_light_only_arms() {
        // num = scale*0.1 cap 1 (111 uses 0.125). Scale 1 -> 0.1 / 0.125.
        let n = 0.1f32;
        assert_eq!(light(&dust(110, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.2, n, n * 0.5]);
        let n = 0.125f32;
        assert_eq!(light(&dust(111, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.2, n * 0.7, n]);
        let n = 0.1f32;
        assert_eq!(light(&dust(112, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.8, n * 0.2, n * 0.8]);
        assert_eq!(light(&dust(113, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.2, n * 0.3, n * 1.3]);
        assert_eq!(light(&dust(114, 1.0, Vec2::ZERO)).unwrap().2, [n * 1.2, n * 0.5, n * 0.4]);
        // The cap: scale 20 -> 2 -> 1.
        assert_eq!(light(&dust(110, 20.0, Vec2::ZERO)).unwrap().2, [0.2, 1.0, 0.5]);
    }

    #[test]
    fn the_311_312_torch_arms_and_313() {
        let p = params();
        // 311 (`:1621`): torch 16 (Desert) = [1.4, 0.85, 0.55], amount scale*0.1 cap 1.
        with_env(|env| {
            let got = dust_chain_light(&dust(311, 1.0, Vec2::ZERO), &p, env).unwrap().2;
            assert_eq!(got, [1.4 * 0.1, 0.85 * 0.1, 0.55 * 0.1]);
            // 312 (`:1630`): torch 9 (Ice) = [0.75, 0.85, 1.4].
            let got = dust_chain_light(&dust(312, 1.0, Vec2::ZERO), &p, env).unwrap().2;
            assert_eq!(got, [0.75 * 0.1, 0.85 * 0.1, 1.4 * 0.1]);
        });
        // 313 (`:1639`): num62 = scale*0.25 cap 1, (1, 0.8, 0.6). Scale 1 -> 0.25.
        let n = 0.25f32;
        assert_eq!(light(&dust(313, 1.0, Vec2::ZERO)).unwrap().2, [n, n * 0.8, n * 0.6]);
    }

    #[test]
    fn the_66_267_post_grow_colour_arms() {
        // 66 (`Dust.cs:1653-1663`): the +0.02 grow runs BEFORE AddLight, so
        // `type_chain` stamps the post-grow scale (entry 1.0 -> 1.02) as the
        // snapshot; num93 = 1.02*0.8 cap 1 × color/255. The end-of-update
        // record (1.02 - 0.01 fade tail = 1.01) is NOT what the light reads.
        let mut d = dust(66, 1.01, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.02;
        d.color = Color::new(200, 100, 50, 255);
        let n = (1.0f32 + 0.02) * 0.8;
        assert_eq!(
            light(&d).unwrap().2,
            [n * (200.0 / 255.0), n * (100.0 / 255.0), n * (50.0 / 255.0)]
        );
        // 267 (`:1682-1694`): same post-grow snapshot; noLight is LIFTED first,
        // so it does not mute.
        let mut d = dust(267, 1.01, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.02;
        d.color = Color::new(255, 255, 255, 255);
        d.no_light = true;
        let n = (1.0f32 + 0.02) * 0.8;
        assert_eq!(light(&d).unwrap().2, [n, n, n]);
        // noLightEmittance DOES mute 267.
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_20_21_231_grow_and_the_uncapped_21_231() {
        // 20/21/231 (`Dust.cs:1697-1719`): the +0.005 grow runs BEFORE
        // AddLight, so the snapshot is entry+0.005.
        // 20 (`:1717-1719`): num95 = (1.0+0.005)*0.8 cap 1, (0.3, 0.6, 1).
        let n = (1.0f32 + 0.005) * 0.8;
        let mut d = dust(20, 0.995, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.005;
        assert_eq!(light(&d).unwrap().2, [n * 0.3, n * 0.6, n]);
        // 21 (`:1707-1710`): num95 = (4.0+0.005)*0.4 UNCAPPED, (0.8, 0.3, 1).
        let s = 4.0f32 + 0.005;
        let n = s * 0.4;
        assert!(n > 1.0, "21's num95 is uncapped");
        let mut d = dust(21, 3.995, Vec2::ZERO);
        d.light_scale_sample = s;
        assert_eq!(light(&d).unwrap().2, [n * 0.8, n * 0.3, n]);
        // 231 (`:1712-1715`): num95 = snapshot*0.4 UNCAPPED, (1, 0.5, 0.3).
        let mut d = dust(231, 3.995, Vec2::ZERO);
        d.light_scale_sample = s;
        assert_eq!(light(&d).unwrap().2, [n, n * 0.5, n * 0.3]);
        // 21 WITH noLightEmittance falls to the ELSE arm (the 20 colour,
        // snapshot*0.8 cap 1) — it does NOT go dark (`:1707` vs `:1717`).
        let mut d = dust(21, 0.995, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.005;
        d.no_light_emittance = true;
        let n = (1.0f32 + 0.005) * 0.8;
        assert_eq!(light(&d).unwrap().2, [n * 0.3, n * 0.6, n]);
        // 231 is NOT gated by noLightEmittance.
        let mut d = dust(231, 1.0, Vec2::ZERO);
        d.no_light_emittance = true;
        assert!(light(&d).is_some());
    }

    #[test]
    fn the_27_45_burn_down_and_no_light_dim_and_push() {
        // 45 (`Dust.cs:1743-1767`): num96 = entry + 0.002 at `:1745`, BEFORE
        // any noLight dim/shrink; `type_chain` stamps it directly. Entry 1.0
        // -> num96 = 1.002 -> cap 1, (0.6, 0.2, 1).
        let mut d = dust(45, 1.002, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.002;
        let n = 1.0f32; // cap(1.002, 1.0)
        assert_eq!(light(&d).unwrap().2, [n * 0.6, n * 0.2, n]);
        // 27 fadeIn >= 100, snapshot 1.6: cap 1.
        let mut d = dust(27, 1.6, Vec2::ZERO);
        d.fade_in = 100.0;
        let s = 1.6f32;
        let s = if s > 1.0 { 1.0 } else { s };
        assert_eq!(light(&d).unwrap().2, [s * 0.6, s * 0.2, s]);
        // 27 fadeIn >= 100, snapshot 0.6 (under the cap).
        let mut d = dust(27, 0.6, Vec2::ZERO);
        d.fade_in = 100.0;
        let s = 0.6f32;
        assert_eq!(light(&d).unwrap().2, [s * 0.6, s * 0.2, s]);
        // noLight: C# snapshots num96 BEFORE the ×0.1 dim and the two
        // `-= 0.06f` shrinks (`Dust.cs:1745-1753`); `type_chain` stamps num96
        // directly and the collector applies ×0.1 then the cap. Entry scale
        // 1.0 -> num96 = 1.002; the end-of-update record = 1.002 - 0.06 - 0.06
        // - 0.01 (fade tail) = 0.872. The player push (`:1754-1760`) is a
        // `type_chain` write that already ran, so the collector anchors at the
        // STORED record. x = 175 sits one px below the tile boundary: a stray
        // push of the (3, 4) velocity here would land on tile 11, so the
        // pinned (10, 11) proves it does not.
        let mut d = dust(45, 0.872, Vec2::new(175.0, 176.0));
        d.no_light = true;
        d.light_scale_sample = 1.0f32 + 0.002;
        let lc = |_: i32, _: i32| (255u8, 255u8, 255u8);
        let wet = |_: Vec2, _: f32, _: f32| true;
        let env = ChainLightEnv {
            player_wet: false,
            player_velocity: Vec2::new(3.0, 4.0),
            light_color: &lc,
            wet_collision: &wet,
        };
        let got = dust_chain_light(&d, &params(), &env).unwrap();
        // num96 = 1.002; ×0.1 = 0.1002, then the cap does not bind.
        let n = (1.0f32 + 0.002) * 0.1;
        assert_eq!(got.2, [n * 0.6, n * 0.2, n]);
        // Stored position 175/16 = tile 10 (a collector-side push would give 11).
        assert_eq!((got.0, got.1), (10, 11), "no collector-side push");
    }

    #[test]
    fn the_55_56_73_74_glowstick_colours() {
        // Gate !noLightEmittance. num67 = scale*0.8 cap 1 (55/73/74).
        let n = 0.8f32;
        assert_eq!(light(&dust(55, 1.0, Vec2::ZERO)).unwrap().2, [n, n, n * 0.6]);
        assert_eq!(light(&dust(73, 1.0, Vec2::ZERO)).unwrap().2, [n, n * 0.35, n * 0.5]);
        assert_eq!(light(&dust(74, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.35, n, n * 0.5]);
        // 56 (the else): num67 = scale*1.2 cap 1. Scale 1 -> 1.2 -> 1.
        assert_eq!(light(&dust(56, 1.0, Vec2::ZERO)).unwrap().2, [0.35, 0.5, 1.0]);
        // 56 scale 0.5 -> 0.6, under the cap.
        let n = 0.5f32 * 1.2;
        assert_eq!(light(&dust(56, 0.5, Vec2::ZERO)).unwrap().2, [n * 0.35, n * 0.5, n]);
        let mut d = dust(55, 1.0, Vec2::ZERO);
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_71_72_coin_sparkle() {
        // num68 = scale cap 1, (0.2, 0, 0.1). Scale 2 -> cap 1.
        assert_eq!(light(&dust(71, 2.0, Vec2::ZERO)).unwrap().2, [0.2, 0.0, 0.1]);
        assert_eq!(light(&dust(72, 0.5, Vec2::ZERO)).unwrap().2, [0.1, 0.0, 0.05]);
    }

    #[test]
    fn the_35_no_gravity_lights_one_tile_lower() {
        // `Dust.cs:1950-1971`: the +0.03 grow runs before AddLight, so the
        // snapshot is entry+0.03; num99 = snapshot*0.6 cap 1, (1, 0.3, 0.1)
        // at (x, y+1). Entry 1.0 -> snapshot 1.03.
        let mut d = dust(35, 1.03, Vec2::new(160.0, 176.0));
        d.light_scale_sample = 1.0f32 + 0.03;
        d.no_gravity = true;
        let got = light(&d).unwrap();
        let n = (1.0f32 + 0.03) * 0.6;
        assert_eq!(got.2, [n, n * 0.3, n * 0.1]);
        // x = 160/16 = 10; y = (176/16 + 1) = 12 (NOT 11).
        assert_eq!((got.0, got.1), (10, 12));
        // The cap: snapshot 2.0 -> 2.0*0.6 = 1.2 -> 1.
        d.scale = 2.0;
        d.light_scale_sample = 2.0;
        assert_eq!(light(&d).unwrap().2, [1.0, 0.3, 0.1]);
    }

    #[test]
    fn the_35_gravity_wet_arm_replay() {
        // Gravity 35, wet probe true: the type chain already ran
        // `alpha++` / `scale -= 0.01` (`Dust.cs:2048-2049`) and stamped the
        // post-wet AddLight-time scale as the snapshot; the light's `num73 =
        // snapshot*0.3 + 0.4` (`:2069`) reads it.
        let mut d = dust(35, 0.99, Vec2::ZERO);
        d.no_gravity = false;
        let n = 0.99f32 * 0.3 + 0.4;
        assert_eq!(light(&d).unwrap().2, [n, n * 0.5, n * 0.3]);
        // alpha > 255: drive the REAL physics hook and let the C# kill
        // (`:2036-2040`: `alpha > 255 -> scale = 0`) produce the record. The
        // light then reads that produced scale; a broken kill (record ~0.48)
        // would fail this.
        {
            use tr_core::dust_physics::{type_chain, DustPhysicsEnv};
            use tr_core::world::World;
            let w = World::new("dust_lights_b".into(), 16, 16);
            let solid = |_: Vec2, _: f32, _: f32| false;
            let wet = |_: Vec2, _: f32, _: f32| true;
            let lc = |_: i32, _: i32| Color::WHITE;
            let mut spawns = Vec::new();
            let mut sand = 0;
            let mut snow = 0;
            let mut penv = DustPhysicsEnv {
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
                light_color: &lc,
                spawns: &mut spawns,
                sand_storm_count: &mut sand,
                snow_dust: &mut snow,
            };
            let mut rng = UnifiedRandom::new(7);
            let mut d = dust(35, 0.5, Vec2::ZERO);
            d.no_gravity = false;
            d.alpha = 256;
            type_chain(&mut d, &mut rng, &mut penv);
            let record = d.scale;
            // Wet arm: alpha > 255 zeroes the scale (`:2037-2040`), then
            // `scale -= 0.01` (`:2049`) -> AddLight-time snapshot -0.01; the
            // generic burn-out tail (`:2204`) then takes another -0.01.
            let snap = d.light_scale_sample;
            assert!((snap - (-0.01)).abs() < 1e-6, "post-wet AddLight scale, got {snap}");
            // The generic burn-out tail (`:2204`, -0.01) runs AFTER the
            // AddLight snapshot (`:2069`), so the record is snap - 0.01.
            assert!(
                (record - (snap - 0.01)).abs() < 1e-5,
                "fade tail follows the snapshot: record {record}, snap {snap}"
            );
            let n = snap * 0.3 + 0.4; // C# num73 at :2069: (-0.01)*0.3 + 0.4 = 0.397
            assert_eq!(light(&d).unwrap().2, [n, n * 0.5, n * 0.3]);
        }
        // Dry probe: `:2030-2033` sets scale = 0 (the `-0.01` shrink only runs
        // in the WET else-arm at `:2049`) -> num73 = 0*0.3+0.4 = 0.4.
        let lc = |_: i32, _: i32| (255u8, 255u8, 255u8);
        let dry = |_: Vec2, _: f32, _: f32| false;
        let env = ChainLightEnv {
            player_wet: false,
            player_velocity: Vec2::ZERO,
            light_color: &lc,
            wet_collision: &dry,
        };
        let mut d = dust(35, 1.0, Vec2::ZERO);
        d.no_gravity = false;
        let n = 0.4f32;
        assert_eq!(dust_chain_light(&d, &params(), &env).unwrap().2, [n, n * 0.5, n * 0.3]);
    }

    /// The `if (num > m) num = m;` clamps actually BIND. Every capped arm is
    /// driven above its ceiling (the older unit witnesses stopped at scale 1,
    /// where `v > m` never fires — a18-dlb2-2's spotty upward-cap coverage).
    /// 21/231 stay UNCAPPED by design (`Dust.cs:1707-1715`) and are pinned
    /// here at scale 10 instead.
    #[test]
    fn the_capped_arms_clamp_above_their_ceiling() {
        // 15 (`:1539-1545`): num84 = scale (cap 1) -> 2 clamps to 1.
        assert_eq!(light(&dust(15, 2.0, Vec2::ZERO)).unwrap().2, [0.45, 0.55, 1.0]);
        // 173 (`:1204-1211`): num66 = scale (cap 1) -> 2 clamps to 1, (0.4, 0.1, 1).
        // The trio witness above only drives 173 at 0.5, where `num66 > 1` never fires.
        assert_eq!(light(&dust(173, 2.0, Vec2::ZERO)).unwrap().2, [0.4, 0.1, 1.0]);
        // 57/58 (`:1531-1533`, AddLight `:1549`/`:1553`): scale*0.8 -> 1.6 clamps.
        let n = 1.0f32;
        assert_eq!(light(&dust(57, 2.0, Vec2::ZERO)).unwrap().2, [n * 0.95, n * 0.95, n * 0.45]);
        assert_eq!(light(&dust(58, 2.0, Vec2::ZERO)).unwrap().2, [n, n * 0.55, n * 0.75]);
        // 111-114 (`:1578-1612`): scale*0.1 / 0.125, scale 20 -> >=2 -> 1.
        assert_eq!(light(&dust(111, 20.0, Vec2::ZERO)).unwrap().2, [0.2, 0.7, 1.0]);
        assert_eq!(light(&dust(112, 20.0, Vec2::ZERO)).unwrap().2, [0.8, 0.2, 0.8]);
        assert_eq!(light(&dust(113, 20.0, Vec2::ZERO)).unwrap().2, [0.2, 0.3, 1.3]);
        assert_eq!(light(&dust(114, 20.0, Vec2::ZERO)).unwrap().2, [1.2, 0.5, 0.4]);
        // 311/312 (`:1614`/`:1623`): the torch amount scale*0.1 -> 1 at 20.
        with_env(|env| {
            let got = dust_chain_light(&dust(311, 20.0, Vec2::ZERO), &params(), env).unwrap().2;
            assert_eq!(got, [1.4 * 1.0, 0.85 * 1.0, 0.55 * 1.0]);
        });
        // 313 (`:1632`): scale*0.25, scale 8 -> 2 -> 1.
        assert_eq!(light(&dust(313, 8.0, Vec2::ZERO)).unwrap().2, [1.0, 0.8, 0.6]);
        // 66 (`:1654-1663`): scale*0.8, scale 2 -> 1.6 -> 1, × color/255.
        let mut d = dust(66, 2.0, Vec2::ZERO);
        d.color = Color::new(255, 255, 255, 255);
        assert_eq!(light(&d).unwrap().2, [1.0, 1.0, 1.0]);
        // 267 (`:1683-1694`): same cap, × color/255.
        let mut d = dust(267, 2.0, Vec2::ZERO);
        d.color = Color::new(255, 255, 255, 255);
        assert_eq!(light(&d).unwrap().2, [1.0, 1.0, 1.0]);
        // 20 (`:1702-1719`): scale*0.8 cap 1. 21/231 (`:1709`/`:1714`) UNCAPPED.
        assert_eq!(light(&dust(20, 2.0, Vec2::ZERO)).unwrap().2, [0.3, 0.6, 1.0]);
        let n = 10.0f32 * 0.4; // 4.0
        assert_eq!(light(&dust(21, 10.0, Vec2::ZERO)).unwrap().2, [n * 0.8, n * 0.3, n]);
        // 55/73/74 (`:1774-1797`): scale*0.8 -> 1.6 -> 1.
        assert_eq!(light(&dust(55, 2.0, Vec2::ZERO)).unwrap().2, [1.0, 1.0, 0.6]);
        assert_eq!(light(&dust(73, 2.0, Vec2::ZERO)).unwrap().2, [1.0, 0.35, 0.5]);
        assert_eq!(light(&dust(74, 2.0, Vec2::ZERO)).unwrap().2, [0.35, 1.0, 0.5]);
        // 67/92 (`:1992-2001`) and 185 (`:2005-2014`): scale cap 1.
        assert_eq!(light(&dust(67, 2.0, Vec2::ZERO)).unwrap().2, [0.0, 0.8, 1.0]);
        assert_eq!(light(&dust(185, 2.0, Vec2::ZERO)).unwrap().2, [0.1, 0.7, 1.0]);
        // 107 (`:2018-2025`): scale*0.5, scale 4 -> 2 -> 1.
        assert_eq!(light(&dust(107, 4.0, Vec2::ZERO)).unwrap().2, [0.1, 1.0, 0.4]);
        // 68/70 (`:2074`/`:2083`): scale*0.3, scale 10 -> 3 -> 1.
        assert_eq!(light(&dust(68, 10.0, Vec2::ZERO)).unwrap().2, [0.1, 0.2, 1.0]);
        assert_eq!(light(&dust(70, 10.0, Vec2::ZERO)).unwrap().2, [0.5, 0.0, 1.0]);
        // 41/44 (`:2090`/`:2118`): scale*0.7, scale 2 -> 1.4 -> 1.
        assert_eq!(light(&dust(41, 2.0, Vec2::ZERO)).unwrap().2, [0.4, 0.9, 1.0]);
        assert_eq!(light(&dust(44, 2.0, Vec2::ZERO)).unwrap().2, [0.7, 1.0, 0.8]);
        // 130-133 (`:2209-2228`): scale cap 1.
        assert_eq!(light(&dust(130, 2.0, Vec2::ZERO)).unwrap().2, [1.0, 0.5, 0.4]);
        // 278/331 (`:2252-2259`/`:2359-2376`): color/255 × scale cap 1.
        let mut d = dust(278, 2.0, Vec2::ZERO);
        d.color = Color::new(255, 255, 255, 255);
        assert_eq!(light(&d).unwrap().2, [1.0, 1.0, 1.0]);
        let mut d = dust(331, 2.0, Vec2::ZERO);
        d.color = Color::new(255, 255, 255, 255);
        assert_eq!(light(&d).unwrap().2, [1.0, 1.0, 1.0]);
        // 219-222 (`:2282-2303`), 226 (`:2324`), 272 (`:2382`): scale cap 1.
        assert_eq!(light(&dust(219, 2.0, Vec2::ZERO)).unwrap().2, [1.0, 0.5, 0.4]);
        assert_eq!(light(&dust(226, 2.0, Vec2::ZERO)).unwrap().2, [0.2, 0.7, 1.0]);
        assert_eq!(light(&dust(272, 2.0, Vec2::ZERO)).unwrap().2, [0.5, 0.2, 0.8]);
        // 35 gravity (`:2064-2069`): scale*0.3 + 0.4, scale 10 -> 3.4 -> 1.
        let mut d = dust(35, 10.0, Vec2::ZERO);
        d.no_gravity = false;
        assert_eq!(light(&d).unwrap().2, [1.0, 0.5, 0.3]);
        // 168's ceiling is 0.55 (not 1) and is covered by its own witness;
        // 71/72 (scale 2) and the 35 noGravity grow (scale 2) likewise.
    }

    #[test]
    fn the_67_92_185_107_no_light_dim_arms() {
        // 67/92 (`:2001`): num70 = scale cap 1, (0, 0.8, 1); noLight ×0.1.
        assert_eq!(light(&dust(67, 1.0, Vec2::ZERO)).unwrap().2, [0.0, 0.8, 1.0]);
        let mut d = dust(92, 1.0, Vec2::ZERO);
        d.no_light = true;
        // num70 = 1 * 0.1 (f32) then the green is num70 * 0.8f — the f32
        // product is 0.080000006, not the 0.08 literal.
        let n = 0.1f32;
        assert_eq!(light(&d).unwrap().2, [0.0, n * 0.8, n]);
        // 185 (`:2014`): (0.1, 0.7, 1); noLight ×0.1.
        assert_eq!(light(&dust(185, 1.0, Vec2::ZERO)).unwrap().2, [0.1, 0.7, 1.0]);
        // 107 (`:2025`): num72 = scale*0.5 cap 1, gate !noLightEmittance.
        let n = 0.5f32;
        assert_eq!(light(&dust(107, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.1, n, n * 0.4]);
        let mut d = dust(107, 1.0, Vec2::ZERO);
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_68_70_41_44_arms() {
        // 68 (`:2079`): num74 = scale*0.3 cap 1, (0.1, 0.2, 1).
        let n = 0.3f32;
        assert_eq!(light(&dust(68, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.1, n * 0.2, n]);
        // 70 (`:2088`): (0.5, 0, 1).
        assert_eq!(light(&dust(70, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.5, 0.0, n]);
        // 41 (`Dust.cs:2110-2116`): the +0.007 grow precedes AddLight, so the
        // snapshot is entry+0.007; num106 = (1.0+0.007)*0.7 cap 1, (0.4, 0.9, 1).
        let n = (1.0f32 + 0.007) * 0.7;
        let mut d = dust(41, 1.0, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.007;
        assert_eq!(light(&d).unwrap().2, [n * 0.4, n * 0.9, n]);
        // 44 (`:2138-2144`): snapshot is entry+0.0085; num107 = 1.0085*0.7
        // cap 1, (0.7, 1, 0.8).
        let n = (1.0f32 + 0.0085) * 0.7;
        let mut d = dust(44, 1.0, Vec2::ZERO);
        d.light_scale_sample = 1.0f32 + 0.0085;
        assert_eq!(light(&d).unwrap().2, [n * 0.7, n, n * 0.8]);
    }

    #[test]
    fn the_second_chain_reads_the_add_light_time_snapshot() {
        // The second-ladder arms (`Dust.cs:2207-2410`) sample their `num`
        // AFTER the generic fadeIn tail (`:2158-2206`) and BEFORE their own
        // post-AddLight writes; `type_chain` stamps exactly that in
        // `light_scale_sample`. A bare record passes the snapshot as `scale`.
        // 130 (`:2216`): (1, 0.5, 0.4).
        let n = 1.0f32;
        assert_eq!(light(&dust(130, 1.0, Vec2::ZERO)).unwrap().2, [n, n * 0.5, n * 0.4]);
        // 131 (`:2220`): the snapshot is read as-is (fadeIn is not re-applied
        // by the collector; `type_chain` already folded the tail into it).
        let mut d = dust(131, 1.0, Vec2::ZERO);
        d.fade_in = 50.0;
        assert_eq!(light(&d).unwrap().2, [0.4, 1.0, 0.6]);
        // 132/133 colours.
        let n = 1.0f32;
        assert_eq!(light(&dust(132, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.3, n * 0.5, n]);
        assert_eq!(light(&dust(133, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.9, n * 0.9, n * 0.3]);
        // 134 shares the arm, NO branch — dark.
        assert!(light(&dust(134, 1.0, Vec2::ZERO)).is_none());
    }

    #[test]
    fn the_278_331_colour_arms_and_gates() {
        // 278 (`Dust.cs:2252-2259`): color/255 * num112 = AddLight-time
        // snapshot cap 1 (taken BEFORE `-= 0.0025` and the solid `*= 0.9`).
        let mut d = dust(278, 1.0, Vec2::ZERO);
        d.color = Color::new(200, 100, 50, 255);
        let n = 1.0f32;
        assert_eq!(
            light(&d).unwrap().2,
            [200.0 / 255.0 * n, 100.0 / 255.0 * n, 50.0 / 255.0 * n]
        );
        // 278 gates BOTH flags.
        d.no_light = true;
        assert!(light(&d).is_none());
        d.no_light = false;
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
        // 331 (`Dust.cs:2359-2376`): color/255 * num115 (snapshot cap 1), gate
        // !noLightEmittance only.
        let mut d = dust(331, 1.0, Vec2::ZERO);
        d.color = Color::new(255, 255, 255, 255);
        d.no_light = true; // noLight does NOT mute 331
        let n = 1.0f32;
        assert_eq!(light(&d).unwrap().2, [n, n, n]);
        d.no_light_emittance = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn the_219_222_226_272_arms_and_the_dark_223() {
        // AddLight-time snapshot (num113/num114/num116 taken BEFORE the arm's
        // own post-AddLight `±0.0025`/`-0.01` writes).
        let n = 1.0f32;
        // 219-222 (`:2291-2303`), gate !noLight.
        assert_eq!(light(&dust(219, 1.0, Vec2::ZERO)).unwrap().2, [n, n * 0.5, n * 0.4]);
        assert_eq!(light(&dust(220, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.4, n, n * 0.6]);
        assert_eq!(light(&dust(221, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.3, n * 0.5, n]);
        assert_eq!(light(&dust(222, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.9, n * 0.9, n * 0.3]);
        // 223 shares the arm, NO branch — dark.
        assert!(light(&dust(223, 1.0, Vec2::ZERO)).is_none());
        // 226 (`:2331`): (0.2, 0.7, 1), gate !noLight. The customData Color
        // second light rides [`dust_chain_extra_light`] and needs the
        // `custom_color` marker (a spawn without it emits nothing extra).
        assert_eq!(light(&dust(226, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.2, n * 0.7, n]);
        assert!(extra_light(&dust(226, 1.0, Vec2::ZERO)).is_none());
        // 272 (`:2389`): (0.5, 0.2, 0.8), gate !noLight.
        assert_eq!(light(&dust(272, 1.0, Vec2::ZERO)).unwrap().2, [n * 0.5, n * 0.2, n * 0.8]);
        let mut d = dust(272, 1.0, Vec2::ZERO);
        d.no_light = true;
        assert!(light(&d).is_none());
    }

    #[test]
    fn an_unported_type_is_dark() {
        // FIRST-ladder types (the dust_lights.rs family) and physics-only types
        // emit nothing here.
        for ty in [6, 213, 260, 309, 268, 76, 270, 271, 0, 16, 304] {
            assert!(light(&dust(ty, 1.0, Vec2::ZERO)).is_none(), "type {ty}");
        }
    }

    #[test]
    fn the_feed_walks_slot_order_and_skips_dead_slots() {
        let mut pool = DustPool::new();
        *pool.slot_mut(2) = dust(159, 1.0, Vec2::new(32.0, 32.0));
        *pool.slot_mut(5) = dust(130, 1.0, Vec2::new(64.0, 64.0));
        let mut dead = dust(159, 1.0, Vec2::ZERO);
        dead.active = false;
        dead.lit = false; // never ran the UpdateDust body this tick
        *pool.slot_mut(3) = dead;
        let mut lights = EntityLights::default();
        with_env(|env| feed_dust_chain_lights(&pool, &params(), env, &mut lights));
        lights.end_frame();
        let vis = lights.visible();
        assert_eq!(vis.len(), 2);
        assert_eq!((vis[0].x, vis[0].y), (2, 2), "slot 2 first");
        assert_eq!((vis[1].x, vis[1].y), (4, 4), "slot 5 second");
        // Deterministic: the same pool gives the same key.
        let mut again = EntityLights::default();
        with_env(|env| feed_dust_chain_lights(&pool, &params(), env, &mut again));
        again.end_frame();
        assert_eq!(again.key(), lights.key());
    }

    #[test]
    fn the_feed_leaves_the_update_stream_untouched() {
        // Two identical pools, two identical streams; both sides run the live
        // update hook (`tr_core::dust_physics::type_chain`, a18-dlb2-7) and the
        // chain-light feed runs on ONE of them between updates. The feed takes
        // no RNG — its signature has no `UnifiedRandom` and it borrows the pool
        // by `&` — so the stream equality below is guaranteed by the type /
        // borrow system (the feed's purity is enforced statically, not detected
        // at runtime). The `moved` check at the end proves the live hook draws
        // from the stream, so the equality is not between two pristine seed-42
        // streams.
        use tr_core::dust_physics::{type_chain, DustPhysicsEnv};
        use tr_core::world::World;

        let setup = || {
            let mut pool = DustPool::new();
            pool.child_safety.disabled = false;
            let mut d = dust(227, 1.0, Vec2::new(100.0, 100.0));
            d.first_frame = true;
            *pool.slot_mut(0) = d;
            *pool.slot_mut(1) = dust(159, 1.0, Vec2::new(100.0, 100.0));
            *pool.slot_mut(2) = dust(130, 1.0, Vec2::new(100.0, 100.0));
            pool
        };
        let ctx = UpdateCtx {
            max_dust_to_draw: 6000,
            screen_position: Vec2::ZERO,
            screen_height: 10000.0,
        };
        // The LIVE update hook's environment (the a18-dlb2-1 witness shape): a
        // bare 16×16 world, no solid collisions, always-wet, white ambient.
        let w = World::new("dust_lights_b".into(), 16, 16);
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| true;
        let lc = |_: i32, _: i32| Color::WHITE;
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
            light_color: &lc,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        let mut a = setup();
        let mut b = setup();
        let mut ra = UnifiedRandom::new(42);
        let mut rb = UnifiedRandom::new(42);
        a.update_dust(&ctx, &mut ra, |d, r| type_chain(d, r, &mut env));
        b.update_dust(&ctx, &mut rb, |d, r| type_chain(d, r, &mut env));
        let mut lights = EntityLights::default();
        with_env(|env| feed_dust_chain_lights(&a, &params(), env, &mut lights));
        a.update_dust(&ctx, &mut ra, |d, r| type_chain(d, r, &mut env));
        b.update_dust(&ctx, &mut rb, |d, r| type_chain(d, r, &mut env));
        for _ in 0..32 {
            assert_eq!(ra.next_max(1_000_000), rb.next_max(1_000_000));
        }
        // The live hook must actually move the stream — otherwise the equality
        // above is between two untouched seed-42 streams and proves nothing.
        let mut pristine = UnifiedRandom::new(42);
        let mut moved = false;
        for _ in 0..32 {
            if ra.next_max(1_000_000) != pristine.next_max(1_000_000) {
                moved = true;
            }
        }
        assert!(moved, "the live type_chain hook must draw from the stream");
        // The feed found the live 159 + 130 (the 227 was re-typed/killed).
        lights.end_frame();
        assert!(lights.visible().iter().any(|l| l.rgb == [1.0, 1.0, 0.1]));
    }

    /// The live-wiring witness (a18-dlb2-1): run the REAL update hook
    /// (`tr_core::dust_physics::type_chain`) on a bare record, then the
    /// collector. The light reads the AddLight-time snapshot `type_chain`
    /// stamps at each C# `Lighting.AddLight` point (`Dust.cs:1135-2389`), NOT
    /// the end-of-update record (post-AddLight writes + the generic fadeIn /
    /// burn-out tail are excluded). The unit witnesses above stay collector-
    /// mechanics tests.
    #[test]
    fn the_light_reads_the_add_light_time_snapshot_not_the_end_of_chain_scale() {
        use tr_core::dust_physics::{type_chain, DustPhysicsEnv};
        use tr_core::world::World;

        let w = World::new("dust_lights_b".into(), 16, 16);
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| true;
        let lc = |_: i32, _: i32| Color::WHITE;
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
            light_color: &lc,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        let mut rng = UnifiedRandom::new(42);

        // 66 (`Dust.cs:1653-1663`): grow +0.02 precedes AddLight -> snapshot
        // 1.02; the generic burn-out (fadeIn 0) then takes -0.01 -> record
        // ~1.01. Light = 1.02 * 0.8 = 0.816 (NOT the post-chain 0.808).
        let mut d = dust(66, 1.0, Vec2::new(80.0, 80.0));
        d.color = Color::new(255, 255, 255, 255);
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 1.0f32 + 0.02, "66 AddLight snapshot");
        assert!(d.scale < d.light_scale_sample, "the -0.01 tail is after the snapshot");
        let n = (1.0f32 + 0.02) * 0.8;
        assert_eq!(light(&d).unwrap().2, [n, n, n]);

        // 20 (`:1697-1719`): grow +0.005 precedes AddLight -> snapshot 1.005;
        // record 0.995 after the -0.01 tail. Light = 1.005 * 0.8 = 0.804.
        let mut d = dust(20, 1.0, Vec2::new(80.0, 80.0));
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 1.0f32 + 0.005, "20 AddLight snapshot");
        assert!(d.scale < d.light_scale_sample, "20 record is post-tail");
        let n = (1.0f32 + 0.005) * 0.8;
        assert_eq!(light(&d).unwrap().2, [n * 0.3, n * 0.6, n]);

        // 160 (`:1274-1298`): AddLight BEFORE `scale -= 0.1` (and the -0.01
        // tail): entry 0.5 -> snapshot 0.5, record 0.39; num70 = 0.5*1.3 = 0.65.
        let mut d = dust(160, 0.5, Vec2::new(80.0, 80.0));
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 0.5, "160 snapshot is the pre-shrink scale");
        assert!(
            (d.scale - 0.39).abs() < 1e-5,
            "160 record is post-shrink/pre-tail: {}",
            d.scale
        );
        let n = 0.5f32 * 1.3;
        assert_eq!(light(&d).unwrap().2, [n * 0.1, n, n]);

        // 168 (`:1309-1317`): AddLight BEFORE `scale += 0.03`: entry 0.5 ->
        // snapshot 0.5, record 0.52 (0.5 + 0.03 - 0.01); num72 = 0.5*0.8 = 0.4.
        let mut d = dust(168, 0.5, Vec2::new(80.0, 80.0));
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 0.5, "168 snapshot is pre-grow");
        assert!((d.scale - 0.52).abs() < 1e-5, "168 record: {}", d.scale);
        let n = 0.5f32 * 0.8;
        assert_eq!(light(&d).unwrap().2, [n, 0.0, n * 0.8]);

        // 244 (`:1409-1475`): the light terms use the PRE-ramp scale; alpha 0
        // takes +0.09 then the -0.01 tail -> record 0.58, snapshot 0.5.
        let mut d = dust(244, 0.5, Vec2::new(80.0, 80.0));
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 0.5, "244 snapshot is pre-ramp");
        assert!((d.scale - 0.58).abs() < 1e-5, "244 record: {}", d.scale);
        let base = (255.0f32 / 270.0 + 1.0) / 2.0 * 0.5 * 0.9;
        assert_eq!(
            light(&d).unwrap().2,
            [
                base * (226.0 / 255.0) * 0.9,
                base * (118.0 / 255.0) * 0.9,
                base * (76.0 / 255.0) * 0.9
            ]
        );

        // 27 noLight (`:1722-1767`): num96 = entry + 0.002 = 1.002 is stamped
        // BEFORE the ×0.1 dim and the two `-= 0.06` shrinks (record 0.872).
        let mut d = dust(27, 1.0, Vec2::new(80.0, 80.0));
        d.no_light = true;
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 1.0f32 + 0.002, "27 num96 snapshot");
        assert!(d.scale < 1.0, "27 noLight record is post-shrink: {}", d.scale);
        let n = (1.0f32 + 0.002) * 0.1;
        assert_eq!(light(&d).unwrap().2, [n * 0.6, n * 0.2, n]);

        // 130 (`:2207-2248`): the second-ladder arm samples AFTER the fade
        // burn-out (-0.01 -> 0.99) and BEFORE `scale -= 0.0025` (record 0.9875).
        let mut d = dust(130, 1.0, Vec2::new(80.0, 80.0));
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 1.0f32 - 0.01, "130 arm-entry snapshot");
        assert!(d.scale < d.light_scale_sample, "130 record is post-0.0025");
        let n = 1.0f32 - 0.01;
        assert_eq!(light(&d).unwrap().2, [n, n * 0.5, n * 0.4]);

        // 226 (`:2322-2355`): primary `:2331` and the customData-colour extra
        // `:2352` share num114 (0.99); the record takes -0.01 afterwards.
        let mut d = dust(226, 1.0, Vec2::new(80.0, 80.0));
        d.color = Color::new(255, 255, 255, 255);
        d.custom_color = Some(Color::new(255, 255, 255, 255));
        type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.light_scale_sample, 1.0f32 - 0.01, "226 num114 snapshot");
        assert!(d.scale < d.light_scale_sample, "226 record is post-0.01");
        let n = 1.0f32 - 0.01;
        assert_eq!(light(&d).unwrap().2, [n * 0.2, n * 0.7, n]);
        let extra = extra_light(&d).unwrap();
        assert_eq!(extra.2, [n, n, n]);
    }

    /// SEAL census witness (research/308 §3, the 94/94 AddLight census):
    /// every SECOND-chain C# `Lighting.AddLight` line (`Dust.cs`, the 52-line
    /// register below from a fresh `Select-String` at the SEAL round) emits
    /// from [`dust_chain_light`] — the 226 second light at `:2352` from
    /// [`dust_chain_extra_light`] (its `customData is Color` marker rides
    /// `Dust::custom_color`, see the module docs). WRITTEN NOT RUN.
    #[test]
    fn w4_g13_seal_the_52_line_census_covers_every_addlight_site() {
        // (C# line, representative type) pairs in file order — the module-doc
        // register, re-derived by Select-String at the SEAL round.
        let sites: [(i32, i32); 52] = [
            (1135, 159), (1173, 164), (1211, 173), (1283, 162), (1287, 160),
            (1316, 168), (1474, 244), (1516, 43), (1545, 15), (1549, 57),
            (1553, 58), (1576, 110), (1585, 111), (1594, 112), (1603, 113),
            (1612, 114), (1621, 311), (1630, 312), (1639, 313), (1663, 66),
            (1694, 267), (1710, 21), (1715, 231), (1719, 20), (1767, 27),
            (1781, 55), (1789, 73), (1797, 74), (1806, 56), (1818, 71),
            (1971, 35), (2001, 67), (2014, 185), (2025, 107), (2069, 35),
            (2079, 68), (2088, 70), (2116, 41), (2144, 44), (2216, 130),
            (2220, 131), (2224, 132), (2228, 133), (2259, 278), (2291, 219),
            (2295, 220), (2299, 221), (2303, 222), (2331, 226), (2352, 226),
            (2376, 331), (2389, 272),
        ];
        assert_eq!(
            {
                let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../decompiled/Terraria/Dust.cs");
                let src = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                    panic!(
                        "{} unreadable ({e}) — create the decompiled/ junction before \
                         running the suite (the S1-L-12d precedent)",
                        path.display()
                    )
                });
                let lines: Vec<&str> = src.lines().collect();
                // A real census, not a restatement of the array: the
                // SECOND-chain window `:1135..=:2389` must hold exactly 52
                // `Lighting.AddLight(` sites in the checked-in 1.4.6.2
                // decompile, and every registered line must be one of them.
                let second_chain = lines
                    .iter()
                    .enumerate()
                    .filter(|(i, l)| {
                        (1135..=2389).contains(&(*i + 1)) && l.contains("Lighting.AddLight(")
                    })
                    .count();
                for (line, ty) in sites {
                    assert!(
                        lines[line as usize - 1].contains("Lighting.AddLight("),
                        "site :{line} type {ty} must be a real Lighting.AddLight line"
                    );
                }
                second_chain
            },
            52,
            "Dust.cs:1135-2389 holds the 52 SECOND-chain AddLight sites"
        );
        // Every site must emit with its gates open (bright ambient, dry
        // player at rest, wet probe true). The 226 `:2352` second light is
        // emitted by [`dust_chain_extra_light`] from the `custom_color`
        // marker (`customData is Color`).
        let mut emitting = 0;
        for (line, ty) in sites {
            let mut d = dust(ty, 0.5, Vec2::new(32.0, 32.0));
            d.color = Color::new(255, 255, 255, 255);
            if line == 1971 {
                d.no_gravity = true; // the ng arm; :2069 rides the wet replay
            }
            if line == 2352 {
                d.custom_color = Some(Color::new(255, 255, 255, 255));
                assert!(
                    extra_light(&d).is_some(),
                    "site :2352 type 226 customData-colour second light must emit"
                );
                emitting += 1;
                continue;
            }
            assert!(light(&d).is_some(), "site :{line} type {ty} must emit");
            emitting += 1;
        }
        assert_eq!(
            emitting, 52,
            "52 sites = 52 emitting (the :2352 second light rides dust_chain_extra_light)"
        );
        // Without the `custom_color` marker the 226 emits ONLY the `:2331`
        // tint; the `:2352` second light needs `customData is Color`.
        let d = dust(226, 0.5, Vec2::new(32.0, 32.0));
        let got = light(&d).unwrap();
        let n = 0.5f32; // the AddLight-time snapshot (passed as `scale`)
        assert_eq!(got.2, [n * 0.2, n * 0.7, n], "the :2331 tint ONLY");
        assert!(extra_light(&d).is_none(), "no customData Colour -> no :2352");
        // A plain coloured 226 with no `customData` (StormLightningParticle
        // `:107-119`) also emits no second light.
        let mut d = dust(226, 0.5, Vec2::new(32.0, 32.0));
        d.color = Color::new(200, 100, 50, 255);
        assert!(extra_light(&d).is_none(), "dust.color alone is not customData");
        // A coloured 226 (SpawnLightningExplosionDust: `color = customColor`,
        // `customData = dust.color`): the `:2352` light is `num114 * color/255`,
        // gated by `!noLightEmittance` only — `noLight` mutes the primary only.
        let mut d = dust(226, 0.5, Vec2::new(32.0, 32.0));
        d.color = Color::new(200, 100, 50, 255);
        d.custom_color = Some(Color::new(200, 100, 50, 255));
        d.no_light = true;
        assert!(light(&d).is_none(), "noLight mutes the :2331 primary");
        let extra = extra_light(&d).unwrap();
        assert_eq!((extra.0, extra.1), (2, 2));
        assert_eq!(
            extra.2,
            [
                n * 200.0f32 / 255.0,
                n * 100.0f32 / 255.0,
                n * 50.0f32 / 255.0,
            ]
        );
        d.no_light_emittance = true;
        assert!(extra_light(&d).is_none(), "noLightEmittance mutes :2352");
    }

    #[test]
    fn the_226_second_light_reaches_the_feed_after_the_primary() {
        // `Dust.cs:2331` then `:2352` in source order: the feed appends the
        // `:2331` primary first and the `:2352` customData-Colour light second.
        let mut pool = DustPool::new();
        let mut d = dust(226, 0.5, Vec2::new(32.0, 32.0));
        d.color = Color::new(255, 255, 255, 255);
        d.custom_color = Some(Color::new(255, 255, 255, 255));
        *pool.slot_mut(0) = d;
        let mut lights = EntityLights::default();
        with_env(|env| feed_dust_chain_lights(&pool, &params(), env, &mut lights));
        lights.end_frame();
        let vis = lights.visible();
        assert_eq!(vis.len(), 2);
        let n = 0.5f32;
        assert_eq!(vis[0].rgb, [n * 0.2, n * 0.7, n], "the :2331 primary first");
        assert_eq!(vis[1].rgb, [n, n, n], "then the :2352 colour light");
        assert_eq!((vis[1].x, vis[1].y), (2, 2));
        // A 226 without the marker emits the primary only — even with a
        // non-default `dust.color` (StormLightningParticle's plain bolts).
        let mut pool = DustPool::new();
        let mut d = dust(226, 0.5, Vec2::new(32.0, 32.0));
        d.color = Color::new(255, 255, 0, 255);
        *pool.slot_mut(0) = d;
        let mut lights = EntityLights::default();
        with_env(|env| feed_dust_chain_lights(&pool, &params(), env, &mut lights));
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1, "primary only");
    }

    /// A05-0018 / `Dust.cs:1516-1522`, `:2291-2320`, `:2331-2352`,
    /// `:2389-2409`: the primary lights of 43/219-222/226/272 precede their
    /// Player/NPC follower, so they anchor on the AddLight-time
    /// `arm_light_pos` stamp; the 226 `:2352` second light and the post-push
    /// 27/267 arms use the stored (post-follower) position.
    #[test]
    fn a05_0018_follower_arms_anchor_light_on_addlight_position() {
        let post = Vec2::new(176.0, 176.0); // tile (11, 11)
        let stamp = Some(Vec2::new(160.0, 176.0)); // tile (10, 11)
        for ty in [43, 219, 220, 221, 222, 226, 272] {
            let mut d = dust(ty, 1.0, post);
            d.color = Color::WHITE; // 43's dark-kill gate (`:1510`) needs a lit colour
            d.arm_light_pos = stamp;
            let (x, y, _) = light(&d).unwrap();
            assert_eq!((x, y), (10, 11), "type {ty} primary uses the pre-follower anchor");
            d.arm_light_pos = None;
            let (x, y, _) = light(&d).unwrap();
            assert_eq!((x, y), (11, 11), "type {ty} bare record falls back to position");
        }
        // 27 player push (`:1754-1767`) runs BEFORE the light: stored position.
        let mut d = dust(27, 1.0, post);
        d.arm_light_pos = stamp;
        let (x, y, _) = light(&d).unwrap();
        assert_eq!((x, y), (11, 11), "27 lights after the push");
        // 267 follower (`:1675-1679`) runs BEFORE the light (`:1694`).
        let mut d = dust(267, 1.0, post);
        d.color = Color::WHITE;
        d.arm_light_pos = stamp;
        let (x, y, _) = light(&d).unwrap();
        assert_eq!((x, y), (11, 11), "267 lights after the follower");
        // 226 `:2352` second light sits AFTER the `:2342-2346` follower.
        let mut d = dust(226, 1.0, post);
        d.custom_color = Some(Color::WHITE);
        d.arm_light_pos = stamp;
        let (x, y, _) = extra_light(&d).unwrap();
        assert_eq!((x, y), (11, 11), "226 second light uses the stored position");
    }

    /// A05-0018 live wiring: `type_chain` stamps `arm_light_pos` at arm entry,
    /// then the Player follower moves `position` by `player_delta`; the
    /// light anchor (and 43's ambient sample) stay on the pre-follower tile.
    #[test]
    fn a05_0018_type_chain_stamps_the_pre_follower_position() {
        use tr_core::dust_physics::{type_chain, DustPhysicsEnv};
        use tr_core::world::World;

        let w = World::new("dust_lights_b".into(), 16, 16);
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| true;
        let lc = |_: i32, _: i32| Color::WHITE;
        let mut rng = UnifiedRandom::new(42);
        for ty in [325, 86, 263, 182, 261, 43, 219, 226, 272] {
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
                player_delta: Vec2::new(16.0, 0.0),
                projectile_delta: &|_: usize| None::<Vec2>,
                solid_collision: &solid,
                wet_collision: &wet,
                light_color: &lc,
                spawns: &mut spawns,
                sand_storm_count: &mut sand,
                snow_dust: &mut snow,
            };
            let mut d = Dust {
                dust_type: ty,
                active: true,
                scale: 1.0,
                position: Vec2::new(160.0, 176.0),
                custom_player: true,
                color: Color::WHITE,
                ..Default::default()
            };
            type_chain(&mut d, &mut rng, &mut env);
            assert_eq!(d.position, Vec2::new(176.0, 176.0), "type {ty} follower moved the record");
            assert_eq!(d.arm_light_pos, Some(Vec2::new(160.0, 176.0)), "type {ty} pre-follower stamp");
        }
    }
}
