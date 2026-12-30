//! The aiStyle-75 family — the mount/rider machine (`NPC.AI()`'s
//! `else if (this.aiStyle == 75)` arm, `NPC.cs:35877-36460`). S1-D-3,
//! aiStyle-75 round, CODE-ONLY MODE (no compiler invoked; the witness
//! tests below are written, not run).
//!
//! ## Census
//!
//! `this.aiStyle = 75;` across `NPC.cs` returns exactly SIX hits — the
//! family is:
//! * ScutlixRider **390** (`SetDefaults` `NPC.cs:14006-14018`: 18×40,
//!   dmg 65, def 30, 350 HP, value 1200, npcSlots 0.5),
//! * MartianSaucer **392**, the shell (`:14033-14050`: 150×80, dmg 50,
//!   def 100, 100 HP, kb 0, noGravity/noTileCollide, dontTakeDamage,
//!   netAlways),
//! * MartianSaucerTurret **393** (`:14051-14067`: 40×16, dmg 60, def 20,
//!   5000 HP, npcSlots 1),
//! * MartianSaucerCannon **394** (`:14068-14084`: 46×36, dmg 60, def 20,
//!   3500 HP),
//! * FlyingDutchmanCannon **492** (`:14688-14705`: 30×30, dmg 30, def 20,
//!   2000 HP, `hide = true`),
//! * DrakomireRider **416** (`:15371-15382`: 18×40, dmg 80, def 28,
//!   800 HP, kb 0.2).
//!
//! The saucer CORE 395 rides aiStyle **76** (`:14085-14103`, dispatch
//! `:36461`) — out of this arm's scope (the port's `update_saucer_core`).
//! The `Projectile.cs` `aiStyle = 75` rows are the projectile space
//! (S1-D-4's territory), not NPC kinds. `npc/data.rs:1994-1995` already
//! claims style 75 for exactly these six port kinds.
//!
//! ## The machine
//!
//! Every member is a RIDER: it resolves a host slot from `ai[0]`
//! (`(int)this.ai[0]` → `Main.npc[slot]`), and when the host is alive
//! with the right type it snaps onto the host's `Center` (float halves,
//! `Entity.cs:50-55`: `(float)width / 2f`) with the per-kind offset
//! (`NPC.cs:36039-36052`; the rider's own `position -= width / 2` /
//! `height / 2` stays INTEGER — `width`/`height` are `int`), mirrors
//! `gfxOffY`/`direction`/`spriteDirection`, and runs
//! its own weapon block off the host's state. The 390/416 riders spawn
//! their own carrier on the first tick (`localAI[0]` latch, `:35884-
//! 35890`/`:35901-35907`); when the carrier is gone they `Transform`
//! (390 → 382 RayGunner, 416 → 518 SolarSpearman, `:36446-36453`); any
//! other member with a dead host dies (`life = 0` + `HitEffect` +
//! deactivate, `:36454-36459`): the `HitEffect()` draws (the 392/393/394
//! 30×228 burst + the 393/394 gore kicks, the 492 7×31 burst + 10-gore
//! scatter) run IN-ARM on the slot's stream (audit 4 p01625 c11362).
//!
//! Per-kind weapon blocks (all inside the `num1055 != -1` ride):
//! * **390** (`:36053-36131`): the `timeLeft`/`velocity`/`target`
//!   mirrors, the 60/−60 fire cycle (`justHit` → −30), the CanHit +
//!   700-px + direction-match fire gate — the 438 ray (30 dmg, 7 speed)
//!   from `Center − UnitY·4` with the ±50 / ×(0.8..1.2) aim jitters —
//!   else the idle octant (`ai[2]` 1..5) with the ×0.5 X damp.
//! * **492** (`:36132-36201`): the 240-tick reload (`ai[3]`), the
//!   `ai[3] == 2` one-shot `TargetClosest(faceTarget: false)`, the
//!   CanHit-gated 240 shell (×14 aim, −5 Y) and the eight-ray closest-
//!   probe aim (`ai[2]` 1..8, the `spriteDirection == 1` → `9 − x`
//!   flip), no-sight → `ai[2] = 0`.
//! * **394** (`:36202-36230`): the core's `ai[3]` mirror, the 440..580
//!   window every 20 ticks → the 448 missile (8 speed, ±π/8 jitter,
//!   `side·36 + 8Y` muzzle, `ai1 = 20` arming delay) + Item39.
//! * **393** (`:36231-36276`): the 280..420 window every 6 ticks → the
//!   449 ray (16 speed, ±π/24 jitter around `ai[2]`) + Item12; outside
//!   the window a per-tick `TargetClosest(false)` + the Y-clamped aim
//!   rotation.
//! * **392** (`:36277-36444`): the phase-0 20..260 window's entry-tick
//!   447 deathray (`ai0 = whoAmI + 1`) + Item12; the missile battery —
//!   four emitters gated by the crew slots' aliveness (`localAI[0..3]`),
//!   each rolling `Next(maxValue4/5)` with the phase/window table
//!   (phase 2 → 120/120, 280..400 → 60/90, 440..580 → 90/60, else
//!   1000/1000); the four dead-crew dust emitters (`Next(8)` gates,
//!   dust 31/228). The mount half (`:35916-35990`) also runs the PHASE
//!   BRIDGE: crew all dead + the core in `[0, 1)` → the core's `ai[0]`
//!   = 3 (classic) / 1 (expert), and the `ai[3] % 200 == 0` crew
//!   netUpdate marks.
//!
//! ## RNG order (by construction)
//!
//! Every `Main.rand` draw the arm makes is consumed here, in C# textual
//! order, on the caller's stream:
//! 1. 390 fire (`:36083-36086`): `Next(-50,51)` ×2 then
//!    `Next(80,121)` ×2 — four draws, only on the fire tick.
//! 2. 394 shot (`:36222`): ONE `NextDouble` (the ±π/8 jitter).
//! 3. 393 shot (`:36268`): ONE `NextDouble` (the ±π/24 jitter).
//! 4. 392 battery (`:36360/:36372/:36388/:36400`): one
//!    `Next(maxValue4/5)` per LIVE-flag emitter, in the order
//!    turret-left, turret-right, cannon-left, cannon-right; a hit then
//!    draws `NextDouble` (velocity X), `NextDouble` (rotation),
//!    `Next(50,70)`/`Next(30,60)` (muzzle X), `Next(30,45)`/
//!    `Next(-30,-10)` (muzzle Y) — `:36364-36367` etc.
//! 5. 392 dust (`:36413-36444`): one `Next(8)` per dead-crew flag; a
//!    hit draws `Next(50,70)`/`Next(30,60)` + `Next(15,30)`/
//!    `Next(-30,-10)` (position), `Next(4)` (the 31-vs-228 pick), the
//!    `Dust.NewDust` internals (consumed by the REAL
//!    `DustPool::new_dust`, `Dust.cs:75-256` — including the type-228
//!    `Next(-10,6)` tweak), then the velocity `NextDouble` pair
//!    (`:36416` etc). The velocity writes land on the returned slot
//!    EVEN when it is the 6000 sentinel (`Main.dust[6000]` — the C#
//!    writes it and the draws happen regardless).
//! 6. orphan-death `HitEffect()` (`:36457`, default hitDirection 0): the
//!    saucer family's `life <= 0` arm (`NPC.cs:85665-85701`) — 30 ×
//!    dust-228 `Dust.NewDust(position, w, h, 228, 0, -1.5)` then the
//!    scale-0.5 overwrite, then for 393/394 one gore's `NewGore` kicks
//!    (`Next(10,31)`, `Next(-20,21)`); the 492 arm
//!    (`NPC.cs:84819-84836`) — 7 × dust-31 (alpha 100, scale 1.5,
//!    velocity ×1.4), then 10 × (`Next(61, 64)` + the two `NewGore`
//!    kicks + the rotation `NextDouble`). The gore BODIES are the
//!    cosmetic skip; the `hit_effect_inline_done` latch keeps the
//!    tick-tail death pass from replaying the lane.
//!
//! The arm's `SoundEngine.PlaySound(Item12/Item39)` cues ride
//! [`Style75Out::sounds`]; every play's case-2 `Main.rand.Next(-6, 7)`
//! pitch roll (`LegacySoundPlayer.cs:632` via `sound::item_use_case2`)
//! is consumed IN-STEP at the C# call position and returned aligned on
//! [`Style75Out::sound_pitches`] (audit 4 p00964 c25751): the caller
//! replays that roll through `Audio::play_npc_item_cue_prepitched` so no
//! second pitch draw lands after the arm's dust draws. The roll is taken
//! only past the `LegacySoundPlayer.PlaySound` volume/attenuation gate
//! (`:369-436`) when [`Style75Ctx::listener`] is set (audit 4 p00372
//! c11333/c11334): muted, server, loading or >= 2500 px from the camera
//! centre draws nothing, matching C#.
//! `TargetClosest` is the deterministic Manhattan scan
//! (`npc_target::target_closest`, S1-D-3p) — no draws.
//! `NewNPC`/`Transform`/`DiscourageDespawn` draw nothing.
//!
//! ## Wiring seams (WIRED — `task/S1-D-3-wire-saucer`, code-only)
//!
//! The live `npc.rs::update_scutlix_rider` / `update_saucer_mount` /
//! `update_solar_drakomire_rider` stand-ins are RETIRED; the aiStyle-75
//! axis claim routes the six kinds to this `style75_step`: the SIM runs
//! it as a pooled arm in `world_sim/npcs.rs`'s tick closure over the
//! slot-aligned `App::npcs` on the `UpdateNPCs` stream (draining
//! `Style75Out` there), and a bare `update_rng` caller rides
//! `Npc::update_rng_style75_solo` over a one-slot pool. The carrier-link
//! pre-pass writes the slot-aligned `ai[0]` host links + the shell's
//! `local_ai[0..3]` crew slots each tick (the port's nearest-living-kind
//! stand-in for the C# index links).
//! Seams:
//! * The pool is slot-aligned (`npcs[me]` is `Main.npc[whoAmI]`, the
//!   `npc_ai_style37.rs` convention); `ai[0]`/`localAI[i]` index it
//!   directly. The live sim's uid links are the wiring caller's
//!   translation. `active` ≈ `hp > 0` (the style37 orphan stand-in).
//! * `Main.rand.Next(8)` dust gates STILL roll on a `netMode == 1` client
//!   (they sit outside the battery's `Main.netMode != 1` blocks in C#);
//!   only the projectile/jitter draws inside those blocks are skipped.
//! * `Main.netMode` rides [`Style75Ctx::net_mode`]: a client (`1`) skips
//!   all eleven `Main.netMode != 1` blocks (the 390/416 spawns, the 392
//!   phase bridge, the 492 240 shell, the 394/393/392 projectile + jitter
//!   draws and the 392 battery inner draws), while the `PlaySound` cues
//!   and their pitch rolls stay outside the gate.
//! * The 390/416 first-tick carrier spawn: the C# writes
//!   `ai[0] = NewNPC(...)` synchronously and falls through to the
//!   `num1120 != -1` ride block the SAME tick — spawn tick snaps, mirrors
//!   and increments `ai[1]` (`NPC.cs:35884-35914`, ride `:36035-36052`).
//!   The sim's aiStyle-75 arm pre-spawns the 391/415 into the pool before
//!   `style75_step`, links `carrier_uid` and writes the slot-aligned
//!   `ai[0]`, so the host check and ride run on the latch tick (audit 4
//!   p00371 c11326-c11331). The request still rides
//!   [`Style75Out::spawn_carrier`] for callers that could not pre-spawn
//!   (the solo one-slot pool), which keep the documented one-tick fold
//!   (a04-s126-3 / a09-091). `NewNPC` places by `Bottom = (X, Y)`
//!   (`NPC.cs:81749`).
//! * `Transform(382/518)` rides [`Style75Out::transform`]: the caller
//!   runs `NPC.Transform` (`NPC.cs:82064-82125` — the bottom-anchored
//!   reposition, `SetDefaults`, `TargetClosest`, the
//!   `life·lifeMax/oldLifeMax` rescale floored at 1, the ai clears).
//! * `DiscourageDespawn(60)` (`NPC.cs:7292-7299`) maps to
//!   `despawn_timer < 60 → 60`; the `despawnEncouraged = false` half
//!   has no port field (the port's `despawn_timer` is the only
//!   despawn state). The `timeLeft = host.timeLeft` mirrors copy
//!   `despawn_timer` raw.
//! * The orphan death runs `HitEffect()` IN-ARM (its dust is spawned for
//!   real, its gore draws are burned stream-only — cosmetic skip, the
//!   style83 tablet precedent — and `Npc::hit_effect_inline_done`
//!   suppresses the tick-tail replay), then sets `hp = 0` +
//!   [`Style75Out::died`]; the caller still owes the deactivation (the
//!   style72 pop precedent).
//!
//! See docs/ANALYSIS.md "The mount machine (S1-D-3 aiStyle-75, code-only)"
//! and "The saucer wiring (S1-D-3-wire-saucer, code-only)".

use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

use crate::npc::{HostileShotAi, Npc, NpcKind};
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};

/// The arm's per-tick inputs the port's `Npc` does not carry.
#[derive(Clone, Copy, Debug)]
pub struct Style75Ctx {
    /// `NPC.difficulty` (`NPC.cs:6549`, 1 = Classic, 2 = Expert,
    /// 3 = Master; `GameDifficultyLevel.cs:7-11`).
    pub difficulty: f32,
    /// `Main.expertMode` — the 392 phase bridge's expert arm
    /// (`NPC.cs:35972-35987`).
    pub expert: bool,
    /// `this.justHit` — the 390 fire-cycle interrupt (`:36062-36065`).
    pub just_hit: bool,
    /// `Main.EverLastingTicker` for the `TargetClosest` stamp.
    pub ticker: u64,
    /// `Main.Camera.Center` + the volume sliders the in-step
    /// `LegacySoundPlayer.PlaySound` gate reads (`:369-436`, via
    /// `sound::play_sound(2, (int)x, (int)y, listener, 1.0)` — the same
    /// walk the playing drain re-runs in `play_item_style`): a muted,
    /// server, loading or >= `SoundAttenuationDistance` (2500 px) cue
    /// returns BEFORE the case-2 pitch switch and draws NO `Next(-6, 7)`.
    /// `None` is a headless caller without the audio state (solo tests):
    /// its roll is taken unconditionally (audit 4 p00372 c11333/c11334).
    pub listener: Option<crate::sound::Listener>,
    /// `Main.netMode` (0 SP / 1 client / 2 host). The arm's eleven
    /// `Main.netMode != 1` gates (`NPC.cs:35884, 35901, 35928, 36160,
    /// 36219, 36265, 36296, 36362, 36374, 36390, 36402`): the 390/416
    /// carrier spawns, the 392 phase bridge, the 492 240 shell, the
    /// 394/393/392 projectile spawns (+ their jitter draws) and the 392
    /// battery 450 inner draws. The paired `PlaySound` cues/pitch rolls
    /// stay outside the gate, matching C#.
    pub net_mode: i32,
}

/// The arm's side effects beyond the NPC pool state.
#[derive(Clone, Debug, Default)]
pub struct Style75Out {
    /// The `Projectile.NewProjectile` requests in C# order (the
    /// `HostileShotAi` shape carries the trailing `ai0`/`ai1`).
    pub shots: Vec<HostileShotAi>,
    /// `SoundEngine.PlaySound(SoundID.Item12/Item39, pos)` —
    /// `(style, x, y)`; the pitch roll rides [`Style75Out::sound_pitches`].
    /// `SoundID.Item12 = (2, 12)` (`ID/SoundID.cs:438`),
    /// `Item39 = (2, 39)` (`:492`).
    pub sounds: Vec<(i32, f32, f32)>,
    /// The case-2 `Main.rand.Next(-6, 7)` pitch roll consumed IN-STEP at
    /// each `PlaySound` site (aligned with [`Style75Out::sounds`]; audit 4
    /// p00964 c25751): the caller replays the roll through
    /// `Audio::play_npc_item_cue_prepitched` instead of drawing a second
    /// pitch after the arm's dust draws.
    pub sound_pitches: Vec<i32>,
    /// The 390/416 first-tick carrier spawn: `(type, x, y)` — the
    /// truncated centre (`NewNPC`'s `(int)Center.X/Y`), Bottom-placed.
    pub spawn_carrier: Option<(i32, f32, f32)>,
    /// The carrier-gone `Transform(newType)` request (382 / 518).
    pub transform: Option<i32>,
    /// The orphan death (`:36456-36458`): `hp` is already 0 and the
    /// `HitEffect()` draws ran in-arm (`Npc::hit_effect_inline_done`);
    /// `active = false` also sets `Npc::moon_despawn_kill` so the death
    /// pass skips the checkDead suite.
    pub died: bool,
}

/// The `this.type` of a pool NPC for the family's host checks — the
/// six riders plus the four hosts (391 Scutlix, 415 Drakomire, 395
/// saucer core, 491 Dutchman) and the two Transform targets. Explicit
/// rows (the `npc_ai_style37.rs::family_type` precedent) — the port's
/// internal protocol ids (`npc/data.rs::to_u16`) are NOT these.
fn pool_type(n: &Npc) -> Option<i32> {
    Some(match n.kind {
        NpcKind::ScutlixRider => 390,
        NpcKind::Scutlix => 391,
        NpcKind::MartianSaucer => 392,
        NpcKind::MartianSaucerTurret => 393,
        NpcKind::MartianSaucerCannon => 394,
        NpcKind::MartianSaucerCore => 395,
        NpcKind::SolarDrakomire => 415,
        NpcKind::SolarDrakomireRider => 416,
        NpcKind::FlyingDutchman => 491,
        NpcKind::FlyingDutchmanCannon => 492,
        NpcKind::RayGunner => 382,
        NpcKind::SolarSpearman => 518,
        _ => return None,
    })
}

/// `Main.npc[slot].active && type == want` — the `active` ≈ `hp > 0`
/// stand-in (module docs). The C# indexes without a bounds check; the
/// port `.get()`s (an out-of-range slot is "no host", the style72
/// defensive seam).
fn host_is(npcs: &[Npc], slot: i32, want: i32) -> bool {
    slot >= 0
        && npcs
            .get(slot as usize)
            .map_or(false, |n| n.hp > 0 && pool_type(n) == Some(want))
}

/// `Entity.Center` (`Entity.cs:50-55`):
/// `new Vector2(position.X + (float)width / 2f, position.Y + (float)height / 2f)`
/// — FLOAT half-extents, not the integer `width / 2`.
fn center(n: &Npc) -> Vec2 {
    let (w, h) = n.size();
    Vec2::new(n.x + w * 0.5, n.y + h * 0.5)
}

/// `Player.Center` — the same inherited `Entity.Center` float halves
/// (`Entity.cs:50-55`; the stock 20×42 box gives 10/21).
fn player_center(p: &TargetCandidate) -> Vec2 {
    Vec2::new(p.x + p.width as f32 * 0.5, p.y + p.height as f32 * 0.5)
}

/// The inactive `Main.player[255]` dummy (`npc_target::NO_TARGET`) an
/// absent slot reads as — the C# `Main.player` is a fixed 256-slot array
/// (`Main.cs:1834`), never empty.
static STYLE75_NO_TARGET: TargetCandidate = NO_TARGET;

/// The `Main.player[this.target]` read. An absent slot (or an empty
/// `players` slice) falls back to the inactive dummy (`npc_target.rs:63-69`),
/// matching the C# fixed-array read; it never indexes `players[0]`.
fn target_player<'a>(players: &'a [TargetCandidate], target: i32) -> &'a TargetCandidate {
    players.get(target as usize).unwrap_or(&STYLE75_NO_TARGET)
}

/// XNA `Vector2.Length()` — `(float)Math.Sqrt((double)(X·X + Y·Y))`.
fn length(v: Vec2) -> f32 {
    ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32
}

/// XNA `Vector2.Distance(a, b)`.
fn distance(a: Vec2, b: Vec2) -> f32 {
    length(a - b)
}

/// XNA `Vector2.Normalize` — the RECIPROCAL-FIRST order
/// (`num = 1f / sqrt(...)` then the two multiplies; a zero vector
/// yields NaN components, which the arm's `IsNaN` guards read).
fn normalize(v: Vec2) -> Vec2 {
    let inv = 1.0f32 / length(v);
    Vec2::new(v.x * inv, v.y * inv)
}

/// `Utils.RotatedBy` (`Utils.cs:1675-1684`, centre = zero): the cos/sin
/// run in DOUBLE then cast to f32; the result accumulates `x·c − y·s`
/// / `x·s + y·c` in that order.
fn rotated_by(v: Vec2, radians: f64) -> Vec2 {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// `Utils.ToRotationVector2` (`Utils.cs:1665-1668`): `(cos f, sin f)`
/// in double, cast to f32.
fn to_rotation_vector2(f: f32) -> Vec2 {
    Vec2::new((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `Utils.ToRotation` (`Utils.cs:1655-1658`): `(float)Atan2(Y, X)`.
fn to_rotation(v: Vec2) -> f32 {
    (v.y as f64).atan2(v.x as f64) as f32
}

/// `NPC.GetAttackDamage_ForProjectiles` (`NPC.cs:7052-7055`):
/// `(int)Utils.Remap(difficulty, Classic, Expert, normal, expert)` —
/// the clamped lerp (`Utils.cs:345-348` → `GetLerpValue` `:315-343`,
/// `MathHelper.Lerp` = `a + (b − a)·t`). Classic = 1, Expert = 2; a
/// Master difficulty clamps to the expert value.
fn attack_damage_for_projectiles(difficulty: f32, normal: f32, expert: f32) -> i32 {
    let t = if difficulty < 1.0 {
        0.0
    } else if difficulty > 2.0 {
        1.0
    } else {
        (difficulty - 1.0) / (2.0 - 1.0)
    };
    (normal + (expert - normal) * t) as i32
}

/// One `LegacySoundPlayer.PlaySound` case-2 pitch draw for an Item12 / Item39
/// play (`SoundID.Item12 = (2, 12)`, `ID/SoundID.cs:438`;
/// `Item39 = (2, 39)`): both take the default arm of the pitch switch
/// (`LegacySoundPlayer.cs:610-634`, `:631-633`), consuming ONE
/// `Main.rand.Next(-6, 7)` on the caller's `UpdateNPCs` stream. The switch
/// runs INSIDE `if (flag)` only after the `:369-436` volume/attenuation walk
/// passed: `Main.soundVolume == 0`, `isGeneratingOrLoadingWorld`,
/// `netMode == 2` or a play position >= `SoundAttenuationDistance` (2500 px)
/// from `Main.Camera.Center` returns null BEFORE the draw (C# draws 0
/// there). `listener: Some(l)` re-runs that gate with the same truncating
/// call as the drain (`SoundEngine.cs:88-91`); `None` is a headless caller
/// without the audio state (solo tests) and rolls unconditionally. The
/// stateful playback stays deferred on [`Style75Out::sounds`]; only the RNG
/// draw is consumed here (audit 4 p00372 c11333/c11334).
fn item_pitch_draw(
    rng: &mut UnifiedRandom,
    listener: Option<crate::sound::Listener>,
    x: f32,
    y: f32,
) -> i32 {
    if let Some(l) = listener {
        if crate::sound::play_sound(2, x.trunc(), y.trunc(), l, 1.0).is_none() {
            return 0;
        }
    }
    rng.next_range(-6, 7)
}

/// `NPC.DiscourageDespawn(60)` (`NPC.cs:7258-7265`): raise `timeLeft`
/// to at least 60. The `despawnEncouraged = false` half has no port
/// field (module docs).
fn discourage_despawn(n: &mut Npc) {
    if n.despawn_timer < 60 {
        n.despawn_timer = 60;
    }
}

/// `Math.Sign(float)` — 0 at zero (Rust's `signum` returns 1 for +0.0).
fn math_sign(x: f32) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

/// One fixed step of the aiStyle-75 arm (`NPC.cs:35501-36070`), in C#
/// order. `npcs` is the slot-aligned pool, `me` this NPC's slot
/// (`whoAmI`). The caller owns the movement integration after `AI()`
/// (every member is `noTileCollide` except the 390/416 riders, whose
/// ride re-snaps each tick anyway) and drains [`Style75Out`].
pub fn style75_step(
    npcs: &mut [Npc],
    me: usize,
    world: &World,
    players: &[TargetCandidate],
    ctx: &Style75Ctx,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
) -> Style75Out {
    let mut out = Style75Out::default();
    let Some(ty) = pool_type(&npcs[me]) else {
        return out; // no other kind rides aiStyle 75
    };
    if !matches!(ty, 390 | 392 | 393 | 394 | 416 | 492) {
        return out; // a host kind (391/395/491/...) — not a rider
    }
    // `:35503-35505` — num1055 (the host slot), vector132 (the ride
    // offset), num1056 (the cannon's forced sprite side).
    let mut num1055: i32 = -1;
    let mut vector132 = Vec2::ZERO;
    let mut num1056: i32 = 0;
    // `:35506-35522` — the 390 ScutlixRider (its own `if`, not part of
    // the 416 chain below).
    if ty == 390 {
        let mut spawn_requested = false;
        // A03-0076 / `NPC.cs:35884`: `if (localAI[0] == 0f && Main.netMode != 1)`.
        if npcs[me].local_ai[0] == 0.0 && ctx.net_mode != 1 {
            // `:35884-35897` — the one-time carrier spawn. The caller
            // 391 and writes `ai[0]` synchronously (the C# `NewNPC`
            // fall-through), so the host check below rides the fresh
            // carrier THIS tick (audit 4 p00371 c11326-c11331); when the
            // request is not yet honoured (solo one-slot pool) the
            // documented one-tick fold returns after the request.
            npcs[me].local_ai[0] = 1.0;
            let c = center(&npcs[me]);
            out.spawn_carrier = Some((391, c.x.trunc(), c.y.trunc()));
            npcs[me].net_update = true;
            spawn_requested = true;
        }
        let num1058 = npcs[me].ai[0] as i32;
        if host_is(npcs, num1058, 391) {
            discourage_despawn(&mut npcs[me]);
            num1055 = num1058;
            vector132 = Vec2::new(0.0, -14.0); // UnitY * -14f (:35520)
        } else if spawn_requested {
            return out;
        }
    }
    // `:35523-35658` — the 416/392/393/394/492 else-if chain.
    if ty == 416 {
        let mut spawn_requested = false;
        // A03-0076 / `NPC.cs:35901`: `if (localAI[0] == 0f && Main.netMode != 1)`.
        if npcs[me].local_ai[0] == 0.0 && ctx.net_mode != 1 {
            // `:35901-35914` — the Drakomire spawn; the caller's
            // synchronous `ai[0] = NewNPC(...)` lets the host check and
            // ride block run this same tick (audit 4 p00371
            // c11326-c11331), else the one-tick fold.
            npcs[me].local_ai[0] = 1.0;
            let c = center(&npcs[me]);
            out.spawn_carrier = Some((415, c.x.trunc(), c.y.trunc()));
            npcs[me].net_update = true;
            spawn_requested = true;
        }
        let num1060 = npcs[me].ai[0] as i32;
        if host_is(npcs, num1060, 415) {
            discourage_despawn(&mut npcs[me]);
            num1055 = num1060;
            // `:35537` — (-carrier.spriteDirection * 10, -30).
            let sd = npcs[num1060 as usize].sprite_dir;
            vector132 = Vec2::new(-(sd as f32) * 10.0, -30.0);
        } else if spawn_requested {
            return out;
        }
    } else if ty == 392 {
        let num1061 = npcs[me].ai[0] as i32;
        if host_is(npcs, num1061, 395) {
            discourage_despawn(&mut npcs[me]);
            num1055 = num1061;
            // `:35547-35551` — UnitY·2 × core.scale, rotated by the
            // core's rotation; the shell tilts with it.
            let core = &npcs[num1061 as usize];
            vector132 = Vec2::new(0.0, 2.0) * core.scale;
            let rot = core.rotation;
            vector132 = rotated_by(vector132, rot as f64);
            npcs[me].rotation = rot;
            // `:35552-35613` — the PHASE BRIDGE (`Main.netMode != 1`,
            // A03-0076 / `NPC.cs:35928`: a client skips the whole block).
            if ctx.net_mode != 1 {
                // flag80: the core is in [0, 1) AND no crew member lives.
                let core = &npcs[num1061 as usize];
                let mut flag80 = !(core.ai[0] >= 1.0 || core.ai[0] < 0.0);
                if flag80 {
                    for k in 0..2 {
                        let slot = npcs[me].local_ai[k] as i32;
                        if host_is(npcs, slot, 393) {
                            flag80 = false;
                        }
                    }
                    for k in 2..4 {
                        let slot = npcs[me].local_ai[k] as i32;
                        if host_is(npcs, slot, 394) {
                            flag80 = false;
                        }
                    }
                }
                // `:35576-35593` — the %200 crew netUpdate marks.
                let core = &npcs[num1061 as usize];
                if core.ai[3] % 200.0 == 0.0 && core.ai[0] != 1.0 {
                    for k in 0..2 {
                        let slot = npcs[me].local_ai[k] as i32;
                        if host_is(npcs, slot, 393) {
                            npcs[slot as usize].net_update = true;
                        }
                    }
                    for k in 2..4 {
                        let slot = npcs[me].local_ai[k] as i32;
                        if host_is(npcs, slot, 394) {
                            npcs[slot as usize].net_update = true;
                        }
                    }
                    npcs[me].net_update = true;
                }
                // `:35594-35612` — crew all dead → the core opens.
                if flag80 {
                    let core = &mut npcs[num1061 as usize];
                    core.ai[0] = if ctx.expert { 1.0 } else { 3.0 };
                    core.ai[1] = 0.0;
                    core.ai[2] = 0.0;
                    core.ai[3] = 0.0;
                    core.net_update = true;
                }
            }
        }
    } else if ty == 393 {
        let num1067 = npcs[me].ai[0] as i32;
        if host_is(npcs, num1067, 395) {
            discourage_despawn(&mut npcs[me]);
            num1055 = num1067;
            // `:35623-35627` — UnitY·29 ± UnitX·60 (the ai[1] seat).
            let side = if npcs[me].ai[1] == 1.0 { 1.0 } else { -1.0 };
            let core = &npcs[num1067 as usize];
            vector132 = (Vec2::new(0.0, 29.0) + Vec2::new(side * 60.0, 0.0)) * core.scale;
            let rot = core.rotation;
            vector132 = rotated_by(vector132, rot as f64);
            npcs[me].rotation = rot;
        }
    } else if ty == 394 {
        let num1069 = npcs[me].ai[0] as i32;
        if host_is(npcs, num1069, 395) {
            discourage_despawn(&mut npcs[me]);
            num1055 = num1069;
            // `:35637-35642` — UnitY·−13 ± UnitX·49; num1056 = the seat
            // side (the cannon's sprite faces outward, not the core's).
            let side = if npcs[me].ai[1] == 1.0 { 1.0 } else { -1.0 };
            let core = &npcs[num1069 as usize];
            vector132 = (Vec2::new(0.0, -13.0) + Vec2::new(side * 49.0, 0.0)) * core.scale;
            let rot = core.rotation;
            vector132 = rotated_by(vector132, rot as f64);
            npcs[me].rotation = rot;
            num1056 = if npcs[me].ai[1] == 1.0 { 1 } else { -1 };
        }
    } else if ty == 492 {
        let num1071 = npcs[me].ai[0] as i32;
        if host_is(npcs, num1071, 491) {
            discourage_despawn(&mut npcs[me]);
            num1055 = num1071;
            // `:35652-35656` — ((−122 + 68·ai[1]) × the ship's facing
            // flip, −6) × scale, rotated.
            let ship = &npcs[num1071 as usize];
            let flip = if ship.sprite_dir != 1 { 1.0 } else { -1.0 };
            vector132 =
                Vec2::new((-122.0 + 68.0 * npcs[me].ai[1]) * flip, -6.0) * ship.scale;
            let rot = ship.rotation;
            vector132 = rotated_by(vector132, rot as f64);
            npcs[me].rotation = rot;
        }
    }
    if num1055 == -1 {
        // `:36056-36069` — the carrier-gone fallbacks.
        if ty == 390 {
            out.transform = Some(382); // Transform(382) (:36058)
        } else if ty == 416 {
            out.transform = Some(518); // Transform(518) (:36062)
        } else {
            // `:36456-36458` — `life = 0; HitEffect(); active = false;`.
            // `HitEffect()` runs synchronously here with its default
            // `hitDirection = 0`, so the `life <= 0` body burns its draws
            // IN-ARM on this slot's stream (audit 4 p01625 c11362; the
            // style83-orphan precedent): later slots in the tick see the
            // post-hit RNG state, and the tick-tail death pass must not
            // replay the lane.
            let (w, h) = npcs[me].size();
            let pos = Vec2::new(npcs[me].x, npcs[me].y);
            npcs[me].hp = 0; // life = 0; HitEffect(); active = false.
            if ty == 492 {
                // `NPC.cs:84819-84836` — the Dutchman cannon: 7 × dust-31
                // (alpha 100, scale 1.5, velocity ×1.4), then 10 gores of
                // `Next(61, 64)` at position with zero velocity: per gore
                // `NewGore`'s two kicks (`Gore.cs:1401-1402`) then the
                // post-write `NextDouble` rotation.
                for _ in 0..7 {
                    let idx = dust.new_dust(
                        rng,
                        dust_ctx,
                        world,
                        pos,
                        w as i32,
                        h as i32,
                        31,
                        0.0,
                        0.0,
                        100,
                        Color::default(),
                        1.5,
                    );
                    dust.slot_mut(idx).velocity *= 1.4;
                }
                for _ in 0..10 {
                    let _gore_type = rng.next_range(61, 64);
                    let _vy = rng.next_range(10, 31); // NewGore default block
                    let _vx = rng.next_range(-20, 21);
                    let _rot = rng.next_double(); // `:84834` rotation
                }
            } else {
                // `NPC.cs:85665-85701` — the saucer parts (392/393/394):
                // 30 × dust-228 at `(-1.5 * hitDirection, -1.5)` = (0, -1.5)
                // with the scale = 0.5 overwrite, then `Center`'s gore: the
                // 393 turret's 616 / the 394 cannon's 617 (392 spawns none).
                for _ in 0..30 {
                    let idx = dust.new_dust(
                        rng,
                        dust_ctx,
                        world,
                        pos,
                        w as i32,
                        h as i32,
                        228,
                        0.0,
                        -1.5,
                        0,
                        Color::default(),
                        1.0,
                    );
                    dust.slot_mut(idx).scale = 0.5;
                }
                if ty == 393 || ty == 394 {
                    let _vy = rng.next_range(10, 31); // Gore.NewGore kicks
                    let _vx = rng.next_range(-20, 21);
                }
            }
            // The gore BODIES are the documented cosmetic skip (this step
            // carries no gore pool — the style83 tablet precedent): only the
            // RNG draws are burned. The latch stops the tick-tail death pass
            // replaying the dust/gore lane (`npc_death_dust::death_dust_feed`
            // gates 392-395, `npc_hit_effect_c` gates 392-395/492).
            npcs[me].hit_effect_inline_done = true;
            // A02-0063 / `NPC.cs:36456-36458` — `life = 0; HitEffect();
            // active = false;`: `active = false` bypasses checkDead, so the
            // `moon_despawn_kill` flag keeps the death pass from playing
            // the DeathSound, latching noSpawnCycle, rolling loot or
            // reporting an invasion kill (the style92 spelling).
            npcs[me].moon_despawn_kill = true;
            out.died = true;
        }
        return out;
    }
    // `:35659-35676` — the ride. nPC5 = the host.
    let host = num1055 as usize;
    let (hc, h_gfx, h_dir, h_sprite) = {
        let h = &npcs[host];
        (center(h), h.gfx_off_y, h.facing, h.sprite_dir)
    };
    npcs[me].vx = 0.0;
    npcs[me].vy = 0.0;
    let (w, h) = npcs[me].size();
    npcs[me].x = hc.x - (w as i32 / 2) as f32;
    npcs[me].y = hc.y - (h as i32 / 2) as f32;
    npcs[me].x += vector132.x;
    npcs[me].y += vector132.y;
    npcs[me].gfx_off_y = h_gfx;
    npcs[me].facing = h_dir;
    npcs[me].sprite_dir = if num1056 == 0 { h_sprite } else { num1056 };
    // `:35677-35753` — the 390 gunner block.
    if ty == 390 {
        // `:35679-35681` — the timeLeft/velocity/target mirrors.
        npcs[me].despawn_timer = npcs[host].despawn_timer;
        npcs[me].vx = npcs[host].vx;
        npcs[me].vy = npcs[host].vy;
        npcs[me].target = npcs[host].target;
        // `:35682-35689` — the fire cycle.
        if npcs[me].ai[1] < 60.0 {
            npcs[me].ai[1] += 1.0;
        }
        if ctx.just_hit {
            npcs[me].ai[1] = -30.0;
        }
        let p = target_player(players, npcs[me].target);
        let (mw, mh) = npcs[me].size();
        if crate::projectile::can_hit(
            world,
            npcs[me].x,
            npcs[me].y,
            mw,
            mh,
            p.x,
            p.y,
            p.width as f32,
            p.height as f32,
        ) {
            let c = center(&npcs[me]);
            let vector133 = player_center(p) - c;
            let vector134 = normalize(vector133);
            if length(vector133) < 700.0 {
                if npcs[me].ai[1] == 60.0 && math_sign(vector133.x) == npcs[me].facing {
                    // `:35701-35716` — the fire.
                    npcs[me].ai[1] = -60.0;
                    let vector135 = c - Vec2::new(0.0, 4.0);
                    let mut v = player_center(p) - vector135;
                    // The four draws in C# order (:35705-35708).
                    v.x += rng.next_range(-50, 51) as f32;
                    v.y += rng.next_range(-50, 51) as f32;
                    v.x *= rng.next_range(80, 121) as f32 * 0.01;
                    v.y *= rng.next_range(80, 121) as f32 * 0.01;
                    let mut v = normalize(v);
                    if v.x.is_nan() || v.y.is_nan() {
                        v = Vec2::new(0.0, -1.0); // -UnitY (:35712)
                    }
                    v *= 7.0;
                    out.shots.push(HostileShotAi {
                        kind: 438,
                        x: vector135.x,
                        y: vector135.y,
                        vx: v.x,
                        vy: v.y,
                        damage: 30,
                        ai0: 0.0,
                        ai1: 0.0,
                        scale: None,
                    });
                    npcs[me].net_update = true;
                } else {
                    // `:35720-35749` — the idle octant.
                    let old = npcs[me].ai[2];
                    npcs[me].vx *= 0.5;
                    npcs[me].ai[2] = 3.0;
                    if vector134.y.abs() > vector134.x.abs() * 2.0 {
                        npcs[me].ai[2] = if vector134.y > 0.0 { 1.0 } else { 5.0 };
                    } else if vector134.x.abs() > vector134.y.abs() * 2.0 {
                        npcs[me].ai[2] = 3.0;
                    } else if vector134.y > 0.0 {
                        npcs[me].ai[2] = 2.0;
                    } else {
                        npcs[me].ai[2] = 4.0;
                    }
                    if npcs[me].ai[2] != old {
                        npcs[me].net_update = true;
                    }
                }
            }
        }
    }
    // `:35754-35822` — the 492 Dutchman cannon block.
    if ty == 492 {
        npcs[me].despawn_timer = npcs[host].despawn_timer;
        npcs[me].vx = npcs[host].vx;
        npcs[me].vy = npcs[host].vy;
        if npcs[me].ai[3] < 240.0 {
            npcs[me].ai[3] += 1.0;
        }
        if npcs[me].ai[3] == 2.0 {
            // `:35764` — the one-shot retarget (no facing write).
            target_closest(&mut npcs[me], world, players, false, 75, ctx.ticker);
        }
        let p = target_player(players, npcs[me].target);
        let (mw, mh) = npcs[me].size();
        let c = center(&npcs[me]);
        if crate::projectile::can_hit(
            world,
            npcs[me].x,
            npcs[me].y,
            mw,
            mh,
            p.x,
            p.y,
            p.width as f32,
            p.height as f32,
        ) {
            // `:35768` — vector137 is a discarded read in the C#.
            if npcs[me].ai[3] >= 240.0 {
                // `:35771-35785` — the shell shot.
                npcs[me].ai[3] = 0.0;
                let mut v = normalize(player_center(p) - c);
                if v.x.is_nan() || v.y.is_nan() {
                    v = Vec2::new(0.0, 1.0); // +UnitY (:35777)
                }
                v *= 14.0;
                v += Vec2::new(0.0, -5.0);
                // `NPC.cs:36160-36163` — `if (Main.netMode != 1)` wraps
                // ONLY the 240 spawn; the reload reset above and the
                // netUpdate below stay outside the gate.
                if ctx.net_mode != 1 {
                    out.shots.push(HostileShotAi {
                        kind: 240,
                        x: c.x,
                        y: c.y,
                        vx: v.x,
                        vy: v.y,
                        damage: 30,
                        ai0: 0.0,
                        ai1: 0.0,
                        scale: None,
                    });
                }
                npcs[me].net_update = true;
            } else {
                // `:35789-35811` — the eight-ray aim: the CLOSEST of
                // the eight 50-px probes around the cannon.
                let old = npcs[me].ai[2];
                let pc = player_center(p);
                let mut best = 0usize;
                let mut best_d = f32::INFINITY;
                for k in 0..8 {
                    // UnitY.RotatedBy(k * -(float)PI/4) * 50 (:35793).
                    let ang = k as f32 * -(std::f32::consts::PI / 4.0);
                    let probe = c + rotated_by(Vec2::new(0.0, 1.0), ang as f64) * 50.0;
                    let d = distance(probe, pc);
                    if best_d > d {
                        best_d = d;
                        best = k;
                    }
                }
                npcs[me].ai[2] = (best + 1) as f32;
                if npcs[me].sprite_dir == 1 {
                    npcs[me].ai[2] = 9.0 - npcs[me].ai[2];
                }
                if npcs[me].ai[2] != old {
                    npcs[me].net_update = true;
                }
            }
        } else {
            // `:35816-35820` — no sight → the aim clears.
            if npcs[me].ai[2] != 0.0 {
                npcs[me].net_update = true;
            }
            npcs[me].ai[2] = 0.0;
        }
    }
    // `:35823-35850` — the 394 saucer cannon block.
    if ty == 394 {
        // flag81: the core is not in a despawn/vulnerable phase.
        let core = &npcs[host];
        let flag81 = core.hp > 0
            && pool_type(core) == Some(395)
            && core.ai[0] != 1.0
            && core.ai[0] != -1.0
            && core.ai[0] != -2.0;
        npcs[me].despawn_timer = npcs[host].despawn_timer;
        let dmg = attack_damage_for_projectiles(ctx.difficulty, 50.0, 37.0);
        npcs[me].ai[3] = npcs[host].ai[3];
        let t = npcs[me].ai[3];
        if t >= 440.0 && t < 440.0 + 140.0 {
            let rel = t - 440.0;
            if flag81 && rel % 20.0 == 0.0 {
                let c = center(&npcs[me]);
                // `NPC.cs:36219-36226` — `if (Main.netMode != 1)` wraps the
                // jitter NextDouble AND the 448 spawn; the Item39 play
                // below (`:36227`) stays outside the gate.
                if ctx.net_mode != 1 {
                    // `:35842-35845` — the 448 missile, ONE NextDouble.
                    let jitter = (rng.next_double() - 0.5) * 0.7853981852531433;
                    let v = rotated_by(Vec2::new(num1056 as f32, 0.0), jitter) * 8.0;
                    let muzzle = Vec2::new(num1056 as f32 * 36.0, 8.0) + c;
                    out.shots.push(HostileShotAi {
                        kind: 448,
                        x: muzzle.x,
                        y: muzzle.y,
                        vx: v.x,
                        vy: v.y,
                        damage: dmg,
                        ai0: 0.0,
                        ai1: 20.0, // the arming delay (:35845)
                        scale: None,
                    });
                }
                out.sounds.push((39, c.x, c.y)); // Item39 (:36227)
                // `NPC.cs:36227` — the play's case-2 pitch draw fires in
                // the same arm, after the one NextDouble jitter, behind
                // the PlaySound gate (`:369-436`).
                out.sound_pitches
                    .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
            }
        }
    }
    // `:36231-36276` — the 393 saucer turret block.
    if ty == 393 {
        let core = &npcs[host];
        let flag82 = core.hp > 0
            && pool_type(core) == Some(395)
            && core.ai[0] != 1.0
            && core.ai[0] != -1.0
            && core.ai[0] != -2.0;
        npcs[me].despawn_timer = npcs[host].despawn_timer;
        let dmg = attack_damage_for_projectiles(ctx.difficulty, 35.0, 30.0);
        npcs[me].ai[3] = npcs[host].ai[3];
        let t = npcs[me].ai[3];
        let flag83 = t >= 280.0 && t < 280.0 + 140.0;
        if !flag83 {
            // `:36244-36259` — the per-tick aim outside the window.
            target_closest(&mut npcs[me], world, players, false, 75, ctx.ticker);
            let p = target_player(players, npcs[me].target);
            let c = center(&npcs[me]);
            let mut v3 = player_center(p) - c;
            if v3.y < 0.0 {
                v3.y = 0.0; // the turret never aims upward (:36249-36252)
            }
            let mut v3 = normalize(v3);
            if v3.x.is_nan() || v3.y.is_nan() {
                v3 = Vec2::new(0.0, 1.0);
            }
            npcs[me].ai[2] = to_rotation(v3);
        }
        if flag83 {
            let rel = t - 280.0;
            if flag82 && rel % 6.0 == 0.0 {
                let c = center(&npcs[me]);
                // `NPC.cs:36265-36272` — `if (Main.netMode != 1)` wraps the
                // jitter NextDouble AND the 449 spawn; the Item12 play
                // below (`:36273`) stays outside the gate.
                if ctx.net_mode != 1 {
                    // `:36267-36272` — the 449 ray, ONE NextDouble (/3).
                    let jitter = (rng.next_double() - 0.5) * 0.7853981852531433 / 3.0;
                    let v = rotated_by(to_rotation_vector2(npcs[me].ai[2]), jitter) * 16.0;
                    let muzzle = c + v; // vector141 * 1f (:36270)
                    out.shots.push(HostileShotAi {
                        kind: 449,
                        x: muzzle.x,
                        y: muzzle.y,
                        vx: v.x,
                        vy: v.y,
                        damage: dmg,
                        ai0: 0.0,
                        ai1: 0.0,
                        scale: None,
                    });
                }
                out.sounds.push((12, c.x, c.y)); // Item12 (:36273)
                // `NPC.cs:36273` — the play's case-2 default-arm pitch
                // draw (`LegacySoundPlayer.cs:632`, one `Next(-6, 7)`)
                // fires in the same arm, right after the 449 projectile,
                // behind the PlaySound gate (`:369-436`).
                out.sound_pitches
                    .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
            }
        }
    }
    // `:36277-36280` — every non-shell member returns here.
    if ty != 392 {
        return out;
    }
    // `:36281-36444` — the 392 shell's battery.
    let core = &npcs[host];
    let flag84 = core.hp > 0
        && pool_type(core) == Some(395)
        && core.ai[0] != 1.0
        && core.ai[0] != -1.0
        && core.ai[0] != -2.0;
    npcs[me].despawn_timer = npcs[host].despawn_timer;
    let dmg_ray = attack_damage_for_projectiles(ctx.difficulty, 50.0, 50.0);
    npcs[me].ai[3] = npcs[host].ai[3];
    let t = npcs[me].ai[3];
    // `:36289-36302` — the phase-0 deathray window's ENTRY tick.
    if t >= 20.0 && t < 20.0 + 240.0 && npcs[host].ai[0] == 0.0 {
        let rel = t - 20.0;
        if flag84 && rel == 0.0 {
            let c = center(&npcs[me]);
            // `NPC.cs:36296-36300` — `if (Main.netMode != 1)` wraps ONLY
            // the 447 spawn; the Item12 play below stays outside.
            if ctx.net_mode != 1 {
                out.shots.push(HostileShotAi {
                    kind: 447,
                    x: c.x,
                    y: c.y,
                    vx: 0.0,
                    vy: 0.0,
                    damage: dmg_ray,
                    ai0: npcs[me].uid as f32 + 1.0, // stable uid + 1 (:36299)
                    ai1: 0.0,
                    scale: None,
                });
            }
            out.sounds.push((12, c.x, c.y)); // Item12 (:36301)
            // `NPC.cs:36301` — the play's case-2 default-arm pitch
            // draw (`LegacySoundPlayer.cs:632`, one `Next(-6, 7)`)
            // fires in the same arm, right after the 447 projectile and
            // BEFORE the battery rolls (`:36360+`) and dust draws, behind
            // the PlaySound gate (`:369-436`).
            out.sound_pitches
                .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
        }
    }
    // `:36304-36336` — the battery windows + the roll bounds.
    let mut flag85 = false;
    let mut max_value4: i32 = 1000; // the turret-side rolls
    let mut max_value5: i32 = 1000; // the cannon-side rolls
    let dmg_missile = attack_damage_for_projectiles(ctx.difficulty, 30.0, 25.0);
    if npcs[host].ai[0] == 2.0 {
        flag85 = true;
        max_value5 = 120;
        max_value4 = 120;
    }
    if !flag85 {
        flag85 = t >= 280.0 && t < 280.0 + 120.0;
        if flag85 {
            max_value5 = 90;
            max_value4 = 60;
        }
    }
    if !flag85 {
        flag85 = t >= 440.0 && t < 440.0 + 140.0;
        if flag85 {
            max_value5 = 60;
            max_value4 = 90;
        }
    }
    // `:36337-36356` — the four crew-aliveness flags (true = the slot
    // is DEAD/absent → that emitter fires).
    let flag86 = !host_is(npcs, npcs[me].local_ai[0] as i32, 393);
    let flag87 = !host_is(npcs, npcs[me].local_ai[1] as i32, 393);
    let flag88 = !host_is(npcs, npcs[me].local_ai[2] as i32, 394);
    let flag89 = !host_is(npcs, npcs[me].local_ai[3] as i32, 394);
    // `:36357-36384` — the turret-side (downward) emitters.
    if flag84 && flag85 {
        if flag86 && rng.next_max(max_value4) == 0 {
            let c = center(&npcs[me]);
            // `NPC.cs:36362-36369` — `if (Main.netMode != 1)` wraps the
            // velocity/muzzle draws and the 450 spawn; the gate roll above
            // and the Item39 play below (`:36370`) stay outside.
            if ctx.net_mode != 1 {
                // `:36364-36367` — velocity X draw FIRST, then the
                // rotation draw, then the two muzzle draws.
                let vx = -1.0 * rng.next_double() as f32 * 3.0;
                let jitter = (rng.next_double() - 0.5) * 0.7853981852531433;
                let v = rotated_by(Vec2::new(vx, 1.0), jitter) * 3.0;
                let muzzle = c
                    + Vec2::new(-(rng.next_range(50, 70) as f32), 0.0)
                    + Vec2::new(0.0, rng.next_range(30, 45) as f32);
                out.shots.push(HostileShotAi {
                    kind: 450,
                    x: muzzle.x,
                    y: muzzle.y,
                    vx: v.x,
                    vy: v.y,
                    damage: dmg_missile,
                    ai0: 0.0,
                    ai1: 0.0,
                    scale: None,
                });
            }
            out.sounds.push((39, c.x, c.y)); // Item39 (:36370)
            // `NPC.cs:36370` — the case-2 pitch draw (`:632`) runs inside
            // the same arm, before the next gate and the dust block, behind
            // the PlaySound gate (`:369-436`).
            out.sound_pitches
                .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
        }
        if flag87 && rng.next_max(max_value4) == 0 {
            let c = center(&npcs[me]);
            // `NPC.cs:36374-36381` — same `netMode != 1` gate; the Item39
            // play below (`:36382`) stays outside.
            if ctx.net_mode != 1 {
                // `:36376-36379` — the right-side mirror (+X).
                let vx = rng.next_double() as f32 * 3.0;
                let jitter = (rng.next_double() - 0.5) * 0.7853981852531433;
                let v = rotated_by(Vec2::new(vx, 1.0), jitter) * 3.0;
                let muzzle = c
                    + Vec2::new(rng.next_range(50, 70) as f32, 0.0)
                    + Vec2::new(0.0, rng.next_range(30, 45) as f32);
                out.shots.push(HostileShotAi {
                    kind: 450,
                    x: muzzle.x,
                    y: muzzle.y,
                    vx: v.x,
                    vy: v.y,
                    damage: dmg_missile,
                    ai0: 0.0,
                    ai1: 0.0,
                    scale: None,
                });
            }
            out.sounds.push((39, c.x, c.y)); // Item39 (:36382)
            // `NPC.cs:36382` — the case-2 pitch draw (`:632`), behind the
            // PlaySound gate (`:369-436`).
            out.sound_pitches
                .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
        }
    }
    // `:36385-36412` — the cannon-side (upward) emitters.
    if flag84 && flag85 {
        if flag88 && rng.next_max(max_value5) == 0 {
            let c = center(&npcs[me]);
            // `NPC.cs:36390-36397` — same `netMode != 1` gate; the Item39
            // play below (`:36398`) stays outside.
            if ctx.net_mode != 1 {
                // `:36392-36393` — the −Y velocity base.
                let vx = -1.0 * rng.next_double() as f32 * 2.0;
                let jitter = (rng.next_double() - 0.5) * 0.7853981852531433;
                let v = rotated_by(Vec2::new(vx, -1.0), jitter) * 3.0;
                let muzzle = c
                    + Vec2::new(-(rng.next_range(30, 60) as f32), 0.0)
                    + Vec2::new(0.0, rng.next_range(-30, -10) as f32);
                out.shots.push(HostileShotAi {
                    kind: 450,
                    x: muzzle.x,
                    y: muzzle.y,
                    vx: v.x,
                    vy: v.y,
                    damage: dmg_missile,
                    ai0: 0.0,
                    ai1: 0.0,
                    scale: None,
                });
            }
            out.sounds.push((39, c.x, c.y)); // Item39 (:36398)
            // `NPC.cs:36398` — the case-2 pitch draw (`:632`), behind the
            // PlaySound gate (`:369-436`).
            out.sound_pitches
                .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
        }
        if flag89 && rng.next_max(max_value5) == 0 {
            let c = center(&npcs[me]);
            // `NPC.cs:36402-36409` — same `netMode != 1` gate; the Item39
            // play below (`:36410`) stays outside.
            if ctx.net_mode != 1 {
                // `:36404-36405` — the right-side mirror.
                let vx = rng.next_double() as f32 * 2.0;
                let jitter = (rng.next_double() - 0.5) * 0.7853981852531433;
                let v = rotated_by(Vec2::new(vx, -1.0), jitter) * 3.0;
                let muzzle = c
                    + Vec2::new(rng.next_range(30, 60) as f32, 0.0)
                    + Vec2::new(0.0, rng.next_range(-30, -10) as f32);
                out.shots.push(HostileShotAi {
                    kind: 450,
                    x: muzzle.x,
                    y: muzzle.y,
                    vx: v.x,
                    vy: v.y,
                    damage: dmg_missile,
                    ai0: 0.0,
                    ai1: 0.0,
                    scale: None,
                });
            }
            out.sounds.push((39, c.x, c.y)); // Item39 (:36410)
            // `NPC.cs:36410` — the case-2 pitch draw (`:632`), behind the
            // PlaySound gate (`:369-436`).
            out.sound_pitches
                .push(item_pitch_draw(rng, ctx.listener, c.x, c.y));
        }
    }
    // `:36413-36444` — the four dead-crew dust emitters. Each gate is
    // `flag && Next(8) == 0`; the spawn consumes the position draws,
    // the Next(4) type pick, the Dust.NewDust internals (the REAL pool
    // allocator) and the velocity NextDouble pair — even when the pool
    // returns the 6000 sentinel (the C# writes Main.dust[6000]).
    let c = center(&npcs[me]);
    for (flag, left, upper) in [
        (flag86, true, false),  // :36413-36420
        (flag87, false, false), // :36421-36428
        (flag88, true, true),   // :36429-36436
        (flag89, false, true),  // :36437-36444
    ] {
        if flag && rng.next_max(8) == 0 {
            let mx = rng.next_range(if upper { 30 } else { 50 }, if upper { 60 } else { 70 }) as f32;
            let my = if upper {
                rng.next_range(-30, -10) as f32
            } else {
                rng.next_range(15, 30) as f32
            };
            let pos = c + Vec2::new(if left { -mx } else { mx }, my);
            let dust_type = if rng.next_max(4) != 0 { 31 } else { 228 };
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                pos,
                4,
                16,
                dust_type,
                0.0,
                0.0,
                100,
                Color::default(),
                1.2,
            );
            // The velocity overwrite (:36416-36418 etc): the X draw
            // first, then the rotation draw; ×0.5; Y = −|Y|.
            let sx = if upper { 2.0 } else { 3.0 };
            let vx = (if left { -1.0 } else { 1.0 }) * rng.next_double() as f32 * sx;
            let jitter = (rng.next_double() - 0.5) * 0.7853981852531433;
            // NOTE: the upper pair's C# velocity base Y is +1f
            // (:36392's missile is −1, but the DUST at :36432/:36440
            // uses +1f) — the Y flip below makes it negative anyway.
            let mut v = rotated_by(Vec2::new(vx, 1.0), jitter);
            v *= 0.5;
            v.y = 0.0 - v.y.abs();
            // `Main.dust[num].velocity = ...` (`NPC.cs:36416` etc). On a
            // scratch pool `new_dust` returns the `DUST_SENTINEL` index with
            // no such slot — skip the unobservable write instead of
            // panicking (the `particles.rs:803/840` precedent).
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.velocity = v;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::particles::DUST_SENTINEL;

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
        // Big enough that the (2030, 1520)-region hosts sit inside the
        // world box — `Collision.CanHit` walks out-of-world as blocked.
        World::new("t".into(), 400, 400)
    }

    fn ctx() -> Style75Ctx {
        Style75Ctx {
            difficulty: 1.0,
            expert: false,
            just_hit: false,
            ticker: 0,
            listener: None,
            net_mode: 0,
        }
    }

    /// The in-step Item12/Item39 case-2 roll is taken only past the
    /// `LegacySoundPlayer.PlaySound` wall (`:369-436`, audit 4 p00372
    /// c11333/c11334): muted or >= 2500 px from the camera centre draws
    /// NOTHING (`PlaySound` returns null before the case-2 switch); an
    /// audible listener draws exactly ONE `Next(-6, 7)`.
    #[test]
    fn item_pitch_draw_respects_the_play_sound_gate() {
        let mut base = crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        let mut rng = UnifiedRandom::new(99);
        let start = rng.clone();
        // Muted (`Main.soundVolume == 0`, type 2 < 30): no draw.
        base.sound_volume = 0.0;
        assert_eq!(item_pitch_draw(&mut rng, Some(base), 100.0, 100.0), 0);
        // At/over SoundAttenuationDistance (2500 px): flag false, no draw.
        base.sound_volume = 1.0;
        assert_eq!(item_pitch_draw(&mut rng, Some(base), 2500.0, 0.0), 0);
        assert_eq!(rng, start, "a refused play draws nothing");
        // Audible (distance 2499 < 2500): exactly one Next(-6, 7).
        let mut oracle = start.clone();
        let want = oracle.next_range(-6, 7);
        assert_eq!(item_pitch_draw(&mut rng, Some(base), 2499.0, 0.0), want);
        assert_eq!(rng, oracle, "one draw per audible play");
    }

    fn dust_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(8000.0, 8000.0),
            max_dust_to_draw: 6000,
        }
    }

    /// A pool NPC of the given kind at the given position, alive, with
    /// a live target slot 0. `hp`/`max_hp` ride the kind's SetDefaults
    /// life so the `active` stand-in reads true.
    fn member(kind: NpcKind, x: f32, y: f32) -> Npc {
        let mut n = Npc::new(kind, x, y, 1, 0.0);
        n.hp = 1000;
        n.max_hp = 1000;
        n.target = 0;
        n.despawn_timer = 750; // NewNPC's activeTime default
        n
    }

    /// A two-slot pool: the rider at `me`, its host at slot 1.
    fn pair(rider: NpcKind, host: NpcKind) -> Vec<Npc> {
        vec![member(rider, 1000.0, 1000.0), member(host, 2000.0, 1500.0)]
    }

    /// `Entity.cs:50-55` — `Center` uses `(float)width / 2f` (FLOAT
    /// division, not integer `width / 2`), so an odd-width box keeps the
    /// `.5`; `Player.Center` inherits the same property.
    #[test]
    fn center_uses_the_float_half() {
        let mut n = member(NpcKind::ScutlixRider, 10.0, 20.0);
        n.size_override = Some((19.0, 41.0));
        assert_eq!(center(&n), Vec2::new(10.0 + 9.5, 20.0 + 20.5));
        let p = TargetCandidate {
            x: 10.0,
            y: 20.0,
            width: 19,
            height: 41,
            ..cand(0.0, 0.0)
        };
        assert_eq!(player_center(&p), Vec2::new(10.0 + 9.5, 20.0 + 20.5));
        // The stock 20×42 player box is unchanged by the float half.
        assert_eq!(player_center(&cand(100.0, 200.0)), Vec2::new(110.0, 221.0));
    }

    /// The census, split into the six RIDERS (`this.aiStyle = 75;` rows,
    /// independent data at `npc/data.rs:6297-6299`) versus the HOSTS and
    /// Transform targets, plus a behavioural check: only a rider enters the
    /// arm (the `matches!(ty, 390 | 392 | 393 | 394 | 416 | 492)` gate),
    /// while every host returns an empty [`Style75Out`] and no state change.
    #[test]
    fn the_census_maps_the_six_riders_and_their_hosts() {
        let w = air();
        for (kind, ty) in [
            (NpcKind::ScutlixRider, 390),
            (NpcKind::MartianSaucer, 392),
            (NpcKind::MartianSaucerTurret, 393),
            (NpcKind::MartianSaucerCannon, 394),
            (NpcKind::FlyingDutchmanCannon, 492),
            (NpcKind::SolarDrakomireRider, 416),
        ] {
            // The port's own `ai_style` table is an INDEPENDENT source for
            // the rider set (not a restatement of `pool_type`).
            assert_eq!(kind.ai_style(), 75, "{kind:?} is an aiStyle-75 row");
            assert_eq!(pool_type(&member(kind, 0.0, 0.0)), Some(ty));
            // Behaviour: the rider gate lets the kind through. With no host
            // at slot 9 the 390/416 Transform and everyone else dies — a
            // short-circuit at the gate would instead return the default.
            let mut pool = vec![member(kind, 1000.0, 1000.0)];
            pool[0].local_ai[0] = 1.0; // past the 390/416 spawn latch
            pool[0].ai[0] = 9.0; // a host slot with no NPC behind it
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(1);
            let out = style75_step(
                &mut pool, 0, &w, &[cand(2000.0, 2000.0)], &ctx(), &mut dust, &dust_ctx(),
                &mut rng,
            );
            match ty {
                390 => assert_eq!(out.transform, Some(382), ":36448 Transform(382)"),
                416 => assert_eq!(out.transform, Some(518), ":36452 Transform(518)"),
                _ => {
                    assert!(out.died, "{kind:?}: the orphan dies (:36456-36458)");
                    assert_eq!(pool[0].hp, 0);
                }
            }
        }
        for (kind, ty) in [
            (NpcKind::Scutlix, 391),
            (NpcKind::MartianSaucerCore, 395),
            (NpcKind::SolarDrakomire, 415),
            (NpcKind::FlyingDutchman, 491),
            (NpcKind::RayGunner, 382),
            (NpcKind::SolarSpearman, 518),
        ] {
            assert_ne!(kind.ai_style(), 75, "{kind:?} is not a rider row");
            assert_eq!(pool_type(&member(kind, 0.0, 0.0)), Some(ty));
            // Behaviour: a host kind hits the rider gate and changes nothing.
            let mut pool = vec![member(kind, 1000.0, 1000.0)];
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(1);
            let out = style75_step(
                &mut pool, 0, &w, &[cand(2000.0, 2000.0)], &ctx(), &mut dust, &dust_ctx(),
                &mut rng,
            );
            assert!(out.shots.is_empty() && out.sounds.is_empty());
            assert!(out.spawn_carrier.is_none() && out.transform.is_none() && !out.died);
            assert_eq!((pool[0].hp, pool[0].ai[0]), (1000, 0.0), "{kind:?}");
        }
        assert_eq!(pool_type(&member(NpcKind::Zombie, 0.0, 0.0)), None);
    }

    /// A03-0076 / `NPC.cs:35884` & `:35901`: a netMode 1 client skips the
    /// 390/416 carrier spawn (`localAI[0]` stays 0, no `spawn_carrier`).
    #[test]
    fn a03_0076_rider_carrier_spawn_is_netmode_gated() {
        let w = air();
        for kind in [NpcKind::ScutlixRider, NpcKind::SolarDrakomireRider] {
            let mut pool = vec![member(kind, 1000.5, 900.9)];
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(1);
            let mut c = ctx();
            c.net_mode = 1;
            let out = style75_step(
                &mut pool, 0, &w, &[cand(1200.0, 900.0)], &c, &mut dust, &dust_ctx(), &mut rng,
            );
            assert!(out.spawn_carrier.is_none(), "{kind:?}: no client-side spawn");
            assert_eq!(pool[0].local_ai[0], 0.0, "{kind:?}: localAI[0] stays 0 on a client");
            let mut pool = vec![member(kind, 1000.5, 900.9)];
            let out = style75_step(
                &mut pool, 0, &w, &[cand(1200.0, 900.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
            );
            let want = if kind == NpcKind::ScutlixRider { 391 } else { 415 };
            assert_eq!(out.spawn_carrier.map(|s| s.0), Some(want), "{kind:?}: SP spawns");
            assert_eq!(pool[0].local_ai[0], 1.0);
        }
    }

    /// `NPC.cs:35884-35897` — the 390 first tick latches localAI[0] and
    /// spawns the 391 at the truncated centre; the C# `ai[0] = NewNPC(...)`
    /// falls straight through to the ride, so the spawn tick also snaps,
    /// mirrors and increments `ai[1]` (`:36035-36061`). The live sim
    /// pre-spawns the 391 and links `ai[0]` before `style75_step`, so that
    /// path rides on the latch tick
    /// (`the_pre_spawned_carrier_rides_on_the_spawn_tick`). This test pins
    /// the SOLO one-slot caller (no host in the pool): it keeps the
    /// `spawn_carrier` request + one-tick fold (`a04-s126-3`, nothing
    /// snapped/advanced), then the emulated post-tick carrier and the next
    /// tick's ride.
    /// The fallback uses a REAL dead carrier slot (`ai[0] = 9`, no slot 9),
    /// not the rider's own 0.
    #[test]
    fn the_scutlix_rider_spawns_its_carrier_once() {
        let w = air();
        let mut pool = vec![member(NpcKind::ScutlixRider, 1000.5, 900.9)];
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(1);
        let out = style75_step(
            &mut pool, 0, &w, &[cand(1200.0, 900.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].local_ai[0], 1.0);
        // The 18×40 box: centre (1009.5, 920.9) → trunc (1009, 920).
        assert_eq!(out.spawn_carrier, Some((391, 1009.0, 920.0)));
        assert!(pool[0].net_update);
        assert!(out.transform.is_none(), "no Transform on the spawn tick");
        // The solo no-host fallback fold (the live pre-spawned carrier
        // rides on the latch tick: `the_pre_spawned_carrier_rides_on_the_spawn_tick`).
        assert_eq!((pool[0].x, pool[0].y), (1000.5, 900.9), "no snap yet");
        assert_eq!((pool[0].ai[1], pool[0].gfx_off_y), (0.0, 0.0), "no ai[1]/gfx mirror yet");
        // The caller now allocates the 391 (Bottom at the trunc centre); the
        // following tick runs the ride the spawn tick skipped.
        pool.push(member(NpcKind::Scutlix, 2000.0, 1500.0));
        pool[0].ai[0] = 1.0;
        pool[1].vx = 3.0;
        pool[1].vy = 1.0;
        pool[1].facing = -1;
        pool[1].sprite_dir = -1;
        pool[1].gfx_off_y = 2.5;
        let out = style75_step(
            &mut pool, 0, &w, &[cand(1200.0, 900.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        // Host centre (2030, 1520), offset UnitY·−14, halves (9, 20).
        assert_eq!((pool[0].x, pool[0].y), (2021.0, 1486.0), "the ride snap (:36039-36042)");
        assert_eq!(pool[0].gfx_off_y, 2.5);
        assert_eq!((pool[0].facing, pool[0].sprite_dir), (-1, -1));
        assert_eq!(pool[0].ai[1], 1.0, "the ride's ai[1]++ (:36058-36060)");
        assert!(out.spawn_carrier.is_none());
        // The fallback: a dead carrier slot behind `ai[0]` (no slot 9).
        pool[0].ai[0] = 9.0;
        let out2 = style75_step(
            &mut pool, 0, &w, &[cand(1200.0, 900.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out2.transform, Some(382), ":36448 Transform(382)");
        assert!(out2.spawn_carrier.is_none(), "the latch fired once");
    }

    /// `NPC.cs:35901-35907` + `:36452` — the 416 twin: the 415 spawn
    /// and the Transform(518) fallback. As above, this pins the solo
    /// no-host caller (the live sim pre-spawns the 415 and rides it on the
    /// spawn tick, ditto `the_pre_spawned_carrier_rides_on_the_spawn_tick`).
    #[test]
    fn the_drakomire_rider_spawns_and_transforms_to_the_spearman() {
        let w = air();
        let mut pool = vec![member(NpcKind::SolarDrakomireRider, 500.0, 500.0)];
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(1);
        let out = style75_step(
            &mut pool, 0, &w, &[cand(700.0, 500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out.spawn_carrier, Some((415, 509.0, 520.0)));
        let out2 = style75_step(
            &mut pool, 0, &w, &[cand(700.0, 500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out2.transform, Some(518));
    }

    /// Audit 4 p00371 c11326-c11331 — `NPC.cs:35884-35897` falls through
    /// from `ai[0] = NewNPC(...)` into the host check and the ride block
    /// (`:36035-36061`) the SAME tick. With the caller's synchronous
    /// carrier (`ai[0] = 1` already pointing at the live 391) the module
    /// rides it on the latch tick: snap, mirrors and `ai[1]++`.
    #[test]
    fn the_pre_spawned_carrier_rides_on_the_spawn_tick() {
        let w = air();
        let mut pool = pair(NpcKind::ScutlixRider, NpcKind::Scutlix);
        pool[0].ai[0] = 1.0; // the caller's synchronous `ai[0] = NewNPC(...)`
        pool[0].local_ai[0] = 0.0; // the spawn latch has not fired yet
        pool[1].vx = 3.0;
        pool[1].facing = -1;
        pool[1].sprite_dir = -1;
        pool[1].gfx_off_y = 2.5;
        pool[1].despawn_timer = 500;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(2);
        let witness = rng.clone();
        // The player far away (>700) → no fire, no draws.
        let out = style75_step(
            &mut pool, 0, &w, &[cand(9000.0, 9000.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(rng, witness, "the ride alone draws nothing");
        assert_eq!(pool[0].local_ai[0], 1.0, "the latch fires once");
        assert_eq!(out.spawn_carrier, Some((391, 1009.0, 1020.0)));
        assert!(out.transform.is_none(), "the live slot 1 is not a miss");
        // Host centre (2030, 1520), offset UnitY·−14, integer halves (9, 20).
        assert_eq!((pool[0].x, pool[0].y), (2021.0, 1486.0), "the same-tick ride snap");
        assert_eq!(pool[0].gfx_off_y, 2.5);
        assert_eq!((pool[0].facing, pool[0].sprite_dir), (-1, -1));
        assert_eq!(pool[0].vx, 3.0, "the velocity mirror (:36056)");
        assert_eq!(pool[0].despawn_timer, 500, "the timeLeft mirror (:36055)");
        assert_eq!(pool[0].ai[1], 1.0, "the ride's ai[1]++ (:36058-36060)");
    }

    /// `NPC.cs:36035-36057` — the ride: the INTEGER-half snap onto the
    /// host centre + UnitY·−14, the gfx/direction/sprite mirrors, the
    /// timeLeft/velocity/target mirrors (:36055-36057), DiscourageDespawn(60)
    /// (:35894).
    #[test]
    fn the_rider_snaps_onto_the_scutlix_and_mirrors_it() {
        let w = air();
        let mut pool = pair(NpcKind::ScutlixRider, NpcKind::Scutlix);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai[0] = 1.0; // the spawn already happened
        pool[0].despawn_timer = 10; // below 60 → discouraged
        pool[1].vx = 3.0;
        pool[1].vy = 1.0;
        pool[1].facing = -1;
        pool[1].sprite_dir = -1;
        pool[1].gfx_off_y = 2.5;
        pool[1].despawn_timer = 500;
        pool[1].target = 0;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(2);
        let witness = rng.clone();
        // The player far away (>700) → no fire, no draws.
        let out = style75_step(
            &mut pool, 0, &w, &[cand(9000.0, 9000.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty());
        // Host centre (2030, 1520) (the 60×40 Scutlix); the rider's
        // 18×40 halves (9, 20): x = 2030−9, y = 1520−20−14.
        assert_eq!(pool[0].x, 2021.0);
        assert_eq!(pool[0].y, 1486.0);
        assert_eq!(pool[0].gfx_off_y, 2.5);
        assert_eq!(pool[0].facing, -1);
        assert_eq!(pool[0].sprite_dir, -1);
        assert_eq!(pool[0].vx, 3.0, "the velocity mirror (:36056)");
        assert_eq!(pool[0].despawn_timer, 500, "the timeLeft mirror (:36055)");
        assert_eq!(rng, witness, "the ride alone draws nothing");
        // DiscourageDespawn ran BEFORE the mirror raised 10 → 60 → 500.
        pool[1].despawn_timer = 30;
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(9000.0, 9000.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].despawn_timer, 30, "the raw mirror copies 30");
    }

    /// `NPC.cs:36077-36095` — the fire tick: ai[1] 60 → −60, exactly
    /// FOUR draws in the C# order (±50, ±50, 80..120, 80..120), the
    /// 438 ray at 7 speed from centre−4Y, 30 damage.
    #[test]
    fn the_scutlix_rider_fires_with_the_four_jitter_draws() {
        let w = air();
        let mut pool = pair(NpcKind::ScutlixRider, NpcKind::Scutlix);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai[0] = 1.0;
        pool[0].ai[1] = 59.0; // ticks to 60 this step
        pool[1].facing = 1;
        pool[1].sprite_dir = 1;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(3);
        let mut oracle = rng.clone();
        // Player to the RIGHT of the host (2030, 1520) and within 700.
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2300.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].ai[1], -60.0);
        assert_eq!(out.shots.len(), 1);
        let s = out.shots[0];
        assert_eq!((s.kind, s.damage), (438, 30));
        // The muzzle: the rider centre (2030, 1506) − 4Y.
        assert_eq!((s.x, s.y), (2030.0, 1502.0));
        // Replay the four draws against the oracle.
        let mut ax = 2310.0 - 2030.0; // player centre X − muzzle X
        let mut ay = 1521.0 - 1502.0;
        ax += oracle.next_range(-50, 51) as f32;
        ay += oracle.next_range(-50, 51) as f32;
        ax *= oracle.next_range(80, 121) as f32 * 0.01;
        ay *= oracle.next_range(80, 121) as f32 * 0.01;
        let inv = 7.0 / ((ax * ax + ay * ay) as f64).sqrt() as f32;
        assert!((s.vx - ax * inv).abs() < 1e-4);
        assert!((s.vy - ay * inv).abs() < 1e-4);
        assert_eq!(rng, oracle, "exactly four draws, in order");
        assert!(pool[0].net_update);
    }

    /// `NPC.cs:36062-36065` + `:36096-36128` — justHit resets the cycle
    /// to −30; the idle branch halves vx and picks the octant with NO
    /// draws; the netUpdate fires only on an octant CHANGE.
    #[test]
    fn the_idle_octant_halves_vx_and_draws_nothing() {
        let w = air();
        let mut pool = pair(NpcKind::ScutlixRider, NpcKind::Scutlix);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai[0] = 1.0;
        pool[0].ai[1] = 10.0;
        pool[1].vx = 4.0;
        let mut c = ctx();
        c.just_hit = true;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(4);
        let witness = rng.clone();
        // Player straight BELOW (dy dominant) → octant 1.
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(2030.0, 1900.0)], &c, &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].ai[1], -30.0, "justHit (:36064)");
        assert_eq!(pool[0].ai[2], 1.0, "down-dominant → 1 (:36105)");
        assert_eq!(pool[0].vx, 2.0, "the ×0.5 damp (:36099)");
        assert_eq!(rng, witness);
        // Same octant next tick → no netUpdate re-fire.
        pool[0].net_update = false;
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(2030.0, 1900.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(!pool[0].net_update, "the octant did not change");
        // Player far LEFT, level → octant 3.
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(1500.0, 1505.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].ai[2], 3.0);
        assert!(pool[0].net_update);
    }

    /// `NPC.cs:35970-35988` — the phase bridge: crew all dead + the
    /// core in [0,1) → ai[0] = 3 classic / 1 expert, ai[1..3] cleared;
    /// a live crew member blocks it.
    #[test]
    fn the_shell_bridges_the_core_when_the_crew_dies() {
        let w = air();
        for expert in [false, true] {
            let mut pool = vec![
                member(NpcKind::MartianSaucer, 100.0, 100.0),
                member(NpcKind::MartianSaucerCore, 2000.0, 1500.0),
                member(NpcKind::MartianSaucerTurret, 0.0, 0.0),
            ];
            pool[0].ai[0] = 1.0;
            pool[0].local_ai = [2.0, 9.0, 9.0, 9.0]; // turret at slot 2
            pool[1].ai = [0.5, 7.0, 7.0, 7.0];
            pool[2].hp = 0; // the turret is dead
            let mut c = ctx();
            c.expert = expert;
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(5);
            let _ = style75_step(
                &mut pool, 0, &w, &[cand(2000.0, 1500.0)], &c, &mut dust, &dust_ctx(), &mut rng,
            );
            assert_eq!(pool[1].ai[0], if expert { 1.0 } else { 3.0 });
            assert_eq!((pool[1].ai[1], pool[1].ai[2], pool[1].ai[3]), (0.0, 0.0, 0.0));
            assert!(pool[1].net_update);
            // A LIVE turret blocks the bridge; core ai[3] = 0 also takes
            // the `% 200 == 0` crew-mark arm (`:35952`).
            pool[1].ai = [0.5, 0.0, 0.0, 0.0];
            pool[2].hp = 100;
            pool[0].net_update = false;
            pool[2].net_update = false;
            let _ = style75_step(
                &mut pool, 0, &w, &[cand(2000.0, 1500.0)], &c, &mut dust, &dust_ctx(), &mut rng,
            );
            assert_eq!(pool[1].ai[0], 0.5, "the live crew blocks the bridge");
            assert!(pool[2].net_update, "the %200 crew mark syncs the live turret");
            assert!(pool[0].net_update, "the %200 arm syncs the shell too");
        }
    }

    /// `NPC.cs:36231-36276` — the turret: outside 280..420 the aim is
    /// the Y-clamped rotation (no draws); inside, every 6th tick fires
    /// the 449 at 16 speed with ONE NextDouble/3 jitter, 35 dmg
    /// classic / 30 expert.
    #[test]
    fn the_turret_aims_clamped_and_fires_every_six_ticks() {
        let w = air();
        let mut pool = pair(NpcKind::MartianSaucerTurret, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].ai[1] = 1.0; // the right seat
        pool[1].ai[3] = 100.0; // outside the window
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(6);
        let witness = rng.clone();
        // Player ABOVE the turret → the aim clamps to horizontal (0).
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1000.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty());
        assert_eq!(pool[0].ai[2], 0.0, "the Y clamp → rotation 0");
        assert_eq!(rng, witness, "the aim draws nothing");
        // Inside the window at a %6 tick → the shot.
        pool[1].ai[3] = 286.0;
        pool[0].ai[2] = 0.0;
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out.shots.len(), 1);
        let s = out.shots[0];
        assert_eq!((s.kind, s.damage), (449, 35));
        let jitter = (oracle.next_double() - 0.5) * 0.7853981852531433 / 3.0;
        assert!((s.vx - (jitter.cos() as f32) * 16.0).abs() < 1e-3);
        // The 449 play's Item12 case-2 pitch draw (`NPC.cs:36273`).
        let _ = oracle.next_range(-6, 7);
        assert_eq!(rng, oracle, "one NextDouble + the Item12 pitch draw per shot");
        // The turret centre: the 120×90 core's centre (2060, 1545) +
        // the seat offset (60, 29) → (2120, 1574); the sound plays at
        // the centre, the muzzle is one velocity-step ahead.
        assert_eq!(out.sounds, vec![(12, 2120.0, 1574.0)]);
        assert_eq!((s.x, s.y), (2120.0 + s.vx, 1574.0 + s.vy));
        // Expert damage 30.
        let mut c = ctx();
        c.difficulty = 2.0;
        pool[1].ai[3] = 292.0;
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &c, &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out.shots[0].damage, 30);
        // A non-%6 tick inside the window: no shot, no aim, no draws.
        pool[1].ai[3] = 293.0;
        let witness = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty());
        assert_eq!(rng, witness);
    }

    /// `NPC.cs:36202-36230` — the saucer cannon: the 440..580 window
    /// every 20 ticks, the 448 with ai1 = 20, the side·36+8 muzzle,
    /// the forced outward sprite side, ONE NextDouble jitter, 50/37.
    #[test]
    fn the_saucer_cannon_fires_the_armed_missile() {
        let w = air();
        let mut pool = pair(NpcKind::MartianSaucerCannon, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].ai[1] = 1.0; // the right seat → num1121 = +1
        pool[1].ai[3] = 460.0; // rel 20 → a fire tick
        pool[1].sprite_dir = -1; // the core faces left…
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].sprite_dir, 1, "…but the cannon faces outward (:36018/:36051)");
        assert_eq!(out.shots.len(), 1);
        let s = out.shots[0];
        assert_eq!((s.kind, s.damage, s.ai1), (448, 50, 20.0));
        // The cannon centre: host (2060, 1545) + (49, −13) → (2109,
        // 1532); the muzzle +36X +8Y.
        assert_eq!((s.x, s.y), (2109.0 + 36.0, 1532.0 + 8.0));
        let jitter = (oracle.next_double() - 0.5) * 0.7853981852531433;
        let _ = oracle.next_range(-6, 7); // the Item39 case-2 pitch draw (:36227)
        assert!((s.vx - (jitter.cos() as f32) * 8.0).abs() < 1e-3);
        assert!((s.vy - (jitter.sin() as f32) * 8.0).abs() < 1e-3);
        assert_eq!(rng, oracle, "the shot + the Item39 pitch draw");
        // `:36227` — ONE Item39 cue at the cannon centre per fired missile.
        assert_eq!(out.sounds, vec![(39, 2109.0, 1532.0)]);
        // The vulnerable core (ai[0] == 1) silences the battery.
        pool[1].ai[0] = 1.0;
        pool[1].ai[3] = 480.0;
        let witness = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty(), "flag81 gates the shot");
        assert_eq!(rng, witness, "the gate short-circuits BEFORE the draw");
        // `:36210` — the Expert damage row: 50 → 37, same draws/cue.
        pool[1].ai[0] = 0.0;
        pool[1].ai[3] = 460.0;
        let mut c = ctx();
        c.difficulty = 2.0;
        let mut rng = UnifiedRandom::new(70);
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &c, &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out.shots.len(), 1);
        assert_eq!((out.shots[0].kind, out.shots[0].damage), (448, 37), ":36210 expert");
        assert_eq!(out.sounds, vec![(39, 2109.0, 1532.0)]);
    }

    /// `NPC.cs:36132-36201` — the Dutchman cannon: the 240 reload, the
    /// ×14 −5Y shell, the eight-ray aim with the sprite flip, the
    /// no-sight clear. (The live arm's S1-D-4b-5e behaviour, pinned
    /// here at the module level.)
    #[test]
    fn the_dutchman_cannon_reloads_and_aims() {
        let mut w = air();
        let mut pool = pair(NpcKind::FlyingDutchmanCannon, NpcKind::FlyingDutchman);
        pool[0].ai[0] = 1.0;
        pool[0].ai[1] = 0.0; // seat 0 → x offset −122
        pool[0].ai[3] = 239.0; // ticks to 240 → fires
        pool[1].sprite_dir = 1;
        // The ship's 350×120 box: centre (2175, 1560); the seat-0
        // offset −122 × the facing flip (spriteDirection == 1 → −1)
        // → +122, so the cannon centre is (2297, 1554).
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(8);
        let witness = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].ai[3], 0.0, "the reload reset");
        assert_eq!(out.shots.len(), 1);
        let s = out.shots[0];
        assert_eq!((s.kind, s.damage), (240, 30));
        let c = Vec2::new(2297.0, 1554.0);
        assert_eq!((s.x, s.y), (c.x, c.y));
        let d = normalize(Vec2::new(2510.0, 1521.0) - c) * 14.0 + Vec2::new(0.0, -5.0);
        assert!((s.vx - d.x).abs() < 1e-3 && (s.vy - d.y).abs() < 1e-3);
        assert_eq!(rng, witness, "the 492 block draws NO rand");
        // A reload tick aims instead: the closest of the eight probes
        // wins; the player nearly level-right → probe k=2 (the +X ray)
        // is closest → ai[2] = 3, then the sprite_dir == 1 flip → 6.
        pool[0].ai[3] = 10.0;
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1554.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty());
        assert_eq!(pool[0].ai[2], 6.0, "9 − 3 (:36183-36186)");
        assert_eq!(rng, witness);
        // `:36193-36200` — no sight: the aim CLEARS (ai[2] = 0) and the
        // old aim raises netUpdate. A stone at (150, 97) blocks the
        // cannon (tile 143, 97) → player (tile 156, 98) walk.
        if let Some(t) = w.tile_mut(150, 97) {
            t.flags |= tr_core::tile::FLAG_ACTIVE;
            t.kind = 1; // stone — TILE_SOLID
        }
        pool[0].ai[2] = 6.0;
        pool[0].ai[3] = 10.0; // not the 240 shell, not the 2 retarget
        pool[0].net_update = false;
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1554.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty());
        assert_eq!(pool[0].ai[2], 0.0, "the no-sight clear (:36199)");
        assert!(pool[0].net_update, "the cleared aim syncs (:36197)");
        assert_eq!(rng, witness, "the clear draws nothing");
        // `:36140-36143` — the one-shot ai[3] == 2 TargetClosest(false):
        // seed 1 so this tick ticks it to 2 and the closer slot 1 wins.
        pool[0].ai[2] = 6.0;
        pool[0].ai[3] = 1.0;
        pool[0].target = 0;
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0), cand(2300.0, 1554.0)], &ctx(), &mut dust,
            &dust_ctx(), &mut rng,
        );
        assert_eq!(pool[0].ai[3], 2.0);
        assert_eq!(pool[0].target, 1, "the 2.0 retarget snaps to the nearest slot");
        assert!(out.shots.is_empty());
        assert_eq!(rng, witness, "TargetClosest draws nothing");
    }

    /// `NPC.cs:36289-36302` — the deathray: ONLY the window's entry
    /// tick (rel == 0) with the core in phase 0 spawns the 447 with
    /// ai0 = whoAmI + 1; one `Next(-6, 7)` Item12 case-2 pitch draw
    /// (`NPC.cs:36301`).
    #[test]
    fn the_shell_fires_the_deathray_on_the_entry_tick_only() {
        let w = air();
        // A full live crew (slots 2..5) so the dead-crew dust gates
        // stay shut and the phase bridge never fires — the witness
        // then pins the single Item12 pitch draw for the deathray tick.
        let mut pool = vec![
            member(NpcKind::MartianSaucer, 100.0, 100.0),
            member(NpcKind::MartianSaucerCore, 2000.0, 1500.0),
            member(NpcKind::MartianSaucerTurret, 0.0, 0.0),
            member(NpcKind::MartianSaucerTurret, 0.0, 0.0),
            member(NpcKind::MartianSaucerCannon, 0.0, 0.0),
            member(NpcKind::MartianSaucerCannon, 0.0, 0.0),
        ];
        pool[0].ai[0] = 1.0;
        pool[0].local_ai = [2.0, 3.0, 4.0, 5.0];
        pool[1].ai[0] = 0.0;
        pool[1].ai[3] = 20.0; // the entry tick
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(9);
        let mut witness = rng.clone();
        // The 447 play's Item12 case-2 pitch draw (`NPC.cs:36301`).
        let _ = witness.next_range(-6, 7);
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(out.shots.len(), 1);
        let s = out.shots[0];
        assert_eq!((s.kind, s.damage, s.ai0), (447, 50, 1.0)); // me 0 + 1
        assert_eq!((s.vx, s.vy), (0.0, 0.0));
        assert_eq!(out.sounds.len(), 1);
        assert_eq!(out.sounds[0].0, 12);
        assert_eq!(rng, witness, "the Item12 case-2 pitch draw");
        // Tick 21: inside the window but rel != 0 → nothing.
        pool[1].ai[3] = 21.0;
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty());
    }

    /// Replay ONE battery-emitter hit's draws (`NPC.cs:36364-36368` /
    /// `:36376-36380` / `:36392-36396` / `:36404-36408`): the velocity
    /// NextDouble, the rotation NextDouble, then the muzzle pair, then
    /// the Item39 play's case-2 pitch draw (`LegacySoundPlayer.cs:632`,
    /// `NPC.cs:36370/36382/36398/36410`).
    fn replay_battery_hit(oracle: &mut UnifiedRandom, cannon_side: bool) {
        let _ = oracle.next_double();
        let _ = oracle.next_double();
        if cannon_side {
            let _ = oracle.next_range(30, 60);
            let _ = oracle.next_range(-30, -10);
        } else {
            let _ = oracle.next_range(50, 70);
            let _ = oracle.next_range(30, 45);
        }
        let _ = oracle.next_range(-6, 7); // LegacySoundPlayer.cs:632
    }

    /// Replay ONE dust-emitter hit's draws (`NPC.cs:36413-36419` etc):
    /// the position pair, the Next(4) type pick, the `Dust.NewDust`
    /// internals for a FREE slot 0 (no pressure band, on-screen, no
    /// ChildSafety — `Dust.cs:170-190`, the type-228 tweak `:221-226`),
    /// then the velocity NextDouble pair. Returns the dust type.
    fn replay_dust_hit(oracle: &mut UnifiedRandom, upper: bool) -> i32 {
        if upper {
            let _ = oracle.next_range(30, 60);
            let _ = oracle.next_range(-30, -10);
        } else {
            let _ = oracle.next_range(50, 70);
            let _ = oracle.next_range(15, 30);
        }
        let ty = if oracle.next_max(4) != 0 { 31 } else { 228 };
        let _ = oracle.next_max(1); // Next(num2-4), num2 = max(4,5) = 5
        let _ = oracle.next_max(12); // Next(num3-4), num3 = 16
        let _ = oracle.next_range(-20, 21);
        let _ = oracle.next_range(-20, 21);
        let _ = oracle.next_max(3); // the frame row
        let _ = oracle.next_range(-20, 21); // the scale jitter
        if ty == 228 {
            let _ = oracle.next_range(-10, 6); // Dust.cs:221-226
        }
        let _ = oracle.next_double();
        let _ = oracle.next_double();
        ty
    }

    /// `NPC.cs:36304-36336` + `:36357-36444` — the battery window
    /// table: phase 2 → 120/120 always; outside every window with the
    /// core NOT in phase 2 → zero battery rolls (the dust gates still
    /// run). The witness replays the per-slot gates against a mirrored
    /// stream, in the C# order 4,4,5,5 then the four Next(8)s.
    #[test]
    fn the_battery_rolls_the_window_bounds_in_slot_order() {
        let w = air();
        // All four crew slots absent → all four flags true.
        let mut pool = pair(NpcKind::MartianSaucer, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai = [9.0, 9.0, 9.0, 9.0]; // no crew
        pool[1].ai[0] = 2.0; // the gun phase → 120/120
        pool[1].ai[3] = 10.0; // outside every window, but phase 2 opens
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(10);
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        let mut want_shots = 0;
        for cannon_side in [false, false, true, true] {
            if oracle.next_max(120) == 0 {
                want_shots += 1;
                replay_battery_hit(&mut oracle, cannon_side);
            }
        }
        for upper in [false, false, true, true] {
            if oracle.next_max(8) == 0 {
                let _ = replay_dust_hit(&mut oracle, upper);
            }
        }
        assert_eq!(out.shots.len(), want_shots);
        // `:36307-36308` — every battery missile is the 450 at the classic
        // 30 damage; each hit ALSO queues one Item39 cue (`:36370` etc).
        assert!(out.shots.iter().all(|s| (s.kind, s.damage) == (450, 30)));
        assert_eq!(out.sounds.len(), want_shots, "one Item39 cue per hit");
        assert!(out.sounds.iter().all(|s| s.0 == 39));
        // The C# burns one `Main.rand.Next(-6, 7)` pitch draw per Item39
        // play (`LegacySoundPlayer.cs:632`) INSIDE the same arm
        // (`NPC.cs:36370/36382/36398/36410`), after the hit's four draws
        // and before the next gate and the dust block; the arm consumes
        // them in-step and the oracle replays them at the same positions.
        assert_eq!(rng, oracle, "the battery + dust draws, in C# order");
        // Outside every window with the core in the death phase (3 —
        // no bridge, no phase-2 opening): zero battery rolls; only the
        // dust gates draw.
        pool[1].ai[0] = 3.0;
        pool[1].ai[3] = 700.0;
        let mut rng2 = UnifiedRandom::new(11);
        let mut oracle2 = rng2.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng2,
        );
        assert!(out.shots.is_empty(), "no window → no battery");
        for upper in [false, false, true, true] {
            if oracle2.next_max(8) == 0 {
                let _ = replay_dust_hit(&mut oracle2, upper);
            }
        }
        assert_eq!(rng2, oracle2);
        // The 280..400 window: maxValue4 = 60, maxValue5 = 90.
        pool[1].ai[3] = 300.0;
        let mut rng3 = UnifiedRandom::new(12);
        let mut oracle3 = rng3.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng3,
        );
        let mut want_shots = 0;
        for (bound, cannon_side) in [(60, false), (60, false), (90, true), (90, true)] {
            if oracle3.next_max(bound) == 0 {
                want_shots += 1;
                replay_battery_hit(&mut oracle3, cannon_side);
            }
        }
        for upper in [false, false, true, true] {
            if oracle3.next_max(8) == 0 {
                let _ = replay_dust_hit(&mut oracle3, upper);
            }
        }
        assert_eq!(out.shots.len(), want_shots);
        assert!(out.shots.iter().all(|s| (s.kind, s.damage) == (450, 30)), ":36308 classic");
        assert_eq!(out.sounds.len(), want_shots, "one Item39 cue per hit");
        assert!(out.sounds.iter().all(|s| s.0 == 39));
        assert_eq!(rng3, oracle3);
        // The 440..580 window: maxValue4 = 90, maxValue5 = 60 (swapped).
        pool[1].ai[3] = 500.0;
        let mut rng4 = UnifiedRandom::new(13);
        let mut oracle4 = rng4.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng4,
        );
        let mut want_shots = 0;
        for (bound, cannon_side) in [(90, false), (90, false), (60, true), (60, true)] {
            if oracle4.next_max(bound) == 0 {
                want_shots += 1;
                replay_battery_hit(&mut oracle4, cannon_side);
            }
        }
        for upper in [false, false, true, true] {
            if oracle4.next_max(8) == 0 {
                let _ = replay_dust_hit(&mut oracle4, upper);
            }
        }
        assert_eq!(out.shots.len(), want_shots);
        assert!(out.shots.iter().all(|s| (s.kind, s.damage) == (450, 30)), ":36308 classic");
        assert_eq!(out.sounds.len(), want_shots, "one Item39 cue per hit");
        assert!(out.sounds.iter().all(|s| s.0 == 39));
        assert_eq!(rng4, oracle4);
        // A seed whose FIRST turret-side gate fires: the 450's kind,
        // damage (`GetAttackDamage_ForProjectiles(30, 25)`, `:36308`), the
        // (−UnitX·Next(50,70), +UnitY·Next(30,45)) muzzle and the
        // (−NextDouble·3, +1) rotated ×3 velocity are pinned here — the
        // blocks above only count shots and mirror the draws.
        let mut seed = 0;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(120) == 0 {
                break;
            }
            seed += 1;
        }
        pool[1].ai[0] = 2.0; // the phase-2 120/120 window
        pool[1].ai[3] = 10.0;
        let mut rng5 = UnifiedRandom::new(seed);
        let mut oracle5 = rng5.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng5,
        );
        assert_eq!(oracle5.next_max(120), 0);
        let vx = -1.0 * oracle5.next_double() as f32 * 3.0;
        let jitter = (oracle5.next_double() - 0.5) * 0.7853981852531433;
        let mx = oracle5.next_range(50, 70) as f32;
        let my = oracle5.next_range(30, 45) as f32;
        let _ = oracle5.next_range(-6, 7); // the Item39 case-2 pitch draw
        let s = out.shots[0];
        assert_eq!((s.kind, s.damage), (450, 30), ":36308 classic");
        let c = Vec2::new(2060.0, 1547.0);
        assert!((s.x - (c.x - mx)).abs() < 1e-3, "the −UnitX·Next(50,70) muzzle");
        assert!((s.y - (c.y + my)).abs() < 1e-3, "the +UnitY·Next(30,45) muzzle");
        let c2 = jitter.cos() as f32;
        let s2 = jitter.sin() as f32;
        assert!((s.vx - (vx * c2 - 1.0 * s2) * 3.0).abs() < 1e-3, "the rotated velocity X");
        assert!((s.vy - (vx * s2 + 1.0 * c2) * 3.0).abs() < 1e-3, "the rotated velocity Y");
        assert_eq!(out.sounds.len(), out.shots.len(), "one Item39 cue per hit");
        assert!(out.sounds.iter().all(|s| s.0 == 39));
        assert!((out.sounds[0].1 - c.x).abs() < 1e-3 && (out.sounds[0].2 - c.y).abs() < 1e-3);
        // Expert drops the 450's damage to the 25 row on the same draws.
        let mut cexpert = ctx();
        cexpert.difficulty = 2.0;
        let mut rng6 = UnifiedRandom::new(seed);
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &cexpert, &mut dust, &dust_ctx(), &mut rng6,
        );
        assert_eq!(out.shots[0].damage, 25, ":36308 expert");
        assert_eq!(out.sounds.len(), out.shots.len());
    }

    /// `NPC.cs:36413-36419` — one dust emitter in isolation: the
    /// Next(8) gate, the position draws, the 31/228 pick, the pool
    /// spawn and the velocity overwrite (×0.5, Y = −|Y|). The oracle
    /// replays every draw; the spawned slot's fields are pinned.
    #[test]
    fn the_dead_crew_dust_emitter_consumes_the_full_chain() {
        let w = air();
        let mut pool = pair(NpcKind::MartianSaucer, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai = [9.0, 9.0, 9.0, 9.0];
        // The death phase (3): the bridge stays shut (ai[0] >= 1) and
        // no battery window opens at t = 700 — only the dust gates draw.
        pool[1].ai[0] = 3.0;
        pool[1].ai[3] = 700.0; // no battery window
        // Find a seed whose FIRST Next(8) is 0 (the left-turret gate
        // fires) — deterministic scan, no behavioural assumption.
        let mut seed = 0;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(8) == 0 {
                break;
            }
            seed += 1;
        }
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(seed);
        let mut oracle = rng.clone();
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert_eq!(oracle.next_max(8), 0);
        let mx = oracle.next_range(50, 70) as f32;
        let my = oracle.next_range(15, 30) as f32;
        let ty = if oracle.next_max(4) != 0 { 31 } else { 228 };
        let px = oracle.next_max(1) as f32 + 4.0;
        let py = oracle.next_max(12) as f32 + 4.0;
        let _dvx = oracle.next_range(-20, 21); // overwritten below
        let _dvy = oracle.next_range(-20, 21);
        let frame_row = oracle.next_max(3);
        let mut scale = (1.0 + oracle.next_range(-20, 21) as f32 * 0.01) * 1.2;
        if ty == 228 {
            let _ = oracle.next_range(-10, 6);
            scale *= 0.7;
        }
        // The velocity overwrite draws.
        let vx = -1.0 * oracle.next_double() as f32 * 3.0;
        let jitter = (oracle.next_double() - 0.5) * 0.7853981852531433;
        // The remaining three Next(8) gates (replay; chains if hit).
        for upper in [false, true, true] {
            if oracle.next_max(8) == 0 {
                let _ = replay_dust_hit(&mut oracle, upper);
            }
        }
        assert_eq!(rng, oracle, "the dust chain replays exactly");
        // The FIRST spawned slot — a fresh full pool always has slot 0 free.
        let d = dust.slot(0);
        assert!(d.active, "the fresh pool spawns the first dust slot");
        // The shell centre: the core's centre (2060, 1545) + the rotated
        // UnitY·2 (rotation 0) → (2060, 1547).
        let c = Vec2::new(2060.0, 1547.0);
        assert_eq!(d.dust_type, ty);
        assert!((d.position.x - (c.x - mx + px)).abs() < 1e-3);
        assert!((d.position.y - (c.y + my + py)).abs() < 1e-3);
        assert_eq!(d.frame_y, 10 * frame_row + 30 * (ty / 100));
        assert!((d.scale - scale).abs() < 1e-4);
        assert_eq!(d.alpha, 100);
        // The overwritten velocity: rotated (vx, 1) × 0.5, Y = −|Y|.
        let c2 = jitter.cos() as f32;
        let s2 = jitter.sin() as f32;
        let ovx = (vx * c2 - 1.0 * s2) * 0.5;
        let ovy = (vx * s2 + 1.0 * c2) * 0.5;
        assert!((d.velocity.x - ovx).abs() < 1e-4);
        assert!((d.velocity.y - (0.0 - ovy.abs())).abs() < 1e-4);
        assert!(d.velocity.y <= 0.0);

        // EXHAUSTION (`Main.dust[6000]`): every real slot active makes
        // `new_dust` return the sentinel WITHOUT the found-slot internals
        // (position/frame/scale), so only the gate/position/type/velocity
        // draws run. The velocity overwrite still lands on the sentinel
        // (the C# writes it, `NPC.cs:36416`) — asserted to the exact
        // vector, not a `<= 0` bound a never-written slot satisfies.
        let mut seed2 = 0;
        loop {
            let mut p = UnifiedRandom::new(seed2);
            if p.next_max(8) == 0 {
                let _ = p.next_range(50, 70);
                let _ = p.next_range(15, 30);
                let _ = p.next_max(4);
                let _ = p.next_double();
                let _ = p.next_double();
                // The other three gates must all miss (only emitter 0).
                if (0..3).all(|_| p.next_max(8) != 0) {
                    break;
                }
            }
            seed2 += 1;
        }
        let mut full = DustPool::new();
        for s in full.slots_mut().iter_mut().take(6000) {
            s.active = true;
        }
        let mut rng2 = UnifiedRandom::new(seed2);
        let mut oracle2 = rng2.clone();
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut full, &dust_ctx(), &mut rng2,
        );
        assert_eq!(oracle2.next_max(8), 0);
        let _ = oracle2.next_range(50, 70);
        let _ = oracle2.next_range(15, 30);
        let _ = oracle2.next_max(4);
        let vx2 = -1.0 * oracle2.next_double() as f32 * 3.0;
        let j2 = (oracle2.next_double() - 0.5) * 0.7853981852531433;
        for _ in 0..3 {
            assert_ne!(oracle2.next_max(8), 0, "only the first gate fires");
        }
        assert_eq!(rng2, oracle2, "the refused spawn skips the internals draws");
        let (c2, s2) = (j2.cos() as f32, j2.sin() as f32);
        let want_vx = (vx2 * c2 - 1.0 * s2) * 0.5;
        let want_vy = 0.0 - ((vx2 * s2 + 1.0 * c2) * 0.5).abs();
        let sentinel = full.slot(DUST_SENTINEL);
        assert!(
            (sentinel.velocity.x - want_vx).abs() < 1e-4,
            "the sentinel velocity X ({}, want {want_vx})",
            sentinel.velocity.x
        );
        assert!(
            (sentinel.velocity.y - want_vy).abs() < 1e-4,
            "the sentinel velocity Y ({}, want {want_vy})",
            sentinel.velocity.y
        );
    }

    /// `NPC.cs:36454-36459` — a saucer part whose core slot is dead
    /// dies at once (hp 0 + the died seam). C# runs `HitEffect()` there
    /// synchronously (`:36457`, default hitDirection 0): the shared
    /// saucer arm's `life <= 0` body (`:85676-85700`) burns 30 type-228
    /// `Dust.NewDust` calls (scale 0.5 post-write) then the 393 gore 616's
    /// `Gore.NewGore` kicks — in-arm on the slot's stream (audit 4 c11362).
    #[test]
    fn an_orphaned_saucer_part_dies() {
        let w = air();
        let mut pool = pair(NpcKind::MartianSaucerTurret, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[1].hp = 0;
        let (pw, ph) = pool[0].size();
        let pos = Vec2::new(pool[0].x, pool[0].y);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(12);
        let mut oracle_rng = UnifiedRandom::new(12);
        let mut oracle_dust = DustPool::new();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.died);
        assert_eq!(pool[0].hp, 0);
        assert!(out.transform.is_none(), "only the riders transform");
        assert!(
            pool[0].hit_effect_inline_done,
            "the orphan HitEffect ran inline"
        );
        assert!(
            pool[0].moon_despawn_kill,
            "active = false bypasses checkDead (A02-0063)"
        );
        // Replay the C# draws: 30 × Dust.NewDust(position, w, h, 228, 0, -1.5)
        // + scale 0.5, then the 393 gore 616's two NewGore kicks.
        for _ in 0..30 {
            let i = oracle_dust.new_dust(
                &mut oracle_rng,
                &dust_ctx(),
                &w,
                pos,
                pw as i32,
                ph as i32,
                228,
                0.0,
                -1.5,
                0,
                Color::default(),
                1.0,
            );
            oracle_dust.slot_mut(i).scale = 0.5;
        }
        let _vy = oracle_rng.next_range(10, 31);
        let _vx = oracle_rng.next_range(-20, 21);
        assert_eq!(rng, oracle_rng, "the orphan HitEffect draws replay exactly");
        assert!(dust.slot(0).active, "the fresh pool spawns the first dust slot");
        assert_eq!(dust.slot(0).scale, 0.5);
    }

    /// A02-0063 — `NPC.cs:36456-36458` (`life = 0; HitEffect(); active =
    /// false;`): the orphan rider death is the C# `active = false` bypass
    /// (no checkDead), so 392/393/394/492 set `moon_despawn_kill` in-step.
    #[test]
    fn a02_0063_orphan_death_sets_moon_despawn_kill_bypass() {
        let w = air();
        for kind in [
            NpcKind::MartianSaucer,
            NpcKind::MartianSaucerTurret,
            NpcKind::MartianSaucerCannon,
            NpcKind::FlyingDutchmanCannon,
        ] {
            let mut pool = vec![member(kind, 1000.0, 1000.0)];
            pool[0].ai[0] = 9.0; // no host behind the slot
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(1);
            let out = style75_step(
                &mut pool, 0, &w, &[cand(2000.0, 2000.0)], &ctx(), &mut dust, &dust_ctx(),
                &mut rng,
            );
            assert!(out.died, "{kind:?}: the orphan dies");
            assert_eq!(pool[0].hp, 0);
            assert!(
                pool[0].moon_despawn_kill,
                "{kind:?}: active = false bypasses checkDead"
            );
        }
    }

    /// `NPC.cs:7086-7089` — the difficulty ladder: the clamped
    /// Classic→Expert remap, Master clamps to the expert value, the
    /// `(int)` truncation.
    #[test]
    fn the_projectile_damage_ladder_clamps_at_expert() {
        assert_eq!(attack_damage_for_projectiles(1.0, 50.0, 37.0), 50);
        assert_eq!(attack_damage_for_projectiles(2.0, 50.0, 37.0), 37);
        assert_eq!(attack_damage_for_projectiles(3.0, 50.0, 37.0), 37, "Master clamps");
        assert_eq!(attack_damage_for_projectiles(1.5, 35.0, 30.0), 32, "(int)32.5");
        assert_eq!(attack_damage_for_projectiles(0.5, 30.0, 25.0), 30, "below Classic clamps");
    }

    /// The 416 ride offset reads the CARRIER's spriteDirection
    /// (`NPC.cs:35913`): (−sd·10, −30), unscaled/unrotated.
    #[test]
    fn the_drakomire_rider_offset_follows_the_carrier_facing() {
        let w = air();
        let mut pool = pair(NpcKind::SolarDrakomireRider, NpcKind::SolarDrakomire);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai[0] = 1.0;
        pool[1].sprite_dir = -1;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(13);
        let _ = style75_step(
            &mut pool, 0, &w, &[cand(9000.0, 9000.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
        );
        // Host centre (2030, 1520); offset (+10, −30); halves (9, 20).
        assert_eq!(pool[0].x, 2030.0 - 9.0 + 10.0);
        assert_eq!(pool[0].y, 1520.0 - 20.0 - 30.0);
        assert_eq!(pool[0].sprite_dir, -1, "the carrier's sprite mirrors");
    }

    /// `NPC.cs:35923-35927` (392) / `:35999-36003` (393) /
    /// `:36013-36017` (394) / `:36028-36032` (492) — the mount transform:
    /// `vector132 *= host.scale`, then `.RotatedBy(host.rotation)`, then
    /// `rotation = host.rotation`. Every arm is pinned at scale 2 /
    /// rotation 0.7, so a dropped `* scale`, a dropped `RotatedBy` or a
    /// dropped `rotation` mirror moves the expectation (the default
    /// scale-1 / rotation-0 hosts leave all three invisible).
    #[test]
    fn the_mount_transform_scales_and_rotates_with_the_host() {
        let w = air();
        let scale = 2.0f32;
        let rot = 0.7f32;
        let (cos, sin) = ((rot as f64).cos() as f32, (rot as f64).sin() as f32);
        for (rider, host, base) in [
            // `:35923` — UnitY·2.
            (
                NpcKind::MartianSaucer,
                NpcKind::MartianSaucerCore,
                Vec2::new(0.0, 2.0),
            ),
            // `:35999` — UnitY·29 + UnitX·60 (the ai[1] == 1 seat).
            (
                NpcKind::MartianSaucerTurret,
                NpcKind::MartianSaucerCore,
                Vec2::new(60.0, 29.0),
            ),
            // `:36013` — UnitY·−13 + UnitX·49 (the ai[1] == 1 seat).
            (
                NpcKind::MartianSaucerCannon,
                NpcKind::MartianSaucerCore,
                Vec2::new(49.0, -13.0),
            ),
            // `:36028` — (−122 + 68·ai[1]) × the ship's flip, −6: seat 1
            // and spriteDirection −1 give (−54, −6) unscaled.
            (
                NpcKind::FlyingDutchmanCannon,
                NpcKind::FlyingDutchman,
                Vec2::new(-54.0, -6.0),
            ),
        ] {
            let mut pool = vec![member(rider, 1000.0, 1000.0), member(host, 2000.0, 1500.0)];
            pool[0].ai[0] = 1.0;
            pool[0].ai[1] = 1.0; // the 393/394 +X seat, the 492 seat 1
            pool[1].ai[0] = 1.0; // vulnerable phase: no bridge, no shots
            pool[1].sprite_dir = -1; // the 492 flip → +1
            pool[1].scale = scale;
            pool[1].rotation = rot;
            let hc = center(&pool[1]);
            let (rw, rh) = pool[0].size();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(14);
            let _ = style75_step(
                &mut pool, 0, &w, &[cand(9000.0, 9000.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
            );
            let scaled = base * scale;
            let off = Vec2::new(
                scaled.x * cos - scaled.y * sin,
                scaled.x * sin + scaled.y * cos,
            );
            assert_eq!(pool[0].rotation, rot, "{rider:?}: the rotation mirror");
            let want_x = hc.x - (rw as i32 / 2) as f32 + off.x;
            let want_y = hc.y - (rh as i32 / 2) as f32 + off.y;
            assert!(
                (pool[0].x - want_x).abs() < 1e-3,
                "{rider:?}: x {} != {want_x} (scaled+rotated offset)",
                pool[0].x
            );
            assert!(
                (pool[0].y - want_y).abs() < 1e-3,
                "{rider:?}: y {} != {want_y} (scaled+rotated offset)",
                pool[0].y
            );
        }
    }

    /// `NPC.cs:36413-36444` — each of the four dead-crew dust emitters in
    /// isolation: the gate order, the per-side X range/sign
    /// (`Next(50,70)` lower / `Next(30,60)` upper), the Y range
    /// (`Next(15,30)` lower / `Next(-30,-10)` upper) and the velocity X
    /// factor (×3 lower / ×2 upper). The seed scan pins one emitter per
    /// case, so spawned slot 0 is that emitter's dust.
    #[test]
    fn each_dead_crew_dust_emitter_pins_its_csharp_ranges() {
        let w = air();
        for (k, left, upper) in [
            (0usize, true, false), // `:36413` — the left turret side
            (1, false, false),     // `:36421` — the right turret side
            (2, true, true),       // `:36429` — the left cannon side
            (3, false, true),      // `:36437` — the right cannon side
        ] {
            // Find a seed whose gates fire emitter k FIRST (all earlier
            // gates miss) — a deterministic scan, no behavioural claim.
            let mut seed = 0;
            loop {
                let mut probe = UnifiedRandom::new(seed);
                let mut gates = [false; 4];
                for g in gates.iter_mut() {
                    *g = probe.next_max(8) == 0;
                }
                if gates[k] && !gates[..k].iter().any(|&g| g) {
                    break;
                }
                seed += 1;
            }
            let mut pool = pair(NpcKind::MartianSaucer, NpcKind::MartianSaucerCore);
            pool[0].ai[0] = 1.0;
            pool[0].local_ai = [9.0, 9.0, 9.0, 9.0];
            pool[1].ai[0] = 3.0; // the death phase: no battery window
            pool[1].ai[3] = 700.0;
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(seed);
            let mut oracle = rng.clone();
            let _ = style75_step(
                &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(), &mut rng,
            );
            for _ in 0..k {
                assert_ne!(oracle.next_max(8), 0, "emitter {k}: an earlier gate fired");
            }
            assert_eq!(oracle.next_max(8), 0);
            let (lo, hi) = if upper { (30, 60) } else { (50, 70) };
            let mx = oracle.next_range(lo, hi) as f32;
            let my = if upper {
                oracle.next_range(-30, -10) as f32
            } else {
                oracle.next_range(15, 30) as f32
            };
            let ty = if oracle.next_max(4) != 0 { 31 } else { 228 };
            let px = oracle.next_max(1) as f32 + 4.0;
            let py = oracle.next_max(12) as f32 + 4.0;
            let _ = oracle.next_range(-20, 21);
            let _ = oracle.next_range(-20, 21);
            let _ = oracle.next_max(3);
            let _ = oracle.next_range(-20, 21);
            if ty == 228 {
                let _ = oracle.next_range(-10, 6);
            }
            let sx = if upper { 2.0 } else { 3.0 };
            let vx = (if left { -1.0 } else { 1.0 }) * oracle.next_double() as f32 * sx;
            let jitter = (oracle.next_double() - 0.5) * 0.7853981852531433;
            for j in k + 1..4 {
                if oracle.next_max(8) == 0 {
                    let _ = replay_dust_hit(&mut oracle, j >= 2);
                }
            }
            assert_eq!(rng, oracle, "emitter {k}: the dust chain replays exactly");
            let c = center(&pool[0]);
            let d = dust.slot(0);
            assert!(d.active, "emitter {k} spawned the first dust slot");
            assert_eq!(d.dust_type, ty);
            let want_x = if left { c.x - mx } else { c.x + mx } + px;
            assert!(
                (d.position.x - want_x).abs() < 1e-3,
                "emitter {k}: X sign/range ({} != {want_x})",
                d.position.x
            );
            let want_y = c.y + my + py;
            assert!(
                (d.position.y - want_y).abs() < 1e-3,
                "emitter {k}: Y range ({} != {want_y})",
                d.position.y
            );
            let (c2, s2) = (jitter.cos() as f32, jitter.sin() as f32);
            let want_vx = (vx * c2 - 1.0 * s2) * 0.5;
            let want_vy = 0.0 - ((vx * s2 + 1.0 * c2) * 0.5).abs();
            assert!(
                (d.velocity.x - want_vx).abs() < 1e-4,
                "emitter {k}: velocity X (×{sx})"
            );
            assert!(
                (d.velocity.y - want_vy).abs() < 1e-4,
                "emitter {k}: velocity Y = −|Y|"
            );
        }
    }

    /// C0043 / `NPC.cs:36219-36227` + `:36265-36273` — on a `netMode == 1`
    /// client the 394 cannon and 393 turret skip the jitter `NextDouble`
    /// and the 448/449 spawn, but still play the Item39/Item12 cue and
    /// consume its case-2 pitch draw (the PlaySound sits outside the
    /// `Main.netMode != 1` block).
    #[test]
    fn a5_c0043_cannon_and_turret_skip_shots_and_jitter_on_client() {
        let w = air();
        let mut client = ctx();
        client.net_mode = 1;
        // 394 cannon: window 440..580, rel 20 → a fire tick.
        let mut pool = pair(NpcKind::MartianSaucerCannon, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].ai[1] = 1.0;
        pool[1].ai[3] = 460.0;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &client, &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty(), "client skips the 448 spawn");
        assert_eq!(
            out.sounds,
            vec![(39, 2109.0, 1532.0)],
            "Item39 stays outside the gate"
        );
        let _ = oracle.next_range(-6, 7); // the Item39 pitch draw only
        assert_eq!(rng, oracle, "no jitter NextDouble on the client");
        // SP keeps the shot (same seed): one jitter + one pitch draw.
        let mut pool_sp = pair(NpcKind::MartianSaucerCannon, NpcKind::MartianSaucerCore);
        pool_sp[0].ai[0] = 1.0;
        pool_sp[0].ai[1] = 1.0;
        pool_sp[1].ai[3] = 460.0;
        let mut rng_sp = UnifiedRandom::new(7);
        let mut oracle_sp = rng_sp.clone();
        let out = style75_step(
            &mut pool_sp, 0, &w, &[cand(2500.0, 1500.0)], &ctx(), &mut dust, &dust_ctx(),
            &mut rng_sp,
        );
        assert_eq!(out.shots.len(), 1);
        assert_eq!(out.shots[0].kind, 448);
        let _ = oracle_sp.next_double();
        let _ = oracle_sp.next_range(-6, 7);
        assert_eq!(rng_sp, oracle_sp);
        // 393 turret: window 280..420, rel 6 → a fire tick.
        let mut pool = pair(NpcKind::MartianSaucerTurret, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].ai[1] = 1.0;
        pool[1].ai[3] = 286.0;
        let mut rng = UnifiedRandom::new(6);
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &client, &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty(), "client skips the 449 spawn");
        assert_eq!(
            out.sounds,
            vec![(12, 2120.0, 1574.0)],
            "Item12 stays outside the gate"
        );
        let _ = oracle.next_range(-6, 7); // the Item12 pitch draw only
        assert_eq!(rng, oracle, "no jitter NextDouble on the client");
    }

    /// C0043 / `NPC.cs:36296-36301` + `:36362-36410` — the 392 shell on a
    /// client skips the 447 spawn (Item12 + pitch draw stay), and the
    /// battery keeps its four `Next(maxValue)` gate rolls and Item39
    /// cues but skips the per-hit velocity/muzzle draws and the 450 spawn.
    #[test]
    fn a5_c0043_shell_deathray_and_battery_are_netmode_gated() {
        let w = air();
        let mut client = ctx();
        client.net_mode = 1;
        // 447 deathray entry tick with a live crew (dust gates shut).
        let mut pool = vec![
            member(NpcKind::MartianSaucer, 100.0, 100.0),
            member(NpcKind::MartianSaucerCore, 2000.0, 1500.0),
            member(NpcKind::MartianSaucerTurret, 0.0, 0.0),
            member(NpcKind::MartianSaucerTurret, 0.0, 0.0),
            member(NpcKind::MartianSaucerCannon, 0.0, 0.0),
            member(NpcKind::MartianSaucerCannon, 0.0, 0.0),
        ];
        pool[0].ai[0] = 1.0;
        pool[0].local_ai = [2.0, 3.0, 4.0, 5.0];
        pool[1].ai[3] = 20.0;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(9);
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &client, &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty(), "client skips the 447 spawn");
        assert_eq!(out.sounds.len(), 1);
        assert_eq!(out.sounds[0].0, 12);
        let _ = oracle.next_range(-6, 7); // the Item12 pitch draw
        assert_eq!(rng, oracle, "only the Item12 pitch draw on the client");
        // Battery: all four crew slots dead → all four emitters open.
        let mut seed = 0;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(120) == 0 {
                break;
            }
            seed += 1;
        }
        let mut pool = pair(NpcKind::MartianSaucer, NpcKind::MartianSaucerCore);
        pool[0].ai[0] = 1.0;
        pool[0].local_ai = [9.0, 9.0, 9.0, 9.0];
        pool[1].ai[0] = 2.0; // the gun phase → 120/120
        pool[1].ai[3] = 10.0;
        let mut rng = UnifiedRandom::new(seed);
        let mut oracle = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &client, &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty(), "client skips every 450 spawn");
        let mut hits = 0;
        for _ in 0..4 {
            if oracle.next_max(120) == 0 {
                hits += 1;
                let _ = oracle.next_range(-6, 7); // Item39 pitch draw only
            }
        }
        assert!(hits >= 1, "seed guarantees the first gate hits");
        assert_eq!(out.sounds.len(), hits, "Item39 cues stay on the client");
        assert!(out.sounds.iter().all(|s| s.0 == 39));
        for upper in [false, false, true, true] {
            if oracle.next_max(8) == 0 {
                let _ = replay_dust_hit(&mut oracle, upper);
            }
        }
        assert_eq!(rng, oracle, "gate rolls + pitch draws + dust only on the client");
    }

    /// C0043 / `NPC.cs:36160-36163` — on a client the 492 Dutchman cannon
    /// still resets `ai[3]` and raises netUpdate, but skips the 240 spawn.
    #[test]
    fn a5_c0043_dutchman_cannon_skips_the_shell_on_client() {
        let w = air();
        let mut client = ctx();
        client.net_mode = 1;
        let mut pool = pair(NpcKind::FlyingDutchmanCannon, NpcKind::FlyingDutchman);
        pool[0].ai[0] = 1.0;
        pool[0].ai[3] = 239.0;
        pool[1].sprite_dir = 1;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(8);
        let witness = rng.clone();
        let out = style75_step(
            &mut pool, 0, &w, &[cand(2500.0, 1500.0)], &client, &mut dust, &dust_ctx(), &mut rng,
        );
        assert!(out.shots.is_empty(), "client skips the 240 spawn");
        assert_eq!(pool[0].ai[3], 0.0, "the reload reset stays outside the gate");
        assert!(pool[0].net_update, "the netUpdate stays outside the gate");
        assert_eq!(rng, witness, "the 492 block draws nothing on a client either");
    }
}
