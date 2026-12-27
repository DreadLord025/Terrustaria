//! Empress of Light's machine — `NPC.AI_120_HallowBoss`
//! (`NPC.cs:46514-47517`), aiStyle 120, `NPCID.HallowBoss` (636,
//! `ID/NPCID.cs:12343`). S1-D-3 empress audit/gap-fill; **live** via the
//! aiStyle-120 dispatch (`npc.rs`: `120 => self.ai_120_empress(...)`),
//! which builds the env/state, calls [`empress_ai_step`], drains the
//! `EmpressRequest`s for the wiring to resolve, and feeds
//! [`should_empress_be_enraged`] to the dodge stamp and the halo light.
//! The machine is pure functions over a local state struct plus the
//! witness tests below.
//!
//! The machine (`ai[0]` state, `ai[1]` timer, `ai[2]` pattern counter,
//! `ai[3]` phase/enrage latch: 0 normal, 1 phase 2, 2 day-enraged,
//! 3 enraged phase 2 — `IsInPhase2` = 1|3 `:46375-46382`,
//! `IsGenuinelyEnraged` = 2|3 `:46384-46391`):
//! * **materialize** (0, `:46585-46637`): 180 ticks, the 874 Death
//!   Aurora at centre+(0,-80), the opacity ramp, the 2-dust trail;
//! * **pattern pick** (1, `:46638-46827`): the dash (`DashTo`,
//!   `:47519-47535`) then the classic 10-slot cycle
//!   `[2,8,6,8,5,2,8,4,8,5]` (hp ≤ 50 % forces 10), the phase-2
//!   9-slot `[7,2,8,5,2,6,4,8,12]` / expert 10-slot
//!   `[7,2,8,11,5,2,6,4,8,12]`; 8 → 9 when the target is to the right;
//!   the despawn gates (invalid target / > 6400 px / enraged-at-night
//!   or dusk ≥ 53400) force 13;
//! * **prismatic bolts** (2, `:46828-46883`): 873 Rainbow Streaks every
//!   3 ticks (2 expert), the ±π/4 random fan; phase-2 expert: the
//!   full-circle 10-speed variant (BOTH draws fire, `:46854-46857`);
//! * **death aurora** (3, `:46884-46905`): the `% 180` volley is
//!   unreachable (the state ends at 120) — ported as-is;
//! * **ethereal lances** (4, `:46906-47014`): 919 Fairy Queen Lances on
//!   the 300/450-px ring around the player, every 4 ticks < 100;
//! * **lasting rainbows** (5, `:47016-47056`): the 13-bolt 872 ring
//!   with the random start angle;
//! * **sun dance** (6, `:47058-47096`): 923 Sun Dances, 6 (8 expert)
//!   per volley at ticks 0/60/120;
//! * **lance walls** (7, `:47098-47197`): the six geometric 919 walls;
//!   14 lances classic (the f32 `<= 1f` loop hits exactly 1.0 on the
//!   13th add of 1/13) / 18 expert; the discarded `Main.rand.NextFloat()`
//!   (`:47119`) STILL advances the stream;
//! * **dash** (8/9, `:47199-47242`): the side dash, invulnerable only
//!   6..40, damage ×1.5 in 41..90;
//! * **transform** (10, `:47244-47275`): at tick 90 `ai[3]` 0→1 / 2→3
//!   and the centre snaps over the target;
//! * **spiral bolts** (11, `:47276-47365`): the expert-phase-2 lance
//!   variant behind the player's velocity, every 3 ticks;
//! * **rotating streaks** (12, `:47367-47415`): 873 every 6 (4 expert)
//!   ticks in 10..60, the angle rides `(ai[1]-10)/50`;
//! * **despawn** (13, `:47417-47491`): the alpha ramp ±5, the 5-dust
//!   trail; at alpha 255 `active = false` and the tail is SKIPPED.
//!
//! The day-enrage gate (`ShouldEmpressBeEnraged`, `:46486-46512`):
//! non-remix = `Main.dayTime`; remix = the sticky `NPC.empressRageMode`
//! latch set when the boss is above `worldSurface * 16`. At full life
//! the latch adds 2 to `ai[3]` (`:46535-46537`, again at the end of the
//! materialize `:46629-46631`); enraged: every damage row 9999
//! (`:46563-46571`, contact `:47496-47499`), `flag2` forced true. The
//! one-shot kill itself is the 9999 damage — the tint
//! (`Main.OurFavoriteColor`, `Main.cs:26615-26620`, `:28282-28293`)
//! and the `IsDamageDodgeable` false arm (`NPC.cs:79698-79711`) are
//! render/dodge-side, noted for the wiring.
//!
//! **RNG by construction** — every `Main.rand` draw is consumed in C#
//! order (each draw = one `InternalSample`, `UnifiedRandom.cs:62-88`):
//! * `DoMagicEffect` (`:46393-46484`): per dust, the `NewDustPerfect`
//!   ARGUMENTS evaluate first — `NextVector2CircularEdge` (1,
//!   `Utils.cs:1298-1301` → `NextVector2Unit` `:1288-1291`), the scale
//!   `NextFloat` (1), the colour `NextFloat` (1), the scale `NextFloat`
//!   (1) — then `Dust.NewDust`'s own 6 (`Dust.cs:177-182`, `:197`:
//!   `Next(w-4)`, `Next(h-4)` with w/h clamped ≥ 5, `Next(-20,21)` ×2,
//!   `Next(3)`, `Next(-20,21)`). Effect 5 with 0 < progress draws
//!   `Next(86,92)` ONCE (`:46430`) even when progress ≥ 1 zeroes the
//!   count; progress == 0 draws NOTHING (count 0, `:46422-46426` — the
//!   `customData` dust branch `:46462-46481` is dead code).
//! * case 0 trail (`:46601-46619`): per dust 6 (`NewDust`, w/h = 100)
//!   + 2 (`NextVector2Circular`, `Utils.cs:1293-1296`) + 1 (velocity)
//!   + 1 (fadeIn) + 6 (`CloneDust` → `NewDust`, `Dust.cs:270-276`) = 16;
//! * case 13 trail (`:47453-47471`): 1 (colour) + 6 + 2 + 1 (velocity)
//!   + 1 (scale) + 1 (fadeIn) + 6 = 18 per dust ×5;
//! * gameplay: case 2 `NextFloatDirection` (`:46854`, +`NextFloat`
//!   `:46857` when phase-2 expert), case 5 `NextFloat` (`:47037`),
//!   case 7 the DISCARDED `NextFloat` (`:47119`).
//! Dust-pool assumption (documented deviation): the pool is below the
//! 50 % `maxDustToDraw` threshold (`Dust.cs:149-155` — the 0.5 skip
//! tier) and on-screen, so `Dust.NewDust`'s skip draws and early-outs
//! (`Dust.cs:77-101`) never fire; `ChildSafety.Disabled` is true by
//! default (`GameContent/ChildSafety.cs:15`) so its branch
//! (`Dust.cs:201-220`) never draws. Dust type 267 is in NONE of the
//! extra-draw type lists (`Dust.cs:221-259`), so exactly 6 draws per
//! `NewDust`; `CloneDust` (`Dust.cs:265-293`) forwards w/h = 0 → 6 more.
//!
//! Documented deviations (also `docs/ANALYSIS.md`, S1-D-3 empress):
//! * A02-0109/A02-0110: the `SoundID.Item160-165` plays ride
//!   `EmpressOut::sounds` (the adapter drains them to `wants_sound`) and the
//!   type-267/86..91 dust particles spawn on the live pool through
//!   `empress_ai_step_with_dust` (the adapter's entry); the pure
//!   `empress_ai_step` keeps the draw-only path above. `GetSpawnSource_ForProjectile`
//!   stays folded into the adapter's projectile requests;
//! * `TargetClosest` is a request marker for the four C# mid-tick call
//!   sites; the adapter resolves it SYNCHRONOUSLY before the step on
//!   those ticks (the fishron pre-gate pattern, `npc.rs::ai_120_empress`),
//!   so `EmpressEnv` carries the post-selection target in the same tick;
//! * single-player assumed (`Main.netMode != 1`): every `NewProjectile`
//!   fires and the `Boss_CanShootExtraAt` scans (`:47537-47557`) run
//!   over the caller's ascending-slot player slice;
//! * the remix scan (`:46494-46509`) resolves the FIRST `Main.npc`
//!   slot with `type == 636` (no active/life check) and returns false
//!   with the latch cleared when none exists (`num < 0`); the adapter
//!   passes that centre through `EmpressEnv::remix_scan_center`
//!   (`Main.cs:18202-18204` clears the latch when no 636 is alive);
//! * `Vector2.Normalize` of an exactly-zero vector yields NaN in XNA;
//!   the port guards to zero (the Fishron precedent) — only differs on
//!   exact overlap;
//! * the 874/873/872/919/923 projectiles have no port AI yet — the
//!   spawns are REQUESTS carrying the C# `ai[0]`/`ai[1]` arguments.

#![allow(dead_code)] // the request-only variants stay inert until the 8xx projectile AIs land

use std::f32::consts::PI;
use tr_core::particles::{Color, DustPool, SpawnCtx, DUST_SENTINEL};
use tr_core::{UnifiedRandom, World};

/// `NPC.SetDefaults` type 636 (`NPC.cs:17232-17250`): 100x100, aiStyle
/// 120, damage 80, defense 50, lifeMax 70000, knockBackResist 0,
/// noGravity + noTileCollide, boss, Opacity 0 (alpha 255),
/// dontTakeDamage true, npcSlots 16, value 25 gold.
pub const EMPRESS_WIDTH: f32 = 100.0;
pub const EMPRESS_HEIGHT: f32 = 100.0;
pub const EMPRESS_DEF_DAMAGE: i32 = 80;
pub const EMPRESS_DEF_DEFENSE: i32 = 50;
pub const EMPRESS_LIFE_MAX: i32 = 70000;

/// The machine's live state — the fields `AI_120` reads/writes.
#[derive(Clone, Copy, Debug)]
pub struct EmpressState {
    /// `this.ai[0]` — the state (0..13).
    pub ai0: f32,
    /// `this.ai[1]` — the state timer.
    pub ai1: f32,
    /// `this.ai[2]` — the pattern counter (reset by the transform).
    pub ai2: f32,
    /// `this.ai[3]` — the phase/enrage latch (0/1/2/3).
    pub ai3: f32,
    /// `this.localAI[0]` — the 44-tick wing-frame clock (`:47508-47511`).
    pub local_ai0: f32,
    /// `base.position` (top-left); `base.Center` derives from it.
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// `this.alpha` (0 opaque .. 255 invisible); `Opacity` derives.
    pub alpha: i32,
    /// `this.damage` — rewritten every tick from `defDamage`.
    pub damage: i32,
    /// `this.defense` — rewritten every tick from `defDefense`.
    pub defense: i32,
    pub life: i32,
    pub life_max: i32,
    /// `this.defDamage`/`this.defDefense` (the `SetDefaults` latches).
    pub def_damage: i32,
    pub def_defense: i32,
    /// `this.target` (the spawn owner for the extra-shot skip).
    pub target: i32,
    /// `base.whoAmI` (the sun dance's `ai[1]`, `:46519`).
    pub who_am_i: i32,
}

impl Default for EmpressState {
    fn default() -> Self {
        Self {
            ai0: 0.0,
            ai1: 0.0,
            ai2: 0.0,
            ai3: 0.0,
            local_ai0: 0.0,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            alpha: 255, // Opacity = 0f in SetDefaults (`:17247`)
            damage: EMPRESS_DEF_DAMAGE,
            defense: EMPRESS_DEF_DEFENSE,
            life: EMPRESS_LIFE_MAX,
            life_max: EMPRESS_LIFE_MAX,
            def_damage: EMPRESS_DEF_DAMAGE,
            def_defense: EMPRESS_DEF_DEFENSE,
            target: 0,
            who_am_i: 0,
        }
    }
}

impl EmpressState {
    /// `base.Center` (`Entity.cs:50-60` — position + size/2).
    pub fn center(&self) -> (f32, f32) {
        (self.x + EMPRESS_WIDTH / 2.0, self.y + EMPRESS_HEIGHT / 2.0)
    }
    /// `this.Opacity` getter (`NPC.cs:6851-6856`).
    pub fn opacity(&self) -> f32 {
        1.0 - self.alpha as f32 / 255.0
    }
    /// `this.Opacity` setter (`NPC.cs:6857-6861`) — the truncating cast.
    pub fn set_opacity(&mut self, value: f32) {
        self.alpha = ((1.0 - value) * 255.0).clamp(0.0, 255.0) as i32;
    }
    /// `AI_120_HallowBoss_IsInPhase2` (`NPC.cs:46375-46382`).
    pub fn is_in_phase2(&self) -> bool {
        self.ai3 == 1.0 || self.ai3 == 3.0
    }
    /// `AI_120_HallowBoss_IsGenuinelyEnraged` (`NPC.cs:46384-46391`).
    pub fn is_genuinely_enraged(&self) -> bool {
        self.ai3 == 2.0 || self.ai3 == 3.0
    }
}

/// One player slot for the `Boss_CanShootExtraAt` scans
/// (`NPC.cs:47537-47557`). The caller passes the slice in ASCENDING
/// slot order (the C# scans `for (i = 0; i < 255; i++)`).
#[derive(Clone, Copy, Debug)]
pub struct EmpressExtraPlayer {
    /// The `Main.player` slot index.
    pub index: i32,
    pub cx: f32,
    pub cy: f32,
    pub vx: f32,
    pub vy: f32,
    pub active: bool,
    pub dead: bool,
    /// `this.playerInteraction[index]`.
    pub interaction: bool,
}

/// The per-tick environment the arm reads from `Main`/the target.
#[derive(Clone, Copy, Debug)]
pub struct EmpressEnv {
    /// `this.difficulty` (latched at `SetDefaults`, `NPC.cs:18150`;
    /// `GameDifficultyLevel` Classic 1 / Expert 2 / Master 3,
    /// `DataStructures/GameDifficultyLevel.cs:7-11`).
    pub difficulty: f32,
    /// `Main.dayTime`.
    pub day_time: bool,
    /// `Main.time` (the dusk gate reads ≥ 53400, `:46805`).
    pub time: f64,
    /// `Main.remixWorld` (`:46488`).
    pub remix_world: bool,
    /// `NPC.empressRageMode` — the sticky remix latch (`:46490`);
    /// the updated value rides `EmpressOut::empress_rage_mode`.
    pub empress_rage_mode: bool,
    /// `Main.worldSurface` in TILES (the gate multiplies by 16,
    /// `:46503` — a DOUBLE compare in the C#).
    pub world_surface: f64,
    /// `Main.getGoodWorld` (`:46641`).
    pub get_good_world: bool,
    /// The target player's centre/velocity (`GetTargetData`,
    /// `NPC.cs:6932-6943`).
    pub target_cx: f32,
    pub target_cy: f32,
    pub target_vx: f32,
    pub target_vy: f32,
    /// `!HasValidTarget` (`NPC.cs:6688-6702`: target out of 0..254,
    /// player inactive/dead/ghost) — `NPCAimedTarget.Invalid`.
    pub target_invalid: bool,
    /// The FIRST `Main.npc` slot whose `type == 636` (no active/life check —
    /// `ShouldEmpressBeEnraged`'s scan, `:46494-46502`) and its `Center.Y`.
    /// `None` means "no 636 slot exists" (`num < 0`): the gate then clears
    /// the latch and returns false, exactly like the C# `num >= 0` guard.
    pub remix_scan_center: Option<(f32, f32)>,
}

impl Default for EmpressEnv {
    fn default() -> Self {
        Self {
            difficulty: 1.0,
            day_time: false,
            time: 0.0,
            remix_world: false,
            empress_rage_mode: false,
            world_surface: 0.0,
            get_good_world: false,
            target_cx: 0.0,
            target_cy: 0.0,
            target_vx: 0.0,
            target_vy: 0.0,
            target_invalid: false,
            remix_scan_center: None,
        }
    }
}

/// A spawn/side-effect the arm requests; the wiring resolves them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EmpressRequest {
    /// `Projectile.NewProjectile` — `kind` is the vanilla id (874/873/
    /// 872/919/923), `ai0`/`ai1` the two spawn arguments verbatim.
    Projectile {
        kind: i32,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        damage: i32,
        ai0: f32,
        ai1: f32,
    },
    /// `this.TargetClosest()` — the wiring runs the S1-D-3p helper.
    TargetClosest,
}

/// One `SoundEngine.PlaySound(SoundID.ItemN, Center)` play (`A02-0109`):
/// `style` is the `LegacySoundStyle(2, style)` number (160..=165), `x`/`y`
/// the `Center` at the C# call site. The adapter drains each onto
/// `Npc::wants_sound` as `NpcSoundCue::ItemCue(style)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmpressSound {
    pub style: i32,
    pub x: f32,
    pub y: f32,
}

/// A02-0110 — the live-dust sink of `empress_ai_step_with_dust`: the real
/// `Main.dust` pool, the frame's `SpawnCtx` and the `World` (the
/// `npc_dust::skeletron_trail` convention). `None` in the impl is the pure
/// witness mode (the same draws, no pool).
pub struct EmpressDustEnv<'a> {
    pub dust: &'a mut DustPool,
    pub ctx: &'a SpawnCtx,
    pub world: &'a World,
}

/// The per-tick output beside the state mutations.
#[derive(Clone, Debug)]
pub struct EmpressOut {
    pub requests: Vec<EmpressRequest>,
    /// A02-0109 — this tick's `SoundID.Item160..165` plays, in C# order.
    pub sounds: Vec<EmpressSound>,
    /// `this.netUpdate = true` was written this tick.
    pub net_update: bool,
    /// `this.dontTakeDamage = !flag6` (`:47494`).
    pub dont_take_damage: bool,
    /// `this.active` — case 13's alpha-255 despawn clears it
    /// (`:47479-47486`) and SKIPS the tail.
    pub active: bool,
    /// The updated `NPC.empressRageMode` static (`:46505-46508`).
    pub empress_rage_mode: bool,
}

/// XNA `Vector2` ops on `(x, y)` pairs, f32 throughout (the C# struct
/// is float; `Math.Cos/Sin/Atan2` run in double and cast back).
type V2 = (f32, f32);

fn v_add(a: V2, b: V2) -> V2 {
    (a.0 + b.0, a.1 + b.1)
}
fn v_sub(a: V2, b: V2) -> V2 {
    (a.0 - b.0, a.1 - b.1)
}
fn v_scale(a: V2, s: f32) -> V2 {
    (a.0 * s, a.1 * s)
}
fn v_len(a: V2) -> f32 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}
fn v_dot(a: V2, b: V2) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
/// `Vector2.Distance` — sqrt of the squared component deltas.
fn v_dist(a: V2, b: V2) -> f32 {
    v_len(v_sub(a, b))
}
/// `Vector2.Normalize` — XNA divides UNGUARDED (zero → NaN); the port
/// guards the exact-overlap case to zero (the documented deviation).
fn normalize(a: V2) -> V2 {
    let len = v_len(a);
    if len > 0.0 && len.is_finite() {
        (a.0 / len, a.1 / len)
    } else {
        (0.0, 0.0)
    }
}
/// `Utils.SafeNormalize` (`Utils.cs:1928-1935`) — zero/NaN → default.
fn safe_normalize(a: V2, default: V2) -> V2 {
    if (a.0 == 0.0 && a.1 == 0.0) || a.0.is_nan() || a.1.is_nan() {
        default
    } else {
        normalize(a)
    }
}
/// `Utils.RotatedBy` (`Utils.cs:1744-1753`) — cos/sin in DOUBLE of the
/// double angle, cast to f32, then the f32 component math.
fn rotated_by(a: V2, radians: f64) -> V2 {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    (a.0 * c - a.1 * s, a.0 * s + a.1 * c)
}
/// `Utils.ToRotation` (`Utils.cs:1721-1724`) — `Atan2` in double.
fn to_rotation(a: V2) -> f32 {
    (a.1 as f64).atan2(a.0 as f64) as f32
}
/// `Vector2.Lerp` — `value1 + (value2 - value1) * amount`, f32 order.
fn v_lerp(a: V2, b: V2, t: f32) -> V2 {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
/// `MathHelper.Lerp` (scalar).
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `Utils.GetLerpValue(..., clamped)` (`Utils.cs:315-343`) — the
/// inverted-range clamp branch included.
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}
/// `Utils.Remap` (`Utils.cs:345-348`) — clamped by default.
fn remap(from_value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value(from_min, from_max, from_value, true))
}
/// `Utils.ToDirectionInt` (`Utils.cs:2123-2130`) — bool → ±1 (NOT 0/1).
fn to_direction_int(b: bool) -> i32 {
    if b {
        1
    } else {
        -1
    }
}

/// `NPC.SimpleFlyMovement` (`NPC.cs:78350-78384`) — the per-axis accel
/// with the sign-reversal DOUBLE add (only when the first add leaves
/// the velocity still on the old side of zero).
fn simple_fly_movement(vx: &mut f32, vy: &mut f32, desired_x: f32, desired_y: f32, move_speed: f32) {
    if *vx < desired_x {
        *vx += move_speed;
        if *vx < 0.0 && desired_x > 0.0 {
            *vx += move_speed;
        }
    } else if *vx > desired_x {
        *vx -= move_speed;
        if *vx > 0.0 && desired_x < 0.0 {
            *vx -= move_speed;
        }
    }
    if *vy < desired_y {
        *vy += move_speed;
        if *vy < 0.0 && desired_y > 0.0 {
            *vy += move_speed;
        }
    } else if *vy > desired_y {
        *vy -= move_speed;
        if *vy > 0.0 && desired_y < 0.0 {
            *vy -= move_speed;
        }
    }
}

/// `GetAttackDamage_ForProjectiles` (`NPC.cs:7086-7089`) — the
/// classic→expert Remap of `this.difficulty`, truncated to int.
fn attack_damage_for_projectiles(difficulty: f32, normal: f32, expert: f32) -> i32 {
    remap(difficulty, 1.0, 2.0, normal, expert) as i32
}

/// `NPC.ShouldEmpressBeEnraged` (`NPC.cs:46486-46512`). The remix scan
/// (`:46494-46502`) takes the FIRST 636 in `Main.npc` slot order (no
/// active/life check — a stale corpse still decides the latch); the
/// adapter passes that centre through [`EmpressEnv::remix_scan_center`],
/// and `None` means NO 636 slot exists (`num < 0`): the latch clears and
/// the gate answers false. Returns the updated sticky latch beside the
/// answer; the non-remix arm leaves it untouched. `pub(crate)` since
/// W4-d125: the wiring's `IsDamageDodgeable` stamp (`npc.rs::ai_120_empress`)
/// reads the same gate at contact time.
pub(crate) fn should_empress_be_enraged(_s: &EmpressState, env: &EmpressEnv) -> (bool, bool) {
    if env.remix_world {
        if env.empress_rage_mode {
            return (true, true);
        }
        // `:46503-46509` — `num >= 0` (a 636 slot exists) AND the DOUBLE
        // compare `Center.Y < worldSurface * 16.0` of the first-636 slot;
        // no slot clears the latch and returns false.
        let Some((_, scan_y)) = env.remix_scan_center else {
            return (false, false);
        };
        if (scan_y as f64) < env.world_surface * 16.0 {
            return (true, true);
        }
        return (false, false);
    }
    (env.day_time, env.empress_rage_mode)
}

/// `Dust.NewDust`'s RNG consumption (`Dust.cs:177-180`, `:182`, `:197`) under
/// the documented pool assumption (no skip draws, no early-out):
/// `Next(max(w,5)-4)`, `Next(max(h,5)-4)`, `Next(-20,21)` ×2,
/// `Next(3)`, `Next(-20,21)` — six draws, in order. The visuals are
/// skipped; only the stream advances.
fn new_dust_draws(rng: &mut UnifiedRandom, width: i32, height: i32) {
    let w = width.max(5); // `Dust.cs:160-169`
    let h = height.max(5);
    rng.next_max(w - 4); // :177
    rng.next_max(h - 4); // :178
    rng.next_range(-20, 21); // :179
    rng.next_range(-20, 21); // :180
    rng.next_max(3); // :182
    rng.next_range(-20, 21); // :197
}

/// `Utils.NextVector2Unit` (`Utils.cs:1288-1291`) — one `NextFloat`;
/// the angle is FLOAT arithmetic (`startRotation + rotationRange *
/// NextFloat()`, default range `(float)Math.PI * 2f`), then
/// `ToRotationVector2` (`Utils.cs:1733-1736`) cos/sin in double of the
/// widened float, cast back to f32.
fn next_vector2_unit(rng: &mut UnifiedRandom) -> V2 {
    let angle = PI * 2.0 * rng.next_float();
    ((angle as f64).cos() as f32, (angle as f64).sin() as f32)
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`) — the unit draw
/// THEN a second `NextFloat` radius scale.
fn next_vector2_circular(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> V2 {
    let unit = next_vector2_unit(rng);
    let r = rng.next_float();
    (unit.0 * half_w * r, unit.1 * half_h * r)
}

/// `Main.hslToRgb(h, 1f, 0.5f)` as an XNA `Color` (alpha 255): the
/// byte-quantised `tr_core::tile_light::hsl_to_rgb` floats recovered to
/// bytes with `round` FIRST (the `npc_ai_style65::hsl_color_scaled`
/// precedent — a plain cast can truncate a hair-below integer down a byte).
fn hsl_color(hue: f32) -> Color {
    let [r, g, b] = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.5);
    Color::new(
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
        255,
    )
}

/// A02-0109 — queue one `SoundEngine.PlaySound(SoundID.Item{style}, Center)`.
fn push_sound(out: &mut EmpressOut, s: &EmpressState, style: i32) {
    let (x, y) = s.center();
    out.sounds.push(EmpressSound { style, x, y });
}

/// A02-0110 — `:46601-46620`: the materialize trail (2 × `Dust.NewDust`
/// type 267, w/h = 100, the post-writes and `Dust.CloneDust`). With
/// `dust_env` the particles land in the live pool; `None` consumes the
/// identical 16 draws per dust (the pure witness path, the documented pool
/// assumption).
fn materialize_dust_trail(
    s: &EmpressState,
    rng: &mut UnifiedRandom,
    dust_env: Option<&mut EmpressDustEnv<'_>>,
) {
    // `float num68 = MathHelper.Lerp(1.3f, 0.7f, Opacity) * Utils.GetLerpValue(0f, 120f, ai[1], clamped: true);`
    let num68 = lerp(1.3, 0.7, s.opacity()) * get_lerp_value(0.0, 120.0, s.ai1, true);
    // `Color newColor2 = Main.hslToRgb(this.ai[1] / 180f, 1f, 0.5f);`
    let new_color = hsl_color(s.ai1 / 180.0);
    let w = EMPRESS_WIDTH as i32;
    let h = EMPRESS_HEIGHT as i32;
    let (cx, cy) = s.center();
    let Some(de) = dust_env else {
        for _ in 0..2 {
            new_dust_draws(rng, w, h);
            next_vector2_circular(rng, EMPRESS_WIDTH * 3.0, EMPRESS_HEIGHT * 3.0);
            rng.next_float(); // velocity *= NextFloat() * 0.8f
            rng.next_float(); // fadeIn 0.6 + NextFloat() * 0.7 * num68
            new_dust_draws(rng, 0, 0); // CloneDust, Dust.cs:265-293
        }
        return;
    };
    for _ in 0..2 {
        let idx = de.dust.new_dust(
            rng,
            de.ctx,
            de.world,
            glam::Vec2::new(s.x, s.y),
            w,
            h,
            267,
            0.0,
            0.0,
            0,
            new_color,
            1.0,
        );
        // `position = Center + NextVector2Circular(width * 3f, height * 3f) + (0, -150)`
        let off = next_vector2_circular(rng, EMPRESS_WIDTH * 3.0, EMPRESS_HEIGHT * 3.0);
        let vel_mul = rng.next_float() * 0.8;
        let fade_in = 0.6 + rng.next_float() * 0.7 * num68;
        if let Some(d) = de.dust.slots_mut().get_mut(idx) {
            d.position = glam::Vec2::new(cx + off.0, cy + off.1 - 150.0);
            d.velocity.x *= vel_mul;
            d.velocity.y *= vel_mul;
            d.no_gravity = true;
            d.fade_in = fade_in;
            d.velocity.y += 3.0;
            d.scale = 0.35;
        }
        if idx != DUST_SENTINEL {
            // `Dust dust2 = Dust.CloneDust(num69);` then scale /= 2,
            // fadeIn *= 0.85, color = white.
            let child = de.dust.clone_dust(rng, de.ctx, de.world, idx);
            if let Some(d) = de.dust.slots_mut().get_mut(child) {
                d.scale /= 2.0;
                d.fade_in *= 0.85;
                d.color = Color::WHITE;
            }
        }
    }
}

/// `NPC.AI_120_HallowBoss_DoMagicEffect` (`NPC.cs:46393-46484`). A02-0110:
/// with `dust_env` the `Dust.NewDustPerfect` particles (type 267, or the
/// drawn 86..91 gem type for effect 5) spawn on the live pool and take the
/// per-effect post-writes; `None` keeps the draw-only path.
/// Per-dust argument order: CircularEdge (1) → velocity NextFloat (1) →
/// colour NextFloat (1) → scale NextFloat (1) → NewDust's own 6
/// (`NewDustPerfect` forwards w/h = 0 → clamped 5, `Dust.cs:55-64`).
fn do_magic_effect(
    s: &EmpressState,
    spot: V2,
    effect_type: i32,
    progress: f32,
    rng: &mut UnifiedRandom,
    dust_env: Option<&mut EmpressDustEnv<'_>>,
) {
    let mut num = 4.0f32; // the CircularEdge radius
    let mut num2 = 1.0f32;
    let mut fade_in = 0.0f32;
    let mut num3 = 0.5f32;
    let mut count = 2; // num4, `:46399`
    let mut dust_type = 267; // num5, `:46400`
    match effect_type {
        1 => {
            // `:46403-46407`
            num2 = 0.5;
            fade_in = 2.0;
            num3 = 0.0;
        }
        2 | 4 => {
            // `:46408-46415`
            num = 50.0;
            num2 = 0.5;
            fade_in = 0.0;
            num3 = 0.0;
            count = 4;
        }
        3 => {
            // `:46416-46421`
            num = 30.0;
            num2 = 0.1;
            fade_in = 2.5;
            num3 = 0.0;
        }
        5 => {
            // `:46422-46436` — progress == 0: count 0, NO draws at all
            // (the customData branch `:46462-46481` is dead code).
            if progress == 0.0 {
                count = 0;
            } else {
                count = 5;
                // :46430 — drawn even if >= 1 zeroes the count; it IS the
                // dust type of the gem bursts (`num5`).
                dust_type = rng.next_range(86, 92);
            }
            if progress >= 1.0 {
                count = 0; // :46432-46435
            }
        }
        _ => {}
    }
    let Some(de) = dust_env else {
        for _ in 0..count {
            // `:46440` — the NewDustPerfect ARGUMENTS evaluate first:
            next_vector2_unit(rng); // NextVector2CircularEdge, Utils.cs:1298-1301
            rng.next_float(); // the velocity's NextFloat() * (1-num3) + num3
            rng.next_float(); // hslToRgb(Main.rand.NextFloat(), ...)
            rng.next_float(); // (NextFloat() * 2 + 2) * num2
            new_dust_draws(rng, 0, 0); // Dust.cs:55-64 → NewDust(Position, 0, 0, ...)
        }
        return;
    };
    for i in 0..count {
        // `:46440` — the ARGUMENTS evaluate before the NewDustPerfect call:
        let edge = next_vector2_unit(rng); // NextVector2CircularEdge(num, num)
        let vel_mul = rng.next_float() * (1.0 - num3) + num3;
        let vel = (edge.0 * num * vel_mul, edge.1 * num * vel_mul);
        let color = hsl_color(rng.next_float()); // hslToRgb(NextFloat(), 1f, 0.5f)
        let scale = (rng.next_float() * 2.0 + 2.0) * num2;
        let idx = de.dust.new_dust_perfect(
            rng,
            de.ctx,
            de.world,
            glam::Vec2::new(spot.0, spot.1),
            dust_type,
            Some(glam::Vec2::new(vel.0, vel.1)),
            0,
            color,
            scale,
        );
        // `dust.fadeIn = fadeIn; dust.noGravity = true;`
        if let Some(d) = de.dust.slots_mut().get_mut(idx) {
            d.fade_in = fade_in;
            d.no_gravity = true;
        }
        match effect_type {
            2 | 4 => {
                // `:46445-46460` — the ring velocity + the palette colour
                // (alpha halved, alpha byte 127).
                let rot = PI * 2.0 * (i as f32 / 4.0) + PI / 4.0;
                let rv = ((rot as f64).cos() as f32, (rot as f64).sin() as f32);
                let lv = get_lerp_value(1.0, 0.0, progress, true);
                let num6 = if effect_type == 4 { 0.5f32 } else { 0.0f32 };
                let c = hsl_color((i as f32 / 5.0 + num6 + progress * 0.5) % 1.0);
                if let Some(d) = de.dust.slots_mut().get_mut(idx) {
                    d.scale = 3.0
                        * get_lerp_value(0.7, 0.0, progress, true)
                        * get_lerp_value(0.0, 0.3, progress, true);
                    // `dust.velocity = ToRotationVector2() * 8f * lerp; dust.velocity += velocity * 0.3f;`
                    d.velocity = glam::Vec2::new(
                        rv.0 * 8.0 * lv + s.vx * 0.3,
                        rv.1 * 8.0 * lv + s.vy * 0.3,
                    );
                    d.color = Color::new(c.r, c.g, c.b, c.a / 2);
                    d.alpha = 127;
                }
            }
            5 => {
                // `:46471-46480` (the progress == 0 arm is unreachable: count 0)
                let c = hsl_color(progress * 2.0 % 1.0);
                if let Some(d) = de.dust.slots_mut().get_mut(idx) {
                    d.color = c;
                    d.alpha = 0;
                    d.scale = 1.0;
                    d.fade_in = 1.3;
                    // `velocity *= 3f; velocity.X *= 0.1f; velocity += velocity_npc * 1f;`
                    d.velocity.x = d.velocity.x * 3.0 * 0.1 + s.vx;
                    d.velocity.y = d.velocity.y * 3.0 + s.vy;
                }
            }
            _ => {}
        }
    }
}

/// A02-0110 — `NPC.cs:47453-47473`: the despawn fade's 5-dust trail (colour
/// draw, `Dust.NewDust(position - Size * 0.5f, width * 2, height * 2, 267,
/// ...)`, then the post-writes + `CloneDust`). With `dust_env` the real
/// particles spawn on the live pool; `None` consumes the identical 18 draws
/// per dust (the pure witness path).
fn despawn_dust_trail(
    s: &EmpressState,
    rng: &mut UnifiedRandom,
    dust_env: Option<&mut EmpressDustEnv<'_>>,
) {
    let w = EMPRESS_WIDTH as i32;
    let h = EMPRESS_HEIGHT as i32;
    let (cx, cy) = s.center();
    let Some(de) = dust_env else {
        for _ in 0..5 {
            rng.next_float(); // hslToRgb(Main.rand.NextFloat(), ...)
            new_dust_draws(rng, w * 2, h * 2);
            next_vector2_circular(rng, EMPRESS_WIDTH, EMPRESS_HEIGHT);
            rng.next_float(); // velocity *= NextFloat() * 0.8f
            rng.next_float(); // scale 0.9 + NextFloat() * 1.2
            rng.next_float(); // fadeIn 0.4 + NextFloat() * 1.2 * num19
            new_dust_draws(rng, 0, 0); // CloneDust
        }
        return;
    };
    for _ in 0..5 {
        // `float num19 = MathHelper.Lerp(1.3f, 0.7f, Opacity);`
        let num19 = lerp(1.3, 0.7, s.opacity());
        let new_color = hsl_color(rng.next_float());
        let idx = de.dust.new_dust(
            rng,
            de.ctx,
            de.world,
            glam::Vec2::new(s.x - EMPRESS_WIDTH * 0.5, s.y - EMPRESS_HEIGHT * 0.5),
            w * 2,
            h * 2,
            267,
            0.0,
            0.0,
            0,
            new_color,
            1.0,
        );
        let off = next_vector2_circular(rng, EMPRESS_WIDTH, EMPRESS_HEIGHT);
        let vel_mul = rng.next_float() * 0.8;
        let scale = 0.9 + rng.next_float() * 1.2;
        let fade_in = 0.4 + rng.next_float() * 1.2 * num19;
        if let Some(d) = de.dust.slots_mut().get_mut(idx) {
            d.position = glam::Vec2::new(cx + off.0, cy + off.1);
            d.velocity.x *= vel_mul;
            d.velocity.y *= vel_mul;
            d.no_gravity = true;
            d.scale = scale;
            d.fade_in = fade_in;
            d.velocity.y += -2.0;
            d.scale = 0.35;
        }
        if idx != DUST_SENTINEL {
            let child = de.dust.clone_dust(rng, de.ctx, de.world, idx);
            if let Some(d) = de.dust.slots_mut().get_mut(child) {
                d.scale /= 2.0;
                d.fade_in *= 0.85;
                d.color = Color::WHITE;
            }
        }
    }
}

/// `NPC.AI_120_HallowBoss_DashTo` (`NPC.cs:47519-47535`). The first
/// `base.DirectionTo` result is discarded (`:47521`); the aim point is
/// target + (0,-300), pulled 100 px toward the boss when > 200 away;
/// the velocity lerps between the capped-18 aim and `vector / 6f` by
/// the 100..600 length ramp.
fn dash_to(s: &mut EmpressState, target_position: V2) {
    let mut tp = v_add(target_position, (0.0, -300.0));
    let c = s.center();
    if v_dist(c, tp) > 200.0 {
        // `base.DirectionTo` = Normalize(tp - Center), Entity.cs:205-208.
        tp = v_sub(tp, v_scale(normalize(v_sub(tp, c)), 100.0));
    }
    let vector = v_sub(tp, c);
    let len = v_len(vector);
    let lerp_value = get_lerp_value(100.0, 600.0, len, true);
    let num = if len > 18.0 { 18.0 } else { len };
    let vel = v_lerp(
        v_scale(safe_normalize(vector, (0.0, 0.0)), num),
        (vector.0 / 6.0, vector.1 / 6.0),
        lerp_value,
    );
    s.vx = vel.0;
    s.vy = vel.1;
}

/// `NPC.Boss_CanShootExtraAt` (`NPC.cs:47537-47557`), with
/// `alwaysSkipMainTarget = true` (every call site uses the default).
fn boss_can_shoot_extra_at(
    s: &EmpressState,
    p: &EmpressExtraPlayer,
    rotation_index_to_attack: i32,
    rotation_size: i32,
    attack_scan_distance: f32,
) -> bool {
    if p.index == s.target {
        return false; // :46964-46967
    }
    if p.index % rotation_size != rotation_index_to_attack {
        return false; // :46968-46971
    }
    if !p.active || p.dead || !p.interaction {
        return false; // :46972-46976
    }
    if v_dist(s.center(), (p.cx, p.cy)) > attack_scan_distance {
        return false; // :46977-46980
    }
    true
}

/// One fixed step of `AI_120_HallowBoss` (`NPC.cs:46514-47517`) — the PURE
/// draw-only entry (no pool: the dust RNG rides `new_dust_draws`, the
/// documented pool assumption). The live adapter runs
/// [`empress_ai_step_with_dust`]. `players` is the ascending-slot slice for
/// the extra-shot scans. Returns false only via `out.active = false` (the
/// case-13 despawn early-return, `:47479-47486`, which SKIPS the tail
/// writes).
pub fn empress_ai_step(
    s: &mut EmpressState,
    env: &EmpressEnv,
    rng: &mut UnifiedRandom,
    players: &[EmpressExtraPlayer],
) -> EmpressOut {
    empress_ai_step_impl(s, env, rng, players, None)
}

/// A02-0110 — the live-dust entry: identical to [`empress_ai_step`] except
/// the type-267/86..91 `Dust.NewDust`/`NewDustPerfect`/`CloneDust` calls
/// spawn real particles on `dust` (and pay the C# cull/pressure-band draws)
/// in `NPC.cs` order.
#[allow(clippy::too_many_arguments)]
pub fn empress_ai_step_with_dust(
    s: &mut EmpressState,
    env: &EmpressEnv,
    rng: &mut UnifiedRandom,
    players: &[EmpressExtraPlayer],
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) -> EmpressOut {
    let mut de = EmpressDustEnv { dust, ctx, world };
    empress_ai_step_impl(s, env, rng, players, Some(&mut de))
}

fn empress_ai_step_impl(
    s: &mut EmpressState,
    env: &EmpressEnv,
    rng: &mut UnifiedRandom,
    players: &[EmpressExtraPlayer],
    mut dust_env: Option<&mut EmpressDustEnv<'_>>,
) -> EmpressOut {
    let mut out = EmpressOut {
        requests: Vec::new(),
        sounds: Vec::new(),
        net_update: false,
        dont_take_damage: false,
        active: true,
        empress_rage_mode: env.empress_rage_mode,
    };
    // The five hover anchors (`:46516-46520`).
    let anchor_left = (-150.0f32, -250.0f32); // vector
    let anchor_right = (150.0f32, -250.0f32); // vector2
    let anchor_up = (0.0f32, -350.0f32); // vector3 AND vector4
    let anchor_high = (-80.0f32, -500.0f32); // vector5
    let num = 0.5f32; // moveSpeed
    let num2 = 12.0f32; // desired speed
    let num3 = 40.0f32; // the hover dead-band
    let num4 = 6400.0f32; // the despawn distance
    let num5 = 40; // the aurora damage (`:46525`)
    let mut num6 = 50; // lance damage
    let mut num7 = 70; // wall damage
    let mut num8 = 45; // streak damage
    let mut num9 = 45; // rainbow damage
    let mut num10 = 50; // sun-dance damage
    let flag = s.is_in_phase2();
    let mut flag2 = env.difficulty >= 2.0; // Main.expertMode, Main.cs:2899
    let flag3 = flag && flag2;
    let (flag4, rage_mode) = should_empress_be_enraged(s, env);
    out.empress_rage_mode = rage_mode;
    // `:46535-46537` — the full-life enrage latch (bitwise & in C#,
    // both sides always evaluated; no side effects, so && is exact).
    if s.life == s.life_max && flag4 && !s.is_genuinely_enraged() {
        s.ai3 += 2.0;
    }
    let mut flag5 = true; // the tail alpha fade gate
    let mut num11 = 30;
    let mut num12 = 30;
    let mut num13 = 30;
    let mut num14 = 35;
    let mut num15 = 65;
    if flag {
        // `:46545-46557`
        num6 = 60;
        num8 = 50;
        num9 = 50;
        num10 = 60;
        num7 = 65;
        num11 = 35;
        num12 = 35;
        num13 = 35;
        num14 = 40;
        num15 = 30;
    }
    // `:46558-46562` — the difficulty Remaps.
    let d = env.difficulty;
    num6 = attack_damage_for_projectiles(d, num6 as f32, num11 as f32);
    num8 = attack_damage_for_projectiles(d, num8 as f32, num12 as f32);
    num9 = attack_damage_for_projectiles(d, num9 as f32, num13 as f32);
    num10 = attack_damage_for_projectiles(d, num10 as f32, num14 as f32);
    num7 = attack_damage_for_projectiles(d, num7 as f32, num15 as f32);
    if flag4 {
        // `:46563-46571` — the enrage overrides.
        num6 = 9999;
        num8 = 9999;
        num9 = 9999;
        num10 = 9999;
        num7 = 9999;
        flag2 = true;
    }
    let mut num16 = 1.0f32; // the contact-damage multiplier
    let mut flag6 = true; // the dontTakeDamage gate
    let mut num17 = 0; // the phase/expert timer shave
    if flag {
        num17 += 15; // :46577
    }
    if flag2 {
        num17 += 5; // :46581
    }
    let target_center = if env.target_invalid {
        s.center()
    } else {
        (env.target_cx, env.target_cy)
    };
    let target_vel = if env.target_invalid {
        (0.0, 0.0)
    } else {
        (env.target_vx, env.target_vy)
    };
    // `GetTargetData().Center` WITH the invalid fallback: the raw
    // NPCAimedTarget default is (0,0) (`NPCAimedTarget.cs:20-24`,
    // `GetTargetData` `NPC.cs:6932-6943` returns `default` when
    // invalid; 636 is NOT in `UsesNewTargeting`, `NPCID.cs:10434`).
    // Cases 1 (despawn distance + expert side-step), 3 (the volley),
    // 4 (the lance ring centre), 7 (the wall centre), 10 (the snap),
    // 11 (the spiral centre) and 13 (the fade distance) read the zeroed pair.
    let raw_target_center = if env.target_invalid {
        (0.0, 0.0)
    } else {
        (env.target_cx, env.target_cy)
    };
    match s.ai0 as i32 {
        0 => {
            // `:46585-46637` — the materialize.
            if s.ai1 == 0.0 {
                s.vx = 0.0;
                s.vy = 5.0;
                // :46591 — the 874 Death Aurora, still, no damage.
                let c = s.center();
                out.requests.push(EmpressRequest::Projectile {
                    kind: 874,
                    x: c.0,
                    y: c.1 - 80.0,
                    vx: 0.0,
                    vy: 0.0,
                    damage: 0,
                    ai0: 0.0,
                    ai1: 0.0,
                });
            }
            // A02-0109 — `:46594-46597`: `if (this.ai[1] == 10f)
            // SoundEngine.PlaySound(SoundID.Item161, Center);`
            if s.ai1 == 10.0 {
                push_sound(&mut out, s, 161);
            }
            s.vx *= 0.95;
            s.vy *= 0.95;
            if s.ai1 > 10.0 && s.ai1 < 150.0 {
                // `:46601-46619` — the 2-dust trail: per dust, NewDust
                // (6 draws, w/h = 100), Circular (2), velocity (1),
                // fadeIn (1), CloneDust → NewDust (6) = 16.
                materialize_dust_trail(s, rng, dust_env.as_deref_mut());
            }
            s.ai1 += 1.0;
            flag5 = false;
            flag6 = false;
            s.set_opacity((s.ai1 / 180.0).clamp(0.0, 1.0)); // :46625
            if s.ai1 >= 180.0 {
                // `:46626-46636` — the second enrage-latch site.
                if flag4 && !s.is_genuinely_enraged() {
                    s.ai3 += 2.0;
                }
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
                out.requests.push(EmpressRequest::TargetClosest);
            }
        }
        1 => {
            // `:46638-46827` — the dash + pattern pick.
            let mut num33 = if flag { 20.0f32 } else { 45.0f32 };
            if env.get_good_world {
                num33 /= 2.0; // :46641-46644
            }
            let mut bail = false;
            if s.ai1 <= 10.0 {
                if s.ai1 == 0.0 {
                    out.requests.push(EmpressRequest::TargetClosest); // :46649
                }
                if env.target_invalid {
                    // `:46651-46660` — the despawn hand-off.
                    s.ai0 = 13.0;
                    s.ai1 = 0.0;
                    s.ai2 += 1.0;
                    s.vx /= 4.0;
                    s.vy /= 4.0;
                    out.net_update = true;
                    bail = true;
                } else {
                    dash_to(s, (env.target_cx, env.target_cy)); // :46662
                    out.net_update = true;
                }
            }
            if !bail {
                let speed = v_len((s.vx, s.vy));
                if speed > 16.0 && s.ai1 > 10.0 {
                    s.vx /= 2.0; // :46665-46668
                    s.vy /= 2.0;
                }
                s.vx *= 0.92; // :46669
                s.vy *= 0.92;
                s.ai1 += 1.0;
                if s.ai1 >= num33 {
                    // `:46675-46825` — the pattern table.
                    let num34 = s.ai2 as i32;
                    let mut num35 = 2;
                    if !flag {
                        // `:46678-46734` — the classic 10-slot cycle.
                        num35 = match num34 % 10 {
                            0 => 2,
                            1 => 8,
                            2 => 6,
                            3 => 8,
                            4 => 5,
                            5 => 2,
                            6 => 8,
                            7 => 4,
                            8 => 8,
                            _ => 5, // 9
                        };
                        if (s.life as f32) / (s.life_max as f32) <= 0.5 {
                            num35 = 10; // :46730-46733
                        }
                    } else if flag2 {
                        // `:46735-46795` — the expert 10-slot cycle
                        // (num50 = 3 inserted between slots 2 and 4).
                        num35 = match num34 % 10 {
                            0 => 7,
                            1 => 2,
                            2 => 8,
                            3 => 11,
                            4 => 5,
                            5 => 2,
                            6 => 6,
                            7 => 4,
                            8 => 8,
                            _ => 12, // 9
                        };
                    } else {
                        // The phase-2 classic 9-slot cycle (num50 = -1
                        // never matches; the duplicate slot-5 test
                        // `:46775-46778` is idempotent).
                        num35 = match num34 % 9 {
                            0 => 7,
                            1 => 2,
                            2 => 8,
                            3 => 5,
                            4 => 2,
                            5 => 6,
                            6 => 4,
                            7 => 8,
                            _ => 12, // 8
                        };
                    }
                    out.requests.push(EmpressRequest::TargetClosest); // :46796
                    // `:46798-46809` — the enraged despawn windows.
                    let mut flag11 = false;
                    if s.is_genuinely_enraged() {
                        if !env.day_time {
                            flag11 = true;
                        }
                        if env.day_time && env.time >= 53400.0 {
                            flag11 = true;
                        }
                    }
                    if env.target_invalid || v_dist(s.center(), raw_target_center) > num4 || flag11
                    {
                        num35 = 13; // :46810-46813
                    }
                    if num35 == 8 && env.target_cx > s.center().0 {
                        num35 = 9; // :46814-46817 — dash from the left
                    }
                    if flag2 && num35 != 5 && num35 != 12 {
                        // `:46818-46821` — the expert side-step: the
                        // away-direction rotated ±π/2 by the target's
                        // side, 20 speed. `DirectionFrom` reads the RAW
                        // target centre (`:46820`).
                        let away =
                            safe_normalize(v_sub(s.center(), raw_target_center), (0.0, 0.0));
                        // `:46820` — the angle is FLOAT arithmetic
                        // (`(float)Math.PI / 2f * (float)ToDirectionInt`)
                        // widened to double for RotatedBy.
                        let side = to_direction_int(env.target_cx > s.center().0) as f32;
                        let vel = v_scale(rotated_by(away, (PI / 2.0 * side) as f64), 20.0);
                        s.vx = vel.0;
                        s.vy = vel.1;
                    }
                    s.ai0 = num35 as f32;
                    s.ai1 = 0.0;
                    s.ai2 += 1.0;
                    out.net_update = true;
                }
            }
        }
        2 => {
            // `:46828-46883` — the prismatic bolts.
            // A02-0109 — `:46830-46833`: Item164 at tick 0.
            if s.ai1 == 0.0 {
                push_sound(&mut out, s, 164);
            }
            let num88 = 90.0 - num17 as f32;
            let muzzle = (-55.0f32, -30.0f32); // vector35
            let aim = v_add(target_center, anchor_left);
            if v_dist(s.center(), aim) > num3 {
                let desired = v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2);
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num);
            }
            if s.ai1 < 60.0 {
                // `:46844` — DoMagicEffect(Center + vector35, 1, ...)
                let c = s.center();
                do_magic_effect(
                    s,
                    (c.0 + muzzle.0, c.1 + muzzle.1),
                    1,
                    get_lerp_value(0.0, 60.0, s.ai1, true),
                    rng,
                    dust_env.as_deref_mut(),
                );
            }
            let num89 = if flag2 { 2 } else { 3 };
            if (s.ai1 as i32) % num89 == 0 && s.ai1 < 60.0 {
                let ai3_arg = s.ai1 / 60.0;
                // `:46854` — NextFloatDirection ALWAYS drawn; the
                // phase-2 expert variant draws NextFloat TOO (`:46857`
                // overwrites, both draws consumed). The angle factors
                // are FLOAT arithmetic widened to double (RotatedBy).
                let dir = rng.next_float_direction();
                let mut vel = rotated_by((0.0, -6.0), (PI / 2.0 * dir) as f64);
                if flag3 {
                    let full = rng.next_float();
                    vel = rotated_by((0.0, -10.0), (PI * 2.0 * full) as f64);
                }
                let c = s.center();
                out.requests.push(EmpressRequest::Projectile {
                    kind: 873,
                    x: c.0 + muzzle.0,
                    y: c.1 + muzzle.1,
                    vx: vel.0,
                    vy: vel.1,
                    damage: num8,
                    ai0: s.target as f32,
                    ai1: ai3_arg,
                });
                // `:46863-46873` — the extra-target volley.
                let num90 = (s.ai1 / num89 as f32) as i32;
                for p in players {
                    if boss_can_shoot_extra_at(s, p, num90 % 3, 3, 2400.0) {
                        out.requests.push(EmpressRequest::Projectile {
                            kind: 873,
                            x: c.0 + muzzle.0,
                            y: c.1 + muzzle.1,
                            vx: vel.0,
                            vy: vel.1,
                            damage: num8,
                            ai0: p.index as f32,
                            ai1: ai3_arg,
                        });
                    }
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= 60.0 + num88 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        3 => {
            // `:46884-46905` — the death-aurora state. The `% 180`
            // volley at tick 0 (`:46893-46897`) reads the RAW target
            // centre (no invalid fallback) and has NO netMode gate.
            s.ai1 += 1.0; // the increment comes FIRST here
            let aim = v_add(target_center, anchor_right);
            if v_dist(s.center(), aim) > num3 {
                let desired = v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2);
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num);
            }
            if (s.ai1 as i32) % 180 == 0 {
                out.requests.push(EmpressRequest::Projectile {
                    kind: 874,
                    x: env.target_cx,
                    y: env.target_cy - 100.0,
                    vx: 0.0,
                    vy: 0.0,
                    damage: num5,
                    ai0: 0.0,
                    ai1: 0.0,
                });
            }
            if s.ai1 >= 120.0 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        4 => {
            // `:46906-47014` — the ethereal lances.
            let num79 = 20 - num17;
            // A02-0109 — `:46910-46913`: Item162 at tick 0.
            if s.ai1 == 0.0 {
                push_sound(&mut out, s, 162);
            }
            if s.ai1 >= 6.0 && s.ai1 < 54.0 {
                // `:46914-46918` — the two wing effects, 2 then 4.
                let p = get_lerp_value(0.0, 100.0, s.ai1, true);
                let c = s.center();
                do_magic_effect(
                    s,
                    (c.0 - 55.0, c.1 - 20.0),
                    2,
                    p,
                    rng,
                    dust_env.as_deref_mut(),
                );
                do_magic_effect(
                    s,
                    (c.0 + 55.0, c.1 - 20.0),
                    4,
                    p,
                    rng,
                    dust_env.as_deref_mut(),
                );
            }
            let aim = v_add(target_center, anchor_up);
            if v_dist(s.center(), aim) > num3 {
                let desired = v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2);
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num);
            }
            let num80: i32 = if flag2 { 5 } else { 4 };
            if (s.ai1 as i32) % 4 == 0 && s.ai1 < 100.0 {
                // `:46930-47006` — one lance per 4 ticks (num83 = 1).
                let num83 = (s.ai1 as i32) / 4;
                // `:46937` — the ring angle in FLOAT arithmetic.
                let angle = PI / (num80 * 2) as f32 + num83 as f32 * (PI / num80 as f32) + 0.0;
                let mut ring_dir = rotated_by((1.0, 0.0), angle as f64);
                if !flag2 {
                    // `:46938-46941` — the classic outward push.
                    ring_dir.0 += if ring_dir.0 > 0.0 { 0.5 } else { -0.5 };
                }
                ring_dir = normalize(ring_dir); // :46942
                let num84 = if flag2 { 450.0f32 } else { 300.0f32 };
                // `:46948` — the RAW target centre (no invalid fallback).
                let mut center3 = raw_target_center;
                if v_dist(s.center(), center3) <= 2400.0 {
                    // `:46953-46956` — flip against the player's motion.
                    if v_dot(safe_normalize(target_vel, (0.0, 1.0)), ring_dir) > 0.0 {
                        ring_dir = v_scale(ring_dir, -1.0);
                    }
                    let num85 = 90.0f32;
                    let lead = v_add(center3, v_scale(target_vel, num85)); // vector30
                    // vector31 = center4 + vector29*num86 - vel*30 (`:46959`).
                    let mut spawn = v_sub(
                        v_add(center3, v_scale(ring_dir, num84)),
                        v_scale(target_vel, 30.0),
                    );
                    if v_dist(spawn, center3) < num84 {
                        // `:46960-46968` — snap back onto the ring.
                        let mut back = v_sub(center3, spawn);
                        if back == (0.0, 0.0) {
                            back = ring_dir;
                        }
                        spawn = v_sub(center3, v_scale(normalize(back), num84));
                    }
                    let v3 = v_sub(lead, spawn);
                    out.requests.push(EmpressRequest::Projectile {
                        kind: 919,
                        x: spawn.0,
                        y: spawn.1,
                        vx: 0.0,
                        vy: 0.0,
                        damage: num6,
                        ai0: to_rotation(v3),
                        ai1: s.ai1 / 100.0,
                    });
                    // `:46978-47004` — the extra-target lances. NOTE:
                    // the flipped `ring_dir` CARRIES between players
                    // (each flip mutates the shared local, `:46987-46989`).
                    let num86 = (s.ai1 / 4.0) as i32;
                    for p in players {
                        if !boss_can_shoot_extra_at(s, p, num86 % 3, 3, 2400.0) {
                            continue;
                        }
                        center3 = (p.cx, p.cy);
                        let pvel = (p.vx, p.vy);
                        if v_dot(safe_normalize(pvel, (0.0, 1.0)), ring_dir) > 0.0 {
                            ring_dir = v_scale(ring_dir, -1.0);
                        }
                        let lead = v_add(center3, v_scale(pvel, num85));
                        let mut spawn = v_sub(
                            v_add(center3, v_scale(ring_dir, num84)),
                            v_scale(pvel, 30.0),
                        );
                        if v_dist(spawn, center3) < num84 {
                            let mut back = v_sub(center3, spawn);
                            if back == (0.0, 0.0) {
                                back = ring_dir;
                            }
                            spawn = v_sub(center3, v_scale(normalize(back), num84));
                        }
                        out.requests.push(EmpressRequest::Projectile {
                            kind: 919,
                            x: spawn.0,
                            y: spawn.1,
                            vx: 0.0,
                            vy: 0.0,
                            damage: num6,
                            ai0: to_rotation(v_sub(lead, spawn)),
                            ai1: s.ai1 / 100.0,
                        });
                    }
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= 100.0 + num79 as f32 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        5 => {
            // `:47016-47056` — the lasting rainbows.
            // A02-0109 — `:47018-47021`: Item163 at tick 0.
            if s.ai1 == 0.0 {
                push_sound(&mut out, s, 163);
            }
            let num61 = 30.0 - num17 as f32;
            let wing = (55.0f32, -30.0f32); // vector18
            let muzzle = v_add(s.center(), wing); // vector19, BEFORE the fly
            if s.ai1 < 42.0 {
                // `:47028` — DoMagicEffect(Center + vector18, 3, ...)
                let c = s.center();
                do_magic_effect(
                    s,
                    (c.0 + wing.0, c.1 + wing.1),
                    3,
                    get_lerp_value(0.0, 42.0, s.ai1, true),
                    rng,
                    dust_env.as_deref_mut(),
                );
            }
            let aim = v_add(target_center, anchor_up);
            if v_dist(s.center(), aim) > num3 {
                let desired = v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2);
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num);
            }
            if (s.ai1 as i32) % 42 == 0 && s.ai1 < 42.0 {
                // `:47036-47047` — tick 0 only: the 13-bolt ring.
                // `:47037` — num62 is FLOAT: `(float)Math.PI * 2f *
                // NextFloat()`.
                let num62 = PI * 2.0 * rng.next_float();
                // The f32 accumulation `num63 += 1f/13f` runs 13 times
                // (the 13th add lands exactly on 1.0 — hand-traced).
                let step = 1.0f32 / 13.0f32;
                let mut num63 = 0.0f32;
                while num63 < 1.0 {
                    let num64 = num63;
                    // `:47041` — FLOAT angle arithmetic.
                    let angle = PI / 2.0 + PI * 2.0 * num64 + num62;
                    let dir = rotated_by((0.0, 1.0), angle as f64); // vector22
                    let pos = v_add(
                        muzzle,
                        v_scale(rotated_by(dir, -1.5707963705062866), 30.0),
                    );
                    let vel = v_scale(dir, 8.0);
                    out.requests.push(EmpressRequest::Projectile {
                        kind: 872,
                        x: pos.0,
                        y: pos.1,
                        vx: vel.0,
                        vy: vel.1,
                        damage: num9,
                        ai0: 0.0,
                        ai1: num64,
                    });
                    num63 += step;
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= 42.0 + num61 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        6 => {
            // `:47058-47096` — the sun dance.
            let num25 = 120 - num17;
            let muzzle = v_add(s.center(), (0.0, -100.0)); // vector9
            let aim = v_add(target_center, anchor_high);
            if v_dist(s.center(), aim) > num3 {
                // `:47067` — the 0.3-speed / 0.7-accel variant. The C#
                // multiplies LEFT-associated (`(vec * num2) * 0.3f`), which
                // rounds differently from folding `num2 * 0.3` first.
                let desired = v_scale(
                    v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2),
                    0.3,
                );
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num * 0.7);
            }
            if (s.ai1 as i32) % 60 == 0 && s.ai1 < 180.0 {
                // `:47069-47087` — volleys at ticks 0/60/120.
                let num26 = (s.ai1 as i32) / 60;
                // `:47072` — ToInt (0/1), NOT ToDirectionInt.
                let num27 = if env.target_cx > s.center().0 { 1 } else { 0 };
                let num28 = if flag2 { 8.0f32 } else { 6.0f32 };
                let num29 = 1.0 / num28;
                let mut num30 = 0.0f32;
                while num30 < 1.0 {
                    // `:47081` — FLOAT angle arithmetic, the % 1 wrap.
                    let ai = PI
                        * 2.0
                        * ((num30 + num29 * 0.5 + num26 as f32 * num29 * 0.5) % 1.0
                            + num27 as f32);
                    out.requests.push(EmpressRequest::Projectile {
                        kind: 923,
                        x: muzzle.0,
                        y: muzzle.1,
                        vx: 0.0,
                        vy: 0.0,
                        damage: num10,
                        ai0: ai,
                        // A02-0039 — stable host uid + 1 (who_am_i is the uid).
                        ai1: s.who_am_i as f32 + 1.0,
                    });
                    num30 += num29;
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= 180.0 + num25 as f32 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        7 => {
            // `:47098-47197` — the lance walls.
            let mut num68 = 20.0f32;
            let mut num69 = 60.0f32;
            let mut num70 = num69 * 4.0;
            if flag2 {
                num68 = 40.0;
                num69 = 40.0;
                num70 = num69 * 6.0;
            }
            num68 -= num17 as f32;
            let aim = v_add(target_center, anchor_up);
            if v_dist(s.center(), aim) > num3 {
                // `:47114` — also LEFT-associated (`(vec * num2) * 0.4f`).
                let desired = v_scale(
                    v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2),
                    0.4,
                );
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num);
            }
            if (s.ai1 as i32) as f32 % num69 == 0.0 && s.ai1 < num70 {
                // A02-0109 — `:47118`: SoundID.Item162 at every wall
                // volley, BEFORE the discarded NextFloat (`:47119`) that
                // STILL advances the stream.
                push_sound(&mut out, s, 162);
                rng.next_float(); // :47119
                let num71 = (s.ai1 as i32) / (num69 as i32);
                let mut num72 = 13.0f32;
                let mut num73 = 150.0f32;
                let mut num74 = num72 * num73; // 1950, BEFORE the expert halving
                let mut center2 = (env.target_cx, env.target_cy);
                if v_dist(s.center(), center2) <= 3200.0 {
                    let num75 = 0.4f32;
                    let num76 = 1.4f32;
                    let mut num77 = 1.0f32;
                    if flag2 {
                        num72 += 5.0; // :47134
                        num73 += 50.0; // :47135
                        num77 *= 1.0; // :47136 (no-op in the C#)
                        num74 *= 0.5; // :47137 — 975 expert
                    }
                    let span; // vector26
                    let dir; // vector27
                    match num71 {
                        0 => {
                            // `:47141-47145`
                            center2 = v_add(center2, v_scale(((0.0 - num74) / 2.0, 0.0), num77));
                            span = (0.0, num74);
                            dir = (1.0, 0.0);
                        }
                        1 => {
                            // `:47146-47150`
                            center2 =
                                v_add(center2, v_scale((num74 / 2.0, num73 / 2.0), num77));
                            span = (0.0, num74);
                            dir = (-1.0, 0.0);
                        }
                        2 => {
                            // `:47151-47155`
                            center2 = v_add(
                                center2,
                                v_scale((0.0 - num74, 0.0 - num74), num75 * num77),
                            );
                            span = (num74 * num76, 0.0);
                            dir = (1.0, 1.0);
                        }
                        3 => {
                            // `:47156-47160`
                            center2 = v_add(
                                center2,
                                v_scale(
                                    (num74 * num75 + num73 / 2.0, (0.0 - num74) * num75),
                                    num77,
                                ),
                            );
                            span = ((0.0 - num74) * num76, 0.0);
                            dir = (-1.0, 1.0);
                        }
                        4 => {
                            // `:47161-47165`
                            center2 = v_add(
                                center2,
                                v_scale((0.0 - num74, num74), num75 * num77),
                            );
                            span = (num74 * num76, 0.0);
                            dir = normalize(v_sub((env.target_cx, env.target_cy), center2));
                        }
                        _ => {
                            // `:47166-47170` (case 5)
                            center2 = v_add(
                                center2,
                                v_scale(
                                    (num74 * num75 + num73 / 2.0, num74 * num75),
                                    num77,
                                ),
                            );
                            span = ((0.0 - num74) * num76, 0.0);
                            dir = normalize(v_sub((env.target_cx, env.target_cy), center2));
                        }
                    }
                    // `:47172-47187` — INCLUSIVE `<= 1f`: classic runs
                    // 14 lances (the 13th add of 1f/13f hits exactly
                    // 1.0), expert 18 (1f/18f never lands on 1.0).
                    let step = 1.0f32 / num72;
                    let mut num78 = 0.0f32;
                    while num78 <= 1.0 {
                        let origin = v_add(center2, v_scale(span, num78 - 0.5));
                        let mut v2 = dir;
                        if flag2 {
                            // `:47176-47181` — the expert lead-aim. The
                            // lead is LEFT-associated f32: `(Velocity *
                            // 20f) * num80` (`:47178`). `origin.DirectionTo`
                            // is `Vector2.Normalize`, which is UNGUARDED
                            // (zero → NaN), so an exact overlap makes the
                            // lerp NaN and the closing
                            // `SafeNormalize(Vector2.UnitY)` resolves to
                            // `(0,1)` — not the raw wall direction.
                            let lead = v_scale(v_scale(target_vel, 20.0), num78);
                            let delta = v_sub(v_add((env.target_cx, env.target_cy), lead), origin);
                            let delta_len = v_len(delta);
                            let to_target = (delta.0 / delta_len, delta.1 / delta_len);
                            v2 = safe_normalize(v_lerp(dir, to_target, 0.75), (0.0, 1.0));
                        }
                        out.requests.push(EmpressRequest::Projectile {
                            kind: 919,
                            x: origin.0,
                            y: origin.1,
                            vx: 0.0,
                            vy: 0.0,
                            damage: num7,
                            ai0: to_rotation(v2),
                            ai1: num78,
                        });
                        num78 += step;
                    }
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= num70 + num68 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        8 | 9 => {
            // `:47199-47242` — the side dash.
            let num31 = 20 - num17;
            // `:47205` — invulnerable ONLY in 6..=40.
            flag6 = !(s.ai1 >= 6.0) || !(s.ai1 <= 40.0);
            let num32 = if s.ai0 != 8.0 { 1 } else { -1 };
            // `:47207` — effect 5 runs EVERY tick (progress 0 → no dust).
            do_magic_effect(
                s,
                s.center(),
                5,
                get_lerp_value(40.0, 90.0, s.ai1, true),
                rng,
                dust_env.as_deref_mut(),
            );
            if s.ai1 <= 40.0 {
                // A02-0109 — `:47210-47213`: Item160 at tick 20.
                if s.ai1 == 20.0 {
                    push_sound(&mut out, s, 160);
                }
                let aim = v_add(target_center, (num32 as f32 * -550.0, 0.0));
                let desired =
                    v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2);
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num * 2.0);
                if s.ai1 == 40.0 {
                    s.vx *= 0.3; // :47217-47220
                    s.vy *= 0.3;
                }
            } else if s.ai1 <= 90.0 {
                // `:47221-47229` — the 50-speed dash, the ×1.5 damage.
                let vel = v_lerp((s.vx, s.vy), (num32 as f32 * 50.0, 0.0), 0.05);
                s.vx = vel.0;
                s.vy = vel.1;
                if s.ai1 == 90.0 {
                    s.vx *= 0.7;
                    s.vy *= 0.7;
                }
                num16 *= 1.5;
            } else {
                s.vx *= 0.92; // :47230-47233
                s.vy *= 0.92;
            }
            s.ai1 += 1.0;
            if s.ai1 >= 90.0 + num31 as f32 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        10 => {
            // `:47244-47275` — the phase transform.
            let num92 = 20 - num17;
            // A02-0109 — `:47247-47250`: Item161 at tick 0.
            if s.ai1 == 0.0 {
                push_sound(&mut out, s, 161);
            }
            flag6 = !(s.ai1 >= 30.0) || !(s.ai1 <= 170.0);
            s.vx *= 0.95;
            s.vy *= 0.95;
            if s.ai1 == 90.0 {
                // `:47253-47265` — the latch flip + the teleport.
                if s.ai3 == 0.0 {
                    s.ai3 = 1.0;
                }
                if s.ai3 == 2.0 {
                    s.ai3 = 3.0;
                }
                // `base.Center = GetTargetData().Center + (0,-250)` —
                // a default (invalid) target yields (0,0), matching the
                // zeroed `raw_target_center`.
                let c = (raw_target_center.0, raw_target_center.1 - 250.0);
                s.x = c.0 - EMPRESS_WIDTH / 2.0;
                s.y = c.1 - EMPRESS_HEIGHT / 2.0;
                out.net_update = true;
            }
            s.ai1 += 1.0;
            if s.ai1 >= 180.0 + num92 as f32 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                s.ai2 = 0.0; // :47271 — the pattern counter reset
                out.net_update = true;
            }
        }
        11 => {
            // `:47276-47365` — the expert-phase-2 spiral bolts.
            // A02-0109 — `:47278-47281`: Item162 at tick 0.
            if s.ai1 == 0.0 {
                push_sound(&mut out, s, 162);
            }
            let num57 = 20 - num17;
            if s.ai1 >= 6.0 && s.ai1 < 54.0 {
                let p = get_lerp_value(0.0, 100.0, s.ai1, true);
                let c = s.center();
                do_magic_effect(
                    s,
                    (c.0 - 55.0, c.1 - 20.0),
                    2,
                    p,
                    rng,
                    dust_env.as_deref_mut(),
                );
                do_magic_effect(
                    s,
                    (c.0 + 55.0, c.1 - 20.0),
                    4,
                    p,
                    rng,
                    dust_env.as_deref_mut(),
                );
            }
            let aim = v_add(target_center, anchor_up);
            if v_dist(s.center(), aim) > num3 {
                let desired = v_scale(safe_normalize(v_sub(aim, s.center()), (0.0, 0.0)), num2);
                simple_fly_movement(&mut s.vx, &mut s.vy, desired.0, desired.1, num);
            }
            if (s.ai1 as i32) % 3 == 0 && s.ai1 < 100.0 {
                // `:47295-47357` — the lance behind the player.
                let mut back = safe_normalize(v_scale(target_vel, -1.0), (0.0, -1.0));
                let num59 = 100.0f32;
                let mut center = (env.target_cx, env.target_cy);
                if v_dist(s.center(), center) <= 2400.0 {
                    let lead = v_add(center, v_scale(target_vel, 90.0));
                    let mut spawn = v_add(center, v_scale(back, num59));
                    if v_dist(spawn, center) < num59 {
                        let mut fix = v_sub(center, spawn);
                        if fix == (0.0, 0.0) {
                            fix = back;
                        }
                        spawn = v_sub(center, v_scale(normalize(fix), num59));
                    }
                    out.requests.push(EmpressRequest::Projectile {
                        kind: 919,
                        x: spawn.0,
                        y: spawn.1,
                        vx: 0.0,
                        vy: 0.0,
                        damage: num6,
                        ai0: to_rotation(v_sub(lead, spawn)),
                        ai1: s.ai1 / 100.0,
                    });
                    let num60 = (s.ai1 / 3.0) as i32;
                    for p in players {
                        if !boss_can_shoot_extra_at(s, p, num60 % 3, 3, 2400.0) {
                            continue;
                        }
                        let pvel = (p.vx, p.vy);
                        back = safe_normalize(v_scale(pvel, -1.0), (0.0, -1.0));
                        center = (p.cx, p.cy);
                        let lead = v_add(center, v_scale(pvel, 90.0));
                        let mut spawn = v_add(center, v_scale(back, num59));
                        if v_dist(spawn, center) < num59 {
                            let mut fix = v_sub(center, spawn);
                            if fix == (0.0, 0.0) {
                                fix = back;
                            }
                            spawn = v_sub(center, v_scale(normalize(fix), num59));
                        }
                        out.requests.push(EmpressRequest::Projectile {
                            kind: 919,
                            x: spawn.0,
                            y: spawn.1,
                            vx: 0.0,
                            vy: 0.0,
                            damage: num6,
                            ai0: to_rotation(v_sub(lead, spawn)),
                            ai1: s.ai1 / 100.0,
                        });
                    }
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= 100.0 + num57 as f32 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        12 => {
            // `:47367-47415` — the rotating streaks.
            let num21 = 90.0 - num17 as f32;
            let wing = (-55.0f32, -30.0f32); // vector6
            if s.ai1 == 0.0 {
                // A02-0109 — `:47371-47375`: Item165, then the rise.
                push_sound(&mut out, s, 165);
                s.vx = 0.0;
                s.vy = -12.0;
            }
            s.vx *= 0.95;
            s.vy *= 0.95;
            let flag10 = s.ai1 < 60.0 && s.ai1 >= 10.0;
            if flag10 {
                // `:47380` — DoMagicEffect(Center + vector6, 1, ...)
                let c = s.center();
                do_magic_effect(
                    s,
                    (c.0 + wing.0, c.1 + wing.1),
                    1,
                    get_lerp_value(0.0, 60.0, s.ai1, true),
                    rng,
                    dust_env.as_deref_mut(),
                );
            }
            let num22 = if flag2 { 4 } else { 6 };
            let num23 = (s.ai1 - 10.0) / 50.0;
            // `:47388` — bitwise & in C#: both sides always evaluated,
            // no side effects, so && is exact.
            if (s.ai1 as i32) % num22 == 0 && flag10 {
                // `:47390` — the discarded `_ = this.ai[1] / 60f` (no
                // RNG, no effect — noted for the audit).
                // `:47391` — the angle rides the 50-tick ramp, FLOAT
                // arithmetic widened to double.
                let vel = rotated_by((0.0, -20.0), (PI * 2.0 * num23) as f64);
                let c = s.center();
                out.requests.push(EmpressRequest::Projectile {
                    kind: 873,
                    x: c.0 + wing.0,
                    y: c.1 + wing.1,
                    vx: vel.0,
                    vy: vel.1,
                    damage: num8,
                    ai0: s.target as f32,
                    ai1: num23,
                });
                // `:47398` — the C# uses `ai[1] % num22` here (always 0
                // inside this branch), NOT the tick/num22 quotient.
                let num24 = (s.ai1 % num22 as f32) as i32;
                for p in players {
                    if boss_can_shoot_extra_at(s, p, num24 % 3, 3, 2400.0) {
                        out.requests.push(EmpressRequest::Projectile {
                            kind: 873,
                            x: c.0 + wing.0,
                            y: c.1 + wing.1,
                            vx: vel.0,
                            vy: vel.1,
                            damage: num8,
                            ai0: p.index as f32,
                            ai1: num23,
                        });
                    }
                }
            }
            s.ai1 += 1.0;
            if s.ai1 >= 60.0 + num21 {
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        13 => {
            // `:47417-47491` — the despawn fade.
            if s.ai1 == 0.0 {
                // A02-0109 — `:47420-47424`: Item165, then the rise.
                push_sound(&mut out, s, 165);
                s.vx = 0.0;
                s.vy = -7.0;
            }
            s.vx *= 0.95;
            s.vy *= 0.95;
            out.requests.push(EmpressRequest::TargetClosest); // :47426
            flag5 = false;
            // `:47429-47450` — the fade direction.
            let mut flag7 = false;
            if s.is_genuinely_enraged() {
                if !env.day_time {
                    flag7 = true;
                }
                if env.day_time && env.time >= 53400.0 {
                    flag7 = true;
                }
            }
            if !flag7 {
                // `:47448` — the RAW target centre (no invalid fallback).
                flag7 |= env.target_invalid || v_dist(s.center(), raw_target_center) > num4;
            }
            s.alpha = (s.alpha + to_direction_int(flag7) * 5).clamp(0, 255); // :47451
            let flag9 = s.alpha == 0 || s.alpha == 255;
            // A02-0110 — `:47453-47473` — the 5-dust trail: colour (1),
            // NewDust (6, w/h = 200), Circular (2), velocity (1), scale (1),
            // fadeIn (1), CloneDust (6) = 18 per dust.
            despawn_dust_trail(s, rng, dust_env.as_deref_mut());
            s.ai1 += 1.0;
            if s.ai1 >= 20.0 && flag9 {
                if s.alpha == 255 {
                    // `:47479-47486` — despawn: the tail is SKIPPED.
                    out.active = false;
                    return out;
                }
                s.ai0 = 1.0;
                s.ai1 = 0.0;
                out.net_update = true;
            }
        }
        _ => {} // no default arm in the C# switch
    }
    // `:47494-47516` — the tail writes.
    out.dont_take_damage = !flag6;
    s.damage = (s.def_damage as f32 * num16) as i32;
    if flag4 {
        s.damage = 9999;
    }
    s.defense = if flag {
        (s.def_defense as f32 * 1.2) as i32
    } else {
        s.def_defense
    };
    s.local_ai0 += 1.0; // `++this.localAI[0]` (`:47508`)
    if s.local_ai0 >= 44.0 {
        s.local_ai0 = 0.0;
    }
    if flag5 {
        s.alpha = (s.alpha - 5).clamp(0, 255);
    }
    // :47516 — Lighting.AddLight(Center, One * Opacity) (skipped).
    out
}

/// The kind gate for the wiring seam — 636 ONLY (`NPCID.cs:12343`).
pub fn empress_seam_applies(kind: i32) -> bool {
    kind == 636
}

#[cfg(test)]
mod tests {
    //! Witness tests — compiled by `main.rs`'s `mod npc_ai_empress`.
    //! Each pins one cited block of `AI_120_HallowBoss`; the RNG
    //! witnesses replay the stream draw-for-draw against a clone
    //! (the style-52 pattern).
    use super::*;

    /// Night, classic, valid target at (400, 0), boss centred at the
    /// origin (position (-50,-50)). The enrage tests override fields.
    fn env_night() -> EmpressEnv {
        EmpressEnv {
            target_cx: 400.0,
            target_cy: 0.0,
            ..Default::default()
        }
    }

    fn state_at_center(cx: f32, cy: f32) -> EmpressState {
        EmpressState {
            x: cx - EMPRESS_WIDTH / 2.0,
            y: cy - EMPRESS_HEIGHT / 2.0,
            ..Default::default()
        }
    }

    fn proj(out: &EmpressOut, kind: i32) -> Vec<EmpressRequest> {
        out.requests
            .iter()
            .copied()
            .filter(|r| matches!(r, EmpressRequest::Projectile { kind: k, .. } if *k == kind))
            .collect()
    }

    #[test]
    fn the_set_defaults_row_matches_the_csharp() {
        // `NPC.cs:17232-17250` + `ID/NPCID.cs:12343` (1.4.6.2 re-base,
        // a04-s019-1).
        assert_eq!(EMPRESS_WIDTH, 100.0);
        assert_eq!(EMPRESS_HEIGHT, 100.0);
        assert_eq!(EMPRESS_DEF_DAMAGE, 80);
        assert_eq!(EMPRESS_DEF_DEFENSE, 50);
        assert_eq!(EMPRESS_LIFE_MAX, 70000);
        let s = EmpressState::default();
        assert_eq!(s.alpha, 255); // Opacity = 0f (`:17247`)
        assert_eq!(s.opacity(), 0.0);
        assert_eq!(s.damage, 80);
        assert_eq!(s.defense, 50);
        assert!(empress_seam_applies(636));
        assert!(!empress_seam_applies(370));
        assert!(!empress_seam_applies(637));
    }

    #[test]
    fn the_phase_latch_predicates() {
        // `:46375-46391`.
        for (ai3, p2, enr) in [
            (0.0f32, false, false),
            (1.0, true, false),
            (2.0, false, true),
            (3.0, true, true),
        ] {
            let s = EmpressState { ai3, ..Default::default() };
            assert_eq!(s.is_in_phase2(), p2, "ai3 {ai3}");
            assert_eq!(s.is_genuinely_enraged(), enr, "ai3 {ai3}");
        }
    }

    #[test]
    fn the_enrage_gate_non_remix_rides_daytime_and_leaves_the_latch() {
        // `:46486-46512` — the non-remix arm returns Main.dayTime and
        // never touches empressRageMode.
        let s = state_at_center(0.0, 0.0);
        let mut env = env_night();
        assert_eq!(should_empress_be_enraged(&s, &env), (false, false));
        env.day_time = true;
        assert_eq!(should_empress_be_enraged(&s, &env), (true, false));
        env.empress_rage_mode = true; // sticky, but non-remix ignores it
        assert_eq!(should_empress_be_enraged(&s, &env), (true, true));
    }

    #[test]
    fn the_enrage_gate_remix_is_sticky_and_surface_double_compared() {
        // `:46488-46509` - the latch sticks; the reset writes false;
        // the compare is `(double)Center.Y < worldSurface * 16.0`.
        let s = state_at_center(0.0, 1000.0);
        let mut env = EmpressEnv {
            remix_world: true,
            world_surface: 100.0, // ×16 = 1600
            // The first 636 slot's centre (single-Empress: this boss).
            remix_scan_center: Some((0.0, 1000.0)),
            ..env_night()
        };
        assert_eq!(should_empress_be_enraged(&s, &env), (true, true)); // 1000 < 1600
        env.empress_rage_mode = true;
        let deep = state_at_center(0.0, 5000.0);
        assert_eq!(should_empress_be_enraged(&deep, &env), (true, true)); // sticky
        env.empress_rage_mode = false;
        env.remix_scan_center = Some((0.0, 5000.0));
        assert_eq!(should_empress_be_enraged(&deep, &env), (false, false)); // reset
        // The boundary: Center.Y == surface×16 is NOT above.
        let edge = state_at_center(0.0, 1600.0);
        env.remix_scan_center = Some((0.0, 1600.0));
        assert_eq!(should_empress_be_enraged(&edge, &env), (false, false));
        // `:46503` — the `num >= 0` guard: no 636 slot at all answers false
        // even for a boss above the surface.
        env.remix_scan_center = None;
        assert_eq!(should_empress_be_enraged(&s, &env), (false, false));
    }

    #[test]
    fn the_full_life_day_enrage_latch_and_the_9999_rows() {
        // `:46535-46537` + `:46563-46571` + `:47496-47499`.
        let mut s = state_at_center(0.0, 0.0); // life == lifeMax
        let mut env = env_night();
        env.day_time = true;
        let mut rng = UnifiedRandom::new(7);
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai3, 2.0); // 0 → 2 at full life
        assert_eq!(s.damage, 9999); // the one-shot contact row
        assert!(!out.empress_rage_mode); // the NON-remix arm writes no latch
        // A second full-life tick does NOT add again (genuinely enraged).
        let out2 = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai3, 2.0);
        assert_eq!(out2.requests.len(), 0); // ai1 == 1 now, no 874 re-spawn
        // The enraged projectile rows: case 2's streak damage 9999.
        s.ai0 = 2.0;
        s.ai1 = 0.0;
        let out3 = empress_ai_step(&mut s, &env, &mut rng, &[]);
        let bolts = proj(&out3, 873);
        assert_eq!(bolts.len(), 1);
        match bolts[0] {
            EmpressRequest::Projectile { damage, .. } => assert_eq!(damage, 9999),
            _ => unreachable!(),
        }
        // flag2 forced true by the enrage → num17 += 5 → the state ends
        // at 60 + (90-5) = 145 ticks (`:46579-46582`, `:46876`).
        s.ai1 = 144.0;
        let out4 = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai0, 1.0);
        assert!(out4.net_update);
    }

    #[test]
    fn the_remix_latch_round_trips_through_the_env() {
        // `NPC.cs:46503-46508` — `empressRageMode` is STATIC state: the
        // caller must copy the returned latch back into the env before
        // the next tick. First tick: above the surface with the latch
        // clear → the gate sets it.
        let mut env = EmpressEnv {
            remix_world: true,
            world_surface: 100.0, // ×16 = 1600
            remix_scan_center: Some((0.0, 1000.0)),
            ..env_night()
        };
        let mut s = state_at_center(0.0, 1000.0); // 1000 < 1600
        s.life = 60000; // damaged → the ai[3] latch is not what we test
        let mut rng = UnifiedRandom::new(7);
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert!(out.empress_rage_mode, "the below-surface tick latches");
        // Second tick: feed the latch back (this is the C# re-read) and
        // step a DEEP boss — the latch sticks.
        env.empress_rage_mode = out.empress_rage_mode;
        env.remix_scan_center = Some((0.0, 5000.0));
        let mut deep = state_at_center(0.0, 5000.0);
        deep.life = 60000;
        let out2 = empress_ai_step(&mut deep, &env, &mut rng, &[]);
        assert!(out2.empress_rage_mode, "the latch sticks below the surface");
        // The reset arm: the same deep boss with the latch cleared.
        env.empress_rage_mode = false;
        let out3 = empress_ai_step(&mut deep, &env, &mut rng, &[]);
        assert!(!out3.empress_rage_mode, "a deep boss clears the latch");
    }

    #[test]
    fn the_materialize_spawns_the_still_aurora_and_ramps_opacity() {
        // `:46585-46625` — tick 0: velocity (0,5), the 874 at
        // centre+(0,-80), zero damage/ai; the ×0.95 damp; Opacity =
        // ai1/180 AFTER the increment.
        let mut s = state_at_center(0.0, 0.0);
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.vx, 0.0f32);
        assert_eq!(s.vy, 4.75f32); // 5 × 0.95, exact in f32
        assert_eq!(s.ai1, 1.0);
        assert_eq!(s.alpha, 253); // `:46625` ramp: (1 - 1/180) * 255
        assert!(out.dont_take_damage); // flag6 = false in state 0
        assert_eq!(out.requests.len(), 1);
        assert_eq!(
            out.requests[0],
            EmpressRequest::Projectile {
                kind: 874,
                x: 0.0,
                y: -80.0,
                vx: 0.0,
                vy: 0.0,
                damage: 0,
                ai0: 0.0,
                ai1: 0.0,
            }
        );
        // Ticks 1..10 draw NOTHING (the trail starts at ai1 > 10).
        let witness = rng.clone();
        for _ in 0..10 {
            empress_ai_step(&mut s, &env, &mut rng, &[]);
        }
        assert_eq!(rng, witness, "ticks 1..10 consume zero draws");
        assert_eq!(s.ai1, 11.0);
    }

    #[test]
    fn the_materialize_trail_consumes_32_draws_per_tick() {
        // `:46601-46619` — 2 dust × 16: NewDust (6, w/h = 100) +
        // Circular (2) + velocity (1) + fadeIn (1) + CloneDust (6).
        let mut s = state_at_center(0.0, 0.0);
        s.ai1 = 11.0; // the trail window is 10 < ai1 < 150
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        for _ in 0..2 {
            witness.next_max(96); // Next(100-4)
            witness.next_max(96);
            witness.next_range(-20, 21);
            witness.next_range(-20, 21);
            witness.next_max(3);
            witness.next_range(-20, 21);
            let _ = witness.next_float(); // Circular's unit angle
            let _ = witness.next_float(); // Circular's radius
            let _ = witness.next_float(); // velocity
            let _ = witness.next_float(); // fadeIn
            witness.next_max(1); // CloneDust: Next(5-4)
            witness.next_max(1);
            witness.next_range(-20, 21);
            witness.next_range(-20, 21);
            witness.next_max(3);
            witness.next_range(-20, 21);
        }
        empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(rng, witness, "exactly 32 draws in C# order");
    }

    #[test]
    fn the_materialize_hands_off_at_tick_180_with_the_second_latch() {
        // `:46626-46636` — the enrage latch fires HERE too (a boss that
        // took damage before materializing never latched at the head).
        let mut s = state_at_center(0.0, 0.0);
        s.ai1 = 179.0;
        s.life = 69999; // damaged → the head gate skipped
        let mut env = env_night();
        env.day_time = true;
        let mut rng = UnifiedRandom::new(7);
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai3, 2.0);
        assert_eq!(s.ai0, 1.0);
        assert_eq!(s.ai1, 0.0);
        assert_eq!(s.alpha, 0); // Opacity clamped to 1
        assert!(out.net_update);
        assert_eq!(out.requests.last(), Some(&EmpressRequest::TargetClosest));
    }

    #[test]
    fn the_dash_to_aim_and_the_18_cap() {
        // `:47519-47535` — hand-traced: centre (0,0), target (400,0):
        // tp = (400,-300), dist 500 > 200 → pull 100 → (320,-240);
        // len 400 → lerp (400-100)/500 = 0.6; num = 18;
        // vel = Lerp((14.4,-10.8), (53.333..,-40), 0.6).
        let mut s = state_at_center(0.0, 0.0);
        dash_to(&mut s, (400.0, 0.0));
        let ux = 320.0f32 / 400.0;
        let uy = -240.0f32 / 400.0;
        let want_x = 18.0 * ux + (320.0 / 6.0 - 18.0 * ux) * 0.6;
        let want_y = 18.0 * uy + (-240.0 / 6.0 - 18.0 * uy) * 0.6;
        assert!((s.vx - want_x).abs() < 1e-4, "vx {} want {}", s.vx, want_x);
        assert!((s.vy - want_y).abs() < 1e-4, "vy {} want {}", s.vy, want_y);
        // Inside 200 px: no pull; len ≤ 100 → lerp 0 → the capped aim.
        let mut s2 = state_at_center(0.0, 0.0);
        dash_to(&mut s2, (0.0, 350.0)); // tp = (0,50), len 50
        assert_eq!(s2.vx, 0.0f32);
        assert_eq!(s2.vy, 18.0f32); // SafeNormalize((0,50)) * 18
    }

    #[test]
    fn the_pattern_pick_invalid_target_bails_to_despawn() {
        // `:46652-46660` — ai0 13, ai2++, velocity ÷4; the C# `break`
        // exits the switch (the port's bail flag skips the REST of
        // case 1) but the tail writes STILL run.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 1.0;
        s.vx = 8.0;
        s.vy = -4.0;
        let mut env = env_night();
        env.target_invalid = true;
        // An invalid `NPCAimedTarget` is `default`: Center/Velocity are
        // (0,0) (`DataStructures/NPCAimedTarget.cs:20-24`), so the C#
        // can only read a zero raw centre here — encode that state.
        env.target_cx = 0.0;
        env.target_cy = 0.0;
        env.target_vx = 0.0;
        env.target_vy = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai0, 13.0);
        assert_eq!(s.ai1, 0.0);
        assert_eq!(s.ai2, 1.0);
        assert_eq!(s.vx, 2.0f32);
        assert_eq!(s.vy, -1.0f32);
        assert!(out.net_update);
        assert_eq!(out.requests, vec![EmpressRequest::TargetClosest]);
        assert_eq!(rng, witness, "the bail path draws nothing");
    }

    #[test]
    fn the_invalid_target_splits_the_raw_and_fallback_centres() {
        // `NPC.cs:47263` — `Center = GetTargetData().Center + (0,-250)`
        // reads the RAW default: with an invalid target that is (0,0),
        // NOT the own-centre fallback the hover/aim sites use.
        let mut s = state_at_center(1000.0, 1000.0);
        s.ai0 = 10.0;
        s.ai1 = 90.0; // the snap tick
        s.life = 60000; // damaged → no head re-latch
        let mut env = env_night();
        env.target_invalid = true;
        env.target_cx = 0.0;
        env.target_cy = 0.0;
        env.target_vx = 0.0;
        env.target_vy = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let _out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        // Raw (0,0) + (0,-250) = (0,-250); the fallback would give
        // (1000, 750).
        assert_eq!(s.center(), (0.0f32, -250.0f32));
    }

    #[test]
    fn the_classic_cycle_and_the_half_life_transform_force() {
        // `:46675-46734` — the 10-slot cycle; hp ≤ 50 % forces 10.
        // num33 = 45 classic → the pick fires when ai1 hits 45.
        let cycle = [2, 8, 6, 8, 5, 2, 8, 4, 8, 5];
        for (slot, want) in cycle.iter().enumerate() {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 1.0;
            s.ai1 = 44.0;
            s.ai2 = slot as f32;
            let env = env_night(); // target right → 8 flips to 9
            let mut rng = UnifiedRandom::new(7);
            empress_ai_step(&mut s, &env, &mut rng, &[]);
            let expect = if *want == 8 { 9 } else { *want };
            assert_eq!(s.ai0, expect as f32, "slot {slot}");
            assert_eq!(s.ai2, (slot + 1) as f32);
            assert_eq!(s.ai1, 0.0);
        }
        // The transform force at half life.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 1.0;
        s.ai1 = 44.0;
        s.life = 35000; // exactly 50 %
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai0, 10.0);
    }

    #[test]
    fn the_phase2_cycles_classic_nine_expert_ten() {
        // `:46735-46795` — classic 9-slot [7,2,8,5,2,6,4,8,12];
        // expert 10-slot [7,2,8,11,5,2,6,4,8,12]. num33 = 20 phase 2.
        let classic = [7, 2, 8, 5, 2, 6, 4, 8, 12];
        for (slot, want) in classic.iter().enumerate() {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 1.0;
            s.ai1 = 19.0;
            s.ai2 = slot as f32;
            s.ai3 = 1.0;
            let env = env_night();
            let mut rng = UnifiedRandom::new(7);
            empress_ai_step(&mut s, &env, &mut rng, &[]);
            let expect = if *want == 8 { 9 } else { *want };
            assert_eq!(s.ai0, expect as f32, "p2 classic slot {slot}");
        }
        let expert = [7, 2, 8, 11, 5, 2, 6, 4, 8, 12];
        for (slot, want) in expert.iter().enumerate() {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 1.0;
            s.ai1 = 19.0;
            s.ai2 = slot as f32;
            s.ai3 = 1.0;
            let mut env = env_night();
            env.difficulty = 2.0;
            let mut rng = UnifiedRandom::new(7);
            empress_ai_step(&mut s, &env, &mut rng, &[]);
            let expect = if *want == 8 { 9 } else { *want };
            assert_eq!(s.ai0, expect as f32, "p2 expert slot {slot}");
        }
    }

    #[test]
    fn the_enraged_night_and_dusk_windows_force_despawn() {
        // `:46798-46813` — genuinely enraged + night → 13; enraged +
        // day with time ≥ 53400 → 13; enraged mid-day keeps the cycle.
        for (day, time, want13) in [(false, 0.0, true), (true, 53400.0, true), (true, 53399.0, false)] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 1.0;
            s.ai1 = 44.0;
            s.ai3 = 2.0;
            s.life = 60000; // damaged → no re-latch
            let mut env = env_night();
            env.day_time = day;
            env.time = time;
            let mut rng = UnifiedRandom::new(7);
            empress_ai_step(&mut s, &env, &mut rng, &[]);
            if want13 {
                assert_eq!(s.ai0, 13.0, "day {day} time {time}");
            } else {
                assert_eq!(s.ai0, 2.0, "mid-day keeps the cycle");
            }
        }
    }

    #[test]
    fn the_expert_side_step_rotates_the_away_direction() {
        // `:46818-46821` — target right → ToDirectionInt +1 → the away
        // vector (-1,0) rotated +π/2 → (0,-1) × 20.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 1.0;
        s.ai1 = 19.0; // phase-2 num33 = 20
        s.ai3 = 1.0;
        let mut env = env_night();
        env.difficulty = 2.0;
        let mut rng = UnifiedRandom::new(7);
        empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai0, 7.0); // slot 0 → lance walls
        assert!(s.vx.abs() < 1e-5, "vx {}", s.vx);
        assert!((s.vy + 20.0).abs() < 1e-4, "vy {}", s.vy);
    }

    #[test]
    fn the_prismatic_bolts_cadence_and_the_both_draws_variant() {
        // `:46828-46883` — classic fires every 3 ticks < 60 (20 bolts),
        // ONE NextFloatDirection each; phase-2 expert fires every 2
        // (30 bolts) with BOTH draws (`:46854` + `:46857`).
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 2.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let mut bolts = 0;
        for _ in 0..150 {
            let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
            bolts += proj(&out, 873).len();
        }
        assert_eq!(bolts, 20);
        assert_eq!(s.ai0, 1.0); // ended at 60 + 90 = 150
        // The stream: 60 ticks × effect-1 (2 dust × 10 draws) + 20
        // NextFloatDirection, in tick order.
        let mut rng2 = UnifiedRandom::new(7);
        let mut witness = rng2.clone();
        let mut s2 = state_at_center(0.0, 0.0);
        s2.ai0 = 2.0;
        empress_ai_step(&mut s2, &env, &mut rng2, &[]); // tick 0
        for _ in 0..2 {
            let _ = witness.next_float(); // CircularEdge unit
            let _ = witness.next_float(); // velocity scale
            let _ = witness.next_float(); // colour
            let _ = witness.next_float(); // scale
            witness.next_max(1);
            witness.next_max(1);
            witness.next_range(-20, 21);
            witness.next_range(-20, 21);
            witness.next_max(3);
            witness.next_range(-20, 21);
        }
        let _ = witness.next_float_direction(); // the tick-0 bolt
        assert_eq!(rng2, witness, "tick 0: 20 dust draws + 1 direction");
        // Phase-2 expert: both draws fire, the second overwrites.
        let mut s3 = state_at_center(0.0, 0.0);
        s3.ai0 = 2.0;
        s3.ai3 = 1.0;
        let mut env3 = env_night();
        env3.difficulty = 2.0;
        let mut rng3 = UnifiedRandom::new(7);
        let mut witness3 = rng3.clone();
        let out3 = empress_ai_step(&mut s3, &env3, &mut rng3, &[]);
        for _ in 0..2 {
            let _ = witness3.next_float();
            let _ = witness3.next_float();
            let _ = witness3.next_float();
            let _ = witness3.next_float();
            witness3.next_max(1);
            witness3.next_max(1);
            witness3.next_range(-20, 21);
            witness3.next_range(-20, 21);
            witness3.next_max(3);
            witness3.next_range(-20, 21);
        }
        let dir = witness3.next_float_direction(); // drawn FIRST
        let full = witness3.next_float(); // drawn SECOND, overwrites
        assert_eq!(rng3, witness3, "both draws consumed in order");
        // Hand-derived: (0,-10) rotated by θ = (10 sinθ, -10 cosθ).
        let theta = (PI * 2.0 * full) as f64;
        let want = (
            10.0 * (theta.sin() as f32),
            -10.0 * (theta.cos() as f32),
        );
        let _ = dir; // the discarded first draw still advanced the stream
        match proj(&out3, 873)[0] {
            EmpressRequest::Projectile { vx, vy, damage, .. } => {
                assert_eq!(vx, want.0);
                assert_eq!(vy, want.1);
                assert_eq!(damage, 35); // phase-2 expert streak remap
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_extra_target_scan_skips_the_owner_and_rotates_by_three() {
        // `:46863-46873` + `Boss_CanShootExtraAt` `:47537-47557`.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 2.0;
        s.target = 0;
        let env = env_night();
        let players = [
            EmpressExtraPlayer { index: 0, cx: 100.0, cy: 0.0, vx: 0.0, vy: 0.0, active: true, dead: false, interaction: true },
            EmpressExtraPlayer { index: 1, cx: 100.0, cy: 0.0, vx: 0.0, vy: 0.0, active: true, dead: false, interaction: true },
            EmpressExtraPlayer { index: 3, cx: 100.0, cy: 0.0, vx: 0.0, vy: 0.0, active: true, dead: false, interaction: true },
            EmpressExtraPlayer { index: 6, cx: 100.0, cy: 0.0, vx: 0.0, vy: 0.0, active: true, dead: true, interaction: true },
        ];
        let mut rng = UnifiedRandom::new(7);
        let out = empress_ai_step(&mut s, &env, &mut rng, &players);
        // tick 0: num92 = 0 → index % 3 == 0 → slot 3 passes (0 is the
        // owner, 6 is dead); the main bolt + 1 extra.
        let bolts = proj(&out, 873);
        assert_eq!(bolts.len(), 2);
        match bolts[1] {
            EmpressRequest::Projectile { ai0, .. } => assert_eq!(ai0, 3.0f32),
            _ => unreachable!(),
        }
        // tick 3: num92 = 1 → index % 3 == 1 → slot 1 passes.
        s.ai1 = 3.0;
        let out2 = empress_ai_step(&mut s, &env, &mut rng, &players);
        let bolts2 = proj(&out2, 873);
        assert_eq!(bolts2.len(), 2);
        match bolts2[1] {
            EmpressRequest::Projectile { ai0, .. } => assert_eq!(ai0, 1.0f32),
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_death_aurora_state_is_unreachable_but_faithful() {
        // `:46884-46905` — the increment comes FIRST; `% 180` never
        // fires inside 1..120; the state is not in any cycle table.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 3.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let mut auroras = 0;
        for _ in 0..120 {
            let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
            auroras += proj(&out, 874).len();
        }
        assert_eq!(auroras, 0);
        assert_eq!(s.ai0, 1.0);
        assert_eq!(s.ai1, 0.0);
    }

    #[test]
    fn the_ethereal_lances_ring_and_the_motion_flip() {
        // `:46906-47014` — hand-traced tick 0, classic: num85 = 0,
        // angle = π/8 → dir ≈ (0.92388, 0.38268); the classic outward
        // push +0.5 → normalize ≈ (0.96573, 0.25955). The STILL target
        // FLIPS the ring too: `:46953` SafeNormalize(Vector2.UnitY)
        // turns zero velocity into (0,1), whose dot with ring_dir is
        // ring_dir.Y = +0.25955 > 0 → vector29 *= -1 BEFORE the spawn.
        // spawn = targetCentre(400,0) - dir×300 (`:46959` vector31 =
        // center4 + vector29*num86 - vel*30, vel = 0);
        // ai0 = atan2 of (lead - spawn) = atan2(+77.87, +289.72).
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 4.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(rng, witness, "the lance state draws NO gameplay RNG");
        let lances = proj(&out, 919);
        assert_eq!(lances.len(), 1);
        // `:46937` — the ring angle is FLOAT arithmetic in the C#
        // ((float)Math.PI / 8f); mirror the f32 rounding, then the
        // RotatedBy cos/sin (the module's rotated_by seam).
        let a32 = (PI / 8.0) as f32;
        let dx = (a32 as f64).cos() as f32 + 0.5;
        let dy = (a32 as f64).sin() as f32;
        let len = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / len, dy / len);
        match lances[0] {
            EmpressRequest::Projectile { x, y, ai0, ai1, damage, .. } => {
                assert!((x - (400.0 - ux * 300.0)).abs() < 1e-3, "x {x}");
                assert!((y - (-(uy * 300.0))).abs() < 1e-3, "y {y}");
                let want_rot = ((uy as f64) * 300.0).atan2((ux as f64) * 300.0) as f32;
                assert!((ai0 - want_rot).abs() < 1e-5, "ai0 {ai0}");
                assert_eq!(ai1, 0.0f32);
                assert_eq!(damage, 50); // classic lance remap
            }
            _ => unreachable!(),
        }
        // The motion flip: target velocity along +dir → dot > 0 → the
        // ring direction flips before the spawn, AND `:46959` subtracts
        // the target's velocity × 30 from the spawn (the lead term):
        // x = 400 − ux·300 − vx·30.
        let mut s2 = state_at_center(0.0, 0.0);
        s2.ai0 = 4.0;
        let mut env2 = env_night();
        env2.target_vx = 1.0;
        let mut rng2 = UnifiedRandom::new(7);
        let out2 = empress_ai_step(&mut s2, &env2, &mut rng2, &[]);
        match proj(&out2, 919)[0] {
            EmpressRequest::Projectile { x, .. } => {
                assert!((x - (400.0 - ux * 300.0 - 30.0)).abs() < 1e-3, "flipped x {x}");
            }
            _ => unreachable!(),
        }
        // The wing effects: ticks 6..53 draw 2×(4 dust × 10) = 80/tick.
        let mut s3 = state_at_center(0.0, 0.0);
        s3.ai0 = 4.0;
        s3.ai1 = 6.0;
        let mut rng3 = UnifiedRandom::new(7);
        let mut witness3 = rng3.clone();
        empress_ai_step(&mut s3, &env, &mut rng3, &[]);
        for _ in 0..8 {
            let _ = witness3.next_float();
            let _ = witness3.next_float();
            let _ = witness3.next_float();
            let _ = witness3.next_float();
            witness3.next_max(1);
            witness3.next_max(1);
            witness3.next_range(-20, 21);
            witness3.next_range(-20, 21);
            witness3.next_max(3);
            witness3.next_range(-20, 21);
        }
        assert_eq!(rng3, witness3, "effects 2+4: 8 dust × 10 draws");
    }

    #[test]
    fn the_lasting_rainbows_thirteen_bolt_ring() {
        // `:47016-47056` — tick 0: ONE NextFloat start angle, then the
        // f32 `+= 1f/13f` loop runs exactly 13 times (the 13th add
        // lands on 1.0 — hand-traced with fround).
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 5.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        // tick 0: effect 3 (2 dust × 10) THEN the ring's NextFloat.
        for _ in 0..2 {
            let _ = witness.next_float();
            let _ = witness.next_float();
            let _ = witness.next_float();
            let _ = witness.next_float();
            witness.next_max(1);
            witness.next_max(1);
            witness.next_range(-20, 21);
            witness.next_range(-20, 21);
            witness.next_max(3);
            witness.next_range(-20, 21);
        }
        let start = witness.next_float();
        assert_eq!(rng, witness, "20 dust draws + 1 ring angle");
        let ring = proj(&out, 872);
        assert_eq!(ring.len(), 13);
        let num62 = PI * 2.0 * start;
        // bolt 0: num66 = 0 → angle = π/2 + num62; dir = UnitY rotated;
        // pos = muzzle + dir rotated -π/2 × 30; vel = dir × 8.
        let angle = PI / 2.0 + num62;
        // Hand-derived (independent of `rotated_by`): dir = (-sin, cos),
        // and a further -π/2 rotation of it is (cos, sin).
        let (sin_a, cos_a) = ((angle as f64).sin() as f32, (angle as f64).cos() as f32);
        let dir = (-sin_a, cos_a);
        let pos = (55.0 + 30.0 * cos_a, -30.0 + 30.0 * sin_a);
        match ring[0] {
            EmpressRequest::Projectile { x, y, vx, vy, ai1, damage, .. } => {
                assert_eq!(x, pos.0);
                assert_eq!(y, pos.1);
                assert_eq!(vx, dir.0 * 8.0);
                assert_eq!(vy, dir.1 * 8.0);
                assert_eq!(ai1, 0.0f32);
                assert_eq!(damage, 45); // classic rainbow remap
            }
            _ => unreachable!(),
        }
        // The last bolt's ai1 is the 12th f32 accumulation.
        let mut acc = 0.0f32;
        for _ in 0..12 {
            acc += 1.0f32 / 13.0f32;
        }
        match ring[12] {
            EmpressRequest::Projectile { ai1, .. } => assert_eq!(ai1, acc),
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_sun_dance_volleys_six_then_eight() {
        // `:47058-47096` — volleys at 0/60/120; classic 6 per volley
        // (the f32 1/6 loop lands on 1.0 at the 6th add), expert 8.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 6.0;
        s.who_am_i = 42;
        let env = env_night(); // target right → num27 = 1
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(rng, witness, "the sun dance draws NO RNG");
        let dances = proj(&out, 923);
        assert_eq!(dances.len(), 6);
        // bolt 0: num26 = 0 → ai = 2π × ((0 + 1/12) % 1 + 1) = 2π×13/12.
        let want = PI * 2.0 * ((1.0f32 / 6.0 * 0.5) % 1.0 + 1.0);
        match dances[0] {
            EmpressRequest::Projectile { ai0, ai1, x, y, damage, .. } => {
                assert_eq!(ai0, want);
                assert_eq!(ai1, 43.0f32); // A02-0039: whoAmI (uid) + 1 rides ai[1]
                assert_eq!(x, 0.0f32); // muzzle = centre + (0,-100)
                assert_eq!(y, -100.0f32);
                assert_eq!(damage, 50); // classic sun-dance remap
            }
            _ => unreachable!(),
        }
        // Expert: 8 per volley, num27 unchanged.
        let mut s2 = state_at_center(0.0, 0.0);
        s2.ai0 = 6.0;
        let mut env2 = env_night();
        env2.difficulty = 2.0;
        let mut rng2 = UnifiedRandom::new(7);
        let out2 = empress_ai_step(&mut s2, &env2, &mut rng2, &[]);
        assert_eq!(proj(&out2, 923).len(), 8);
        // The state ends at 180 + (120 - 5) = 295 expert ticks.
        let mut total = 1;
        while s2.ai0 == 6.0 {
            empress_ai_step(&mut s2, &env2, &mut rng2, &[]);
            total += 1;
        }
        assert_eq!(total, 295);
    }

    #[test]
    fn the_lance_walls_discarded_draw_and_the_inclusive_loop() {
        // `:47098-47197` — the DISCARDED NextFloat (`:47119`) still
        // advances the stream; classic wall 0 runs 14 lances (the
        // inclusive `<= 1f` loop), expert 18.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 7.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        let _ = witness.next_float(); // the discarded draw
        assert_eq!(rng, witness, "exactly ONE discarded NextFloat");
        let lances = proj(&out, 919);
        assert_eq!(lances.len(), 14);
        // Wall 0: centre2 = (400,0) + (-975,0) = (-575,0); span (0,1950);
        // origin = (-575, 1950×(num80-0.5)); dir (1,0) → ai0 = 0.
        match lances[0] {
            EmpressRequest::Projectile { x, y, ai0, ai1, damage, .. } => {
                assert_eq!(x, -575.0f32);
                assert_eq!(y, -975.0f32);
                assert_eq!(ai0, 0.0f32); // ToRotation((1,0))
                assert_eq!(ai1, 0.0f32);
                assert_eq!(damage, 70); // classic wall remap
            }
            _ => unreachable!(),
        }
        // The 14th lance: num80 == 1.0 exactly (hand-traced f32).
        match lances[13] {
            EmpressRequest::Projectile { y, ai1, .. } => {
                assert_eq!(ai1, 1.0f32);
                assert_eq!(y, 975.0f32);
            }
            _ => unreachable!(),
        }
        // Expert wall 0: num76 = 975, centre2 = (-87.5, 0), 18 lances.
        let mut s2 = state_at_center(0.0, 0.0);
        s2.ai0 = 7.0;
        let mut env2 = env_night();
        env2.difficulty = 2.0;
        let mut rng2 = UnifiedRandom::new(7);
        let out2 = empress_ai_step(&mut s2, &env2, &mut rng2, &[]);
        let lances2 = proj(&out2, 919);
        assert_eq!(lances2.len(), 18);
        match lances2[0] {
            EmpressRequest::Projectile { x, damage, .. } => {
                assert_eq!(x, -87.5f32);
                assert_eq!(damage, 65); // phase-1 expert wall remap (num7=70→num15=65)
            }
            _ => unreachable!(),
        }
        // Walls 1..3 classic (`:47146-47160`). Arms 4/5 are UNREACHABLE
        // classic — the window is `num72 = num71 * 4 = 240`, so ai1 only walks
        // {0, 60, 120, 180}. Expected with target (400,0), boss (0,0),
        // num76 = 1950, num75 = 150: centre2, span, and the constant
        // `vector26` dir; origin = centre2 + span*(num80 - 0.5).
        let close = |a: f32, b: f32| (a - b).abs() < 1e-2;
        let classic_walls = [
            // (tick, centre2.x, centre2.y, span.x, span.y, dir ai0)
            (60.0f32, 1375.0f32, 75.0f32, 0.0f32, 1950.0f32, PI),
            (120.0, -380.0, -780.0, 2730.0, 0.0, PI / 4.0),
            (180.0, 1255.0, -780.0, -2730.0, 0.0, PI * 0.75),
        ];
        for (tick, cx, cy, sx, sy, want_ai0) in classic_walls {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 7.0;
            s.ai1 = tick;
            let mut rng = UnifiedRandom::new(7);
            let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
            let lances = proj(&out, 919);
            assert_eq!(lances.len(), 14, "classic wall at ai1 {tick}");
            match lances[0] {
                EmpressRequest::Projectile { x, y, ai0, ai1: arg, .. } => {
                    assert!(close(x, cx - sx / 2.0), "wall {tick}: x {x}");
                    assert!(close(y, cy - sy / 2.0), "wall {tick}: y {y}");
                    assert!(close(ai0, want_ai0), "wall {tick}: ai0 {ai0}");
                    assert_eq!(arg, 0.0f32);
                }
                _ => unreachable!(),
            }
            // num80 hits exactly 1.0 f32 on the 14th add of 1/13, so the
            // last origin is centre2 + span/2 — that pins the span.
            match lances[13] {
                EmpressRequest::Projectile { x, y, ai1: arg, .. } => {
                    assert!(close(x, cx + sx / 2.0), "wall {tick} last: x {x}");
                    assert!(close(y, cy + sy / 2.0), "wall {tick} last: y {y}");
                    assert_eq!(arg, 1.0f32);
                }
                _ => unreachable!(),
            }
        }
        // Walls 1..5 expert (`:47139-47171`) — all six arms are reachable
        // here (the window is `num72 = num71 * 6 = 240`). num76 halves to 975
        // and num75 grows to 200, so num75/2 = 100 while the 0.4/1.4 factors
        // stay. Arms 4/5 take `DirectionTo` on the ALREADY-mutated centre
        // (`:47164`, `:47169`) — the expected ai0 is hand-traced with the
        // target at (400,0) and a zero target velocity (no lead).
        // Wall 5 (`:47166-47169`): centre3 = (400,0) + (975*0.4 + 200/2,
        // 975*0.4) = (890,390); vector26 = centre3.DirectionTo((400,0)) =
        // (-490,-390) normalized = (-0.78242,-0.62275). The first origin
        // (`:47174`, num80 = 0) = centre3 + (-1365,0)*(-0.5) = (1572.5,390),
        // so value = origin.DirectionTo(target) = (-0.94889,-0.31562). The
        // `:47180` Lerp(.,.,0.75) = (-0.90727,-0.39240) → SafeNormalize =
        // (-0.91783,-0.39697); ToRotation = atan2 = -2.733380 (f32).
        let expert_walls = [
            // (tick, centre2.x, centre2.y, span.x, span.y, dir ai0)
            (40.0f32, 887.5f32, 100.0f32, 0.0f32, 975.0f32, None),
            (80.0, 10.0, -390.0, 1365.0, 0.0, None),
            (120.0, 890.0, -390.0, -1365.0, 0.0, None),
            (160.0, 10.0, 390.0, 1365.0, 0.0, Some(-0.4563f32)),
            (200.0, 890.0, 390.0, -1365.0, 0.0, Some(-2.73338f32)),
        ];
        for (tick, cx, cy, sx, sy, want_ai0) in expert_walls {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 7.0;
            s.ai1 = tick;
            let mut env_e = env_night();
            env_e.difficulty = 2.0;
            let mut rng = UnifiedRandom::new(7);
            let out = empress_ai_step(&mut s, &env_e, &mut rng, &[]);
            let lances = proj(&out, 919);
            assert_eq!(lances.len(), 18, "expert wall at ai1 {tick}");
            let (x0, y0) = match lances[0] {
                EmpressRequest::Projectile { x, y, ai0, damage, ai1: arg, .. } => {
                    assert!(close(x, cx - sx / 2.0), "wall {tick}: x {x}");
                    assert!(close(y, cy - sy / 2.0), "wall {tick}: y {y}");
                    assert_eq!(damage, 65);
                    assert_eq!(arg, 0.0f32);
                    if let Some(want) = want_ai0 {
                        assert!((ai0 - want).abs() < 3e-3, "wall {tick}: ai0 {ai0}");
                    }
                    (x, y)
                }
                _ => unreachable!(),
            };
            // The span: last.x - first.x = span.x * num80_last (and same
            // for y) — the reported ai1 carries num80_last, so a wrong
            // span vector breaks the identity.
            match lances[17] {
                EmpressRequest::Projectile { x, y, ai1: arg, .. } => {
                    assert!(close(x - x0, sx * arg), "wall {tick} span x");
                    assert!(close(y - y0, sy * arg), "wall {tick} span y");
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn the_side_dash_invulnerability_window_and_damage_multiplier() {
        // `:47199-47242` — invulnerable ONLY 6..40; ×1.5 damage 41..90.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 8.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        // tick 0: effect 5 progress 0 → NO draws; vulnerable.
        let witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(rng, witness, "progress 0 draws nothing");
        assert!(!out.dont_take_damage); // flag6 true → vulnerable
        assert_eq!(s.damage, 80);
        // tick 6..40: invulnerable.
        s.ai1 = 6.0;
        let out6 = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert!(out6.dont_take_damage);
        // tick 41: vulnerable again, the dash branch, damage ×1.5.
        s.ai1 = 41.0;
        let out41 = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert!(!out41.dont_take_damage);
        assert_eq!(s.damage, 120); // (80 × 1.5) truncated
        // The effect-5 draws at tick 41: progress (41-40)/50 = 0.02 →
        // ONE Next(86,92) + 5 dust × 10.
        let mut s2 = state_at_center(0.0, 0.0);
        s2.ai0 = 8.0;
        s2.ai1 = 41.0;
        let mut rng2 = UnifiedRandom::new(7);
        let mut witness2 = rng2.clone();
        empress_ai_step(&mut s2, &env, &mut rng2, &[]);
        witness2.next_range(86, 92); // drawn even though progress < 1
        for _ in 0..5 {
            let _ = witness2.next_float();
            let _ = witness2.next_float();
            let _ = witness2.next_float();
            let _ = witness2.next_float();
            witness2.next_max(1);
            witness2.next_max(1);
            witness2.next_range(-20, 21);
            witness2.next_range(-20, 21);
            witness2.next_max(3);
            witness2.next_range(-20, 21);
        }
        assert_eq!(rng2, witness2, "effect 5: 1 + 50 draws");
        // tick 90: progress ≥ 1 → the Next(86,92) STILL drawn, count 0.
        let mut s3 = state_at_center(0.0, 0.0);
        s3.ai0 = 8.0;
        s3.ai1 = 90.0;
        let mut rng3 = UnifiedRandom::new(7);
        let mut witness3 = rng3.clone();
        empress_ai_step(&mut s3, &env, &mut rng3, &[]);
        witness3.next_range(86, 92);
        assert_eq!(rng3, witness3, "progress ≥ 1: the one draw survives");
    }

    #[test]
    fn the_transform_flips_the_latch_and_snaps_over_the_target() {
        // `:47244-47275` — tick 90: ai3 0→1 / 2→3, centre = target +
        // (0,-250); the end resets ai2.
        for (from, to) in [(0.0f32, 1.0f32), (2.0, 3.0)] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 10.0;
            s.ai1 = 90.0;
            s.ai3 = from;
            s.life = 60000; // damaged → no head re-latch
            let env = env_night();
            let mut rng = UnifiedRandom::new(7);
            let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
            assert_eq!(s.ai3, to);
            assert_eq!(s.center(), (400.0f32, -250.0f32));
            assert!(
                out.dont_take_damage,
                "case 10 at ai1 = 90 (inside 30..170): flag6 false -> invulnerable"
            );
            assert!(out.net_update);
        }
        // The `flag6` window `!(ai1 >= 30) || !(ai1 <= 170)`: inside is
        // invulnerable (`dont_take_damage = !flag6`), outside is vulnerable.
        for (tick, invulnerable) in [
            (29.0f32, false),
            (30.0, true),
            (90.0, true),
            (170.0, true),
            (171.0, false),
            (199.0, false),
        ] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 10.0;
            s.ai1 = tick;
            s.life = 60000;
            let env = env_night();
            let mut rng = UnifiedRandom::new(7);
            let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
            assert_eq!(
                out.dont_take_damage, invulnerable,
                "case 10 flag6 window at ai1 = {tick}"
            );
        }
        // The state end: 180 + 20 = 200 classic ticks, ai2 reset.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 10.0;
        s.ai1 = 199.0;
        s.ai2 = 7.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.ai0, 1.0);
        assert_eq!(s.ai2, 0.0);
    }

    #[test]
    fn the_spiral_bolts_spawn_behind_the_players_motion() {
        // `:47276-47365` — hand-traced tick 0: target velocity (3,0) →
        // back = (-1,0); spawn = (400,0) + (-100,0) = (300,0); lead =
        // (670,0); ai0 = atan2(0, 370) = 0.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 11.0;
        s.ai3 = 1.0; // phase 2 → the 60/35 lance remap
        let mut env = env_night();
        env.difficulty = 2.0;
        env.target_vx = 3.0;
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(rng, witness, "the spiral state draws NO gameplay RNG");
        let lances = proj(&out, 919);
        assert_eq!(lances.len(), 1);
        match lances[0] {
            EmpressRequest::Projectile { x, y, ai0, damage, .. } => {
                assert_eq!(x, 300.0f32);
                assert_eq!(y, 0.0f32);
                assert_eq!(ai0, 0.0f32);
                assert_eq!(damage, 35); // phase-2 expert lance remap (60→35)
            }
            _ => unreachable!(),
        }
        // A still target: back defaults to (0,-1) → spawn (400,-100).
        let mut s2 = state_at_center(0.0, 0.0);
        s2.ai0 = 11.0;
        s2.ai3 = 1.0;
        let mut env2 = env_night();
        env2.difficulty = 2.0;
        let mut rng2 = UnifiedRandom::new(7);
        let out2 = empress_ai_step(&mut s2, &env2, &mut rng2, &[]);
        match proj(&out2, 919)[0] {
            EmpressRequest::Projectile { x, y, .. } => {
                assert_eq!(x, 400.0f32);
                assert_eq!(y, -100.0f32);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_rotating_streaks_angle_ramp_and_the_modulo_quirk() {
        // `:47367-47415` — the rise (0,-12) ×0.95; streaks every 6
        // ticks in 10..60; the angle = 2π×(ai1-10)/50; the extra-shot
        // rotation index is `ai1 % num22` (always 0 here), NOT the
        // quotient (`:47398`).
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 12.0;
        s.target = 0;
        let env = env_night();
        let players = [EmpressExtraPlayer {
            index: 3, cx: 100.0, cy: 0.0, vx: 0.0, vy: 0.0,
            active: true, dead: false, interaction: true,
        }];
        let mut rng = UnifiedRandom::new(7);
        let out = empress_ai_step(&mut s, &env, &mut rng, &players);
        assert_eq!(s.vy, -11.4f32); // -12 × 0.95, exact in f32
        assert_eq!(proj(&out, 873).len(), 0); // tick 0 < 10
        // tick 12: fires; angle = 2π×0.04; the extra slot 3 passes
        // (num24 = 12 % 6 = 0 → index % 3 == 0).
        s.ai1 = 12.0;
        let out12 = empress_ai_step(&mut s, &env, &mut rng, &players);
        let bolts = proj(&out12, 873);
        assert_eq!(bolts.len(), 2); // main + slot 3
        let num23 = (12.0f32 - 10.0) / 50.0;
        let want = rotated_by((0.0, -20.0), (PI * 2.0 * num23) as f64);
        match bolts[0] {
            EmpressRequest::Projectile { vx, vy, ai1, .. } => {
                assert_eq!(vx, want.0);
                assert_eq!(vy, want.1);
                assert_eq!(ai1, num23);
            }
            _ => unreachable!(),
        }
        match bolts[1] {
            EmpressRequest::Projectile { ai0, .. } => assert_eq!(ai0, 3.0f32),
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_despawn_fade_trail_and_the_alpha_255_early_return() {
        // `:47417-47491` — the rise (0,-7); the 5-dust trail = 90
        // draws; alpha ramps ±5; at 255 with ai1 ≥ 20 the tail is
        // SKIPPED (active = false, no damage/defense/localAI writes).
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 13.0;
        s.alpha = 250;
        let mut env = env_night();
        env.target_invalid = true; // fade OUT (+5)
        // The invalid `NPCAimedTarget` default: Center/Velocity (0,0)
        // (`DataStructures/NPCAimedTarget.cs:20-24`).
        env.target_cx = 0.0;
        env.target_cy = 0.0;
        env.target_vx = 0.0;
        env.target_vy = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(s.vy, -6.65f32); // -7 × 0.95, exact in f32
        assert_eq!(s.alpha, 255);
        assert_eq!(s.ai1, 1.0); // < 20 → no despawn yet
        assert!(out.active);
        for _ in 0..5 {
            let _ = witness.next_float(); // colour
            witness.next_max(196); // Next(200-4)
            witness.next_max(196);
            witness.next_range(-20, 21);
            witness.next_range(-20, 21);
            witness.next_max(3);
            witness.next_range(-20, 21);
            let _ = witness.next_float(); // Circular unit
            let _ = witness.next_float(); // Circular radius
            let _ = witness.next_float(); // velocity
            let _ = witness.next_float(); // scale
            let _ = witness.next_float(); // fadeIn
            witness.next_max(1); // CloneDust ×6
            witness.next_max(1);
            witness.next_range(-20, 21);
            witness.next_range(-20, 21);
            witness.next_max(3);
            witness.next_range(-20, 21);
        }
        assert_eq!(rng, witness, "5 dust × 18 draws");
        // Run to the despawn: ai1 hits 20 with alpha pinned at 255.
        s.ai1 = 19.0;
        let local_before = s.local_ai0;
        let out2 = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert!(!out2.active);
        assert_eq!(s.local_ai0, local_before, "the tail was SKIPPED");
        assert_eq!(s.ai0, 13.0); // unchanged
        // The fade-IN arm: alpha 0 with ai1 ≥ 20 → back to the cycle.
        let mut s3 = state_at_center(0.0, 0.0);
        s3.ai0 = 13.0;
        s3.ai1 = 19.0;
        s3.alpha = 5;
        let env3 = env_night(); // valid target, close, night, not enraged
        let mut rng3 = UnifiedRandom::new(7);
        let out3 = empress_ai_step(&mut s3, &env3, &mut rng3, &[]);
        assert_eq!(s3.alpha, 0);
        assert_eq!(s3.ai0, 1.0);
        assert!(out3.active);
        assert!(out3.net_update);
    }

    #[test]
    fn the_tail_writes_defense_local_ai_and_the_alpha_fade() {
        // `:47494-47516` — phase-2 defense ×1.2 truncated; the 44-tick
        // wing clock; flag5's -5 fade in the attack states.
        let mut s = state_at_center(0.0, 0.0);
        s.ai0 = 2.0;
        s.ai1 = 60.0; // past the dust window, no volley (60 % 3 == 0
        // but ai1 < 60 fails) → a quiet tick
        s.ai3 = 1.0;
        s.alpha = 100;
        s.local_ai0 = 43.0;
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let out = empress_ai_step(&mut s, &env, &mut rng, &[]);
        assert_eq!(rng, witness, "the quiet tick draws nothing");
        assert_eq!(s.defense, 60); // (50 × 1.2) = 60
        assert_eq!(s.local_ai0, 0.0); // 44 wraps
        assert_eq!(s.alpha, 95); // flag5 fade
        // `:47494` — dontTakeDamage = !flag6; flag6 stays TRUE outside
        // the materialize/dash windows → the quiet tick is VULNERABLE
        // (the C# default; the earlier comment had the polarity wrong).
        assert!(!out.dont_take_damage); // flag6 true → !flag6 = false
        assert_eq!(s.damage, 80); // num16 = 1
    }

    #[test]
    fn the_full_materialize_stream_witness() {
        // The whole 180-tick materialize: ticks 11..149 draw 32 each
        // (139 ticks × 32 = 4448 draws); every other tick draws 0.
        let mut s = state_at_center(0.0, 0.0);
        let env = env_night();
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        for tick in 0..180 {
            if tick > 10 && tick < 150 {
                for _ in 0..2 {
                    witness.next_max(96);
                    witness.next_max(96);
                    witness.next_range(-20, 21);
                    witness.next_range(-20, 21);
                    witness.next_max(3);
                    witness.next_range(-20, 21);
                    let _ = witness.next_float();
                    let _ = witness.next_float();
                    let _ = witness.next_float();
                    let _ = witness.next_float();
                    witness.next_max(1);
                    witness.next_max(1);
                    witness.next_range(-20, 21);
                    witness.next_range(-20, 21);
                    witness.next_max(3);
                    witness.next_range(-20, 21);
                }
            }
            empress_ai_step(&mut s, &env, &mut rng, &[]);
        }
        assert_eq!(rng, witness, "4448 draws over the materialize");
        assert_eq!(s.ai0, 1.0);
        assert_eq!(s.ai1, 0.0);
    }

    /// A02-0109 — `NPC.cs:46594-46597`, `:46830-46833`, `:46910-46913`,
    /// `:47018-47021`, `:47118`, `:47210-47213`, `:47247-47250`,
    /// `:47278-47281`, `:47371-47375`, `:47420-47424`: every
    /// `SoundEngine.PlaySound(SoundID.Item16x, Center)` site queues its
    /// LegacySoundStyle style (160..165) on `EmpressOut::sounds` on the exact
    /// C# tick, at the boss Centre.
    #[test]
    fn a02_0109_empress_sound_cues_match_the_csharp_sites() {
        let styles =
            |out: &EmpressOut| -> Vec<i32> { out.sounds.iter().map(|s| s.style).collect() };
        let env = env_night();
        // case 0 — Item161 only at ai[1] == 10 (`:46594`).
        for (ai1, want) in [(9.0, vec![]), (10.0, vec![161]), (11.0, vec![])] {
            let mut s = state_at_center(100.0, 200.0);
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 0 ai1 {ai1}");
            if ai1 == 10.0 {
                assert_eq!((out.sounds[0].x, out.sounds[0].y), (100.0, 200.0), "Center");
            }
        }
        // case 2 — Item164 at tick 0 (`:46830`).
        for (ai1, want) in [(0.0, vec![164]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 2.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 2 ai1 {ai1}");
        }
        // case 4 — Item162 at tick 0 (`:46910`).
        for (ai1, want) in [(0.0, vec![162]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 4.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 4 ai1 {ai1}");
        }
        // case 5 — Item163 at tick 0 (`:47018`).
        for (ai1, want) in [(0.0, vec![163]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 5.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 5 ai1 {ai1}");
        }
        // case 7 — Item162 on every wall volley (`:47118`), classic cadence
        // 60 (`num69`), volleys at 0/60/120/180 (`< 240`); the sound sits
        // BEFORE the 3200-px spawn gate, so a far target still hears it.
        for (ai1, want) in [(0.0, vec![162]), (60.0, vec![162]), (59.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 7.0;
            s.ai1 = ai1;
            let mut far = env;
            far.target_cx = 9000.0;
            let out = empress_ai_step(&mut s, &far, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 7 ai1 {ai1}");
        }
        // case 8/9 — Item160 only at ai[1] == 20 (`:47210`).
        for (ai0, ai1, want) in [
            (8.0, 20.0, vec![160]),
            (9.0, 20.0, vec![160]),
            (8.0, 19.0, vec![]),
            (8.0, 41.0, vec![]),
        ] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = ai0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case {ai0} ai1 {ai1}");
        }
        // case 10 — Item161 at tick 0 (`:47247`).
        for (ai1, want) in [(0.0, vec![161]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 10.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 10 ai1 {ai1}");
        }
        // case 11 — Item162 at tick 0 (`:47278`).
        for (ai1, want) in [(0.0, vec![162]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 11.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 11 ai1 {ai1}");
        }
        // case 12 — Item165 at tick 0 (`:47371`).
        for (ai1, want) in [(0.0, vec![165]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 12.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 12 ai1 {ai1}");
        }
        // case 13 — Item165 at tick 0 (`:47420`), before the early return.
        for (ai1, want) in [(0.0, vec![165]), (1.0, vec![])] {
            let mut s = state_at_center(0.0, 0.0);
            s.ai0 = 13.0;
            s.ai1 = ai1;
            let out = empress_ai_step(&mut s, &env, &mut UnifiedRandom::new(1), &[]);
            assert_eq!(styles(&out), want, "case 13 ai1 {ai1}");
        }
    }

    /// A02-0110 — `NPC.cs:46601-46619`, `:46393-46484`, `:47453-47472`: the
    /// live-dust entry spawns the real type-267/86..91 particles in C# order
    /// and pays the exact same stream as the pure witness (fresh pool below
    /// the pressure bands, permissive ctx).
    #[test]
    fn a02_0110_empress_dust_spawns_on_the_live_pool_in_csharp_order() {
        fn active_dusts(pool: &DustPool) -> Vec<tr_core::particles::Dust> {
            pool.slots().iter().filter(|d| d.active).copied().collect()
        }
        let w = tr_core::World::new("a02_0110".into(), 200, 120);
        let ctx = crate::npc::permissive_dust_ctx(&w);
        let env = env_night();

        // (1) The materialize trail (case 0, ai1 = 50): 2 dusts + 2 clones.
        let mut s_pure = state_at_center(800.0, 600.0);
        s_pure.ai0 = 0.0;
        s_pure.ai1 = 50.0;
        s_pure.alpha = 80;
        let mut s_live = s_pure;
        let mut rng_pure = UnifiedRandom::new(7);
        let mut rng_live = rng_pure.clone();
        let out_pure = empress_ai_step(&mut s_pure, &env, &mut rng_pure, &[]);
        let mut pool = DustPool::new();
        let out_live = empress_ai_step_with_dust(
            &mut s_live,
            &env,
            &mut rng_live,
            &[],
            &mut pool,
            &ctx,
            &w,
        );
        assert_eq!(rng_live, rng_pure, "the live dust pays the identical draws");
        assert_eq!(s_live.ai1, s_pure.ai1);
        assert_eq!(s_live.alpha, s_pure.alpha);
        assert_eq!(out_live.sounds.len(), out_pure.sounds.len());
        let dusts = active_dusts(&pool);
        assert_eq!(dusts.len(), 4, "2 NewDust + 2 CloneDust");
        for d in &dusts {
            assert_eq!(d.dust_type, 267);
            assert!(d.no_gravity);
            // Center + NextVector2Circular(300, 300) + (0, -150).
            assert!((d.position.x - 800.0).abs() <= 300.0);
            assert!((d.position.y - 450.0).abs() <= 300.0);
        }
        for i in 0..2 {
            let src = &dusts[i * 2];
            let child = &dusts[i * 2 + 1];
            assert_eq!(src.scale, 0.35);
            assert!((0.6..1.3).contains(&src.fade_in), "fadeIn {}", src.fade_in);
            assert_eq!(child.scale, 0.35 / 2.0);
            assert!((child.fade_in - src.fade_in * 0.85).abs() < 1e-6);
            assert_eq!(child.color, Color::WHITE);
        }

        // (2) DoMagicEffect effect 2 (`:46445-46460`): 4 type-267 ring
        // dusts, alpha 127, colour alpha halved, fadeIn 0, same draws.
        let s = EmpressState {
            vx: 1.5,
            vy: -2.0,
            ..state_at_center(800.0, 600.0)
        };
        let mut pool2 = DustPool::new();
        let mut rng_p = UnifiedRandom::new(11);
        let mut rng_l = rng_p.clone();
        do_magic_effect(&s, (745.0, 580.0), 2, 0.25, &mut rng_p, None);
        {
            let mut de = EmpressDustEnv {
                dust: &mut pool2,
                ctx: &ctx,
                world: &w,
            };
            do_magic_effect(&s, (745.0, 580.0), 2, 0.25, &mut rng_l, Some(&mut de));
        }
        assert_eq!(rng_l, rng_p, "effect 2 draws");
        let dusts2 = active_dusts(&pool2);
        assert_eq!(dusts2.len(), 4);
        for d in &dusts2 {
            assert_eq!(d.dust_type, 267);
            assert_eq!(d.alpha, 127);
            assert_eq!(d.color.a, 127, "dust.color.A /= 2");
            assert!(d.no_gravity);
            assert_eq!(d.fade_in, 0.0);
            assert_eq!(d.position, glam::Vec2::new(745.0, 580.0));
            assert!(d.scale > 1.0, "scale {}", d.scale);
        }

        // (3) DoMagicEffect effect 5 (`:46422-46436`, `:46471-46480`): the
        // progress == 0 tick draws nothing; progress 0.5 draws the gem type
        // Next(86, 92) + 5 gem dusts (alpha 0, scale 1, fadeIn 1.3).
        let mut pool3 = DustPool::new();
        let mut rng_p0 = UnifiedRandom::new(3);
        let before = rng_p0.clone();
        do_magic_effect(&s, (800.0, 600.0), 5, 0.0, &mut rng_p0, None);
        assert_eq!(rng_p0, before, "progress == 0 draws nothing");
        let mut rng_p = UnifiedRandom::new(13);
        let mut rng_l = rng_p.clone();
        let mut probe = rng_p.clone();
        let gem = probe.next_range(86, 92); // the type draw that precedes the loop (do_magic_effect draws it itself)
        do_magic_effect(&s, (800.0, 600.0), 5, 0.5, &mut rng_p, None);
        {
            let mut de = EmpressDustEnv {
                dust: &mut pool3,
                ctx: &ctx,
                world: &w,
            };
            do_magic_effect(&s, (800.0, 600.0), 5, 0.5, &mut rng_l, Some(&mut de));
        }
        assert_eq!(rng_l, rng_p, "effect 5 draws");
        let dusts3 = active_dusts(&pool3);
        assert_eq!(dusts3.len(), 5);
        for d in &dusts3 {
            assert_eq!(d.dust_type, gem, "num5 = Main.rand.Next(86, 92)");
            assert_eq!(d.alpha, 0);
            assert_eq!(d.scale, 1.0);
            assert_eq!(d.fade_in, 1.3);
            assert_eq!(d.position, glam::Vec2::new(800.0, 600.0));
        }

        // (4) Despawn trail (case 13, ai1 = 5, alpha 100): 5 dusts + 5 clones.
        let mut s_pure = state_at_center(800.0, 600.0);
        s_pure.ai0 = 13.0;
        s_pure.ai1 = 5.0;
        s_pure.alpha = 100;
        let mut s_live = s_pure;
        let mut rng_pure = UnifiedRandom::new(17);
        let mut rng_live = rng_pure.clone();
        let _ = empress_ai_step(&mut s_pure, &env, &mut rng_pure, &[]);
        let mut pool4 = DustPool::new();
        let _ = empress_ai_step_with_dust(
            &mut s_live,
            &env,
            &mut rng_live,
            &[],
            &mut pool4,
            &ctx,
            &w,
        );
        assert_eq!(rng_live, rng_pure, "the despawn trail pays 90 draws");
        assert_eq!(s_live.alpha, s_pure.alpha);
        assert_eq!(s_live.ai1, s_pure.ai1);
        let dusts4 = active_dusts(&pool4);
        assert_eq!(dusts4.len(), 10, "5 NewDust + 5 CloneDust");
        for i in 0..5 {
            let src = &dusts4[i * 2];
            let child = &dusts4[i * 2 + 1];
            assert_eq!(src.dust_type, 267);
            assert!(src.no_gravity);
            assert_eq!(src.scale, 0.35);
            assert_eq!(child.scale, 0.35 / 2.0);
            assert_eq!(child.color, Color::WHITE);
        }
    }
}