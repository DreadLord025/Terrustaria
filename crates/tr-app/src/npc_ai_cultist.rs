//! The Lunatic Cultist's machine — `NPC.AI_084_LunaticCultist`
//! (`NPC.cs:65224-66210`, the 1.4.6.2 decompile; EVERY inline `:NNNNN`
//! anchor below now resolves in that file — the 1.4.5.8 numbering they
//! were originally written against was +810 off at the head, +815 in
//! state 4 and +817 from the state-5 ritual on), aiStyle 84,
//! `NPCID.CultistBoss` (439) + `NPCID.CultistBossClone` (440) — the
//! census B-3 MAJOR GAP (the old
//! `npc.rs::update_lunatic_cultist` was a 35-line spawn-in stub vs the
//! 976-line C# machine). S1-D-3 cultist, **W4-c1 WIRED**: the aiStyle-84
//! axis arm (`npc.rs::ai_084_cultist`) runs `cultist_ai_step` for the
//! 439 boss over an EMPTY clone view (the 440 clone-spawn drain is still
//! cross-file — the solo path); the old stub is retired.
//!
//! Identity census (`ID/NPCID.cs`): `CultistBoss = 439` (:11947),
//! `CultistBossClone = 440` (:11949), `CultistTablet = 437` (:11943) /
//! `CultistDevote = 438` (:11945) are the dungeon entrance NPCs (NOT
//! this machine), `CultistArcherBlue/White = 379/380` (:11829/:11831)
//! ride aiStyle 3, `TaxCollector = 441` (:12085) is style 7 — the
//! task's "clones/archers" guess is corrected: the style-84 family is
//! exactly {439, 440}. The dragon parts `CultistDragonHead..Tail =
//! 454-459` (:11975-11985), `AncientCultistSquidhead = 521` (:12113),
//! `AncientLight = 522` (:12115), `AncientDoom = 523` (:12117) are the
//! machine's summons. Projectiles (`ID/ProjectileID.cs`):
//! `CultistBossIceMist = 464` (:1380), `CultistBossLightningOrb = 465`
//! (:1382), `LightningOrbArc = 466` (:1384), `CultistBossFireBall =
//! 467` (:1386), `FireBallClone = 468` (:1388), `CultistRitual = 490`
//! (:1432).
//!
//! SetDefaults: 439 (`NPC.cs:14252-14269`) 24x50, aiStyle 84, damage
//! 50, defense 42, lifeMax 32000, kb 0, noTileCollide + noGravity,
//! npcSlots 10, value 100000f, boss, netAlways. 440
//! (`NPC.cs:14270-14286`) 24x50, aiStyle 84, damage 0, defense 35,
//! lifeMax 10000, npcSlots 0, chaseable false, netAlways.
//!
//! The machine (one `ai[0]` state, `ai[1]` timer, `ai[3]` attack-cycle
//! counter on the boss / owner-slot on a clone, `ai[2]` the ritual
//! projectile key):
//! * head (`:65226-65362`): the 1/1000 idle-sound gate (RNG!), the
//!   difficulty tunables, the half-hp defense fold, the clone mirror /
//!   orphan despawn / clone `justHit` pop, the boss's ritual-window
//!   `justHit` clone purge;
//! * target gate + despawn (`:65363-65395`) — NO early return: the
//!   despawn arm falls through into the state chain (draw-before-
//!   early-return trap class, f1701eb0);
//! * first-tick latch (`:65396-65408`) + the -1 spawn-in
//!   (`:65409-65447`, 420 ticks: 0-120 hover, 120-300 idle, 300-360
//!   rise at -UnitY, 360-420 the 0.95 damp);
//! * state 0 idle/selector (`:65448-65650`): the 40-tick cadence, the
//!   12-step (classic) / 14-step (expert) attack table, the teleport
//!   ring (num13 == 0), the expert Ancient-Doom roll;
//! * state 1 teleport glide (`:65651-65668`): the odd-tick position
//!   back-step;
//! * state 2 ice mist (`:65669-65739`): one 464 per `num` ticks at
//!   4-speed, the clones' 468 fireballs;
//! * state 3 fireball volley (`:65740-65819`): `num3` 467s per `num2`
//!   ticks, the clones join on shot #2;
//! * state 4 lightning orb (`:65820-65879`): at tick 20 the clones'
//!   one-468 burst, then the single 465 at `Center - (0, 100)`;
//! * state 5 ritual teleport (`:65880-66035`): the fade-out, the
//!   clone-ring summon at tick 30 (the 6-clone cap, the antipodal
//!   slot pick with INTEGER halves), the 490 ritual projectile, the
//!   orientation tracking, the fade-in;
//! * state 6 post-purge pause (`:66036-66048`, 120 ticks);
//! * state 7 ancient light (`:66049-66130`): the clones' 5-fan 468 on
//!   shot #2, the boss's 5-spoke 522 spawn (one `NextFloat()` each);
//! * state 8 ancient doom (`:66131-66203`): the 523 tile scan, whose
//!   body is ported here and runs when the caller supplies a
//!   [`CultistTileProbe`] (`npc.rs`'s `CultistWorldProbe` does);
//! * tail (`:66204-66209`): the clone's `ai[3]` restore,
//!   `dontTakeDamage = flag3`, `chaseable = !flag4`.
//!
//! WIRED (a04-s011-1) / remaining seam (a04-s013-2, documented):
//! * state 8 ancient doom's 523 spawn loop (`:66156-66192`): the
//!   `min(count+1, 3)` spawns, each up to 100 attempts of
//!   `Next(px-20, px+21)` / `Next(py-20, py+21)` tile pairs
//!   (`:66174-66175`) with the 7-tile player / 3-tile self exclusion
//!   boxes, the `!nactive()` probe and the 2-tile
//!   `Collision.SolidTiles` box, the >2000-px zero-draw gate
//!   (`:66167-66170`). The body is ported in the state-8 arm and gated
//!   on [`CultistExtra::tile_probe`]; the caller (`npc.rs::ai_084_cultist`)
//!   now supplies it from the `&World` already in scope
//!   (`CultistWorldProbe`), so the live boss runs the scan. The spawn's
//!   `NewNPC(..., 523, 0, whoAmI)` (`:66185`) puts `whoAmI` in **ai0**
//!   (the 5th arg is `Start`), the aiStyle-101 anchor slot
//!   (`NPC.cs:40515-40530`), with ai1 = 0.
//! * the remaining CROSS-FILE half is the case-29 audio gate for the
//!   three pitch draws (the head gate, the `:65399` latch and the
//!   `:65428` damp below): [`CultistExtra::sound_plays`] exists and the
//!   wiring passes the fold-open `true`, because the adapter sees no
//!   `Audio`/camera and the per-style `Playing` half of the C# gate is
//!   private (`Audio::zombie_playing`); finishing it needs the public
//!   draw-free reachability accessor (`Audio::critter_moan_reachable`,
//!   `audio.rs:2171`, per style 88..91 / 89 / 105) plus a stamped carrier
//!   on `Npc` from `world_sim` and the `npc.rs::ai_084_cultist` wiring
//!   (F102 c1058: BLOCKED cross-file, no `CultistExtra` field can be added
//!   here without breaking that caller's struct literal);
//! * the dragon spawn at death is NOT in AI_084: the 490 ritual
//!   projectile's aiStyle-89 arm spawns it (`Projectile.cs:32869-
//!   32879` — at `ai[0] == 300`, 454 if no dragon alive else 521;
//!   self-Kill at 320, `:32880-32884`); the moon-event trigger is
//!   `NPCLoot`'s `DoDeathEvents` case 439 (`NPC.cs:80351-80352`:
//!   `downedAncientCultist` + `WorldGen.TriggerLunarApocalypse()`),
//!   the boss-bag loot is `:79946-79949` (item 499) — all wiring-round
//!   obligations, cited here so the census gap is fully mapped.
//! When `ai[0]` holds state 8 the step runs the timer/exit and the 523
//! scan when a probe is supplied; without one it reports the skip on
//! `CultistOut::deferred_state` (the 523 scan is the only skipped part).
//! States 4 and 7 are fully landed. The selector's C#
//! hand-off (`:65619-65649`) therefore enters all three states.
//!
//! **RNG by construction** — every `Main.rand` draw in the ported
//! scope, in stream order (the port consumes the sound-gate draws
//! even though the sounds themselves are skipped):
//! 1. `:65226` `Next(1000)` — ONLY when `ai[0] != -1` (the `&&`
//!    short-circuit); on a zero roll `:65228` `Next(88, 92)` (the
//!    sound-style pick) then the case-29 pitch `Next(-10, 11)`
//!    (`LegacySoundPlayer.cs:1041-1048`) — the style pick is a
//!    DISCARDED draw here, the sounds are skipped but the stream must
//!    advance;
//! 1b. `:65399` and `:65428` — one case-29 pitch `Next(-10, 11)` each
//!    (the first-tick latch and the one-shot intro hand-off, the latter
//!    gated on `localAI[2] != 13`); all three sound draws are gated on
//!    [`CultistExtra::sound_plays`] (fold-open `true` by default);
//! 2. `:65571` `Next(maxValue)` — ONLY when `expertMode & flag`
//!    (half hp); drawn BEFORE the `num13 != 0 && num13 != 4 &&
//!    num13 != 5 && CountNPCS(523) < 10` tests, so it is consumed
//!    even when those reject the roll (discarded draw);
//!    maxValue = 6, 4 below `lifeMax / 3`, 3 below `lifeMax / 4`
//!    (INTEGER thirds/quarters, `:65562-65570`);
//! 3. per clone 468 fireball (`:65707`, `:65778`): `NextDouble()`
//!    (the `6f + (float)d * 4f` speed) THEN `RotatedByRandom`'s TWO
//!    `NextDouble()`s (`Utils.cs:1777-1780`, left operand first) —
//!    3 draws per clone, clones in ascending slot order, BEFORE the
//!    boss's own shot;
//! 4. the boss's 467 fireball (`:65800`): the same 3-draw shape;
//!    the boss's 464 ice mist (`:65723-65724`) draws NOTHING (fixed
//!    4-speed, no rotation);
//! 5. state 4's tick-20 burst (`:65854`): the clone 468s (3 draws
//!    each, above) then the single 465 orb (`:65867`, NO draws);
//! 6. state 7's shot #2 (`:66079`/`:66114`): the clones' 5-fan
//!    468s (3 draws x 5 per clone, `RotatedByRandom(PI*2/5)`), then
//!    the boss's 5 spokes, each with one `NextFloat()` (`:66114`) for
//!    the 522's ai1 phase and NO draw for the spoke vector;
//! 7. state 8's 523 scan (`:66174-66175`): one `Next(px-20, px+21)` /
//!    `Next(py-20, py+21)` pair per attempt inside the
//!    `while (!flag6 && num57 < 100)` loop — consumed only when
//!    [`CultistExtra::tile_probe`] is `Some` (the >2000-px gate still
//!    skips every draw).
//! The cosmetic HitEffect dust/gore (`:84127-84178`: the death burst's
//! `Next(1, 4)` gore count + `Next(11, 14)` per gore) are NOT
//! consumed — a documented skip, the wiring round owns it.
//!
//! Documented deviations (also in `docs/ANALYSIS.md`, S1-D-3 cultist):
//! * sounds (`SoundEngine.PlaySound` 29 at `:65228`/`:65399`/
//!   `:65428`) skipped — but their RNG draws are consumed (above), and
//!   [`CultistExtra::sound_plays`] now carries the C# reachability gate
//!   (volume / attenuation / already-playing) so a wiring that knows
//!   the audio state can suppress the fold-open draw;
//! * a04-s012-3: `env.ritual_center` is the CALLER's input — the solo
//!   wiring (`npc.rs::ai_084_cultist`) still passes `None` because the 490
//!   `CultistRitual` projectile has no port kind, so the state-5
//!   `ritual_orientation` pose ladder (`:65951-65977`) and the
//!   ritual-window purge's `fx.ritual_cancel` (`:65357-65361`) are
//!   UNREACHABLE in the current wiring (the step itself is complete and
//!   both arms are pinned by tests that set the `Some` input directly).
//!   Resolving it needs `npc.rs` (read the boss's `ai[2]` 490 key) — the
//!   490 projectile port is the prerequisite; not a change this file can
//!   make;
//! * `TargetClosest(faceTarget: false)` (`:65368`, `:65452`) rides
//!   the S1-D-3p helper when wired; here the calls are counted on
//!   `CultistOut::target_closest_calls` in C# order and the caller's
//!   target/env ride unchanged (the fishron precedent);
//! * `Main.netMode` rides [`CultistEnv::net_mode`] (0/1/2): every C#
//!   `Main.netMode != 1` gate is honoured — the first-tick latch's
//!   `ai[0] = -1` / `netUpdate` (`:65403`), the state-2 ice-mist spawns
//!   (`:65679`/`:65698`/`:65715`), state-3 clone fan + 467 (`:65760`/
//!   `:65771`/`:65794`), state-4 burst (`:65830`/`:65849`), state-5 ring
//!   summon (`:65896`), state-7 clone fan + 522 spokes (`:66078`/`:66100`)
//!   and state-8 523 scan (`:66154`) are skipped on a client; the loud
//!   `NetMessage.SendData` calls stay skipped (no MP send seam) (A02-0052);
//! * `HitEffect()` + `active = false` ride the despawn/kill flags
//!   (the port's death convention `life = 0`); the dust/gore inside
//!   HitEffect is the cosmetic skip;
//! * the dead-store `Vector2` constructions inside the `HasNaNs`
//!   guards (`:65672-65675`, `:65741-65744`) and the throwaway
//!   `new List<int>().Add(whoAmI)` (`:65381`) are annotated, not
//!   ported (pure, no RNG, result unused in the C#);
//! * projectile/NPC spawns are REQUESTS (`CultistEffects`) — the
//!   464/465/467/468 projectiles and the 440/522/523 clones+summons
//!   are drained by the caller's spawn seams; the 490 ritual key
//!   write-back (`this.ai[2] = key`, `:65950`) is the wiring's job (the
//!   request carries the spawn, the caller stores the returned key);
//!   `NPC.NewNPC` places the 440 at `Bottom = (X, Y)`
//!   (`NPC.cs:81749`) — the request's Y is already
//!   `(int)center6.Y + height / 2` (INTEGER half, `:65936`). The 522
//!   request carries the post-spawn `velocity`/`ai1..ai3` writes
//!   (`:66115-66117`). `NPC.NewNPC`'s own `getGoodWorld` `Next(3)`
//!   roll (`NPC.cs:81731-81741`) is paid per drained spawn by the
//!   `wants_npc_spawn` drain (`world_sim/npcs.rs`, `ftw_new_npc_draws`)
//!   in the step's push order — this covers the 522/523 requests (the 440
//!   clone spawns are appended at the boss's slot turn by
//!   `world_sim/npcs.rs`, which pays the same `Next(3)` per spawn —
//!   Audit-4 c9835/c9859).

// a04-s012-7: NO module-wide `#![allow(dead_code)]` — the step's seam
// structs are `pub` (reachable, so no lint fires) and the only remaining
// item-level allows below are the SetDefaults constants that the pure step
// does not read (the caller seeds `life`/`damage`). A NEW unread private
// item is therefore flagged.

use crate::npc_ai_style37::rotated_by;
use tr_core::unified_random::UnifiedRandom;

/// `NPC.SetDefaults` type 439 (`NPC.cs:14252-14269`).
pub const CULTIST_WIDTH: i32 = 24;
pub const CULTIST_HEIGHT: i32 = 50;
/// The SetDefaults damage — read by the kind table, not by this machine.
#[allow(dead_code)]
pub const CULTIST_DEF_DAMAGE: i32 = 50;
pub const CULTIST_DEF_DEFENSE: i32 = 42;
/// Only the test constructors start at full HP (the caller seeds `life`
/// from the live NPC), so the constant is not read in a production build.
#[allow(dead_code)]
pub const CULTIST_LIFE_MAX: i32 = 32000;

/// `NPC.SetDefaults` type 440 (`NPC.cs:14270-14286`) — same box,
/// damage 0, defense 35, lifeMax 10000, chaseable false.
#[allow(dead_code)]
pub const CLONE_DEF_DEFENSE: i32 = 35;
#[allow(dead_code)]
pub const CLONE_LIFE_MAX: i32 = 10000;

/// The machine's live state — the fields `AI_084` reads/writes on the
/// NPC. One fixed step per call. `npc_type` is 439 (boss) or 440
/// (clone) — the C#'s `flag2` (`:65274`).
#[derive(Clone, Copy, Debug)]
pub struct CultistState {
    /// `this.type` — 439 or 440 (`flag2 = this.type == 439`).
    pub npc_type: i32,
    /// `base.whoAmI` — the clone-owner comparisons (`:65325` etc.).
    pub who_am_i: i32,
    /// `this.ai[0]` — the state (-1 spawn-in, 0 idle, 1 glide,
    /// 2 ice, 3 fire, 4 orb*, 5 ritual, 6 pause, 7 light*, 8 doom*).
    pub ai0: f32,
    /// `this.ai[1]` — the state timer.
    pub ai1: f32,
    /// `this.ai[2]` — the 490 ritual projectile key (boss only). The pure
    /// step neither writes nor reads it: `:65950` stores the key the
    /// caller got back from the 490 spawn, and every read is
    /// `TryGetActive(490)` on the owner's key (`:65357`, `:65958`,
    /// `:65997`) — the caller's `ritual_center` resolution
    /// (a04-s011-9 / a04-s012-3).
    #[allow(dead_code)] // written by the caller once the 490 kind lands
    pub ai2: f32,
    /// `this.ai[3]` — the attack-cycle counter (boss) / the owner
    /// slot (clone).
    pub ai3: f32,
    /// `this.localAI[0]` — the first-tick latch (`:65397`).
    pub local_ai0: f32,
    /// `this.localAI[1]` — the ritual generation counter (`:65898`).
    pub local_ai1: f32,
    /// `this.localAI[2]` — the FindFrame pose selector
    /// (`NPC.cs:72017-72020`).
    pub local_ai2: f32,
    /// `base.position` (top-left); `Center` derives with FLOAT halves
    /// (`Entity.cs:50-58`).
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub direction: i32,
    pub sprite_direction: i32,
    pub rotation: f32,
    /// `this.alpha` (0 opaque .. 255 invisible) — an INT.
    pub alpha: i32,
    pub life: i32,
    pub life_max: i32,
    pub defense: i32,
    /// `this.defDefense` (the SetDefaults latch).
    pub def_defense: i32,
    /// `this.justHit` — the one-tick strike flag (the wiring maps it).
    pub just_hit: bool,
    /// `this.dontTakeDamage` — the tail write (`:65386`).
    pub dont_take_damage: bool,
    /// `this.chaseable` — the tail write (`:65387`).
    pub chaseable: bool,
}

impl CultistState {
    /// A freshly-spawned boss (the SetDefaults 439 row).
    pub fn boss(who_am_i: i32, x: f32, y: f32) -> Self {
        Self {
            npc_type: 439,
            who_am_i,
            ai0: 0.0,
            ai1: 0.0,
            ai2: 0.0,
            ai3: 0.0,
            local_ai0: 0.0,
            local_ai1: 0.0,
            local_ai2: 0.0,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            direction: 1,
            sprite_direction: 1,
            rotation: 0.0,
            alpha: 0,
            life: CULTIST_LIFE_MAX,
            life_max: CULTIST_LIFE_MAX,
            defense: CULTIST_DEF_DEFENSE,
            def_defense: CULTIST_DEF_DEFENSE,
            just_hit: false,
            dont_take_damage: false,
            chaseable: true,
        }
    }

    /// `base.Center` (`Entity.cs:54`) — FLOAT halves.
    pub fn center(&self) -> (f32, f32) {
        (
            self.x + CULTIST_WIDTH as f32 / 2.0,
            self.y + CULTIST_HEIGHT as f32 / 2.0,
        )
    }
}

/// One live 440 clone as the boss's slot scans see it
/// (`Main.npc[i].active && type == 440 && ai[3] == whoAmI`). The
/// caller supplies them in ASCENDING slot order (the C# scans
/// `0..Main.maxNPCs`); the step mutates them in place (the teleport
/// ring, the fireball facing) and marks kills `life = 0` +
/// `active = false` (the port's death convention).
#[derive(Clone, Copy, Debug)]
pub struct CultistClone {
    pub who_am_i: i32,
    /// `base.position` (top-left).
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ai0: f32,
    pub ai1: f32,
    /// `localAI[1]` — the ritual generation (`:65338`).
    pub local_ai1: f32,
    pub direction: i32,
    pub sprite_direction: i32,
    pub life: i32,
    /// `nPC2.netUpdate = true` from the teleport-ring arm (`:65615`): the
    /// sync is per-CLONE in the C#, not just the boss's. The caller drains
    /// it when the clone wiring lands (a04-s011-5).
    #[allow(dead_code)] // read by the caller-side clone wiring only
    pub net_update: bool,
    pub active: bool,
}

impl CultistClone {
    /// `nPC.Center` — the clone's FLOAT halves (same 24x50 box).
    pub fn center(&self) -> (f32, f32) {
        (
            self.x + CULTIST_WIDTH as f32 / 2.0,
            self.y + CULTIST_HEIGHT as f32 / 2.0,
        )
    }
}

/// The per-tick environment the arm reads from `Main`/the target.
#[derive(Clone, Copy, Debug)]
pub struct CultistEnv {
    /// `Main.expertMode` (`:65230`).
    pub expert: bool,
    /// `Main.getGoodWorld` (`:65238` etc.).
    pub get_good_world: bool,
    /// `this.difficulty` — the `GetAttackDamage_ForProjectiles` remap
    /// base (`NPC.cs:7086-7089`; Classic 1, Expert 2,
    /// `GameDifficultyLevel.cs`).
    pub difficulty: f32,
    /// `Main.netMode` (`:65403`, `:65679` ...): 0 single-player, 1 client,
    /// 2 server. A client skips the first-tick `ai[0] = -1` / `netUpdate`
    /// latch and every projectile / clone / 523 spawn block with its RNG.
    pub net_mode: i32,
    /// `this.target` (`:65366`).
    pub target: i32,
    /// `Main.player[this.target]` (`:65364-65372`).
    pub player_active: bool,
    pub player_dead: bool,
    pub player_cx: f32,
    pub player_cy: f32,
    /// `player.velocity` — the 20f aim lead (`:65699` etc.).
    pub player_vx: f32,
    pub player_vy: f32,
    /// The active 490 ritual projectile's Center, resolved by the
    /// caller from the OWNER's `ai[2]` key (`TryGetActive(490)`,
    /// `:65958`/`:65997` — the boss reads its own, a clone reads
    /// `Main.npc[(int)ai[3]].ai[2]`). `None` = no active ritual.
    pub ritual_center: Option<(f32, f32)>,
    /// The boss slot as a CLONE's mirror reads it (`:65283-65291`):
    /// `(active && type == 439, ai[0], ai[1])`. Ignored for the boss.
    pub boss_present: bool,
    pub boss_ai0: f32,
    pub boss_ai1: f32,
    /// `NPC.CountNPCS(523)` (`:65571`, `NPC.cs:89836`) — the Ancient
    /// Doom cap for the expert roll.
    pub ancient_doom_count: i32,
}

/// A projectile spawn request — `Projectile.NewProjectile`
/// (`:65708`/`:65724`/`:65779`/`:65801`/`:65860`/`:65866`).
/// `proj_type` is the vanilla id (464 ice mist / 465 lightning orb /
/// 467 fireball / 468 clone fireball); `ai0`/`ai1` are the trailing
/// spawn args (the 464 carries `0f, 1f`, `:65724`).
#[derive(Clone, Copy, Debug)]
pub struct CultistProjectile {
    pub proj_type: i32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub ai0: f32,
    pub ai1: f32,
}

/// A 440 clone spawn request (`NPC.NewNPC`, `:65936-65939`) — the
/// position is the C#'s `(int)center6.X, (int)center6.Y + height / 2`
/// (the Bottom convention, `NPC.cs:80770`; `height / 2` is INTEGER
/// division, 50 / 2 = 25).
#[derive(Clone, Copy, Debug)]
pub struct CultistCloneSpawn {
    pub x: i32,
    pub y: i32,
    /// `ai[3] = base.whoAmI` (`:65937`).
    pub owner: f32,
    /// `localAI[1] = this.localAI[1]` (`:65939`).
    pub local_ai1: f32,
}

/// A non-clone NPC spawn request (`NPC.NewNPC`, `:66115-66117` /
/// `:66185`): the 522 Ancient Light of state 7's 5-spoke fan and the
/// 523 Ancient Doom of state 8's tile scan (the latter only when the
/// caller supplies a [`CultistTileProbe`]).
#[derive(Clone, Copy, Debug)]
pub struct CultistNpcSpawn {
    /// 522 (`AncientLight`).
    pub npc_type: i32,
    /// `(int)vector13.X` / `(int)vector13.Y + 7` (`:66115`).
    pub x: i32,
    pub y: i32,
    /// The post-spawn `Main.npc[id].velocity = spinningpoint2` (`:66116`).
    pub vx: f32,
    pub vy: f32,
    /// The `NewNPC` ai args (`:66115`): `ai0: 0f`,
    /// `ai1: (NextFloat() - 0.5f) * 0.3f * (PI*2f) / 60f`,
    /// `ai2: spinningpoint2.X`, `ai3: spinningpoint2.Y`. The 523 scan's own spawn
    /// (`:66185`) writes `ai0 = whoAmI` (the 5th arg is `Start`, so the
    /// owner lands in ai0) with ai1..ai3 zero.
    pub ai0: f32,
    pub ai1: f32,
    pub ai2: f32,
    pub ai3: f32,
    /// `Main.npc[id].netUpdate = true` (`:66117`).
    pub net_update: bool,
}

/// The tile queries the state-8 523 scan needs (`:66176-66186`):
/// `Main.tile[x, y].nactive()` and `Collision.SolidTiles(...)`. The
/// caller builds it from the `&World` it already holds
/// (`npc.rs::ai_084_cultist`); with no probe the scan does not run
/// (the module doc's deferred arm).
pub trait CultistTileProbe {
    /// `Main.tile[x, y].nactive()` (`:66176`).
    fn tile_nactive(&self, x: i32, y: i32) -> bool;
    /// `Collision.SolidTiles(x0, x1, y0, y1)` (`:66179`).
    fn solid_tiles(&self, x0: i32, x1: i32, y0: i32, y1: i32) -> bool;
}

/// The scan/audio inputs the pure step cannot derive. A separate carrier
/// (not a `CultistEnv` field) keeps the caller's `CultistEnv` literal
/// compiling (E0063) and [`cultist_ai_step`]'s signature unchanged.
#[derive(Clone, Copy)]
pub struct CultistExtra<'a> {
    /// The case-29 `PlaySound` reachability gate: `Main.soundVolume`,
    /// `WorldGen.isGeneratingOrLoadingWorld`, `netMode == 2`, the 2500-px
    /// `SoundAttenuationDistance` and the per-style `Playing` instance
    /// (`LegacySoundPlayer.cs:369-398`, `:1041-1048`). `true` = the pitch
    /// draw is paid (the fold-open default).
    pub sound_plays: bool,
    /// The busy `SoundInstanceZombie` slots among the cultist styles as a
    /// 6-bit mask: bit 0..3 = styles 88..91 (`Next(88, 92)`), bit 4 = 105
    /// (`:65428`). The case-29 playing guard (`LegacySoundPlayer.cs:1041-1044`)
    /// returns before the pitch draw while its slot plays; the sim pre-pass
    /// stamps the live ``Audio::zombie_playing`` slots here (0 = all free).
    pub zombie_busy: u8,
    /// The state-8 523 tile view; `None` = the scan is skipped.
    pub tile_probe: Option<&'a dyn CultistTileProbe>,
}

impl Default for CultistExtra<'_> {
    fn default() -> Self {
        Self {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: None,
        }
    }
}

/// One case-29 cultist moan (`:65228`/`:65399`/`:65428`): the gate and the
/// `Next(-10, 11)` pitch draw already ran inline at the C# site
/// (`LegacySoundPlayer.cs:1041-1048`), so the caller plays it with this
/// pre-drawn pitch (no second draw).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CultistMoan {
    pub style: i32,
    pub pitch: i32,
    pub x: f32,
    pub y: f32,
}

/// The step's side-effect seam — everything the pure fn cannot do
/// itself. The wiring drains it after the step.
#[derive(Clone, Debug, Default)]
pub struct CultistEffects {
    /// The reachable case-29 moan plays, in C# site order; the caller emits
    /// each with its already-drawn pitch (`CultistMoan`).
    pub moans: Vec<CultistMoan>,
    /// In C# emission order (clones first, then the boss's shot).
    pub projectiles: Vec<CultistProjectile>,
    /// `NPC.NewNPC(..., 440, whoAmI)` (`:65936`): produced by the ritual
    /// ring, drained by the clone-wiring pass in `npc.rs` (a04-s012-2).
    #[allow(dead_code)] // the 440 port kind is the caller's prerequisite
    pub clone_spawns: Vec<CultistCloneSpawn>,
    /// The state-7 522 Ancient Lights (`:66115-66117`), in spawn
    /// order (after any clone 468s of the same shot).
    pub npc_spawns: Vec<CultistNpcSpawn>,
    /// The 490 ritual spawn (`:65949`, `ai1 = whoAmI`); the caller
    /// stores the returned projectile key into the boss's `ai[2]`
    /// (`:65950`).
    pub ritual_spawn: Option<(f32, f32)>,
    /// The 490's `ai1 = whoAmI` owner (`:65949`, the trailing
    /// `Projectile.NewProjectile(..., ai1: whoAmI)` arg the pair above
    /// drops): `Some(s.who_am_i)` whenever `ritual_spawn` fires, so the
    /// caller can pass it as the 490's `ai1` (a04-s011-9).
    #[allow(dead_code)] // drained with `ritual_spawn` once the 490 kind lands
    pub ritual_owner: Option<i32>,
    /// `proj.ai[1] = -1f` + `proj.netUpdate = true` on the
    /// ritual-window purge (`:65357-65361`), only when a live 490 was
    /// found — `env.ritual_center.is_some()` (B2).
    #[allow(dead_code)] // the caller has no live 490 handle to cancel yet
    pub ritual_cancel: bool,
    /// A clone's `justHit` pop sets the BOSS's `ai[0] = 6, ai[1] = 0`
    /// (`:65296-65306`).
    #[allow(dead_code)] // the caller-side owner rewrite (a04-s012-6)
    pub boss_interrupt: bool,
    /// The BOSS's `obj.netUpdate = true` from the same clone pop
    /// (`:65306`) — it belongs to the boss slot, not the stepping
    /// clone (B3); the clone itself gets no netUpdate in C#.
    #[allow(dead_code)] // same consumer as `boss_interrupt`
    pub boss_net_update: bool,
    /// The owner slot the pop's `Main.npc[(int)this.ai[3]]` writes target
    /// (`:65303-65306`) — i.e. the stepping clone's `ai[3]`. `None` unless a
    /// clone pop fired; the caller routes `boss_interrupt` /
    /// `boss_net_update` through it (a04-s012-6).
    #[allow(dead_code)] // read by the caller-side clone wiring only
    pub boss_slot: Option<i32>,
    /// `whoAmI`s of the clones this step killed (the purge/despawn
    /// arms) — the caller runs their HitEffect/deactivate.
    #[allow(dead_code)] // the caller-side clone wiring drains it
    pub killed_clones: Vec<i32>,
}

/// The step's read-only outputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct CultistOut {
    /// `TargetClosest(faceTarget: false)` calls in C# order
    /// (`:65368` then `:65452`) — 0, 1 or 2; the wiring replays them
    /// through `npc_target::target_closest`.
    pub target_closest_calls: u32,
    /// The despawn arm fired (`:65374-65376` / the clone orphan
    /// `:65285-65287` / the clone pop `:65296-65298`): `life = 0`,
    /// HitEffect, `active = false`. NOTE: only the clone-orphan arm
    /// RETURNS in the C#; the boss despawn falls through.
    pub despawn: bool,
    /// `this.netUpdate = true` was written somewhere this tick.
    pub net_update: bool,
    /// `ai[0]` held state 8, whose 523 tile-scan spawn loop is the one
    /// arm that can skip: the timer/exit ran, but no [`CultistTileProbe`]
    /// was supplied. `None` for the fully landed states and for a state-8
    /// tick whose scan ran.
    pub deferred_state: Option<f32>,
}

/// `Math.Sign(float)` — -1/0/+1.
fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// `Vector2.Length()` / `Vector2.Distance` — the f32 sum under the
/// DOUBLE `Math.Sqrt`, cast back (the style55 precedent).
fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)v >> 4` —
/// the float truncates toward zero, then the arithmetic shift floors
/// (the 523 scan's tile coords).
fn tile_coord(v: f32) -> i32 {
    (v as i32) >> 4
}

/// XNA/FNA `Vector2.Normalize()` — `num = 1f / (float)Math.Sqrt(X*X +
/// Y*Y); X *= num; Y *= num`. UNGUARDED (the style55 precedent): a
/// zero vector gives NaN, which the C#'s `HasNaNs` fallbacks then
/// catch (`:65700` etc.). The ritual orientation guards the exact
/// zero BEFORE calling it (`:65962-65965`).
fn normalize_xna(x: f32, y: f32) -> (f32, f32) {
    let num = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * num, y * num)
}

/// `Vector2.HasNaNs` (`Utils.cs:1789-1791`).
fn has_nans(x: f32, y: f32) -> bool {
    x.is_nan() || y.is_nan()
}

/// `Utils.RotatedByRandom(maxRadians)` (`Utils.cs:1777-1780`):
/// `RotatedBy(NextDouble() * max - NextDouble() * max)` — TWO draws,
/// left operand first, the double subtraction, then the float-cos/sin
/// spin (`rotated_by`, `Utils.cs:1744`).
fn rotated_by_random(px: f32, py: f32, max_radians: f64, rng: &mut UnifiedRandom) -> (f32, f32) {
    let angle = rng.next_double() * max_radians - rng.next_double() * max_radians;
    rotated_by(px, py, angle, 0.0, 0.0)
}

/// The shared clone-fireball shot fan (`:65692-65711`, `:65765-65784`,
/// `:65843-65862`, `:66072-66091`): face the player, aim with the 20f
/// velocity lead, the `(direction * 30, 12f)` offset uses the BOSS's
/// `direction` (`base.direction`, NOT the clone's — kept verbatim),
/// then per bullet the `6f + (float)NextDouble() * 4f` speed and
/// `RotatedByRandom(max_radians)`. 3 RNG draws per bullet.
fn clone_fireball_fan(
    clone: &mut CultistClone,
    env: &CultistEnv,
    boss_direction: i32,
    count: i32,
    max_radians: f64,
    fx: &mut CultistEffects,
    rng: &mut UnifiedRandom,
) {
    let (c3x, c3y) = clone.center();
    // `:65692-65696` — Math.Sign facing, zero keeps the old flip.
    let num17 = sign(env.player_cx - c3x);
    if num17 != 0 {
        clone.direction = num17;
        clone.sprite_direction = num17;
    }
    // `:65699` — Normalize(player.Center - center3 + player.velocity * 20f).
    let ax = env.player_cx - c3x + env.player_vx * 20.0;
    let ay = env.player_cy - c3y + env.player_vy * 20.0;
    let (mut nx, mut ny) = normalize_xna(ax, ay);
    if has_nans(nx, ny) {
        // `:65700-65703` — the fallback is the BOSS's direction.
        nx = boss_direction as f32;
        ny = 0.0;
    }
    // `:65704` — base.direction * 30 (the BOSS), +12f.
    let sx = c3x + (boss_direction * 30) as f32;
    let sy = c3y + 12.0;
    for _ in 0..count {
        // `:65707` — the speed draw FIRST, then the two rotation draws.
        let speed = 6.0f32 + rng.next_double() as f32 * 4.0f32;
        let (vx, vy) = rotated_by_random(nx * speed, ny * speed, max_radians, rng);
        // `:65708` — 468, damage 18 (a literal, NOT difficulty-scaled).
        fx.projectiles.push(CultistProjectile {
            proj_type: 468,
            x: sx,
            y: sy,
            vx,
            vy,
            damage: 18,
            ai0: 0.0,
            ai1: 0.0,
        });
    }
}

/// The single-shot clone fireball (states 2/3/4): one bullet, the
/// float-widened `PI/6` spin.
fn clone_fireball(
    clone: &mut CultistClone,
    env: &CultistEnv,
    boss_direction: i32,
    fx: &mut CultistEffects,
    rng: &mut UnifiedRandom,
) {
    clone_fireball_fan(clone, env, boss_direction, 1, 0.5235987901687622, fx, rng);
}

/// The boss's aimed-shot aim vector (`:65715-65719`, `:65792-65796`):
/// Normalize with the 20f lead, the `(direction, 0)` NaN fallback.
fn boss_aim(s: &CultistState, env: &CultistEnv, cx: f32, cy: f32) -> (f32, f32) {
    let ax = env.player_cx - cx + env.player_vx * 20.0;
    let ay = env.player_cy - cy + env.player_vy * 20.0;
    let (nx, ny) = normalize_xna(ax, ay);
    if has_nans(nx, ny) {
        (s.direction as f32, 0.0)
    } else {
        (nx, ny)
    }
}

/// The ritual-orientation tracking (`:65958-65984` and the identical
/// `:65997-66023`): the vector from the cultist to the ritual
/// projectile, the exact-zero -UnitY guard, Normalize, the
/// `|Y| < 0.77` / `Y < 0` pose ladder, the X-sign facing.
fn ritual_orientation(s: &mut CultistState, ritual_center: Option<(f32, f32)>) {
    let Some((rx, ry)) = ritual_center else {
        return;
    };
    let (cx, cy) = s.center();
    let mut dx = rx - cx;
    let mut dy = ry - cy;
    // `:65962-65965` — the exact-zero guard BEFORE Normalize.
    if dx == 0.0 && dy == 0.0 {
        dx = 0.0;
        dy = -1.0;
    }
    let (nx, ny) = normalize_xna(dx, dy);
    // `:65967-65978` — the pose ladder (0.77f strict).
    if ny.abs() < 0.77 {
        s.local_ai2 = 11.0;
    } else if ny < 0.0 {
        s.local_ai2 = 12.0;
    } else {
        s.local_ai2 = 10.0;
    }
    // `:65979-65983` — the X-sign facing, zero keeps the old flip.
    let num37 = sign(nx);
    if num37 != 0 {
        s.direction = num37;
        s.sprite_direction = num37;
    }
}

/// The whole ported scope of `AI_084_LunaticCultist`
/// (`NPC.cs:65224-66210`; state 8's 523 scan runs when a
/// [`CultistTileProbe`] is supplied — see the module doc).
/// `clones` is the boss's live-440 view in ascending slot order
/// (empty for a clone's own step). One fixed step per call. The
/// default [`CultistExtra`] (`sound_plays: true`, no tile probe)
/// keeps the current fold-open/wiring-less behaviour.
pub fn cultist_ai_step(
    s: &mut CultistState,
    env: &CultistEnv,
    clones: &mut [CultistClone],
    fx: &mut CultistEffects,
    rng: &mut UnifiedRandom,
) -> CultistOut {
    cultist_ai_step_with_extra(s, env, clones, fx, rng, CultistExtra::default())
}

/// [`cultist_ai_step`] with the caller-supplied [`CultistExtra`] (the
/// case-29 audio gate and the state-8 tile probe). Separate from the
/// wrapper so the existing `npc.rs` call site keeps compiling.
pub fn cultist_ai_step_with_extra(
    s: &mut CultistState,
    env: &CultistEnv,
    clones: &mut [CultistClone],
    fx: &mut CultistEffects,
    rng: &mut UnifiedRandom,
    extra: CultistExtra<'_>,
) -> CultistOut {
    let mut out = CultistOut::default();
    // Case-29 moan seam (`LegacySoundPlayer.cs:1041-1048`): the prologue
    // reachability (`extra.sound_plays`) and the per-style Playing guard
    // (`extra.zombie_busy`, plus a style played earlier this tick) gate the
    // `Next(-10, 11)` pitch; a reachable play draws it once and queues the
    // play with the drawn pitch.
    let mut busy = extra.zombie_busy;
    let mut case29_moan =
        |style: i32, x: f32, y: f32, fx: &mut CultistEffects, rng: &mut UnifiedRandom| {
            let bit = match style {
                88 => 1u8,
                89 => 2,
                90 => 4,
                91 => 8,
                105 => 16,
                _ => 0,
            };
            if bit != 0 && extra.sound_plays && (busy & bit) == 0 {
                let pitch = rng.next_range(-10, 11);
                busy |= bit;
                fx.moans.push(CultistMoan { style, pitch, x, y });
            }
        };

    // `:65226-65229` — the idle-sound gate. The Next(1000) is drawn
    // ONLY when ai[0] != -1 (&& short-circuit); the style pick
    // `Next(88, 92)` is evaluated in the AI before `PlaySound`, so it is
    // ALWAYS paid on a zero roll; the case-29 pitch is paid only when
    // the sound actually reaches its arm (`case29_moan`).
    if s.ai0 != -1.0 {
        if rng.next_max(1000) == 0 {
            // `:65228` — the style pick, then the `PlaySound(29, ..)`
            // case-29 pitch (`LegacySoundPlayer.cs:1041-1048`).
            let style = rng.next_range(88, 92);
            case29_moan(style, s.x, s.y, &mut *fx, &mut *rng);
        }
    }

    // `:65230-65273` — the tunables.
    let expert_mode = env.expert;
    let flag = s.life <= s.life_max / 2; // INTEGER half (`:65231`).
    let mut num = 120; // the ice-mist period
    let attack_damage_for_projectiles = crate::npc_ai_style37::attack_damage_for_projectiles(env.difficulty, 35.0, 25.0);
    if expert_mode {
        num = 90;
    }
    if env.get_good_world {
        num -= 30;
    }
    let mut num2 = 18; // the fireball period
    let mut num3 = 3; // the fireball count
    let attack_damage_for_projectiles2 = crate::npc_ai_style37::attack_damage_for_projectiles(env.difficulty, 30.0, 20.0);
    if expert_mode {
        num2 = 12;
        num3 = 4;
    }
    if env.get_good_world {
        num2 = 10;
        num3 = 5;
    }
    // `:65255-65273` — the state 4/7/8 tunables (all pure, no RNG):
    // num4 the orb period (80/40, -20 good world) and its damage roll
    // `GetAttackDamage_ForProjectiles(45, 30)`; num5/num6 the ancient
    // light period/count (20/2, expert 30/2); num7/num8 the ancient
    // doom period/count (20/3).
    let mut num4 = 80;
    let attack_damage_for_projectiles3 =
        crate::npc_ai_style37::attack_damage_for_projectiles(env.difficulty, 45.0, 30.0);
    if expert_mode {
        num4 = 40;
    }
    if env.get_good_world {
        num4 -= 20;
    }
    let mut num5 = 20;
    let mut num6 = 2;
    if expert_mode {
        num5 = 30;
        num6 = 2;
    }
    let num7 = 20;
    let num8 = 3;
    let flag2 = s.npc_type == 439;
    let mut flag3 = false; // dontTakeDamage accumulator
    let mut flag4 = false; // !chaseable accumulator

    // `:65277-65280` — the half-hp defense fold (BOTH types).
    if flag {
        s.defense = (s.def_defense as f32 * 0.65f32) as i32;
    }

    // `:65281-65314` — the clone mirror / orphan / pop.
    if !flag2 {
        if s.ai3 < 0.0 || !env.boss_present {
            // `:65283-65289` — the orphan despawn RETURNS (the only
            // early return in the arm; the caller's boss_present
            // folds `active && type == 439`).
            s.life = 0;
            out.despawn = true;
            return out;
        }
        s.ai0 = env.boss_ai0;
        s.ai1 = env.boss_ai1;
        if s.ai0 == 5.0 {
            if s.just_hit {
                // `:65294-65307` — the clone pop: die, interrupt the
                // boss into state 6.
                s.life = 0;
                out.despawn = true;
                fx.boss_interrupt = true;
                // `:65306` — the netUpdate lands on the BOSS
                // (`Main.npc[(int)ai[3]]`), not on the stepped clone: it
                // belongs to the boss slot (B3; the clone itself gets no
                // netUpdate in C#), reported on the effects seam beside the
                // `boss_interrupt` rewrite the clone-wiring consumer applies.
                fx.boss_net_update = true;
                // `:65303-65306` — the write target: `Main.npc[(int)this.ai[3]]`
                // (the owner slot on a clone).
                fx.boss_slot = Some(s.ai3 as i32);
            }
        } else {
            flag3 = true;
            flag4 = true;
        }
    } else if s.ai0 == 5.0 && s.ai1 >= 120.0 && s.ai1 < 420.0 && s.just_hit {
        // `:65315-65362` — the boss's ritual-window purge.
        s.ai0 = 0.0;
        s.ai1 = 0.0;
        s.ai3 += 1.0;
        s.vx = 0.0;
        s.vy = 0.0;
        out.net_update = true;
        // `:65330-65356` — kill up to num9 clones, the matching
        // generation FIRST in slot order (both arms decrement the
        // SAME budget; the foreach has no break — the tail clones
        // past the budget are simply skipped).
        let mut num9 = 10;
        if env.expert {
            num9 = 3;
        }
        for clone in clones.iter_mut() {
            // `:65325` — the C# list holds only `active` 440s of this owner.
            if !clone.active {
                continue;
            }
            if clone.local_ai1 == s.local_ai1 && num9 > 0 {
                num9 -= 1;
                clone.life = 0;
                clone.active = false;
                fx.killed_clones.push(clone.who_am_i);
            } else if num9 > 0 {
                num9 -= 1;
                clone.life = 0;
                clone.active = false;
                fx.killed_clones.push(clone.who_am_i);
            }
        }
        // `:65357-65361` — `if (ai[2].TryGetActive(490)) { proj.ai[1] = -1 }`:
        // only a LIVE tracked ritual is cancelled (the port's live 490
        // stand-in is `env.ritual_center`, B2).
        if env.ritual_center.is_some() {
            fx.ritual_cancel = true;
        }
    }

    // `:65363-65371` — the target re-pick gate.
    let (cx, cy) = s.center();
    let num10 = 5600.0f32;
    let dist = length(env.player_cx - cx, env.player_cy - cy);
    if target_invalid(env) || dist > num10 {
        // `:65368` — TargetClosest(faceTarget: false); the player
        // re-read (`:65369`) rides the caller's env unchanged here.
        out.target_closest_calls += 1;
        out.net_update = true;
    }
    // `:65372-65395` — the despawn arm. NO return: the C# falls
    // through into the state chain (the f1701eb0 draw-before-early-
    // return trap class). `new List<int>().Add(whoAmI)` (`:65381`)
    // is a dead store — annotated, not ported.
    if env.player_dead || !env.player_active || dist > num10 {
        s.life = 0;
        out.despawn = true;
        for clone in clones.iter_mut() {
            // `:65384` — the re-scan requires `Main.npc[j].active`, so a
            // clone the purge arm already deactivated this tick is skipped
            // (a04-s011-3: no duplicate killed_clones / HitEffect).
            if !clone.active {
                continue;
            }
            clone.life = 0;
            clone.active = false;
            fx.killed_clones.push(clone.who_am_i);
        }
    }

    // `:65396` — the clone's ai[3] save (restored at the tail).
    let num11 = s.ai3;

    // `:65397-65408` — the first-tick latch. The `PlaySound(29, .., 89)`
    // pays one case-29 pitch draw on the first tick (stream parity; the
    // attenuation / playing-instance gates fold open).
    if s.local_ai0 == 0.0 {
        // `:65399` — the case-29 pitch, gated on the sound reachability.
        case29_moan(89, s.x, s.y, &mut *fx, &mut *rng);
        s.local_ai0 = 1.0;
        s.alpha = 255;
        s.rotation = 0.0;
        // `:65403-65407` — only a non-client (`Main.netMode != 1`) latches
        // the spawn-in (`ai[0] = -1`) and flags the sync (A02-0052).
        if env.net_mode != 1 {
            s.ai0 = -1.0;
            out.net_update = true;
        }
    }

    // `:65409-65447` — the -1 spawn-in. NOTE: this is a SEPARATE if
    // from the state-0 chain below — the tick the intro completes
    // (ai[1] >= 420 -> ai[0] = 0) the idle block runs the SAME tick.
    if s.ai0 == -1.0 {
        // `:65411-65415` — alpha -= 5 then the < 0 clamp (an INT).
        s.alpha -= 5;
        if s.alpha < 0 {
            s.alpha = 0;
        }
        s.ai1 += 1.0;
        if s.ai1 >= 420.0 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            out.net_update = true;
        } else if s.ai1 > 360.0 {
            // `:65423-65431` — the 0.95 damp + the one-shot sound gate
            // (localAI[2] != 13). The `PlaySound(29, .., 105)` pays one
            // case-29 pitch draw when the gate is open.
            s.vx *= 0.95;
            s.vy *= 0.95;
            if s.local_ai2 != 13.0 {
                case29_moan(105, s.x, s.y, &mut *fx, &mut *rng);
            }
            s.local_ai2 = 13.0;
        } else if s.ai1 > 300.0 {
            // `:65432-65436` — velocity = -Vector2.UnitY.
            s.vx = 0.0;
            s.vy = -1.0;
            s.local_ai2 = 10.0;
        } else if s.ai1 > 120.0 {
            s.local_ai2 = 1.0;
        } else {
            s.local_ai2 = 0.0;
        }
        flag3 = true;
        flag4 = true;
    }

    // `:65448-66203` — the state chain (a NEW if, then else-ifs).
    if s.ai0 == 0.0 {
        // `:65450-65453` — the second TargetClosest at timer zero.
        if s.ai1 == 0.0 {
            out.target_closest_calls += 1;
        }
        s.local_ai2 = 10.0;
        // `:65455-65459` — the X-sign facing.
        let num12 = sign(env.player_cx - cx);
        if num12 != 0 {
            s.direction = num12;
            s.sprite_direction = num12;
        }
        s.ai1 += 1.0;
        // `:65461` — `(ai[1] >= 40f) & flag2` (the non-short-circuit
        // & of two pure bools).
        if s.ai1 >= 40.0 && flag2 {
            // `:65463-65561` — the attack table on (int)ai[3].
            let mut num13;
            if flag {
                // The expert/half-hp table (`:65466-65514`).
                num13 = match s.ai3 as i32 {
                    0 | 2 | 4 | 6 | 8 | 10 | 12 => 0,
                    1 => 1,
                    3 | 7 => 5,
                    5 | 11 => 3,
                    9 => 2,
                    13 => {
                        s.ai3 = -1.0;
                        4
                    }
                    _ => {
                        s.ai3 = -1.0;
                        0
                    }
                };
            } else {
                // The classic table (`:65518-65560`).
                num13 = match s.ai3 as i32 {
                    0 | 2 | 4 | 6 | 8 | 10 => 0,
                    1 | 7 => 1,
                    3 | 9 => 2,
                    5 => 3,
                    11 => {
                        s.ai3 = -1.0;
                        4
                    }
                    _ => {
                        s.ai3 = -1.0;
                        0
                    }
                };
            }
            // `:65562-65574` — the expert Ancient-Doom roll. The
            // Next(maxValue) is drawn BEFORE the num13 tests
            // (a discarded draw when they reject). INTEGER thirds/
            // quarters.
            let mut max_value = 6;
            if s.life < s.life_max / 3 {
                max_value = 4;
            }
            if s.life < s.life_max / 4 {
                max_value = 3;
            }
            if expert_mode && flag && rng.next_max(max_value) == 0 {
                if num13 != 0 && num13 != 4 && num13 != 5 && env.ancient_doom_count < 10 {
                    num13 = 6;
                }
            }
            // `:65575-65618` — the teleport ring (num13 == 0).
            if num13 == 0 {
                // `:65577-65581` — num14 = Ceiling(Length / 50f),
                // the 0 -> 1 floor. The Length is the f32-sum double
                // sqrt; the / 50f is f32; Math.Ceiling is DOUBLE.
                let tx = env.player_cx + 0.0 - cx;
                let ty = env.player_cy + -100.0 - cy;
                let mut num14 = ((length(tx, ty) / 50.0f32) as f64).ceil() as f32;
                if num14 == 0.0 {
                    num14 = 1.0;
                }
                // `:65582-65592` — the ring list: the boss FIRST,
                // then the ACTIVE clones in slot order (`:65587`
                // `active && type == 440 && ai[3] == whoAmI`);
                // flag5 = even count.
                let live: Vec<usize> = clones
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.active)
                    .map(|(i, _)| i)
                    .collect();
                let count = 1 + live.len();
                let flag5 = count % 2 == 0;
                // `:65593-65617` — one pass over boss + clones.
                for num15 in 0..count {
                    // `:65597` — INTEGER (num15 + flag5 + 1) / 2,
                    // then * (PI*2f) * 0.4f / count, in that order.
                    let half = ((num15 as i32 + flag5 as i32 + 1) / 2) as f32;
                    let mut num16 = half
                        * (std::f64::consts::PI as f32 * 2.0f32)
                        * 0.4f32
                        / count as f32;
                    if num15 % 2 == 1 {
                        num16 *= -1.0;
                    }
                    if count == 1 {
                        num16 = 0.0;
                    }
                    // `:65606` — (0,-1).RotatedBy(num16) * (300,200)
                    // componentwise.
                    let (rx, ry) = rotated_by(0.0, -1.0, num16 as f64, 0.0, 0.0);
                    let ox = rx * 300.0;
                    let oy = ry * 200.0;
                    if num15 == 0 {
                        // The boss's own entry (`list2[0] = whoAmI`).
                        let dx = env.player_cx + ox - cx;
                        let dy = env.player_cy + oy - cy;
                        s.ai0 = 1.0;
                        s.ai1 = num14 * 2.0;
                        s.vx = dx / num14;
                        s.vy = dy / num14;
                        // `:65611-65614` — whoAmI >= whoAmI is TRUE
                        // for the boss: it back-steps too.
                        s.x -= s.vx;
                        s.y -= s.vy;
                        out.net_update = true;
                    } else {
                        let clone = &mut clones[live[num15 - 1]];
                        let (c2x, c2y) = clone.center();
                        let dx = env.player_cx + ox - c2x;
                        let dy = env.player_cy + oy - c2y;
                        clone.ai0 = 1.0;
                        clone.ai1 = num14 * 2.0;
                        clone.vx = dx / num14;
                        clone.vy = dy / num14;
                        if s.who_am_i >= clone.who_am_i {
                            clone.x -= clone.vx;
                            clone.y -= clone.vy;
                        }
                        // `:65615` — the ring entry's own netUpdate (the C#
                        // writes it on nPC2, not only on the boss).
                        clone.net_update = true;
                    }
                }
            }
            // `:65619-65647` — the attack hand-off, 1:1 with the C# table:
            // num13 3/5/6 enter states 4/7/8 (states 4/7 are landed, state
            // 8 advances its timer/exit with the 523 scan deferred), so the
            // old "deferred selection falls back to the volley/mist" gate is
            // retired — it would make the landed states unreachable.
            match num13 {
                1 => {
                    s.ai0 = 3.0;
                    s.ai1 = 0.0;
                }
                2 => {
                    s.ai0 = 2.0;
                    s.ai1 = 0.0;
                }
                3 => {
                    s.ai0 = 4.0;
                    s.ai1 = 0.0;
                }
                4 => {
                    s.ai0 = 5.0;
                    s.ai1 = 0.0;
                }
                5 => {
                    s.ai0 = 7.0;
                    s.ai1 = 0.0;
                }
                6 => {
                    s.ai0 = 8.0;
                    s.ai1 = 0.0;
                }
                _ => {}
            }
            out.net_update = true;
        }
    } else if s.ai0 == 1.0 {
        // `:65651-65668` — the teleport glide.
        flag3 = true;
        s.local_ai2 = 10.0;
        // `:65655-65658` — (float)(int)ai[1] % 2f != 0 && ai[1] != 1:
        // the INT cast first, then the f32 remainder.
        if (s.ai1 as i32) as f32 % 2.0 != 0.0 && s.ai1 != 1.0 {
            s.x -= s.vx;
            s.y -= s.vy;
        }
        s.ai1 -= 1.0;
        if s.ai1 <= 0.0 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 2.0 {
        // `:65669-65737` — the ice mist.
        s.local_ai2 = 11.0;
        // `:65672-65675` — the HasNaNs dead store (the C# builds a
        // Vector2 and drops it) — pure, no RNG, annotated, skipped.
        // `:65676` — (ai[1] >= 4) & flag2, then the INT (ai[1]-4) % num.
        // `:65679`/`:65715` — the whole spawn block (the clones' facing +
        // 468 fan and the boss's 464) sits behind `Main.netMode != 1`
        // (A02-0052: a client pays no draws and spawns nothing).
        if env.net_mode != 1 && s.ai1 >= 4.0 && flag2 && (s.ai1 - 4.0) as i32 % num == 0 {
            // `:65680-65711` — the clones' 468s FIRST (slot order,
            // 3 RNG draws each; the `:65684` scan keeps only active 440s).
            for clone in clones.iter_mut().filter(|c| c.active) {
                clone_fireball(clone, env, s.direction, fx, rng);
            }
            // `:65715-65725` — the boss's 464: NO RNG (fixed 4-speed).
            let (nx, ny) = boss_aim(s, env, cx, cy);
            let sx = cx + (s.direction * 30) as f32;
            let sy = cy + 12.0;
            fx.projectiles.push(CultistProjectile {
                proj_type: 464,
                x: sx,
                y: sy,
                vx: nx * 4.0,
                vy: ny * 4.0,
                damage: attack_damage_for_projectiles,
                ai0: 0.0,
                ai1: 1.0, // the trailing `0f, 1f` spawn args (`:65724`)
            });
        }
        s.ai1 += 1.0;
        // `:65729` — the (float)(4 + num) end.
        if s.ai1 >= (4 + num) as f32 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 3.0 {
        // `:65738-65814` — the fireball volley.
        s.local_ai2 = 11.0;
        // `:65741-65744` — the HasNaNs dead store, annotated, skipped.
        if s.ai1 >= 4.0 && flag2 && (s.ai1 - 4.0) as i32 % num2 == 0 {
            // `:65747-65784` — shot #2 (INTEGER division): the clones
            // join with one 468 each. The clone loop (facing + 468) sits
            // behind `Main.netMode != 1` (`:65760`/`:65771`, A02-0052).
            if (s.ai1 - 4.0) as i32 / num2 == 2 && env.net_mode != 1 {
                for clone in clones.iter_mut().filter(|c| c.active) {
                    clone_fireball(clone, env, s.direction, fx, rng);
                }
            }
            // `:65785-65789` — the boss faces the player per shot (outside
            // the `Main.netMode != 1` gate: a client still turns).
            let num21 = sign(env.player_cx - cx);
            if num21 != 0 {
                s.direction = num21;
                s.sprite_direction = num21;
            }
            // `:65794-65808` — the boss's 467 (3 RNG draws) is behind
            // `Main.netMode != 1`: a client draws nothing and spawns nothing.
            if env.net_mode != 1 {
                let (nx, ny) = boss_aim(s, env, cx, cy);
                let sx = cx + (s.direction * 30) as f32;
                let sy = cy + 12.0;
                let speed = 6.0f32 + rng.next_double() as f32 * 4.0f32;
                let (vx, vy) = rotated_by_random(nx * speed, ny * speed, 0.5235987901687622, rng);
                fx.projectiles.push(CultistProjectile {
                    proj_type: 467,
                    x: sx,
                    y: sy,
                    vx,
                    vy,
                    damage: attack_damage_for_projectiles2,
                    ai0: 0.0,
                    ai1: 0.0,
                });
            }
        }
        s.ai1 += 1.0;
        // `:65806` — the (float)(4 + num2 * num3) end.
        if s.ai1 >= (4 + num2 * num3) as f32 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 5.0 {
        // `:65881-66035` — the ritual teleport.
        s.local_ai2 = 10.0;
        // `:65884-65887` — the HasNaNs dead store (not even assigned
        // in the C#) — annotated, skipped.
        if s.ai1 >= 0.0 && s.ai1 < 30.0 {
            // `:65888-65893` — the fade-out.
            flag3 = true;
            flag4 = true;
            s.alpha = ((s.ai1 - 0.0) / 30.0 * 255.0) as i32;
        } else if s.ai1 >= 30.0 && s.ai1 < 90.0 {
            // `:65896-65954` — the clone-ring summon at tick 30
            // (boss only, non-client only: `Main.netMode != 1`, A02-0052 —
            // a client skips the ring, the 490 spawn and the teleport).
            if s.ai1 == 30.0 && flag2 && env.net_mode != 1 {
                s.local_ai1 += 1.0;
                // `:65900-65913` — `list6` = the ACTIVE 440 clones in slot
                // order (`:65903`), num27 = 6 - count capped at 2
                // (NO lower clamp — a >6-clone ring keeps num27
                // negative and repositions everything, verbatim).
                let list6: Vec<usize> = clones
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.active)
                    .map(|(i, _)| i)
                    .collect();
                let mut num27 = 6 - list6.len() as i32;
                if num27 > 2 {
                    num27 = 2;
                }
                let num28 = list6.len() as i32 + num27 + 1;
                // `:65914-65926` — the distance array + the nearest
                // slot (strict >, first wins ties). The spin angle
                // is ALL f32 (`(float)Math.PI * 2f`, `(float)num28`,
                // `2f` — the explicit casts keep the chain float),
                // widened to double only at the RotatedBy call —
                // same shape as the teleport ring's num16
                // (`:65597`).
                let ring_point = |idx: i32| -> (f32, f32) {
                    // `:65917` — (float)idx * ((float)PI * 2f) /
                    // (float)num28 - (float)PI / 2f.
                    let angle = idx as f32 * (std::f64::consts::PI as f32 * 2.0f32)
                        / num28 as f32
                        - (std::f64::consts::PI as f32) / 2.0f32;
                    let (rx, ry) = rotated_by(180.0, 0.0, angle as f64, 0.0, 0.0);
                    (cx + rx, cy + ry)
                };
                let mut dists = Vec::with_capacity(num28 as usize);
                for idx in 0..num28 {
                    let (px, py) = ring_point(idx);
                    dists.push(length(env.player_cx - px, env.player_cy - py));
                }
                let mut num30 = 0usize;
                for idx in 1..num28 as usize {
                    if dists[num30] > dists[idx] {
                        num30 = idx;
                    }
                }
                // `:65927` — the antipodal flip with INTEGER halves.
                let half = num28 / 2;
                let num30 = if num30 as i32 >= half {
                    num30 as i32 - half
                } else {
                    num30 as i32 + half
                };
                // `:65928-65948` — the placement pass: the first
                // num27 non-antipodal slots SPAWN, the rest
                // REPOSITION the existing clones (`list6[-num32-1]`
                // — the post-decrement index, `num32-- > 0`).
                let mut num32 = num27;
                for idx in 0..num28 {
                    if num30 != idx {
                        let (p6x, p6y) = ring_point(idx);
                        let spawn = num32 > 0;
                        num32 -= 1; // the C#'s post-decrement runs either way
                        if spawn {
                            // `:65936-65939` — NewNPC 440 at
                            // (int)X, (int)Y + height/2 (INTEGER 25).
                            fx.clone_spawns.push(CultistCloneSpawn {
                                x: p6x as i32,
                                y: p6y as i32 + CULTIST_HEIGHT / 2,
                                owner: s.who_am_i as f32,
                                local_ai1: s.local_ai1,
                            });
                        } else {
                            // `:65943-65945` — `list6[-num32 - 1]`
                            // (the POST-decrement value): with a
                            // negative num27 (>6 clones) the first
                            // indices are SKIPPED, verbatim. Center
                            // = ring point (the FLOAT-half setter).
                            let list_idx = (-num32 - 1) as usize;
                            let clone = &mut clones[list6[list_idx]];
                            clone.x = p6x - CULTIST_WIDTH as f32 / 2.0;
                            clone.y = p6y - CULTIST_HEIGHT as f32 / 2.0;
                        }
                    }
                }
                // `:65949-65950` — the 490 ritual spawn (`ai1 = whoAmI`
                // rides `ritual_owner`); the key write-back into ai[2]
                // (`this.ai[2] = Main.projectile[num37].key`) is the
                // wiring's job (a04-s011-9: `CultistState::ai2` is the
                // caller's slot, never written by the pure step).
                fx.ritual_spawn = Some((cx, cy));
                fx.ritual_owner = Some(s.who_am_i);
                // `:65951` — `base.Center += spinningpoint.RotatedBy(...)`.
                // The Center getter adds `12f`/`25f` and the setter
                // subtracts them, so the result is the setter arithmetic
                // `fl(fl(fl(x + 12f) + rx) - 12f)` — take the ring point
                // (centre + offset) and place it through the setter; do
                // not recover the offset against the old centre.
                let (jx, jy) = ring_point(num30);
                s.x = jx - CULTIST_WIDTH as f32 / 2.0;
                s.y = jy - CULTIST_HEIGHT as f32 / 2.0;
                out.net_update = true;
            }
            // `:65955-65984` — the invisible hold + orientation.
            flag3 = true;
            flag4 = true;
            s.alpha = 255;
            ritual_orientation(s, env.ritual_center);
        } else if s.ai1 >= 90.0 && s.ai1 < 120.0 {
            // `:65986-65991` — the fade-in.
            flag3 = true;
            flag4 = true;
            s.alpha = 255 - ((s.ai1 - 90.0) / 30.0 * 255.0) as i32;
        } else if s.ai1 >= 120.0 && s.ai1 < 420.0 {
            // `:65992-66023` — the ritual window (the purge gate at
            // the head reads this band).
            flag4 = true;
            s.alpha = 0;
            ritual_orientation(s, env.ritual_center);
        }
        s.ai1 += 1.0;
        // `:66025-66033` — the 420 end.
        if s.ai1 >= 420.0 {
            flag4 = true;
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 6.0 {
        // `:66036-66048` — the post-purge pause.
        s.local_ai2 = 13.0;
        s.ai1 += 1.0;
        if s.ai1 >= 120.0 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 4.0 {
        // `:65820-65878` — the lightning orb.
        if flag2 {
            s.local_ai2 = 12.0;
        } else {
            s.local_ai2 = 11.0;
        }
        // `:65830` — the whole burst runs ONLY on the boss at ai[1] == 20
        // behind `Main.netMode != 1` (A02-0052): clone facings, the clone
        // 468s and the 465 are all inside the gate.
        if s.ai1 == 20.0 && flag2 && env.net_mode != 1 {
            // `:65832-65863` — the clones' one 468 each (slot order;
            // the `:65835` scan keeps only active 440s).
            for clone in clones.iter_mut().filter(|c| c.active) {
                clone_fireball(clone, env, s.direction, fx, rng);
            }
            // `:65864-65867` — one 465 at `Center - (0, 100)`; at tick
            // 20 the `(ai[1] - 20) % num4` guard is always 0.
            if (s.ai1 - 20.0) as i32 % num4 == 0 {
                fx.projectiles.push(CultistProjectile {
                    proj_type: 465,
                    x: cx,
                    y: cy - 100.0,
                    vx: 0.0,
                    vy: 0.0,
                    damage: attack_damage_for_projectiles3,
                    ai0: 0.0,
                    ai1: 0.0,
                });
            }
        }
        s.ai1 += 1.0;
        // `:65871` — the `20 + num4` end.
        if s.ai1 >= (20 + num4) as f32 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 7.0 {
        // `:66049-66130` — the ancient light.
        s.local_ai2 = 11.0;
        // `:66052-66056` — the HasNaNs dead store, annotated, skipped.
        if s.ai1 >= 4.0 && flag2 && (s.ai1 - 4.0) as i32 % num5 == 0 {
            // `:66057-66094` — shot #2 (INTEGER division): the clones'
            // 5-468 fan each (`RotatedByRandom(PI*2/5)`). The clone facing
            // (`:66073-66077`) is OUTSIDE the `Main.netMode != 1` gate; the
            // fan itself (`:66078-66092`) is inside it (A02-0052).
            if (s.ai1 - 4.0) as i32 / num5 == 2 {
                for clone in clones.iter_mut().filter(|c| c.active) {
                    if env.net_mode != 1 {
                        clone_fireball_fan(clone, env, s.direction, 5, 1.2566370964050293, fx, rng);
                    } else {
                        let (c7x, _) = clone.center();
                        let num42 = sign(env.player_cx - c7x);
                        if num42 != 0 {
                            clone.direction = num42;
                            clone.sprite_direction = num42;
                        }
                    }
                }
            }
            // `:66095-66099` — the boss faces the player per shot (outside
            // the `Main.netMode != 1` gate: a client still turns).
            let num42 = sign(env.player_cx - cx);
            if num42 != 0 {
                s.direction = num42;
                s.sprite_direction = num42;
            }
            // `:66100-66119` — the boss's aim + 5 spokes + 522 `NewNPC`s
            // are behind `Main.netMode != 1`: a client draws nothing (no
            // NextFloat, no getGoodWorld Next(3)) and spawns nothing.
            if env.net_mode != 1 {
                // `:66102-66107` — the boss's aim (no draws).
                let (nx, ny) = boss_aim(s, env, cx, cy);
                let sx = cx + (s.direction * 30) as f32;
                let sy = cy + 12.0;
                // `:66108-66109` — C# num45 = 8f, num46 = (float)PI * 2f / 25f
                // (locals num43/num44).
                let num43 = 8.0f32;
                let num44 = (std::f64::consts::PI as f32 * 2.0f32) / 25.0f32;
                // `:66110-66118` — the 5 spokes, one NextFloat per spawn
                // (the `ai1` phase); the spoke vector itself draws nothing.
                for num45 in 0..5 {
                    let angle = num44 * num45 as f32
                        - ((std::f64::consts::PI as f32 * 2.0f32 / 5.0f32) - num44) / 2.0f32;
                    let (vx, vy) = rotated_by(nx * num43, ny * num43, angle as f64, 0.0, 0.0);
                    let phase =
                        (rng.next_float() - 0.5f32) * 0.3f32 * (std::f64::consts::PI as f32 * 2.0f32)
                            / 60.0f32;
                    // `:66115` + `NPC.cs:81731` — `NewNPC` consumes its
                    // getGoodWorld `Next(3)` synchronously right here, between
                    // this spoke's `NextFloat` and the next spoke's; the
                    // `wants_npc_spawn` drain must not roll 522/523 again
                    // (Audit-4 c9870/c9871).
                    if env.get_good_world {
                        let _ = rng.next_max(3);
                    }
                    fx.npc_spawns.push(CultistNpcSpawn {
                        npc_type: 522,
                        x: sx as i32,
                        y: sy as i32 + 7,
                        vx,
                        vy,
                        ai0: 0.0,
                        ai1: phase,
                        ai2: vx,
                        ai3: vy,
                        net_update: true,
                    });
                }
            }
        }
        s.ai1 += 1.0;
        // `:66122` — the `4 + num5*num6` end.
        if s.ai1 >= (4 + num5 * num6) as f32 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
    } else if s.ai0 == 8.0 {
        // `:66131-66203` — the ancient doom.
        s.local_ai2 = 13.0;
        if s.ai1 >= 4.0 && flag2 && (s.ai1 - 4.0) as i32 % num7 == 0 {
            // `:66136-66153` — the clone list + num50 = min(count+1, 3)
            // and the boss facing. num50 sizes the 523 scan below.
            let num49 = sign(env.player_cx - cx);
            if num49 != 0 {
                s.direction = num49;
                s.sprite_direction = num49;
            }
            // `:66154-66192` — the 523 scan: `min(live clones + 1, 3)`
            // spawns, each up to 100 `Next(px-20, px+21)` /
            // `Next(py-20, py+21)` tile attempts. The pure step carries no
            // `&World`, so the scan runs only when the caller supplies the
            // tile view; without it the timer still advances (no draws).
            // A02-0052 — the scan is behind `Main.netMode != 1`: on a client
            // no draws and no 523 (the facing above is outside the gate).
            let scan_probe = if env.net_mode != 1 {
                extra.tile_probe
            } else {
                None
            };
            if let Some(probe) = scan_probe {
                let live = clones.iter().filter(|c| c.active).count() as i32;
                let num50 = (live + 1).min(3);
                let (b8x, b8y) = s.center();
                let (px, py) = (tile_coord(env.player_cx), tile_coord(env.player_cy));
                let (bx, by) = (tile_coord(b8x), tile_coord(b8y));
                // `:66165-66170` — `Vector2.Distance(...) > 2000f` sets
                // flag6: the spawn's while loop never enters (zero draws).
                let far = length(env.player_cx - b8x, env.player_cy - b8y) > 2000.0;
                for _ in 0..num50 {
                    let mut num57 = 0;
                    let mut flag6 = far;
                    while !flag6 && num57 < 100 {
                        num57 += 1;
                        let num58 = rng.next_range(px - 20, px + 21);
                        let num59 = rng.next_range(py - 20, py + 21);
                        // `:66176` — the 7-tile player / 3-tile self
                        // exclusion, then `!nactive`.
                        if (num59 < py - 7
                            || num59 > py + 7
                            || num58 < px - 7
                            || num58 > px + 7)
                            && (num59 < by - 3
                                || num59 > by + 3
                                || num58 < bx - 3
                                || num58 > bx + 3)
                            && !probe.tile_nactive(num58, num59)
                            // `:66179` — the 2-tile `SolidTiles` probe.
                            && !probe.solid_tiles(num58 - 2, num58 + 2, num59 - 2, num59 + 2)
                        {
                            // `:66185` — `NewNPC(source, num58 * 16 + 8,
                            // num59 * 16 + 8, 523, 0, whoAmI)`: the 5th arg
                            // is `Start` (0), so `whoAmI` lands in **ai0** —
                            // the aiStyle-101 anchor slot (`NPC.cs:40515`:
                            // `Main.npc[(int)ai[0]]`), with `ai1` the zero-
                            // initialised growth counter (`:40531`).
                            // `NPC.cs:81731` — the getGoodWorld `Next(3)`
                            // is drawn inside `NewNPC`, after this attempt's
                            // two `NextRange` draws (c9870/c9871).
                            if env.get_good_world {
                                let _ = rng.next_max(3);
                            }
                            fx.npc_spawns.push(CultistNpcSpawn {
                                npc_type: 523,
                                x: num58 * 16 + 8,
                                y: num59 * 16 + 8,
                                vx: 0.0,
                                vy: 0.0,
                                ai0: s.who_am_i as f32,
                                ai1: 0.0,
                                ai2: 0.0,
                                ai3: 0.0,
                                net_update: false,
                            });
                            flag6 = true;
                        }
                    }
                }
            }
        }
        s.ai1 += 1.0;
        if s.ai1 >= (4 + num7 * num8) as f32 {
            s.ai0 = 0.0;
            s.ai1 = 0.0;
            s.ai3 += 1.0;
            s.vx = 0.0;
            s.vy = 0.0;
            out.net_update = true;
        }
        // The 523 scan is the only arm that can skip; with a probe it ran.
        // A client never runs the scan (`Main.netMode == 1`, A02-0052) — that
        // is the C# gate, not a deferral.
        out.deferred_state = if env.net_mode != 1 && extra.tile_probe.is_none() {
            Some(8.0)
        } else {
            None
        };
    }

    // `:66204-66209` — the tail.
    if !flag2 {
        s.ai3 = num11;
    }
    s.dont_take_damage = flag3;
    s.chaseable = !flag4;
    out
}

/// The target-invalid gate (`:65366`): `target < 0 || target == 255
/// || player.dead || !player.active` (the distance term is checked
/// by the caller of this helper).
fn target_invalid(env: &CultistEnv) -> bool {
    env.target < 0 || env.target == 255 || env.player_dead || !env.player_active
}

#[cfg(test)]
mod tests {
    //! Witness tests — NOT COMPILED OR RUN in this fixer pass (the brief
    //! bans `cargo`/`rustc`/builds on this branch; a04-s013-8). Each pins
    //! one C# behaviour with its citation; the assertions and their draw
    //! ledgers were re-read statically, and the RNG witnesses replay
    //! mirrored `UnifiedRandom` streams (the style55 precedent).

    use super::*;

    fn env_at(pcx: f32, pcy: f32) -> CultistEnv {
        CultistEnv {
            expert: false,
            get_good_world: false,
            difficulty: 1.0,
            net_mode: 0,
            target: 0,
            player_active: true,
            player_dead: false,
            player_cx: pcx,
            player_cy: pcy,
            player_vx: 0.0,
            player_vy: 0.0,
            ritual_center: None,
            boss_present: true,
            boss_ai0: 0.0,
            boss_ai1: 0.0,
            ancient_doom_count: 0,
        }
    }

    fn boss() -> CultistState {
        CultistState::boss(0, 0.0, 0.0)
    }

    /// The idle-sound head gate's draw script (`:65226-65229` +
    /// `LegacySoundPlayer.cs:1041-1048`): the `Next(1000)` is unconditional
    /// (when `ai[0] != -1`); on a zero roll the style pick `Next(88, 92)` is
    /// ALWAYS paid, and the case-29 pitch `Next(-10, 11)` only when the play
    /// reaches line 1048: `sound_plays` and that style's
    /// `SoundInstanceZombie[style]` is not already Playing (c9872/c9873).
    fn mirror_head_gate_busy(r: &mut UnifiedRandom, busy: &mut u8, sound_plays: bool) {
        if r.next_max(1000) == 0 {
            let style = r.next_range(88, 92);
            let bit = match style {
                88 => 1u8,
                89 => 2,
                90 => 4,
                91 => 8,
                _ => 0,
            };
            if sound_plays && bit != 0 && (*busy & bit) == 0 {
                let _ = r.next_range(-10, 11);
                *busy |= bit;
            }
        }
    }

    /// The head gate for the DEFAULT carrier (`CultistExtra::default`:
    /// `sound_plays = true`, `zombie_busy = 0`): one zero roll pays the style
    /// pick and then the pitch (the picked slot starts free in a fresh call,
    /// because `busy` is initialised from `extra.zombie_busy` per step).
    fn mirror_head_gate(r: &mut UnifiedRandom) {
        let mut busy = 0u8;
        mirror_head_gate_busy(r, &mut busy, true);
    }

    /// `:65397-65408` + `:65409-65447` — the first tick latches
    /// localAI[0], alpha 255 -> 250, ai[0] = -1; the intro runs 420
    /// ticks then hands off to idle the SAME tick (the separate-if
    /// trap).
    #[test]
    fn the_spawn_in_intro_latches_and_runs_420_ticks() {
        let mut s = boss();
        let env = env_at(1000.0, 0.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(42);
        let out = cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(s.local_ai0, 1.0);
        assert_eq!(s.ai0, -1.0);
        assert_eq!(s.alpha, 250);
        assert_eq!(s.ai1, 1.0);
        assert!(s.dont_take_damage && !s.chaseable);
        assert!(out.net_update);
        // Tick 1 entered with ai[0] == 0, so the head gate DID draw
        // Next(1000) (`:65226` runs BEFORE the latch sets -1), and the
        // first-tick latch's `PlaySound(29, .., 89)` (`:65399`) pays one
        // case-29 pitch `Next(-10, 11)` (LegacySoundPlayer.cs:1041-1048).
        let mut mirror = UnifiedRandom::new(42);
        mirror_head_gate(&mut mirror);
        let _ = mirror.next_range(-10, 11); // the :65399 latch pitch
        assert_eq!(rng, mirror);
        // Ticks 2..420: ai[0] == -1. The head gate short-circuits, but the
        // >360 damp one-shot `PlaySound(29, .., 105)` gate (`:65423-65431`)
        // pays one case-29 pitch `Next(-10, 11)` at ai[1] == 361 (localAI[2]
        // was 10 from the >300 arm), then pins it to 13.
        for _ in 1..420 {
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            if s.ai1 == 361.0 {
                let _ = mirror.next_range(-10, 11);
            }
            assert_eq!(rng, mirror, "only the >360 damp gate draws in the intro");
        }
        // Tick 420: ai[1] hits 420 -> ai[0] = 0, and the idle block
        // runs the same tick (ai[1] becomes 1, not 0).
        assert_eq!(s.ai0, 0.0);
        assert_eq!(s.ai1, 1.0);
        assert_eq!(s.alpha, 0);
    }

    /// `:65226-65229` + `LegacySoundPlayer.cs:1041-1048` — outside the intro
    /// the `Next(1000)` is consumed EVERY tick; a zero roll also consumes the
    /// style pick `Next(88, 92)` and the case-29 pitch `Next(-10, 11)` for
    /// the default carrier. Seed 6 takes the zero branch twice in 200 ticks
    /// (ticks 36 and 116, styles 89 and 88) — the counter proves the branch
    /// actually ran, so dropping the zero-branch draws fails this test
    /// (c9874).
    #[test]
    fn the_idle_sound_gate_consumes_the_cited_draws() {
        let mut s = boss();
        s.local_ai0 = 1.0; // skip the intro latch
        let env = env_at(1000.0, 0.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(6);
        let mut mirror = UnifiedRandom::new(6);
        let mut zero_rolls = 0usize;
        for _ in 0..200 {
            s.ai1 = 0.0; // hold the idle timer under 40
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            // The mirror replays the head gate: Next(1000), then on zero the
            // style pick and the case-29 pitch.
            if mirror.next_max(1000) == 0 {
                zero_rolls += 1;
                let _ = mirror.next_range(88, 92);
                let _ = mirror.next_range(-10, 11);
            }
            assert_eq!(rng, mirror);
        }
        assert!(zero_rolls > 0, "the idle test must exercise the zero branch");
    }

    /// `:65231` + `:65277-65280` - the half-hp fold is the INTEGER
    /// half and `(int)(defDefense * 0.65f)`: 42 -> 27.
    #[test]
    fn the_half_hp_defense_fold_truncates() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.life = CULTIST_LIFE_MAX / 2; // exactly half counts (<=)
        let env = env_at(1000.0, 0.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(1);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(s.defense, 27); // (int)(42 * 0.65) = 27
    }

    /// `:65518-65560` — the classic table: ai[3] 1 -> fireball
    /// (ai[0] = 3), 3 -> ice (2), 5 -> orb (4), 7 -> fire,
    /// 9 -> ice, 11 -> ritual (5) with ai[3] = -1; the teleport
    /// steps (even) keep the ring.
    #[test]
    fn the_classic_attack_table_cycles() {
        let env = env_at(1000.0, 0.0);
        for (step, want_ai0) in [
            (1.0, 3.0),
            (3.0, 2.0),
            (5.0, 4.0),
            (7.0, 3.0),
            (9.0, 2.0),
            (11.0, 5.0),
        ] {
            let mut s = boss();
            s.local_ai0 = 1.0;
            s.ai3 = step;
            s.ai1 = 39.0; // the ++ hits 40
            let mut fx = CultistEffects::default();
            let mut rng = UnifiedRandom::new(3);
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            assert_eq!(s.ai0, want_ai0, "step {step}");
            assert_eq!(s.ai1, 0.0);
            if step == 11.0 {
                assert_eq!(s.ai3, -1.0);
            }
        }
    }

    /// `:65562-65574` — the expert doom roll draws Next(maxValue)
    /// BEFORE the num13 tests: on a teleport step (num13 == 0) the
    /// draw is consumed and DISCARDED. maxValue drops to 4 below
    /// lifeMax/3 and 3 below lifeMax/4 (INTEGER bands).
    #[test]
    fn the_expert_doom_roll_is_a_discarded_draw_on_teleport_steps() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai3 = 0.0; // a teleport step, num13 == 0
        s.ai1 = 39.0;
        s.life = CULTIST_LIFE_MAX / 4 - 1; // maxValue = 3
        let mut env = env_at(1000.0, 0.0);
        env.expert = true;
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = UnifiedRandom::new(11);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        // The head gate, then the doom roll — both consumed.
        mirror_head_gate(&mut mirror);
        let _ = mirror.next_max(3);
        assert_eq!(rng, mirror);
        assert_eq!(s.ai0, 1.0, "the teleport still fired (num13 == 0 rejects the doom)");
    }

    /// `:65562-65574` — the expert Ancient-Doom `maxValue` tiers: 6 at/above
    /// `lifeMax / 3`, 4 below it, 3 below `lifeMax / 4` (INTEGER bands, strict
    /// `<`). `Next(maxValue) == 0` iff the sample is below `1 / maxValue`.
    /// Seed 15's doom sample is 0.2186 (in `[1/6, 1/4)`) and seed 5's is
    /// 0.2844 (in `[1/4, 1/3)`), so every tier is distinguishable: a constant
    /// maxValue (or a `<=` boundary) flips at least one state (c9875).
    #[test]
    fn the_expert_doom_max_value_tiers_pin_the_life_bands() {
        let mut env = env_at(1000.0, 0.0);
        env.expert = true;
        // ai3 = 1 is the expert half-hp fireball (num13 = 1, not 0/4/5): a
        // zero doom roll enters state 8, otherwise state 3.
        for (seed, life, want_ai0) in [
            (15, CULTIST_LIFE_MAX / 3, 3.0),     // == lifeMax/3: max 6, roll 1
            (15, CULTIST_LIFE_MAX / 3 - 1, 8.0), // below: max 4, roll 0 -> doom
            (5, CULTIST_LIFE_MAX / 4, 3.0),      // == lifeMax/4: max 4, roll 1
            (5, CULTIST_LIFE_MAX / 4 - 1, 8.0),  // below: max 3, roll 0 -> doom
        ] {
            let mut s = boss();
            s.local_ai0 = 1.0;
            s.ai3 = 1.0;
            s.ai1 = 39.0; // the ++ hits 40 (the attack step)
            s.life = life;
            let mut fx = CultistEffects::default();
            let mut rng = UnifiedRandom::new(seed);
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            assert_eq!(s.ai0, want_ai0, "seed {seed} life {life}");
            assert_eq!(s.ai1, 0.0, "the attack hand-off reset the timer");
        }
    }

    /// `:65577-65617` — the solo teleport: num14 =
    /// Ceiling(dist-to-(player-100up) / 50), ai[1] = 2*num14, the
    /// destination is player.Center + (0,-200) (the count==1 ring
    /// vector), the velocity is that delta / num14, and the boss
    /// back-steps one velocity (whoAmI >= whoAmI).
    #[test]
    fn the_solo_teleport_ring_backsteps_the_boss() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai1 = 39.0;
        // Boss centre (12, 25); player (12, -475): the num14 aim
        // point is (12, -575), delta (0, -600), num14 = 12. The RING
        // destination is player + (0,-200) = (12, -675): delta
        // (0, -700), velocity (0, -700/12).
        let env = env_at(12.0, -475.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(5);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(s.ai0, 1.0);
        assert_eq!(s.ai1, 24.0);
        assert_eq!(s.vx, 0.0);
        assert!((s.vy - (-700.0f32 / 12.0)).abs() < 1e-4);
        assert!((s.y - (700.0f32 / 12.0)).abs() < 1e-4, "position -= velocity back-step");
    }

    /// `:65676-65736` — the ice mist: the boss fires ONE 464 at
    /// ai[1] == 4 with the classic damage 35 and NO RNG; the state
    /// ends at 4 + 120 = 124.
    #[test]
    fn the_ice_mist_fires_at_four_and_ends_at_124() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 2.0;
        s.ai1 = 3.0; // the ++ hits 4 AFTER the fire check — no shot
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(9);
        let mut mirror = UnifiedRandom::new(9);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "the head gate only — the 464 draws nothing");
        assert!(fx.projectiles.is_empty(), "the fire check reads the PRE-increment timer");
        // Next tick ai[1] == 4: the shot fires.
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(fx.projectiles.len(), 1);
        let p = fx.projectiles[0];
        assert_eq!(p.proj_type, 464);
        assert_eq!(p.damage, 35);
        assert_eq!(p.ai1, 1.0);
        assert!((p.vx - 4.0).abs() < 1e-4 && p.vy.abs() < 1e-4);
        // Run to the end: 124 total ticks in the state.
        while s.ai0 == 2.0 {
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        }
        assert_eq!(s.ai1, 0.0);
        assert_eq!(s.ai3, 1.0, "the cycle counter advanced");
    }

    /// `:65745-65806` — the fireball volley: 3 shots (num2 = 18,
    /// num3 = 3) at ai[1] = 4, 22, 40; each boss 467 consumes 3
    /// draws; the state ends at 4 + 54 = 58.
    #[test]
    fn the_fireball_volley_consumes_three_draws_per_shot() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 3.0;
        s.ai1 = 4.0;
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(13);
        let mut mirror = UnifiedRandom::new(13);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        // The shot: NextDouble (speed), then the two rotation draws.
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        assert_eq!(rng, mirror);
        assert_eq!(fx.projectiles.len(), 1);
        assert_eq!(fx.projectiles[0].proj_type, 467);
        assert_eq!(fx.projectiles[0].damage, 30);
        let mut shots = 1;
        while s.ai0 == 3.0 {
            let before = fx.projectiles.len();
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            // Every tick draws the head gate (`ai[0] != -1`), and every shot
            // tick pays the 3 fireball draws (`:65800-65802`): NextDouble
            // speed + the two RotatedByRandom draws — shots #2 and #3 too
            // (c9876).
            mirror_head_gate(&mut mirror);
            if fx.projectiles.len() > before {
                let _ = mirror.next_double();
                let _ = mirror.next_double();
                let _ = mirror.next_double();
                let shot = *fx.projectiles.last().unwrap();
                assert_eq!(shot.proj_type, 467);
                assert_eq!(shot.damage, 30);
                shots += 1;
            }
            assert_eq!(rng, mirror, "head gate + 3 draws per shot, every tick");
        }
        assert_eq!(shots, 3);
    }

    /// `:65707` + `Utils.cs:1777-1780` — a clone fireball is 3 draws
    /// (speed, rot-left, rot-right) and the spawn offset uses the
    /// BOSS's direction, not the clone's.
    #[test]
    fn the_clone_fireball_uses_the_boss_direction_and_three_draws() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 2.0;
        s.ai1 = 4.0;
        s.direction = -1; // the boss faces LEFT
        let mut clone = CultistClone {
            who_am_i: 1,
            x: 500.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 2.0,
            ai1: 4.0,
            local_ai1: 1.0,
            direction: 1,
            sprite_direction: 1,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active: true,
        };
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(17);
        let mut mirror = UnifiedRandom::new(17);
        cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        assert_eq!(rng, mirror, "the clone's 3 draws, then the boss's zero-draw 464");
        assert_eq!(fx.projectiles.len(), 2);
        let clone_shot = fx.projectiles[0];
        assert_eq!(clone_shot.proj_type, 468);
        assert_eq!(clone_shot.damage, 18);
        // The clone centre is (512, 25); the offset is boss.direction
        // * 30 = -30 -> x = 482 (NOT 542).
        assert_eq!(clone_shot.x, 482.0);
        assert_eq!(clone_shot.y, 37.0);
        assert_eq!(fx.projectiles[1].proj_type, 464);
    }

    /// `:65896-65954` — the ritual summon at ai[1] == 30: the
    /// generation increments, 2 clones spawn (num27 cap), the 490
    /// request fires, the boss jumps to the antipodal slot (the
    /// INTEGER-half flip), and the spawn Y carries the INTEGER
    /// height/2 = 25.
    #[test]
    fn the_ritual_summons_two_clones_and_jumps_antipodal() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 5.0;
        s.ai1 = 30.0;
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(19);
        let mut mirror = UnifiedRandom::new(19);
        let (old_x, old_y) = (s.x, s.y);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "the ritual summon draws NO RNG");
        assert_eq!(s.local_ai1, 1.0);
        assert_eq!(fx.clone_spawns.len(), 2, "num27 = 6 - 0 capped at 2");
        assert!(fx.ritual_spawn.is_some());
        for spawn in &fx.clone_spawns {
            assert_eq!(spawn.owner, 0.0);
            assert_eq!(spawn.local_ai1, 1.0);
        }
        // `:65928-65939` — the two new clones at ring slots 1 and 2
        // (idx 0 is the antipodal target): (int)(12 + 155.88) = 167 and
        // (int)(12 - 155.88) = -143 (trunc toward zero), Y = 25 + 90 + 25
        // = 140 (the INTEGER height/2 = 25). `:65949` — the 490 request at
        // the boss Center (12, 25).
        assert_eq!((fx.clone_spawns[0].x, fx.clone_spawns[0].y), (167, 140));
        assert_eq!((fx.clone_spawns[1].x, fx.clone_spawns[1].y), (-143, 140));
        assert_eq!(fx.ritual_spawn, Some((12.0, 25.0)));
        // num28 = 3; the player at +X makes idx 1 the nearest slot
        // (angle PI/6 -> the +X side); 1 >= num28/2 (INTEGER 1) ->
        // the antipodal flip SUBTRACTS: num30 = 0 (the -Y slot).
        // The boss jumped by that slot's spun (180, 0) offset: slot 0's
        // angle -PI/2 spins (180, 0) to (0, -180), so the FLOAT Center
        // setter yields position (0, -180) (X differs only by the
        // cos(-PI/2) f32 rounding, ~1e-6).
        let moved = s.x != old_x || s.y != old_y;
        assert!(moved, "the boss jumped to the antipodal ring slot");
        assert!(s.x.abs() < 1e-4, "slot 0 X stays at 0");
        assert_eq!(s.y, -180.0, "slot 0 spins (180,0) by -PI/2 -> (0,-180)");
        assert_eq!(s.alpha, 255);
        assert!(s.dont_take_damage && !s.chaseable);
    }

    /// `:65315-65362` — the ritual-window purge: justHit in
    /// [120, 420) resets the boss, advances ai[3], kills up to 10
    /// clones (classic) and cancels the ritual.
    #[test]
    fn the_ritual_window_purge_kills_clones_and_cancels() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.local_ai1 = 2.0;
        s.ai0 = 5.0;
        s.ai1 = 200.0;
        s.just_hit = true;
        let mut clones: Vec<CultistClone> = (0..3)
            .map(|i| CultistClone {
                who_am_i: i + 1,
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                ai0: 5.0,
                ai1: 200.0,
                local_ai1: if i == 2 { 1.0 } else { 2.0 },
                direction: 1,
                sprite_direction: 1,
                life: CLONE_LIFE_MAX,
                net_update: false,
                active: true,
            })
            .collect();
        let mut env = env_at(1000.0, 25.0);
        // The ritual cancel fires only for a LIVE tracked ritual (`:65357`
        // `TryGetActive(490)`), modelled by `env.ritual_center = Some`.
        env.ritual_center = Some((1000.0, 25.0));
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(23);
        cultist_ai_step(&mut s, &env, &mut clones, &mut fx, &mut rng);
        assert_eq!(s.ai0, 0.0);
        assert_eq!(s.ai3, 1.0);
        assert!(fx.ritual_cancel);
        assert_eq!(fx.killed_clones.len(), 3);
        assert!(clones.iter().all(|c| !c.active && c.life == 0));
        // a04-s013-5 — the BUDGET: both arms decrement the SAME num9, the
        // foreach has no break, so the first num9 slots die (whichever
        // generation they carry) and the tail survives. Classic num9 = 10.
        let make = |i: usize, generation: f32| CultistClone {
            who_am_i: i as i32 + 1,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 5.0,
            ai1: 200.0,
            local_ai1: generation,
            direction: 1,
            sprite_direction: 1,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active: true,
        };
        let mut many: Vec<CultistClone> = (0..12)
            .map(|i| make(i, if i % 2 == 0 { 2.0 } else { 1.0 }))
            .collect();
        let mut s2 = boss();
        s2.local_ai0 = 1.0;
        s2.local_ai1 = 2.0;
        s2.ai0 = 5.0;
        s2.ai1 = 200.0;
        s2.just_hit = true;
        let mut fx2 = CultistEffects::default();
        let mut rng2 = UnifiedRandom::new(23);
        cultist_ai_step(&mut s2, &env, &mut many, &mut fx2, &mut rng2);
        assert_eq!(fx2.killed_clones.len(), 10, "the classic budget stops at 10");
        assert!(many[..10].iter().all(|c| !c.active && c.life == 0));
        assert!(
            many[10..].iter().all(|c| c.active && c.life == CLONE_LIFE_MAX),
            "the tail past the budget survives"
        );
        // The expert cap is 3 (`:65331-65334`).
        let mut four: Vec<CultistClone> = (0..4).map(|i| make(i, 2.0)).collect();
        let mut env_expert = env;
        env_expert.expert = true;
        let mut s3 = boss();
        s3.local_ai0 = 1.0;
        s3.local_ai1 = 2.0;
        s3.ai0 = 5.0;
        s3.ai1 = 200.0;
        s3.just_hit = true;
        let mut fx3 = CultistEffects::default();
        let mut rng3 = UnifiedRandom::new(23);
        cultist_ai_step(&mut s3, &env_expert, &mut four, &mut fx3, &mut rng3);
        assert_eq!(fx3.killed_clones.len(), 3, "the expert budget is 3");
        assert!(four[3].active && four[3].life == CLONE_LIFE_MAX, "the 4th survives");
    }

    /// `:65281-65314` — a clone mirrors the boss's ai[0]/ai[1]; an
    /// orphan clone despawns and RETURNS (no tail writes); a hit
    /// clone in state 5 pops and interrupts the boss.
    #[test]
    fn the_clone_mirror_orphan_and_pop() {
        let mut s = boss();
        s.npc_type = 440;
        s.def_defense = CLONE_DEF_DEFENSE;
        s.life = CLONE_LIFE_MAX;
        s.life_max = CLONE_LIFE_MAX;
        s.local_ai0 = 1.0;
        s.ai3 = 0.0; // the owner slot
        let mut env = env_at(1000.0, 25.0);
        env.boss_ai0 = 3.0;
        env.boss_ai1 = 17.0;
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(29);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(s.ai0, 3.0);
        assert_eq!(s.ai3, 0.0, "the tail restored the owner slot");
        assert!(s.dont_take_damage && !s.chaseable, "the non-5 mirror sets both flags");
        // The pop.
        env.boss_ai0 = 5.0;
        s.just_hit = true;
        let mut fx = CultistEffects::default();
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(s.life, 0);
        assert!(fx.boss_interrupt);
        // The orphan: a FRESH clone state (default tail flags) with no boss
        // -> despawn + early return (`:65283-65288`): no boss mirror, no
        // state-5 fade, no tail flag writes. If the early return were
        // missing, state 5 would tick ai[1] 17 -> 18, write alpha and the
        // tail flags, failing these asserts (c9879).
        let mut s2 = boss();
        s2.npc_type = 440;
        s2.def_defense = CLONE_DEF_DEFENSE;
        s2.life = CLONE_LIFE_MAX;
        s2.life_max = CLONE_LIFE_MAX;
        s2.local_ai0 = 1.0;
        s2.ai0 = 5.0;
        s2.ai1 = 17.0;
        s2.ai3 = 0.0;
        env.boss_present = false;
        let mut fx = CultistEffects::default();
        let mut rng2 = UnifiedRandom::new(29);
        let out = cultist_ai_step(&mut s2, &env, &mut [], &mut fx, &mut rng2);
        assert!(out.despawn);
        assert_eq!(s2.life, 0);
        assert_eq!(s2.ai0, 5.0, "the orphan returns before the boss mirror");
        assert_eq!(s2.ai1, 17.0, "no state-5 timer tick");
        assert_eq!(s2.local_ai2, 0.0, "no state-5 pose write");
        assert_eq!(s2.alpha, 0, "no fade-out alpha write");
        assert!(!s2.dont_take_damage && s2.chaseable, "no tail flag writes");
        assert_eq!(out.target_closest_calls, 0);
        assert!(!out.net_update);
    }

    /// `:65372-65395` — the dead-player despawn kills the clones and
    /// does NOT return: the state chain still runs (the fall-through
    /// trap).
    #[test]
    fn the_despawn_arm_falls_through() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 6.0;
        s.ai1 = 119.0;
        let mut env = env_at(1000.0, 25.0);
        env.player_dead = true;
        let mut clone = CultistClone {
            who_am_i: 1,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 6.0,
            ai1: 119.0,
            local_ai1: 1.0,
            direction: 1,
            sprite_direction: 1,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active: true,
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(31);
        let out = cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        assert!(out.despawn);
        assert_eq!(s.life, 0);
        assert!(!clone.active);
        // The state-6 arm still ran: 119 + 1 >= 120 -> the reset.
        assert_eq!(s.ai0, 0.0);
        assert_eq!(s.ai3, 1.0);
    }

    /// `:66036-66048` - the post-purge pause runs 120 ticks then
    /// advances the cycle.
    #[test]
    fn the_post_purge_pause_runs_120_ticks() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 6.0;
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(37);
        for _ in 0..119 {
            cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            assert_eq!(s.ai0, 6.0);
        }
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(s.ai0, 0.0);
        assert_eq!(s.ai3, 1.0);
        assert_eq!(s.local_ai2, 13.0);
    }

    /// The deferred-state seam: state 4 (lightning orb) and state 7
    /// (ancient light) are FULLY LANDED (their arms run and tick the
    /// timer), while state 8 (ancient doom) still reports on
    /// `CultistOut::deferred_state` — only its 523 tile-scan is skipped.
    #[test]
    fn the_deferred_states_are_reported() {
        for state in [4.0f32, 7.0] {
            let mut s = boss();
            s.local_ai0 = 1.0;
            s.ai0 = state;
            let env = env_at(1000.0, 25.0);
            let mut fx = CultistEffects::default();
            let mut rng = UnifiedRandom::new(41);
            let out = cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
            assert_eq!(out.deferred_state, None, "state {state} is landed");
            assert_eq!(s.ai1, 1.0, "the landed arm ticks its timer");
        }
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(41);
        let out = cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        assert_eq!(out.deferred_state, Some(8.0));
        assert_eq!(s.ai1, 1.0, "the deferred arm still ticks its timer");
    }

    /// A [`CultistTileProbe`] that reports every tile clear — the scan's
    /// first accepted attempt wins.
    struct ClearTiles;
    impl CultistTileProbe for ClearTiles {
        fn tile_nactive(&self, _x: i32, _y: i32) -> bool {
            false
        }
        fn solid_tiles(&self, _x0: i32, _x1: i32, _y0: i32, _y1: i32) -> bool {
            false
        }
    }

    /// `:66156-66192` — state 8 with a tile probe runs the 523 scan: one
    /// `Next(px-20, px+21)` / `Next(py-20, py+21)` pair per attempt until a
    /// clear tile is accepted, then one 523 request. `NewNPC(... 523, 0,
    /// whoAmI)` (`:66185`) puts `whoAmI` in **ai0** (the 5th arg is `Start`),
    /// which the aiStyle-101 anchor reads (`NPC.cs:40515`); ai1 stays 0.
    #[test]
    fn the_ancient_doom_scan_uses_the_tile_probe() {
        let mut s = boss();
        s.who_am_i = 7;
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        s.ai1 = 4.0; // (ai1 - 4) % num7 == 0 -> the scan tick
        let env = env_at(1000.0, 25.0);
        let probe = ClearTiles;
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: Some(&probe),
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(47);
        let mut head = UnifiedRandom::new(47);
        let out = cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        mirror_head_gate(&mut head);
        assert_ne!(rng, head, "the scan consumed its tile draws");
        assert_eq!(fx.npc_spawns.len(), 1, "one 523 request (num50 = 1)");
        let doom = fx.npc_spawns[0];
        assert_eq!(doom.npc_type, 523);
        assert_eq!(doom.ai0, 7.0, "ai0 = whoAmI (`:66185`)");
        assert_eq!(doom.ai1, 0.0, "ai1 stays 0 (the growth counter)");
        assert_eq!((doom.x - 8) % 16, 0, "num58 * 16 + 8");
        assert_eq!((doom.y - 8) % 16, 0, "num59 * 16 + 8");
        assert_eq!(out.deferred_state, None, "the scan ran");
    }

    /// `:66165-66170` — the >2000-px gate sets `flag6` and skips every
    /// scan draw (no spawns, zero draws) even with a probe supplied.
    #[test]
    fn the_ancient_doom_scan_skips_draws_beyond_2000_pixels() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        s.ai1 = 4.0;
        let env = env_at(10_000.0, 25.0);
        let probe = ClearTiles;
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: Some(&probe),
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(47);
        let mut head = UnifiedRandom::new(47);
        let out = cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        mirror_head_gate(&mut head);
        assert_eq!(rng, head, "the >2000-px gate draws nothing");
        assert!(fx.npc_spawns.is_empty());
        assert_eq!(out.deferred_state, None, "the probe ran (the scan gated itself)");
    }

    /// A scripted state-8 probe: rejects the first `nactive_left` `nactive`
    /// queries and the first `solid_left` `SolidTiles` queries, then reports
    /// clear, counting every query. Exercises the 7-tile player / 3-tile self
    /// exclusion boxes (`:66176`), the `nactive` rejection (`:66178`) and the
    /// 2-tile `SolidTiles` rejection (`:66179`) (c9880).
    struct RejectFirst {
        nactive_left: std::cell::Cell<usize>,
        solid_left: std::cell::Cell<usize>,
        nactive_calls: std::cell::Cell<usize>,
        solid_calls: std::cell::Cell<usize>,
    }

    impl CultistTileProbe for RejectFirst {
        fn tile_nactive(&self, _x: i32, _y: i32) -> bool {
            self.nactive_calls.set(self.nactive_calls.get() + 1);
            let left = self.nactive_left.get();
            if left > 0 {
                self.nactive_left.set(left - 1);
                true
            } else {
                false
            }
        }
        fn solid_tiles(&self, _x0: i32, _x1: i32, _y0: i32, _y1: i32) -> bool {
            self.solid_calls.set(self.solid_calls.get() + 1);
            let left = self.solid_left.get();
            if left > 0 {
                self.solid_left.set(left - 1);
                true
            } else {
                false
            }
        }
    }

    /// Audit-4 c9880 — the rejecting path of the state-8 523 scan: every
    /// discarded attempt still consumes its two `NextRange` draws
    /// (`:66173-66175`); exclusion hits skip the probes, the first 2
    /// `nactive` hits and the first 3 `SolidTiles` hits reject, and the
    /// accepted attempt's mirrored pair gives the exact `num58 * 16 + 8` /
    /// `num59 * 16 + 8` spawn coordinates.
    #[test]
    fn the_ancient_doom_scan_rejects_exclusions_and_probe_hits() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        s.ai1 = 4.0;
        let env = env_at(1000.0, 25.0);
        let seed = 47;
        let probe = RejectFirst {
            nactive_left: std::cell::Cell::new(2),
            solid_left: std::cell::Cell::new(3),
            nactive_calls: std::cell::Cell::new(0),
            solid_calls: std::cell::Cell::new(0),
        };
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: Some(&probe),
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(seed);
        let out = cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        assert_eq!(fx.npc_spawns.len(), 1, "exactly one 523 once a tile passes");
        let doom = fx.npc_spawns[0];
        assert_eq!(doom.npc_type, 523);

        // Replay the C# scan from the same seed.
        let mut m = UnifiedRandom::new(seed);
        mirror_head_gate(&mut m);
        let (px, py) = (tile_coord(1000.0), tile_coord(25.0));
        let (bx, by) = (tile_coord(12.0), tile_coord(25.0));
        let mut na_left = 2usize;
        let mut sol_left = 3usize;
        let mut attempts = 0usize;
        let (want_x, want_y) = loop {
            attempts += 1;
            assert!(attempts <= 100, "the scripted scan must accept in time");
            let n58 = m.next_range(px - 20, px + 21);
            let n59 = m.next_range(py - 20, py + 21);
            let in_player =
                n59 >= py - 7 && n59 <= py + 7 && n58 >= px - 7 && n58 <= px + 7;
            let in_self = n59 >= by - 3 && n59 <= by + 3 && n58 >= bx - 3 && n58 <= bx + 3;
            if in_player || in_self {
                continue;
            }
            if na_left > 0 {
                na_left -= 1;
                continue;
            }
            if sol_left > 0 {
                sol_left -= 1;
                continue;
            }
            break (n58 * 16 + 8, n59 * 16 + 8);
        };
        assert_eq!(rng, m, "two NextRange draws per attempt, rejected ones included");
        assert_eq!((doom.x, doom.y), (want_x, want_y));
        assert!(attempts >= 6, "at least 2 nactive + 3 solid rejections");
        // The mirrored loop above calls `nactive` on every non-excluded
        // attempt: 2 rejecting + the 3 solid-rejected + the accepted one.
        // `SolidTiles` runs only after `nactive` returns false, so it sees
        // the 3 rejecting + the accepted one.
        assert_eq!(probe.nactive_calls.get(), 6, "2 nactive + 3 solid + 1 clear");
        assert_eq!(probe.solid_calls.get(), 4, "3 rejecting + 1 clear query");
        assert_eq!(out.deferred_state, None);
    }

    /// A state-8 probe whose `nactive` is always true: the 100-attempt cap
    /// (`:66171`) ends each scan with 200 draws and no spawn.
    struct AlwaysActive;

    impl CultistTileProbe for AlwaysActive {
        fn tile_nactive(&self, _x: i32, _y: i32) -> bool {
            true
        }
        fn solid_tiles(&self, _x0: i32, _x1: i32, _y0: i32, _y1: i32) -> bool {
            false
        }
    }

    /// Audit-4 c9880 — the exact `num57 < 100` cap: 100 attempts consume
    /// 100 `Next(px-20, px+21)` + 100 `Next(py-20, py+21)` draws and leave the
    /// scan without a spawn.
    #[test]
    fn the_ancient_doom_scan_caps_at_100_attempts() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        s.ai1 = 4.0;
        let env = env_at(1000.0, 25.0);
        let probe = AlwaysActive;
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: Some(&probe),
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(47);
        let out = cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        assert!(fx.npc_spawns.is_empty(), "no accepted tile in 100 attempts");
        assert_eq!(s.ai1, 5.0, "the timer still advanced");
        assert_eq!(out.deferred_state, None);
        let mut m = UnifiedRandom::new(47);
        mirror_head_gate(&mut m);
        let (px, py) = (tile_coord(1000.0), tile_coord(25.0));
        for _ in 0..100 {
            let _ = m.next_range(px - 20, px + 21);
            let _ = m.next_range(py - 20, py + 21);
        }
        assert_eq!(rng, m, "100 attempts x 2 NextRange draws");
    }

    /// a04-s011-7 — the case-29 pitch gate: `sound_plays == false` skips
    /// the pitch draws while the `Next(1000)` / style pick stay in the
    /// stream; the default carrier keeps the fold-open draw.
    #[test]
    fn the_sound_gate_can_suppress_the_pitch_draws() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        let env = env_at(1000.0, 0.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = UnifiedRandom::new(7);
        let extra = CultistExtra {
            sound_plays: false,
            zombie_busy: 0,
            tile_probe: None,
        };
        for _ in 0..5000 {
            s.ai1 = 0.0; // hold the idle timer under 40 (no attack draws)
            cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
            if mirror.next_max(1000) == 0 {
                let _ = mirror.next_range(88, 92); // the style pick is still paid
            }
        }
        assert_eq!(rng, mirror, "no case-29 pitch draw");
    }

    /// Audit-4 c9844/c9851/c9852 — the per-style `SoundInstanceZombie`
    /// Playing gate (`LegacySoundPlayer.cs:1041-1048`): a busy style 89 slot
    /// suppresses the latch's pitch draw and queues no moan; a free slot
    /// pays the pitch and queues the pre-pitched play.
    #[test]
    fn the_busy_style_slot_suppresses_the_case29_pitch() {
        let env = env_at(1000.0, 0.0);
        // Busy style 89: the latch pitch is skipped, no moan queued.
        let mut s = boss();
        s.ai0 = -1.0; // skip the head gate to isolate the latch
        s.ai1 = 0.0;
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(7);
        let mirror = UnifiedRandom::new(7);
        let extra_busy = CultistExtra {
            sound_plays: true,
            zombie_busy: 2, // bit 1 = style 89
            tile_probe: None,
        };
        cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra_busy);
        assert_eq!(rng, mirror, "busy style 89 suppresses the latch pitch");
        assert!(fx.moans.is_empty(), "no moan queued for a busy slot");
        // Free slot: one pitch draw and one style-89 moan with that pitch.
        let mut s2 = boss();
        s2.ai0 = -1.0;
        s2.ai1 = 0.0;
        let mut fx2 = CultistEffects::default();
        let mut rng2 = UnifiedRandom::new(7);
        let mut mirror2 = UnifiedRandom::new(7);
        let extra_free = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: None,
        };
        cultist_ai_step_with_extra(&mut s2, &env, &mut [], &mut fx2, &mut rng2, extra_free);
        let want_pitch = mirror2.next_range(-10, 11);
        assert_eq!(rng2, mirror2, "a free style-89 slot pays the pitch draw");
        assert_eq!(fx2.moans.len(), 1);
        assert_eq!(fx2.moans[0].style, 89);
        assert_eq!(fx2.moans[0].pitch, want_pitch);
    }

    /// Audit-4 c9872/c9873 — the head gate's case-29 pitch draw is gated by
    /// the picked style's Playing slot (`LegacySoundPlayer.cs:1041-1048`).
    /// Seed 146 rolls `Next(1000) == 0` and picks style 90; seed 3758 rolls 0
    /// and picks style 89 (the first-tick latch's style), so the same-tick
    /// latch `PlaySound(29, .., 89)` (`:65399`) must skip its pitch once the
    /// head gate started that instance.
    #[test]
    fn the_head_gate_pitch_draw_follows_the_picked_slots_playing_state() {
        let env = env_at(1000.0, 0.0);
        // (a) Seed 146: picked style 90 is already busy -> only the style
        // pick is drawn (and the busy style-89 latch draws nothing).
        let mut probe = UnifiedRandom::new(146);
        assert_eq!(probe.next_max(1000), 0);
        assert_eq!(probe.next_range(88, 92), 90);
        let mut s = boss();
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(146);
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 4 | 2, // styles 90 and 89 busy
            tile_probe: None,
        };
        cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        let mut m = UnifiedRandom::new(146);
        let mut busy = 4u8 | 2;
        mirror_head_gate_busy(&mut m, &mut busy, true);
        assert_eq!(rng, m, "busy picked style: style pick paid, pitch skipped");
        assert!(fx.moans.is_empty());

        // (b) Seed 146 with style 90 free: style pick + pitch, one style-90
        // moan carrying the drawn pitch.
        let mut s = boss();
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(146);
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 2, // only the style-89 latch slot is busy
            tile_probe: None,
        };
        cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        let mut m = UnifiedRandom::new(146);
        let mut busy = 2u8;
        mirror_head_gate_busy(&mut m, &mut busy, true);
        assert_eq!(rng, m, "free picked style pays the pitch draw");
        assert_eq!(fx.moans.len(), 1);
        assert_eq!(fx.moans[0].style, 90);

        // (c) Seed 3758: the head gate picks style 89 and starts that slot;
        // the same-tick latch `PlaySound(29, 89)` sees Playing and skips its
        // pitch draw (one pitch draw total).
        let mut probe = UnifiedRandom::new(3758);
        assert_eq!(probe.next_max(1000), 0);
        assert_eq!(probe.next_range(88, 92), 89);
        let mut s = boss();
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(3758);
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: None,
        };
        cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        let mut m = UnifiedRandom::new(3758);
        let mut busy = 0u8;
        mirror_head_gate_busy(&mut m, &mut busy, true);
        assert_eq!(rng, m, "head pitch only; the latch's same-style pitch is skipped");
        assert_eq!(fx.moans.len(), 1);
        assert_eq!(fx.moans[0].style, 89);
    }

    /// a04-s013-4 — state 4's tick-20 spawn gate (`:65830-65867`): the
    /// clones' one 468 each, then the single 465 at `Center - (0, 100)`
    /// with the `GetAttackDamage_ForProjectiles(45, 30)` roll (45 classic)
    /// and NO draw of its own (not compiled/run here — a04-s013-8).
    #[test]
    fn w4_c1_the_orb_state_spawns_the_465_at_tick_20() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 4.0;
        s.ai1 = 20.0; // the arm's `ai[1] == 20f` gate reads the PRE-increment value
        let mut clone = CultistClone {
            who_am_i: 1,
            x: 500.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 4.0,
            ai1: 20.0,
            local_ai1: 1.0,
            direction: 1,
            sprite_direction: 1,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active: true,
        };
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(41);
        let mut mirror = UnifiedRandom::new(41);
        cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        // The clone's 3 draws (speed + the two rotation draws).
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        assert_eq!(rng, mirror, "the 465 draws nothing of its own");
        assert_eq!(fx.projectiles.len(), 2, "one clone 468 + the boss 465");
        assert_eq!(fx.projectiles[0].proj_type, 468);
        let orb = fx.projectiles[1];
        assert_eq!(orb.proj_type, 465);
        assert_eq!(orb.damage, 45, "GetAttackDamage_ForProjectiles(45, 30) classic");
        // The boss box is 24x50 at (0,0): the centre is (12, 25).
        assert_eq!(orb.x, 12.0);
        assert_eq!(orb.y, -75.0, "Center.Y - 100");
    }

    /// a04-s013-4 — state 7's five-spoke 522 fan (`:66110-66118`; `NextFloat` at `:66114`): shot #1
    /// spawns no clone fan, the boss emits five `AncientLight` requests and
    /// each spoke spends exactly one `NextFloat` (the ai1 phase).
    #[test]
    fn w4_c1_the_ancient_light_spawns_five_522s() {
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 7.0;
        s.ai1 = 4.0; // (ai1 - 4) % num5 == 0 -> shot #1 (index 0)
        let env = env_at(1000.0, 25.0);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(43);
        let mut mirror = UnifiedRandom::new(43);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        for _ in 0..5 {
            let _ = mirror.next_float();
        }
        assert_eq!(rng, mirror, "five NextFloat, one per spoke");
        assert_eq!(fx.npc_spawns.len(), 5, "the 5-spoke fan");
        assert!(fx.npc_spawns.iter().all(|n| n.npc_type == 522));
        assert!(fx.projectiles.is_empty(), "shot #1 has no clone fan");
    }

    /// Audit-4 c9870/c9871 — on a For-the-Worthy world `NPC.NewNPC` consumes
    /// `Main.rand.Next(3)` INSIDE each spawn call (`NPC.cs:81731`), so the
    /// stream is interleaved: state 7 is `[NextFloat, Next(3)] x 5`
    /// (`:66114-66115`) and state 8 is `[Next(x), Next(y), Next(3)]` per
    /// accepted scan attempt (`:66174-66185`). The `wants_npc_spawn` drain
    /// skips the already-paid 522/523 requests.
    #[test]
    fn the_ftw_new_npc_roll_is_interleaved_with_the_state7_and_state8_draws() {
        // State 7: five spokes, each NextFloat then the spawn's Next(3).
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 7.0;
        s.ai1 = 4.0;
        let mut env = env_at(1000.0, 25.0);
        env.get_good_world = true;
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(43);
        let mut mirror = UnifiedRandom::new(43);
        cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        for _ in 0..5 {
            let _ = mirror.next_float();
            let _ = mirror.next_max(3); // the NewNPC roll before the next spoke
        }
        assert_eq!(rng, mirror, "state 7: NextFloat, Next(3) per spoke");
        assert_eq!(fx.npc_spawns.len(), 5);
        // Non-FTW: no NewNPC roll (the drain's FOR_THE_WORTHY roll is a no-op).
        let mut s_off = boss();
        s_off.local_ai0 = 1.0;
        s_off.ai0 = 7.0;
        s_off.ai1 = 4.0;
        let env_off = env_at(1000.0, 25.0);
        let mut fx_off = CultistEffects::default();
        let mut rng_off = UnifiedRandom::new(43);
        cultist_ai_step(&mut s_off, &env_off, &mut [], &mut fx_off, &mut rng_off);
        let mut m_off = UnifiedRandom::new(43);
        mirror_head_gate(&mut m_off);
        for _ in 0..5 {
            let _ = m_off.next_float();
        }
        assert_eq!(rng_off, m_off, "classic: five NextFloat only");

        // State 8: one accepted attempt on the clear probe: the tile pair,
        // then the spawn's Next(3).
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        s.ai1 = 4.0;
        let probe = ClearTiles;
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: Some(&probe),
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(47);
        let mut mirror = UnifiedRandom::new(47);
        cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        mirror_head_gate(&mut mirror);
        // Exclusion hits (`:66176`) draw a fresh pair and never reach the
        // probe, so replay the 7-tile player / 3-tile self boxes until the
        // first non-excluded pair, then the accepted 523's Next(3).
        let (px, py) = (tile_coord(1000.0), tile_coord(25.0));
        let (bx, by) = (tile_coord(0.0), tile_coord(0.0));
        let (want_x, want_y) = loop {
            let n58 = mirror.next_range(px - 20, px + 21);
            let n59 = mirror.next_range(py - 20, py + 21);
            let in_player =
                n59 >= py - 7 && n59 <= py + 7 && n58 >= px - 7 && n58 <= px + 7;
            let in_self = n59 >= by - 3 && n59 <= by + 3 && n58 >= bx - 3 && n58 <= bx + 3;
            if in_player || in_self {
                continue;
            }
            break (n58 * 16 + 8, n59 * 16 + 8);
        };
        let _ = mirror.next_max(3); // the accepted 523's NewNPC roll
        assert_eq!(rng, mirror, "state 8: tile pair(s), then Next(3)");
        assert_eq!(fx.npc_spawns.len(), 1);
        assert_eq!(fx.npc_spawns[0].npc_type, 523);
        assert_eq!((fx.npc_spawns[0].x, fx.npc_spawns[0].y), (want_x, want_y));
    }

    /// The scripted run is seed-sensitive: the same seed replays
    /// byte-identically, while a DIFFERENT seed ends in a different
    /// stream state and the run provably consumed draws (a04-s013-6: the
    /// old same-seed-only comparison was a tautology — it could not fail
    /// even if `rng` were never touched).
    #[test]
    fn the_scripted_run_replays_identically() {
        let run = |seed: i32| {
            let mut s = boss();
            let env = env_at(600.0, -200.0);
            let mut fx = CultistEffects::default();
            let mut rng = UnifiedRandom::new(seed);
            let mut log = Vec::new();
            for _ in 0..1200 {
                let out = cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
                log.push((s.ai0, s.ai1, s.ai3, s.x, s.y, s.alpha, out.target_closest_calls));
            }
            (log, rng, fx.projectiles.len(), fx.clone_spawns.len())
        };
        let a = run(101);
        let b = run(101);
        let c = run(202);
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1, "the streams end in the same state");
        assert_eq!(a.2, b.2);
        assert_eq!(a.3, b.3);
        assert_ne!(a.1, c.1, "a different seed must reach a different stream state");
        assert_ne!(a.1, UnifiedRandom::new(101), "the run consumed draws");
    }

    /// F102 c1059 — every 440 clone scan filters `Main.npc[k].active`
    /// (`NPC.cs:65587` ring, `:65684` state 2, `:65755` state 3, `:65835`
    /// state 4, `:65903` state 5 `list6`, `:66064` state 7): a clone
    /// deactivated by the purge/despawn arm earlier in the same tick is not
    /// shot at, not counted in the ring sizes and not repositioned.
    #[test]
    fn c1059_inactive_clones_are_skipped_by_the_440_scans() {
        let make = |active: bool| CultistClone {
            who_am_i: 1,
            x: 500.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 0.0,
            ai1: 0.0,
            local_ai1: 1.0,
            direction: 1,
            sprite_direction: 1,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active,
        };
        let env = env_at(1000.0, 25.0);

        // State 2: the inactive clone fires nothing and draws nothing; only
        // the boss's zero-draw 464 lands.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 2.0;
        s.ai1 = 4.0;
        let mut clones = [make(false)];
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(17);
        let mut mirror = UnifiedRandom::new(17);
        cultist_ai_step(&mut s, &env, &mut clones, &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "no 468 draws from the inactive clone");
        assert_eq!(fx.projectiles.len(), 1);
        assert_eq!(fx.projectiles[0].proj_type, 464);

        // State 0 ring (`ai[3] == 0` classic -> num13 == 0): count = 1 (the
        // boss only) -> the inactive clone keeps its fields untouched.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 0.0;
        s.ai1 = 40.0;
        s.ai3 = 0.0;
        let mut clones = [make(false)];
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(23);
        cultist_ai_step(&mut s, &env, &mut clones, &mut fx, &mut rng);
        assert_eq!(s.ai0, 1.0, "the boss takes the ring glide");
        assert_eq!(clones[0].ai0, 0.0, "the inactive clone is not in list2");
        assert_eq!(clones[0].x, 500.0);
        assert!(!clones[0].net_update);

        // State 5 `list6`: the inactive clone is not counted (num27 = 2,
        // num28 = 3) and is not the `list6[-num33 - 1]` target.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 5.0;
        s.ai1 = 30.0;
        let mut clones = [make(false)];
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(19);
        cultist_ai_step(&mut s, &env, &mut clones, &mut fx, &mut rng);
        assert_eq!(fx.clone_spawns.len(), 2, "num27 = 6 - 0 capped at 2");
        assert_eq!(clones[0].x, 500.0, "the inactive clone is not repositioned");
        assert_eq!(clones[0].y, 0.0);
    }

    /// A02-0052 — `Main.netMode == 1` (a client) skips the state 2/3/4
    /// spawn blocks and their RNG: `:65679`/`:65715` (state 2, clones'
    /// facing + 468 fan + boss 464), `:65760`/`:65794` (state 3, clone
    /// fan + boss 467; the boss facing `:65789` is ungated) and `:65830`
    /// (state 4, the whole burst incl. the 465).
    #[test]
    fn a02_0052_client_skips_state2_3_4_spawns_and_draws() {
        let clone_at = |direction: i32| CultistClone {
            who_am_i: 1,
            x: 500.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 0.0,
            ai1: 0.0,
            local_ai1: 1.0,
            direction,
            sprite_direction: direction,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active: true,
        };
        let mut env = env_at(1000.0, 25.0);
        env.net_mode = 1;

        // State 2, fire tick ai[1] == 4: the clone's facing is inside the
        // `:65679` gate, so it stays -1; no 468, no 464, no draws.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 2.0;
        s.ai1 = 4.0;
        let mut clone = clone_at(-1);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(17);
        let mut mirror = UnifiedRandom::new(17);
        cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "state 2 client: the head gate only");
        assert!(fx.projectiles.is_empty(), "client spawns no 468/464");
        assert_eq!((clone.direction, clone.sprite_direction), (-1, -1));
        assert_eq!(s.ai1, 5.0, "the timer still advances");

        // State 3, shot #2 tick ((ai[1]-4)/num2 == 2 -> ai[1] == 40,
        // (40-4) % 18 == 0): the clone loop is inside `:65760`, the boss
        // facing (`:65789`) is outside it, the 467 (`:65794`) is gated.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 3.0;
        s.ai1 = 40.0;
        s.direction = -1;
        s.sprite_direction = -1;
        let mut clone = clone_at(-1);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(13);
        let mut mirror = UnifiedRandom::new(13);
        cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "state 3 client: no 467 draws, no clone 468 draws");
        assert!(fx.projectiles.is_empty());
        assert_eq!((clone.direction, clone.sprite_direction), (-1, -1), "clone fan gated");
        assert_eq!((s.direction, s.sprite_direction), (1, 1), "the boss still faces");

        // State 4, ai[1] == 20: the whole burst is gated (`:65830`) — no
        // clone facing, no 468, no 465, no draws.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 4.0;
        s.ai1 = 20.0;
        let mut clone = clone_at(-1);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(23);
        let mut mirror = UnifiedRandom::new(23);
        cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "state 4 client: head gate only");
        assert!(fx.projectiles.is_empty());
        assert_eq!((clone.direction, clone.sprite_direction), (-1, -1));
    }

    /// A02-0052 — `Main.netMode == 1` (a client): state 5 ring summon
    /// (`:65896`), state 7 clone 5-fan (`:66078`) + 522 spokes (`:66100`),
    /// state 8 523 scan (`:66154`) are skipped; the state-7 clone facing
    /// (`:66073`) and the state-7/8 boss facing stay ungated; the
    /// first-tick latch (`:65403-65407`) leaves `ai[0]` and `netUpdate`
    /// alone.
    #[test]
    fn a02_0052_client_skips_state5_ring_state7_spokes_and_state8_scan() {
        let clone_at = || CultistClone {
            who_am_i: 1,
            x: 500.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            ai0: 0.0,
            ai1: 0.0,
            local_ai1: 1.0,
            direction: -1,
            sprite_direction: -1,
            life: CLONE_LIFE_MAX,
            net_update: false,
            active: true,
        };
        let mut env = env_at(1000.0, 25.0);
        env.net_mode = 1;

        // State 5, ai[1] == 30: no 440 spawns, no 490, no teleport, no
        // netUpdate; the invisible hold (`:65955-65957`) still pins alpha.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 5.0;
        s.ai1 = 30.0;
        let mut clone = clone_at();
        let before = (clone.x, clone.y);
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(19);
        let mut mirror = UnifiedRandom::new(19);
        let out = cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "state 5 client: head gate only");
        assert!(fx.clone_spawns.is_empty() && fx.ritual_spawn.is_none());
        assert_eq!(s.local_ai1, 0.0, "generation not bumped");
        assert_eq!(s.ai0, 5.0, "no ring work: state stays 5");
        assert_eq!(s.ai1, 31.0);
        assert_eq!(s.alpha, 255);
        assert!(!out.net_update);
        assert_eq!((clone.x, clone.y), before, "clone not repositioned");

        // State 7, shot #2 at ai[1] == 44 ((44-4)/20 == 2): the clone
        // facing still runs on a client, the 5-fan and the 522 spokes are
        // skipped with their NextFloat / getGoodWorld draws.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 7.0;
        s.ai1 = 44.0;
        s.direction = -1;
        let mut clone = clone_at();
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(29);
        let mut mirror = UnifiedRandom::new(29);
        cultist_ai_step(&mut s, &env, std::slice::from_mut(&mut clone), &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "state 7 client: no clone fan, no NextFloat spokes");
        assert!(fx.projectiles.is_empty() && fx.npc_spawns.is_empty());
        assert_eq!((clone.direction, clone.sprite_direction), (1, 1), "clone facing still updates");
        assert_eq!((s.direction, s.sprite_direction), (1, 1), "boss facing still updates");

        // State 8, scan tick ai[1] == 4 with the ClearTiles probe: no 523
        // and no tile draws; the boss facing still updates.
        let mut s = boss();
        s.local_ai0 = 1.0;
        s.ai0 = 8.0;
        s.ai1 = 4.0;
        s.direction = -1;
        let probe = ClearTiles;
        let extra = CultistExtra {
            sound_plays: true,
            zombie_busy: 0,
            tile_probe: Some(&probe),
        };
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(47);
        let mut mirror = UnifiedRandom::new(47);
        let out = cultist_ai_step_with_extra(&mut s, &env, &mut [], &mut fx, &mut rng, extra);
        mirror_head_gate(&mut mirror);
        assert_eq!(rng, mirror, "state 8 client: no tile draws");
        assert!(fx.npc_spawns.is_empty(), "no 523 on a client");
        assert_eq!((s.direction, s.sprite_direction), (1, 1), "boss facing still updates");
        assert_eq!(out.deferred_state, None, "the client gate is not a deferral");

        // First-tick latch: the client still sets localAI[0]/alpha/
        // rotation but not ai[0] = -1 and not netUpdate; it falls into the
        // idle state the same tick.
        let mut s = boss();
        let mut fx = CultistEffects::default();
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = UnifiedRandom::new(42);
        let out = cultist_ai_step(&mut s, &env, &mut [], &mut fx, &mut rng);
        mirror_head_gate(&mut mirror);
        let _ = mirror.next_range(-10, 11); // `:65399` latch sound pitch
        assert_eq!(s.local_ai0, 1.0);
        assert_eq!(s.alpha, 255);
        assert_eq!(s.rotation, 0.0);
        assert_eq!(s.ai0, 0.0, "a client never latches ai[0] = -1");
        assert_eq!(s.ai1, 1.0, "the idle block runs the same tick");
        assert!(!out.net_update, "no netUpdate from the latch");
        assert_eq!(rng, mirror, "head gate + latch pitch only");
    }
}
