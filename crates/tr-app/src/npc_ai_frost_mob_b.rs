//! Frost Moon mob AI — S1-F-13c slice D, part 2 (**mob slice B**: the
//! ElfArcher 350 shooter machine). The sibling module
//! `npc_ai_frost_mob.rs` (`task/S1-F-13c-mob-ai`, commit 5ef9b24b) owns
//! Flocko/ElfCopter/PresentMimic/the AI_003 walk arms/the Nutcracker
//! transform and DEFERRED exactly this block; this file is deliberately
//! DISJOINT — same house pattern (a plain state struct + a type-keyed
//! step), no shared items, the merger unions the seams. `npc_ai_frost_mob.rs`
//! is NOT edited here.
//!
//! **The C# arm ported here:** the shared `AI_003_Fighters` shooter block
//! (`NPC.cs:59759-60493`, the type-list gate at `:59759` includes 350) —
//! the same block the goblin/pirate/martian shooters ride — resolved to
//! the **type-350 terms only**; every other kind's branch stays untouched
//! (the martian 381/382 arm already lives in `npc.rs::update_martian_shooter`,
//! the pirates beside it — neither is edited). The 350 path:
//!
//! * constants: `flag17`/`flag18` false, `flag19` true, `flag20` false,
//!   `num160`/`num161` = -1 (`:59761-59765`, `:59780`; no 350 term), the 110-tick
//!   cycle `num162 = 110` (`:59801-59804`), the fire tick `num164 = 55`
//!   (`:59875`, `num162 / 2`; the compare at `:59899`), the shot speed `num165 = 11f` (the `:59905`
//!   default — no 350 override exists), the damage `num170 = 45`
//!   (`:60107-60110`), the projectile `num171 = 82` FlamingArrow (the
//!   `:60094` default — no 350 override; `ProjectileID.cs:616`).
//! * the timer decrement (`:59776-59779`), the `justHit` interrupt
//!   (`:59781-59787`: `ai[1] = 30`, `ai[2] = 0` — the interrupt drops
//!   the cycle below the fire tick, so no shot can leak from it), the
//!   `confused` clear (`:59888-59892`).
//! * the fire (`ai[2] > 0 && ai[1] == num164`, `:59893-60310`): TargetClosest
//!   (`:59897` — the wiring seam), the aim from Center (`:59970`), the
//!   ballistic lead `num167 = |dx| * 0.1f` subtracted from the aim's Y
//!   (`:60001`/`:60035`), the ±40 integer jitter X-then-Y (`:60083-60087`,
//!   the `type != 292` else arm draws at `:60085-60086` — 350 falls
//!   through EVERY earlier arm), the 11f normalisation (`:60088-60092`),
//!   the origin += the shot velocity (`:60234-60235`), the single
//!   `NewProjectile` at `(chaserPosition2, num166, num168, num171, num170, 0f)`
//!   (`:60284`, the generic else arm under `netMode != 1`, `:60249`), then
//!   the aim-octant `ai[2]` = 1/5/3/2/4 table (`:60287-60309`).
//! * the stop maintenance (`:60311-60320`): airborne or timer-exhausted
//!   → `ai[2] = ai[1] = 0`; otherwise (`flag17` false) `velocity.X *= 0.9`
//!   + `spriteDirection = direction`.
//! * the aggression entry (`:60326-60406`): `ai[2] <= 0 && vy == 0 &&
//!   ai[1] <= 0 && !player.dead`, the full-box `Collision.CanHit`
//!   (`:60328`), the `stealth == 0 && itemAnimation == 0` refusal
//!   (`:60333-60336` — carried on the target seam, NOT folded), the
//!   ±40-jittered aim distance gate `< 700f` (`:60339-60372`), then
//!   `velocity.X *= 0.5`, `ai[2] = octant`, `ai[1] = 110` and the octant
//!   re-pick on the NORMALISED aim (`:60375-60403`).
//! * the walk velocity arm (`:60407-60483`): `ai[2] <= 0` → the defaults
//!   cap 1f / accel 0.07f / brake 0.8f (`:60409-60411` — no 350 override);
//!   `flag23` is false for 350 (`:60449-60459` are 381/382/520-only), so the
//!   over-cap arm damps BOTH velocity components ×0.8 when grounded
//!   (`:60460-60466`), else the ±0.07 accel clamped at ±1
//!   (`:60467-60482`). 350 is EXCLUDED from the generic AI_003 walker by
//!   the `:59001` list — this arm IS its walk; the shared stuck/jump/
//!   collision core stays S1-D-3p's scope (below).
//!
//! **RNG order (by construction — every `Main.rand.Next` on the 350 path):**
//!
//! * the fire tick (`ai[2] > 0 && ai[1] == 55`): exactly TWO draws —
//!   `Next(-40, 41)` for the aim X (`:60085`), then `Next(-40, 41)` for
//!   the aim Y (`:60086`). None of the earlier jitter arms fire for 350:
//!   `:60019-60026` are 449-452/468, `:60027-60030` is 481, `:60031-60034`
//!   is 498-506, `:60036-60081` are 291/381/382/520/481/498-506/426/214/216;
//!   `:60222`'s `NextVector2FromRectangle` is 426-only; the 292/424
//!   spawn loops (`:60251-60265`, `:60270-60276`) never run for 350. The
//!   `NewProjectile` at `:60284` draws NOTHING at spawn for type 82:
//!   its `SetDefaults` arm is rand-free (`Projectile.cs:1656-1662`), the
//!   slot-scan randomiser is default-off
//!   (`DebugOptions.Shared_RandomizeProjectileSlots`, `Projectile.cs:10887`)
//!   and the per-type rand switch covers 206/335/358/406 only
//!   (`Projectile.cs:10970-10990`); 82's `Next(3)` lives in `StatusPlayer`
//!   (`Projectile.cs:12230`) — a HIT-time draw on the projectile's own
//!   future tick, not this block.
//! * the aggression entry that passes ALL gates: exactly TWO draws —
//!   `Next(-40, 41)` X (`:60344`) then `Next(-40, 41)` Y (`:60345`) —
//!   drawn BEFORE the `< 700f` distance gate (`:60372`), so a
//!   gate-passing entry that then fails the range check still consumed
//!   them. An entry blocked by any earlier gate (airborne, timers,
//!   dead player, no LOS, the stealth/swing refusal) draws NOTHING —
//!   the draws sit inside `if (flag22)` (`:60337`).
//! * the two sites are mutually exclusive within a tick: the fire needs
//!   `ai[2] > 0` at `:59893` and the entry needs `ai[2] <= 0` at
//!   `:60326`; the fire never zeroes `ai[2]` before `:60326` (the octant
//!   table writes 1..5), and the entry's `ai[1] = 110` cannot re-enter
//!   the fire on the same tick. Per-tick totals: 2, 2 or 0 draws.
//! * everything else — the timers, the justHit/confused arms, the stop
//!   maintenance, the walk arm — draws NOTHING.
//!
//! The witness tests below replay each order against a same-seeded probe
//! stream (WRITTEN, NOT RUN — code-only mode).
//!
//! **Deferred (docs/ANALYSIS.md, "The ElfArcher shooter"):** the AI_003
//! shared stuck/jump/collision core (the stuck counter `:57803-57826` +
//! the movement tail `:60494-60993`) — S1-D-3p's full AI_003 migration,
//! cited not ported; the `FindFrame` arm (`NPC.FindFrame`, `:67548+`) —
//! the defaults siblings' render wiring; the `netUpdate` stamps
//! (`:59786`/`:60089`/`:60374` — no rand) ride [`FrostMobBState::net_update`]
//! and are ORed into `Npc::net_update` by the wiring (`archer_step`);
//! `Main.netMode != 1` (`:60249`) folds to the port's always-true
//! server/local path.
//!
//! **Integration seam / dependency:** the `NpcKind::ElfArcher` variant +
//! the `SetDefaults` row (350, aiStyle 3, `NPC.cs:13484-13496`) are the
//! defaults worker B's table (`task/S1-F-13c-defaults-b`). This module
//! runs on [`FrostMobBState`] — a field-compatible superset of the
//! sibling's `FrostMobState` (the union note in ANALYSIS: the two structs
//! carry the same core fields with the same names/types; the merger may
//! collapse them or copy field-by-field). The dispatch
//! ([`elf_archer_ai_step`]) keys on the vanilla type id 350 only. The
//! wiring worker runs `npc_target::target_closest` at the C#'s
//! `TargetClosest()` sites — the `AI_003` head (`:58014`/`:58047`, EVERY
//! tick) and the stopped-arm re-lock (`:59897`) — and passes the
//! picked slot as [`FrostArcherTarget`] (which widens the sibling's
//! `FrostTarget` box with `dead`/`stealth`/`item_animation` — the entry
//! gates read them; `Player.stealth` defaults to 1f, `Player.cs:1546`).
//! `justHit`/`confused` ride [`ArcherTick`] — the wiring feeds the
//! one-tick `Npc::just_hit` strike flag and the confusion debuff.

use tr_core::{UnifiedRandom, World};

/// `NPCID.ElfArcher` — `NPCID.cs:11771`.
pub const ELF_ARCHER_TYPE: u16 = 350;
/// The C#'s `this.aiStyle` for 350 — `NPC.cs:13488` (3; the shooter block
/// runs inside `AI_003_Fighters` after the shared core). No runtime term
/// reads it yet; the defaults row is the consumer when it lands.
#[cfg(test)]
pub const ELF_ARCHER_AI_STYLE: u8 = 3;
/// `num162` — the 110-tick shot cycle (`NPC.cs:59801-59804`).
const SHOT_CYCLE: i32 = 110;
/// `num164 = num162 / 2` — the fire tick (`NPC.cs:59875`, compared at
/// `:59899`).
const FIRE_TICK: i32 = SHOT_CYCLE / 2;
/// `num165` — the shot speed, the `:59905` default (no 350 override).
const SHOT_SPEED: f32 = 11.0;
/// `num170` — the shot damage (`NPC.cs:60107-60110`).
const SHOT_DAMAGE: i32 = 45;
/// `num171` — FlamingArrow, the `:60094` default (`ProjectileID.cs:616`).
const SHOT_KIND: u16 = 82;
/// `num180` — the aggression range gate, the `:60347` default 700f (no
/// 350 override in `:60348-60371`).
const AGGRO_RANGE: f32 = 700.0;
/// `num181`/`num182`/`num183` — the walk cap/accel/brake defaults
/// (`NPC.cs:60409-60411`; no 350 override in `:60412-60448`).
const WALK_CAP: f32 = 1.0;
const WALK_ACCEL: f32 = 0.07;
const WALK_BRAKE: f32 = 0.8;

/// The AI-visible subset of `NPC`'s fields the ElfArcher machine
/// reads/writes — the sibling `npc_ai_frost_mob.rs` `FrostMobState` shape
/// verbatim (same field names/types, so the merger can union the two
/// structs or copy field-by-field). The wiring worker copies these
/// in/out of `Npc`.
#[derive(Clone, Copy, Debug)]
pub struct FrostMobBState {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// `NPC.ai[0..3]` — the shooter owns `ai[1]` (the cycle timer) and
    /// `ai[2]` (the aim octant 1..5); `ai[0]` is the AI_003 head's
    /// stationary-flip counter (`:58063-58074`) and `ai[3]` the stuck
    /// counter READ by the head gate (`:58014`); the shared AI_003 core
    /// owns the stuck increment — S1-D-3p).
    pub ai: [f32; 4],
    /// `NPC.localAI[0..3]` — untouched on the 350 path (the 216/520
    /// terms are other kinds'); carried for seam compatibility.
    pub local_ai: [f32; 4],
    /// `Entity.direction` — set by the shared core / `TargetClosest`
    /// (the wiring seam); the walk arm reads it, the stop mirrors it.
    pub direction: i32,
    /// `NPC.spriteDirection` — the stop arm's `:60319` write.
    pub sprite_direction: i32,
    pub rotation: f32,
    /// `NPC.life`/`lifeMax` — carried for seam compatibility (the 350
    /// shooter path reads neither).
    #[allow(dead_code)] // seam compat: SetDefaults inputs, no 350 term reads them
    pub life: i32,
    #[allow(dead_code)] // seam compat: SetDefaults input
    pub life_max: i32,
    /// `Entity.width`/`height` (the `SetDefaults` box, `NPC.cs:13486-13487`).
    pub width: f32,
    pub height: f32,
    /// `NPC.scale` — carried for seam compatibility.
    #[allow(dead_code)] // seam compat: SetDefaults input, no 350 term reads it
    pub scale: f32,
    /// `NPC.timeLeft` — the sibling's `despawn_timer` convention (-1 =
    /// unset); the AI_003 head's `EncourageDespawn(10)` lowers it
    /// (`NPC.cs:58055-58058`).
    pub despawn_timer: i32,
    /// `NPC.SpawnedFromStatue` — the `DespawnEncouragement_AIStyle3_Fighters_
    /// NotDiscouraged` guard term (`NPC.cs:60997`).
    pub spawned_from_statue: bool,
    /// `Main.player[target].ZoneGraveyard` (pre-stamped on the Npc) — the
    /// same guard term (`NPC.cs:60997`).
    pub target_zone_graveyard: bool,
    /// `NPC.netUpdate` output latch (a02-0113): set by the three C#
    /// stamps — justHit (`NPC.cs:59786`), fire (`:60089`) and entry
    /// (`:60374`); reset at the top of each tick and ORed into
    /// `Npc::net_update` by the wiring.
    pub net_update: bool,
}

impl FrostMobBState {
    /// A fresh ElfArcher at (x, y) with the `SetDefaults` AI inputs
    /// (`NPC.cs:13484-13496`: 18×40, scale 1, lifeMax 900 — they must
    /// agree with defaults worker B's row). `ai`/`localAI` are zeroed like
    /// the C# fields; `direction` starts at 1 as the first-tick walk
    /// convention (`NPC.cs:58076-58079`), while the raw field defaults are
    /// `direction = 0` (`:8392`) and `spriteDirection = -1` (`:6529`).
    /// Same shape as the sibling's `FrostMobState::new(FrostMobKind::ElfArcher, x, y)`.
    pub fn elf_archer(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            ai: [0.0; 4],
            local_ai: [0.0; 4],
            direction: 1,
            sprite_direction: -1,
            rotation: 0.0,
            life: 900,
            life_max: 900,
            width: 18.0,
            height: 40.0,
            scale: 1.0,
            despawn_timer: -1,
            spawned_from_statue: false,
            target_zone_graveyard: false,
            net_update: false,
        }
    }

    /// `Entity.Center` (`Entity.cs:50-55`): position + size/2.
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
}

/// The resolved `Main.player[this.target]` — the sibling's `FrostTarget`
/// box widened with the three fields the shooter's entry gates read.
/// `TargetClosest()` runs at `:59897` (every stopped tick); the wiring
/// worker passes the picked slot here.
#[derive(Clone, Copy, Debug)]
pub struct FrostArcherTarget {
    /// `Player.position.X`/`Y`.
    pub x: f32,
    pub y: f32,
    /// `Player.width`/`height` (the 20×42 box).
    pub width: f32,
    pub height: f32,
    /// `Player.dead` — the entry gate (`NPC.cs:60326`).
    pub dead: bool,
    /// `Player.stealth` — the `:60333` refusal reads `== 0f`; the C#
    /// field default is 1f (`Player.cs:1546`). NOT folded to a constant.
    pub stealth: f32,
    /// `Player.itemAnimation` — the `:60333` refusal reads `== 0`.
    pub item_animation: i32,
}

impl FrostArcherTarget {
    /// `Player.Center` (`Entity.cs:50-55`).
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
}

/// The per-tick NPC flags the block reads outside `FrostMobState`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArcherTick {
    /// `NPC.justHit` (`NPC.cs:59781`) — the one-tick strike flag
    /// (`Npc::just_hit`, cleared after the AI tail).
    pub just_hit: bool,
    /// `NPC.confused` (`NPC.cs:59888`) — the Confused debuff (24).
    pub confused: bool,
}

/// A hostile-shot request — `Projectile.NewProjectile`'s
/// `(X, Y, SpeedX, SpeedY, Type, Damage, KnockBack)` payload
/// (`NPC.cs:60284`). KnockBack is 0f at the call site, so it is not
/// carried. Field-compatible with the sibling's `FrostShot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrostArcherShot {
    #[allow(dead_code)] // seam compat: the 350 shot is always SHOT_KIND; the
    // wiring maps `kind` to `FLAMING_ARROW_HOSTILE` today.
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
}

/// The aim-octant table — the C#'s `ai[2]` rows, byte-identical at the
/// fire (`NPC.cs:60287-60309`) and the entry (`:60381-60403`): steep-down
/// 1 / steep-up 5 / flat-horizontal 3 / down-diagonal 2 / up-diagonal 4.
fn aim_octant(ax: f32, ay: f32) -> f32 {
    if ay.abs() > ax.abs() * 2.0 {
        if ay > 0.0 {
            1.0
        } else {
            5.0
        }
    } else if ax.abs() > ay.abs() * 2.0 {
        3.0
    } else if ay > 0.0 {
        2.0
    } else {
        4.0
    }
}

/// **ElfArcher (350)** — the shared shooter block (`NPC.cs:59759-60493`)
/// resolved to the type-350 terms; see the module header for the full
/// per-line map and the RNG argument. One call = one `AI()` tick's
/// shooter block, in the C#'s textual order: timers → confused → the
/// stopped/fire arm → the aggression entry → the walk arm. Gravity and
/// collision integration are the caller's (the shared AI_003 core,
/// S1-D-3p); `vy == 0` is the grounded predicate the C# itself uses.
pub fn elf_archer_ai(
    s: &mut FrostMobBState,
    world: &World,
    target: &FrostArcherTarget,
    tick: ArcherTick,
    rng: &mut UnifiedRandom,
    shots: &mut Vec<FrostArcherShot>,
) {
    elf_archer_ai_retarget(s, world, target, tick, rng, shots, &mut |_| {});
}

/// The wired form (S1-D-3 W-6): `retarget` runs at BOTH C# `TargetClosest()`
/// sites — the `AI_003` head (`NPC.cs:58014`/`:58047`, EVERY tick; the gate
/// is `ai[3] < num58` with `num58 = 60` for 350, `:57711`, AND
/// `DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged` `:60995-61025`)
/// and the stopped-arm re-lock (`:59897`, every stopped tick) — and syncs the picked
/// facing back into `s.direction`. The pure [`elf_archer_ai`] passes a no-op
/// so the module tests keep the resolved-target form.
pub fn elf_archer_ai_retarget(
    s: &mut FrostMobBState,
    world: &World,
    target: &FrostArcherTarget,
    tick: ArcherTick,
    rng: &mut UnifiedRandom,
    shots: &mut Vec<FrostArcherShot>,
    retarget: &mut dyn FnMut(&mut FrostMobBState),
) {
    // a02-0113 — `NPC.netUpdate` is a per-tick output here: cleared at the
    // head and set at the three C# stamps below (`:59786`/`:60089`/`:60374`).
    s.net_update = false;
    // a04-s029-1 — `:58014`/`:58047`: the AI_003 HEAD runs `TargetClosest()`
    // on EVERY tick, gated on `ai[3] < num58` (`num58` is 60 for 350 — only
    // type 120 raises it to 180, `:57711-57714`) AND
    // `DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged`
    // (`:60995-61025`). For npcID 350 the `:60997` guard passes by day above
    // worldSurface (`!eclipse`, non-remix, non-statue, target not in a
    // graveyard) while `!Main.snowMoon` — the 350 snowMoon exemption — and
    // the switch default returns `NPCID.Sets.CritterThatCanTurnOnPlayers[350]`
    // = false (`NPCID.cs:4781`), i.e. the archer IS discouraged once the
    // Frost Moon has ended. The `:58053-58079` else-if then runs instead:
    // `CanBeBusyWithAction(350)` is true (`:61029`), so the arm is taken
    // whenever `ai[2] <= 0` — day/above-surface `EncourageDespawn(10)`, the
    // stationary two-tick facing flip (with `spriteDirection` sync), and
    // the `direction == 0 -> 1` fixup. `target_closest` draws no RNG, so
    // this adds no draws. Without the head call the WALKING archer never
    // re-faces its target: the movement tail (`walker_integrate`) never
    // derives `facing`, and the stopped arm below is the only other seam call.
    let is_it_day = world.day_time && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let discouraged = !world.eclipse
        && is_it_day
        && !s.spawned_from_statue
        && !((s.y as f64) > world.world_surface * 16.0)
        && !s.target_zone_graveyard
        && !world.snow_moon;
    if s.ai[3] < 60.0 && !discouraged {
        retarget(s);
    } else if s.ai[2] <= 0.0 {
        // `:58055-58058` — the day-above-surface despawn nudge.
        if is_it_day && ((s.y / 16.0) as f64) < world.world_surface {
            if s.despawn_timer < 0 || s.despawn_timer > 10 {
                s.despawn_timer = 10;
            }
        }
        // `:58059-58075` — the stationary two-tick facing flip.
        if s.vx == 0.0 {
            if s.vy == 0.0 {
                s.ai[0] += 1.0;
                if s.ai[0] >= 2.0 {
                    s.direction *= -1;
                    s.sprite_direction = s.direction;
                    s.ai[0] = 0.0;
                }
            }
        } else {
            s.ai[0] = 0.0;
        }
        // `:58076-58079` — the `direction == 0 -> 1` fixup.
        if s.direction == 0 {
            s.direction = 1;
        }
    }
    // `:59776-59779` — the cycle timer decrements at the shooter block's head.
    if s.ai[1] > 0.0 {
        s.ai[1] -= 1.0;
    }
    // `:59781-59787` — the justHit interrupt (flag20 is the 216 arm's
    // latch — not carried; `netUpdate = true` at `:59786` rides `s.net_update`).
    if tick.just_hit {
        s.ai[1] = 30.0;
        s.ai[2] = 0.0;
        s.net_update = true; // `:59786`
    }
    // `:59888-59892` — the Confused clear (BEFORE the stopped arm).
    if tick.confused {
        s.ai[1] = 0.0;
        s.ai[2] = 0.0;
    }
    // `:59893-60321` — the stopped arm.
    if s.ai[2] > 0.0 {
        // `:59897` — the SECOND TargetClosest() (the head call above is the
        // first): `flag19` is true for 350 (`flag18` is the 426 row), so the
        // re-lock runs every stopped tick.
        retarget(s);
        if s.ai[1] == FIRE_TICK as f32 {
            // `:59970` — the muzzle starts at Center (no 350 offset in
            // `:59971-59999`).
            let (mut muzzle_x, mut muzzle_y) = s.center();
            let (pcx, pcy) = target.center();
            // `:60000-60001` — the aim + the ballistic lead term.
            let mut num165 = pcx - muzzle_x;
            let num166 = num165.abs() * 0.1;
            // `:60035` — the lead is subtracted from the aim's Y BEFORE
            // the jitter.
            let mut num167 = pcy - muzzle_y - num166;
            // `:60083-60087` — the `type != 292` else arm: draws 1-2,
            // X then Y, integer ±40 (no 0.2/0.4 scale for 350).
            num165 += rng.next_range(-40, 41) as f32;
            num167 += rng.next_range(-40, 41) as f32;
            // `:60088-60092` — the 11f normalisation (Math.Sqrt on the
            // float product — f32 sqrt is exact here). `:60089` stamps
            // netUpdate between the sqrt and the scaling.
            let num168 = SHOT_SPEED / (num165 * num165 + num167 * num167).sqrt();
            s.net_update = true; // `:60089`
            num165 *= num168;
            num167 *= num168;
            // `:60220-60233` — the 426 interception arm never runs for
            // 350 (vector35 stays null). `:60234-60235` — the origin
            // rides one velocity-step along the shot.
            muzzle_x += num165;
            muzzle_y += num167;
            // `:60241-60248` — the 290/381-392 damage folds skip 350.
            // `:60249-60285` — netMode != 1 (always-true) and the generic
            // else arm: ONE FlamingArrow, no extra draws (see header).
            shots.push(FrostArcherShot {
                kind: SHOT_KIND,
                x: muzzle_x,
                y: muzzle_y,
                vx: num165,
                vy: num167,
                damage: SHOT_DAMAGE,
            });
            // `:60287-60309` — the aim octant on the fired velocity.
            s.ai[2] = aim_octant(num165, num167);
        }
        // `:60311-60315` — airborne (flag17 false) or exhausted → wake.
        if s.vy != 0.0 || s.ai[1] <= 0.0 {
            s.ai[2] = 0.0;
            s.ai[1] = 0.0;
        } else {
            // `:60316-60320` — !flag17: the stop damp + the sprite mirror.
            s.vx *= 0.9;
            s.sprite_direction = s.direction;
        }
    }
    // `:60326-60406` — the aggression entry (the 468 eclipse arm skips).
    // The C#'s `|` operands are side-effect-free — && is exact.
    if s.ai[2] <= 0.0 && s.vy == 0.0 && s.ai[1] <= 0.0 && !target.dead {
        // `:60328` — the FULL-box LOS walk (not the copter's 1×1 centre).
        let mut flag21 = crate::projectile::can_hit(
            world,
            s.x,
            s.y,
            s.width,
            s.height,
            target.x,
            target.y,
            target.width,
            target.height,
        );
        // `:60333-60336` — a fully idle player (no stealth AND no swing)
        // is not engaged. Carried, not folded (stealth defaults 1f).
        if target.stealth == 0.0 && target.item_animation == 0 {
            flag21 = false;
        }
        if flag21 {
            // `:60339-60343` — the entry aim: Center → player Center,
            // the same |dx|*0.1 lead on Y.
            let (cx, cy) = s.center();
            let (pcx, pcy) = target.center();
            let mut num175 = pcx - cx;
            let num176 = num175.abs() * 0.1;
            let mut num177 = pcy - cy - num176;
            // `:60344-60345` — draws 1-2, X then Y — BEFORE the range gate.
            num175 += rng.next_range(-40, 41) as f32;
            num177 += rng.next_range(-40, 41) as f32;
            // `:60346` + `:60372` — the jittered distance vs the 700f gate.
            let num178 = (num175 * num175 + num177 * num177).sqrt();
            if num178 < AGGRO_RANGE {
                // `:60374-60380` — the netUpdate stamp, the stop: half the
                // walk speed, the octant latch, the 110-tick cycle.
                s.net_update = true; // `:60374`
                s.vx *= 0.5;
                let num178 = 10.0 / num178;
                num175 *= num178;
                num177 *= num178;
                s.ai[2] = 3.0;
                s.ai[1] = SHOT_CYCLE as f32;
                // `:60381-60403` — the octant re-pick on the normalised
                // aim (the `:60379` `ai[2] = 3` only survives the flat arm).
                s.ai[2] = aim_octant(num175, num177);
            }
        }
    }
    // `:60407-60483` — the walk velocity arm (flag17 false, num160 -1 →
    // the gate is just `ai[2] <= 0`). 350 is excluded from the generic
    // AI_003 walker (`:59001`) — this IS its walk. The stuck/jump/
    // collision core around it stays S1-D-3p's scope.
    if s.ai[2] <= 0.0 {
        // flag23 (`:60449-60459`) is 381/382/520-only — false for 350.
        if s.vx < 0.0 - WALK_CAP || s.vx > WALK_CAP {
            // `:60460-60466` — the over-cap brake damps BOTH components,
            // grounded only.
            if s.vy == 0.0 {
                s.vx *= WALK_BRAKE;
                s.vy *= WALK_BRAKE;
            }
        } else if s.vx < WALK_CAP && s.direction == 1 {
            // `:60467-60474`.
            s.vx += WALK_ACCEL;
            if s.vx > WALK_CAP {
                s.vx = WALK_CAP;
            }
        } else if s.vx > 0.0 - WALK_CAP && s.direction == -1 {
            // `:60475-60482`.
            s.vx -= WALK_ACCEL;
            if s.vx < 0.0 - WALK_CAP {
                s.vx = 0.0 - WALK_CAP;
            }
        }
    }
    // `:60484-60492` — the 520 arm never runs for 350.
}

/// The dispatch seam — claims ONLY the vanilla type id 350 (the sibling
/// `frost_mob_ai_step` claims the rest of the non-boss set; the merger
/// routes 350 here instead of its no-op arm). `rng` is consumed ONLY by
/// the two cited draw sites — every other path leaves the stream
/// untouched (the witness tests pin both halves).
#[allow(dead_code)] // dispatch seam: npc.rs routes 350 straight to archer_step
pub fn elf_archer_ai_step(
    type_id: u16,
    s: &mut FrostMobBState,
    world: &World,
    target: &FrostArcherTarget,
    tick: ArcherTick,
    rng: &mut UnifiedRandom,
    shots: &mut Vec<FrostArcherShot>,
) -> bool {
    if type_id != ELF_ARCHER_TYPE {
        return false;
    }
    elf_archer_ai(s, world, target, tick, rng, shots);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn target(x: f32, y: f32) -> FrostArcherTarget {
        FrostArcherTarget {
            x,
            y,
            width: 20.0,
            height: 42.0,
            dead: false,
            stealth: 1.0,
            item_animation: 0,
        }
    }

    // `NPC.cs:13484-13496` — the SetDefaults AI inputs the state carries.
    #[test]
    fn elf_archer_defaults_match_the_set_defaults_row() {
        let s = FrostMobBState::elf_archer(1000.0, 600.0);
        assert_eq!((s.width, s.height, s.scale), (18.0, 40.0, 1.0));
        assert_eq!((s.life, s.life_max), (900, 900));
        assert_eq!(ELF_ARCHER_TYPE, 350);
        assert_eq!(ELF_ARCHER_AI_STYLE, 3);
    }

    // ---- the aggression entry (NPC.cs:60326-60406) ----

    /// `:60344-60403` (jitter `:60344-60345`, gate `:60372`) — a grounded idle archer with LOS inside 700px
    /// stops: vx halves, ai[1] = 110, ai[2] = the octant (3 for the flat
    /// right aim). Two draws consumed, in X-then-Y order.
    #[test]
    fn entry_stops_and_latches_the_cycle() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.vx = 1.0;
        let mut rng = UnifiedRandom::new(11);
        let mut shots = Vec::new();
        elf_archer_ai(&mut s, &w, &target(1300.0, 600.0), ArcherTick::default(), &mut rng, &mut shots);
        // centre (1009, 620), player centre (1310, 621): dx 301, the
        // lead 30.1 on Y → flat-right octant 3 whatever the ±40 jitter.
        assert_eq!(s.ai[1], 110.0);
        assert_eq!(s.ai[2], 3.0);
        assert_eq!(s.vx, 0.5);
        assert!(shots.is_empty());
        // The entry drew exactly two Next(-40, 41).
        let mut probe = UnifiedRandom::new(11);
        probe.next_range(-40, 41);
        probe.next_range(-40, 41);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// `:60326` — airborne / timers / dead player block the entry and
    /// draw NOTHING (the walk arm still runs).
    #[test]
    fn entry_gates_draw_nothing_when_blocked() {
        let w = air();
        let t = target(1300.0, 600.0);
        for case in 0..4 {
            let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
            let mut tt = t;
            match case {
                0 => s.vy = 0.5,       // airborne
                1 => s.ai[1] = 5.0,    // cycle still running
                2 => s.ai[2] = 3.0,    // already stopped (handled above)
                _ => tt.dead = true,   // dead player
            }
            if case == 2 {
                s.ai[1] = 60.0; // keep the stopped arm from waking it
            }
            let mut rng = UnifiedRandom::new(22);
            let mut probe = UnifiedRandom::new(22);
            let mut shots = Vec::new();
            elf_archer_ai(&mut s, &w, &tt, ArcherTick::default(), &mut rng, &mut shots);
            assert_ne!(s.ai[1], 110.0, "case {case}");
            for _ in 0..8 {
                assert_eq!(rng.next(), probe.next(), "case {case}");
            }
        }
    }

    /// `:60333-60336` — the stealth/swing refusal: a fully idle player
    /// (stealth == 0 AND itemAnimation == 0) is not engaged — no stop,
    /// no draws. Either field non-zero re-opens the gate.
    #[test]
    fn entry_refuses_the_fully_idle_player() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        let mut t = target(1300.0, 600.0);
        t.stealth = 0.0;
        t.item_animation = 0;
        let mut rng = UnifiedRandom::new(33);
        let mut probe = UnifiedRandom::new(33);
        let mut shots = Vec::new();
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 0.0);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
        // A swinging player (itemAnimation > 0) IS engaged.
        t.item_animation = 10;
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 110.0);
    }

    /// `:60344-60372` — the two jitter draws fire BEFORE the range gate:
    /// a gate-passing entry beyond 700px still consumes them but never
    /// stops.
    #[test]
    fn entry_beyond_range_draws_two_but_never_stops() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        let mut rng = UnifiedRandom::new(44);
        let mut shots = Vec::new();
        // dx ≈ 891 > 700 + the ±40 jitter reach.
        elf_archer_ai(&mut s, &w, &target(1900.0, 600.0), ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 0.0);
        assert_eq!(s.ai[2], 0.0);
        let mut probe = UnifiedRandom::new(44);
        probe.next_range(-40, 41);
        probe.next_range(-40, 41);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    // ---- the fire tick (NPC.cs:59893-60310) ----

    /// The RNG WITNESS: at ai[1] == 55 the fire draws exactly two
    /// Next(-40, 41) (X then Y) and the shot is the exact composition —
    /// the |dx|*0.1 lead, the jitter, the 11f normalisation, the
    /// one-step origin shift. The stream afterwards aligns with a
    /// manual replay of the same two draws.
    #[test]
    fn fire_consumes_two_draws_in_csharp_order() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 56.0; // the :59776-59779 decrement lands on 55
        let t = target(1300.0, 600.0);
        let mut rng = UnifiedRandom::new(12345);
        let mut shots = Vec::new();
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(shots.len(), 1);
        assert_eq!(s.ai[1], 55.0);
        // The manual replay — the same seed, the same two draws.
        let mut probe = UnifiedRandom::new(12345);
        let (cx, cy) = (1009.0f32, 620.0f32);
        let (pcx, pcy) = (1310.0f32, 621.0f32);
        let mut ax = pcx - cx;
        let lead = ax.abs() * 0.1;
        let mut ay = pcy - cy - lead;
        ax += probe.next_range(-40, 41) as f32;
        ay += probe.next_range(-40, 41) as f32;
        let k = 11.0 / (ax * ax + ay * ay).sqrt();
        ax *= k;
        ay *= k;
        assert_eq!(
            shots[0],
            FrostArcherShot {
                kind: 82,
                x: cx + ax,
                y: cy + ay,
                vx: ax,
                vy: ay,
                damage: 45,
            }
        );
        // `:60287-60309` — the octant re-pick on the fired velocity.
        assert_eq!(s.ai[2], aim_octant(ax, ay));
        // Stream alignment: the next draws match the replay's continuation.
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// The other half of the witness: a stopped tick that is NOT the
    /// fire tick consumes ZERO draws and only runs the stop damp +
    /// sprite mirror (`:60318-60319`).
    #[test]
    fn stopped_non_fire_ticks_leave_the_stream_untouched() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 100.0;
        s.vx = 1.0;
        s.direction = -1;
        s.sprite_direction = 1;
        let mut rng = UnifiedRandom::new(999);
        let mut probe = UnifiedRandom::new(999);
        let mut shots = Vec::new();
        elf_archer_ai(&mut s, &w, &target(1300.0, 600.0), ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 99.0);
        assert_eq!(s.vx, 0.9);
        assert_eq!(s.sprite_direction, -1);
        assert!(shots.is_empty());
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// `:60311-60315` — going airborne mid-stop wakes the archer
    /// (ai[2] = ai[1] = 0) with no draws; the walk arm then runs.
    #[test]
    fn airborne_wakes_the_stop() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 80.0;
        s.vy = 1.5;
        let mut rng = UnifiedRandom::new(55);
        let mut probe = UnifiedRandom::new(55);
        let mut shots = Vec::new();
        elf_archer_ai(&mut s, &w, &target(1300.0, 600.0), ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!((s.ai[1], s.ai[2]), (0.0, 0.0));
        assert!(shots.is_empty());
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// `:59781-59787` — the justHit interrupt drops ai[1] to 30 (below
    /// the fire tick 55) and clears the octant: no shot can leak, and
    /// the grounded archer re-enters on the SAME tick (ai[1] <= 0 fails
    /// — 30 > 0 — so it walks instead; the entry resumes 30 ticks later).
    #[test]
    fn just_hit_interrupts_without_a_shot() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 56.0; // would fire this tick without the interrupt
        let mut rng = UnifiedRandom::new(66);
        let mut probe = UnifiedRandom::new(66);
        let mut shots = Vec::new();
        let tick = ArcherTick { just_hit: true, confused: false };
        elf_archer_ai(&mut s, &w, &target(1300.0, 600.0), tick, &mut rng, &mut shots);
        assert_eq!((s.ai[1], s.ai[2]), (30.0, 0.0));
        assert!(shots.is_empty());
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// `:59888-59892` — Confused zeroes both timers before the stopped
    /// arm; the grounded archer then re-enters the same tick (the entry
    /// gates pass), drawing the entry's two — never the fire's.
    #[test]
    fn confused_clears_then_reentries() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 56.0;
        let mut rng = UnifiedRandom::new(77);
        let mut shots = Vec::new();
        let tick = ArcherTick { just_hit: false, confused: true };
        elf_archer_ai(&mut s, &w, &target(1300.0, 600.0), tick, &mut rng, &mut shots);
        assert!(shots.is_empty());
        assert_eq!(s.ai[1], 110.0); // the entry re-latched
        let mut probe = UnifiedRandom::new(77);
        probe.next_range(-40, 41);
        probe.next_range(-40, 41);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    // ---- the full cycle ----

    /// The 110-tick cycle end to end: entry (2 draws) → the decrement
    /// walks 110 → 55, the fire on the tick that READS 56 (2 draws) →
    /// 54 quiet stop ticks → the wake at ai[1] <= 0, which RE-ENTERS on
    /// the SAME tick (the entry gates pass — 2 draws). Total exactly
    /// 6 draws over 111 ticks, matching a same-seeded probe replay.
    #[test]
    fn the_full_cycle_consumes_exactly_six_draws() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        let t = target(1300.0, 600.0);
        let mut rng = UnifiedRandom::new(4242);
        let mut shots = Vec::new();
        // Tick 1: the entry.
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!((s.ai[1], s.ai[2]), (110.0, 3.0));
        // Ticks 2..56: the decrement walks 110 → 55; the fire lands on
        // the tick that READS 56 (55 stop ticks including the fire).
        for _ in 0..55 {
            elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        }
        assert_eq!(shots.len(), 1);
        assert_eq!(s.ai[1], 55.0);
        // Ticks 57..110: 54 quiet stop ticks (55 → 1).
        for _ in 0..54 {
            elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        }
        assert_eq!(s.ai[1], 1.0);
        assert_eq!(shots.len(), 1);
        // Tick 111: the decrement hits 0 → the wake (`:60311-60315`),
        // then the entry re-latches on the SAME tick (grounded, gates
        // pass) — the C# has no gap between the cycles.
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 110.0);
        assert_eq!(shots.len(), 1);
        // Exactly six Next(-40, 41) draws over the 111 ticks.
        let mut probe = UnifiedRandom::new(4242);
        for _ in 0..6 {
            probe.next_range(-40, 41);
        }
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    // ---- the walk arm (NPC.cs:60407-60483) ----

    /// `:60409-60411` + `:60467-60482` — the cap-1 walk with the 0.07
    /// accel (the defaults, NOT the sibling walker table's rows — 350 is
    /// excluded from that walker by `:59001`).
    #[test]
    fn walk_accelerates_to_the_default_cap() {
        let w = air();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        // Far player, dead — the entry never fires; the walk runs.
        let mut t = target(5000.0, 600.0);
        t.dead = true;
        let mut rng = UnifiedRandom::new(1);
        let mut shots = Vec::new();
        for _ in 0..200 {
            elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        }
        assert_eq!(s.vx, 1.0);
        // One accel step from rest is exactly 0.07.
        let mut s2 = FrostMobBState::elf_archer(1000.0, 600.0);
        elf_archer_ai(&mut s2, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s2.vx, 0.07);
        // Facing left mirrors the arm.
        let mut s3 = FrostMobBState::elf_archer(1000.0, 600.0);
        s3.direction = -1;
        elf_archer_ai(&mut s3, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s3.vx, -0.07);
    }

    /// `:60460-60466` — the over-cap brake damps BOTH components ×0.8
    /// when grounded; airborne it does not fire (and the accel arms are
    /// skipped — the velocity is untouched).
    #[test]
    fn walk_over_cap_brake_is_grounded_only() {
        let w = air();
        let mut t = target(5000.0, 600.0);
        t.dead = true;
        let mut rng = UnifiedRandom::new(2);
        let mut shots = Vec::new();
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.vx = 3.0;
        s.vy = 0.0;
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.vx, 3.0 * 0.8);
        let mut s2 = FrostMobBState::elf_archer(1000.0, 600.0);
        s2.vx = 3.0;
        s2.vy = 1.5;
        elf_archer_ai(&mut s2, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!((s2.vx, s2.vy), (3.0, 1.5));
    }

    // ---- the dispatch seam ----

    /// The seam claims exactly 350; the sibling's set and every other id
    /// fall through untouched (no state writes, no draws).
    #[test]
    fn dispatch_claims_only_350() {
        let w = air();
        let t = target(1300.0, 600.0);
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        let mut rng = UnifiedRandom::new(3);
        let mut shots = Vec::new();
        assert!(elf_archer_ai_step(350, &mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots));
        for id in [0u16, 3, 110, 214, 216, 338, 341, 347, 349, 351, 352, 381, 382, 520] {
            let mut s2 = FrostMobBState::elf_archer(1000.0, 600.0);
            let before = (s2.vx, s2.ai[1]);
            assert!(!elf_archer_ai_step(id, &mut s2, &w, &t, ArcherTick::default(), &mut rng, &mut shots));
            assert_eq!((s2.vx, s2.ai[1]), before);
        }
    }

    // ---- the AI_003 head retarget (a04-s029-1) ----

    /// `:58014`/`:58047` — the head `TargetClosest()` runs on EVERY tick,
    /// not just the stopped ones (the walking archer re-faces), and honours
    /// the `ai[3] < num58` stuck gate (`num58` = 60 for 350, `:57711`). A
    /// far, dead target keeps the entry arm out of the way, so a walking
    /// tick shows exactly the one head call.
    #[test]
    fn walking_ticks_run_the_head_retarget() {
        let w = air();
        let mut t = target(5000.0, 600.0);
        t.dead = true;
        let mut rng = UnifiedRandom::new(7);
        let mut shots = Vec::new();
        let mut calls = 0u32;
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        elf_archer_ai_retarget(
            &mut s,
            &w,
            &t,
            ArcherTick::default(),
            &mut rng,
            &mut shots,
            &mut |_st: &mut FrostMobBState| calls += 1,
        );
        assert_eq!(s.ai[2], 0.0, "still walking");
        assert_eq!(calls, 1, "the head retarget runs while walking");
        // `ai[3] >= num58` suppresses the head call (the C# takes the
        // `else if` at `:58053` instead).
        let mut s2 = FrostMobBState::elf_archer(1000.0, 600.0);
        s2.ai[3] = 60.0;
        let mut calls2 = 0u32;
        elf_archer_ai_retarget(
            &mut s2,
            &w,
            &t,
            ArcherTick::default(),
            &mut rng,
            &mut shots,
            &mut |_st: &mut FrostMobBState| calls2 += 1,
        );
        assert_eq!(calls2, 0, "the stuck gate suppresses the head retarget");
    }

    // ---- the netUpdate stamps (a02-0113, NPC.cs:59786/60089/60374) ----

    /// The three C# `netUpdate = true` stamps of the shooter block set
    /// [`FrostMobBState::net_update`]: the justHit interrupt (`:59786`), the
    /// fire tick (`:60089`) and the aggression entry (`:60374`); quiet ticks
    /// leave the per-tick latch clear.
    #[test]
    fn a02_0113_net_update_stamps_on_just_hit_fire_and_entry() {
        let w = air();
        let t = target(1300.0, 600.0);
        let mut shots = Vec::new();

        // `:59786` — justHit on a stopped non-fire tick (ai[1] stays 30 > 0,
        // so the entry cannot re-latch on the same tick).
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 100.0;
        let mut rng = UnifiedRandom::new(66);
        let tick = ArcherTick { just_hit: true, confused: false };
        elf_archer_ai(&mut s, &w, &t, tick, &mut rng, &mut shots);
        assert_eq!((s.ai[1], s.ai[2]), (30.0, 0.0));
        assert!(s.net_update, "justHit stamps netUpdate (`:59786`)");

        // `:60089` — the fire tick (ai[1] reads 56 → 55 after the decrement).
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        s.ai[2] = 3.0;
        s.ai[1] = 56.0;
        let mut rng = UnifiedRandom::new(12345);
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(shots.len(), 1);
        assert!(s.net_update, "the fire stamps netUpdate (`:60089`)");

        // `:60374` — the aggression entry (grounded, idle, in range).
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        let mut rng = UnifiedRandom::new(11);
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!((s.ai[1], s.ai[2]), (110.0, 3.0));
        assert!(s.net_update, "the entry stamps netUpdate (`:60374`)");
        // The next quiet stopped tick (110 → 109, not the fire tick 55)
        // clears the per-tick latch.
        elf_archer_ai(&mut s, &w, &t, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 109.0);
        assert!(!s.net_update, "the latch is per tick");

        // Out-of-range entry (draws the two jitter rolls, fails `:60372`)
        // and a dead player in range both leave the latch clear.
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        let mut far = target(1900.0, 600.0);
        elf_archer_ai(&mut s, &w, &far, ArcherTick::default(), &mut rng, &mut shots);
        assert_eq!(s.ai[1], 0.0);
        assert!(!s.net_update, "the stamp sits inside the `< num180` gate (`:60372-60374`)");
        far = target(1300.0, 600.0);
        far.dead = true;
        let mut s = FrostMobBState::elf_archer(1000.0, 600.0);
        elf_archer_ai(&mut s, &w, &far, ArcherTick::default(), &mut rng, &mut shots);
        assert!(!s.net_update, "a dead-player entry stamps nothing");
    }
}
