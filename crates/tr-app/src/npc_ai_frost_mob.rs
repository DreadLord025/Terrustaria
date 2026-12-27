//! Frost Moon mob AI — S1-F-13c slice D (the non-boss Snow Moon machines).
//!
//! The C# arms ported here, keyed by the vanilla `NPC.type` / `aiStyle`:
//!
//! * **Flocko (352, aiStyle 63)** — the spinning snowflake chaser
//!   (`NPC.cs:34329-34376`, the `aiStyle == 63` arm of `NPC.AI`).
//! * **ElfCopter (347, aiStyle 62)** — the hover-and-shoot helicopter
//!   (`NPC.cs:34276-34328`); its six `Main.rand` draws ride the caller's
//!   stream in the C# order (the RNG witness tests below).
//! * **PresentMimic (341, aiStyle 25)** — the disguised-present hopper
//!   (`NPC.cs:25708-25800`, the `aiStyle == 25` arm; the type-341 terms
//!   `flag40`/`ai[3] = 1f` are kept verbatim).
//! * **The aiStyle-3 walkers** — ZombieElf/Beard/Girl (338/339/340),
//!   GingerbreadMan (342), Yeti (343), Nutcracker (348),
//!   NutcrackerSpinning (349), Krampus (351): the per-type velocity arms
//!   of `AI_003_Fighters` (`NPC.cs:58081-58118` the 349 spin arm,
//!   `:58232-58257` the cap-2 group, `:58284-58418` the `num84` group)
//!   plus the Nutcracker's 55%-hp transform gate (`NPC.cs:57707-57710`).
//!
//! **Deferred (documented in docs/ANALYSIS.md, S1-F-13c slice D):**
//! ElfArcher (350)'s stop-and-fire machine (the shared shooter block
//! `NPC.cs:59759-60493` — the same block the martian shooters ride), the
//! AI_003 shared stuck/jump/collision core (`:56496-58080` + the movement
//! tail — it lands with the full AI_003 migration, S1-D-3p's note), the
//! `FindFrame` animation arms (cases 351:76685 / 343:76731 Krampus/Yeti,
//! 350:77051 ElfArcher, 348/349/342:77228-77295 Nutcracker/GingerbreadMan,
//! 347:73303 ElfCopter, 352:73359 Flocko, 341:74392 PresentMimic), and the three
//! bosses Everscream (344) / IceQueen (345) / SantaNK1 (346) — worker C's
//! `task/S1-F-13c-boss-ai` row.
//!
//! **Integration seam / dependency:** the `NpcKind` variants + the full
//! `SetDefaults` rows for 338-352 are owned by the parallel workers A
//! (`task/S1-F-13c-defaults-a`, 338-344) and B
//! (`task/S1-F-13c-defaults-b`, 345-352). Until they land, this module is
//! deliberately disjoint: the machines run on the plain [`FrostMobState`]
//! (the AI-visible subset of `NPC`'s fields) and the dispatch
//! ([`frost_mob_ai_step`]) keys on the vanilla type id + the C# `aiStyle`.
//! The wiring worker copies `Npc`'s fields in/out and calls
//! `npc_target::target_closest` where the C# arms call `TargetClosest()`
//! (each machine documents its call sites); the sizes/scales/lifeMax
//! below are the AI-relevant `SetDefaults` inputs, cited per row — they
//! must agree with A/B's tables when those land.

// The pure dispatch seam (`frost_mob_ai_step`) stays test-only — the live
// wiring below (`frost_mob_step`, S1-D-3 W-6) calls the machines directly
// so each `TargetClosest()` site keeps its C# position.
#![allow(dead_code)]

use crate::npc::{Npc, NpcKind, GRAVITY, MAX_FALL};
use crate::npc_ai::WalkerParams;
use crate::npc_ai_frost_mob_b::{
    elf_archer_ai_retarget, ArcherTick, FrostArcherShot, FrostArcherTarget, FrostMobBState,
};
use crate::npc_target::{session_candidate_for, target_closest};
use crate::player::Player;
use tr_core::{UnifiedRandom, World, TILE_PX};

/// The non-boss Frost Moon kinds this module owns, with their vanilla
/// `NPCID` values (`NPCID.cs:11747-11775`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrostMobKind {
    /// `NPCID.ZombieElf` (338) — `NPCID.cs:11747`.
    ZombieElf,
    /// `NPCID.ZombieElfBeard` (339) — `NPCID.cs:11749`.
    ZombieElfBeard,
    /// `NPCID.ZombieElfGirl` (340) — `NPCID.cs:11751`.
    ZombieElfGirl,
    /// `NPCID.PresentMimic` (341) — `NPCID.cs:11753`.
    PresentMimic,
    /// `NPCID.GingerbreadMan` (342) — `NPCID.cs:11755`.
    GingerbreadMan,
    /// `NPCID.Yeti` (343) — `NPCID.cs:11757`.
    Yeti,
    /// `NPCID.ElfCopter` (347) — `NPCID.cs:11765`.
    ElfCopter,
    /// `NPCID.Nutcracker` (348) — `NPCID.cs:11767`.
    Nutcracker,
    /// `NPCID.NutcrackerSpinning` (349) — `NPCID.cs:11769`.
    NutcrackerSpinning,
    /// `NPCID.ElfArcher` (350) — `NPCID.cs:11771`. The shooter machine is
    /// deferred (the shared block `NPC.cs:59759-60493`); only the kind
    /// row + aiStyle exist here so the dispatch can name it.
    ElfArcher,
    /// `NPCID.Krampus` (351) — `NPCID.cs:11773`.
    Krampus,
    /// `NPCID.Flocko` (352) — `NPCID.cs:11775`.
    Flocko,
}

impl FrostMobKind {
    /// The vanilla `NPC.type` (`NPCID.cs:11747-11775`). The bosses
    /// 344/345/346 are NOT in this map — worker C owns them.
    pub fn type_id(self) -> u16 {
        match self {
            Self::ZombieElf => 338,
            Self::ZombieElfBeard => 339,
            Self::ZombieElfGirl => 340,
            Self::PresentMimic => 341,
            Self::GingerbreadMan => 342,
            Self::Yeti => 343,
            Self::ElfCopter => 347,
            Self::Nutcracker => 348,
            Self::NutcrackerSpinning => 349,
            Self::ElfArcher => 350,
            Self::Krampus => 351,
            Self::Flocko => 352,
        }
    }

    /// The reverse map — `None` for every id outside the non-boss set
    /// (the bosses 344-346 included: worker C's row).
    pub fn from_type(t: u16) -> Option<Self> {
        Some(match t {
            338 => Self::ZombieElf,
            339 => Self::ZombieElfBeard,
            340 => Self::ZombieElfGirl,
            341 => Self::PresentMimic,
            342 => Self::GingerbreadMan,
            343 => Self::Yeti,
            347 => Self::ElfCopter,
            348 => Self::Nutcracker,
            349 => Self::NutcrackerSpinning,
            350 => Self::ElfArcher,
            351 => Self::Krampus,
            352 => Self::Flocko,
            _ => return None,
        })
    }

    /// The C#'s `this.aiStyle` — the `SetDefaults` assignment lines:
    /// 338-340 `NPC.cs:13325` (3), 341 `:13358` (25), 342 `:13371` (3),
    /// 343 `:13384` (3), 347 `:13444` (62), 348 `:13460` (3),
    /// 349 `:13474` (3), 350 `:13488` (3), 351 `:13501` (3),
    /// 352 `:13515` (63).
    pub fn ai_style(self) -> u8 {
        match self {
            Self::PresentMimic => 25,
            Self::ElfCopter => 62,
            Self::Flocko => 63,
            _ => 3,
        }
    }

    /// The AI-relevant `SetDefaults` inputs: `(width, height, scale,
    /// lifeMax)` — `NPC.cs:13321-13353` (338-340), `:13354-13366` (341),
    /// `:13367-13379` (342), `:13380-13394` (343), `:13440-13455` (347),
    /// `:13456-13483` (348/349), `:13484-13496` (350), `:13497-13510`
    /// (351), `:13511-13527` (352). The full stat rows (damage/defense/
    /// value/knockBackResist/…) are workers A/B's tables.
    pub fn ai_defaults(self) -> (f32, f32, f32, i32) {
        match self {
            Self::ZombieElf => (18.0, 40.0, 1.0, 600),
            Self::ZombieElfBeard => (18.0, 40.0, 1.05, 700),
            Self::ZombieElfGirl => (18.0, 40.0, 0.9, 500),
            Self::PresentMimic => (24.0, 24.0, 1.0, 900),
            Self::GingerbreadMan => (18.0, 40.0, 1.0, 750),
            Self::Yeti => (38.0, 78.0, 1.0, 3500),
            Self::ElfCopter => (50.0, 50.0, 1.0, 1200),
            Self::Nutcracker | Self::NutcrackerSpinning => (28.0, 76.0, 1.0, 1800),
            Self::ElfArcher => (18.0, 40.0, 1.0, 900),
            Self::Krampus => (18.0, 90.0, 1.0, 2500),
            Self::Flocko => (54.0, 54.0, 1.0, 450),
        }
    }
}

/// The AI-visible subset of `NPC`'s fields the machines read/write. The
/// wiring worker copies these in/out of `Npc` (position/velocity/ai/
/// localAI/direction/spriteDirection/rotation/life/timeLeft); the
/// `noGravity`/`noTileCollide` flyers (347/352) integrate the velocity
/// directly, the walkers/mimic ride the caller's collision pass.
#[derive(Clone, Copy, Debug)]
pub struct FrostMobState {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// `NPC.ai[0..3]`.
    pub ai: [f32; 4],
    /// `NPC.localAI[0..3]`.
    pub local_ai: [f32; 4],
    /// `Entity.direction`.
    pub direction: i32,
    /// `NPC.spriteDirection`.
    pub sprite_direction: i32,
    pub rotation: f32,
    /// `NPC.life`/`lifeMax`.
    pub life: i32,
    pub life_max: i32,
    /// `Entity.width`/`height` (the `SetDefaults` box).
    pub width: f32,
    pub height: f32,
    /// `NPC.scale` (the GingerbreadMan's `num83` scale term reads it).
    pub scale: f32,
    /// `NPC.timeLeft` — the port's `despawn_timer` convention: -1 = the
    /// unset window, `EncourageDespawn` only ever lowers it
    /// (`NPC.cs:7283-7290`, `npc.rs`'s `encourage_despawn`).
    pub despawn_timer: i32,
}

impl FrostMobState {
    /// A fresh mob at (x, y) with the `SetDefaults` AI inputs and the
    /// C#'s field defaults (`ai`/`localAI` zeroed, direction 1).
    pub fn new(kind: FrostMobKind, x: f32, y: f32) -> Self {
        let (width, height, scale, life_max) = kind.ai_defaults();
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            ai: [0.0; 4],
            local_ai: [0.0; 4],
            direction: 1,
            sprite_direction: 1,
            rotation: 0.0,
            life: life_max,
            life_max,
            width,
            height,
            scale,
            despawn_timer: -1,
        }
    }

    /// `Entity.Center` (`Entity.cs:50-55`): position + size/2.
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    /// `NPC.EncourageDespawn` (`NPC.cs:7283-7290`): only ever LOWERS the
    /// `timeLeft` window (the port's -1 = unset convention).
    fn encourage_despawn(&mut self, ticks: i32) {
        if self.despawn_timer < 0 || self.despawn_timer > ticks {
            self.despawn_timer = ticks;
        }
    }
}

/// The resolved `Main.player[this.target]` box. The C# arms call
/// `TargetClosest()` at their top (Flocko `NPC.cs:34331`, ElfCopter
/// `:34278`, PresentMimic `:25720`/`:25736`/`:25771` under `!flag40`);
/// the wiring worker runs `npc_target::target_closest` at those points
/// and passes the picked slot here.
#[derive(Clone, Copy, Debug)]
pub struct FrostTarget {
    /// `Player.position.X`/`Y`.
    pub x: f32,
    pub y: f32,
    /// `Player.width`/`height` (the live player hitbox).
    pub width: f32,
    pub height: f32,
}

impl FrostTarget {
    /// `Player.Center` (`Entity.cs:50-55`).
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
}

/// A hostile-shot request — `Projectile.NewProjectile`'s
/// `(X, Y, SpeedX, SpeedY, Type, Damage, KnockBack)` payload
/// (`NPC.cs:34325` for the copter's 180). KnockBack is 0f at every call
/// site ported here, so it is not carried.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrostShot {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
}

/// **Flocko (352)** — the `aiStyle == 63` arm (`NPC.cs:34329-34376`),
/// verbatim: the 11f aim from `Center + (direction*20, 6)`, the day
/// reversal, the `ai[0]` spin latch (20 ticks inside 200px), the
/// 50/51 → 10/11 → 7/8 chase lerps by distance and the `velocity.X*0.15`
/// tilt. `TargetClosest()` (`:34331`) is the caller's job (see
/// [`FrostTarget`]). No RNG draws, no gravity (`noGravity` +
/// `noTileCollide`, `NPC.cs:13523-13524`) — the caller integrates.
pub fn flocko_ai(s: &mut FrostMobState, target: &FrostTarget, day_time: bool) {
    // `:34332-34333` — num953 = 11f; vector120 = Center + (dir*20, +6).
    let num953 = 11.0f32;
    let (cx, cy) = s.center();
    let v_x = cx + (s.direction * 20) as f32;
    let v_y = cy + 6.0;
    let (pcx, pcy) = target.center();
    let mut num954 = pcx - v_x;
    // `:34335` — the aim's Y uses the player's CENTER (unlike the
    // copter's chase, which uses position.Y).
    let mut num955 = pcy - v_y;
    let num956 = (num954 * num954 + num955 * num955).sqrt();
    let num957 = num953 / num956;
    num954 *= num957;
    num955 *= num957;
    // `:34340-34344` — the day reversal.
    if day_time {
        num954 = 0.0 - num954;
        num955 = 0.0 - num955;
    }
    // `:34345-34362` — the spin latch.
    s.ai[0] -= 1.0;
    if num956 < 200.0 || s.ai[0] > 0.0 {
        if num956 < 200.0 {
            s.ai[0] = 20.0;
        }
        s.direction = if s.vx < 0.0 { -1 } else { 1 };
        s.rotation += s.direction as f32 * 0.3;
        return;
    }
    // `:34363-34374` — the distance-tiered chase lerps.
    s.vx = (s.vx * 50.0 + num954) / 51.0;
    s.vy = (s.vy * 50.0 + num955) / 51.0;
    if num956 < 350.0 {
        s.vx = (s.vx * 10.0 + num954) / 11.0;
        s.vy = (s.vy * 10.0 + num955) / 11.0;
    }
    if num956 < 300.0 {
        s.vx = (s.vx * 7.0 + num954) / 8.0;
        s.vy = (s.vy * 7.0 + num955) / 8.0;
    }
    // `:34375`.
    s.rotation = s.vx * 0.15;
}

/// **ElfCopter (347)** — the `aiStyle == 62` arm (`NPC.cs:34276-34328`),
/// verbatim. The six `Main.rand` draws of the shot arm (`:34314-34325`)
/// ride `rng` in the C# order: `Next(-35,36)` ×2 (aim jitter),
/// `Next(-20,21)` ×2 (aim scale, ×0.015), `Next(-20,21)` ×2 (speed
/// scale, ×0.0125). The `Main.netMode != 1` gate (`:34306`) rides
/// [`elf_copter_ai_net`]'s `net_mode` (A02-0027); this wrapper keeps the
/// server/local `0` for the pure dispatch and the module witnesses.
/// `TargetClosest()` (`:34278`)
/// is the caller's job. `Collision.CanHit(Center,1,1, player.Center,1,1)`
/// (`:34289`) rides the shared `projectile::can_hit` walk.
pub fn elf_copter_ai(
    s: &mut FrostMobState,
    world: &World,
    target: &FrostTarget,
    day_time: bool,
    rng: &mut UnifiedRandom,
    shots: &mut Vec<FrostShot>,
) {
    elf_copter_ai_net(s, world, target, day_time, rng, shots, 0);
}

/// [`elf_copter_ai`] with the live `Main.netMode` (A02-0027): a client
/// (`net_mode == 1`) skips the `localAI[0]` cadence, the six shot draws and
/// the shot (`NPC.cs:34306` `&& Main.netMode != 1`).
pub(crate) fn elf_copter_ai_net(
    s: &mut FrostMobState,
    world: &World,
    target: &FrostTarget,
    day_time: bool,
    rng: &mut UnifiedRandom,
    shots: &mut Vec<FrostShot>,
    net_mode: u8,
) {
    // `:34279-34280` — the tilt + sprite flip BEFORE the velocity update.
    s.rotation = s.vx.abs() * s.direction as f32 * 0.1;
    s.sprite_direction = s.direction;
    // `:34281-34288` — num945 = 7f; vector119 = Center + (dir*20, +6).
    let num945 = 7.0f32;
    let (cx, cy) = s.center();
    let v_x = cx + (s.direction * 20) as f32;
    let v_y = cy + 6.0;
    let (pcx, pcy) = target.center();
    let mut num946 = pcx - v_x;
    // `:34284` — the CHASE aim's Y uses position.Y (the top), not Center.
    let mut num947 = target.y - v_y;
    let num948 = (num946 * num946 + num947 * num947).sqrt();
    let num949 = num945 / num948;
    num946 *= num949;
    num947 *= num949;
    // `:34289` — the 1×1 centre LOS walk.
    let flag66 = crate::projectile::can_hit(world, cx, cy, 1.0, 1.0, pcx, pcy, 1.0, 1.0);
    // `:34290-34297` — the day flee + EncourageDespawn(10).
    if day_time {
        let num950 = 60.0f32;
        s.vx = (s.vx * (num950 - 1.0) - num946) / num950;
        s.vy = (s.vy * (num950 - 1.0) - num947) / num950;
        s.encourage_despawn(10);
        return;
    }
    // `:34298-34304` — the far/no-LOS approach.
    if num948 > 600.0 || !flag66 {
        let num951 = 60.0f32;
        s.vx = (s.vx * (num951 - 1.0) + num946) / num951;
        s.vy = (s.vy * (num951 - 1.0) + num947) / num951;
        return;
    }
    // `:34305-34326` — the hover + the 15-tick shot cadence.
    s.vx *= 0.98;
    s.vy *= 0.98;
    if s.vx.abs() < 1.0 && s.vy.abs() < 1.0 && net_mode != 1 {
        s.local_ai[0] += 1.0;
        if s.local_ai[0] >= 15.0 {
            s.local_ai[0] = 0.0;
            // `:34312-34313` — the shot aim re-derives from the player's
            // CENTER.Y (the chase used position.Y).
            num946 = pcx - v_x;
            num947 = pcy - v_y;
            // `:34314-34317` — draws 1-4, in order.
            num946 += rng.next_range(-35, 36) as f32;
            num947 += rng.next_range(-35, 36) as f32;
            num946 *= 1.0 + rng.next_range(-20, 21) as f32 * 0.015;
            num947 *= 1.0 + rng.next_range(-20, 21) as f32 * 0.015;
            // `:34318-34322` — the 10f normalisation.
            let num949b = 10.0 / (num946 * num946 + num947 * num947).sqrt();
            num946 *= num949b;
            num947 *= num949b;
            // `:34323-34325` — draws 5-6 ride the SpeedX/SpeedY arguments;
            // Type 180 (Ice Spike), Damage 32, KnockBack 0f.
            shots.push(FrostShot {
                kind: 180,
                x: v_x,
                y: v_y,
                vx: num946 * (1.0 + rng.next_range(-20, 21) as f32 * 0.0125),
                vy: num947 * (1.0 + rng.next_range(-20, 21) as f32 * 0.0125),
                damage: 32,
            });
        }
    }
}

/// **PresentMimic (341)** — the `aiStyle == 25` arm (`NPC.cs:25708-25800`)
/// with the type-341 terms kept: `flag40 = type == 341 && !Main.snowMoon`
/// (`:25710` — outside the event the mimic never re-targets) and the
/// forced `ai[3] = 1f` (`:25728-25731`). The one-time `ai[3] == 0` block
/// (`:25711-25727`) still runs its `position.X += 8f` nudge and the
/// layer pick (whose `TargetClosest` at `:25720` the caller mirrors when
/// the wiring lands); `Main.UnderworldLayer` is `maxTilesY - 200`
/// (`Main.cs:3000`). The hop cycle: 12 ticks then 20 (`:25757-25766`),
/// the alternating (3.5, -4) / (2.5, -8) hops (`:25778-25789`), the
/// airborne ±0.1 drift (`:25792-25799`). Gravity/collision integration
/// is the caller's (the mimic is a grounded walker).
pub fn present_mimic_ai(
    s: &mut FrostMobState,
    world: &World,
    target: &FrostTarget,
    snow_moon: bool,
) {
    let _ = present_mimic_ai_retarget(s, world, target, snow_moon, &mut |_| {});
}

/// The wired form (S1-D-3 W-6): `retarget` runs at each C# `TargetClosest()`
/// site (`NPC.cs:25720` the layer pick, `:25736` the idle arm under
/// `!flag40`, `:25771` the hop launch under `!flag40`) and syncs the picked
/// facing back into `s.direction`. The pure [`present_mimic_ai`] passes a
/// no-op so the module tests keep the resolved-target form.
///
/// A02-0111 — returns the C# `netUpdate` flag: `true` at the three
/// `netUpdate = true` sites of the arm (`:25745` wake on movement, `:25752`
/// wake on overlap/damage, `:25790` hop launch). The wiring ORs it into
/// `npc.net_update`.
pub fn present_mimic_ai_retarget(
    s: &mut FrostMobState,
    world: &World,
    target: &FrostTarget,
    snow_moon: bool,
    retarget: &mut dyn FnMut(&mut FrostMobState),
) -> bool {
    // `:25710`.
    let flag40 = !snow_moon;
    // `:25711-25727` — the one-time placement nudge + layer pick.
    if s.ai[3] == 0.0 {
        s.x += 8.0;
        let underworld_layer = (world.height - 200) as f32;
        if s.y / 16.0 > underworld_layer {
            s.ai[3] = 3.0;
        } else if (s.y / 16.0) as f64 > world.world_surface {
            // `:25720` — TargetClosest().
            retarget(s);
            s.ai[3] = 2.0;
        } else {
            s.ai[3] = 1.0;
        }
    }
    // `:25728-25731` — the 341/629 override.
    s.ai[3] = 1.0;
    if s.ai[0] == 0.0 {
        // `:25732-25737` — the idle arm re-targets under !flag40.
        if !flag40 {
            retarget(s);
        }
        // `:25742-25753` — the disguised idle: wake on movement, on the
        // ±100px inflated overlap, or on any damage. Both wake arms set
        // `netUpdate = true` (`:25745`, `:25752`; A02-0111).
        if s.vx != 0.0 || s.vy < 0.0 || s.vy as f64 > 0.3 {
            s.ai[0] = 1.0;
            return true;
        }
        // `:25748-25749` — the int-truncated rectangles.
        let (mx, my, mw, mh) = (
            s.x as i32 - 100,
            s.y as i32 - 100,
            s.width as i32 + 200,
            s.height as i32 + 200,
        );
        let (px, py, pw, ph) = (
            target.x as i32,
            target.y as i32,
            target.width as i32,
            target.height as i32,
        );
        let intersects = mx < px + pw && px < mx + mw && my < py + ph && py < my + mh;
        if intersects || s.life < s.life_max {
            s.ai[0] = 1.0;
            return true;
        }
        false
    } else if s.vy == 0.0 {
        // `:25755-25791` — the grounded hop cycle.
        s.ai[2] += 1.0;
        let num335 = if s.ai[1] == 0.0 { 12.0 } else { 20.0 };
        if s.ai[2] < num335 {
            s.vx *= 0.9;
            return false;
        }
        s.ai[2] = 0.0;
        // `:25769-25772` — TargetClosest() under !flag40.
        if !flag40 {
            retarget(s);
        }
        // `:25773-25777`.
        if s.direction == 0 {
            s.direction = -1;
        }
        s.sprite_direction = s.direction;
        // `:25778-25789` — the alternating hops.
        s.ai[1] += 1.0;
        if s.ai[1] == 2.0 {
            s.vx = s.direction as f32 * 2.5;
            s.vy = -8.0;
            s.ai[1] = 0.0;
        } else {
            s.vx = s.direction as f32 * 3.5;
            s.vy = -4.0;
        }
        true // `:25790` — netUpdate = true after the hop velocity.
    } else if s.direction == 1 && s.vx < 1.0 {
        // `:25792-25795`.
        s.vx += 0.1;
        false
    } else if s.direction == -1 && s.vx > -1.0 {
        // `:25796-25799`.
        s.vx -= 0.1;
        false
    } else {
        false
    }
}

/// The `AI_003_Fighters` per-type velocity arms for the Frost walkers —
/// the exact C# branch order: the 349 spin arm first (`NPC.cs:58081-58118`,
/// the type-159-only 0.95 brake at `:58083-58086` does not fire for 349),
/// then the cap-2 group (`:58232-58257`: 343/348/351), then the `num84`
/// group (`:58284-58418`: 338→1.75 `:58315-58318`, 339→1.25 `:58319-58322`,
/// 340→2f `:58323-58326`, 342→1.5×(1+(1-scale)) `:58371-58374`). Returns
/// `None` for kinds whose walk is not a plain velocity arm (350's walk
/// rides the deferred shooter block, `:59759-60493`).
///
/// The shared stuck-counter/jump core (`:56496-58080`) and the collision
/// tail are the full AI_003 migration's scope (S1-D-3p) — this fn is the
/// per-type velocity delta only, the part that differs between the mobs.
pub fn fighter_walk_velocity(
    kind: FrostMobKind,
    vx: f32,
    vy: f32,
    direction: i32,
    scale: f32,
) -> Option<(f32, f32)> {
    let (mut vx, mut vy) = (vx, vy);
    match kind {
        FrostMobKind::NutcrackerSpinning => {
            // `:58087-58117` — the cap-6 spin arm (the 0.99 counter-drift
            // brake on the ground is THIS arm's own, not the cap-2 group's).
            if vx < -6.0 || vx > 6.0 {
                if vy == 0.0 {
                    vx *= 0.8;
                    vy *= 0.8;
                }
            } else if vx < 6.0 && direction == 1 {
                if vy == 0.0 && vx < 0.0 {
                    vx *= 0.99;
                }
                vx += 0.07;
                if vx > 6.0 {
                    vx = 6.0;
                }
            } else if vx > -6.0 && direction == -1 {
                if vy == 0.0 && vx > 0.0 {
                    vx *= 0.99;
                }
                vx -= 0.07;
                if vx < -6.0 {
                    vx = -6.0;
                }
            }
        }
        FrostMobKind::Yeti | FrostMobKind::Nutcracker | FrostMobKind::Krampus => {
            // `:58234-58256` — the cap-2 group, 0.07 accel, no counter brake.
            if vx < -2.0 || vx > 2.0 {
                if vy == 0.0 {
                    vx *= 0.8;
                    vy *= 0.8;
                }
            } else if vx < 2.0 && direction == 1 {
                vx += 0.07;
                if vx > 2.0 {
                    vx = 2.0;
                }
            } else if vx > -2.0 && direction == -1 {
                vx -= 0.07;
                if vx < -2.0 {
                    vx = -2.0;
                }
            }
        }
        FrostMobKind::ZombieElf
        | FrostMobKind::ZombieElfBeard
        | FrostMobKind::ZombieElfGirl
        | FrostMobKind::GingerbreadMan => {
            // `:58286-58374` — the num84 caps.
            let mut num83 = match kind {
                FrostMobKind::ZombieElf => 1.75,
                FrostMobKind::ZombieElfBeard => 1.25,
                FrostMobKind::ZombieElfGirl => 2.0,
                _ => 1.5,
            };
            // `:58371-58374` — the scale term (342 is in the list).
            if kind == FrostMobKind::GingerbreadMan {
                num83 *= 1.0 + (1.0 - scale);
            }
            // `:58375-58413` — the shared accel/clamp (the 466/586 brakes
            // are other types').
            if vx < 0.0 - num83 || vx > num83 {
                if vy == 0.0 {
                    vx *= 0.8;
                    vy *= 0.8;
                }
            } else if vx < num83 && direction == 1 {
                vx += 0.07;
                if vx > num83 {
                    vx = num83;
                }
            } else if vx > 0.0 - num83 && direction == -1 {
                vx -= 0.07;
                if vx < 0.0 - num83 {
                    vx = 0.0 - num83;
                }
            }
        }
        // 350's walk is the shooter block's (`:59759-60493`, deferred); the
        // flyers/mimic never reach AI_003.
        _ => return None,
    }
    Some((vx, vy))
}

/// The Nutcracker's transform gate (`NPC.cs:57707-57710`):
/// `Main.netMode != 1 && type == 348 && life <= lifeMax * 0.55` →
/// `Transform(349)`. The `(double)` cast comparison is kept. The port's
/// netMode is the always-!=1 server/local path. Returns the new type id
/// when the transform fires; the wiring worker swaps the kind (the
/// `Transform` machinery — stat re-roll — is worker B's defaults row).
pub fn nutcracker_transform(kind: FrostMobKind, life: i32, life_max: i32) -> Option<u16> {
    if kind == FrostMobKind::Nutcracker && (life as f64) <= (life_max as f64) * 0.55 {
        Some(349)
    } else {
        None
    }
}

/// The dispatch seam — keyed on the vanilla type id, gated on the C#
/// `aiStyle` (`FrostMobKind::ai_style`). Returns `false` for every id
/// this module does not own (the bosses 344-346 included — worker C).
///
/// The aiStyle-3 arm applies the per-type velocity delta only (the
/// shared AI_003 core is the S1-D-3p migration); 350 is recognised but
/// its shooter machine is deferred, so its step is a no-op that still
/// reports `true` (the kind is claimed). `rng` is consumed ONLY by the
/// copter's shot arm — every other path leaves the stream untouched
/// (the witness tests pin both halves).
pub fn frost_mob_ai_step(
    type_id: u16,
    s: &mut FrostMobState,
    world: &World,
    target: &FrostTarget,
    rng: &mut UnifiedRandom,
    shots: &mut Vec<FrostShot>,
) -> bool {
    let Some(kind) = FrostMobKind::from_type(type_id) else {
        return false;
    };
    match kind.ai_style() {
        63 => flocko_ai(s, target, world.day_time),
        62 => elf_copter_ai(s, world, target, world.day_time, rng, shots),
        25 => present_mimic_ai(s, world, target, world.snow_moon),
        3 => {
            if let Some((vx, vy)) = fighter_walk_velocity(kind, s.vx, s.vy, s.direction, s.scale) {
                s.vx = vx;
                s.vy = vy;
            }
        }
        _ => unreachable!("the Frost mob set only carries aiStyles 3/25/62/63"),
    }
    true
}

// =====================================================================
// The live wiring (S1-D-3 W-6, census slice W-6): `Npc` copy-in/out over
// the pure machines above. The kinds wired here are exactly the census's
// UNWIRED mobs — 341 PresentMimic, 347 ElfCopter, 348/349 Nutcracker
// twins, 350 ElfArcher (the sibling `npc_ai_frost_mob_b.rs` machine),
// 352 Flocko. The five WIRED-DELEGATE walkers (338/339/340/342/343/351)
// keep their `update_skeleton` ladder routing; the bosses 344/345/346
// are R41's row (`task/S1-F-13c-wire-bosses`) and are NOT claimed here.
// =====================================================================

/// The `NpcKind` → module-kind map for the wired mob set (the bosses and
/// the ladder-owned walkers are absent by construction).
fn wired_kind(kind: NpcKind) -> Option<FrostMobKind> {
    Some(match kind {
        NpcKind::PresentMimic => FrostMobKind::PresentMimic,
        NpcKind::ElfCopter => FrostMobKind::ElfCopter,
        NpcKind::Nutcracker => FrostMobKind::Nutcracker,
        NpcKind::NutcrackerSpinning => FrostMobKind::NutcrackerSpinning,
        NpcKind::Flocko => FrostMobKind::Flocko,
        _ => return None,
    })
}

/// Copy the AI-visible `Npc` fields into the module state (the module
/// header's field list). `Npc.hp`/`max_hp` are the C# `life`/`lifeMax`,
/// `facing` the `Entity.direction`, `despawn_timer` the `timeLeft`
/// convention (-1 = unset).
fn state_from_npc(npc: &Npc) -> FrostMobState {
    let (w, h) = npc.size();
    FrostMobState {
        x: npc.x,
        y: npc.y,
        vx: npc.vx,
        vy: npc.vy,
        ai: npc.ai,
        local_ai: npc.local_ai,
        direction: npc.facing,
        sprite_direction: npc.sprite_dir,
        rotation: npc.rotation,
        life: npc.hp,
        life_max: npc.max_hp,
        width: w,
        height: h,
        scale: npc.scale,
        despawn_timer: npc.despawn_timer,
    }
}

/// Copy the machine's writes back onto the `Npc`. The position write is
/// kept (the mimic's one-time +8 nudge, `NPC.cs:25713`); the flyers'
/// integration happens in the machine caller below.
fn state_to_npc(npc: &mut Npc, s: &FrostMobState) {
    npc.x = s.x;
    npc.y = s.y;
    npc.vx = s.vx;
    npc.vy = s.vy;
    npc.ai = s.ai;
    npc.local_ai = s.local_ai;
    npc.facing = s.direction;
    npc.sprite_dir = s.sprite_direction;
    npc.rotation = s.rotation;
    npc.despawn_timer = s.despawn_timer;
}

/// The session player as the module's resolved target box (the live
/// `Player.width`/`height` hitbox, `player.rs`'s live fields).
fn frost_target(player: &Player) -> FrostTarget {
    FrostTarget {
        x: player.x,
        y: player.y,
        width: player.width,
        height: player.height,
    }
}

/// `TargetClosest()` at the machine's C# call site: the shared
/// `npc_target::target_closest` scan over the single session candidate
/// (the zombie wiring's convention, `npc.rs::update_zombie`), then the
/// picked facing rides back into the module state's `direction`. The
/// `EverLastingTicker` stamp is 0 (the unported target-line fade's only
/// reader, the zombie precedent). `ai_style` is the machine's C# style.
fn retarget_state(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    s: &mut FrostMobState,
    ai_style: i32,
) {
    // Sync the machine's current position/velocity so the scan's centre
    // math reads the live box (the mimic's nudge moved it).
    npc.x = s.x;
    npc.y = s.y;
    npc.facing = s.direction;
    let cand = session_candidate_for(player, npc.kind);
    target_closest(npc, world, &[cand], true, ai_style, 0);
    s.direction = npc.facing;
}

/// One wired mob tick — the census's UNWIRED set, each machine at its
/// C# arm position with the caller's `UpdateNPCs` stream. Returns `true`
/// when the kind is claimed (the caller routes only the wired kinds).
///
/// RNG census (preserved from the module witnesses): Flocko draws
/// NOTHING (`NPC.cs:34329-34376` has no `Main.rand`); the mimic draws
/// NOTHING (`:25708-25800`); the walkers draw NOTHING (`:56496-58418`);
/// the copter draws exactly SIX on the firing tick (`:34312-34325`,
/// `Next(-35,36)` ×2 → `Next(-20,21)` ×2 → `Next(-20,21)` ×2) and zero
/// otherwise; the archer draws exactly TWO per fire/entry site
/// (`npc_ai_frost_mob_b.rs`'s header census). The transform
/// (`:57707-57710` → `Transform(349)`) draws NOTHING: `TransformVisuals`
/// (`NPC.cs:81943-82013`) has no 348→349 arm, `SetDefaults` is rand-free
/// and `TargetClosest` is the deterministic Manhattan scan.
pub(crate) fn frost_mob_step(
    npc: &mut Npc,
    world: &World,
    player: &mut Player,
    rng: &mut UnifiedRandom,
) -> bool {
    // ---- ElfArcher (350): the sibling shooter machine ----
    if npc.kind == NpcKind::ElfArcher {
        archer_step(npc, world, player, rng);
        return true;
    }
    let Some(kind) = wired_kind(npc.kind) else {
        return false;
    };
    let mut kind = kind;
    let mut s = state_from_npc(npc);
    let target = frost_target(player);
    match kind {
        // aiStyle 63 (`NPC.cs:34329-34376`): TargetClosest at `:34331`,
        // then the pure machine; noGravity + noTileCollide
        // (`SetDefaults :13523-13524`) → the `NPC.UpdateNPC` noTileCollide
        // tail (`:91712-91715` X dead-band, `:91735-91742` oldPosition latch
        // + `position += velocity` + WetCollision strip).
        FrostMobKind::Flocko => {
            retarget_state(npc, world, player, &mut s, 63);
            flocko_ai(&mut s, &target, world.day_time);
            state_to_npc(npc, &s);
            npc.integrate_no_tile_collide(world);
        }
        // aiStyle 62 (`NPC.cs:33922-33969`): TargetClosest at `:33924`;
        // the six shot draws ride `rng` in the C# order; the shot request
        // rides `wants_hostile_shot` (BulletDeadeye 180, 32 dmg,
        // KnockBack 0 — the sim's drain resolves it into the pool).
        FrostMobKind::ElfCopter => {
            retarget_state(npc, world, player, &mut s, 62);
            let mut shots = Vec::new();
            elf_copter_ai_net(
                &mut s,
                world,
                &target,
                world.day_time,
                rng,
                &mut shots,
                npc.buffs.net_mode,
            );
            state_to_npc(npc, &s);
            for shot in shots {
                npc.wants_hostile_shot.push((
                    shot.kind,
                    shot.x,
                    shot.y,
                    shot.vx,
                    shot.vy,
                    shot.damage,
                ));
            }
            // 347 has noTileCollide + noGravity (`:13452-13453`) → the shared
            // noTileCollide tail (`NPC.cs:91712-91715`, `:91735-91742`).
            npc.integrate_no_tile_collide(world);
        }
        // aiStyle 25 (`NPC.cs:25538-25630`): the retarget sites ride the
        // callback at their C# positions; the mimic is a grounded walker
        // (no noGravity/noTileCollide row, `:13314-13326`) → the shared
        // gravity + tile-collision pass after the machine.
        FrostMobKind::PresentMimic => {
            let net_update = {
                let npc_ref: &mut Npc = npc;
                present_mimic_ai_retarget(
                    &mut s,
                    world,
                    &target,
                    world.snow_moon,
                    &mut |st| {
                        retarget_state(npc_ref, world, player, st, 25);
                    },
                )
            };
            state_to_npc(npc, &s);
            // A02-0111 / `NPC.cs:25745,25752,25790` — the arm's three
            // `netUpdate = true` stamps (wake on movement, wake on
            // overlap/damage, hop launch).
            if net_update {
                npc.net_update = true;
            }
            crate::npc_ai::walker_integrate(
                npc,
                world,
                WalkerParams {
                    speed: 3.5,
                    jump: -6.0,
                    aggro_x: 0.0,
                    aggro_y: 0.0,
                },
                GRAVITY,
                MAX_FALL,
            );
        }
        // aiStyle 3 (the Nutcracker twins): the transform gate FIRST
        // (`NPC.cs:57707-57710`, ahead of the velocity ladder), then
        // TargetClosest under the discouraged gate (`:58014`/`:58047`,
        // `DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged`
        // `:60995-61025` — the frost terms: day-above-surface discourages
        // every type except the snowMoon-gated 343/350, neither of which
        // is here), then the per-type velocity arm (`:58081-58118` 349,
        // `:58232+` the cap-2 group), then the shared `:60525-60990`
        // obstacle-scan tail (A02-0055; ground probe, step-up, door bash
        // and the `:60785-60898` jump ladder — see
        // `npc_ai_fighter_scan::fighter_obstacle_scan_g`) at the C#
        // pre-integration position; the stuck counter `ai[3]` block
        // (`:57797-57827`) is ported below.
        FrostMobKind::Nutcracker | FrostMobKind::NutcrackerSpinning => {
            // A02-0055 / `NPC.cs:57693-57702` — the AI-head `flag6`
            // (`vx == 0 && !justHit`), sampled BEFORE `Transform(349)` and
            // before the velocity arm writes vx (the scan's `:60840-60843`
            // parked re-hop reads it).
            let flag6 = npc.vx == 0.0 && !npc.just_hit;
            // `:57707-57710` — the 55% transform, host only (A02-0027: the
            // live `Main.netMode` skips the Transform on a client).
            if npc.buffs.net_mode != 1 {
                if let Some(new_type) = nutcracker_transform(kind, npc.hp, npc.max_hp) {
                    transform_nutcracker(npc, world, player, new_type);
                    // Transform re-rolled the kind; re-read the kind + state.
                    kind = wired_kind(npc.kind).expect("the transform stays in the wired set");
                    s = state_from_npc(npc);
                }
            }
            // `:57797-57827` — the AI_003 stuck counter (`num58` = 60 for
            // 348/349, `:57711`; flag8=false but not read in the block,
            // flag9=false (not 425/471), flag10=true (348/349 not in the
            // `:57760-57796` switch)). It reads the pre-velocity-arm
            // velocity and the previous tick's `oldPosition`.
            {
                let flag7 = s.vy == 0.0
                    && ((s.vx > 0.0 && s.direction < 0) || (s.vx < 0.0 && s.direction > 0));
                if s.x == npc.old_x || s.ai[3] >= 60.0 || flag7 {
                    s.ai[3] += 1.0;
                } else if (s.vx.abs() as f64) > 0.9 && s.ai[3] > 0.0 {
                    s.ai[3] -= 1.0;
                }
                if s.ai[3] > 600.0 {
                    s.ai[3] = 0.0; // `num58 * 10` (`:57811-57814`)
                }
                if npc.just_hit {
                    s.ai[3] = 0.0;
                }
                if s.ai[3] == 60.0 {
                    npc.net_update = true; // `:57819-57822`
                }
                // `Main.player[target].Hitbox.Intersects(Hitbox)` — the
                // int-truncated rects (`Entity.cs:171-176`).
                let (nw, nh) = npc.size();
                let (ix, iy, iw, ih) = (s.x as i32, s.y as i32, nw as i32, nh as i32);
                let (px, py, pw, ph) = (
                    player.x as i32,
                    player.y as i32,
                    player.width as i32,
                    player.height as i32,
                );
                if ix < px + pw && px < ix + iw && iy < py + ph && py < iy + ih {
                    s.ai[3] = 0.0; // `:57823-57826`
                }
            }
            let discouraged = ai3_discouraged(npc, world);
            // `:58014` — the stuck gate wraps the re-target: the condition
            // is `ai[3] < num58` (60 for 348/349, `:57711`) AND the
            // NotDiscouraged chain.
            if s.ai[3] < 60.0 && !discouraged {
                retarget_state(npc, world, player, &mut s, 3);
            } else {
                // `:58055-58058` — the day-above-surface despawn nudge,
                // gated on `Main.IsItDay()` (false on a remix world,
                // `Main.cs:64539-64546`).
                if world.day_time
                    && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                    && (npc.y as f64 / 16.0) < world.world_surface
                {
                    npc.encourage_despawn(10);
                    s.despawn_timer = npc.despawn_timer;
                }
                // `:58059-58079` — the stationary two-tick facing flip and
                // the `direction == 0 → 1` fixup.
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
                if s.direction == 0 {
                    s.direction = 1;
                }
            }
            if let Some((vx, vy)) =
                fighter_walk_velocity(kind, s.vx, s.vy, s.direction, s.scale)
            {
                s.vx = vx;
                s.vy = vy;
            }
            state_to_npc(npc, &s);
            // A02-0055 / `NPC.cs:60525-60990` — the shared `AI_003_Fighters`
            // obstacle-scan tail at the C# position: AFTER the velocity arm
            // and BEFORE the gravity/collision integration. `flag8` is false
            // for 348/349/350 (`:57749`), the frost velocity arms carry no
            // ladder `hop_flag` (`flag` is never set for them), and the
            // scan's only draw (the graveyard door bash `:60691`) is behind
            // `flag8`, so the RNG stream stays untouched.
            crate::npc_ai_fighter_scan::fighter_obstacle_scan_g(
                npc,
                world,
                rng,
                false,
                false,
                flag6,
                60.0,
                player.center(),
            );
            crate::npc_ai::walker_integrate(
                npc,
                world,
                WalkerParams {
                    speed: 2.0,
                    jump: -6.0,
                    aggro_x: 0.0,
                    aggro_y: 0.0,
                },
                GRAVITY,
                MAX_FALL,
            );
        }
        // The ladder-owned walkers never reach this dispatch (their
        // `update_skeleton` arms stay); the mimic/flyers/twins above are
        // the whole wired set.
        _ => return false,
    }
    true
}

/// `DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged`
/// (`NPC.cs:60995-61025`) resolved to the frost walker terms: the gate
/// is FALSE (discouraged) only on a non-eclipse, non-remix day above the
/// surface for a non-statue NPC whose target is outside the graveyard;
/// the snowMoon exemption covers 343/350 only (neither rides this arm),
/// the invasion/dontStarve terms cannot fire for 348/349, and neither id
/// is on the always-active exclusion list. `Main.IsItDay()` is false on a
/// remix world (`Main.cs:64539-64546`), and the graveyard term rides the
/// sim's `Npc::target_zone_graveyard` pre-stamp (`NPC.cs:60302`).
///
/// Cross-file note (a04-s027-3): the generic sibling
/// `crate::npc_ai::fighters_not_discouraged` still reads bare
/// `world.day_time` (its Remix half is marked unported there), so the same
/// C# predicate answers differently for its walkers until that file gains
/// the `!world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)` conjunct.
fn ai3_discouraged(npc: &Npc, world: &World) -> bool {
    !world.eclipse
        && world.day_time
        && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
        && !npc.spawned_from_statue
        && !((npc.y as f64) > world.world_surface * 16.0)
        && !npc.target_zone_graveyard
}

/// The Nutcracker's `Transform(349)` (`NPC.cs:57707-57710` →
/// `Transform` `:82064-82125`): the full `SetDefaults(newType)` reset via the
/// port's shared `transform_to_kind_opt` path (kind/stat re-roll to the
/// spinning twin, the same 28×76 box / 1800 lifeMax, `SetDefaults :13456-13482`;
/// `netUpdate = true` `:8570`, `dontTakeDamage = false` `:8547`, the
/// oldPos/oldRot `:8503-8508`, buffImmune `:8509-8512`/`:17862-17882`,
/// damage/defense/scale and `timeLeft = activeTime` `:8582` resets), then
/// `TargetClosest()` (`:82081`) and the integer life share
/// (`life = num * lifeMax / num2`, floored at 1, `:82086-82090`), then the
/// ai[] slots zeroed (the call's default ai0..ai3 = 0, `:82091-82094`).
/// A02-0112: the old hand-copied reset block omitted `netUpdate`,
/// `dontTakeDamage = false`, oldPos/oldRot, buff immunity and the
/// damage/defense/scale re-roll. `TransformVisuals` (`:81943-82030`) has no
/// 348→349 arm so it draws NOTHING; `transform_to_kind_opt` draws no RNG.
fn transform_nutcracker(npc: &mut Npc, world: &World, player: &Player, new_type: u16) {
    debug_assert_eq!(new_type, 349);
    npc.transform_to_kind_opt(world, Some(player), NpcKind::NutcrackerSpinning);
}

/// The ElfArcher (350) wiring — the sibling machine
/// (`npc_ai_frost_mob_b.rs::elf_archer_ai`) over the `Npc` fields. The
/// shooter block runs INSIDE `AI_003_Fighters` after the shared core;
/// the port runs it at the kind-arm position (the shared stuck/jump core
/// stays S1-D-3p). `justHit` reads the one-tick `Npc::just_hit` flag
/// (`NPC.cs:59781-59787`, not the ~11-tick `hurt_cd`); `confused` reads the
/// buff engine (`BuffID.Confused` = 31, `BuffID.cs:215`; `NPC.confused`
/// set/cleared at `NPC.cs:93293`/`:93434`). The two-entry draws ride
/// `rng` in the module's witnessed order; the FlamingArrow 82 request
/// rides `wants_hostile_shot` (45 dmg, KnockBack 0).
fn archer_step(npc: &mut Npc, world: &World, player: &mut Player, rng: &mut UnifiedRandom) {
    // A02-0055 / `NPC.cs:57693-57702` — the AI-head `flag6`
    // (`vx == 0 && !justHit`), sampled before the shooter machine writes vx
    // (the shared tail's `:60840-60843` parked re-hop reads it).
    let flag6 = npc.vx == 0.0 && !npc.just_hit;
    // `NPC.cs:57797-57827` — the shared AI_003 idle/stuck counter at its
    // C# position (inside `AI_003_Fighters`, before the `:58014` head gate
    // `elf_archer_ai_retarget` runs): 350 is in the `:57760-57796` switch,
    // so `flag10` freezes the counter while `ai[2] > 0` (the stopped
    // cycle); the player-overlap / justHit resets zero `ai[3]`.
    {
        let (nw, nh) = npc.size();
        let player_intersects = {
            let nx = npc.x as i32;
            let ny = npc.y as i32;
            let px = player.x as i32;
            let py = player.y as i32;
            nx < px + player.width as i32
                && nx + nw as i32 > px
                && ny < py + player.height as i32
                && ny + nh as i32 > py
        };
        let idle = crate::ambient_sound::fighter_idle_counter(
            npc.kind.cs_id() as i32,
            npc.ai[2],
            npc.ai[3],
            npc.vx,
            npc.vy,
            npc.facing,
            npc.x,
            npc.old_x,
            npc.just_hit,
            player_intersects,
        );
        npc.ai[3] = idle.ai3;
        // `if (ai[3] == (float)num58) netUpdate = true;` (`NPC.cs:57819-57822`).
        if idle.net_update {
            npc.net_update = true;
        }
    }
    let (w, h) = npc.size();
    let mut s = FrostMobBState {
        x: npc.x,
        y: npc.y,
        vx: npc.vx,
        vy: npc.vy,
        ai: npc.ai,
        local_ai: npc.local_ai,
        direction: npc.facing,
        sprite_direction: npc.sprite_dir,
        rotation: npc.rotation,
        life: npc.hp,
        life_max: npc.max_hp,
        width: w,
        height: h,
        scale: npc.scale,
        despawn_timer: npc.despawn_timer,
        spawned_from_statue: npc.spawned_from_statue,
        target_zone_graveyard: npc.target_zone_graveyard,
        net_update: false,
    };
    // The target seam: the C# `TargetClosest()` at `:59897` runs every
    // stopped tick (the callback below); the entry gates read the
    // resolved slot's dead/stealth/itemAnimation. `Player.stealth` is the
    // live ported field (defaults 1f, `player.rs:6454`; `update_stealth`
    // drives it to 0 for the Shroomite set, the Vortex set and the Psycho
    // Knife), so it is read directly as in C# (`:60333-60336`: the
    // `stealth == 0 && itemAnimation == 0` refusal). The gate itself is
    // carried verbatim, not folded (ANALYSIS "The Frost Moon MOB wiring").
    let stealth = player.stealth;
    let target = FrostArcherTarget {
        x: player.x,
        y: player.y,
        width: player.width,
        height: player.height,
        dead: player.dead,
        stealth,
        // `Player.itemAnimation` is a TICK count; `swing_anim` holds the
        // same raw counter in seconds (`player.rs`'s field doc), so scale
        // back to ticks with the same `.round()` the other conversions use
        // (`player.rs:19672-19673`); the truncating cast read one tick low
        // (or 0 while still swinging).
        item_animation: (player.frame_inputs.swing_anim * 60.0).round() as i32,
    };
    let tick = ArcherTick {
        // `NPC.justHit` (`:59781-59787`) is the ONE-TICK strike flag; `hurt_cd`
        // is the ~11-tick damage cooldown (`npc.rs`'s field contract).
        just_hit: npc.just_hit,
        confused: npc.buffs.find_buff_index(31).is_some(),
    };
    let mut shots: Vec<FrostArcherShot> = Vec::new();
    {
        let npc_ref: &mut Npc = npc;
        elf_archer_ai_retarget(&mut s, world, &target, tick, rng, &mut shots, &mut |st| {
            npc_ref.x = st.x;
            npc_ref.y = st.y;
            npc_ref.facing = st.direction;
            let cand = session_candidate_for(player, npc_ref.kind);
            target_closest(npc_ref, world, &[cand], true, 3, 0);
            st.direction = npc_ref.facing;
        });
    }
    // a02-0113 — the three shooter-block `netUpdate` stamps (`NPC.cs:59786`
    // justHit, `:60089` fire, `:60374` entry) ORed into the NPC's latch.
    if s.net_update {
        npc.net_update = true;
    }
    npc.x = s.x;
    npc.y = s.y;
    npc.vx = s.vx;
    npc.vy = s.vy;
    npc.ai = s.ai;
    npc.local_ai = s.local_ai;
    npc.facing = s.direction;
    npc.sprite_dir = s.sprite_direction;
    npc.rotation = s.rotation;
    npc.despawn_timer = s.despawn_timer;
    // `:60249-60286` — the FlamingArrow spawn is host-only (`Main.netMode
    // != 1`); the jitter draws and the octant write above run on both roles
    // (A02-0027).
    if npc.buffs.net_mode != 1 {
        for shot in shots {
            npc.wants_hostile_shot.push((
                crate::projectile::FLAMING_ARROW_HOSTILE,
                shot.x,
                shot.y,
                shot.vx,
                shot.vy,
                shot.damage,
            ));
        }
    }
    // A02-0055 / `NPC.cs:60525-60990` — the shared `AI_003_Fighters`
    // obstacle-scan tail after the type-350 shooter block and BEFORE the
    // integration: the ground probe, step-up, door bash and the
    // `:60785-60894` jump ladder (the archer hops walls / steps ledges like
    // C#). `flag8` is false for 350 (`:57749`), `hop_flag` is absent (the
    // ladder declines 350), and the scan's only draw is behind `flag8`, so
    // the archer's RNG census (two draws per fire/entry) holds.
    crate::npc_ai_fighter_scan::fighter_obstacle_scan_g(
        npc,
        world,
        rng,
        false,
        false,
        flag6,
        60.0,
        player.center(),
    );
    // The movement tail: 350 is a grounded walker (no noGravity row,
    // `:13484-13496`); the shared AI_003 collision core's stand-in.
    crate::npc_ai::walker_integrate(
        npc,
        world,
        WalkerParams {
            speed: 1.0,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        },
        GRAVITY,
        MAX_FALL,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn target(x: f32, y: f32) -> FrostTarget {
        FrostTarget {
            x,
            y,
            width: 20.0,
            height: 42.0,
        }
    }

    // ---- Flocko (NPC.cs:34329-34376) ----

    /// `:34346-34361` — inside 200px the spin latch fires: ai[0] = 20,
    /// the direction follows the velocity sign, rotation += dir*0.3 and
    /// the velocity is untouched (the early return).
    #[test]
    fn flocko_spins_inside_200px() {
        let mut s = FrostMobState::new(FrostMobKind::Flocko, 1000.0, 600.0);
        s.vx = -2.0;
        s.vy = 1.0;
        s.ai[0] = 5.0;
        // centre (1027, 627), v120 (1047, 633); player centre (1110, 621)
        // → dist ≈ 64 < 200.
        flocko_ai(&mut s, &target(1100.0, 600.0), false);
        assert_eq!(s.ai[0], 20.0);
        assert_eq!(s.direction, -1);
        assert_eq!(s.rotation, -0.3);
        assert_eq!((s.vx, s.vy), (-2.0, 1.0));
    }

    /// `:34363-34375` — outside 200px with ai[0] <= 0 the
    /// chase runs all three lerp tiers (dist < 300) and the tilt is
    /// velocity.X * 0.15. The expected values replay the C# float ops.
    #[test]
    fn flocko_chases_with_the_three_lerp_tiers() {
        let mut s = FrostMobState::new(FrostMobKind::Flocko, 1000.0, 600.0);
        let t = target(1300.0, 600.0);
        // v120 = (1047, 633); aim = (1310-1047, 621-633) = (263, -12).
        let (mut ax, mut ay) = (263.0f32, -12.0f32);
        let dist = (ax * ax + ay * ay).sqrt();
        assert!(dist > 200.0 && dist < 300.0);
        let k = 11.0 / dist;
        ax *= k;
        ay *= k;
        let mut ex = (0.0f32 * 50.0 + ax) / 51.0;
        let mut ey = (0.0f32 * 50.0 + ay) / 51.0;
        ex = (ex * 10.0 + ax) / 11.0;
        ey = (ey * 10.0 + ay) / 11.0;
        ex = (ex * 7.0 + ax) / 8.0;
        ey = (ey * 7.0 + ay) / 8.0;
        flocko_ai(&mut s, &t, false);
        assert_eq!(s.ai[0], -1.0);
        assert_eq!(s.vx, ex);
        assert_eq!(s.vy, ey);
        assert_eq!(s.rotation, ex * 0.15);
    }

    /// `:34340-34344` — by day the aim reverses (the flee).
    #[test]
    fn flocko_reverses_the_aim_by_day() {
        let mut night = FrostMobState::new(FrostMobKind::Flocko, 1000.0, 600.0);
        let mut day = night;
        let t = target(1600.0, 600.0); // dist > 350: only the 50/51 tier
        flocko_ai(&mut night, &t, false);
        flocko_ai(&mut day, &t, true);
        assert_eq!(day.vx, -night.vx);
        assert_eq!(day.vy, -night.vy);
    }

    // ---- ElfCopter (NPC.cs:34276-34328) ----

    /// `:34290-34297` — the day flee: the 59/60 lerp AWAY from the aim
    /// and EncourageDespawn(10) (which only lowers the window).
    #[test]
    fn elf_copter_flees_and_despawns_by_day() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::ElfCopter, 1000.0, 600.0);
        s.despawn_timer = 600;
        let mut rng = UnifiedRandom::new(7);
        let mut shots = Vec::new();
        // centre (1025, 625), v119 (1045, 631); chase aim uses the
        // player's TOP: (1310-1045, 600-631) = (265, -31).
        let (mut ax, mut ay) = (265.0f32, -31.0f32);
        let k = 7.0 / (ax * ax + ay * ay).sqrt();
        ax *= k;
        ay *= k;
        elf_copter_ai(
            &mut s,
            &w,
            &target(1300.0, 600.0),
            true,
            &mut rng,
            &mut shots,
        );
        assert_eq!(s.vx, (0.0f32 * 59.0 - ax) / 60.0);
        assert_eq!(s.vy, (0.0f32 * 59.0 - ay) / 60.0);
        assert_eq!(s.despawn_timer, 10);
        assert!(shots.is_empty());
        // EncourageDespawn never raises: a 5-tick window stays 5.
        s.despawn_timer = 5;
        elf_copter_ai(
            &mut s,
            &w,
            &target(1300.0, 600.0),
            true,
            &mut rng,
            &mut shots,
        );
        assert_eq!(s.despawn_timer, 5);
    }

    /// `:34298-34304` — beyond 600px the copter approaches (the +aim
    /// 59/60 lerp) and never shoots.
    #[test]
    fn elf_copter_approaches_beyond_600px() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::ElfCopter, 1000.0, 600.0);
        s.local_ai[0] = 14.0; // would fire if the hover arm ran
        let mut rng = UnifiedRandom::new(7);
        let mut shots = Vec::new();
        elf_copter_ai(
            &mut s,
            &w,
            &target(2000.0, 600.0),
            false,
            &mut rng,
            &mut shots,
        );
        assert!(s.vx > 0.0);
        assert!(shots.is_empty());
        assert_eq!(s.local_ai[0], 14.0);
    }

    /// `:34305-34327` — the RNG WITNESS: at the 15th slow hover tick the
    /// six draws fire in the C# order and the shot's velocity is the
    /// exact composition; the stream afterwards aligns with a manual
    /// replay of the same six draws.
    #[test]
    fn elf_copter_shot_consumes_six_draws_in_csharp_order() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::ElfCopter, 1000.0, 600.0);
        s.local_ai[0] = 14.0;
        let t = target(1300.0, 600.0);
        let mut rng = UnifiedRandom::new(12345);
        let mut shots = Vec::new();
        elf_copter_ai(&mut s, &w, &t, false, &mut rng, &mut shots);
        assert_eq!(s.local_ai[0], 0.0);
        assert_eq!(shots.len(), 1);
        // The manual replay — the same seed, the same six draws.
        let mut probe = UnifiedRandom::new(12345);
        let (mut ax, mut ay) = (265.0f32, 621.0f32 - 631.0f32);
        ax += probe.next_range(-35, 36) as f32;
        ay += probe.next_range(-35, 36) as f32;
        ax *= 1.0 + probe.next_range(-20, 21) as f32 * 0.015;
        ay *= 1.0 + probe.next_range(-20, 21) as f32 * 0.015;
        let k = 10.0 / (ax * ax + ay * ay).sqrt();
        ax *= k;
        ay *= k;
        let evx = ax * (1.0 + probe.next_range(-20, 21) as f32 * 0.0125);
        let evy = ay * (1.0 + probe.next_range(-20, 21) as f32 * 0.0125);
        assert_eq!(
            shots[0],
            FrostShot {
                kind: 180,
                x: 1045.0,
                y: 631.0,
                vx: evx,
                vy: evy,
                damage: 32
            }
        );
        // Stream alignment: the next draws match the replay's continuation.
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// The other half of the witness: every non-firing copter path
    /// consumes ZERO draws (the hover tick below the cadence).
    #[test]
    fn elf_copter_non_firing_ticks_leave_the_stream_untouched() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::ElfCopter, 1000.0, 600.0);
        let mut rng = UnifiedRandom::new(999);
        let mut probe = UnifiedRandom::new(999);
        let mut shots = Vec::new();
        for _ in 0..14 {
            elf_copter_ai(
                &mut s,
                &w,
                &target(1300.0, 600.0),
                false,
                &mut rng,
                &mut shots,
            );
        }
        assert!(shots.is_empty());
        assert_eq!(s.local_ai[0], 14.0);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    // ---- PresentMimic (NPC.cs:25708-25800) ----

    /// `:25711-25731` — the first tick nudges X by 8 and the 341 override
    /// forces ai[3] = 1 regardless of the layer pick.
    #[test]
    fn present_mimic_first_tick_nudges_and_forces_ai3() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::PresentMimic, 1000.0, 600.0);
        present_mimic_ai(&mut s, &w, &target(5000.0, 600.0), true);
        assert_eq!(s.x, 1008.0);
        assert_eq!(s.ai[3], 1.0);
    }

    /// `:25732-25753` — the idle wakes on movement, on the inflated
    /// overlap, or on damage; a far untouched present stays disguised.
    #[test]
    fn present_mimic_idle_wake_conditions() {
        let w = air();
        let far = target(5000.0, 600.0);
        // Untouched: stays asleep.
        let mut s = FrostMobState::new(FrostMobKind::PresentMimic, 1000.0, 600.0);
        s.ai[3] = 1.0;
        present_mimic_ai(&mut s, &w, &far, true);
        assert_eq!(s.ai[0], 0.0);
        // vy > 0.3 wakes.
        let mut s2 = s;
        s2.vy = 0.4;
        present_mimic_ai(&mut s2, &w, &far, true);
        assert_eq!(s2.ai[0], 1.0);
        // The ±100 overlap wakes (player inside the inflated box).
        let mut s3 = s;
        present_mimic_ai(&mut s3, &w, &target(1050.0, 600.0), true);
        assert_eq!(s3.ai[0], 1.0);
        // Damage wakes.
        let mut s4 = s;
        s4.life -= 1;
        present_mimic_ai(&mut s4, &w, &far, true);
        assert_eq!(s4.ai[0], 1.0);
    }

    /// `:25755-25790` — the hop cycle: 12 grounded ticks then the
    /// (3.5, -4) hop, 20 more then the (2.5, -8) hop with ai[1] reset.
    #[test]
    fn present_mimic_alternates_the_two_hops() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::PresentMimic, 1000.0, 600.0);
        s.ai[0] = 1.0;
        s.ai[3] = 1.0;
        s.ai[2] = 11.0; // the 12th tick fires the first hop
        present_mimic_ai(&mut s, &w, &target(5000.0, 600.0), true);
        assert_eq!((s.vx, s.vy), (3.5, -4.0));
        assert_eq!(s.ai[1], 1.0);
        assert_eq!(s.ai[2], 0.0);
        assert_eq!(s.sprite_direction, 1);
        // Back on the ground: 19 ticks brake (vx *= 0.9), the 20th hops.
        s.vy = 0.0;
        for i in 0..19 {
            let before = s.vx;
            present_mimic_ai(&mut s, &w, &target(5000.0, 600.0), true);
            assert_eq!(s.vx, before * 0.9, "brake tick {i}");
            assert_eq!(s.vy, 0.0);
        }
        present_mimic_ai(&mut s, &w, &target(5000.0, 600.0), true);
        assert_eq!((s.vx, s.vy), (2.5, -8.0));
        assert_eq!(s.ai[1], 0.0);
    }

    /// `:25792-25799` — the airborne ±0.1 drift toward ±1.
    #[test]
    fn present_mimic_airborne_drift() {
        let w = air();
        let mut s = FrostMobState::new(FrostMobKind::PresentMimic, 1000.0, 600.0);
        s.ai[0] = 1.0;
        s.ai[3] = 1.0;
        s.vy = -4.0;
        s.vx = 0.5;
        present_mimic_ai(&mut s, &w, &target(5000.0, 600.0), true);
        assert_eq!(s.vx, 0.6);
        s.direction = -1;
        s.vx = -0.5;
        present_mimic_ai(&mut s, &w, &target(5000.0, 600.0), true);
        assert_eq!(s.vx, -0.6);
    }

    /// a02-0111 — PresentMimic stamps `netUpdate` on wake (movement `:25745`,
    /// overlap/damage `:25752`) and on the hop launch (`:25790`); a disguised
    /// untouched mimic and a brake tick leave it clear. The target/facing
    /// latch is pre-seeded so `TargetClosest`'s own change flag does not fire.
    #[test]
    fn a02_0111_present_mimic_sets_net_update_on_wake_and_hop() {
        let w = wired_world();
        let quiet = |n: &mut Npc, facing: i32, dy: i32| {
            n.target = 0;
            n.old_target = 0;
            n.facing = facing;
            n.old_direction = facing;
            n.direction_y = dy;
            n.old_direction_y = dy;
            n.net_update = false;
        };
        let mut p_far = wired_player(&w);
        p_far.x = 5000.0;
        p_far.y = 600.0;
        let mut rng = UnifiedRandom::new(11);

        // Disguised + untouched: no stamp.
        let mut n = wired_npc(NpcKind::PresentMimic, 60.0, 95.0);
        n.vx = 0.0;
        n.vy = 0.0;
        quiet(&mut n, 1, -1);
        frost_mob_step(&mut n, &w, &mut p_far, &mut rng);
        assert_eq!(n.ai[0], 0.0, "the far untouched present stays disguised");
        assert!(!n.net_update, "no wake, no netUpdate");

        // Wake on movement (`:25742-25746`).
        let mut n_wake = wired_npc(NpcKind::PresentMimic, 60.0, 60.0);
        n_wake.vx = 0.5;
        n_wake.vy = 0.0;
        quiet(&mut n_wake, 1, -1);
        frost_mob_step(&mut n_wake, &w, &mut p_far, &mut rng);
        assert_eq!(n_wake.ai[0], 1.0);
        assert!(n_wake.net_update, "wake on movement stamps netUpdate (`:25745`)");

        // Wake on the ±100px overlap (`:25748-25753`).
        let mut p_near = wired_player(&w);
        p_near.x = 1000.0;
        p_near.y = 980.0;
        let mut n_ov = wired_npc(NpcKind::PresentMimic, 60.0, 60.0);
        quiet(&mut n_ov, 1, 1);
        frost_mob_step(&mut n_ov, &w, &mut p_near, &mut rng);
        assert_eq!(n_ov.ai[0], 1.0);
        assert!(n_ov.net_update, "wake on overlap stamps netUpdate (`:25752`)");

        // Wake on damage (`life < lifeMax`).
        let mut n_dmg = wired_npc(NpcKind::PresentMimic, 60.0, 60.0);
        n_dmg.hp = n_dmg.max_hp - 1;
        quiet(&mut n_dmg, 1, -1);
        frost_mob_step(&mut n_dmg, &w, &mut p_far, &mut rng);
        assert_eq!(n_dmg.ai[0], 1.0);
        assert!(n_dmg.net_update, "wake on damage stamps netUpdate (`:25752`)");

        // Hop launch (`:25757-25790`): the 12th grounded tick.
        let mut n_hop = wired_npc(NpcKind::PresentMimic, 60.0, 95.0);
        n_hop.ai[0] = 1.0;
        n_hop.ai[2] = 11.0;
        n_hop.vx = 0.0;
        n_hop.vy = 0.0;
        quiet(&mut n_hop, 1, -1);
        frost_mob_step(&mut n_hop, &w, &mut p_far, &mut rng);
        assert!(n_hop.vy < 0.0, "the hop launches");
        assert!(n_hop.net_update, "the hop launch stamps netUpdate (`:25790`)");

        // A braking tick (ai[2] < 12) does not stamp.
        let mut n_brake = wired_npc(NpcKind::PresentMimic, 60.0, 60.0);
        n_brake.ai[0] = 1.0;
        n_brake.ai[2] = 3.0;
        n_brake.vx = 1.0;
        n_brake.vy = 0.0;
        quiet(&mut n_brake, 1, -1);
        frost_mob_step(&mut n_brake, &w, &mut p_far, &mut rng);
        assert!(!n_brake.net_update, "a brake tick leaves netUpdate clear");
    }

    // ---- AI_003 walk arms ----

    /// `:58315-58326` — the elf caps 1.75 / 1.25 / 2f with the 0.07 accel.
    #[test]
    fn zombie_elf_walk_caps_match_the_csharp_rows() {
        for (kind, cap) in [
            (FrostMobKind::ZombieElf, 1.75f32),
            (FrostMobKind::ZombieElfBeard, 1.25),
            (FrostMobKind::ZombieElfGirl, 2.0),
        ] {
            let (mut vx, mut vy) = (0.0f32, 0.0f32);
            for _ in 0..200 {
                (vx, vy) = fighter_walk_velocity(kind, vx, vy, 1, 1.0).unwrap();
            }
            assert_eq!(vx, cap, "{kind:?}");
            assert_eq!(vy, 0.0);
            // One accel step from rest is exactly 0.07.
            let (one, _) = fighter_walk_velocity(kind, 0.0, 0.0, 1, 1.0).unwrap();
            assert_eq!(one, 0.07);
        }
    }

    /// `:58371-58374` — the GingerbreadMan's cap scales with (1-scale).
    #[test]
    fn gingerbread_man_cap_rides_the_scale_term() {
        let scale = 0.9f32;
        let cap = 1.5 * (1.0 + (1.0 - scale));
        let (mut vx, mut vy) = (0.0f32, 0.0f32);
        for _ in 0..200 {
            (vx, vy) =
                fighter_walk_velocity(FrostMobKind::GingerbreadMan, vx, vy, 1, scale).unwrap();
        }
        assert_eq!(vx, cap);
    }

    /// `:58232-58257` — Yeti/Nutcracker/Krampus share the cap-2 arm;
    /// an over-cap grounded velocity damps BOTH components by 0.8.
    #[test]
    fn the_cap2_group_walks_at_2_and_damps_overspeed() {
        for kind in [
            FrostMobKind::Yeti,
            FrostMobKind::Nutcracker,
            FrostMobKind::Krampus,
        ] {
            let (mut vx, mut vy) = (0.0f32, 0.0f32);
            for _ in 0..200 {
                (vx, vy) = fighter_walk_velocity(kind, vx, vy, 1, 1.0).unwrap();
            }
            assert_eq!(vx, 2.0, "{kind:?}");
            // Grounded (vy == 0) overspeed damps BOTH components by 0.8
            // (`:58234-58238`).
            let (ox, oy) = fighter_walk_velocity(kind, 3.0, 0.0, 1, 1.0).unwrap();
            assert_eq!((ox, oy), (3.0 * 0.8, 0.0));
            // Airborne (vy != 0) overspeed does NOT damp — and the cap
            // arms are skipped entirely, so the velocity is untouched.
            let (ax, ay) = fighter_walk_velocity(kind, 3.0, 1.5, 1, 1.0).unwrap();
            assert_eq!((ax, ay), (3.0, 1.5));
        }
    }

    /// `:58087-58117` — the spinning Nutcracker: cap 6, and the grounded
    /// counter-drift brake (×0.99) before the 0.07 accel.
    #[test]
    fn nutcracker_spinning_cap6_with_the_counter_brake() {
        let (mut vx, mut vy) = (0.0f32, 0.0f32);
        for _ in 0..300 {
            (vx, vy) =
                fighter_walk_velocity(FrostMobKind::NutcrackerSpinning, vx, vy, 1, 1.0).unwrap();
        }
        assert_eq!(vx, 6.0);
        // Moving left while facing right, on the ground: 0.99 then +0.07.
        let (bx, _) =
            fighter_walk_velocity(FrostMobKind::NutcrackerSpinning, -1.0, 0.0, 1, 1.0).unwrap();
        assert_eq!(bx, -1.0 * 0.99 + 0.07);
        // Airborne: no brake.
        let (ax, _) =
            fighter_walk_velocity(FrostMobKind::NutcrackerSpinning, -1.0, -2.0, 1, 1.0).unwrap();
        assert_eq!(ax, -1.0 + 0.07);
    }

    /// `:57707-57710` — the 55% transform gate (the `(double)` compare).
    #[test]
    fn nutcracker_transforms_at_55_percent() {
        assert_eq!(
            nutcracker_transform(FrostMobKind::Nutcracker, 990, 1800),
            Some(349)
        );
        assert_eq!(
            nutcracker_transform(FrostMobKind::Nutcracker, 991, 1800),
            None
        );
        assert_eq!(
            nutcracker_transform(FrostMobKind::NutcrackerSpinning, 100, 1800),
            None
        );
    }

    // ---- the dispatch seam ----

    /// The seam claims exactly the non-boss set; the bosses 344-346
    /// (worker C) and every other id fall through.
    #[test]
    fn dispatch_claims_the_non_boss_frost_set_only() {
        let w = air();
        let t = target(1300.0, 600.0);
        for id in [
            338u16, 339, 340, 341, 342, 343, 347, 348, 349, 350, 351, 352,
        ] {
            let kind = FrostMobKind::from_type(id).unwrap();
            let mut s = FrostMobState::new(kind, 1000.0, 600.0);
            let mut rng = UnifiedRandom::new(1);
            let mut shots = Vec::new();
            assert!(
                frost_mob_ai_step(id, &mut s, &w, &t, &mut rng, &mut shots),
                "{id}"
            );
        }
        for id in [0u16, 3, 305, 344, 345, 346, 353, 670] {
            let mut s = FrostMobState::new(FrostMobKind::Flocko, 1000.0, 600.0);
            let mut rng = UnifiedRandom::new(1);
            let mut shots = Vec::new();
            assert!(
                !frost_mob_ai_step(id, &mut s, &w, &t, &mut rng, &mut shots),
                "{id}"
            );
        }
    }

    /// The RNG-order witness across the whole seam: a mixed tick sequence
    /// (walkers + mimic + flocko + a firing copter) consumes exactly the
    /// copter's six draws — the same stream a copter-only replay produces.
    #[test]
    fn the_seam_preserves_the_update_stream_order() {
        let mut w = air();
        // The copter only shoots at NIGHT (`:34290` returns by day);
        // World::new starts at day.
        w.day_time = false;
        let t = target(1300.0, 600.0);
        let mut rng = UnifiedRandom::new(4242);
        let mut shots = Vec::new();
        // Non-copter ticks first — none may draw.
        for id in [338u16, 343, 351, 341, 352] {
            let kind = FrostMobKind::from_type(id).unwrap();
            let mut s = FrostMobState::new(kind, 1000.0, 600.0);
            s.ai[0] = 1.0;
            s.ai[3] = 1.0;
            frost_mob_ai_step(id, &mut s, &w, &t, &mut rng, &mut shots);
        }
        assert!(shots.is_empty());
        let mut probe = UnifiedRandom::new(4242);
        for _ in 0..8 {
            assert_eq!(
                rng.next(),
                probe.next(),
                "non-copter ticks drew from the stream"
            );
        }
        // Now the firing copter on a fresh pair of streams.
        let mut rng2 = UnifiedRandom::new(77);
        let mut probe2 = UnifiedRandom::new(77);
        let mut s = FrostMobState::new(FrostMobKind::ElfCopter, 1000.0, 600.0);
        s.local_ai[0] = 14.0;
        frost_mob_ai_step(347, &mut s, &w, &t, &mut rng2, &mut shots);
        assert_eq!(shots.len(), 1);
        // Replay the six draws manually.
        for (min, max) in [
            (-35, 36),
            (-35, 36),
            (-20, 21),
            (-20, 21),
            (-20, 21),
            (-20, 21),
        ] {
            probe2.next_range(min, max);
        }
        for _ in 0..8 {
            assert_eq!(rng2.next(), probe2.next());
        }
    }

    /// The aiStyle table matches the SetDefaults lines (the dispatch's
    /// gate axis).
    #[test]
    fn the_ai_style_table_matches_set_defaults() {
        for (id, style) in [
            (338u16, 3u8),
            (339, 3),
            (340, 3),
            (341, 25),
            (342, 3),
            (343, 3),
            (347, 62),
            (348, 3),
            (349, 3),
            (350, 3),
            (351, 3),
            (352, 63),
        ] {
            let k = FrostMobKind::from_type(id).unwrap();
            assert_eq!(k.ai_style(), style, "{id}");
            assert_eq!(k.type_id(), id);
        }
    }

    // =================================================================
    // S1-D-3 W-6 wiring witnesses — WRITTEN, NOT RUN (code-only mode).
    // These exercise the LIVE `frost_mob_step` seam over `Npc` (the
    // copy-in/out + the C#-position TargetClosest/shot/transform seams),
    // complementing the pure-machine witnesses above. Every expected
    // value is hand-derived from the cited C# lines; the RNG argument is
    // by construction (the machines' draw censuses are preserved).
    // =================================================================

    /// A night world with a ground strip (the walkers/mimic integrate onto
    /// it; the flyers ignore it). `snow_moon` on so the mimic re-targets.
    fn wired_world() -> World {
        let mut w = World::new("t".into(), 200, 120);
        for x in 0..200 {
            for y in 100..120 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        w.day_time = false;
        w.snow_moon = true;
        w
    }

    fn wired_player(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 120.0 * TILE_PX;
        p.y = 95.0 * TILE_PX;
        p
    }

    fn wired_npc(kind: NpcKind, x_tiles: f32, y_tiles: f32) -> Npc {
        let mut n = Npc::new(kind, x_tiles * TILE_PX, y_tiles * TILE_PX, 1, 0.0);
        n.hp = n.max_hp;
        n
    }

    /// The wiring claims exactly the census's UNWIRED mob set; the bosses
    /// (R41) and the ladder walkers fall through (`false`).
    #[test]
    fn s1_d_3_w6_the_seam_claims_the_unwired_mob_set_only() {
        let w = wired_world();
        let mut p = wired_player(&w);
        let mut rng = UnifiedRandom::new(1);
        for kind in [
            NpcKind::PresentMimic,
            NpcKind::ElfCopter,
            NpcKind::Nutcracker,
            NpcKind::NutcrackerSpinning,
            NpcKind::ElfArcher,
            NpcKind::Flocko,
        ] {
            let mut n = wired_npc(kind, 60.0, 60.0);
            assert!(frost_mob_step(&mut n, &w, &mut p, &mut rng), "{kind:?}");
        }
        for kind in [
            NpcKind::Everscream,
            NpcKind::IceQueen,
            NpcKind::SantaNK1,
            NpcKind::ZombieElf,
            NpcKind::Yeti,
            NpcKind::Krampus,
        ] {
            let mut n = wired_npc(kind, 60.0, 60.0);
            assert!(!frost_mob_step(&mut n, &w, &mut p, &mut rng), "{kind:?}");
        }
    }

    /// Flocko (352) through the seam: the spin latch inside 200px
    /// (`NPC.cs:34346-34361`), the velocity untouched, and ZERO draws
    /// (the aiStyle-63 arm has no `Main.rand`).
    #[test]
    fn s1_d_3_w6_flocko_spins_through_the_seam_draw_free() {
        let w = wired_world();
        let mut p = wired_player(&w);
        // The player within 200px of the Flocko's aim point so the spin
        // latch fires: Flocko at (960, 960), centre (987, 987), aim point
        // (1007, 993) (`NPC.cs:34333` builds it from the PRE-latch facing,
        // 1 on a fresh `Npc::new`); player centre (1002, 981) → dist ≈ 13
        // < 200.
        p.x = 62.0 * TILE_PX;
        p.y = 60.0 * TILE_PX;
        let mut n = wired_npc(NpcKind::Flocko, 60.0, 60.0);
        n.vx = -2.0;
        n.vy = 1.0;
        n.ai[0] = 5.0;
        let mut rng = UnifiedRandom::new(9);
        let mut probe = UnifiedRandom::new(9);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!(n.ai[0], 20.0, "the <200px latch re-arms (`:34350`)");
        assert_eq!(n.facing, -1, "the direction follows vx's sign (`:34352-34359`)");
        // The spin early-returns before the chase: velocity unchanged,
        // then the noTileCollide integration adds it to the position.
        assert_eq!(n.vx, -2.0);
        assert_eq!(n.vy, 1.0);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next(), "Flocko draws nothing");
        }
    }

    /// ElfCopter (347) through the seam: at the 15th slow hover tick the
    /// six draws fire in the C# order and ONE BulletDeadeye-180 request
    /// lands on `wants_hostile_shot` (32 dmg); the stream afterwards
    /// aligns with a manual replay of the same six draws.
    #[test]
    fn s1_d_3_w6_copter_shot_consumes_six_draws_and_requests_180() {
        let w = wired_world();
        let mut p = wired_player(&w);
        // Copter at (1000, 600), player at (1300, 600): dist ≈ 300 < 600,
        // LOS clear (open air above the ground strip) → the hover arm.
        p.x = 1300.0;
        p.y = 600.0;
        let mut n = wired_npc(NpcKind::ElfCopter, 60.0, 60.0);
        n.x = 1000.0;
        n.y = 600.0;
        n.local_ai[0] = 14.0; // the next slow tick fires
        let mut rng = UnifiedRandom::new(12345);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!(n.local_ai[0], 0.0, "the cadence resets (`:34311`)");
        assert_eq!(n.wants_hostile_shot.len(), 1);
        let (kind, _sx, _sy, _svx, _svy, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, crate::projectile::BULLET_DEADEYE, "Type 180 (`:34325`)");
        assert_eq!(dmg, 32, "Damage 32 (`:34325`)");
        // The manual replay — the same seed, the same six draws.
        let mut probe = UnifiedRandom::new(12345);
        for (min, max) in [(-35, 36), (-35, 36), (-20, 21), (-20, 21), (-20, 21), (-20, 21)] {
            probe.next_range(min, max);
        }
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next(), "the six-draw order holds");
        }
    }

    /// The copter's non-firing ticks consume ZERO draws (the hover tick
    /// below the cadence) — the other half of the witness.
    #[test]
    fn s1_d_3_w6_copter_non_firing_ticks_leave_the_stream_untouched() {
        let w = wired_world();
        let mut p = wired_player(&w);
        p.x = 1300.0;
        p.y = 600.0;
        let mut n = wired_npc(NpcKind::ElfCopter, 60.0, 60.0);
        let mut rng = UnifiedRandom::new(999);
        let mut probe = UnifiedRandom::new(999);
        for _ in 0..14 {
            // Re-anchor each tick: the hover arm damps the velocity and the
            // integration drifts the copter; keep it in the hover window so
            // the cadence counts without firing.
            n.x = 1000.0;
            n.y = 600.0;
            n.vx = 0.0;
            n.vy = 0.0;
            frost_mob_step(&mut n, &w, &mut p, &mut rng);
        }
        assert!(n.wants_hostile_shot.is_empty());
        assert_eq!(n.local_ai[0], 14.0);
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next());
        }
    }

    /// PresentMimic (341) through the seam: the first tick nudges X by 8
    /// and forces ai[3] = 1 (`NPC.cs:25713`/`:25728-25731`); the hop cycle
    /// launches the alternating (3.5, -4) hop after 12 grounded ticks.
    /// ZERO draws (the aiStyle-25 arm has no `Main.rand`).
    #[test]
    fn s1_d_3_w6_mimic_nudges_and_hops_through_the_seam() {
        let w = wired_world();
        let mut p = wired_player(&w);
        // The player FAR away so the ±100px wake overlap never fires — the
        // mimic stays disguised until we wake it by hand.
        p.x = 5000.0;
        p.y = 600.0;
        let mut n = wired_npc(NpcKind::PresentMimic, 60.0, 95.0);
        let x0 = n.x;
        let mut rng = UnifiedRandom::new(5);
        let mut probe = UnifiedRandom::new(5);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!(n.ai[3], 1.0, "the 341 override (`:25730`)");
        assert_eq!(n.ai[0], 0.0, "the far untouched present stays disguised");
        // The +8 nudge (`:25713`) then the gravity integration's first fall.
        assert!(n.x >= x0 + 8.0, "the one-time +8 nudge (`:25713`)");
        // Wake it and arm the hop cadence: the 12th grounded tick fires.
        n.ai[0] = 1.0;
        n.ai[2] = 11.0;
        n.vx = 0.0;
        n.vy = 0.0;
        n.on_ground = true;
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert!(n.vy < 0.0, "the 12th tick launches the hop (`:25778-25789`)");
        assert_eq!(n.ai[1], 1.0, "the first hop increments ai[1] (`:25778`)");
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next(), "the mimic draws nothing");
        }
    }

    /// The Nutcracker's 55% transform through the seam (`NPC.cs:57707-57710`
    /// → `Transform(349)` `:82064-82125`): the kind swaps, the hp fraction
    /// is preserved, the SetDefaults resets apply (`:8546`/`:8563`/`:8565`/
    /// `:8582`), ai[] resets, and the transform draws NOTHING.
    #[test]
    fn s1_d_3_w6_nutcracker_transforms_at_55_percent_through_the_seam() {
        let w = wired_world();
        let mut p = wired_player(&w);
        let mut n = wired_npc(NpcKind::Nutcracker, 60.0, 90.0);
        n.hp = 990; // 990 <= 1800 * 0.55 = 990 → the gate fires
        // Mid-fight fixture: the previous tick's movement step latched
        // oldPosition = position (`NPC.cs:93888` / `:91735`), so the
        // stuck read `position.X == oldPosition.X` (`:57803`) is live.
        n.old_x = n.x;
        n.old_y = n.y;
        n.ai = [7.0, 7.0, 7.0, 7.0];
        n.just_hit = true;
        n.rotation = 1.25;
        n.alpha = 40;
        n.despawn_timer = 5;
        let mut rng = UnifiedRandom::new(3);
        let mut probe = UnifiedRandom::new(3);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!(n.kind, NpcKind::NutcrackerSpinning, "Transform(349)");
        assert_eq!(n.hp, 990, "the hp fraction preserves (1800/1800)");
        // `SetDefaults` resets inside Transform (`:8546`/`:8563`/`:8565`/`:8582`)
        assert!(!n.just_hit);
        assert_eq!(n.rotation, 0.0);
        assert_eq!(n.alpha, 0);
        assert_eq!(n.despawn_timer, Npc::ACTIVE_TIME, "timeLeft = activeTime (`:8582`)");
        // ai[0..3] zeroed by Transform (`:82091-82094`); ai[3] then takes one
        // stuck-counter tick (`:57803-57805`: position.X == oldPosition.X) and
        // `justHit` was already cleared by SetDefaults.
        assert_eq!(n.ai, [0.0, 0.0, 0.0, 1.0], "ai[] reset + stuck counter (`:57797-57827`)");
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next(), "the transform draws nothing");
        }
        // Above the gate: no transform.
        let mut n2 = wired_npc(NpcKind::Nutcracker, 60.0, 90.0);
        n2.hp = 991;
        frost_mob_step(&mut n2, &w, &mut p, &mut rng);
        assert_eq!(n2.kind, NpcKind::Nutcracker, "991 > 990 stays");
    }

    /// a02-0112 — `Transform(349)` runs the full `SetDefaults(349)` reset
    /// (`NPC.cs:82076`): `netUpdate = true` (`:8570`), `dontTakeDamage = false`
    /// (`:8547`), oldPos/oldRot (`:8503-8508`) and the damage/defense re-roll
    /// land, not only the old hand-copied subset.
    #[test]
    fn a02_0112_nutcracker_transform_runs_the_set_defaults_resets() {
        let w = wired_world();
        let mut p = wired_player(&w);
        let mut n = wired_npc(NpcKind::Nutcracker, 60.0, 90.0);
        n.hp = 990; // 990 <= 1800 * 0.55 -> the gate fires
        n.old_x = n.x;
        n.net_update = false;
        n.dont_take_damage = true;
        n.old_pos[0] = glam::Vec2::new(123.0, 456.0);
        n.old_rot[0] = 0.7;
        n.damage_override = Some(999);
        n.defense_override = Some(999);
        n.despawn_timer = 5;
        let mut rng = UnifiedRandom::new(3);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!(n.kind, NpcKind::NutcrackerSpinning, "Transform(349)");
        assert_eq!(n.hp, 990, "the hp fraction preserves");
        assert!(n.net_update, "SetDefaults sets netUpdate = true (`:8570`)");
        assert!(!n.dont_take_damage, "SetDefaults clears dontTakeDamage (`:8547`)");
        assert_eq!(n.old_pos[0], glam::Vec2::ZERO, "oldPos reset (`:8503-8508`)");
        assert_eq!(n.old_rot[0], 0.0, "oldRot reset (`:8505`)");
        assert_ne!(n.damage_override, Some(999), "damage re-roll drops the stale override");
        assert_ne!(n.defense_override, Some(999), "defense re-roll drops the stale override");
        assert_eq!(n.despawn_timer, Npc::ACTIVE_TIME, "timeLeft = activeTime (`:8582`)");
    }

    /// A02-0055 — the Nutcracker/ElfArcher aiStyle-3 arm runs the shared
    /// `AI_003_Fighters` obstacle tail (`NPC.cs:60525-60990`) after the
    /// velocity arm and before the integration: the one-tile wall probe
    /// (`:60645-60646`, `:60805-60823`) fires the `-6f` hop and stamps
    /// netUpdate instead of leaving the walker idling into the wall.
    #[test]
    fn a02_0055_nutcracker_hops_a_one_tile_wall_in_the_shared_tail() {
        let mut w = wired_world();
        // The wall at the probe cell: x = 948 (right edge 976 = tile 61's
        // left edge), width 28 / height 76; col = (948 + 14 + 15)/16 = 61,
        // row = (1524 + 76 - 15)/16 = 99 -> the wall tile is (61, 98).
        {
            let i = w.index(61, 98);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = wired_player(&w);
        p.x = 120.0 * TILE_PX;
        p.y = 95.0 * TILE_PX;
        let mut n = wired_npc(NpcKind::Nutcracker, 60.0, 95.25);
        n.x = 948.0; // right edge 976 = tile 61's left edge
        n.y = 1524.0; // resting on the y=100 ground strip (1600 - 76)
        n.vx = 2.0;
        n.vy = 0.0;
        n.on_ground = true;
        n.sprite_dir = 1;
        // Pre-seed the target/facing latch so TargetClosest's own change
        // flag (`NPC.cs:78732-78735`) cannot explain a netUpdate stamp.
        n.target = 0;
        n.old_target = 0;
        n.facing = 1;
        n.old_direction = 1;
        n.direction_y = -1; // player bottom (1562) <= npc bottom (1600)
        n.old_direction_y = -1;
        n.net_update = false;
        let mut rng = UnifiedRandom::new(17);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert!(n.vy < 0.0, "the -6f one-tile-wall hop fired (`:60820`)");
        assert!(n.net_update, "the hop arm stamps netUpdate (`:60822`)");
    }

    /// ElfArcher (350) through the seam: the aggression entry stops the
    /// walk and latches the 110-tick cycle (`NPC.cs:59801-59804`), drawing
    /// exactly two `Next(-40, 41)`; the fire at ai[1] == 55 requests ONE
    /// FlamingArrow-82 (45 dmg).
    #[test]
    fn s1_d_3_w6_archer_entry_and_fire_through_the_seam() {
        let w = wired_world();
        let mut p = wired_player(&w);
        // Archer at (960, 1520) falls onto the ground strip (top y=1600,
        // the 40px box rests at y=1560); the player at (1280, 1520) stands
        // 320px to the right — inside the 700px aggro gate (`:60347`/`:60372`), LOS
        // clear above the ground.
        p.x = 1280.0;
        p.y = 1520.0;
        let mut n = wired_npc(NpcKind::ElfArcher, 60.0, 95.0);
        n.vx = 1.0;
        let mut rng = UnifiedRandom::new(4242);
        // L-B fix round: settle the archer ON the ground strip first.
        // The stopped arm's wake gate (`NPC.cs:60311-60315`, flag17
        // false → airborne wakes the cycle) fires one tick after an
        // airborne entry — the C# only holds the stop for a grounded
        // walker (the shared collision core zeroes vy on the landing
        // tick). The old fixture entered mid-fall and never reached the
        // fire tick.
        for _ in 0..30 {
            crate::npc_ai::walker_integrate(
                &mut n,
                &w,
                crate::npc_ai::WalkerParams {
                    speed: 1.0,
                    jump: -6.0,
                    aggro_x: 0.0,
                    aggro_y: 0.0,
                },
                GRAVITY,
                MAX_FALL,
            );
            if n.on_ground {
                break;
            }
        }
        assert!(n.on_ground, "the archer settles on the strip");
        // The entry latches the cycle on the next grounded tick.
        for _ in 0..30 {
            frost_mob_step(&mut n, &w, &mut p, &mut rng);
            if n.ai[1] == 110.0 {
                break;
            }
        }
        assert_eq!(n.ai[1], 110.0, "the entry latches the cycle (`:60380`)");
        assert!(n.ai[2] > 0.0, "the octant latches (`:60381-60403`)");
        // Run to the fire tick: the decrement walks 110 → 55, the fire
        // lands on the tick that READS 56.
        let mut fired = false;
        for _ in 0..60 {
            frost_mob_step(&mut n, &w, &mut p, &mut rng);
            if !n.wants_hostile_shot.is_empty() {
                fired = true;
                break;
            }
        }
        assert!(fired, "the fire tick requests the shot (`:59900`)");
        let (kind, _sx, _sy, _svx, _svy, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, crate::projectile::FLAMING_ARROW_HOSTILE, "num171 = 82 (`:60094`)");
        assert_eq!(dmg, 45, "num170 = 45 (`:60107-60110`)");
    }

    /// a02-0113 — `archer_step` ORs the three shooter-block `netUpdate`
    /// stamps (`NPC.cs:59786` justHit, `:60089` fire, `:60374` entry) into
    /// `Npc::net_update`; the latch is cleared before each tick here so the
    /// stamping tick is the one that raised it.
    #[test]
    fn a02_0113_archer_step_ors_the_net_update_stamps() {
        let w = wired_world();
        let mut p = wired_player(&w);
        p.x = 1280.0;
        p.y = 1520.0;
        let mut n = wired_npc(NpcKind::ElfArcher, 60.0, 95.0);
        n.vx = 1.0;
        n.facing = 1;
        let mut rng = UnifiedRandom::new(4242);
        for _ in 0..30 {
            crate::npc_ai::walker_integrate(
                &mut n,
                &w,
                crate::npc_ai::WalkerParams {
                    speed: 1.0,
                    jump: -6.0,
                    aggro_x: 0.0,
                    aggro_y: 0.0,
                },
                GRAVITY,
                MAX_FALL,
            );
            if n.on_ground {
                break;
            }
        }
        assert!(n.on_ground, "the archer settles on the strip");
        // `:60374` — the entry tick.
        for _ in 0..30 {
            n.net_update = false;
            frost_mob_step(&mut n, &w, &mut p, &mut rng);
            if n.ai[1] == 110.0 {
                break;
            }
        }
        assert_eq!(n.ai[1], 110.0, "the entry latches the cycle");
        assert!(
            n.net_update,
            "the entry stamp reaches npc.net_update (`:60374`)"
        );
        // `:60089` — the fire tick.
        let mut fired = false;
        for _ in 0..60 {
            n.net_update = false;
            frost_mob_step(&mut n, &w, &mut p, &mut rng);
            if !n.wants_hostile_shot.is_empty() {
                fired = true;
                break;
            }
        }
        assert!(fired, "the fire tick requests the shot");
        assert!(
            n.net_update,
            "the fire stamp reaches npc.net_update (`:60089`)"
        );
        // `:59786` — the justHit interrupt on a stopped non-fire tick.
        n.ai[2] = 3.0;
        n.ai[1] = 100.0;
        n.just_hit = true;
        n.net_update = false;
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!((n.ai[1], n.ai[2]), (30.0, 0.0));
        assert!(
            n.net_update,
            "the justHit stamp reaches npc.net_update (`:59786`)"
        );
    }

    /// A02-0027 — the AI_003_Fighters / AI_062 / AI_350 netMode gates on the
    /// live synced role (`buffs.net_mode`): a client (`netMode == 1`) skips
    /// the 348->349 Nutcracker transform (`NPC.cs:57707-57710`), the
    /// ElfCopter cadence + six draws (`:34306`) and the ElfArcher
    /// FlamingArrow spawn (`:60249-60286`).
    #[test]
    fn a02_0027_client_skips_nutcracker_transform_and_frost_shots() {
        let w = wired_world();
        let mut p = wired_player(&w);
        // 348->349 transform is host-only.
        let mut n = wired_npc(NpcKind::Nutcracker, 60.0, 90.0);
        n.hp = 990; // <= 1800 * 0.55
        n.buffs.net_mode = 1;
        let mut rng = UnifiedRandom::new(3);
        frost_mob_step(&mut n, &w, &mut p, &mut rng);
        assert_eq!(n.kind, NpcKind::Nutcracker, "a client keeps the un-transformed form");
        let mut host = wired_npc(NpcKind::Nutcracker, 60.0, 90.0);
        host.hp = 990;
        frost_mob_step(&mut host, &w, &mut p, &mut rng);
        assert_eq!(host.kind, NpcKind::NutcrackerSpinning, "the host still transforms");

        // ElfCopter: the client skips the localAI cadence and the six draws.
        p.x = 1300.0;
        p.y = 600.0;
        let mut c = wired_npc(NpcKind::ElfCopter, 60.0, 60.0);
        c.x = 1000.0;
        c.y = 600.0;
        c.local_ai[0] = 14.0;
        c.buffs.net_mode = 1;
        let mut rng = UnifiedRandom::new(12345);
        let mut probe = UnifiedRandom::new(12345);
        frost_mob_step(&mut c, &w, &mut p, &mut rng);
        assert_eq!(c.local_ai[0], 14.0, "the client cadence does not tick (`:34306`)");
        assert!(c.wants_hostile_shot.is_empty(), "no client-side shot");
        for _ in 0..8 {
            assert_eq!(rng.next(), probe.next(), "the six draws are skipped on a client");
        }

        // ElfArcher: the jitter draws + octant still run; the spawn waits.
        p.x = 1280.0;
        p.y = 1520.0;
        let mut a = wired_npc(NpcKind::ElfArcher, 60.0, 95.0);
        a.vx = 1.0;
        a.facing = 1;
        a.buffs.net_mode = 1;
        let mut rng = UnifiedRandom::new(4242);
        for _ in 0..30 {
            crate::npc_ai::walker_integrate(
                &mut a,
                &w,
                crate::npc_ai::WalkerParams {
                    speed: 1.0,
                    jump: -6.0,
                    aggro_x: 0.0,
                    aggro_y: 0.0,
                },
                GRAVITY,
                MAX_FALL,
            );
            if a.on_ground {
                break;
            }
        }
        assert!(a.on_ground, "the archer settles on the strip");
        for _ in 0..30 {
            frost_mob_step(&mut a, &w, &mut p, &mut rng);
            if a.ai[1] == 110.0 {
                break;
            }
        }
        assert_eq!(a.ai[1], 110.0, "the client still runs the shooter block");
        for _ in 0..60 {
            frost_mob_step(&mut a, &w, &mut p, &mut rng);
        }
        assert!(
            a.wants_hostile_shot.is_empty(),
            "the FlamingArrow spawn is host-only (`:60249`)"
        );
    }
}
