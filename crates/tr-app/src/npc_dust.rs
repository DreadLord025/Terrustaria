//! W4-e2 — the NPC.cs `Dust.NewDust` sites' SECOND batch (the first ~40
//! are W4-d52's: the Eye of Cthulhu, the aiStyle-8 casters, the golem
//! body/fists and the sphere family). This module carries the shared
//! emitters for the sites whose machines live INLINE in `npc.rs`
//! (`update_skeletron`, `update_brain`, `update_flying_dutchman`,
//! `update_stardust_cell`, `update_moon_leech_blob`, `update_golem_rng`'s
//! free head) plus the twins' gate/burst pair shared by
//! `npc_ai_style30`/`npc_ai_style31`.
//!
//! Contract (the S1-E-1 pool, `tr_core::particles`, d50's DustPool):
//! every draw rides the caller's `UpdateNPCs` stream in C# statement
//! order — the explicit `Main.rand` argument draws FIRST (C# evaluates
//! arguments before the call), then the `NewDust` internals roll inside
//! `DustPool::new_dust` (`Dust.cs:75-256`), then the post-spawn writes
//! (which read `Main.dust[6000]` when the pool refuses — the sentinel
//! slot exists and takes the writes exactly like the C#). The
//! `position ± netOffset` round trips net to zero in the single-player
//! port (the field is never written) and fold away with this note.
//! Gore siblings stay W4-d55's lane: where a gore call sits between
//! dust draws its ARGUMENT draws are consumed here in order (the
//! `NewGore` body rolls are d55's — the same split d52's spin hand-off
//! used), and the site comments cite it.
//!
//! Batch ledger (C# 1.4.6.2 `Dust.NewDust*` line = site id):
//! - 22396/22403 — Skeletron's outside-spin blood trail (`:22394-22409`).
//! - 26643/26940/26945 — Retinazer gate/burst/tick (`npc_ai_style30`).
//! - 27266/27563/27568 — Spazmatism gate/burst/tick (`npc_ai_style31`).
//! - 31845/31849 — the free Golem head's two 228 emitters
//!   (`:31840-31856`, aiStyle 48, `npc_ai_golem`).
//! - 32701 — the Brain's retreat-entry 20-dust burst (`:32691-32704`).
//! - 37139/37148 — the Moon Leech Clot's 6+3 ring (`:37136-37152`).
//! - 39383 — the Flying Dutchman's 2-iteration 228 trail
//!   (`:39376-39391`).
//! - 39847 — the Stardust Cell's growth-ring emitter (`:39811-39855`).
//!
//! Batch 5 (the line-order continuation after batch 4's end, 20
//! sites — d52's first-40 lane ends at the Golem pair, f4's third batch
//! starts after the King Slime's sites):
//! - 39951/39987/40000 — the Nebula Floater's three 20×242 teleport
//!   bursts (`:39949-39956`/`:39985-39992`/`:39998-40005`, the
//!   `update_nebula_floater` stand-in — the machine's teleport structure
//!   is the documented deviation, the dust bodies are verbatim at the
//!   stand-in's teleport points).
//! - 40397/40409 — the Solar Goop 519's 13-dust launch burst + the
//!   3×(Next(3)<2) trail (`:40392-40426`, aiStyle 99; `NpcKind::SolarGoop`
//!   exists and the style-99 module owns the dust inline — this emitter
//!   is the pinned reference body, uncalled).
//! - 40461/40473 — the Ancient Light 522's 13×261 launch + the
//!   2×(Next(10-min(7,|v|))<1) trail (`:40454-40489`, aiStyle 100;
//!   `NpcKind::AncientLight` exists, style-100 owns the dust inline).
//! - 40541/40551/40561 — the Ancient Doom 523's three Next(6) ring gates
//!   (`:40538-40567`, aiStyle 101; `NpcKind::AncientDoom` exists,
//!   style-101 owns the dust inline). W4-e2 batch 6 attribution fix:
//!   batch 5 mislabeled these "Squidhead 521" — aiStyle 101's only user is
//!   type 523 (`SetDefaults` `:15835-15839`), the cultist's Ancient Doom;
//!   the Squidhead 521 is aiStyle 86 (`SetDefaults` `:15808-15812`) and
//!   its own sites are 37747/37875 below.
//! - 40634/40744 — the Sand Elemental 541's bottom sand pair + the
//!   CatmullRom tether (`:40624-40646`/`:40709-40750`, aiStyle 102;
//!   `NpcKind::SandElemental` exists, the style-102 machine owns the dust
//!   inline).
//! - 41283/41302/41400 — the Eternia Crystal's win-ring / win-pulse /
//!   loss-ring `NewDustPerfect` sites (`:41275-41309`/`:41392-41406`,
//!   `update_eternia_crystal` — the win/loss scene arms are faithful).
//! - 41834/41863 — the Moon Lord core's crash-drama fan + the
//!   per-iteration smoke (`:41803-41870`, `AI_077_MoonLordCore` /
//!   `update_moon_lord_core`).
//! - 42692 — the Moon Lord head's deathray socket fan (`:42674-42698`,
//!   `AI_079_MoonLordHead` / `update_moon_lord_head`).
//! - 43154 — the True Eye's orbit spoke pair (`:43145-43157`,
//!   `AI_081_TrueEyeOfCthulhu` / `update_true_eye`; the deathray socket
//!   fan is the head's 42692 above).
//!
//! Batch 6 (the unclaimed tail before f4's third wave — the window holds
//! ONLY the King Slime's three sites; the gap census + the floater
//! fade-entry follow in the next commits, see research/341, renumbered
//! 64→285→341 per registry-150 §8.7):
//! - 43741/43769/43856 — the King Slime's shrink 10×4 ring / grow-back
//!   10×4 ring / every-tick body 4 (`:43739-43745`/`:43767-43773`/
//!   `:43856-43858`, `AI_015_KingSlime` / `update_king_slime` — WIRED,
//!   the live DustPool).
//! - 39951 — the Nebula Floater's fade-entry 20×242 burst
//!   (`:39949-39956`, the faithful aiStyle-97 machine's `localAI[3]`
//!   one-shot in the `ai[1]==1` fade-out — PARTLY WIRED (the
//!   departure/arrival pair in `update_nebula_floater`; the fade-entry
//!   one-shot is not split out of the stand-in yet); the stand-in's
//!   invented `ai[1]--` countdown + scatter teleport pick are NOT yet
//!   replaced by the C#'s `AI_AttemptToFindTeleportSpot` (`NPC.cs:18985`,
//!   called at `:40014` with range 20, telefrag 12, centred, in-air) +
//!   the strike-hook latch).
//! - 24670 — the Antlion 69's aiStyle-19 fall-drip (`:24667-24680`;
//!   `NpcKind::Antlion` exists, the emitter is not called).
//! - 25009/25026 — the Pixie 75's type-55 + the Ice Elemental 169's
//!   type-92 aiStyle-22 ambient drips (`:25007-25012`/`:25024-25030`;
//!   kinds exist, the emitters are not called).
//! - the Martian Turret 387's materialize ring pair (`:35522`/`:35527`,
//!   aiStyle 73) RETIRED to `npc_ai_style73.rs` (W4-c11): the live
//!   emitter + plan tests own the 8 placements; the e2 duplicate copy was
//!   dropped here.
//! - 37692/37712 — the Shadowflame Apparition 472's aiStyle-86 spawn-in
//!   20×27 ring + the fade drip (`:37682-37701`/`:37704-37721`;
//!   `NpcKind::ShadowFlameApparition` exists, emitters not called).
//! - 37747/37875 — the Squidhead 521's aiStyle-86 spawn-in 2×228 ring +
//!   the every-tick 228 (`:37743-37751`/`:37869-37879`;
//!   `NpcKind::AncientCultistSquidhead` exists, emitters not called).
//! WRITTEN NOT RUN (code-only mode): the witnesses below are compiled
//! by the merge-verify wave, not executed here.

use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// Sites 22396/22403 — Skeletron's blood trail (`NPC.cs:22394-22409`),
/// AFTER the state match and its velocity writes, BEFORE the facing
/// latch: `ai[1] != 2 && ai[1] != 3 && type != 68 && (num168 != 0 ||
/// !expertMode)` — `num168` is the hands-alive count (`:22071-22080`'s
/// scan; the port's `world.skeletron_hands_alive`), expert rides the
/// caller's flag. The C# carries NO rand draws outside `NewDust` here (the
/// velocities are fixed expressions) — only the pool internals roll.
pub fn skeletron_trail(
    x: f32,
    y: f32,
    width: i32,
    height: f32,
    vx: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:22396` — the foot puff: box (30, 10) at
    // (x + width/2 - 15 - vx*5, y + height - 2), type 5, speeds
    // ((0 - vx)*0.2, 3), scale 2. `width / 2` is INTEGER division.
    let idx = dust.new_dust(
        rng,
        ctx,
        world,
        Vec2::new(x + (width / 2) as f32 - 15.0 - vx * 5.0, y + height - 2.0),
        30,
        10,
        5,
        (0.0 - vx) * 0.2,
        3.0,
        0,
        Color::default(),
        2.0,
    );
    // `Dust.cs:206` refusal sentinel: the C# post-writes land in the
    // never-scanned `Main.dust[6000]` spare (`Main.cs:1716`); a scratch
    // pool skips them (a04-s091-4, the twin_drip convention).
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.no_gravity = true; // `:22397`
        d.velocity.x *= 1.3; // `:22398`
        d.velocity.x += vx * 0.4; // `:22399`
        d.velocity.y += 2.0 + vy; // `:22400`
    }
    // `:22401-22408` — two box dusts at (x, y + 120), (width, 60),
    // speeds (vx, vy), scale 2; noGravity, velocity -= (vx, vy), then
    // velocity.Y += 5.
    for _ in 0..2 {
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(x, y + 120.0), width, 60, 5, vx, vy, 0,
            Color::default(), 2.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.velocity -= Vec2::new(vx, vy);
            d.velocity.y += 5.0;
        }
    }
}

/// Sites 26643/27266 — the twins' ambient drip (`NPC.cs:26641-26646` /
/// `:27264-27269`, identical bodies): the `Next(5) == 0` gate EVERY
/// tick (the caller consumes it before the day gate), then one type-5
/// `NewDust` at `(x, y + height*0.25)`, box `(width, (int)(height*0.5))`,
/// speeds `(vx, 2f)`; post-spawn `velocity.X *= 0.5`, `velocity.Y *= 0.1`.
/// `gate` is the already-drawn `Next(5) == 0` result — the gate draw
/// stays at the machine's C# position even on the dust-free entries.
pub fn twin_drip(
    gate: bool,
    x: f32,
    y: f32,
    width: i32,
    height: f32,
    vx: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if !gate {
        return;
    }
    let idx = dust.new_dust(
        rng,
        ctx,
        world,
        Vec2::new(x, y + height * 0.25),
        width,
        (height * 0.5) as i32,
        5,
        vx,
        2.0,
        0,
        Color::default(),
        1.0,
    );
    // On a refused spawn `new_dust` returns the sentinel 6000 (`Dust.cs:105-107`
    // cull / `:206` ChildSafety / passim) and the C# then writes its
    // never-scanned `Main.dust[6000]` (`public static Dust[] dust = new
    // Dust[6001]`, `Main.cs:1716`). The full pool keeps that sentinel slot, so
    // this hits it exactly like the C#. A `DustPool::with_slots(n)` scratch
    // pool has no slot 6000: skip the unobservable write instead of panicking
    // (the `new_dust_perfect`/`clone_dust`/`quick_dust` convention,
    // particles.rs:838-846).
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.velocity.x *= 0.5;
        d.velocity.y *= 0.1;
    }
}

/// Sites 26940/27563 — the twins' spin hand-off burst
/// (`NPC.cs:26932-26941` / `:27555-27564`): 2 × (3 gores × 2 draws
/// `Next(-30, 31) * 0.2`) then 20 type-5 dusts × the same pair. The
/// machine keeps the six gore ARGUMENT pairs at its C# position (the
/// `NewGore` bodies are d55's); this fn draws each dust's velocity pair
/// then rolls the spawn — 20 × (2 argument draws + internals), the
/// sounds (3, 15) stay the machine's queue.
pub fn twin_spin_burst(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..20 {
        let dx = rng.next_range(-30, 31) as f32 * 0.2;
        let dy = rng.next_range(-30, 31) as f32 * 0.2;
        dust.new_dust(
            rng, ctx, world, Vec2::new(x, y), width, height, 5, dx, dy, 0,
            Color::default(), 1.0,
        );
    }
}

/// Sites 26945/27568 — the twins' per-tick spin dust
/// (`NPC.cs:26945` / `:27568`): ONE type-5 box dust every spin tick,
/// also on the hand-off tick AFTER the burst, before the 0.98 damp.
pub fn twin_spin_tick(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let dx = rng.next_range(-30, 31) as f32 * 0.2;
    let dy = rng.next_range(-30, 31) as f32 * 0.2;
    dust.new_dust(
        rng, ctx, world, Vec2::new(x, y), width, height, 5, dx, dy, 0,
        Color::default(), 1.0,
    );
}

/// Site 32701 — the Brain of Cthulhu's retreat-entry burst
/// (`NPC.cs:32691-32704`): inside the `localAI[2]` latch, AFTER the
/// `PlaySound(3)` and the four gore calls (392/393/394/395 — each
/// consumes its argument pair then `Gore.NewGore`'s own 2 kicks,
/// `Gore.cs:1401-1402`: a live pool when passed (`gore`, the 600-slot
/// refusal arm; audit 4 c8671), else a scratch pool like the twins'
/// hand-off in `npc_ai_style30.rs`), 20 type-5 dusts ×
/// `Next(-30, 31) * 0.2` pairs, then the case-15 roar queues (the
/// caller's order).
pub fn brain_retreat_burst(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    gore: Option<&mut tr_core::gore::GorePool>,
) {
    // `:32695-32698` — `Gore.NewGore(position, velocity, 392..395)`:
    // each gore evaluates its argument pair first, then `NewGore` rolls
    // its two velocity kicks (`Gore.cs:1401-1402`) before the next gore.
    // A live pool runs the full-pool refusal (`Gore.cs:1382-1394`, no
    // draws, audit 4 c8671); `None` is the scratch-pool census.
    let mut scratch_gore = None;
    let gore_pool: &mut tr_core::gore::GorePool = match gore {
        Some(g) => g,
        None => scratch_gore.insert(tr_core::gore::GorePool::new()),
    };
    for gore_type in [392, 393, 394, 395] {
        let gx = rng.next_range(-30, 31) as f32 * 0.2;
        let gy = rng.next_range(-30, 31) as f32 * 0.2;
        gore_pool.new_gore(
            rng,
            world,
            Vec2::new(x, y),
            Vec2::new(gx, gy),
            gore_type,
            1.0,
        );
    }
    // `:32699-32702` — the 20-dust loop (site 32701).
    for _ in 0..20 {
        let dx = rng.next_range(-30, 31) as f32 * 0.2;
        let dy = rng.next_range(-30, 31) as f32 * 0.2;
        dust.new_dust(
            rng, ctx, world, Vec2::new(x, y), width, height, 5, dx, dy, 0,
            Color::default(), 1.0,
        );
    }
}

/// Site 39383 — the Flying Dutchman's smoke trail
/// (`NPC.cs:39376-39391`): two iterations, each a `Next(2) != 0` gate;
/// on a pass the offset draws `(NextFloat() - 0.5) * (width - 70)` and
/// `(NextFloat() - 0.5) * 20 + height/2 + 10` (INTEGER `height / 2`)
/// rotate by `rotation`, then ONE type-228 `NewDust(Center, 0, 0)`
/// whose post-writes pin position = Center + offset, velocity zero,
/// noGravity + noLight, fadeIn 1.5, scale 0.5. Runs AFTER the
/// `rotation = velocity.X * 0.025` write (`:39376`), before the arm's
/// end. `RotatedBy` is the double-precision cos/sin form
/// (`Utils.cs:1744-1753`, the pillar port's convention).
pub fn dutchman_trail(
    cx: f32,
    cy: f32,
    width: i32,
    height: i32,
    rotation: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..2 {
        if rng.next_max(2) == 0 {
            continue;
        }
        let ox = (rng.next_float() - 0.5) * (width - 70) as f32;
        let oy = (rng.next_float() - 0.5) * 20.0 + (height / 2) as f32 + 10.0;
        let r = rotation as f64;
        let (cos, sin) = (r.cos() as f32, r.sin() as f32);
        let rx = ox * cos - oy * sin;
        let ry = ox * sin + oy * cos;
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(cx, cy), 0, 0, 228, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.position = Vec2::new(cx + rx, cy + ry);
            d.velocity = Vec2::ZERO;
            d.no_gravity = true;
            d.no_light = true;
            d.fade_in = 1.5;
            d.scale = 0.5;
        }
    }
}

/// Site 39847 — the Stardust Cell (402)'s growth ring
/// (`NPC.cs:39811-39855`): `num1319 = (int)(ai[0] / (300/2f))` (the
/// style's `num1318 = 300`), then `num1319 + 1` iterations, each a
/// `Next(2) != 0` gate; on a pass the type is 226 with scale 0.4
/// (odd iterations 0.65 — the C# writes 226 in both arms), the ring
/// point is `Center + (NextDouble() * 2π).ToRotationVector2() *
/// (12 - num1319*2)`, the spawn box is (24, 24) at point - (12, 12)
/// with speeds (vx/2, vy/2); post-writes: position -= (2, 2),
/// velocity = Normalize(Center - point) * 1.5 * (10 - num1319*2) / 10,
/// noGravity, scale. `customData = this` drops with the field (the
/// S1-E-1 record note). Runs at the arm's END — after the 300-tick
/// Transform early-return (`NPC.cs:39820-39827`),
/// so a transform tick draws nothing. The `ai[0] > 20f` gate
/// (`NPC.cs:39829-39832`) returns before ANY draw: `ai[0] <= 20` rolls no
/// `Next(2)` at all. `Vector2.Normalize` (FNA) is the unguarded double-sqrt
/// `1f / (float)Math.Sqrt(X*X+Y*Y)` (A02-0131); the ring radius here
/// (12 or 10) is never zero. The velocity follows the C# left-to-right
/// f32 order (`NPC.cs:39850`: `((norm * 1.5f) * (10f - num*2f)) / 10f`).
pub fn stardust_cell_ring(
    cx: f32,
    cy: f32,
    vx: f32,
    vy: f32,
    ai0: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `NPC.cs:39820-39827`: the 300-tick Transform early-return (`ai[0]
    // >= 300f`) draws nothing; `:39829-39832`: `if (!(ai[0] > 20f))
    // return;` — the ring neither rolls its `Next(2)` gates nor spawns
    // while `ai0 <= 20`.
    if ai0 >= 300.0 {
        return;
    }
    if !(ai0 > 20.0) {
        return;
    }
    let num1319 = (ai0 / (300.0 / 2.0)) as i32;
    for i in 0..num1319 + 1 {
        if rng.next_max(2) == 0 {
            continue;
        }
        let scale = if i % 2 == 1 { 0.65 } else { 0.4 };
        // `:39846` — `(float)NextDouble() * ((float)π * 2f)`: the product is
        // rounded to f32 before `ToRotationVector2` (`Utils.cs:1733-1736`).
        let ang = (rng.next_float() * (std::f32::consts::PI * 2.0)) as f64;
        let radius = 12.0 - (num1319 * 2) as f32;
        let px = cx + ang.cos() as f32 * radius;
        let py = cy + ang.sin() as f32 * radius;
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(px - 12.0, py - 12.0), 24, 24, 226,
            vx / 2.0, vy / 2.0, 0, Color::default(), 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.position -= Vec2::new(2.0, 2.0);
            // `NPC.cs:39850` — `Vector2.Normalize(center40 - vector197)` is
            // FNA's unguarded `1f / (float)Math.Sqrt(X*X + Y*Y)` (A02-0131).
            let n = normalize_xna(Vec2::new(cx - px, cy - py));
            // Left-to-right f32 evaluation —
            // `Normalize(center - point) * 1.5f * (10f - num*2f) / 10f`.
            let v = n * 1.5;
            let v = v * (10.0 - (num1319 * 2) as f32);
            d.velocity = v / 10.0;
            d.no_gravity = true;
            d.scale = scale;
        }
    }
}

/// Sites 37139/37148 — the Moon Leech Clot (401)'s attached rings
/// (`NPC.cs:37136-37152`): six type-229 dusts on the
/// `-UnitY * height/2` spinner at `i * 2π/6` (velocity = -UnitY,
/// noGravity, scale 0.7), then three type-229 dusts on the
/// `-UnitY * height/6` spinner at `i * 2π/6` (speeds (0, -2),
/// noGravity, scale 1.5). Both spawn boxes are 0×0 at
/// `Center - (4, 4) + spun`. `customData = this` drops with the field.
/// The C#'s lerp-to-the-leech-anchor (`:37127-37131`) needs the
/// sibling/proj pools — the port's stand-in keeps the blob at its own
/// position (the `update_moon_leech_blob` deviation note); the rings
/// read that Centre. NO rand draws outside the pool internals.
pub fn moon_leech_rings(
    cx: f32,
    cy: f32,
    height: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let step = std::f32::consts::PI * 2.0;
    for i in 0..6 {
        // (0, -h/2).RotatedBy(i*2π/6) — the C# f32 multiply THEN divide
        // (`NPC.cs:37139`), not `i * (2π/6)`.
        let a = (i as f32 * step) / 6.0;
        let (cos, sin) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
        let (sx, sy) = ((-height / 2.0) * -sin, (-height / 2.0) * cos);
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(cx - 4.0 + sx, cy - 4.0 + sy), 0, 0, 229,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        let Some(d) = dust.slots_mut().get_mut(idx) else {
            continue;
        };
        d.velocity = Vec2::new(0.0, -1.0);
        d.no_gravity = true;
        d.scale = 0.7;
    }
    for i in 0..3 {
        let a = (i as f32 * step) / 6.0;
        let (cos, sin) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
        let (sx, sy) = ((-height / 6.0) * -sin, (-height / 6.0) * cos);
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(cx - 4.0 + sx, cy - 4.0 + sy), 0, 0, 229,
            0.0, -2.0, 0, Color::default(), 1.0,
        );
        let Some(d) = dust.slots_mut().get_mut(idx) else {
            continue;
        };
        d.no_gravity = true;
        d.scale = 1.5;
    }
}

// =====================================================================
// W4-e2 batch 5 — the line-order continuation (20 sites after batch 4).
// The emitters below cover SolarGoop 519, AncientLight 522, AncientDoom
// 523 and SandElemental 541: the `NpcKind` variants exist and the
// npc_ai_style99/100/101/102 machines own the dust inline; the dust
// bodies + RNG order are pinned here as the reference copies (the
// `npc_ai_style9` solar-flare-helper precedent), currently uncalled.
// =====================================================================

/// `Vector2.UnitY.RotatedByRandom(max)` (`Utils.cs:1777-1780` +
/// `:1744-1753`): TWO `NextDouble` draws (+max then −max), then the
/// double cos/sin rotation of (0, 1) → (−sin, cos). The pillar port's
/// convention, lifted here for the batch-5 emitters.
fn rotated_unit_y_random(rng: &mut UnifiedRandom, max_radians: f64) -> (f32, f32) {
    let angle = rng.next_double() * max_radians - rng.next_double() * max_radians;
    (-(angle.sin() as f32), angle.cos() as f32)
}

/// `Utils.RandomVector2(random, min, max)` (`Utils.cs:2591-2594`):
/// `(max - min) * (float)NextDouble() + min` per axis, X then Y.
fn random_vector2(rng: &mut UnifiedRandom, min: f32, max: f32) -> Vec2 {
    let x = (max - min) * rng.next_double() as f32 + min;
    let y = (max - min) * rng.next_double() as f32 + min;
    Vec2::new(x, y)
}

/// XNA `Vector2.Length()`: `(float)Math.Sqrt((double)(x*x + y*y))` — the
/// f32 squared-sum widened to f64 for the root, cast back to f32 (the
/// style99/100 `sqrt_f32` shape).
fn length_xna(v: Vec2) -> f32 {
    ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32
}

/// Sites 40397/40409 — the Solar Goop (519)'s launch burst + trail
/// (`NPC.cs:40392-40426`, aiStyle 99). The `localAI[0] == 0` one-shot
/// fires 13 type-6 dusts at (position, width, height) with speeds
/// (vx*0.5, vy*0.5), alpha 90, scale 2.5; post-writes noGravity, fadeIn
/// 1, velocity *= 4, noLight. Then EVERY tick 3 iterations of a
/// `Next(3) < 2` gate; on a pass one type-6 dust (same spawn args),
/// post-writes noGravity, velocity *= 0.2, fadeIn 1, then a `Next(6)`
/// draw: on 0 velocity *= 30 + noGravity=false + noLight, else velocity
/// = DirectionFrom(dust.position) * velocity.Length() (the NPC-centre
/// outward normal × the speed). `NpcKind::SolarGoop` exists; the style-99
/// machine owns the dust inline (this emitter is the uncalled reference).
pub fn solar_goop_launch_burst(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..13 {
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(x, y), width, height, 6,
            vx * 0.5, vy * 0.5, 90, Color::default(), 2.5,
        );
        let Some(d) = dust.slots_mut().get_mut(idx) else {
            continue;
        };
        d.no_gravity = true;
        d.fade_in = 1.0;
        d.velocity *= 4.0;
        d.no_light = true;
    }
}

/// Site 40409 — the Solar Goop's per-tick 3-iteration trail (the
/// `for (num1447 = 0; num1447 < 3; ...)` loop, `:40405-40426`). The
/// caller runs this EVERY tick after the launch burst (the C# loop is
/// outside the `localAI[0]` latch). `cx/cy` = the NPC centre for the
/// `DirectionFrom` outward normal.
pub fn solar_goop_trail(
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..3 {
        if rng.next_max(3) < 2 {
            let idx = dust.new_dust(
                rng, ctx, world, Vec2::new(x, y), width, height, 6,
                vx * 0.5, vy * 0.5, 90, Color::default(), 2.5,
            );
            // The `Next(6)` draw is outside the guard: the C# draws it even
            // when `NewDust` refused (slot 6000), only the write is skipped.
            let pass = rng.next_max(6) == 0;
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.no_gravity = true;
                d.velocity *= 0.2;
                d.fade_in = 1.0;
                if pass {
                    d.velocity *= 30.0;
                    d.no_gravity = false;
                    d.no_light = true;
                } else {
                    // DirectionFrom(dust.position) = Normalize(Center - pos).
                    // `velocity.Length()` is the double-sqrt f32 cast (A02-0131).
                    let speed = length_xna(d.velocity);
                    d.velocity = normalize_xna(Vec2::new(cx - d.position.x, cy - d.position.y)) * speed;
                }
            }
        }
    }
}

/// Sites 40461/40473 — the Ancient Light (522)'s launch burst + trail
/// (`NPC.cs:40454-40489`, aiStyle 100). The `localAI[0] == 0` one-shot
/// writes velocity = (ai[2], ai[3]) THEN fires 13 type-261 dusts (same
/// shape as the goop's: alpha 90, scale 2.5, noGravity/fadeIn 1/×4/
/// noLight). Then EVERY tick 2 iterations of a
/// `Next(10 - (int)Math.Min(7f, velocity.Length())) < 1` gate; on a pass
/// one type-261 dust, post-writes noGravity, velocity *= 0.2, fadeIn
/// 0.4, then a `Next(6)` draw: on 0 velocity *= 5 + noLight, else the
/// DirectionFrom outward normal × speed. STAGED.
pub fn ancient_light_launch_burst(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..13 {
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(x, y), width, height, 261,
            vx * 0.5, vy * 0.5, 90, Color::default(), 2.5,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.fade_in = 1.0;
            d.velocity *= 4.0;
            d.no_light = true;
        }
    }
}

/// Site 40473 — the Ancient Light's per-tick 2-iteration trail
/// (`:40469-40489`). The gate bound is `10 - (int)min(7, |velocity|)`
/// (the C# `Math.Min(7f, base.velocity.Length())` — the f32 length,
/// truncated to int). `cx/cy` = the NPC centre.
pub fn ancient_light_trail(
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:40471` — `velocity.Length()` is XNA's double-sqrt f32 cast (A02-0131).
    let vlen = length_xna(Vec2::new(vx, vy));
    let bound = 10 - (vlen.min(7.0) as i32);
    for _ in 0..2 {
        if rng.next_max(bound) < 1 {
            let idx = dust.new_dust(
                rng, ctx, world, Vec2::new(x, y), width, height, 261,
                vx * 0.5, vy * 0.5, 90, Color::default(), 2.5,
            );
            // Unconditional `Next(6)` draw, guarded write (as the goop trail).
            let pass = rng.next_max(6) == 0;
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.no_gravity = true;
                d.velocity *= 0.2;
                d.fade_in = 0.4;
                if pass {
                    d.velocity *= 5.0;
                    d.no_light = true;
                } else {
                    // `:40486` — `velocity.Length()` (A02-0131).
                    let speed = length_xna(d.velocity);
                    d.velocity = normalize_xna(Vec2::new(cx - d.position.x, cy - d.position.y)) * speed;
                }
            }
        }
    }
}

/// Sites 40541/40551/40561 — the Ancient Doom (523)'s three ring gates
/// (`NPC.cs:40538-40567`, aiStyle 101 — `SetDefaults` `:15835` gives 523
/// the style; the Squidhead 521 is aiStyle 86, `:15808`, and owns
/// 37747/37875 instead). Three SEQUENTIAL `Next(6) == 0`
/// gates (each draws even when the previous passed). On a pass:
/// gate 1 — vector210 = UnitY.RotatedByRandom(2π), NewDust(Center -
/// vector210*20, 0, 0, 27), post: noGravity, position = Center -
/// vector210 * Next(10,21) * scale, velocity = vector210.RotatedBy(π/2)
/// * 4, scale = 0.5 + NextFloat, fadeIn 0.5. Gate 2 — vector211 =
/// UnitY.RotatedByRandom(2π), NewDust(Center - vector211*30, 0, 0, 240),
/// post: noGravity, position = Center - vector211*20*scale, velocity =
/// vector211.RotatedBy(-π/2) * 2, scale = 0.5 + NextFloat, fadeIn 0.5.
/// Gate 3 — vector212 = UnitY.RotatedByRandom(2π), NewDust(Center -
/// vector212*30, 0, 0, 240), post: position = Center - vector212*20*
/// scale, velocity = Zero, scale = 0.5 + NextFloat, fadeIn 0.5, noLight
/// (NO noGravity). STAGED.
pub fn ancient_doom_rings(
    cx: f32,
    cy: f32,
    scale: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // Gate 1 (:40538-40547) — the 27 ring.
    if rng.next_max(6) == 0 {
        let (rx, ry) = rotated_unit_y_random(rng, 6.2831854820251465);
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(cx - rx * 20.0, cy - ry * 20.0), 0, 0, 27,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        // The draws stay unconditional; only the slot write is guarded.
        // `Center - vector210 * Next(10,21) * scale` — left-to-right:
        // (v * Next) * scale, NOT v * (Next * scale).
        let n = rng.next_range(10, 21) as f32;
        let sc = rng.next_float();
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.position = Vec2::new(cx - (rx * n) * scale, cy - (ry * n) * scale);
            // vector210.RotatedBy(1.5707963705062866) — the DOUBLE cos/sin
            // form (Utils.cs:1675-1684); the literal is the f32 π/2 widened,
            // so cos ≈ -4.37e-8, NOT exactly 0 (the (-y, x) shortcut drops
            // that term).
            let r = 1.5707963705062866f64;
            let (c, s) = (r.cos() as f32, r.sin() as f32);
            d.velocity = Vec2::new(rx * c - ry * s, rx * s + ry * c) * 4.0;
            d.scale = 0.5 + sc;
            d.fade_in = 0.5;
        }
    }
    // Gate 2 (:40548-40557) — the 240 ring, -π/2 rotation.
    if rng.next_max(6) == 0 {
        let (rx, ry) = rotated_unit_y_random(rng, 6.2831854820251465);
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(cx - rx * 30.0, cy - ry * 30.0), 0, 0, 240,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        let sc = rng.next_float();
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.position = Vec2::new(cx - (rx * 20.0) * scale, cy - (ry * 20.0) * scale);
            // RotatedBy(-1.5707963705062866) — the double cos/sin form.
            let r = -1.5707963705062866f64;
            let (c, s) = (r.cos() as f32, r.sin() as f32);
            d.velocity = Vec2::new(rx * c - ry * s, rx * s + ry * c) * 2.0;
            d.scale = 0.5 + sc;
            d.fade_in = 0.5;
        }
    }
    // Gate 3 (:40558-40567) — the 240 still ring (NO noGravity).
    if rng.next_max(6) == 0 {
        let (rx, ry) = rotated_unit_y_random(rng, 6.2831854820251465);
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(cx - rx * 30.0, cy - ry * 30.0), 0, 0, 240,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        let sc = rng.next_float();
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.position = Vec2::new(cx - (rx * 20.0) * scale, cy - (ry * 20.0) * scale);
            d.velocity = Vec2::ZERO;
            d.scale = 0.5 + sc;
            d.fade_in = 0.5;
            d.no_light = true;
        }
    }
}

/// Site 40634 — the Sand Elemental (541)'s bottom sand pair
/// (`NPC.cs:40624-40645`, aiStyle 102). Two iterations of a
/// `Next(2) != 0` gate; on a pass one type-268 NewDust(Bottom, 0, 0),
/// post: position = Lerp(BottomLeft+(0,-12), BottomRight, NextFloat per
/// axis) + (-spriteDirection*10, -4); iteration 1 overrides position =
/// Bottom + RandomVector2(-6, 6); color = (222,108,48)*0.7, scale 0.8,
/// velocity.Y += -0.3 + max(vy*2, 0), velocity.X += spriteDirection*0.2.
/// The `netOffset` round-trips to zero (single-player). STAGED.
pub fn sand_elemental_bottom_sand(
    bottom_x: f32,
    bottom_y: f32,
    bottom_left_x: f32,
    bottom_right_x: f32,
    sprite_direction: i32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `new Color(222, 108, 48) * 0.7f` — XNA's `(int)(channel*scale)`
    // truncation (the `xna_scale_color` convention).
    let c = crate::render::special_tiles::xna_scale_color([222, 108, 48, 255], 0.7);
    let color = Color::new(c[0], c[1], c[2], c[3]);
    let num1391 = -0.3 + (vy * 2.0).max(0.0);
    for num1392 in 0..2 {
        if rng.next_max(2) != 0 {
            let idx = dust.new_dust(
                rng, ctx, world, Vec2::new(bottom_x, bottom_y), 0, 0, 268,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            // The lerp floats and the iteration-1 RandomVector2 draw run
            // regardless of the refusal; only the slot write is guarded.
            let tx = rng.next_float();
            let ty = rng.next_float();
            let lx = bottom_left_x + (bottom_right_x - bottom_left_x) * tx;
            let ly = (bottom_y - 12.0) + (bottom_y - (bottom_y - 12.0)) * ty;
            let rv = if num1392 == 1 {
                Some(random_vector2(rng, -6.0, 6.0))
            } else {
                None
            };
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.position = Vec2::new(
                    lx + (-sprite_direction as f32 * 10.0),
                    ly + (-4.0),
                );
                if let Some(rv) = rv {
                    d.position = Vec2::new(bottom_x + rv.x, bottom_y + rv.y);
                }
                d.color = color;
                d.scale = 0.8;
                d.velocity.y += num1391;
                d.velocity.x += sprite_direction as f32 * 0.2;
            }
        }
    }
}

/// Site 40744 — the Sand Elemental's CatmullRom tether
/// (`NPC.cs:40709-40751`, aiStyle 102). Runs while `0 < ai[0] < 114`
/// and `num1396 = (ai[0]-54)/30` is in `[0, 0.95)`. For each owned 658
/// projectile centre `item3`: value3/value4 = CatmullRom(anchor+(0,1500),
/// anchor, item3, item3+(0,1500), num1396 / num1396+0.05); the dust count
/// is 2 (3 if |value3-value4|>5, 4 if >10); per dust one type-269
/// NewDust(anchor, 0, 0), post: position = Lerp(value3, value4, i/count)
/// + RandomVector2(-2, 2), noLight, scale = 0.3 + num1396. `anchor` =
/// Center + UnitX*direction*50 - UnitY*6 (vector217). STAGED — the
/// caller supplies the 658 centres (the projectile pool walk).
pub fn sand_elemental_tether(
    anchor: Vec2,
    ai0: f32,
    proj_centers: &[Vec2],
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num1396 = (ai0 - 54.0) / 30.0;
    if !(num1396 < 0.95 && num1396 >= 0.0) {
        return;
    }
    let off = Vec2::new(0.0, 1500.0);
    for &item3 in proj_centers {
        let value3 = catmull_rom(anchor + off, anchor, item3, item3 + off, num1396);
        let value4 = catmull_rom(anchor + off, anchor, item3, item3 + off, num1396 + 0.05);
        // FNA `Vector2.Distance`: the f32 squared sum, the root in f64.
        let dist = {
            let dx = value3.x - value4.x;
            let dy = value3.y - value4.y;
            ((dx * dx + dy * dy) as f64).sqrt() as f32
        };
        let mut count = 2.0f32;
        if dist > 5.0 {
            count = 3.0;
        }
        if dist > 10.0 {
            count = 4.0;
        }
        let mut i = 0.0f32;
        while i < count {
            let idx = dust.new_dust(
                rng, ctx, world, anchor, 0, 0, 269,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            // The RandomVector2 draw is unconditional; only the write skips.
            let rv = random_vector2(rng, -2.0, 2.0);
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                let t = i / count;
                let lerp = value3 + (value4 - value3) * t;
                d.position = lerp + rv;
                d.no_light = true;
                d.scale = 0.3 + num1396;
            }
            i += 1.0;
        }
    }
}

/// FNA `Vector2.Normalize`: `val = 1f / (float)Math.Sqrt(X*X + Y*Y)`, then
/// both axes `*= val` — UNGUARDED, so a zero vector yields NaN exactly like
/// the C# (the `npc_ai_style117::normalize_xna` body).
fn normalize_xna(v: Vec2) -> Vec2 {
    let val = 1.0f32 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
    Vec2::new(v.x * val, v.y * val)
}

/// FNA `MathHelper.CatmullRom` per axis: `amountSquared = amount * amount`
/// and `amountCubed = amountSquared * amount` are the C# `double` locals
/// (the f32 products widened), the cubic sum runs in f64 and the result is
/// cast to f32 once.
fn catmull_rom_axis(p1: f32, p2: f32, p3: f32, p4: f32, amount: f32) -> f32 {
    let amount_squared = (amount * amount) as f64;
    let amount_cubed = amount_squared * amount as f64;
    let (v1, v2, v3, v4) = (p1 as f64, p2 as f64, p3 as f64, p4 as f64);
    let cubic = (2.0 * v2 + ((p3 - p1) * amount) as f64)
        + (2.0 * v1 - 5.0 * v2 + 4.0 * v3 - v4) * amount_squared
        + (3.0 * v2 - v1 - 3.0 * v3 + v4) * amount_cubed;
    (0.5 * cubic) as f32
}

/// `Vector2.CatmullRom` (FNA): `MathHelper.CatmullRom` per axis, X then Y.
fn catmull_rom(p1: Vec2, p2: Vec2, p3: Vec2, p4: Vec2, t: f32) -> Vec2 {
    Vec2::new(
        catmull_rom_axis(p1.x, p2.x, p3.x, p4.x, t),
        catmull_rom_axis(p1.y, p2.y, p3.y, p4.y, t),
    )
}

/// Sites 39951/39987/40000 — the Nebula Floater (420)'s three 20×242
/// teleport bursts (`NPC.cs:39949-39956`/`:39985-39992`/`:39998-40005`,
/// aiStyle 97). All three are the IDENTICAL body: 20 type-242
/// NewDust(position, width, height) with default speeds/alpha/colour/
/// scale; post-writes velocity *= 3, noGravity, scale 2.5. The C# fires
/// them at the `localAI[3]` one-shot (the ai[1]==1 fade entry), the
/// `ai[2]!=0 && ai[3]!=0` teleport departure (OLD position) and arrival
/// (NEW position). The departure/arrival pair is WIRED in
/// `update_nebula_floater`; the machine itself is still the port's
/// stand-in for the movement/spot half (the `ai[1]--` countdown and the
/// scatter pick are NOT the C# `AI_AttemptToFindTeleportSpot`), and the
/// fade-entry 39951 burst has no separate site yet.
pub fn nebula_floater_teleport_burst(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..20 {
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(x, y), width, height, 242,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.velocity *= 3.0;
            d.no_gravity = true;
            d.scale = 2.5;
        }
    }
}

// =====================================================================
// W4-e2 batch 6 — the King Slime's teleport rings + body drip (3 sites).
// The :42873-44037 window's only unclaimed sites (f4's third wave owns
// 44037+). WIRED inline in `npc.rs::update_king_slime` on the live
// DustPool / UpdateNPCs stream.
// =====================================================================

/// Sites 43741/43769 — the King Slime's shrink / grow-back teleport rings
/// (`NPC.cs:43739-43744` / `:43767-43772`, AI_015). IDENTICAL bodies: 10
/// type-4 `NewDust(position + UnitX*-20, width+40, height, 4, vx, vy,
/// 150, Color(78,136,255,80), 2)`; post-writes noGravity then
/// `velocity *= vel_mult` (0.5 shrink / 2 grow). The shrink loop is gated
/// `!flag3` (the teleport tick itself spawns none); the grow loop runs
/// every tick of state 6. No explicit `Main.rand` draws outside the pool.
pub fn king_slime_teleport_ring(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    vel_mult: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let color = Color::new(78, 136, 255, 80);
    for _ in 0..10 {
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(x - 20.0, y), width + 40, height, 4,
            vx, vy, 150, color, 2.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.velocity *= vel_mult;
        }
    }
}

/// Site 43856 — the King Slime's every-tick body drip (`NPC.cs:43856-
/// 43858`, AI_015): ONE type-4 `NewDust(position, width, height, 4, vx,
/// vy, 255, Color(0,80,255,80), scale*1.2)`; post noGravity, velocity *=
/// 0.5. Runs AFTER the movement block, BEFORE the `life <= 0` return and
/// the hp-scale write — so it reads the PRE-resize box and scale.
pub fn king_slime_body_drip(
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    scale: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let color = Color::new(0, 80, 255, 80);
    let idx = dust.new_dust(
        rng, ctx, world, Vec2::new(x, y), width, height, 4,
        vx, vy, 255, color, scale * 1.2,
    );
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.no_gravity = true;
        d.velocity *= 0.5;
    }
}

// =====================================================================
// W4-e2 batch 6 — the :21562-39039 gap's unclaimed sites (9). d52's
// first-40 lane ends at 21562; e2's pillar batch starts at 39007. The
// gap's kinds are either unported (Antlion 69, Pixie 75, Ice Elemental
// 169, Shadowflame Apparition 472, Squidhead 521 — no NpcKind) or their
// machines are unwired (Martian Turret 387, npc_ai_style73's plan seam).
// STAGED: the dust bodies + RNG order are pinned here; the machines
// arrive with the wiring wave (the npc_ai_style9 solar-flare precedent).
// =====================================================================

/// Site 24670 — the Antlion (69)'s aiStyle-19 fall-drip (`NPC.cs:24667-
/// 24680`). The caller's machine runs the `Next(2) == 0` gate EVERY tick
/// the body is airborne (the `flag29` ground check returned false); on a
/// pass ONE type-32 `NewDust((x-4, y+height-8), width+8, 24, 32, 0,
/// vy/2)`; post `velocity.X *= 0.4`, `velocity.Y *= -1`, then the SECOND
/// `Next(2) == 0` gate (`NPC.cs:24673`, drawn here AFTER `NewDust`'s
/// internal rolls) adds noGravity + scale += 0.2. `gate` is the caller's
/// already-drawn outer result. STAGED.
pub fn antlion_fall_drip(
    gate: bool,
    x: f32,
    y: f32,
    width: i32,
    height: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if !gate {
        return;
    }
    let idx = dust.new_dust(
        rng, ctx, world, Vec2::new(x - 4.0, y + height - 8.0), width + 8, 24, 32,
        0.0, vy / 2.0, 0, Color::default(), 1.0,
    );
    // The second `Next(2)` stays unconditional; only the slot write skips.
    let boost = rng.next_max(2) == 0;
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.velocity.x *= 0.4;
        d.velocity.y *= -1.0;
        if boost {
            d.no_gravity = true;
            d.scale += 0.2;
        }
    }
}

/// Site 25009 — the Pixie (75)'s aiStyle-22 ambient drip (`NPC.cs:25007-
/// 25012`): the `Next(6) == 0` gate, then ONE type-55 `NewDust(position,
/// width, height, 55, 0, 0, 200, this.color)`; post `velocity *= 0.3`.
/// `gate` is the already-drawn result; `color` is the NPC's tint (the
/// Pixie's `SetDefaults` color). STAGED.
pub fn pixie_ambient_drip(
    gate: bool,
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    color: Color,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if !gate {
        return;
    }
    let idx = dust.new_dust(
        rng, ctx, world, Vec2::new(x, y), width, height, 55,
        0.0, 0.0, 200, color, 1.0,
    );
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.velocity *= 0.3;
    }
}

/// Site 25026 — the Ice Elemental (169)'s aiStyle-22 ambient drip
/// (`NPC.cs:25024-25030`): the `Next(3) == 0` gate, then ONE type-92
/// `NewDust(position, width, height, 92, 0, 0, 200)`; post `velocity *=
/// 0.3`, noGravity. The `:25022` centre AddLight + `alpha = 30` are the
/// visual lane's (zero RNG). `gate` is the already-drawn result. STAGED.
pub fn ice_elemental_ambient_drip(
    gate: bool,
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if !gate {
        return;
    }
    let idx = dust.new_dust(
        rng, ctx, world, Vec2::new(x, y), width, height, 92,
        0.0, 0.0, 200, Color::default(), 1.0,
    );
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.velocity *= 0.3;
        d.no_gravity = true;
    }
}

/// Sites 37692/37712 — the Shadowflame Apparition (472)'s aiStyle-86
/// spawn-in ring + fade drip (`NPC.cs:37664-37723`). The `localAI[0]==0`
/// one-shot fires the 20×27 ring: per dust the position is `Center -
/// (0,18) + normalize(Next(-100,101), Next(-100,101)) * (Next(0,100)*0.1)`,
/// the velocity is `-normalize(that offset) * (Next(50,90)*0.2) * 0.3`;
/// `NewDust(center31, 1, 1, 27)`, post velocity = the computed value,
/// alpha 100, then `Next(2)==0` adds noGravity + scale += 0.3. The fade
/// drip (37712) runs while `localAI[0] < 120`: the count is the FLOAT
/// `(1 - localAI[0]/120) * 20` (the C#'s `(float)num1277 < num1276`
/// loop), each gated `Next(5)==0`, ONE type-27 `NewDust(position, width,
/// height, 27)`; post alpha 100, velocity *= 0.3, velocity += base.velocity
/// * 0.75, noGravity. STAGED — no NpcKind yet.
pub fn shadowflame_apparition_spawn_ring(
    cx: f32,
    cy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..20 {
        // `center31 = Center - (0, 18)`.
        let (mut px, mut py) = (cx, cy - 18.0);
        // `vector167 = (Next(-100,101), Next(-100,101))`, normalize, then
        // `*= Next(0,100) * 0.1` — the position offset.
        let ox = rng.next_range(-100, 101) as f32;
        let oy = rng.next_range(-100, 101) as f32;
        let mut v = normalize_xna(Vec2::new(ox, oy));
        let r = rng.next_range(0, 100) as f32 * 0.1;
        v *= r;
        px += v.x;
        py += v.y;
        // Re-normalize the offset, then `*= Next(50,90) * 0.2` — the
        // velocity magnitude (the C# re-normalizes vector167 AFTER the
        // position add, so the direction is the unit offset again).
        let mut vel = normalize_xna(v);
        let speed = rng.next_range(50, 90) as f32 * 0.2;
        vel *= speed;
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(px, py), 1, 1, 27,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        // The post `Next(2)` is unconditional; only the slot write skips.
        let boost = rng.next_max(2) == 0;
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.velocity = vel * -0.3;
            d.alpha = 100;
            if boost {
                d.no_gravity = true;
                d.scale += 0.3;
            }
        }
    }
}

/// Site 37712 — the Shadowflame Apparition's fade drip (the second half
/// of the 37692/37712 pair). `count` is the FLOAT bound `(1 -
/// localAI[0]/120) * 20` AFTER the increment; the loop runs while
/// `(float)i < count`. Each iteration draws `Next(5)==0` (`NPC.cs:37709`)
/// immediately before that iteration's NewDust, so iteration k+1's gate
/// follows iteration k's NewDust rolls; on a pass ONE type-27 box dust,
/// post alpha 100, velocity *= 0.3, velocity += (vx,vy)*0.75, noGravity.
/// STAGED.
pub fn shadowflame_apparition_fade_drip(
    count: f32,
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    vx: f32,
    vy: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let mut i = 0.0f32;
    while i < count {
        if rng.next_max(5) == 0 {
            let idx = dust.new_dust(
                rng, ctx, world, Vec2::new(x, y), width, height, 27,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.alpha = 100;
                d.velocity *= 0.3;
                d.velocity += Vec2::new(vx, vy) * 0.75;
                d.no_gravity = true;
            }
        }
        i += 1.0;
    }
}

/// Sites 37747/37875 — the Squidhead (521)'s aiStyle-86 spawn-in 2×228
/// ring + the every-tick 228 (`NPC.cs:37724-37753`/`:37869-37880`). The
/// spawn-in (localAI[0] < 120) fires 2 iterations of `NewDust(position -
/// (10,10), width+20, height+20, 228, 0, 0, 100, default, 2)`; post
/// noGravity + noLight. The every-tick site (37875) is the SAME body but
/// ONE iteration (the C#'s `for num1297 < 1`). `iterations` is 2 for the
/// spawn-in, 1 for the every-tick. STAGED — no NpcKind yet.
pub fn squidhead_228_ring(
    iterations: i32,
    x: f32,
    y: f32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..iterations {
        let idx = dust.new_dust(
            rng, ctx, world, Vec2::new(x - 10.0, y - 10.0), width + 20, height + 20, 228,
            0.0, 0.0, 100, Color::default(), 2.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.no_light = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::new("e2".into(), 200, 200)
    }

    /// A permissive ctx: the whole world on-screen, the full budget —
    /// the pool never culls (the `update_rng` scratch convention).
    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        }
    }

    fn active(pool: &DustPool) -> Vec<usize> {
        (0..6000).filter(|&i| pool.slot(i).active).collect()
    }

    /// W4-e2 — sites 22285/22292: three dusts, fixed velocities, no
    /// explicit draws. The foot puff's post-chain lands
    /// vx' = ((-vx*0.2) + jitter)*1.3 + vx*0.4 — re-derived against a
    /// mirrored stream through the same pool call.
    #[test]
    fn w4_e2_skeletron_trail_spawns_three_and_chains_the_foot_puff() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = UnifiedRandom::new(11);
        let mut mpool = DustPool::new();
        skeletron_trail(1000.0, 900.0, 100, 100.0, 2.0, -1.0, &mut rng, &mut pool, &c, &w);
        let idx = mpool.new_dust(
            &mut mirror, &c, &w,
            Vec2::new(1000.0 + 50.0 - 15.0 - 10.0, 900.0 + 100.0 - 2.0),
            30, 10, 5, -0.4, 3.0, 0, Color::default(), 2.0,
        );
        let md = mpool.slot_mut(idx);
        md.no_gravity = true;
        md.velocity.x *= 1.3;
        md.velocity.x += 0.8;
        md.velocity.y += 1.0;
        assert_eq!(active(&pool).len(), 3, "1 foot puff + 2 box dusts");
        assert_eq!(pool.slot(0).position, mpool.slot(0).position);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert!(pool.slot(0).no_gravity);
        // `Dust.cs:190-191`: scale = (1 + Next(-20,21)*0.01) * Scale --
        // the mirror's identical draw pins the foot puff exactly.
        assert_eq!(pool.slot(0).scale, mpool.slot(0).scale);
        assert!((1.6..=2.4).contains(&pool.slot(0).scale), "Scale 2 x [0.8, 1.2]");
        // The box pair: velocity -= (vx, vy) then +5 Y; each scale is
        // the same C# 2 x [0.8, 1.2] random product.
        for i in 1..3 {
            assert!(pool.slot(i).no_gravity);
            assert!((1.6..=2.4).contains(&pool.slot(i).scale), "Scale 2 x [0.8, 1.2]");
        }
    }

    /// W4-e2 — sites 26462/27076: a failed gate draws NOTHING (the
    /// machine already consumed the Next(5)); a passed gate spawns one
    /// type-5 with the quarter-height anchor and the damp chain.
    #[test]
    fn w4_e2_twin_drip_gates_and_damps() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(3);
        twin_drip(false, 500.0, 500.0, 100, 110.0, 4.0, &mut rng, &mut pool, &c, &w);
        assert!(active(&pool).is_empty(), "the failed gate spawns nothing");
        twin_drip(true, 500.0, 500.0, 100, 110.0, 4.0, &mut rng, &mut pool, &c, &w);
        assert_eq!(active(&pool).len(), 1);
        let d = pool.slot(0);
        assert_eq!(d.dust_type, 5);
        assert!(d.position.y >= 527.5 && d.position.y < 527.5 + 55.0);
        // vx' = (4 + jitter) * 0.5 -- `Dust.cs:172` jitters by
        // Next(-20,21)*0.1 = [-2.0, 2.0], so vx' in [1.0, 3.0].
        assert!(d.velocity.x >= 1.0 && d.velocity.x <= 3.0);
    }

    /// a04-s091-4 (cross-file sweep 2) — a REFUSED spawn returns the
    /// `DUST_SENTINEL` 6000 (`Dust.cs:105-107` / `:206`), which exists only on
    /// the full `Main.dust` pool (`public static Dust[] dust = new
    /// Dust[6001]`, `Main.cs:1716`). On a `with_slots(n)` scratch pool there
    /// is no slot 6000: the post-spawn damp must skip instead of indexing past
    /// the array (the `particles.rs:838-846` convention).
    #[test]
    fn w4_e2_twin_drip_skips_the_damp_on_a_refused_scratch_pool_spawn() {
        let w = world();
        let c = ctx();
        // One usable slot (`with_slots(1)` = indices 0..=1): occupying it
        // forces the refusal; the damp used to index slot 6000 and panic.
        let mut pool = DustPool::with_slots(1);
        let mut rng = UnifiedRandom::new(5);
        pool.slot_mut(0).active = true;
        twin_drip(true, 500.0, 500.0, 100, 110.0, 4.0, &mut rng, &mut pool, &c, &w);
        assert!(pool.slot(0).active, "the occupied slot stays untouched");
        assert_eq!(pool.slot(0).velocity, Vec2::ZERO);
        assert!(!pool.slot(1).active, "the refused spawn writes no body");
    }

    /// W4-e2 — sites 26755/27369 + 26760/27374: the burst is 20 dusts,
    /// the tick one; both consume the argument pair BEFORE the pool
    /// internals — a mirrored stream through new_dust with the same
    /// pre-draws lands identical records.
    #[test]
    fn w4_e2_twin_burst_and_tick_mirror_the_argument_order() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(21);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(21);
        twin_spin_burst(300.0, 300.0, 100, 110, &mut rng, &mut pool, &c, &w);
        twin_spin_tick(300.0, 300.0, 100, 110, &mut rng, &mut pool, &c, &w);
        for _ in 0..21 {
            let dx = mirror.next_range(-30, 31) as f32 * 0.2;
            let dy = mirror.next_range(-30, 31) as f32 * 0.2;
            mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(300.0, 300.0), 100, 110, 5,
                dx, dy, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(active(&pool).len(), 21);
        for i in 0..21 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
    }

    /// W4-e2 — site 32416: the four gore calls (`NPC.cs:32410-32413`)
    /// draw their argument pair then `Gore.NewGore`'s two kicks
    /// (`Gore.cs:1401-1402`: `Next(10, 31)` then `Next(-20, 21)`) per
    /// gore — 4×4 draws — BEFORE the 20 dusts; the stream after the
    /// burst equals a mirror that drew that sequence plus the dust pairs
    /// and the same pool internals.
    #[test]
    fn w4_e2_brain_burst_consumes_the_gore_argument_pairs_first() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(31);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(31);
        brain_retreat_burst(
            700.0,
            700.0,
            176,
            216,
            &mut rng,
            &mut pool,
            &c,
            &w,
            None,
        );
        for _gore_type in [392, 393, 394, 395] {
            let _gx = mirror.next_range(-30, 31);
            let _gy = mirror.next_range(-30, 31);
            // `Gore.cs:1401-1402`: velocity.Y kick then velocity.X kick.
            let _vy_kick = mirror.next_range(10, 31);
            let _vx_kick = mirror.next_range(-20, 21);
        }
        for _ in 0..20 {
            let dx = mirror.next_range(-30, 31) as f32 * 0.2;
            let dy = mirror.next_range(-30, 31) as f32 * 0.2;
            mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(700.0, 700.0), 176, 216, 5,
                dx, dy, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(active(&pool).len(), 20);
        for i in 0..20 {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e2 — site 38958: each passed gate draws exactly two floats
    /// then the 228 internals; the post-writes pin the rotated offset,
    /// zero velocity, noLight, fadeIn 1.5, scale 0.5.
    #[test]
    fn w4_e2_dutchman_trail_pins_the_rotated_offset_and_shape() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(41);
        let mut mirror = UnifiedRandom::new(41);
        dutchman_trail(1600.0, 800.0, 350, 120, 0.3, &mut rng, &mut pool, &c, &w);
        // Re-derive the gates/offsets on the mirror; every accepted
        // dust must match the pinned shape.
        let mut expect = 0usize;
        for _ in 0..2 {
            if mirror.next_max(2) == 0 {
                continue;
            }
            let ox = (mirror.next_float() - 0.5) * 280.0;
            let oy = (mirror.next_float() - 0.5) * 20.0 + 60.0 + 10.0;
            let r = 0.3f64;
            let rx = ox * r.cos() as f32 - oy * r.sin() as f32;
            let ry = ox * r.sin() as f32 + oy * r.cos() as f32;
            // The pool internals roll after the two offset floats; the
            // pinned post-writes overwrite position/velocity, so the
            // record is deterministic given the gate/offset draws.
            let d = pool.slot(expect);
            assert_eq!(d.dust_type, 228);
            assert!((d.position.x - (1600.0 + rx)).abs() < 1e-3);
            assert!((d.position.y - (800.0 + ry)).abs() < 1e-3);
            assert_eq!(d.velocity, Vec2::ZERO);
            assert!(d.no_gravity && d.no_light);
            assert_eq!(d.fade_in, 1.5);
            assert_eq!(d.scale, 0.5);
            expect += 1;
        }
        assert_eq!(active(&pool).len(), expect);
    }

    /// W4-e2 — site 39421: at ai[0] = 200, num1319 = 1 → two iterations
    /// (scales 0.4 / 0.65 on passes), radius 10, velocity factor
    /// 1.5 * 8 / 10 = 1.2 toward the centre; the odd/even scale rows
    /// and the -2 position nudge pin.
    #[test]
    fn w4_e2_stardust_ring_scales_radius_and_inward_velocity() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(51);
        stardust_cell_ring(1000.0, 1000.0, 1.0, -1.0, 200.0, &mut rng, &mut pool, &c, &w);
        let act = active(&pool);
        assert!(act.len() <= 2, "num1319+1 = 2 iterations");
        // `NPC.cs:39411-39425`: iteration i reads scale 0.4 (even) /
        // 0.65 (odd) AFTER the Next(2) gate. Seed 51's iteration 0
        // rolls 0 (skipped), so the sole record is iteration 1's 0.65.
        assert_eq!(act.len(), 1, "seed 51: the first gate misses");
        for &i in &act {
            let d = pool.slot(i);
            assert_eq!(d.dust_type, 226);
            assert_eq!(d.scale, 0.65, "iteration 1's odd row");
            assert!(d.no_gravity);
            // |velocity| = 1.2 (the normalized inward vector).
            let v = d.velocity.length();
            assert!((v - 1.2).abs() < 1e-4, "inward speed 1.2, got {v}");
        }
    }

    /// c1166 — `NPC.cs:39829-39832`: `if (!(ai[0] > 20f)) return;` runs
    /// BEFORE the ring's `Next(2)` gates (`:39835-39837`), and
    /// `:39820-39827` returns at `ai[0] >= 300f` (the Transform tick).
    /// Neither guard may spawn a dust or advance the RNG stream.
    #[test]
    fn stardust_ring_guards_ai0_twenty_and_transform_tick() {
        let w = world();
        let c = ctx();
        for ai0 in [0.0f32, 1.0, 20.0, 300.0, 420.0] {
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(41);
            let mut probe = UnifiedRandom::new(41);
            stardust_cell_ring(1000.0, 1000.0, 1.0, -1.0, ai0, &mut rng, &mut pool, &c, &w);
            assert!(active(&pool).is_empty(), "ai0 = {ai0}: guard spawns nothing");
            assert_eq!(
                rng.next_range(0, 1000),
                probe.next_range(0, 1000),
                "ai0 = {ai0}: guard consumes no RNG"
            );
        }
        // Just past the gate (`ai0 = 21`): num1319 = 0, ONE iteration.
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(51);
        stardust_cell_ring(1000.0, 1000.0, 1.0, -1.0, 21.0, &mut rng, &mut pool, &c, &w);
        assert!(active(&pool).len() <= 1, "num1319 + 1 = 1 iteration");
    }

    /// c1167 — `NPC.cs:39850` evaluates the inward velocity left-to-right
    /// in f32: `Normalize(center - point) * 1.5f * (10f - num*2f) / 10f`.
    /// At `ai[0] = 200` (`num1319 = 1`) that is `((norm * 1.5) * 8) / 10`,
    /// not the folded scalar `norm * (1.5 * 8 / 10)`. `Vector2.Normalize`
    /// (A02-0131) is FNA's unguarded `1f / (float)Math.Sqrt(X*X + Y*Y)`
    /// reciprocal multiply, not `x / length`.
    #[test]
    fn stardust_ring_velocity_follows_csharp_f32_order() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(51);
        stardust_cell_ring(1000.0, 1000.0, 1.0, -1.0, 200.0, &mut rng, &mut pool, &c, &w);
        let act = active(&pool);
        assert_eq!(act.len(), 1, "seed 51: only iteration 1 passes the gate");
        // Re-derive iteration 1's ring point from a twin stream (seed 51):
        // iteration 0's gate misses (`next_max(2) == 0`), iteration 1
        // draws its passing `Next(2)` then the angle `NextFloat`.
        let mut probe = UnifiedRandom::new(51);
        assert_eq!(probe.next_max(2), 0, "iteration 0 gate misses");
        assert_ne!(probe.next_max(2), 0, "iteration 1 gate passes");
        let ang = (probe.next_float() * (std::f32::consts::PI * 2.0)) as f64;
        let radius = 12.0 - 2.0f32;
        let px = 1000.0 + ang.cos() as f32 * radius;
        let py = 1000.0 + ang.sin() as f32 * radius;
        let (nx, ny) = (1000.0 - px, 1000.0 - py);
        // FNA `Vector2.Normalize`: sqrt in f64, cast to f32, reciprocal multiply.
        let val = 1.0f32 / ((nx * nx + ny * ny) as f64).sqrt() as f32;
        let v = Vec2::new(nx * val, ny * val) * 1.5;
        let v = v * (10.0 - 2.0);
        let expected = v / 10.0;
        assert_eq!(pool.slot(act[0]).velocity, expected);
    }

    /// A02-0131 — FNA `Vector2.Normalize` multiplies by the reciprocal
    /// `1f / (float)Math.Sqrt(X*X + Y*Y)` (NOT `x / length`); the last bit
    /// differs from the old division form (y here: ...109 vs ...111).
    #[test]
    fn a02_0131_normalize_xna_matches_fna_reciprocal() {
        let n = normalize_xna(Vec2::new(0.0411, 0.0633));
        assert_eq!(n, Vec2::new(0.5445691347122192, 0.8387159109115601));
        let d = normalize_xna(Vec2::new(3.0, 4.0));
        assert_eq!(d, Vec2::new(0.6000000238418579, 0.800000011920929));
    }

    /// A02-0131 — XNA `Vector2.Length()` (`NPC.cs:40423, 40471, 40486`):
    /// the f32 squared-sum widened to f64 for the root, cast back to f32.
    #[test]
    fn a02_0131_length_xna_widens_the_sum_to_f64() {
        for (x, y) in [(3.0f32, 4.0f32), (0.3, 0.0), (0.06, -0.12), (1.0, 1.0)] {
            let expected = ((x * x + y * y) as f64).sqrt() as f32;
            assert_eq!(length_xna(Vec2::new(x, y)), expected, "({x}, {y})");
        }
        assert_eq!(length_xna(Vec2::new(3.0, 4.0)), 5.0);
    }

    /// W4-e2 — sites 37139/37148: nine dusts (6 + 3), all type 229,
    /// noGravity; the six-ring scales 0.7 with velocity (0, -1), the
    /// three-ring scales 1.5. Zero explicit draws — the stream advances
    /// by the pool internals only (mirrored).
    #[test]
    fn w4_e2_moon_leech_rings_spawn_six_plus_three() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(61);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(61);
        moon_leech_rings(900.0, 900.0, 34.0, &mut rng, &mut pool, &c, &w);
        let step = std::f32::consts::PI * 2.0;
        for i in 0..6 {
            // The production / C# order: (i * 2π) then / 6, in f32.
            let a = ((i as f32 * step) / 6.0) as f64;
            let (sx, sy) = (-17.0 * -(a.sin() as f32), -17.0 * a.cos() as f32);
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(896.0 + sx, 896.0 + sy), 0, 0,
                229, 0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = mpool.slot_mut(idx);
            d.velocity = Vec2::new(0.0, -1.0);
            d.no_gravity = true;
            d.scale = 0.7;
        }
        for i in 0..3 {
            let a = ((i as f32 * step) / 6.0) as f64;
            let (sx, sy) = (-(34.0 / 6.0) * -(a.sin() as f32), -(34.0 / 6.0) * a.cos() as f32);
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(896.0 + sx, 896.0 + sy), 0, 0,
                229, 0.0, -2.0, 0, Color::default(), 1.0,
            );
            let d = mpool.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
        }
        assert_eq!(active(&pool).len(), 9);
        for i in 0..9 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    // =================================================================
    // W4-e2 batch 5 witnesses — WRITTEN, NOT RUN (code-only mode).
    // =================================================================

    /// Sites 40397/40409 — the goop launch burst is 13 type-6 dusts with
    /// the ×4 velocity chain; the trail's 3 gates each draw Next(3) then
    /// (on a pass) the pool internals + Next(6). The mirror replays the
    /// burst + trail through the same pool calls.
    #[test]
    fn w4_e2_solar_goop_burst_thirteen_and_trail_gates() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(71);
        let mut mirror = UnifiedRandom::new(71);
        solar_goop_launch_burst(500.0, 500.0, 30, 30, 2.0, 3.0, &mut rng, &mut pool, &c, &w);
        for _ in 0..13 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, Vec2::new(500.0, 500.0), 30, 30, 6, 1.0, 1.5, 90, Color::default(), 2.5);
            let d = mpool.slot_mut(idx);
            d.no_gravity = true;
            d.fade_in = 1.0;
            d.velocity *= 4.0;
            d.no_light = true;
        }
        assert_eq!(active(&pool).len(), 13);
        for i in 0..13 {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert!(pool.slot(i).no_gravity && pool.slot(i).no_light);
            assert_eq!(pool.slot(i).fade_in, 1.0);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The trail: 3 gates, each Next(3) then (on <2) the internals +
        // Next(6). Replay against a fresh mirror.
        let mut pool2 = DustPool::new();
        let mut mpool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(72);
        let mut mirror2 = UnifiedRandom::new(72);
        solar_goop_trail(500.0, 500.0, 515.0, 515.0, 30, 30, 2.0, 3.0, &mut rng2, &mut pool2, &c, &w);
        for _ in 0..3 {
            if mirror2.next_max(3) < 2 {
                let idx = mpool2.new_dust(&mut mirror2, &c, &w, Vec2::new(500.0, 500.0), 30, 30, 6, 1.0, 1.5, 90, Color::default(), 2.5);
                let d = mpool2.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.2;
                d.fade_in = 1.0;
                if mirror2.next_max(6) == 0 {
                    d.velocity *= 30.0;
                    d.no_gravity = false;
                    d.no_light = true;
                } else {
                    let v = d.velocity;
                    let speed = ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
                    let n = normalize_xna(Vec2::new(515.0 - d.position.x, 515.0 - d.position.y));
                    d.velocity = n * speed;
                }
            }
        }
        assert_eq!(rng2.next_range(0, 1000), mirror2.next_range(0, 1000));
        let a2 = active(&pool2);
        let m2 = active(&mpool2);
        assert_eq!(a2.len(), m2.len());
        for (&i, &j) in a2.iter().zip(m2.iter()) {
            assert_eq!(pool2.slot(i).velocity, mpool2.slot(j).velocity);
        }
    }

    /// Sites 40461/40473 — the Ancient Light burst is 13 type-261 dusts;
    /// the trail's gate bound is 10 - (int)min(7, |v|). At |v| = 0 the
    /// bound is 10 (Next(10) < 1 → 1/10); at |v| >= 7 it is 3.
    #[test]
    fn w4_e2_ancient_light_burst_and_speed_scaled_gate() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(81);
        ancient_light_launch_burst(600.0, 600.0, 24, 24, 0.0, 0.0, &mut rng, &mut pool, &c, &w);
        assert_eq!(active(&pool).len(), 13);
        for i in 0..13 {
            assert_eq!(pool.slot(i).dust_type, 261);
            assert!(pool.slot(i).no_gravity && pool.slot(i).no_light);
        }
        // The gate bound: |v| = 3 → min(7,3) = 3 → bound 7; |v| = 9 →
        // min(7,9) = 7 → bound 3. Replay the trail at both speeds and
        // confirm the stream matches a mirror drawing Next(bound).
        for (vx, vy, bound) in [(3.0f32, 0.0f32, 7i32), (9.0, 0.0, 3)] {
            let mut p = DustPool::new();
            let mut mp = DustPool::new();
            let mut r = UnifiedRandom::new(82);
            let mut m = UnifiedRandom::new(82);
            ancient_light_trail(600.0, 600.0, 612.0, 612.0, 24, 24, vx, vy, &mut r, &mut p, &c, &w);
            for _ in 0..2 {
                if m.next_max(bound) < 1 {
                    let idx = mp.new_dust(&mut m, &c, &w, Vec2::new(600.0, 600.0), 24, 24, 261, vx * 0.5, vy * 0.5, 90, Color::default(), 2.5);
                    let d = mp.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity *= 0.2;
                    d.fade_in = 0.4;
                    if m.next_max(6) == 0 {
                        d.velocity *= 5.0;
                        d.no_light = true;
                    } else {
                        let v = d.velocity;
                        let speed = ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
                        d.velocity = normalize_xna(Vec2::new(612.0 - d.position.x, 612.0 - d.position.y)) * speed;
                    }
                }
            }
            assert_eq!(r.next_range(0, 1000), m.next_range(0, 1000), "bound {bound}");
        }
    }

    /// Sites 40541/40551/40561 — the Ancient Doom's three sequential Next(6)
    /// gates; each passed gate draws the RotatedByRandom pair + the pool
    /// internals + the per-gate post draws (Next(10,21) for gate 1, a
    /// NextFloat scale for each). The mirror replays all three.
    #[test]
    fn w4_e2_ancient_doom_three_sequential_ring_gates() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(91);
        let mut mirror = UnifiedRandom::new(91);
        ancient_doom_rings(1000.0, 1000.0, 1.0, &mut rng, &mut pool, &c, &w);
        // Gate 1: Next(6), then on 0 the rotation pair + NewDust(Center -
        // v*20, 0, 0, 27) + Next(10,21) + NextFloat.
        if mirror.next_max(6) == 0 {
            let a = mirror.next_double() * 6.2831854820251465 - mirror.next_double() * 6.2831854820251465;
            let (rx, ry) = (-(a.sin() as f32), a.cos() as f32);
            let idx = mpool.new_dust(&mut mirror, &c, &w, Vec2::new(1000.0 - rx * 20.0, 1000.0 - ry * 20.0), 0, 0, 27, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = mpool.slot_mut(idx);
            d.no_gravity = true;
            let n = mirror.next_range(10, 21) as f32;
            d.position = Vec2::new(1000.0 - (rx * n) * 1.0, 1000.0 - (ry * n) * 1.0);
            let r = 1.5707963705062866f64;
            let (cc, ss) = (r.cos() as f32, r.sin() as f32);
            d.velocity = Vec2::new(rx * cc - ry * ss, rx * ss + ry * cc) * 4.0;
            d.scale = 0.5 + mirror.next_float();
            d.fade_in = 0.5;
        }
        // Gate 2: Next(6), rotation pair + NewDust(..., 240) + NextFloat.
        if mirror.next_max(6) == 0 {
            let a = mirror.next_double() * 6.2831854820251465 - mirror.next_double() * 6.2831854820251465;
            let (rx, ry) = (-(a.sin() as f32), a.cos() as f32);
            let idx = mpool.new_dust(&mut mirror, &c, &w, Vec2::new(1000.0 - rx * 30.0, 1000.0 - ry * 30.0), 0, 0, 240, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = mpool.slot_mut(idx);
            d.no_gravity = true;
            d.position = Vec2::new(1000.0 - (rx * 20.0) * 1.0, 1000.0 - (ry * 20.0) * 1.0);
            let r = -1.5707963705062866f64;
            let (cc, ss) = (r.cos() as f32, r.sin() as f32);
            d.velocity = Vec2::new(rx * cc - ry * ss, rx * ss + ry * cc) * 2.0;
            d.scale = 0.5 + mirror.next_float();
            d.fade_in = 0.5;
        }
        // Gate 3: Next(6), rotation pair + NewDust(..., 240) + NextFloat.
        if mirror.next_max(6) == 0 {
            let a = mirror.next_double() * 6.2831854820251465 - mirror.next_double() * 6.2831854820251465;
            let (rx, ry) = (-(a.sin() as f32), a.cos() as f32);
            let idx = mpool.new_dust(&mut mirror, &c, &w, Vec2::new(1000.0 - rx * 30.0, 1000.0 - ry * 30.0), 0, 0, 240, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = mpool.slot_mut(idx);
            d.position = Vec2::new(1000.0 - (rx * 20.0) * 1.0, 1000.0 - (ry * 20.0) * 1.0);
            d.velocity = Vec2::ZERO;
            d.scale = 0.5 + mirror.next_float();
            d.fade_in = 0.5;
            d.no_light = true;
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        let a = active(&pool);
        let m = active(&mpool);
        assert_eq!(a.len(), m.len());
        for (&i, &j) in a.iter().zip(m.iter()) {
            assert_eq!(pool.slot(i).position, mpool.slot(j).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(j).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(j).scale);
        }
    }

    /// Site 40634 — the sand elemental's bottom pair: two Next(2) gates,
    /// each passed gate draws two NextFloats (the lerp) + the pool
    /// internals; iteration 1 adds a RandomVector2 (two NextDouble).
    #[test]
    fn w4_e2_sand_elemental_bottom_pair_gates_and_lerp() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(101);
        let mut mirror = UnifiedRandom::new(101);
        // Bottom (1000, 1100), BottomLeft.x = 950, BottomRight.x = 1050,
        // spriteDirection 1, vy 2 → num1391 = -0.3 + 4 = 3.7.
        sand_elemental_bottom_sand(1000.0, 1100.0, 950.0, 1050.0, 1, 2.0, &mut rng, &mut pool, &c, &w);
        let color = {
            let cc = crate::render::special_tiles::xna_scale_color([222, 108, 48, 255], 0.7);
            Color::new(cc[0], cc[1], cc[2], cc[3])
        };
        for n in 0..2 {
            if mirror.next_max(2) != 0 {
                let idx = mpool.new_dust(&mut mirror, &c, &w, Vec2::new(1000.0, 1100.0), 0, 0, 268, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = mpool.slot_mut(idx);
                let tx = mirror.next_float();
                let ty = mirror.next_float();
                let lx = 950.0 + 100.0 * tx;
                let ly = 1088.0 + 12.0 * ty;
                d.position = Vec2::new(lx - 10.0, ly - 4.0);
                if n == 1 {
                    let rx = 12.0 * mirror.next_double() as f32 - 6.0;
                    let ry = 12.0 * mirror.next_double() as f32 - 6.0;
                    d.position = Vec2::new(1000.0 + rx, 1100.0 + ry);
                }
                d.color = color;
                d.scale = 0.8;
                d.velocity.y += 3.7;
                d.velocity.x += 0.2;
            }
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        let a = active(&pool);
        let m = active(&mpool);
        assert_eq!(a.len(), m.len());
        for (&i, &j) in a.iter().zip(m.iter()) {
            assert_eq!(pool.slot(i).position, mpool.slot(j).position);
            assert_eq!(pool.slot(i).color, mpool.slot(j).color);
            assert_eq!(pool.slot(i).scale, 0.8);
        }
    }

    /// Site 40744 — the tether: at ai0 = 54, num1396 = 0 → in range; one
    /// 658 centre at the anchor gives value3 = anchor (t=0 Hermite) and
    /// value4 = anchor + (0,-35.625) (t=0.05: the -off·t + off·t² terms),
    /// dist 35.625 > 10 → count 4 type-269 dusts. At ai0 = 40,
    /// num1396 < 0 → NO draws.
    #[test]
    fn w4_e2_sand_tether_count_and_range_gate() {
        let w = world();
        let c = ctx();
        let anchor = Vec2::new(1000.0, 1000.0);
        // Out of range: ai0 = 40 → num1396 = -0.466 < 0.
        let mut p0 = DustPool::new();
        let mut r0 = UnifiedRandom::new(111);
        let before = r0.clone();
        sand_elemental_tether(anchor, 40.0, &[anchor], &mut r0, &mut p0, &c, &w);
        assert_eq!(active(&p0).len(), 0);
        assert_eq!(r0, before, "the range gate draws nothing");
        // In range: ai0 = 54 → num1396 = 0, one centre at the anchor.
        let mut p1 = DustPool::new();
        let mut mp1 = DustPool::new();
        let mut r1 = UnifiedRandom::new(112);
        let mut m1 = UnifiedRandom::new(112);
        sand_elemental_tether(anchor, 54.0, &[anchor], &mut r1, &mut p1, &c, &w);
        let off = Vec2::new(0.0, 1500.0);
        let value3 = catmull_rom(anchor + off, anchor, anchor, anchor + off, 0.0);
        let value4 = catmull_rom(anchor + off, anchor, anchor, anchor + off, 0.05);
        let dist = (value3 - value4).length();
        let count = if dist > 10.0 { 4.0 } else if dist > 5.0 { 3.0 } else { 2.0 };
        assert_eq!(count, 4.0, "the t=0.05 offset spans 35.6 px");
        let mut i = 0.0f32;
        while i < count {
            let idx = mp1.new_dust(&mut m1, &c, &w, anchor, 0, 0, 269, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = mp1.slot_mut(idx);
            let lerp = value3 + (value4 - value3) * (i / count);
            let rx = 4.0 * m1.next_double() as f32 - 2.0;
            let ry = 4.0 * m1.next_double() as f32 - 2.0;
            d.position = lerp + Vec2::new(rx, ry);
            d.no_light = true;
            d.scale = 0.3;
            i += 1.0;
        }
        assert_eq!(active(&p1).len(), 4);
        assert_eq!(r1.next_range(0, 1000), m1.next_range(0, 1000));
        for i in 0..4 {
            assert_eq!(p1.slot(i).position, mp1.slot(i).position);
            assert!(p1.slot(i).no_light);
            assert_eq!(p1.slot(i).scale, 0.3);
        }
    }

    /// Sites 39951/39987/40000 — the floater burst: 20 type-242 dusts,
    /// velocity ×3, noGravity, scale 2.5. Zero explicit draws — the
    /// stream advances by the pool internals only (mirrored).
    #[test]
    fn w4_e2_nebula_floater_burst_twenty_242() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(121);
        let mut mirror = UnifiedRandom::new(121);
        nebula_floater_teleport_burst(800.0, 800.0, 40, 40, &mut rng, &mut pool, &c, &w);
        for _ in 0..20 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, Vec2::new(800.0, 800.0), 40, 40, 242, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = mpool.slot_mut(idx);
            d.velocity *= 3.0;
            d.no_gravity = true;
            d.scale = 2.5;
        }
        assert_eq!(active(&pool).len(), 20);
        for i in 0..20 {
            assert_eq!(pool.slot(i).dust_type, 242);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).scale, 2.5);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e2 batch 6 — sites 43741/43769: the shrink ring (vel_mult 0.5)
    /// and the grow ring (vel_mult 2) are the SAME 10×4 body at
    /// (x-20, y), box (width+40, height), alpha 150, Color(78,136,255,80),
    /// scale 2; post noGravity then velocity *= mult. Mirrored pool
    /// internals pin the stream; the two mults differ only in the post.
    #[test]
    fn w4_e2_king_slime_teleport_ring_shrink_and_grow() {
        let w = world();
        let c = ctx();
        for (mult, seed) in [(0.5f32, 131u64), (2.0, 137)] {
            let mut pool = DustPool::new();
            let mut mpool = DustPool::new();
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = UnifiedRandom::new(seed as i32);
            king_slime_teleport_ring(
                900.0, 700.0, 122, 115, 1.5, -2.0, mult,
                &mut rng, &mut pool, &c, &w,
            );
            for _ in 0..10 {
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, Vec2::new(900.0 - 20.0, 700.0),
                    122 + 40, 115, 4, 1.5, -2.0, 150, Color::new(78, 136, 255, 80), 2.0,
                );
                let d = mpool.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= mult;
            }
            assert_eq!(active(&pool).len(), 10, "mult {mult}: 10 dusts");
            for i in 0..10 {
                assert_eq!(pool.slot(i).dust_type, 4);
                assert!(pool.slot(i).no_gravity);
                assert_eq!(pool.slot(i).color, Color::new(78, 136, 255, 80));
                assert_eq!(pool.slot(i).position, mpool.slot(i).position);
                assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            }
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// W4-e2 batch 6 — site 43856: ONE type-4 body drip at (x, y), box
    /// (width, height), alpha 255, Color(0,80,255,80), scale = scale*1.2;
    /// post noGravity, velocity *= 0.5. The scale argument is the
    /// PRE-resize `this.scale` (the C# runs the drip before the hp-scale
    /// write), so the witness pins scale*1.2 at the caller's value.
    #[test]
    fn w4_e2_king_slime_body_drip_single_255() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(141);
        let mut mirror = UnifiedRandom::new(141);
        king_slime_body_drip(
            900.0, 700.0, 122, 115, 1.5, -2.0, 1.25,
            &mut rng, &mut pool, &c, &w,
        );
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, Vec2::new(900.0, 700.0), 122, 115, 4,
            1.5, -2.0, 255, Color::new(0, 80, 255, 80), 1.25 * 1.2,
        );
        let d = mpool.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.5;
        assert_eq!(active(&pool).len(), 1);
        assert_eq!(pool.slot(0).dust_type, 4);
        assert_eq!(pool.slot(0).alpha, 255);
        assert_eq!(pool.slot(0).color, Color::new(0, 80, 255, 80));
        assert!(pool.slot(0).no_gravity);
        assert_eq!(pool.slot(0).position, mpool.slot(0).position);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert_eq!(pool.slot(0).scale, mpool.slot(0).scale);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e2 batch 6 — site 24670: the Antlion fall-drip. A failed gate
    /// spawns nothing and draws nothing (the machine already drew the outer
    /// Next(2)); a passed gate spawns ONE type-32 at (x-4, y+height-8), box
    /// (width+8, 24), speedY vy/2; post velocity.X *= 0.4, velocity.Y *= -1,
    /// THEN the inner `Next(2) == 0` (`NPC.cs:24673`) — drawn AFTER NewDust's
    /// internal rolls — adds noGravity + scale += 0.2. Mirrored pool internals.
    #[test]
    fn w4_e2_antlion_fall_drip_gates_and_chains() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(151);
        let mut probe = UnifiedRandom::new(151);
        antlion_fall_drip(false, 500.0, 500.0, 30, 30.0, -2.0, &mut rng, &mut pool, &c, &w);
        assert!(active(&pool).is_empty(), "the failed gate spawns nothing");
        assert_eq!(
            rng.next_range(0, 1000),
            probe.next_range(0, 1000),
            "the failed gate consumes no RNG inside the drip body"
        );
        // The passed gate: mirror the pool internals, then the internal
        // Next(2) AFTER the NewDust rolls (NPC.cs:24670-24678). The failed
        // gate's stream probe above already advanced `rng` by one
        // `Next(0, 1000)` draw, so the mirror starts from the CURRENT state
        // (a fresh seed-151 stream was one draw behind).
        let mut mpool = DustPool::new();
        let mut mirror = rng.clone();
        antlion_fall_drip(true, 500.0, 500.0, 30, 30.0, -2.0, &mut rng, &mut pool, &c, &w);
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, Vec2::new(500.0 - 4.0, 500.0 + 30.0 - 8.0),
            30 + 8, 24, 32, 0.0, -2.0 / 2.0, 0, Color::default(), 1.0,
        );
        let d = mpool.slot_mut(idx);
        d.velocity.x *= 0.4;
        d.velocity.y *= -1.0;
        if mirror.next_max(2) == 0 {
            d.no_gravity = true;
            d.scale += 0.2;
        }
        assert_eq!(active(&pool).len(), 1);
        assert_eq!(pool.slot(0).dust_type, 32);
        assert_eq!(pool.slot(0).no_gravity, mpool.slot(0).no_gravity);
        assert_eq!(pool.slot(0).position, mpool.slot(0).position);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert_eq!(pool.slot(0).scale, mpool.slot(0).scale);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e2 batch 6 — sites 25009/25026: the Pixie's type-55 (color tint,
    /// velocity *= 0.3) and the Ice Elemental's type-92 (velocity *= 0.3,
    /// noGravity) ambient drips. Both gate on the caller's already-drawn
    /// result; the mirror pins the pool internals + the post chains.
    #[test]
    fn w4_e2_pixie_and_ice_elemental_ambient_drips() {
        let w = world();
        let c = ctx();
        // The Pixie: type 55, alpha 200, the NPC's color, velocity *= 0.3.
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(161);
        let mut mirror = UnifiedRandom::new(161);
        let tint = Color::new(255, 200, 100, 255);
        pixie_ambient_drip(true, 600.0, 600.0, 20, 20, tint, &mut rng, &mut pool, &c, &w);
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, Vec2::new(600.0, 600.0), 20, 20, 55,
            0.0, 0.0, 200, tint, 1.0,
        );
        mpool.slot_mut(idx).velocity *= 0.3;
        assert_eq!(active(&pool).len(), 1);
        assert_eq!(pool.slot(0).dust_type, 55);
        assert_eq!(pool.slot(0).color, tint);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The Ice Elemental: type 92, alpha 200, velocity *= 0.3, noGravity.
        let mut pool2 = DustPool::new();
        let mut mpool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(163);
        let mut mirror2 = UnifiedRandom::new(163);
        ice_elemental_ambient_drip(true, 700.0, 700.0, 30, 40, &mut rng2, &mut pool2, &c, &w);
        let idx = mpool2.new_dust(
            &mut mirror2, &c, &w, Vec2::new(700.0, 700.0), 30, 40, 92,
            0.0, 0.0, 200, Color::default(), 1.0,
        );
        let d = mpool2.slot_mut(idx);
        d.velocity *= 0.3;
        d.no_gravity = true;
        assert_eq!(active(&pool2).len(), 1);
        assert_eq!(pool2.slot(0).dust_type, 92);
        assert!(pool2.slot(0).no_gravity);
        assert_eq!(pool2.slot(0).velocity, mpool2.slot(0).velocity);
        assert_eq!(rng2.next_range(0, 1000), mirror2.next_range(0, 1000));
    }

    /// W4-e2 batch 6 — sites 37747/37875: the Squidhead's 228 ring. The
    /// spawn-in fires 2 iterations, the every-tick 1; both are the SAME
    /// body at (x-10, y-10), box (width+20, height+20), alpha 100, scale
    /// 2; post noGravity + noLight. The mirror pins the pool internals.
    #[test]
    fn w4_e2_squidhead_228_ring_two_and_one() {
        let w = world();
        let c = ctx();
        for (iters, seed) in [(2i32, 181u64), (1, 183)] {
            let mut pool = DustPool::new();
            let mut mpool = DustPool::new();
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = UnifiedRandom::new(seed as i32);
            squidhead_228_ring(iters, 800.0, 800.0, 60, 60, &mut rng, &mut pool, &c, &w);
            for _ in 0..iters {
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, Vec2::new(800.0 - 10.0, 800.0 - 10.0),
                    60 + 20, 60 + 20, 228, 0.0, 0.0, 100, Color::default(), 2.0,
                );
                let d = mpool.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
            }
            assert_eq!(active(&pool).len(), iters as usize);
            for i in 0..iters as usize {
                assert_eq!(pool.slot(i).dust_type, 228);
                assert!(pool.slot(i).no_gravity);
                assert!(pool.slot(i).no_light);
                assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            }
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// W4-e2 batch 6 — site 37692: the Shadowflame Apparition's spawn-in
    /// 20×27 ring. Per dust the argument draws ride FIRST (the two
    /// Next(-100,101) position components, the Next(0,100) radius, the
    /// Next(50,90) speed), then the pool internals, then the post
    /// Next(2) boost gate. The mirror replays the full census.
    #[test]
    fn w4_e2_shadowflame_apparition_spawn_ring_census() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(191);
        let mut mirror = UnifiedRandom::new(191);
        shadowflame_apparition_spawn_ring(1000.0, 1000.0, &mut rng, &mut pool, &c, &w);
        for _ in 0..20 {
            let (mut px, mut py) = (1000.0f32, 1000.0 - 18.0);
            let ox = mirror.next_range(-100, 101) as f32;
            let oy = mirror.next_range(-100, 101) as f32;
            let mut v = normalize_xna(Vec2::new(ox, oy));
            let r = mirror.next_range(0, 100) as f32 * 0.1;
            v *= r;
            px += v.x;
            py += v.y;
            let mut vel = normalize_xna(v);
            let speed = mirror.next_range(50, 90) as f32 * 0.2;
            vel *= speed;
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(px, py), 1, 1, 27,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = mpool.slot_mut(idx);
            d.velocity = vel * -0.3;
            d.alpha = 100;
            if mirror.next_max(2) == 0 {
                d.no_gravity = true;
                d.scale += 0.3;
            }
        }
        assert_eq!(active(&pool).len(), 20);
        for i in 0..20 {
            assert_eq!(pool.slot(i).dust_type, 27);
            assert_eq!(pool.slot(i).alpha, 100);
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e2 batch 6 — site 37712: the Shadowflame Apparition's fade drip.
    /// The FLOAT bound `(1 - localAI[0]/120) * 20` drives the loop; each
    /// iteration draws `Next(5)==0` IMMEDIATELY before that iteration's
    /// NewDust (`NPC.cs:37707-37721`), so the next gate follows the previous
    /// iteration's dust internals. The mirror replays the C# loop and pins
    /// the passed spawns' pool internals + the post chain (alpha 100,
    /// velocity *= 0.3, velocity += (vx,vy)*0.75, noGravity).
    #[test]
    fn w4_e2_shadowflame_apparition_fade_drip_float_bound() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let mut rng = UnifiedRandom::new(193);
        let mut mirror = UnifiedRandom::new(193);
        // localAI[0] = 60 after the increment -> bound = (1 - 60/120)*20 = 10.
        let count = (1.0 - 60.0f32 / 120.0) * 20.0;
        assert_eq!(count, 10.0);
        shadowflame_apparition_fade_drip(
            count, 900.0, 900.0, 40, 24, 1.5, -0.5,
            &mut rng, &mut pool, &c, &w,
        );
        let mut spawned = 0;
        for _ in 0..10 {
            if mirror.next_max(5) == 0 {
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, Vec2::new(900.0, 900.0), 40, 24, 27,
                    0.0, 0.0, 0, Color::default(), 1.0,
                );
                let d = mpool.slot_mut(idx);
                d.alpha = 100;
                d.velocity *= 0.3;
                d.velocity += Vec2::new(1.5, -0.5) * 0.75;
                d.no_gravity = true;
                spawned += 1;
            }
        }
        assert_eq!(active(&pool).len(), spawned);
        assert_eq!(active(&mpool).len(), spawned);
        let live = active(&pool);
        let mlive = active(&mpool);
        for (&i, &j) in live.iter().zip(mlive.iter()) {
            assert_eq!(pool.slot(i).dust_type, 27);
            assert_eq!(pool.slot(i).alpha, 100);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).velocity, mpool.slot(j).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// Refusal-shape witness for every in-window batch-5/batch-6 emitter
    /// (c11909/c11912/c11917): on a `with_slots(1)` scratch pool the occupied
    /// slot 0 forces every `NewDust` to refuse (returns `DUST_SENTINEL` 6000,
    /// `particles.rs:838-846`), and the post-spawn writes skip instead of
    /// panicking (the `twin_drip` `get_mut` convention). The C# writes its
    /// never-scanned `Main.dust[6000]`; the full pool keeps that slot.
    #[test]
    fn w4_e2_emitters_skip_the_write_on_a_refused_scratch_pool_spawn() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::with_slots(1);
        pool.slot_mut(0).active = true;
        let mut rng = UnifiedRandom::new(7);
        solar_goop_launch_burst(500.0, 500.0, 30, 30, 2.0, 3.0, &mut rng, &mut pool, &c, &w);
        solar_goop_trail(500.0, 500.0, 515.0, 515.0, 30, 30, 2.0, 3.0, &mut rng, &mut pool, &c, &w);
        ancient_light_launch_burst(600.0, 600.0, 24, 24, 0.0, 0.0, &mut rng, &mut pool, &c, &w);
        ancient_light_trail(600.0, 600.0, 612.0, 612.0, 24, 24, 3.0, 0.0, &mut rng, &mut pool, &c, &w);
        ancient_doom_rings(1000.0, 1000.0, 1.0, &mut rng, &mut pool, &c, &w);
        sand_elemental_bottom_sand(1000.0, 1100.0, 950.0, 1050.0, 1, 2.0, &mut rng, &mut pool, &c, &w);
        sand_elemental_tether(
            Vec2::new(1000.0, 1000.0), 54.0, &[Vec2::new(1000.0, 1000.0)],
            &mut rng, &mut pool, &c, &w,
        );
        nebula_floater_teleport_burst(800.0, 800.0, 40, 40, &mut rng, &mut pool, &c, &w);
        king_slime_teleport_ring(900.0, 700.0, 122, 115, 1.5, -2.0, 0.5, &mut rng, &mut pool, &c, &w);
        king_slime_body_drip(900.0, 700.0, 122, 115, 1.5, -2.0, 1.25, &mut rng, &mut pool, &c, &w);
        antlion_fall_drip(true, 500.0, 500.0, 30, 30.0, -2.0, &mut rng, &mut pool, &c, &w);
        pixie_ambient_drip(true, 600.0, 600.0, 20, 20, Color::default(), &mut rng, &mut pool, &c, &w);
        ice_elemental_ambient_drip(true, 700.0, 700.0, 30, 40, &mut rng, &mut pool, &c, &w);
        shadowflame_apparition_spawn_ring(1000.0, 1000.0, &mut rng, &mut pool, &c, &w);
        shadowflame_apparition_fade_drip(10.0, 900.0, 900.0, 40, 24, 1.5, -0.5, &mut rng, &mut pool, &c, &w);
        squidhead_228_ring(2, 800.0, 800.0, 60, 60, &mut rng, &mut pool, &c, &w);
        assert!(pool.slot(0).active, "the occupied slot stays untouched");
        assert_eq!(pool.slot(0).velocity, Vec2::ZERO);
        assert!(!pool.slot(1).active, "the refused spawns write no body");
    }
}
