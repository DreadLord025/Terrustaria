//! The aiStyle-27 arm — the Wall of Flesh (`NPC.AI()`'s
//! `else if (this.aiStyle == 27)` block, `NPC.cs:25805-26227`, 423 lines).
//!
//! S1-D-3 (aiStyle-27 round): this module is the faithful 1:1 port of the
//! arm as a pure function over `Npc` + a small context seam.
//! **WIRED (S1-D-3 W-1)**: `Npc::update_rng`'s style axis claims 27 →
//! `npc.rs::ai_027_wof_family` → `style27_step`; the defective
//! `update_wof` stand-in is retired and the sim's catastrophic
//! every-tick eye/Hungry respawn loop is replaced by the one-shot init
//! drain (`world_sim/npcs.rs`, the `wof_spawns` resolve). The wiring
//! passes the `UpdateNPCs` stream as `ctx.rng` (the roar cadence's draws
//! ride the C#'s `Main.rand` swap, `Main.cs:18047`), the World's
//! INT band statics through the in-out seam and the sim pre-pass's live
//! counts; the spawn requests resolve with the `NewNPC` Bottom placement.
//!
//! The only type on this style is `NPCID.WallOfFlesh` (113); its
//! `SetDefaults` row (`NPC.cs:10382-10400`): 100×100 base × scale 1.2 →
//! the scaled 120×120 hitbox (`SetDefaults` scale, `NPC.cs:17854-17855`
//! — the port's static table already carries (120, 120)),
//! aiStyle 27, damage 50, defense 12, lifeMax 8000,
//! `SoundID.NPCHit8`/`NPCDeath10`, noGravity, noTileCollide, behindTiles,
//! knockBackResist 0, boss. There are no per-type branches inside the
//! arm — the whole block below is the family.
//!
//! ## RNG — every draw, cited, in stream order
//!
//! Classic single-player baseline (the port's single-player `netMode` 0;
//! the live wiring feeds the world's live `expertMode` and `getGoodWorld`
//! (`FOR_THE_WORTHY`) flags into `ctx`) draws `Main.rand` at exactly TWO
//! sites per tick, in this order:
//! 1. `Main.rand.Next(1000)` (`:25887`) — the roar threshold, drawn EVERY
//!    tick: the C# evaluates `600 + Main.rand.Next(1000)` on each
//!    `localAI[3] >= ...` compare, no short-circuit.
//! 2. `Main.rand.Next(200)` (`:25889`) — ONLY when the roar fires
//!    (`localAI[3] >= 600 + draw1`), the negative re-arm.
//! The `getGoodWorld` gate `Main.rand.Next(180)` (`:25818`) is the FIRST
//! operand of the `&&` chain, so on a getGood world it draws EVERY tick
//! before the tongue block; the per-attempt `Next(-50, 51)` pair
//! (`:25833-25834`) draws only inside the `< 4` demon-count gate.
//! The expert respawn roll (`:26155-26213`) draws, in order:
//! 3. `Main.rand.Next((int)((double)num365 * 0.7))` (`:26172`) — the
//!    hp-squared cadence gate, expert-only, EVERY tick;
//! 4. `Main.rand.Next(1 + num366 * 2)` (`:26185`) — only when roll 3
//!    hits 0 AND fewer than 10 Hungries live;
//! 5. `Main.rand.Next(10)` (`:26190`) — the free-slot pick loop, up to
//!    1000 attempts, only when roll 4 lands `<= 1`; it breaks on the
//!    first slot whose `i * 0.1f - 0.05f` is not already taken.
//! On a getGood world each `NewNPC` request (`:25840` demon, `:25882`
//! leech, `:26209` respawn Hungry, `:26218-26224` init eyes+Hungries)
//! draws `Main.rand.Next(3)` (`NPC.cs:81731`) AT the request site on this
//! same stream (audit-02 A02-0059) — before the same-tick `:25887` roar
//! roll for the leech. Nothing else in the arm draws: the tongue cycle
//! (`ai[1]`/`ai[2]`), the band scans, the speed ladder, the target picks
//! and the init spawns are deterministic counters/scans. `UnifiedRandom` is the
//! exact C# `Main.rand` stream (`tr_core::unified_random`), so passing
//! it through in this order preserves the global draw sequence; the
//! stream-clone witnesses below are WRITTEN NOT RUN (code-only mode).
//!
//! ## Historical defect catalogue (pre-S1-D-3 W-1 `npc.rs::update_wof`)
//!
//! The f1701eb0 (aiStyle-29) defect classes were found in the pre-W-1
//! `npc.rs::update_wof` stand-in (M4-BOSS-6b, claimed "the classic path
//! verbatim") and the old sim resolve; that stand-in was RETIRED by
//! S1-D-3 W-1 and every item below is implemented by `style27_step` in
//! this module. Kept as the audit record (cites in 1.4.6.2 numbering):
//! * **Respawn loop (catastrophic)** — the old sim spawned the TWO mirror
//!   eyes (114) EVERY tick the wall lived, and `wants_hungry`/`wants_leech`
//!   were never cleared after the resolve, so 11 Hungries (and a leech per
//!   tongue tick) re-spawned every tick too. The C# init runs ONCE
//!   (`localAI[0] == 1f` → `2f`, `:26214-26216`); the one-shot drain lives
//!   in `world_sim/npcs.rs` (`wof_spawns`).
//! * **Missing band clamps** — `MathHelper.Clamp` to
//!   `[num372*16, num373*16]` and the 160-px band enforcement
//!   (`:26003-26012`) existed nowhere in the old port.
//! * **Bottom scan misses the liquid term** — the C# counts
//!   `SolidTile || liquid > 0` in BOTH walks (`:25916`/`:25971`); the old
//!   bottom walk counted solids only.
//! * **Missing InWorld fluff gate** — `WorldGen.InWorld(x, y, 2)` gates
//!   both inner tests (`:25916`/`:25971`); the old scans had neither
//!   it nor the defensive `catch` (`:25921-25924`, effectively
//!   unreachable once InWorld passes — documented, not emulated).
//! * **Missing TargetClosest + dead-player direction pick** — the C# calls
//!   `TargetClosest()` and, when the target is dead, reads the sign toward
//!   that SAME `Main.player[target]` slot (`:26074-26092`; the loop
//!   re-reads one slot, it is not a nearest-active scan); the old arm
//!   faced by the session player's x.
//! * **Missing TargetClosest_WOF** — `dead || !gross` re-picks among
//!   living horrified players (`:26105-26108`, `NPC.cs:78621-78635`).
//! * **INT-division quirk** — `num381 = (Bottom + Top) / 2 - height / 2`
//!   (`:26013`) divides two INTs (the statics are `int`,
//!   `Main.cs:840`/`:842`); the old arm used f32 halves — odd sums pinned
//!   0.5 px off.
//! * **Rotation drops the num389 scale** — the C# multiplies BOTH aim
//!   deltas by the distance `num389` BEFORE the Atan2 (`:26130-26135`);
//!   the old arm atan2'd the raw deltas. The player-side halves are INTEGER
//!   (`(float)(width/2)`, `:26130-26131`/`:26138`/`:26147`), the wall
//!   centre FLOAT (`:26129`) but the comparison halves INTEGER
//!   (`:26138`/`:26147`); the offset is the literal `3.14f`.
//! * **Missing roar RNG cadence** — `localAI[3]++`, the
//!   `600 + Next(1000)` threshold and the `-Next(200)` re-arm
//!   (`:25886-25891`) were skipped as "cosmetic" — but they DRAW from
//!   `Main.rand` every tick, so skipping them desynchronises every
//!   later draw in the shared stream.
//! * **Missing localAI[0] == 0 band reset** — the arm's first tick writes
//!   `wofDrawAreaBottom/Top = -1` (`:25812-25817`); the -1 is NOT a C#
//!   static initializer (`wofDrawAreaTop/Bottom` are plain `int` = 0,
//!   `Main.cs:840`/`:842`) — it comes from `NPC.OnSpawn`'s type-113 branch
//!   (`:8440-8447`) and this reset. The port seeds
//!   `World.wof_draw_top/bottom = 0` at construction (the C# static defaults)
//!   and re-arms them to -1 in the same reset; the OnSpawn branch itself is
//!   not ported.
//! * **Missing expert arms** — the five expert speed bonuses + the
//!   `*1.35f + 0.35f` scale (`:26041-26065`) and the respawn roll
//!   (`:26155-26213`) were absent from the old arm.
//! * **Missing getGoodWorld arms** — the demon spawn (`:25818-25849`)
//!   and the `*1.1f + 0.2f` speed scale (`:26066-26070`).
//! * **Check order** — the C# order is: edge kill (NO return — the tick
//!   continues, `:25807-25810`) → NetUpdateLowPriority → localAI[0]
//!   init → getGood demon → tongue → roar → scans/ease/clamp → pin →
//!   ladder → direction → WOF re-target → abandonment (return) →
//!   sprite/rotation → expert respawn → init spawns. The old arm
//!   returned on the edge kill and folded the abandonment timer into
//!   `ai[0]` instead of `localAI[1]`.
//! * **NewNPC Bottom placement** — `NewNPC` sets `Bottom = (X, Y)`
//!   (`NPC.cs:81729`, `:81749`, `Entity.Bottom` setter: `position = (X - width/2,
//!   Y - height)`); the old sim spawned the eyes/Hungries/leeches at raw
//!   `(X, Y)` top-left — every minion sat half a box right and a full box low.
//!
//! Faithfulness notes (documented deviations, same conventions as the
//! sibling style-28/29 rounds):
//! * `this.active = false` (`:25809`) → the port's deactivation request
//!   `despawn_timer = 0` (the `despawn_expired` cull): the wall leaves the
//!   roster with `life` intact, so no death/loot. The edge kill does NOT
//!   return in the C# — the corpse keeps running the tick; kept. The
//!   abandonment kill (`:26115-26116`, `life = 0; active = false`) is the
//!   SAME deactivation — `NPC.checkDead` bails on `!active`, so the
//!   abandoned wall drops nothing and fires no death events (no Hardmode,
//!   no progression, no loot).
//! * `NetUpdateLowPriority` (`:25811`, `NPC.cs:91817-91820`) sets
//!   `netUpdatePendingFullSpamCooldown` — the port's `net_update_low`
//!   latch; the net glue latches it once into `NpcNetState`'s
//!   `pending_full_spam_cooldown` (`net_npc_sync.rs`), which only sends
//!   once `netSpam == 0`.
//! * `SoundEngine.PlaySound(4, ...)` (`:25890`/`:26114`) — the roar /
//!   death cues queue on `wants_sound` (S1-D-3 W-1d, the S1-E-21g
//!   drain): the int killed overload style 10, one case-4 pitch draw
//!   (`LegacySoundPlayer.cs:693`, `Main.rand.Next(-10, 11)`). The roar
//!   call draws it in-arm right after the `-Next(200)` re-arm and BEFORE
//!   the expert cadence draw (`:26172`), and the cue carries it
//!   (`NpcDeath10Pitched`; the tail drain replays it with no second
//!   draw). The attenuation gate and the style-10 already-Playing guard
//!   (`LegacySoundPlayer.cs:369-436`, `:686-689`) run in-arm before the
//!   draw via `ctx.listener` / `ctx.npc_killed_10_playing` (audit-02
//!   A02-0012): a refused play draws nothing and queues no cue.
//! * `Main.wofNPCIndex = whoAmI` (`:25894`) → `ctx.wof_npc_index` is an
//!   out-field the caller writes back to the World presence seam.
//! * The band statics are INTs in the C# (`Main.cs:840`/`:842`); the
//!   context carries them as `i32` and the caller owns the write-back
//!   (S1-D-3 W-1 converted `World.wof_draw_top/bottom` f32 → i32; the
//!   sim copies the arm's staged values right after the wall's update).
//! * `NPC.NewNPC` spawns are REQUESTS (`Style27Spawn`), resolved by the
//!   caller in C# order: leech (`:25882`), respawn Hungry (`:26209`),
//!   then the init eyes + 11 Hungries (`:26218-26224`). Each carries
//!   the exact `Bottom` payload + `Start`/`ai0` arguments; the
//!   `CountNPCS` gates (`:25880` < 10 leeches, `:25818` < 4 demons,
//!   `:26178`/`:26185` < 10 Hungries) ride the caller's live counts.
//! * `getGoodWorld` FireImp spawn (`:25818-25849`) is ported verbatim
//!   behind `ctx.get_good_world` incl. the 1000-attempt column walk; the
//!   wiring derives the flag from the `FOR_THE_WORTHY` seed
//!   (`npc.rs::ai_027_wof_family`) and feeds a live `CountNPCS(24)`
//!   (a04-s085-4), and the drain resolves the type-24 request to
//!   `NpcKind::FireImp`.
//! * `Player.gross` (Horrified) has no `TargetCandidate` field yet —
//!   `ctx.player_gross` is the parallel per-slot slice the wiring fills
//!   from `Player.gross` (`player.rs:1270`, S1-E-7c).
//! * The arm does NOT integrate `position += velocity` — the wall is
//!   `noTileCollide` (`:10394`), `UpdateNPC` owns the step.
#![allow(dead_code)] // WIRED (S1-D-3 W-1); the expert/getGood arms ride the live world flags (npc_expert_mode / FOR_THE_WORTHY)

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::{UnifiedRandom, World};

/// One `NPC.NewNPC` request the arm emits, in emission order. The
/// caller resolves it with the `Bottom = (x, y)` placement
/// (`NPC.cs:81729`, `Bottom` at `:81749`): `position = (x - width/2, y - height)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style27Spawn {
    /// The vanilla type id (117 leech head, 114 eye, 115 Hungry,
    /// 24 demon).
    pub npc_type: i32,
    /// The `X` argument (already `(int)`-truncated by the arm).
    pub x: i32,
    /// The `Y` argument (the Bottom payload).
    pub y: i32,
    /// The `Start` argument (`base.whoAmI` for the wall's parts).
    pub start: i32,
    /// The `ai0` argument.
    pub ai0: f32,
    /// `velocity.X = direction * 8` (`:25883`) — leech heads only.
    pub vx: Option<f32>,
}

/// Emit one `NewNPC` request, paying `NewNPC`'s For-the-Worthy variant roll
/// at the call site (`NPC.cs:81731-81741`: `if (Main.getGoodWorld &&
/// Main.rand.Next(3) != 0)` runs FIRST, before the slot search) on the
/// caller's `UpdateNPCs` stream (`Main.rand` inside `UpdateNPC`,
/// `Main.cs:18047-18049`; audit-02 A02-0059).
fn push_spawn(ctx: &mut Style27Context, spawn: Style27Spawn) {
    if ctx.get_good_world {
        let _ = ctx.rng.next_max(3);
    }
    ctx.spawns.push(spawn);
}

/// The `Main` statics + world flags the arm reads/writes through the
/// caller. The band fields are IN-OUT: the arm eases/clamps them in
/// place exactly like the C# mutates `Main.wofDrawAreaTop/Bottom`.
pub struct Style27Context<'a> {
    /// `Main.wofDrawAreaTop` (`Main.cs:840`) - INT, in-out.
    pub wof_draw_top: &'a mut i32,
    /// `Main.wofDrawAreaBottom` (`Main.cs:842`) - INT, in-out.
    pub wof_draw_bottom: &'a mut i32,
    /// `Main.wofNPCIndex` out-write (`:25894`) — the caller stores the
    /// wall's slot here (the port's presence seam).
    pub wof_npc_index: &'a mut i32,
    /// `Main.expertMode` (`:26041-26065`, `:26155`).
    pub expert: bool,
    /// `Main.getGoodWorld` (`:25818`, `:26066`).
    pub get_good_world: bool,
    /// `Main.netMode != 1` — the port is single-player/server, true.
    pub not_client: bool,
    /// The live `NPC.CountNPCS(117)` count (`:25880`).
    pub leech_head_count: i32,
    /// The live `NPC.CountNPCS(24)` count (`:25818`, getGood-only).
    pub demon_count: i32,
    /// The live Hungry (115) `ai[0]` values in SLOT order
    /// (`:26174-26184` collects up to 10; `:26185`'s `num392 < 10`
    /// gate reads the collected count).
    pub hungry_ai0s: &'a [f32],
    /// The target-scan slice (the C# loops 255 `Main.player` slots;
    /// the port's session player is slot 0).
    pub players: &'a [TargetCandidate],
    /// `Player.gross` per slot (`:26105`, `TargetClosest_WOF`'s
    /// `:78629` gate) — the parallel slice, same indexing as `players`.
    pub player_gross: &'a [bool],
    /// `Main.EverLastingTicker` for the `targetSetFrame` stamp.
    pub ticker: u64,
    /// `Main.rand` — the shared stream, drawn in the arm's order.
    pub rng: &'a mut UnifiedRandom,
    /// The audio listener the hoisted `:25890` roar pitch roll is gated
    /// against (`LegacySoundPlayer.cs:369-436`, before `:693`); `None` =
    /// headless caller (solo tests) → the roll is unconditional, the
    /// `Style75Ctx::listener` convention (audit-02 A02-0012).
    pub listener: Option<crate::sound::Listener>,
    /// `SoundInstanceNpcKilled[10] != null && State == Playing` — the case-4
    /// style-10 playing guard (`LegacySoundPlayer.cs:686-689`) that returns
    /// null BEFORE the `Next(-10, 11)` pitch draw. `false` in headless
    /// callers (no slot ever plays).
    pub npc_killed_10_playing: bool,
    /// The spawn requests, appended in C# emission order.
    pub spawns: &'a mut Vec<Style27Spawn>,
}

/// `NPC.AI()`'s aiStyle-27 arm (`NPC.cs:25805-26227`), one tick.
pub fn style27_step(npc: &mut Npc, world: &World, ctx: &mut Style27Context) {
    let (w, h) = npc.size();
    let wi = w as i32;
    let hi = h as i32;
    // `:25807-25810` — the world-edge kill. NOTE: no return — the C#
    // deactivates and keeps running the tick.
    if npc.x < 160.0 || npc.x > ((world.width - 10) * 16) as f32 {
        // `this.active = false` with `life` intact — NOT a death. The port's
        // deactivation request is `despawn_timer = 0` (the `despawn_expired`
        // cull, no loot/gore), so the death sweep never runs.
        npc.encourage_despawn(0);
    }
    // `:25811` — NetUpdateLowPriority (`NPC.cs:91817-91820`): arms only
    // the `netUpdatePendingFullSpamCooldown` latch, not `netUpdate`.
    npc.net_update_low = true;
    // `:25812-25817` — the first-tick band reset.
    if npc.local_ai[0] == 0.0 {
        npc.local_ai[0] = 1.0;
        *ctx.wof_draw_bottom = -1;
        *ctx.wof_draw_top = -1;
    }
    // `:25818-25849` — the getGoodWorld demon spawn. The Next(180) is
    // the FIRST && operand: it draws every tick on a getGood world.
    if ctx.get_good_world
        && ctx.not_client
        && ctx.rng.next_max(180) == 0
        && ctx.demon_count < 4
    {
        // num362 = 1 (`:25820`) — one spawn, up to 1000 column attempts.
        for _ in 0..1000 {
            // `:25826-25832` — the base column re-read EACH attempt. The
            // C# gate is only `target >= 0`; a slot missing from the port's
            // slice (e.g. the `ClearTarget` sentinel 255) reads the fixed
            // 256-slot `Main.player` array's inactive dummy (`NO_TARGET`:
            // position (0,0), 20x42 box -> Center (10,21) -> col 0, row 1).
            let mut num340 = ((npc.x + w * 0.5) / 16.0) as i32;
            let mut num341 = ((npc.y + h * 0.5) / 16.0) as i32;
            if npc.target >= 0 {
                let p = ctx
                    .players
                    .get(npc.target as usize)
                    .unwrap_or(&crate::npc_target::NO_TARGET);
                num340 = ((p.x + p.width as f32 / 2.0) / 16.0) as i32;
                num341 = ((p.y + p.height as f32 / 2.0) / 16.0) as i32;
            }
            // `:25833-25834` — the per-attempt jitter pair, in order.
            let num340 = num340 + ctx.rng.next_range(-50, 51);
            let mut num341 = num341 + ctx.rng.next_range(-50, 51);
            while num341 < world.height - 10 && !solid_tile(world, num340, num341) {
                num341 += 1;
            }
            num341 -= 1;
            if !solid_tile(world, num340, num341) {
                // `:25840` — NewNPC at (col*16+8, row*16), type 24.
                push_spawn(ctx, Style27Spawn {
                    npc_type: 24,
                    x: num340 * 16 + 8,
                    y: num341 * 16,
                    start: 0,
                    ai0: 0.0,
                    vx: None,
                });
                break;
            }
        }
    }
    // `:25850-25865` — the tongue timer with the hp bonuses.
    npc.ai[1] += 1.0;
    if npc.ai[2] == 0.0 {
        if (npc.hp as f64) < (npc.max_hp as f64) * 0.5 {
            npc.ai[1] += 1.0;
        }
        if (npc.hp as f64) < (npc.max_hp as f64) * 0.2 {
            npc.ai[1] += 1.0;
        }
        if npc.ai[1] > 2700.0 {
            npc.ai[2] = 1.0;
        }
    }
    // `:25866-25885` — the tongue phase machine + the leech spawn.
    let num343 = 60;
    if npc.ai[2] > 0.0 && npc.ai[1] > num343 as f32 {
        let mut num344 = 3;
        if (npc.hp as f64) < (npc.max_hp as f64) * 0.3 {
            num344 += 1;
        }
        npc.ai[2] += 1.0;
        npc.ai[1] = 0.0;
        if npc.ai[2] > num344 as f32 {
            npc.ai[2] = 0.0;
        }
        if ctx.not_client && ctx.leech_head_count < 10 {
            // `:25882-25883` — the INTEGER half-extents on the spawn
            // payload, Start = 1, velocity.X = direction * 8.
            push_spawn(ctx, Style27Spawn {
                npc_type: 117,
                x: (npc.x + (wi / 2) as f32) as i32,
                y: (npc.y + (hi / 2) as f32 + 20.0) as i32,
                start: 1,
                ai0: 0.0,
                vx: Some(npc.facing as f32 * 8.0),
            });
        }
    }
    // `:25886-25891` — the roar cadence. ALL draws are stream-visible:
    // the `600 + Next(1000)` threshold every tick, the `-Next(200)` re-arm
    // and the case-4 pitch `Next(-10, 11)` when the roar fires.
    npc.local_ai[3] += 1.0;
    if npc.local_ai[3] >= (600 + ctx.rng.next_max(1000)) as f32 {
        npc.local_ai[3] = -ctx.rng.next_max(200) as f32;
        // `:25890` — SoundEngine.PlaySound(4, (int)position.X,
        // (int)position.Y, 10): the int killed overload, style 10. The C#
        // call runs LegacySoundPlayer synchronously: the attenuation gate
        // (`:369-436`) and the style-10 already-Playing guard (`:686-689`,
        // `ctx.npc_killed_10_playing`) run FIRST and return null without
        // drawing when they refuse; only then case 4 draws the pitch
        // `Main.rand.Next(-10, 11)` (`:693`). When it fires the roll lands
        // HERE — before the expert cadence roll (`:26172`) — and the cue
        // carries it (`NpcDeath10Pitched`); the slot's tail drain replays the
        // roll with no second draw (the `Item8Pitched` convention). A refused
        // play consumes no draw and queues no cue (audit-02 A02-0012).
        if crate::sound::sound_pitch_gate(4, npc.x, npc.y, ctx.listener)
            && !ctx.npc_killed_10_playing
        {
            let pitch = ctx.rng.next_range(-10, 11);
            npc.wants_sound.push(crate::npc::NpcSoundRequest {
                cue: crate::npc::NpcSoundCue::NpcDeath10Pitched(pitch),
                x: npc.x,
                y: npc.y,
            });
        }
    }
    // `:25892-25897` — the scan bounds. `Main.UnderworldLayer =
    // maxTilesY - 200` (`Main.cs:2790`).
    let underworld_layer = world.height - 200;
    let num372 = underworld_layer + 10;
    let num373 = num372 + 70;
    *ctx.wof_npc_index = npc.slot as i32; // `:25894`
    let num348 = (npc.x / 16.0) as i32;
    let num349 = ((npc.x + wi as f32) / 16.0) as i32;
    // `:25897` — the INTEGER half-height.
    let num376 = ((npc.y + (hi / 2) as f32) / 16.0) as i32;
    // `:25898-25926` — the bottom walk: 15 solid-or-liquid tiles.
    let mut num351 = 0;
    let mut num352 = num376 + 7;
    while num351 < 15 && num352 > underworld_layer {
        num352 += 1;
        if num352 > world.height - 10 {
            num352 = world.height - 10;
            break;
        }
        if num352 < num372 {
            continue;
        }
        for num353 in num348..=num349 {
            // `:25916` — InWorld(x, y, 2) gates the test; an
            // out-of-fluff column counts NOTHING (the `catch` at
            // `:25921-25924` is defensive — InWorld already bounds the
            // tile access, so it is effectively unreachable).
            if in_world_fluff(world, num353, num352, 2)
                && (solid_tile(world, num353, num352) || liquid_at(world, num353, num352))
            {
                num351 += 1;
            }
        }
    }
    num352 += 4;
    // `:25927-25947` — the bottom ease, 1 px per tick.
    ease_band(ctx.wof_draw_bottom, num352 * 16);
    // `:25948-25981` — the top walk mirrors it.
    num351 = 0;
    num352 = num376 - 7;
    while num351 < 15 && num352 < world.height - 10 {
        num352 -= 1;
        if num352 <= 10 {
            num352 = 10;
            break;
        }
        if num352 > num373 {
            continue;
        }
        if num352 < num372 {
            num352 = num372;
            break;
        }
        for num354 in num348..=num349 {
            // `:25971` — the same InWorld + solid-or-liquid test.
            if in_world_fluff(world, num354, num352, 2)
                && (solid_tile(world, num354, num352) || liquid_at(world, num354, num352))
            {
                num351 += 1;
            }
        }
    }
    num352 -= 4;
    // `:25982-26002` — the top ease.
    ease_band(ctx.wof_draw_top, num352 * 16);
    // `:26003-26012` — the band clamps + the 160-px enforcement.
    *ctx.wof_draw_top = (*ctx.wof_draw_top).clamp(num372 * 16, num373 * 16);
    *ctx.wof_draw_bottom = (*ctx.wof_draw_bottom).clamp(num372 * 16, num373 * 16);
    if *ctx.wof_draw_top > *ctx.wof_draw_bottom - 160 {
        *ctx.wof_draw_top = *ctx.wof_draw_bottom - 160;
    } else if *ctx.wof_draw_bottom < *ctx.wof_draw_top + 160 {
        *ctx.wof_draw_bottom = *ctx.wof_draw_top + 160;
    }
    // `:26013-26023` — the Y pinning. `(Bottom + Top) / 2` and
    // `height / 2` are INT divisions (`:26013`); the ±1 velocity
    // writes are dead stores (the C# zeroes Y right after) — kept.
    let num355 = ((*ctx.wof_draw_bottom + *ctx.wof_draw_top) / 2 - hi / 2) as f32;
    if npc.y > num355 + 1.0 {
        npc.vy = -1.0;
    } else if npc.y < num355 - 1.0 {
        npc.vy = 1.0;
    }
    npc.vy = 0.0;
    npc.y = num355;
    // `:26024-26070` — the slide-speed ladder.
    let mut num356 = 1.5f32;
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.75 {
        num356 += 0.25;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.5 {
        num356 += 0.4;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.25 {
        num356 += 0.5;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.1 {
        num356 += 0.6;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.66 && ctx.expert {
        num356 += 0.3;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.33 && ctx.expert {
        num356 += 0.3;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.05 && ctx.expert {
        num356 += 0.6;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.035 && ctx.expert {
        num356 += 0.6;
    }
    if (npc.hp as f64) < (npc.max_hp as f64) * 0.025 && ctx.expert {
        num356 += 0.6;
    }
    if ctx.expert {
        num356 = num356 * 1.35 + 0.35;
    }
    if ctx.get_good_world {
        num356 = num356 * 1.1 + 0.2;
    }
    // `:26071-26094` — the direction pick: TargetClosest, then, when the
    // target is dead, the sign toward THAT slot. The C# loop `:26078`
    // iterates 255 times but re-reads `Main.player[this.target]` every
    // iteration (`:26080`), so the metric is the single target slot's
    // distance and the sign is `Center.X < player.Center.X` (`:26087`);
    // if that slot is inactive `num384` stays 0 (`:26076`).
    if npc.vx == 0.0 {
        target_closest(npc, world, ctx.players, true, 27, ctx.ticker);
        let tp_dead = target_player(ctx.players, npc.target)
            .map(|p| p.dead)
            .unwrap_or(false);
        if tp_dead {
            let mut num358 = 0;
            if let Some(p) = target_player(ctx.players, npc.target) {
                if p.active {
                    let (cx, _cy) = npc.center();
                    let pcx = p.x + p.width as f32 / 2.0;
                    num358 = if cx < pcx { 1 } else { -1 };
                }
            }
            npc.facing = num358;
        }
        npc.vx = npc.facing as f32;
    }
    // `:26095-26104` — the one-sided speed lock.
    if npc.vx < 0.0 {
        npc.vx = 0.0 - num356;
        npc.facing = -1;
    } else {
        npc.vx = num356;
        npc.facing = 1;
    }
    // `:26105-26108` — TargetClosest_WOF when the target is dead or
    // not gross (Horrified). The shared scan with the gross gate.
    {
        let idx = target_slot(npc.target);
        let tp = ctx.players.get(idx);
        let gross = ctx.player_gross.get(idx).copied().unwrap_or(false);
        if tp.map(|p| p.dead).unwrap_or(false) || !gross {
            target_closest_wof(npc, world, ctx.players, ctx.player_gross, ctx.ticker);
        }
    }
    // `:26109-26127` — the dead-player abandonment on localAI[1].
    let tp_dead = target_player(ctx.players, npc.target)
        .map(|p| p.dead)
        .unwrap_or(false);
    if tp_dead {
        npc.local_ai[1] += 1.0 / 180.0;
        if npc.local_ai[1] >= 1.0 {
            // `:26114` — SoundEngine.PlaySound(4, (int)position.X,
            // (int)position.Y, 10): the abandonment death cry, queued
            // BEFORE the deactivation (the C#'s order). Same in-arm shape
            // as the `:25890` roar: the attenuation gate and style-10
            // already-Playing guard run FIRST, then the case-4 pitch draw
            // `Next(-10, 11)` (`LegacySoundPlayer.cs:693`) lands HERE,
            // before the post-AI dust roll, and the cue carries it
            // (`NpcDeath10Pitched`). A refused play consumes no draw and
            // queues no cue. The corpse's `wants_sound` still drains at the
            // slot's tail — the sim's drain loop runs for every slot, dead
            // included.
            if crate::sound::sound_pitch_gate(4, npc.x, npc.y, ctx.listener)
                && !ctx.npc_killed_10_playing
            {
                let pitch = ctx.rng.next_range(-10, 11);
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::NpcDeath10Pitched(pitch),
                    x: npc.x,
                    y: npc.y,
                });
            }
            // `:26115-26116` — `life = 0; active = false;`. `checkDead`
            // bails on its first line for an inactive NPC (`!active ||
            // life > 0`), so the abandoned wall drops NOTHING and fires no
            // death events. The port models `active = false` as the
            // `despawn_timer = 0` cull (same as the edge kill at `:25809`);
            // the C#'s `life = 0` is the port's `hp = 0`, and the cull
            // (world_sim/npcs.rs:11519) runs BEFORE the death retain
            // (`:11938`), so the zeroed wall is removed without loot.
            npc.hp = 0;
            npc.encourage_despawn(0);
            return;
        }
    } else {
        npc.local_ai[1] = (npc.local_ai[1] - 1.0 / 30.0).clamp(0.0, 1.0);
    }
    // `:26128-26154` — the sprite flip + the eye rotation. The aim
    // deltas scale by num363 (the distance) BEFORE the Atan2
    // (`:26130-26135`); the player halves are INTEGER, the wall
    // centre FLOAT (`:26129`), the comparison halves INTEGER
    // (`:26138`/`:26147`); the offset is the literal 3.14f.
    npc.sprite_dir = npc.facing;
    let vector33_x = npc.x + w * 0.5;
    let vector33_y = npc.y + h * 0.5;
    let (px, py, pw, ph) = match target_player(ctx.players, npc.target) {
        Some(p) => (p.x, p.y, p.width, p.height),
        None => (0.0, 0.0, 0, 0),
    };
    let mut num361 = px + (pw / 2) as f32 - vector33_x;
    let mut num362 = py + (ph / 2) as f32 - vector33_y;
    // `NPC.cs:26132` — `(float)Math.Sqrt(num387 * num387 + num388 * num388)`:
    // the sum is f32, the root is the double `Math.Sqrt` narrowed to f32.
    let num363 = ((num361 * num361 + num362 * num362) as f64).sqrt() as f32;
    num361 *= num363;
    num362 *= num363;
    let player_half_x = px + (pw / 2) as f32;
    let wall_half_x = npc.x + (wi / 2) as f32;
    if npc.facing > 0 {
        if player_half_x > wall_half_x {
            // `NPC.cs:26140` — `(float)Math.Atan2(0f - num388, 0f - num387)
            // + 3.14f`: double Atan2 narrowed to f32, THEN the f32 + 3.14f;
            // `0f - x` keeps +0.0 where `-x` would give -0.0.
            npc.rotation =
                ((0.0f32 - num362) as f64).atan2((0.0f32 - num361) as f64) as f32 + 3.14;
        } else {
            npc.rotation = 0.0;
        }
    } else if player_half_x < wall_half_x {
        // `NPC.cs:26149` — `(float)Math.Atan2(num388, num387) + 3.14f`.
        npc.rotation = (num362 as f64).atan2(num361 as f64) as f32 + 3.14;
    } else {
        npc.rotation = 0.0;
    }
    // `:26155-26213` — the expert Hungry respawn roll.
    if ctx.expert && ctx.not_client {
        // `:26157-26170` — the hp-squared cadence with the three
        // INT-division floors. `(float)life / (float)lifeMax` is a
        // FLOAT ratio here (unlike the Hungry arm's :26341 INT quirk).
        let mut num365 = (1.0 + npc.hp as f32 / npc.max_hp as f32 * 10.0) as i32;
        num365 *= num365;
        if num365 < 400 {
            num365 = (num365 * 19 + 400) / 20;
        }
        if num365 < 60 {
            num365 = (num365 * 3 + 60) / 4;
        }
        if num365 < 20 {
            num365 = (num365 + 20) / 2;
        }
        // `:26171-26172` — the cadence gate draw (every expert tick).
        if ctx.rng.next_max((num365 as f64 * 0.7) as i32) == 0 {
            // `:26174-26183` — collect up to 10 live Hungry ai[0]s in
            // slot order (the caller pre-collects; the C# caps at 10).
            let mut array = [0.0f32; 10];
            let mut num366 = 0usize;
            for &a in ctx.hungry_ai0s.iter() {
                if num366 < 10 {
                    array[num366] = a;
                    num366 += 1;
                }
            }
            let max_value = 1 + num366 as i32 * 2;
            // `:26185` — the second draw, only under the < 10 gate.
            if num366 < 10 && ctx.rng.next_max(max_value) <= 1 {
                let mut num368 = -1i32;
                for _ in 0..1000 {
                    // `:26188-26206` — the free-slot pick loop.
                    let num370 = ctx.rng.next_max(10);
                    let num371 = num370 as f32 * 0.1 - 0.05;
                    let mut flag41 = true;
                    for &taken in array.iter().take(num366) {
                        if num371 == taken {
                            flag41 = false;
                            break;
                        }
                    }
                    if flag41 {
                        num368 = num370;
                        break;
                    }
                }
                if num368 >= 0 {
                    // `:26209` — the respawn at (position.X, num355).
                    push_spawn(ctx, Style27Spawn {
                        npc_type: 115,
                        x: npc.x as i32,
                        y: num355 as i32,
                        start: npc.slot as i32,
                        ai0: num368 as f32 * 0.1 - 0.05,
                        vx: None,
                    });
                }
            }
        }
    }
    // `:26214-26226` — the ONE-TIME init: two mirror eyes + 11 Hungries.
    if ctx.not_client && npc.local_ai[0] == 1.0 {
        npc.local_ai[0] = 2.0;
        let center_y = npc.y + h * 0.5;
        // `:26218` — the top eye, ai0 = 1.
        push_spawn(ctx, Style27Spawn {
            npc_type: 114,
            x: npc.x as i32,
            y: ((center_y + *ctx.wof_draw_top as f32) / 2.0) as i32,
            start: npc.slot as i32,
            ai0: 1.0,
            vx: None,
        });
        // `:26220` — the bottom eye, ai0 = -1.
        push_spawn(ctx, Style27Spawn {
            npc_type: 114,
            x: npc.x as i32,
            y: ((center_y + *ctx.wof_draw_bottom as f32) / 2.0) as i32,
            start: npc.slot as i32,
            ai0: -1.0,
            vx: None,
        });
        // `:26221-26225` — the 11 Hungries at the bottom-half row.
        let num374 = (center_y + *ctx.wof_draw_bottom as f32) / 2.0;
        for num375 in 0..11 {
            push_spawn(ctx, Style27Spawn {
                npc_type: 115,
                x: npc.x as i32,
                y: num374 as i32,
                start: npc.slot as i32,
                ai0: num375 as f32 * 0.1 - 0.05,
                vx: None,
            });
        }
    }
}

/// `NPC.TargetClosest_WOF` (`NPC.cs:77668-77682`): the shared tracking
/// scan gated on `active && !dead && !ghost && gross` — the Horrified
/// filter. Rides `npc_target`'s `TryTrackingTarget`/
/// `SetTargetTrackingValues` through a filtered candidate view (a
/// non-gross slot is marked inactive so the shared scan skips it,
/// exactly the C# gate).
fn target_closest_wof(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    gross: &[bool],
    ticker: u64,
) {
    // `NPC.cs:78621-78635` scans the fixed 255-slot `Main.player` array
    // in place with the gross gate, no allocation. Keep the same slot
    // indices (`npc.target` is the slot) on a stack buffer capped at the
    // C# loop's 255 slots; entries past the caller's slice stay the
    // inactive dummy (`NO_TARGET`), and non-gross/inactive slots are
    // marked inactive so the shared scan skips them.
    let len = players.len().min(255);
    let mut filtered = [NO_TARGET; 255];
    for (i, p) in players.iter().take(len).enumerate() {
        let mut q = *p;
        if !(p.active && !p.dead && !p.ghost && gross.get(i).copied().unwrap_or(false)) {
            q.active = false;
        }
        filtered[i] = q;
    }
    target_closest(npc, world, &filtered[..len], true, 27, ticker);
}

/// The C#'s slot-0 fallback for an unset target
/// (`SetTargetTrackingValues`, `NPC.cs:77731-77734`).
fn target_slot(target: i32) -> usize {
    if target < 0 || target >= 255 {
        0
    } else {
        target as usize
    }
}

/// The `Main.player[this.target]` read with the slot-0 fallback.
fn target_player<'a>(players: &'a [TargetCandidate], target: i32) -> Option<&'a TargetCandidate> {
    players.get(target_slot(target))
}

/// `WorldGen.SolidTile(int i, int j, bool noDoors = false)` (`WorldGen.cs:70872`):
/// active + solid-set, excluding solid-tops (platforms), half-bricks,
/// slopes and actuated tiles. `noDoors` is false at both walk call sites.
/// An out-of-world coordinate is the C# `try/catch` path: `Main.tile[i, j]`
/// throws `IndexOutOfRangeException` and `catch {} return false;`
/// (`WorldGen.cs:70874-70892`). The port has no null tile entries, so
/// `world.tile` `None` is ALWAYS that exception path → `false`. (The
/// `if (Main.tile[i, j] == null) return true;` head, `:70876-70879`,
/// never fires in the port; in particular an out-of-world column in the
/// getGoodWorld demon spawn walk (`NPC.cs:25834-25840`) keeps descending
/// and spawns at `maxTilesY - 11`, as in the C#.)
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && tr_core::tiledata::TILE_SOLID.has(t.kind)
        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `Main.tile[x, y].liquid > 0` (`:25916`/`:25971`).
fn liquid_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.liquid > 0)
}

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs`): the fluff-margin
/// bounds test.
fn in_world_fluff(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// The 1-px-per-tick band ease (`:25927-25947`/`:25982-26002`), shared
/// by the top and bottom statics.
fn ease_band(band: &mut i32, target: i32) {
    if *band == -1 {
        *band = target;
    } else if *band > target {
        *band -= 1;
        if *band < target {
            *band = target;
        }
    } else if *band < target {
        *band += 1;
        if *band > target {
            *band = target;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::FLAG_ACTIVE;

    const GROSS: &[bool] = &[true];

    fn wall(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::WallOfFlesh, x, y, 1, 0.0);
        n.hp = n.max_hp;
        n.slot = 7;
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

    fn underworld() -> World {
        // 200×400: UnderworldLayer = 200, the band rows 210..280.
        World::new("t".into(), 200, 400)
    }

    struct Harness {
        top: i32,
        bottom: i32,
        index: i32,
        rng: UnifiedRandom,
        spawns: Vec<Style27Spawn>,
    }

    impl Harness {
        fn new(seed: i32) -> Self {
            Self {
                top: -1,
                bottom: -1,
                index: -1,
                rng: UnifiedRandom::new(seed),
                spawns: Vec::new(),
            }
        }

        fn step(&mut self, npc: &mut Npc, world: &World, players: &[TargetCandidate]) {
            let mut ctx = Style27Context {
                wof_draw_top: &mut self.top,
                wof_draw_bottom: &mut self.bottom,
                wof_npc_index: &mut self.index,
                expert: false,
                get_good_world: false,
                not_client: true,
                leech_head_count: 0,
                demon_count: 0,
                hungry_ai0s: &[],
                players,
                player_gross: GROSS,
                ticker: 0,
                rng: &mut self.rng,
                listener: None,
                npc_killed_10_playing: false,
                spawns: &mut self.spawns,
            };
            style27_step(npc, world, &mut ctx);
        }
    }

    /// The init fires ONCE: tick 1 emits 2 eyes + 11 Hungries in C#
    /// order, tick 2 emits nothing (`localAI[0]` 1 → 2, `:26214-26216`).
    /// The live sim re-spawns every tick — the catastrophic defect.
    #[test]
    fn the_init_spawns_fire_once_in_csharp_order() {
        let w = underworld();
        let mut n = wall(1000.0, 220.0 * 16.0);
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut h = Harness::new(42);
        h.step(&mut n, &w, &players);
        assert_eq!(n.local_ai[0], 2.0);
        assert_eq!(h.spawns.len(), 13);
        assert_eq!(h.spawns[0].npc_type, 114);
        assert_eq!(h.spawns[0].ai0, 1.0);
        // `:26217`/`:26219`/`:26221` — the top eye halves against the TOP
        // band, the bottom eye and all 11 Hungries against the BOTTOM band,
        // each `(int)`-truncated and placed through `NewNPC`'s Bottom.
        let center_y = n.y + 60.0;
        assert_eq!(h.spawns[0].x, 1000);
        assert_eq!(h.spawns[0].y, ((center_y + h.top as f32) / 2.0) as i32);
        assert_eq!(h.spawns[1].npc_type, 114);
        assert_eq!(h.spawns[1].ai0, -1.0);
        assert_eq!(h.spawns[1].x, 1000);
        assert_eq!(h.spawns[1].y, ((center_y + h.bottom as f32) / 2.0) as i32);
        for i in 0..11 {
            assert_eq!(h.spawns[2 + i].npc_type, 115);
            assert_eq!(h.spawns[2 + i].ai0, i as f32 * 0.1 - 0.05);
            assert_eq!(h.spawns[2 + i].start, 7);
            assert_eq!(h.spawns[2 + i].x, 1000);
            assert_eq!(
                h.spawns[2 + i].y,
                ((center_y + h.bottom as f32) / 2.0) as i32,
                "the Hungries ride the BOTTOM band row"
            );
        }
        h.spawns.clear();
        h.step(&mut n, &w, &players);
        assert!(h.spawns.is_empty(), "the init must not re-fire");
    }

    /// The first tick resets both band statics to −1 (`:25815-25816`)
    /// then the ease snaps them to the scan targets (`:25928-25931`/`:25983-25986`)
    /// and the clamps hold (`:26003-26004`).
    #[test]
    fn the_first_tick_resets_and_snaps_the_band() {
        let w = underworld();
        let mut n = wall(1000.0, 220.0 * 16.0);
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut h = Harness::new(1);
        h.top = 9999;
        h.bottom = 9999;
        h.step(&mut n, &w, &players);
        // Air world: the bottom walk runs to maxTilesY-10 = 390, +4 →
        // 394*16 = 6304, clamped to num373*16 = 280*16 = 4480. The top
        // walk breaks at num372 = 210, −4 → 206*16 = 3296, clamped up
        // to 210*16 = 3360. The 160-px rule does not fire (4480 − 3360
        // = 1120 > 160).
        assert_eq!(h.top, 3360);
        assert_eq!(h.bottom, 4480);
        assert_eq!(h.index, 7);
    }

    /// The band clamps (`:26003-26012`): the 160-px rule pushes two close
    /// statics apart. NOTE — the rule runs AFTER the clamp and is NOT
    /// re-clamped, so the pair is only inside [num372*16, num373*16]
    /// when the rule does not fire (this fixture pushes `top` to 4312,
    /// still in range); see `the_160px_rule_runs_after_the_clamp` for the
    /// out-of-range case.
    #[test]
    fn the_band_clamps_hold_the_160px_minimum() {
        let w = underworld();
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0; // skip the reset
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut h = Harness::new(1);
        h.top = 4470;
        h.bottom = 4471;
        h.step(&mut n, &w, &players);
        assert!(h.top >= 3360 && h.top <= 4480);
        assert!(h.bottom >= 3360 && h.bottom <= 4480);
        assert_eq!(h.bottom - h.top, 160, "the rule closes the band to 160");
    }

    /// The clamp-then-rule order (`:26003-26012`): the 160-px rule is NOT
    /// followed by a re-clamp, so `top` ends 80 px BELOW the clamp floor
    /// (3280 < 3360). A rule-then-clamp order (or a re-clamp) would leave
    /// `top` at 3360.
    #[test]
    fn the_160px_rule_runs_after_the_clamp() {
        let mut w = underworld();
        // Solid rows 210-211 (the clamp floor = num372*16 = 3360) across
        // the wall's 9 columns: the bottom walk stops at 211 → (211+4)*16
        // = 3440; the top walk breaks at num372 → (210-4)*16 = 3296.
        for x in 0..200 {
            for y in [210, 211] {
                if let Some(t) = w.tile_mut(x, y) {
                    t.flags |= FLAG_ACTIVE;
                    t.kind = 1; // stone — TILE_SOLID
                }
            }
        }
        // num376 = (3172 + 60)/16 = 202 → the bottom walk starts testing
        // at row 210 (the first row >= num372).
        let mut n = wall(1000.0, 202.0 * 16.0 - 60.0);
        let players = [cand(1200.0, 202.0 * 16.0)];
        let mut h = Harness::new(1); // localAI[0] = 0: the reset snaps -1 to target
        h.step(&mut n, &w, &players);
        assert_eq!(h.bottom, 3440);
        assert_eq!(h.top, 3280, "the 160-px rule pushes top below the clamp floor");
    }

    /// The Y pin uses INT halves (`:26013`): an odd band sum truncates
    /// (a float port would pin 0.5 px lower).
    #[test]
    fn the_y_pin_divides_ints() {
        let w = underworld();
        let mut n = wall(1000.0, 0.0);
        n.local_ai[0] = 2.0;
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut h = Harness::new(1);
        // y = 0 → num376 = 3: the bottom walk never enters (10 > 200
        // false) → target (3+7+4)*16 = 224; the top walk breaks at 10
        // → target (10−4)*16 = 96. The eases step top 3361 → 3360
        // (clamped) and bottom 3522 → 3521; the 160-px rule does not
        // fire (3521 − 3360 = 161). Sum 6881 / 2 = 3440 (INT), − 60.
        h.top = 3361;
        h.bottom = 3522;
        h.step(&mut n, &w, &players);
        assert_eq!(h.top, 3360);
        assert_eq!(h.bottom, 3521);
        assert_eq!(n.y, 3380.0); // float halves would give 3380.5
        assert_eq!(n.vy, 0.0);
    }

    /// The speed ladder (`:26024-26040`): the classic rows sum
    /// 1.5/1.75/2.15/2.65/3.25 at the 75/50/25/10% thresholds, f64
    /// compares against the raw ints. 0.75/0.5/0.25 are exactly
    /// representable, so the exact boundaries 6000/4000/2000 pin the
    /// STRICT `<` (an inclusive `<=` would fire one bonus early).
    #[test]
    fn the_classic_speed_ladder_matches_the_thresholds() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        for (hp, want) in [
            (8000, 1.5f32),
            (6000, 1.5), // 8000*0.75 boundary: strict < → no bonus
            (5999, 1.75),
            (4000, 1.75), // 8000*0.5 boundary
            (3999, 2.15),
            (2000, 2.15), // 8000*0.25 boundary
            (1999, 2.65),
            (799, 3.25),
        ] {
            let mut n = wall(1000.0, 220.0 * 16.0);
            n.hp = hp;
            n.vx = 1.0; // skip the target pick
            let mut h = Harness::new(1);
            h.step(&mut n, &w, &players);
            assert!((n.vx - want).abs() < 1e-5, "hp {hp}: {} != {want}", n.vx);
            assert_eq!(n.facing, 1);
            assert_eq!(n.sprite_dir, 1);
        }
    }

    /// The expert ladder (`:26041-26065`): at full hp the expert scale
    /// alone gives 1.5*1.35+0.35 = 2.375; below 2.5% hp all five
    /// bonuses fire on top of the classic rows.
    #[test]
    fn the_expert_ladder_scales_and_bonuses() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.vx = 1.0;
        let mut h = Harness::new(1);
        let mut ctx = Style27Context {
            wof_draw_top: &mut h.top,
            wof_draw_bottom: &mut h.bottom,
            wof_npc_index: &mut h.index,
            expert: true,
            get_good_world: false,
            not_client: true,
            leech_head_count: 0,
            demon_count: 0,
            hungry_ai0s: &[],
            players: &players,
            player_gross: GROSS,
            ticker: 0,
            rng: &mut h.rng,
            listener: None,
            npc_killed_10_playing: false,
            spawns: &mut h.spawns,
        };
        style27_step(&mut n, &w, &mut ctx);
        assert!((n.vx - 2.375).abs() < 1e-5);
        let mut n2 = wall(1000.0, 220.0 * 16.0);
        n2.hp = 100; // < 2.5% of 8000
        n2.vx = 1.0;
        let mut h2 = Harness::new(1);
        let mut ctx2 = Style27Context {
            wof_draw_top: &mut h2.top,
            wof_draw_bottom: &mut h2.bottom,
            wof_npc_index: &mut h2.index,
            expert: true,
            get_good_world: false,
            not_client: true,
            leech_head_count: 0,
            demon_count: 0,
            hungry_ai0s: &[],
            players: &players,
            player_gross: GROSS,
            ticker: 0,
            rng: &mut h2.rng,
            listener: None,
            npc_killed_10_playing: false,
            spawns: &mut h2.spawns,
        };
        style27_step(&mut n2, &w, &mut ctx2);
        let want = (1.5 + 0.25 + 0.4 + 0.5 + 0.6 + 0.3 + 0.3 + 0.6 + 0.6 + 0.6) * 1.35 + 0.35;
        assert!((n2.vx - want).abs() < 1e-4);
    }

    /// The tongue cycle (`:25850-25885`): ai[1] crosses 2700 → ai[2]=1,
    /// then every 61 ticks a leech request with Start=1 and vx=dir*8;
    /// the spawn payload uses the PRE-pin y and INTEGER half-extents.
    #[test]
    fn the_tongue_cycle_emits_leech_requests() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.ai[1] = 2700.0;
        n.vx = 1.0;
        let mut h = Harness::new(1);
        // ai[1] 2701 > 2700 → ai[2] = 1, and the SAME tick's spawn
        // block (`:25867` follows `:25861-25864`) fires: ai[1] 2701 > 60 →
        // ai[2] = 2, ai[1] = 0, one leech request.
        h.step(&mut n, &w, &players);
        assert_eq!(n.ai[2], 2.0);
        assert_eq!(n.ai[1], 0.0);
        assert_eq!(h.spawns.len(), 1);
        n.ai[1] = 61.0;
        h.spawns.clear();
        let pre_y = n.y;
        h.step(&mut n, &w, &players);
        assert_eq!(n.ai[1], 0.0);
        assert_eq!(n.ai[2], 3.0);
        assert_eq!(h.spawns.len(), 1);
        let s = h.spawns[0];
        assert_eq!(s.npc_type, 117);
        assert_eq!(s.start, 1);
        assert_eq!(s.vx, Some(8.0));
        assert_eq!(s.x, (1000.0 + 60.0) as i32);
        assert_eq!(s.y, (pre_y + 60.0 + 20.0) as i32);
    }

    /// The leech gate: CountNPCS(117) >= 10 suppresses the spawn but
    /// the phase machine still advances (`:25880`).
    #[test]
    fn the_leech_count_gate_suppresses_only_the_spawn() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.ai[2] = 1.0;
        n.ai[1] = 61.0;
        n.vx = 1.0;
        let mut h = Harness::new(1);
        let mut ctx = Style27Context {
            wof_draw_top: &mut h.top,
            wof_draw_bottom: &mut h.bottom,
            wof_npc_index: &mut h.index,
            expert: false,
            get_good_world: false,
            not_client: true,
            leech_head_count: 10,
            demon_count: 0,
            hungry_ai0s: &[],
            players: &players,
            player_gross: GROSS,
            ticker: 0,
            rng: &mut h.rng,
            listener: None,
            npc_killed_10_playing: false,
            spawns: &mut h.spawns,
        };
        style27_step(&mut n, &w, &mut ctx);
        assert!(h.spawns.is_empty());
        assert_eq!(n.ai[2], 2.0);
    }

    /// The edge kill (`:25807-25810`) deactivates WITHOUT returning —
    /// the tick continues (the init still fires on the corpse tick).
    #[test]
    fn the_edge_kill_does_not_return() {
        let w = underworld();
        let mut n = wall(100.0, 220.0 * 16.0); // x < 160
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        // `:25809` is `this.active = false` — NOT a death: `life` stays
        // 8000. The port models the deactivation as `despawn_timer = 0`
        // (the no-loot/no-gore cull), so assert that request instead.
        assert_eq!(n.hp, 8000, "active=false leaves life intact (:25809)");
        assert_eq!(n.despawn_timer, 0, "the deactivation request");
        assert_eq!(n.local_ai[0], 2.0, "the tick ran past the kill");
        assert_eq!(h.spawns.len(), 13);
    }

    /// The abandonment (`:26109-26127`): a dead target ramps
    /// localAI[1] by 1/180 per tick, kills at >= 1 and RETURNS; a
    /// living target recovers by 1/30 clamped to [0, 1].
    #[test]
    fn the_abandonment_timer_ramps_and_recovers() {
        let w = underworld();
        let mut dead = cand(1200.0, 220.0 * 16.0);
        dead.dead = true;
        let players = [dead];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.local_ai[1] = 1.0 - 1.0 / 360.0;
        n.vx = 1.0;
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        assert_eq!(n.despawn_timer, 0, "`active = false` → the despawn cull");
        assert_eq!(
            n.hp, 0,
            "`life = 0` (`:26115`); the timer-0 cull beats the death retain"
        );
        // Recovery: two living ticks off 1.0 → 1 − 2/30.
        let live = [cand(1200.0, 220.0 * 16.0)];
        let mut n2 = wall(1000.0, 220.0 * 16.0);
        n2.local_ai[0] = 2.0;
        n2.local_ai[1] = 1.0;
        n2.vx = 1.0;
        let mut h2 = Harness::new(1);
        h2.step(&mut n2, &w, &live);
        h2.step(&mut n2, &w, &live);
        assert!((n2.local_ai[1] - (1.0 - 2.0 / 30.0)).abs() < 1e-6);
        assert!(n2.hp > 0);
    }

    /// The dead-target facing pick (`:26076-26091`): the C# loop re-reads
    /// the SAME `Main.player[target]` slot 255 times, so the direction is
    /// the sign toward that slot — not the nearest active player — and an
    /// inactive target slot leaves `direction = 0` (`:26076`).
    #[test]
    fn the_dead_target_facing_uses_the_target_slot_only() {
        let w = underworld();
        // Slot 0 is the target (far LEFT); slot 1 is a NEARER dead player
        // on the right. The decompile faces slot 0; the old nearest-active
        // scan would have faced slot 1.
        let mut far_left = cand(400.0, 220.0 * 16.0);
        far_left.dead = true;
        let mut near_right = cand(1100.0, 220.0 * 16.0);
        near_right.dead = true;
        let players = [far_left, near_right];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        assert_eq!(n.target, 0, "no living player: target stays slot 0");
        assert_eq!(n.facing, -1, "the target slot is to the left");
        assert!(n.vx < 0.0, "the speed lock keeps the -1 side");
        // An INACTIVE target slot leaves direction 0 → the speed lock
        // re-faces +1 (the C# `velocity.X == 0` else arm).
        let mut off = cand(400.0, 220.0 * 16.0);
        off.dead = true;
        off.active = false;
        let off_players = [off];
        let mut n2 = wall(1000.0, 220.0 * 16.0);
        n2.local_ai[0] = 2.0;
        let mut h2 = Harness::new(1);
        h2.step(&mut n2, &w, &off_players);
        assert_eq!(n2.target, 0);
        assert_eq!(n2.facing, 1, "inactive target: direction 0 → faces +1");
        assert!((n2.vx - 1.5).abs() < 1e-5);
    }

    /// The rotation (`NPC.cs:26129-26154`): `(float)Math.Sqrt(num387 *
    /// num387 + num388 * num388)`, the scaled-delta `(float)Math.Atan2`
    /// narrowed to f32, then the f32 `+ 3.14f`; a dead-centre aim (equal
    /// half-x) zeroes it.
    #[test]
    fn the_rotation_aims_with_the_literal_314() {
        let w = underworld();
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.vx = 1.0;
        // Player right of the wall's integer half (1000+60=1060).
        let players = [cand(1200.0, 220.0 * 16.0 - 100.0)];
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        let (nw, nh) = n.size();
        let dx = 1200.0f32 + (20 / 2) as f32 - (n.x + nw * 0.5);
        let dy = (220.0f32 * 16.0 - 100.0) + (42 / 2) as f32 - (n.y + nh * 0.5);
        let d = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let want = ((0.0f32 - dy * d) as f64).atan2((0.0f32 - dx * d) as f64) as f32 + 3.14;
        assert_eq!(n.rotation, want);
        // Dead centre: player half-x == wall half-x → rotation 0.
        let mut n2 = wall(1000.0, 220.0 * 16.0);
        n2.local_ai[0] = 2.0;
        n2.vx = 1.0;
        let centred = [cand(1050.0, 220.0 * 16.0)]; // 1050+10 = 1060
        let mut h2 = Harness::new(1);
        h2.step(&mut n2, &w, &centred);
        assert_eq!(n2.rotation, 0.0);
    }

    /// `NPC.cs:26132`, `:26149` — the sqrt and Atan2 run in double and are
    /// narrowed to f32 (`rotation = (float)Math.Atan2(num388, num387) +
    /// 3.14f` for the facing-left arm).
    #[test]
    fn the_rotation_facing_left_uses_double_atan2() {
        let w = underworld();
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.vx = -1.0; // the speed lock picks facing = -1
        // Player left of the wall's integer half (1000+60 = 1060).
        let players = [cand(900.0, 220.0 * 16.0 - 100.0)];
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        assert_eq!(n.facing, -1);
        let (nw, nh) = n.size();
        let dx = 900.0f32 + (20 / 2) as f32 - (n.x + nw * 0.5);
        let dy = (220.0f32 * 16.0 - 100.0) + (42 / 2) as f32 - (n.y + nh * 0.5);
        let d = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let want = ((dy * d) as f64).atan2((dx * d) as f64) as f32 + 3.14;
        assert_eq!(n.rotation, want);
    }

    /// The expert respawn cadence (`:26155-26213`): at full hp
    /// num365 = 11² = 121 → (121*19+400)/20 = 134 → Next(93); the
    /// gate draw happens EVERY expert tick after the roar draw.
    #[test]
    fn the_expert_respawn_cadence_draws_every_tick() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.vx = 1.0;
        let mut h = Harness::new(1);
        let before = h.rng.clone();
        let mut ctx = Style27Context {
            wof_draw_top: &mut h.top,
            wof_draw_bottom: &mut h.bottom,
            wof_npc_index: &mut h.index,
            expert: true,
            get_good_world: false,
            not_client: true,
            leech_head_count: 0,
            demon_count: 0,
            hungry_ai0s: &[],
            players: &players,
            player_gross: GROSS,
            ticker: 0,
            rng: &mut h.rng,
            listener: None,
            npc_killed_10_playing: false,
            spawns: &mut h.spawns,
        };
        style27_step(&mut n, &w, &mut ctx);
        assert_ne!(h.rng, before);
        // Replay the draw order on the clone: tick 1's roar threshold
        // (localAI[3] = 1 < 600 + anything → no re-arm), then the
        // full-hp cadence Next(93); a cadence hit of 0 draws Next(1)
        // (0 live Hungries → maxValue 1, always <= 1) then exactly one
        // Next(10) (the first pick is always free with 0 taken slots).
        let mut probe = before.clone();
        let _roar = probe.next_max(1000);
        let cadence = probe.next_max(93);
        assert!((0..93).contains(&cadence));
        if cadence == 0 {
            let second = probe.next_max(1);
            assert!(second <= 1);
            let pick = probe.next_max(10);
            assert_eq!(h.spawns.len(), 1);
            assert_eq!(h.spawns[0].npc_type, 115);
            assert_eq!(h.spawns[0].ai0, pick as f32 * 0.1 - 0.05);
            // `:26209` — `NewNPC(..., (int)position.X, (int)num381, 115,
            // whoAmI, ...)`: the respawn Y is the pinned num381 and the
            // Start argument is the wall's own slot.
            assert_eq!(h.spawns[0].x, 1000);
            assert_eq!(h.spawns[0].y, (h.bottom + h.top) / 2 - 60, "the num381 pin");
            assert_eq!(h.spawns[0].start, 7, "Start = whoAmI");
        } else {
            assert!(h.spawns.is_empty());
        }
        assert_eq!(probe, h.rng, "the stream advanced in the cited order");
    }

    /// The respawn slot pick (`:26184-26210`): with 10 live Hungries
    /// the second draw never happens and no respawn spawns, even
    /// across many cadence hits.
    #[test]
    fn the_respawn_pick_respects_the_ten_cap() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let ten: Vec<f32> = (0..10).map(|i| i as f32 * 0.1 - 0.05).collect();
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.vx = 1.0;
        n.hp = 1; // cadence 30 → Next(21): ~19 gate hits over 400 ticks
        let mut h = Harness::new(1);
        for _ in 0..400 {
            let mut ctx = Style27Context {
                wof_draw_top: &mut h.top,
                wof_draw_bottom: &mut h.bottom,
                wof_npc_index: &mut h.index,
                expert: true,
                get_good_world: false,
                not_client: true,
                leech_head_count: 0,
                demon_count: 0,
                hungry_ai0s: &ten,
                players: &players,
                player_gross: GROSS,
                ticker: 0,
                rng: &mut h.rng,
                listener: None,
                npc_killed_10_playing: false,
                spawns: &mut h.spawns,
            };
            style27_step(&mut n, &w, &mut ctx);
        }
        assert!(
            h.spawns.iter().all(|s| s.npc_type != 115),
            "10 live Hungries must block every respawn"
        );
    }

    /// Stream-clone witness (WRITTEN NOT RUN in code-only mode): two
    /// identical inputs + cloned streams produce identical NPC state
    /// (including every write the arm makes: facing, sprite_dir, hp, vy,
    /// net_update, despawn_timer and the sound queue), identical band
    /// statics, an identical NON-EMPTY spawn list and the same stream.
    #[test]
    fn the_arm_is_deterministic_under_a_cloned_stream() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut a = wall(1000.0, 220.0 * 16.0);
        let mut b = a.clone();
        let mut ha = Harness::new(7);
        let mut hb = Harness {
            top: ha.top,
            bottom: ha.bottom,
            index: ha.index,
            rng: ha.rng.clone(),
            spawns: Vec::new(),
        };
        for _ in 0..300 {
            ha.step(&mut a, &w, &players);
            hb.step(&mut b, &w, &players);
        }
        assert_eq!(a.x, b.x);
        assert_eq!(a.y, b.y);
        assert_eq!(a.ai, b.ai);
        assert_eq!(a.local_ai, b.local_ai);
        assert_eq!(a.rotation, b.rotation);
        assert_eq!(a.facing, b.facing);
        assert_eq!(a.sprite_dir, b.sprite_dir);
        assert_eq!(a.hp, b.hp);
        assert_eq!(a.vy, b.vy);
        assert_eq!(a.net_update, b.net_update);
        assert_eq!(a.despawn_timer, b.despawn_timer);
        assert_eq!(a.wants_sound.len(), b.wants_sound.len());
        for (ra, rb) in a.wants_sound.iter().zip(b.wants_sound.iter()) {
            assert_eq!(ra.cue, rb.cue);
            assert_eq!(ra.x, rb.x);
            assert_eq!(ra.y, rb.y);
        }
        assert_eq!(ha.top, hb.top);
        assert_eq!(ha.bottom, hb.bottom);
        // The init MUST fire: a stub arm or one whose spawn writes were
        // dropped would otherwise pass every equality above.
        assert!(!ha.spawns.is_empty(), "the init emitted requests on tick 1");
        assert_eq!(ha.spawns, hb.spawns);
        assert_eq!(ha.rng, hb.rng);
    }

    /// S1-D-3 W-1d — the roar cue (`:25890`): when the cadence fires,
    /// the arm queues `PlaySound(4, (int)position.X, (int)position.Y,
    /// 10)` on `wants_sound` — the int killed overload, style 10. The
    /// two cadence draws AND the case-4 pitch draw
    /// (`LegacySoundPlayer.cs:693`) ride the stream at the call site, in
    /// the C# order: Next(1000) → Next(200) → Next(-10, 11). The cue
    /// carries the pre-rolled pitch (`NpcDeath10Pitched`).
    #[test]
    fn the_roar_queues_the_style_10_death_cue() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.local_ai[3] = 1599.0; // 1600 >= 600 + any Next(1000)
        n.vx = 1.0;
        let mut h = Harness::new(1);
        let before = h.rng.clone();
        // `:25890` reads the PRE-pin position: the arm re-pins
        // `position.Y = num381` later (`:26013-26023`).
        let sound_y = n.y;
        h.step(&mut n, &w, &players);
        assert_eq!(n.wants_sound.len(), 1, "the roar fired");
        let req = n.wants_sound[0];
        let pitch_roll = match req.cue {
            crate::npc::NpcSoundCue::NpcDeath10Pitched(p) => p,
            other => panic!("expected the pre-pitched style-10 cue, got {other:?}"),
        };
        assert_eq!(req.x, n.x);
        assert_eq!(req.y, sound_y, ":25890 reads the pre-pin Y; :26023 re-pins after");
        // The stream order: Next(1000), the re-arm Next(200), then the
        // case-4 pitch Next(-10, 11) (`LegacySoundPlayer.cs:693`).
        let mut probe = before.clone();
        let _threshold = probe.next_max(1000);
        let rearm = probe.next_max(200);
        assert_eq!(n.local_ai[3], -(rearm as f32));
        let pitch = probe.next_range(-10, 11);
        assert_eq!(pitch_roll, pitch, "the cue carries the case-4 roll");
        assert_eq!(probe, h.rng, "exactly the three cited draws");
        // A non-firing tick queues nothing.
        let mut n2 = wall(1000.0, 220.0 * 16.0);
        n2.local_ai[0] = 2.0;
        n2.vx = 1.0;
        let mut h2 = Harness::new(1);
        h2.step(&mut n2, &w, &players);
        assert!(n2.wants_sound.is_empty(), "localAI[3] = 1 < 600");
    }

    /// audit-02 A02-0012 — `:25890` `SoundEngine.PlaySound(4, (int)position.X,
    /// (int)position.Y, 10)`: the attenuation gate (`LegacySoundPlayer.cs:369-436`)
    /// and the style-10 playing guard (`:686-689`) run BEFORE the case-4
    /// pitch draw (`:693`). An inaudible wall (camera beyond 2500 px) or a
    /// live `SoundInstanceNpcKilled[10]` consumes NO pitch draw and queues no
    /// cue; the cadence draws (`Next(1000)` + `Next(200)`) still happen.
    #[test]
    fn a02_0012_the_roar_pitch_gate_and_style_10_guard() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        let near = crate::sound::Listener {
            camera_center: (1060.0, 3580.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        let far = crate::sound::Listener {
            camera_center: (5000.0, 3580.0),
            ..near
        };
        let run = |listener: Option<crate::sound::Listener>, playing: bool| {
            let mut n = wall(1000.0, 220.0 * 16.0);
            n.local_ai[0] = 2.0;
            n.local_ai[3] = 1599.0; // 1600 >= 600 + any Next(1000)
            n.vx = 1.0;
            let mut h = Harness::new(1);
            let before = h.rng.clone();
            let mut ctx = Style27Context {
                wof_draw_top: &mut h.top,
                wof_draw_bottom: &mut h.bottom,
                wof_npc_index: &mut h.index,
                expert: false,
                get_good_world: false,
                not_client: true,
                leech_head_count: 0,
                demon_count: 0,
                hungry_ai0s: &[],
                players: &players,
                player_gross: GROSS,
                ticker: 0,
                rng: &mut h.rng,
                listener,
                npc_killed_10_playing: playing,
                spawns: &mut h.spawns,
            };
            style27_step(&mut n, &w, &mut ctx);
            let mut probe = before;
            let _threshold = probe.next_max(1000);
            let rearm = probe.next_max(200);
            assert_eq!(n.local_ai[3], -(rearm as f32));
            (n.wants_sound, h.rng, probe)
        };
        // Refused by distance: the cadence draws only, no pitch, no cue.
        let (sounds_far, after_far, probe_far) = run(Some(far), false);
        assert!(sounds_far.is_empty(), "inaudible roar queues no cue");
        assert_eq!(after_far, probe_far, "inaudible roar draws no pitch");
        // Refused by the style-10 playing guard: the same two draws only.
        let (sounds_guard, after_guard, probe_guard) = run(Some(near), true);
        assert!(sounds_guard.is_empty(), "guarded roar queues no cue");
        assert_eq!(after_guard, probe_guard, "guarded roar draws no pitch");
        // Audible, slot idle: Next(-10, 11) pitch + the pre-pitched cue.
        let (sounds_ok, after_ok, mut probe_ok) = run(Some(near), false);
        let pitch = probe_ok.next_range(-10, 11);
        assert_eq!(after_ok, probe_ok, "audible roar draws exactly one pitch roll");
        assert_eq!(sounds_ok.len(), 1);
        assert_eq!(
            sounds_ok[0].cue,
            crate::npc::NpcSoundCue::NpcDeath10Pitched(pitch)
        );
        // Headless (`None`): unconditional roll, the solo-test convention.
        let (sounds_headless, _, _) = run(None, false);
        assert_eq!(sounds_headless.len(), 1, "headless caller rolls unconditionally");
    }

    /// S1-D-3 W-1d — the abandonment cry (`:26114`): the kill tick
    /// queues the same style-10 cue BEFORE the deactivation (the C#'s
    /// order) and returns. `:26115-26116` sets `life = 0; active = false`
    /// — the port writes both (`hp = 0` + the `despawn_timer = 0` cull),
    /// and the timer-0 retain drops the slot BEFORE the death sweep, so
    /// the wall still yields no loot / Hardmode / progression.
    #[test]
    fn the_abandonment_kill_queues_the_cue_before_dying() {
        let w = underworld();
        let mut dead = cand(1200.0, 220.0 * 16.0);
        dead.dead = true;
        let players = [dead];
        let mut n = wall(1000.0, 220.0 * 16.0);
        n.local_ai[0] = 2.0;
        n.local_ai[1] = 1.0 - 1.0 / 360.0;
        n.vx = 1.0;
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        assert_eq!(n.despawn_timer, 0, "`active = false` → the despawn cull");
        assert_eq!(
            n.hp, 0,
            "`life = 0; active = false` (`NPC.cs:26115-26116`); the cull precedes the death retain"
        );
        assert_eq!(n.wants_sound.len(), 1);
        assert!(matches!(
            n.wants_sound[0].cue,
            crate::npc::NpcSoundCue::NpcDeath10Pitched(_)
        ));
        assert_eq!(n.wants_sound[0].x, n.x);
        assert_eq!(n.wants_sound[0].y, n.y);
    }

    /// The liquid term counts in the BOTTOM walk too (`:25916`): two
    /// liquid rows (8 columns each = 16 >= 15) stop the walk exactly
    /// like two solid rows — the live arm's solids-only bottom walk
    /// would run to the world floor instead.
    #[test]
    fn the_bottom_walk_counts_liquid() {
        let mut w = underworld();
        // The wall at x=1000 spans columns 62..=70; the shelf covers
        // 60..70 → 8 liquid columns per row. The walk starts testing
        // at num376+8 = 231, so the shelf sits at rows 235/236.
        for x in 60..70 {
            for y in [235, 236] {
                if let Some(t) = w.tile_mut(x, y) {
                    t.liquid = 255;
                }
            }
        }
        let mut n = wall(1000.0, 220.0 * 16.0);
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut h = Harness::new(1);
        h.step(&mut n, &w, &players);
        // 8 counts at row 235, 8 more at 236 → 16 >= 15 → the walk
        // stops at 236, +4 → 240*16 = 3840 (inside the band clamp).
        assert_eq!(h.bottom, 3840);
        // The solid-shelf twin must produce the identical band.
        let mut w2 = underworld();
        for x in 60..70 {
            for y in [235, 236] {
                if let Some(t) = w2.tile_mut(x, y) {
                    t.flags |= FLAG_ACTIVE;
                    t.kind = 1; // stone — TILE_SOLID
                }
            }
        }
        let mut n2 = wall(1000.0, 220.0 * 16.0);
        let mut h2 = Harness::new(1);
        h2.step(&mut n2, &w2, &players);
        assert_eq!(h.bottom, h2.bottom, "liquid must count like solid");
        assert_eq!(h.top, h2.top);
    }

    /// `WorldGen.cs:70874-70892` — `WorldGen.SolidTile` returns FALSE out
    /// of world (`Main.tile[i, j]` throws `IndexOutOfRangeException` and
    /// the `catch` returns false); the port's `world.tile` `None` is always
    /// that exception path. The getGoodWorld demon walk
    /// (`NPC.cs:25834-25840`) therefore keeps descending an out-of-world
    /// column to `maxTilesY - 10`, steps back once and spawns the demon at
    /// `maxTilesY - 11`.
    ///
    /// `NPC.cs:25826-25832`: `if (target >= 0)` reads
    /// `Main.player[target].Center`; a fresh `Npc::new` (the `NewNPC`
    /// default `Target = 255`, `NPC.cs:81729`) therefore uses the 256-slot
    /// table's dummy `Main.player[255]` at (0,0), 20x42 → Center (10,21)
    /// → base column 0 / row 1, NOT the wall Centre. A real target reads
    /// `players[target]`.
    #[test]
    fn the_good_world_demon_spawn_accepts_an_out_of_world_column() {
        let w = underworld();
        assert!(!solid_tile(&w, -1, 5), "out-of-world column → catch false");
        assert!(!solid_tile(&w, w.width, 5));
        assert!(!solid_tile(&w, 5, w.height));
        assert!(!solid_tile(&w, 5, 5), "in-world empty tile is not solid");
        // A seed whose first draw (the Next(180) gate) is 0.
        let seed = (1..=10_000i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(180) == 0
            })
            .expect("a seed with Next(180) == 0");
        let mut rng = UnifiedRandom::new(seed);
        let mut probe = rng.clone();
        assert_eq!(probe.next_max(180), 0);
        // Fresh `Npc::new` → target 255; C# `if (target >= 0)` reads the
        // dummy `Main.player[255]` → base column 0, row 1 (NOT the wall
        // Centre at column 316).
        let mut n = wall(5000.0, 220.0 * 16.0);
        assert_eq!(n.target, 255);
        n.local_ai[0] = 2.0;
        let players = [cand(1200.0, 220.0 * 16.0)];
        let mut spawns = Vec::new();
        let mut top = -1;
        let mut bottom = -1;
        let mut index = -1;
        let mut ctx = Style27Context {
            wof_draw_top: &mut top,
            wof_draw_bottom: &mut bottom,
            wof_npc_index: &mut index,
            expert: false,
            get_good_world: true,
            not_client: true,
            leech_head_count: 0,
            demon_count: 0,
            hungry_ai0s: &[],
            players: &players,
            player_gross: GROSS,
            ticker: 0,
            rng: &mut rng,
            listener: None,
            npc_killed_10_playing: false,
            spawns: &mut spawns,
        };
        style27_step(&mut n, &w, &mut ctx);
        let col = probe.next_range(-50, 51);
        let _row_jitter = probe.next_range(-50, 51);
        assert!((-50..=50).contains(&col), "base column 0 + jitter");
        assert_eq!(spawns.len(), 1, "first attempt succeeds for the column");
        assert_eq!(spawns[0].npc_type, 24);
        assert_eq!(spawns[0].x, col * 16 + 8);
        assert_eq!(spawns[0].y, (w.height - 11) * 16, "maxTilesY - 10 - 1 row");
        assert_eq!(spawns[0].start, 0);
        assert_eq!(spawns[0].ai0, 0.0);
        assert_eq!(spawns[0].vx, None);

        // Real target 0: the same branch reads `players[0].Center`.
        // Player at Centre (5000, 220*16) → base column 312, row 220; the
        // ±50 jitter stays ≥ 262, all beyond the 200-column world, so the
        // out-of-world column walk runs to `maxTilesY - 11`.
        // A fresh stream from the same seed (the first step consumed
        // gate + 2 jitters + the roar Next(1000), so the continued stream's
        // next Next(180) is not 0): its first draw is the gate again.
        let mut rng0 = UnifiedRandom::new(seed);
        let mut probe0 = rng0.clone();
        assert_eq!(probe0.next_max(180), 0);
        let mut n0 = wall(5000.0, 220.0 * 16.0);
        n0.target = 0;
        n0.local_ai[0] = 2.0;
        let far = [cand(5000.0 - 10.0, 220.0 * 16.0 - 21.0)];
        let mut spawns0 = Vec::new();
        let mut top0 = -1;
        let mut bottom0 = -1;
        let mut index0 = -1;
        let mut ctx0 = Style27Context {
            wof_draw_top: &mut top0,
            wof_draw_bottom: &mut bottom0,
            wof_npc_index: &mut index0,
            expert: false,
            get_good_world: true,
            not_client: true,
            leech_head_count: 0,
            demon_count: 0,
            hungry_ai0s: &[],
            players: &far,
            player_gross: GROSS,
            ticker: 0,
            rng: &mut rng0,
            listener: None,
            npc_killed_10_playing: false,
            spawns: &mut spawns0,
        };
        style27_step(&mut n0, &w, &mut ctx0);
        let col0 = ((far[0].x + far[0].width as f32 / 2.0) / 16.0) as i32
            + probe0.next_range(-50, 51);
        let _row_jitter0 = probe0.next_range(-50, 51);
        assert!(col0 >= w.width, "the player column is outside the world");
        assert_eq!(spawns0.len(), 1);
        assert_eq!(spawns0[0].npc_type, 24);
        assert_eq!(spawns0[0].x, col0 * 16 + 8);
        assert_eq!(spawns0[0].y, (w.height - 11) * 16);
    }

    /// audit-02 A02-0059 — `NPC.NewNPC`'s For-the-Worthy roll
    /// (`NPC.cs:81731`: `if (Main.getGoodWorld && Main.rand.Next(3) != 0)`)
    /// is drawn at each spawn REQUEST site inside the arm, on the caller's
    /// `UpdateNPCs` stream (`Main.rand` inside `UpdateNPC`,
    /// `Main.cs:18047-18049`), not batched after the NPC pass: the `:25882`
    /// leech's `Next(3)` lands BEFORE the same-tick `:25887` roar `Next(1000)`
    /// and the 13 init `NewNPC`s (`:26218-26224`) draw `Next(3)` each at the
    /// tail of their own tick. Classic worlds draw no `Next(3)` at all.
    #[test]
    fn a02_0059_ftw_new_npc_draw_rides_the_spawn_request_site() {
        let w = underworld();
        let players = [cand(1200.0, 220.0 * 16.0)];
        // `leech = true`: tongue phase ready (`ai[2] = 1`, `ai[1] = 61 > 60`),
        // no init (`localAI[0] = 2`). `leech = false`: the one-shot init tick.
        let run = |get_good_world: bool, leech: bool| {
            let mut n = wall(1000.0, 220.0 * 16.0);
            n.local_ai[0] = if leech { 2.0 } else { 1.0 };
            n.vx = 1.0;
            if leech {
                n.ai[2] = 1.0;
                n.ai[1] = 61.0;
            }
            let mut h = Harness::new(7);
            if !leech {
                h.top = 3360;
                h.bottom = 4480;
            }
            let mut before = h.rng.clone();
            let mut ctx = Style27Context {
                wof_draw_top: &mut h.top,
                wof_draw_bottom: &mut h.bottom,
                wof_npc_index: &mut h.index,
                expert: false,
                get_good_world,
                not_client: true,
                leech_head_count: 0,
                // `< 4` false: only the `:25818` Next(180) gate draws.
                demon_count: 4,
                hungry_ai0s: &[],
                players: &players,
                player_gross: GROSS,
                ticker: 0,
                rng: &mut h.rng,
                listener: None,
                npc_killed_10_playing: false,
                spawns: &mut h.spawns,
            };
            style27_step(&mut n, &w, &mut ctx);
            if get_good_world {
                let _ = before.next_max(180);
            }
            if leech {
                if get_good_world {
                    let _ = before.next_max(3);
                }
                let _ = before.next_max(1000);
            } else {
                let _ = before.next_max(1000);
                // 2 eyes (`:26218`/`:26220`) + 11 Hungries (`:26221-26225`).
                for _ in 0..13 {
                    let _ = before.next_max(3);
                }
            }
            (h.spawns, h.rng, before)
        };

        // FTW leech tick: Next(180) gate -> leech NewNPC Next(3) -> roar Next(1000).
        let (spawns, after, probe) = run(true, true);
        assert_eq!(spawns.len(), 1);
        assert_eq!(spawns[0].npc_type, 117);
        assert_eq!(
            after, probe,
            "the leech's Next(3) precedes the same-tick roar Next(1000)"
        );

        // Classic: no Next(180) (short-circuited) and no Next(3) — only Next(1000).
        let (spawns_c, after_c, probe_c) = run(false, true);
        assert_eq!(spawns_c.len(), 1);
        assert_eq!(after_c, probe_c, "classic draws only the roar roll");

        // FTW init tick: Next(180), roar Next(1000), then 13 Next(3) at the
        // request sites (not batched after the pass).
        let (spawns_i, after_i, probe_i) = run(true, false);
        assert_eq!(spawns_i.len(), 13);
        assert_eq!(spawns_i[0].npc_type, 114);
        assert_eq!(spawns_i[1].npc_type, 114);
        assert!(spawns_i[2..].iter().all(|s| s.npc_type == 115));
        assert_eq!(
            after_i, probe_i,
            "2 eyes + 11 Hungries pay 13 NewNPC Next(3) rolls on the UpdateNPCs stream"
        );
    }

    /// C0820 — `NPC.cs:26114` + `LegacySoundPlayer.cs:686-693`: the
    /// abandonment cry runs the attenuation gate and the style-10 playing
    /// guard BEFORE the `Next(-10, 11)` pitch draw, and the cue carries
    /// the pre-rolled pitch (`NpcDeath10Pitched`).
    #[test]
    fn a5_c0820_abandonment_cry_pitch_gate_and_guard() {
        let w = underworld();
        let mut dead = cand(1200.0, 220.0 * 16.0);
        dead.dead = true;
        let players = [dead];
        let near = crate::sound::Listener {
            camera_center: (1060.0, 3580.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        let far = crate::sound::Listener {
            camera_center: (5000.0, 3580.0),
            ..near
        };
        let run = |listener: Option<crate::sound::Listener>, playing: bool| {
            let mut n = wall(1000.0, 220.0 * 16.0);
            n.local_ai[0] = 2.0;
            n.local_ai[1] = 1.0 - 1.0 / 360.0;
            n.vx = 1.0;
            let mut h = Harness::new(1);
            let before = h.rng.clone();
            let mut ctx = Style27Context {
                wof_draw_top: &mut h.top,
                wof_draw_bottom: &mut h.bottom,
                wof_npc_index: &mut h.index,
                expert: false,
                get_good_world: false,
                not_client: true,
                leech_head_count: 0,
                demon_count: 0,
                hungry_ai0s: &[],
                players: &players,
                player_gross: GROSS,
                ticker: 0,
                rng: &mut h.rng,
                listener,
                npc_killed_10_playing: playing,
                spawns: &mut h.spawns,
            };
            style27_step(&mut n, &w, &mut ctx);
            // The always-drawn roar threshold (`:25887`) is the only
            // prior draw on this classic tick.
            let mut probe = before;
            let _threshold = probe.next_max(1000);
            (n, h.rng, probe)
        };
        // Refused by distance: no pitch draw, no cue; the kill still runs.
        let (n_far, rng_far, probe_far) = run(Some(far), false);
        assert_eq!(n_far.despawn_timer, 0, "the abandonment kill still runs");
        assert!(n_far.wants_sound.is_empty(), "inaudible cry queues no cue");
        assert_eq!(rng_far, probe_far, "inaudible cry draws no pitch");
        // Refused by the style-10 playing guard.
        let (n_guard, rng_guard, probe_guard) = run(Some(near), true);
        assert!(n_guard.wants_sound.is_empty(), "guarded cry queues no cue");
        assert_eq!(rng_guard, probe_guard, "guarded cry draws no pitch");
        // Audible, slot idle: one pitch draw and the pre-pitched cue.
        let (n_ok, rng_ok, mut probe_ok) = run(Some(near), false);
        let pitch = probe_ok.next_range(-10, 11);
        assert_eq!(rng_ok, probe_ok, "audible cry draws exactly one pitch roll");
        assert_eq!(n_ok.wants_sound.len(), 1);
        assert_eq!(
            n_ok.wants_sound[0].cue,
            crate::npc::NpcSoundCue::NpcDeath10Pitched(pitch)
        );
        // Headless (`None`): unconditional roll.
        let (n_headless, rng_h, mut probe_h) = run(None, false);
        let pitch_h = probe_h.next_range(-10, 11);
        assert_eq!(rng_h, probe_h);
        assert_eq!(n_headless.wants_sound.len(), 1);
        assert_eq!(
            n_headless.wants_sound[0].cue,
            crate::npc::NpcSoundCue::NpcDeath10Pitched(pitch_h)
        );
    }

    /// C0821 — `TargetClosest_WOF` (`NPC.cs:78621-78635`) filters inline
    /// over the fixed player array without a per-tick heap allocation, and
    /// the gross gate still keeps the slot indices.
    #[test]
    fn a5_c0821_wof_filter_is_inline_no_alloc() {
        let w = underworld();
        let mut n = wall(1000.0, 220.0 * 16.0);
        let near = cand(1100.0, 220.0 * 16.0);
        let far = cand(1500.0, 220.0 * 16.0);
        target_closest_wof(&mut n, &w, &[near, far], &[false, true], 3);
        assert_eq!(n.target, 1, "the non-gross nearer slot is skipped");
        target_closest_wof(&mut n, &w, &[near, far], &[true, true], 4);
        assert_eq!(n.target, 0, "the nearer gross slot wins");
        assert_eq!(n.target_set_frame, 4);
        let src = include_str!("npc_ai_style27.rs").replace("\r\n", "\n");
        let start = src.find("fn target_closest_wof(").unwrap();
        let end = src[start..].find("\n}\n").unwrap();
        let body = &src[start..start + end];
        assert!(
            !body.contains("Vec<") && !body.contains(".collect()"),
            "TargetClosest_WOF must not allocate a Vec per tick"
        );
    }
}
