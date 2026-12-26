//! The aiStyle-86 family — the shadow-flame apparitions (`NPC.AI()`'s
//! `else if (this.aiStyle == 86)` arm, `NPC.cs:37623-37881`). W4-d32,
//! research/25 row 86 (MISSING → ported), CODE-ONLY MODE (no compiler
//! invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The census of `this.aiStyle = 86;` across the decompiled tree
//! returns exactly two NPC hits: `NPC.cs:15786` (the
//! ShadowFlameApparition 472, `ID/NPCID.cs:12011`, the Goblin
//! Summoner's cast spawn) and `NPC.cs:15812` (the
//! AncientCultistSquidhead 521, `ID/NPCID.cs:12113`, the cultist
//! ritual's squid). No dynamic `aiStyle` reassignment to 86 exists.
//! Both kinds have an `NpcKind` (`NpcKind::ShadowFlameApparition`,
//! `NpcKind::AncientCultistSquidhead`) and both map `ai_style() == 86`;
//! `npc.rs`'s `86 =>` arm dispatches `axis_style86`, so the machine is
//! live. It keys on the vanilla `npc_type` (`kind.cs_id()`) for the
//! 472/521 split.
//!
//! ## The machine
//!
//! The head (`:37625-37635`): the alpha fade-in (−30/tick, floor 0),
//! `noGravity = true`, `noTileCollide = true`, `knockBackResist = 0f`
//! (returned in [`Style86Outcome::knock_back_resist`] — `Npc` has no
//! mutable kb field, the style74 precedent).
//!
//! The sibling repulsion (`:37636-37662`): every OTHER active
//! same-type NPC within 50 px of the centre pushes both bodies apart
//! along the normalized delta ×0.4 — the pool step mutates the
//! sibling's velocity too (the `style75_step` slot-aligned pool
//! precedent). The zero-delta guard (`:37648-37658`) tests the
//! NORMALIZED vector's components against 0 — a true zero delta
//! normalizes to NaN (XNA's unguarded `Normalize`), NaN != 0, so the
//! ±1 whoAmI tie-break only fires on an exact-zero normalized pair;
//! the port keeps the literal comparisons (the C# NaN propagation is
//! preserved, the `normalize_xna` style74 precedent).
//!
//! The 472 materialize (`:37664-37723`): while `localAI[0] < 120`,
//! the FIRST tick (`localAI[0] == 0`) plays `SoundID.Item8`
//! (`ID/SoundID.cs:430`, (2, 8)), retargets, kicks `velocity.X` ±2
//! by `direction`, and spins the 20-dust shadow ring around
//! `Center - (0, 18)` under the netOffset round trip; then
//! `localAI[0]++` and the fade trickle — `(1 - localAI[0]/120) * 20`
//! gated `Next(5) == 0` body dusts (type 27, alpha 100, velocity
//! ×0.3 + body ×0.75, noGravity).
//!
//! The 521 materialize (`:37724-37753`): the same first-tick
//! sound/retarget/kick (NO ring), `localAI[0]++`, then TWO type-228
//! box dusts per fading tick (the ±10 box inflation, alpha 100,
//! scale 2, noGravity + noLight) — and the 521 tail
//! (`:37869-37880`) repeats ONE such dust EVERY tick, all states.
//!
//! The four-state hover (`:37754-37868`): state 0 latches
//! `ai[1] = direction`; state 1 strafes along `ai[1]` (the 472 row
//! 0.3 accel / 7 cap / 4 Y-clamp / 660 X-threshold / 4 Y-divisor; the
//! 521 row 0.7 / 14 / 6 / 500 / 3 — the Y-divisor jumps to 15 when
//! the raw Y delta exceeds the clamp), flipping to state 2 past the
//! X-threshold with the ±1 Y-side pick (`Center.Y + 20 > player Y`);
//! state 2 dives along `ai[1]` (0.4/0.95/5 vs 0.3/0.9/7), exiting to
//! state 3 when `velocity.X` enters (−1, 1); state 3 climbs back
//! (0.4 X / 0.2 Y / 5 / 0.95 vs 0.6 / 0.3 / 7 / 0.9), exiting to
//! state 0 when `velocity.Y` enters (−1, 1). Every exit retargets.
//!
//! ## RNG census (by construction)
//!
//! The arm's explicit `Main.rand` draws, in C# order:
//! 1. The 472 first-tick ring (`:37683-37701`), 20 iterations of
//!    FIVE draws each: `Next(-100, 101)` X, `Next(-100, 101)` Y,
//!    `Next(0, 100)` radius, `Next(50, 90)` speed, `Next(2)` the
//!    noGravity/scale pick — with the `Dust.NewDust` internal draws
//!    (`Dust.cs:76-256`, the real `DustPool::new_dust`) between the
//!    fourth and fifth of each iteration.
//! 2. The 472 fade trickle (`:37704-37721`): one `Next(5)` per
//!    iteration of the float-bounded loop (`num1205 < num1204`,
//!    strict), each success spawning one NewDust 27 (internal
//!    draws).
//! 3. The 521 fade pair + tail (`:37747`/`:37875`): NO explicit
//!    draws — only the NewDust 228 internals.
//!
//! The states draw NOTHING (`TargetClosest` is deterministic,
//! `npc_target.rs`). The witnesses isolate the explicit draws with
//! the menu ctx (NewDust refuses BEFORE any draw, `Dust.cs:78` — the
//! style74 `menu_ctx` precedent) and replay them against a mirrored
//! oracle stream; the full-pool witnesses pin the interleaved
//! stream on cloned twins.
//!
//! ## Seams (the wiring obligations)
//!
//! * Both kinds integrate raw (noGravity/noTileCollide every tick) —
//!   the caller's movement step after `AI()` (the style74 split).
//! * The pool's `types` slice is the slot-aligned vanilla type table
//!   (the wiring step supplies it from the roster; the fixtures pass
//!   literal rows). `active` ≈ `hp > 0` (the style75 `host_is`
//!   stand-in).
//! * `SoundID.Item8` is returned as [`Style86Outcome::sound_item8`]
//!   together with its pre-rolled pitch draw
//!   ([`Style86Outcome::sound_item8_pitch`], `Main.rand.Next(-6, 7)` at the
//!   `PlaySound` site, `LegacySoundPlayer.cs:632`) — the drain plays the
//!   cue with that pitch and draws nothing more.
//! * The `netOffset` round trips are verbatim (`npc.net_offset`).
//!
//! See docs/ANALYSIS.md "The shadow-flame apparitions (W4-d32
//! aiStyle-86, code-only)".
#![allow(dead_code)] // the SetDefaults rows are read only by the roster tests; the machine is live via the `86 =>` arm

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate};
use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// The type-472 `SetDefaults` row (`NPC.cs:15782-15795`), verbatim.
pub struct ShadowFlameDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCHit52` (`ID/SoundID.cs:264`).
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` — `SoundID.NPCDeath55` (`ID/SoundID.cs:386`).
    pub death_sound: (i32, i32),
    pub knock_back_resist: f32,
    pub value: f32,
    pub npc_slots: f32,
}

/// `NPC.cs:15782-15795` — `else if (this.type == 472)`.
pub const SHADOW_FLAME_APPARITION: ShadowFlameDefaults = ShadowFlameDefaults {
    width: 40,
    height: 24,
    ai_style: 86,
    damage: 50,
    defense: 18,
    life_max: 180,
    hit_sound: (3, 52),
    death_sound: (4, 55),
    knock_back_resist: 0.0,
    value: 0.0,
    npc_slots: 0.1,
};

/// `NPC.cs:15808-15819` — `else if (this.type == 521)` (the
/// AncientCultistSquidhead; the row leaves value/npcSlots at the
/// head defaults).
pub const CULTIST_SQUIDHEAD: ShadowFlameDefaults = ShadowFlameDefaults {
    width: 60,
    height: 60,
    ai_style: 86,
    damage: 90,
    defense: 30,
    life_max: 2000,
    hit_sound: (3, 1),
    death_sound: (4, 6),
    knock_back_resist: 0.0,
    value: 0.0,
    npc_slots: 1.0,
};

/// The per-tick environment (the `Style74Env` shape).
pub struct Style86Env<'a> {
    /// The read-only world `TargetClosest` reads.
    pub world: &'a World,
    /// The `Main.player` slots as `TargetClosest` sees them.
    pub players: &'a [TargetCandidate],
    /// `Main.EverLastingTicker` for the `targetSetFrame` stamp
    /// (`NPC.cs:78736`).
    pub ticker: u64,
    /// `Main.dust` — the shared 6001-slot pool (`Dust.cs:76-256`).
    pub dust: &'a mut DustPool,
    /// The `Main` statics `NewDust` reads (`Dust.cs:78-99`).
    pub dust_ctx: &'a SpawnCtx,
    /// The `Main.rand` stream — every draw cited in the module header
    /// rides it.
    pub rng: &'a mut UnifiedRandom,
    /// The audio listener the hoisted `:37671`/`:37731` Item8 pitch roll is
    /// gated against (`LegacySoundPlayer.cs:369-436`, before `:632`: a
    /// refused play consumes no `Main.rand` draw); `None` = headless caller
    /// (solo tests) → the roll is unconditional, the `Style75Ctx::listener`
    /// convention (audit-02 A02-0012).
    pub listener: Option<crate::sound::Listener>,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Default, Debug, PartialEq)]
pub struct Style86Outcome {
    /// The head's `knockBackResist = 0f` write (`:37635`) — every
    /// tick, both kinds (the style74 kb seam).
    pub knock_back_resist: Option<f32>,
    /// The first-tick `SoundEngine.PlaySound(SoundID.Item8, Center)`
    /// request (`:37671` 472 / `:37731` 521) — (2, 8),
    /// `ID/SoundID.cs:430`.
    pub sound_item8: bool,
    /// The style-8 pitch roll `Main.rand.Next(-6, 7)`
    /// (`LegacySoundPlayer.cs:632`) drawn at that `PlaySound` site — the
    /// sound drain replays it (`NpcSoundCue::Item8Pitched`) instead of
    /// drawing `Main.rand` a second time.
    pub sound_item8_pitch: Option<i32>,
}

/// `(float)Math.Sqrt(x*x + y*y)` — XNA `Vector2.Length()` (the f32
/// sum widened to f64 for the root, the style74 `sqrt_f32` shape).
fn sqrt_f32(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// XNA `Vector2.Normalize()` — UNGUARDED: a zero vector gives NaN,
/// exactly like the C# (the style74 `normalize_xna` precedent).
fn normalize_xna(x: f32, y: f32) -> (f32, f32) {
    let num = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * num, y * num)
}

/// `Main.player[this.target].Center` (`Entity.cs:50-58`: `position +
/// (width / 2f, height / 2f)` — FLOAT half-extents, not the integer
/// `width / 2`). The C# states read the slot directly (`NPC.cs:37785`,
/// `:37799`, `:37803`, `:37850`) after a `TargetClosest`, which leaves
/// `target` in range; vanilla's fixed `Main.player` always holds slot 0,
/// so an out-of-range port target (`< 0`, the `-1` fixture default, or
/// the `255` "no target" sentinel) falls back to slot 0, mirroring the
/// `target = 0` reset (`NPC.cs:78687`). Only an empty port slice
/// (no player modelled at all) returns `None`; the caller then skips the
/// target reads instead of indexing out of bounds.
fn player_center(npc: &Npc, players: &[TargetCandidate]) -> Option<(f32, f32)> {
    let t = npc.target;
    let idx = if t < 0 || t as usize >= players.len() {
        0
    } else {
        t as usize
    };
    let p = players.get(idx)?;
    Some((p.x + p.width as f32 / 2.0, p.y + p.height as f32 / 2.0))
}

/// One fixed step of the aiStyle-86 arm (`NPC.cs:37623-37881`), in
/// C# order. `npcs` is the slot-aligned pool, `me` this NPC's slot
/// (`whoAmI`), `types` the slot-aligned vanilla type table (the
/// wiring seam — module docs); a type row missing for a slot reads as
/// `-1` (matches no kind) rather than panicking. The caller owns the
/// raw movement integration after `AI()` and drains [`Style86Outcome`].
pub fn style86_step(
    npcs: &mut [Npc],
    me: usize,
    types: &[i32],
    env: &mut Style86Env<'_>,
) -> Style86Outcome {
    let mut out = Style86Outcome::default();
    // The type table is a caller-supplied parallel slice; read it
    // totally so a short table skips (C# reads `Main.npc[num].type`
    // off the same record, `NPC.cs:37638`).
    let ty = *types.get(me).unwrap_or(&-1);
    // `:37625-37632` — the alpha fade-in (the C# int alpha; the port's
    // u8 saturates at 0 identically after the floor).
    if npcs[me].alpha > 0 {
        npcs[me].alpha = npcs[me].alpha.saturating_sub(30);
    }
    // `:37633-37635` — noGravity/noTileCollide are the caller's raw
    // integration (module docs); the kb write rides the outcome.
    out.knock_back_resist = Some(0.0);
    // `:37636-37662` — the sibling repulsion, slot order.
    let (cx, cy) = npcs[me].center();
    for j in 0..npcs.len() {
        if j == me || npcs[j].hp <= 0 || types.get(j).copied() != Some(ty) {
            continue;
        }
        let (jx, jy) = npcs[j].center();
        let (mut dx, mut dy) = (jx - cx, jy - cy);
        if !(sqrt_f32(dx, dy) < 50.0) {
            continue;
        }
        let (nx, ny) = normalize_xna(dx, dy);
        dx = nx;
        dy = ny;
        // `:37648-37658` — the literal zero test on the NORMALIZED
        // pair (NaN fails it, exactly like the C#).
        if dx == 0.0 && dy == 0.0 {
            dx = if j > me { 1.0 } else { -1.0 };
        }
        dx *= 0.4;
        dy *= 0.4;
        npcs[me].vx -= dx;
        npcs[me].vy -= dy;
        npcs[j].vx += dx;
        npcs[j].vy += dy;
    }
    // `:37664-37723` — the 472 materialize.
    if ty == 472 {
        let num1201 = 120.0f32;
        if npcs[me].local_ai[0] < num1201 {
            if npcs[me].local_ai[0] == 0.0 {
                // `:37671-37680` — the cast sound, the retarget, the kick.
                // `SoundEngine.PlaySound(SoundID.Item8, Center)` (`:37671`)
                // runs the attenuation gate (`LegacySoundPlayer.cs:369-436`)
                // FIRST and then the style-8 case-2 default pitch draw
                // (`:632`, `Main.rand.Next(-6, 7)`) BEFORE `TargetClosest`
                // and the 20-dust ring. A refused play draws nothing and
                // queues no cue (audit-02 A02-0012).
                let (scx, scy) = npcs[me].center();
                if crate::sound::sound_pitch_gate(2, scx, scy, env.listener) {
                    let pitch = env.rng.next_range(-6, 7);
                    out.sound_item8_pitch = Some(pitch);
                    out.sound_item8 = true;
                }
                target_closest(&mut npcs[me], env.world, env.players, true, 86, env.ticker);
                if npcs[me].facing > 0 {
                    npcs[me].vx += 2.0;
                } else {
                    npcs[me].vx -= 2.0;
                }
                // `:37681-37701` — the 20-dust ring under the netOffset
                // round trip.
                npcs[me].x += npcs[me].net_offset.x;
                npcs[me].y += npcs[me].net_offset.y;
                for _ in 0..20 {
                    let (ccx, mut ccy) = npcs[me].center();
                    ccy -= 18.0;
                    let mut vx = env.rng.next_range(-100, 101) as f32;
                    let mut vy = env.rng.next_range(-100, 101) as f32;
                    let (nx, ny) = normalize_xna(vx, vy);
                    let r = env.rng.next_range(0, 100) as f32 * 0.1;
                    vx = nx * r;
                    vy = ny * r;
                    let px = ccx + vx;
                    let py = ccy + vy;
                    let (nx2, ny2) = normalize_xna(vx, vy);
                    let s = env.rng.next_range(50, 90) as f32 * 0.2;
                    vx = nx2 * s;
                    vy = ny2 * s;
                    let idx = env.dust.new_dust(
                        env.rng,
                        env.dust_ctx,
                        env.world,
                        Vec2::new(px, py),
                        1,
                        1,
                        27,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.0,
                    );
                    {
                        let d = env.dust.slot_mut(idx);
                        d.velocity = Vec2::new(-vx * 0.3, -vy * 0.3);
                        d.alpha = 100;
                        if env.rng.next_max(2) == 0 {
                            d.no_gravity = true;
                            d.scale += 0.3;
                        }
                    }
                }
                npcs[me].x -= npcs[me].net_offset.x;
                npcs[me].y -= npcs[me].net_offset.y;
            }
            // `:37704-37721` — the counter bump, then the fade trickle.
            npcs[me].local_ai[0] += 1.0;
            let num1204 = (1.0 - npcs[me].local_ai[0] / num1201) * 20.0;
            let mut num1205 = 0i32;
            while (num1205 as f32) < num1204 {
                if env.rng.next_max(5) == 0 {
                    npcs[me].x += npcs[me].net_offset.x;
                    npcs[me].y += npcs[me].net_offset.y;
                    let (w, h) = npcs[me].size();
                    let idx = env.dust.new_dust(
                        env.rng,
                        env.dust_ctx,
                        env.world,
                        Vec2::new(npcs[me].x, npcs[me].y),
                        w as i32,
                        h as i32,
                        27,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.0,
                    );
                    {
                        let d = env.dust.slot_mut(idx);
                        d.alpha = 100;
                        d.velocity *= 0.3;
                        d.velocity += Vec2::new(npcs[me].vx, npcs[me].vy) * 0.75;
                        d.no_gravity = true;
                    }
                    npcs[me].x -= npcs[me].net_offset.x;
                    npcs[me].y -= npcs[me].net_offset.y;
                }
                num1205 += 1;
            }
        }
    }
    // `:37724-37753` — the 521 materialize (no ring).
    if ty == 521 && npcs[me].local_ai[0] < 120.0 {
        if npcs[me].local_ai[0] == 0.0 {
            // `:37731` — the Item8 play's attenuation gate
            // (`LegacySoundPlayer.cs:369-436`) then the style-8 pitch draw
            // (`:632`), before `TargetClosest`; a refused play draws nothing
            // (audit-02 A02-0012).
            let (scx, scy) = npcs[me].center();
            if crate::sound::sound_pitch_gate(2, scx, scy, env.listener) {
                let pitch = env.rng.next_range(-6, 7);
                out.sound_item8_pitch = Some(pitch);
                out.sound_item8 = true;
            }
            target_closest(&mut npcs[me], env.world, env.players, true, 86, env.ticker);
            if npcs[me].facing > 0 {
                npcs[me].vx += 2.0;
            } else {
                npcs[me].vx -= 2.0;
            }
        }
        npcs[me].local_ai[0] += 1.0;
        let num1207 = 10.0f32;
        for _ in 0..2 {
            npcs[me].x += npcs[me].net_offset.x;
            npcs[me].y += npcs[me].net_offset.y;
            let (w, h) = npcs[me].size();
            let idx = env.dust.new_dust(
                env.rng,
                env.dust_ctx,
                env.world,
                Vec2::new(npcs[me].x - num1207, npcs[me].y - num1207),
                (w + num1207 * 2.0) as i32,
                (h + num1207 * 2.0) as i32,
                228,
                0.0,
                0.0,
                100,
                Color::default(),
                2.0,
            );
            {
                let d = env.dust.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
            }
            npcs[me].x -= npcs[me].net_offset.x;
            npcs[me].y -= npcs[me].net_offset.y;
        }
    }
    // `:37754-37868` — the four-state hover. The C# reads
    // `Main.player[this.target]` in states 1 and 3 (`:37785`, `:37799`,
    // `:37803`, `:37850`), both entered after a `TargetClosest`; the
    // shared `player_center` resolves the slot (falling back to slot 0
    // for an out-of-range target) and skips only when the port models no
    // player at all (empty slice).
    let (cx, cy) = npcs[me].center();
    if npcs[me].ai[0] == 0.0 {
        // `:37754-37759`.
        target_closest(&mut npcs[me], env.world, env.players, true, 86, env.ticker);
        npcs[me].ai[0] = 1.0;
        npcs[me].ai[1] = npcs[me].facing as f32;
    } else if npcs[me].ai[0] == 1.0 {
        // `:37760-37812` — the strafe.
        target_closest(&mut npcs[me], env.world, env.players, true, 86, env.ticker);
        if let Some((pcx, pcy)) = player_center(&npcs[me], env.players) {
            let (num1210, num1211, num1212, num1213, mut num1214) = if ty == 521 {
                (0.7f32, 14.0f32, 6.0f32, 500.0f32, 3.0f32)
            } else {
                (0.3, 7.0, 4.0, 660.0, 4.0)
            };
            npcs[me].vx += npcs[me].ai[1] * num1210;
            if npcs[me].vx > num1211 {
                npcs[me].vx = num1211;
            }
            if npcs[me].vx < 0.0 - num1211 {
                npcs[me].vx = 0.0 - num1211;
            }
            let mut num1215 = pcy - cy;
            if num1215.abs() > num1212 {
                num1214 = 15.0;
            }
            if num1215 > num1212 {
                num1215 = num1212;
            } else if num1215 < 0.0 - num1212 {
                num1215 = 0.0 - num1212;
            }
            npcs[me].vy = (npcs[me].vy * (num1214 - 1.0) + num1215) / num1214;
            if (npcs[me].ai[1] > 0.0 && pcx - cx < 0.0 - num1213)
                || (npcs[me].ai[1] < 0.0 && pcx - cx > num1213)
            {
                npcs[me].ai[0] = 2.0;
                npcs[me].ai[1] = if cy + 20.0 > pcy { -1.0 } else { 1.0 };
            }
        }
    } else if npcs[me].ai[0] == 2.0 {
        // `:37813-37835` — the dive.
        let (num1216, num1217, num1218) = if ty == 521 {
            (0.3f32, 0.9f32, 7.0f32)
        } else {
            (0.4, 0.95, 5.0)
        };
        npcs[me].vy += npcs[me].ai[1] * num1216;
        if sqrt_f32(npcs[me].vx, npcs[me].vy) > num1218 {
            npcs[me].vx *= num1217;
            npcs[me].vy *= num1217;
        }
        if npcs[me].vx > -1.0 && npcs[me].vx < 1.0 {
            target_closest(&mut npcs[me], env.world, env.players, true, 86, env.ticker);
            npcs[me].ai[0] = 3.0;
            npcs[me].ai[1] = npcs[me].facing as f32;
        }
    } else if npcs[me].ai[0] == 3.0 {
        // `:37836-37868` — the climb-back. The C# reads the player
        // directly with NO entry retarget (`:37850`); state 2's exit
        // already ran `TargetClosest` (`:37831`).
        if let Some((pcx, pcy)) = player_center(&npcs[me], env.players) {
            let (num1219, num1220, num1221, num1222) = if ty == 521 {
                (0.6f32, 0.3f32, 7.0f32, 0.9f32)
            } else {
                (0.4, 0.2, 5.0, 0.95)
            };
            npcs[me].vx += npcs[me].ai[1] * num1219;
            if cy > pcy {
                npcs[me].vy -= num1220;
            } else {
                npcs[me].vy += num1220;
            }
            if sqrt_f32(npcs[me].vx, npcs[me].vy) > num1221 {
                npcs[me].vx *= num1222;
                npcs[me].vy *= num1222;
            }
            if npcs[me].vy > -1.0 && npcs[me].vy < 1.0 {
                target_closest(&mut npcs[me], env.world, env.players, true, 86, env.ticker);
                npcs[me].ai[0] = 0.0;
                npcs[me].ai[1] = npcs[me].facing as f32;
            }
        }
    }
    // `:37869-37880` — the 521 every-tick tail dust.
    if ty == 521 {
        let num1223 = 10.0f32;
        npcs[me].x += npcs[me].net_offset.x;
        npcs[me].y += npcs[me].net_offset.y;
        let (w, h) = npcs[me].size();
        let idx = env.dust.new_dust(
            env.rng,
            env.dust_ctx,
            env.world,
            Vec2::new(npcs[me].x - num1223, npcs[me].y - num1223),
            (w + num1223 * 2.0) as i32,
            (h + num1223 * 2.0) as i32,
            228,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        {
            let d = env.dust.slot_mut(idx);
            d.no_gravity = true;
            d.no_light = true;
        }
        npcs[me].x -= npcs[me].net_offset.x;
        npcs[me].y -= npcs[me].net_offset.y;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A 472-shaped NPC: no kind yet, so the fixture rides a
    /// placeholder with the C# box through `size_override` (the
    /// style73 turret convention).
    fn apparition(x: f32, y: f32) -> Npc {
        let d = &SHADOW_FLAME_APPARITION;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n
    }

    fn squidhead(x: f32, y: f32) -> Npc {
        let d = &CULTIST_SQUIDHEAD;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n
    }

    fn cand(x: f32, y: f32) -> TargetCandidate {
        TargetCandidate {
            active: true,
            dead: false,
            ghost: false,
            x,
            y,
            width: 20,
            height: 42,
            aggro: 0,
            item_animation: 0,
            npc_type_no_aggro: false,
            tank_pet: None,
        }
    }

    fn air() -> World {
        World::new("t".into(), 400, 300)
    }

    fn spawn_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The menu ctx: `NewDust` refuses BEFORE any draw (`Dust.cs:78`)
    /// — isolates the arm's EXPLICIT Next draws (the style74 fixture).
    fn menu_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: true,
            ..spawn_ctx()
        }
    }

    /// `NPC.cs:15782-15795` / `:15808-15819` — the two SetDefaults
    /// rows, field by field.
    #[test]
    fn w4_d32_s86_the_two_defaults_rows() {
        let d = &SHADOW_FLAME_APPARITION;
        assert_eq!((d.width, d.height), (40, 24));
        assert_eq!(d.ai_style, 86);
        assert_eq!((d.damage, d.defense, d.life_max), (50, 18, 180));
        assert_eq!(d.hit_sound, (3, 52), "SoundID.NPCHit52");
        assert_eq!(d.death_sound, (4, 55), "SoundID.NPCDeath55");
        assert_eq!(d.knock_back_resist, 0.0);
        assert_eq!(d.value, 0.0);
        assert_eq!(d.npc_slots, 0.1);
        let s = &CULTIST_SQUIDHEAD;
        assert_eq!((s.width, s.height), (60, 60));
        assert_eq!(s.ai_style, 86);
        assert_eq!((s.damage, s.defense, s.life_max), (90, 30, 2000));
        assert_eq!(s.hit_sound, (3, 1));
        assert_eq!(s.death_sound, (4, 6));
        assert_eq!(s.knock_back_resist, 0.0);
    }

    /// `:37625-37635` — the alpha fade floors at 0 and the kb write
    /// fires every tick.
    #[test]
    fn w4_d32_s86_the_head_fades_alpha_and_zeroes_the_kb() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = [apparition(100.0, 100.0)];
        npcs[0].alpha = 45;
        npcs[0].local_ai[0] = 120.0; // past the materialize
        npcs[0].ai[0] = 9.0; // no state arm
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let out = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].alpha, 15);
        assert_eq!(out.knock_back_resist, Some(0.0));
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].alpha, 0);
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].alpha, 0, "the floor holds");
    }

    /// `:37636-37662` — two same-type bodies within 50 px push apart
    /// symmetrically along the normalized delta ×0.4; a 521 sibling
    /// (different type) is ignored.
    #[test]
    fn w4_d32_s86_the_sibling_repulsion_is_symmetric_and_type_gated() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = [apparition(100.0, 100.0), apparition(130.0, 100.0), squidhead(110.0, 100.0)];
        for n in npcs.iter_mut() {
            n.local_ai[0] = 120.0;
            n.ai[0] = 9.0;
        }
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let _ = style86_step(&mut npcs, 0, &[472, 472, 521], &mut env);
        // The delta is (+30, 0) → normalized (1, 0) ×0.4.
        assert_eq!(npcs[0].vx, -0.4);
        assert_eq!(npcs[1].vx, 0.4);
        assert_eq!(npcs[2].vx, 0.0, "the 521 is a different type");
        assert_eq!(npcs[0].vy, 0.0);
    }

    /// `:37683-37701` + `:37704-37721` — the 472 FIRST tick's explicit
    /// draw census under the menu ctx: the Item8 style-8 pitch draw
    /// `Next(-6, 7)` FIRST (`:37671`, `LegacySoundPlayer.cs:632`), then
    /// 20 ring iterations × 5 draws (X, Y, radius, speed, the Next(2)
    /// pick), then the fade trickle's 20 Next(5) gates (`localAI[0]` = 1
    /// → num1204 = 19.8333, the float loop runs 0..=19). The mirrored
    /// oracle replays the exact sequence.
    #[test]
    fn w4_d32_s86_the_472_first_tick_consumes_the_ring_and_trickle_draws() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(86);
        let mut oracle = UnifiedRandom::new(86);
        let mut npcs = [apparition(100.0, 100.0)];
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let out = style86_step(&mut npcs, 0, &[472], &mut env);
        assert!(out.sound_item8, "the cast sound fires once");
        let mut pitch_probe = UnifiedRandom::new(86);
        assert_eq!(
            out.sound_item8_pitch,
            Some(pitch_probe.next_range(-6, 7)),
            "the Item8 pitch roll rides the outcome"
        );
        assert_eq!(npcs[0].local_ai[0], 1.0);
        // The oracle: the Item8 pitch draw, 20 × (X, Y, radius, speed,
        // pick), then 20 gates.
        oracle.next_range(-6, 7);
        for _ in 0..20 {
            oracle.next_range(-100, 101);
            oracle.next_range(-100, 101);
            oracle.next_range(0, 100);
            oracle.next_range(50, 90);
            oracle.next_max(2);
        }
        for _ in 0..20 {
            oracle.next_max(5);
        }
        assert_eq!(rng.peek(), oracle.peek(), "the first-tick draw order");
        // The kick: facing +1 (the player is to the right) → +2.
        assert!(npcs[0].vx >= 2.0 - 0.4, "the ±2 direction kick");
    }

    /// `:37704-37721` — a mid-fade tick (localAI[0] = 60 → 61,
    /// num1204 = (1 − 61/120) × 20 = 9.8333 → 10 Next(5) gates, NO
    /// ring, NO sound).
    #[test]
    fn w4_d32_s86_the_472_fade_tick_draws_only_the_trickle_gates() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(86);
        let mut oracle = UnifiedRandom::new(86);
        let mut npcs = [apparition(100.0, 100.0)];
        npcs[0].local_ai[0] = 60.0;
        npcs[0].ai[0] = 9.0;
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let out = style86_step(&mut npcs, 0, &[472], &mut env);
        assert!(!out.sound_item8);
        assert_eq!(npcs[0].local_ai[0], 61.0);
        for _ in 0..10 {
            oracle.next_max(5);
        }
        assert_eq!(rng.peek(), oracle.peek(), "the trickle gate count");
    }

    /// `:37724-37753` + `:37869-37880` — the 521 materialize draws only
    /// the Item8 style-8 pitch draw `Next(-6, 7)` on its first tick
    /// (`:37731`, `LegacySoundPlayer.cs:632`; the dusts are NewDust
    /// internals only): under the menu ctx the first tick's stream is
    /// exactly that one draw, the sound fires, the counter bumps; the
    /// tail runs every tick.
    #[test]
    fn w4_d32_s86_the_521_block_is_explicit_draw_free() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(86);
        let mut oracle = UnifiedRandom::new(86);
        let mut npcs = [squidhead(100.0, 100.0)];
        npcs[0].ai[0] = 9.0;
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let out = style86_step(&mut npcs, 0, &[521], &mut env);
        assert!(out.sound_item8);
        let mut pitch_probe = UnifiedRandom::new(86);
        assert_eq!(
            out.sound_item8_pitch,
            Some(pitch_probe.next_range(-6, 7)),
            "the Item8 pitch roll rides the outcome"
        );
        assert_eq!(npcs[0].local_ai[0], 1.0);
        oracle.next_range(-6, 7); // the Item8 pitch draw (:37731)
        assert_eq!(rng.peek(), oracle.peek(), "only the Item8 pitch draw");
    }

    /// `:37754-37759` + `:37760-37812` — state 0 latches the side;
    /// state 1 accelerates along it, caps at 7 (472), and the Y
    /// smoothing uses the 4-divisor when `|pcy - cy| <= 4`
    /// (`NPC.cs:37786-37798`) and the 15-divisor past the clamp.
    #[test]
    fn w4_d32_s86_the_strafe_latches_accelerates_and_caps() {
        let w = air();
        // pcy = 95 + 21 = 116, the apparition's cy = 112 → |dy| = 4:
        // `Math.Abs(num1288) > num1285` is FALSE → the 4-divisor path.
        let players = [cand(2000.0, 95.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = [apparition(100.0, 100.0)];
        npcs[0].local_ai[0] = 120.0;
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].ai[0], 1.0);
        assert_eq!(npcs[0].ai[1], npcs[0].facing as f32);
        // First strafe tick: vy = (0 * 3 + 4) / 4 = 1.0.
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].vy, 1.0, "the 4-divisor first tick");
        for _ in 0..39 {
            let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        }
        assert_eq!(npcs[0].vx, 7.0, "the 472 cap");
        assert!(npcs[0].vy.abs() < 4.0);

        // Past the clamp: pcy = 100 + 21 = 121, cy = 112 → |dy| = 9 > 4
        // → the 15-divisor: vy = (0 * 14 + 4) / 15.
        let players15 = [cand(2000.0, 100.0)];
        let mut npcs15 = [apparition(100.0, 100.0)];
        npcs15[0].local_ai[0] = 120.0;
        let mut env15 = Style86Env {
            world: &w,
            players: &players15,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let _ = style86_step(&mut npcs15, 0, &[472], &mut env15);
        let _ = style86_step(&mut npcs15, 0, &[472], &mut env15);
        assert_eq!(npcs15[0].vy, 4.0 / 15.0, "the 15-divisor first tick");
    }

    /// `:37799-37811` — past the 660-px X-threshold the strafe flips
    /// to the dive with the ±1 Y-side pick (`Center.Y + 20 > pcy`).
    #[test]
    fn w4_d32_s86_the_strafe_flips_to_the_dive_past_the_threshold() {
        let w = air();
        // The player far LEFT of the apparition, BELOW it.
        let players = [cand(100.0, 400.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = [apparition(1000.0, 100.0)];
        npcs[0].local_ai[0] = 120.0;
        npcs[0].ai[0] = 1.0;
        npcs[0].ai[1] = 1.0; // strafing right, player left → flip
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].ai[0], 2.0);
        // `:37803-37810`: cy + 20 (132) > pcy (421) is FALSE → ai[1] = +1.
        assert_eq!(npcs[0].ai[1], 1.0, "the body above the player picks the +1 side");
    }

    /// `:37813-37868` — the dive/climb exits: state 2 exits to 3 on
    /// the (−1, 1) X band, state 3 exits to 0 on the (−1, 1) Y band.
    #[test]
    fn w4_d32_s86_the_dive_and_climb_exit_bands() {
        let w = air();
        let players = [cand(2000.0, 100.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = [apparition(100.0, 100.0)];
        npcs[0].local_ai[0] = 120.0;
        npcs[0].ai[0] = 2.0;
        npcs[0].ai[1] = 1.0;
        npcs[0].vx = 0.5; // inside the band already
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].ai[0], 3.0, "the X band exits the dive");
        npcs[0].vy = 0.5;
        npcs[0].vx = 3.0; // out of the X band, irrelevant in state 3
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].ai[0], 0.0, "the Y band exits the climb");
    }

    /// The state machine's zero-draw census: 600 ticks through the
    /// full 0→1→2→3 cycle (materialize done, menu ctx, the caller's
    /// raw `position += velocity` integration each tick) consume NO
    /// explicit `Main.rand` — the states' only inputs are
    /// deterministic (`TargetClosest`, the arithmetic).
    #[test]
    fn w4_d32_s86_the_state_cycle_draws_nothing() {
        let w = air();
        let players = [cand(900.0, 300.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(521);
        let mut npcs = [apparition(100.0, 100.0)];
        npcs[0].local_ai[0] = 120.0;
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let mut seen = [false; 4];
        for _ in 0..600 {
            let state = npcs[0].ai[0] as usize;
            if state < seen.len() {
                seen[state] = true;
            }
            let _ = style86_step(&mut npcs, 0, &[472], &mut env);
            // The axis' raw integration (`axis_band_integrate`): without
            // it the NPC never reaches the 660-px strafe flip.
            npcs[0].x += npcs[0].vx;
            npcs[0].y += npcs[0].vy;
        }
        assert_eq!(seen, [true; 4], "the full 0→1→2→3 cycle runs");
        assert_eq!(rng.peek(), UnifiedRandom::new(521).peek(), "the states are draw-free");
    }

    /// The full-pool stream parity: the 472 first tick on the REAL
    /// dust ctx (the NewDust internals interleave) must match a
    /// cloned twin step bit-for-bit — the by-construction census's
    /// pooled pin (the style65 twin-pool precedent).
    #[test]
    fn w4_d32_s86_the_full_pool_first_tick_is_twin_stable() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let c = spawn_ctx();
        let mut npcs_a = [apparition(600.0, 600.0)];
        let mut npcs_b = npcs_a.clone();
        let mut pool_a = DustPool::new();
        let mut pool_b = DustPool::new();
        let mut rng_a = UnifiedRandom::new(472);
        let mut rng_b = UnifiedRandom::new(472);
        for tick in 0..30 {
            let mut env_a = Style86Env {
                world: &w,
                players: &players,
                ticker: tick,
                dust: &mut pool_a,
                dust_ctx: &c,
                rng: &mut rng_a,
                listener: None,
            };
            let _ = style86_step(&mut npcs_a, 0, &[472], &mut env_a);
            let mut env_b = Style86Env {
                world: &w,
                players: &players,
                ticker: tick,
                dust: &mut pool_b,
                dust_ctx: &c,
                rng: &mut rng_b,
                listener: None,
            };
            let _ = style86_step(&mut npcs_b, 0, &[472], &mut env_b);
            assert_eq!(rng_a.peek(), rng_b.peek(), "stream @{tick}");
            assert_eq!(npcs_a[0].vx.to_bits(), npcs_b[0].vx.to_bits(), "vx @{tick}");
            assert_eq!(npcs_a[0].ai[0].to_bits(), npcs_b[0].ai[0].to_bits(), "ai0 @{tick}");
        }
    }

    /// `NPC.cs:78736` — every retarget stamps `targetSetFrame` with
    /// `Main.EverLastingTicker`; the machine forwards `env.ticker`
    /// verbatim (the live sim's pooled style-86 arm passes
    /// `app.frame_count`, the EverLastingTicker stand-in).
    #[test]
    fn w4_d32_s86_the_retarget_stamps_the_everlasting_ticker() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut pool = DustPool::new();
        let c = menu_ctx();
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = [apparition(100.0, 100.0)];
        npcs[0].local_ai[0] = 120.0; // past the materialize
        // `ai[0] == 0`: the state-0 entry retargets (`:37754-37759`).
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 7,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: None,
        };
        let _ = style86_step(&mut npcs, 0, &[472], &mut env);
        assert_eq!(npcs[0].target, 0, "the retarget commits to the slot");
        assert_eq!(npcs[0].target_set_frame, 7, "the EverLastingTicker stamp");
    }

    /// audit-02 A02-0012 — `NPC.cs:37671`/`:37731` `PlaySound(SoundID.Item8,
    /// Center)`: the `LegacySoundPlayer.cs:369-436` attenuation gate runs
    /// BEFORE the `:632` `Next(-6, 7)` pitch roll. An audible listener
    /// (camera at the apparition, sound on) consumes the roll and the cue
    /// carries it; a muted listener or a camera farther than the 2500-px
    /// attenuation distance refuses the play: NO roll is drawn and no cue is
    /// queued, while the rest of the 472 first-tick stream (ring + trickle)
    /// keeps its order.
    #[test]
    fn a02_0012_the_item8_pitch_roll_is_gated_by_the_listener() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let c = menu_ctx();
        let base = crate::sound::Listener {
            camera_center: (120.0, 112.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        // Audible: the 472 first tick draws the style-8 pitch roll first.
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(86);
        let mut npcs = [apparition(100.0, 100.0)];
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: Some(base),
        };
        let out = style86_step(&mut npcs, 0, &[472], &mut env);
        assert!(out.sound_item8, "audible play queues the cue");
        let mut probe = UnifiedRandom::new(86);
        assert_eq!(out.sound_item8_pitch, Some(probe.next_range(-6, 7)));

        // Muted / out of range: the gate refuses BEFORE the roll.
        for listener in [
            crate::sound::Listener {
                camera_center: (2700.0, 112.0),
                ..base
            },
            crate::sound::Listener {
                sound_volume: 0.0,
                ..base
            },
        ] {
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(86);
            let mut npcs = [apparition(100.0, 100.0)];
            let mut env = Style86Env {
                world: &w,
                players: &players,
                ticker: 0,
                dust: &mut pool,
                dust_ctx: &c,
                rng: &mut rng,
                listener: Some(listener),
            };
            let out = style86_step(&mut npcs, 0, &[472], &mut env);
            assert!(!out.sound_item8, "refused play queues no cue");
            assert_eq!(out.sound_item8_pitch, None, "refused play draws no pitch");
            // The remaining first-tick stream: NO pitch draw, then the ring
            // (20 × 5 draws) and the trickle (20 Next(5) gates).
            let mut oracle = UnifiedRandom::new(86);
            for _ in 0..20 {
                oracle.next_range(-100, 101);
                oracle.next_range(-100, 101);
                oracle.next_range(0, 100);
                oracle.next_range(50, 90);
                oracle.next_max(2);
            }
            for _ in 0..20 {
                oracle.next_max(5);
            }
            assert_eq!(rng.peek(), oracle.peek(), "refused play consumes no pitch draw");
        }

        // The 521 arm is gated identically (`:37731`): center (130, 130),
        // camera 2570 px away → refused, and under the menu ctx the tick is
        // otherwise draw-free (the dust internals are skipped).
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(521);
        let mut npcs = [squidhead(100.0, 100.0)];
        npcs[0].ai[0] = 9.0;
        let mut env = Style86Env {
            world: &w,
            players: &players,
            ticker: 0,
            dust: &mut pool,
            dust_ctx: &c,
            rng: &mut rng,
            listener: Some(crate::sound::Listener {
                camera_center: (2700.0, 112.0),
                ..base
            }),
        };
        let out = style86_step(&mut npcs, 0, &[521], &mut env);
        assert!(!out.sound_item8, "521 refused play queues no cue");
        assert_eq!(rng, UnifiedRandom::new(521), "521 refused play consumes no draw");
    }
}
