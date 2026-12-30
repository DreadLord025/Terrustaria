//! The aiStyle-87 family — the Big Mimics (`NPC.AI()`'s
//! `else if (this.aiStyle == 87)` arm, `NPC.cs:37882-38237`). W4-d32,
//! research/25 row 87 (MISSING → ported), CODE-ONLY MODE (no compiler
//! invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The census of `this.aiStyle = 87;` across the decompiled tree
//! returns exactly ONE assignment: `NPC.cs:14552`, the grouped
//! `else if (this.type == 473 || 474 || 475 || 476)` row
//! (`:14548-14561`) — the BigMimicCorruption 473 / BigMimicCrimson 474
//! / BigMimicHallow 475 / BigMimicJungle 476 (`ID/NPCID.cs:12013-12019`).
//! No dynamic `aiStyle` reassignment to 87 exists. All four kinds are
//! wired: `NpcKind::BigMimicCorruption/Crimson/Hallow/Jungle`
//! (`npc/data.rs` cs_id 473-476, `ai_style() == 87`) dispatch through
//! `npc.rs`'s `87 => self.axis_style87(...)` arm into `style87_step`.
//!
//! ## The machine
//!
//! The head (`:37884-37888`): kb = `GetKnockbackMultiplier_ScaledByDifficulty(0.2)`
//! (`NPC.cs:7065-7068` — the style74 difficulty seam),
//! `dontTakeDamage = false`, `noTileCollide = false`,
//! `noGravity = false`, `reflectsProjectiles = false` — the flags ride
//! [`Style87Outcome`] (the style50 integration split).
//!
//! The dead-target bail (`:37889-37900`): `ai[0] != 7` + a dead
//! target retargets; still dead → state 7, ai[1..3] zeroed, netUpdate.
//!
//! State 0 dormant (`:37901-37911`): retarget, then ANY of
//! (vx != 0 | vy > 100 | justHit | player within 80 px) wakes to
//! state 1. The `justHit` arm is normally pre-empted: `StrikeNPC_Inner`
//! (`NPC.cs:82289-82294`) flips `ai[0] = 1`, `ai[1] = 0`, `netUpdate`
//! BEFORE `AI()` runs whenever `aiStyle == 87 && ai[0] == 0`, so the
//! strike tick runs state 1's `ai[1]++` (`:37914`) and never enters the
//! state-0 arm (no `TargetClosest()`/facing on the strike tick). The
//! port folds that hook at the AI head over the one-tick `just_hit`
//! flag. State 1 (`:37912-37921`): the 36-tick awakening timer.
//!
//! State 2 hop (`:37922-38002`): grounded — vx ×0.85, the
//! life-scaled hop wait `15 + 30·life/lifeMax` and hop speed
//! `3 + 4·(1 − life/lifeMax)`, the LOS-missed +2 jump (`Collision.CanHit`,
//! `:37941`), every 3rd hop DOUBLES the jump and HALVES the speed
//! (`ai[3]` cycle, `:37948-37953`); airborne — kb 0, vx ×0.99 with
//! the ±1 direction floors. Past 210 ticks grounded the attack roll
//! `Next(3)` (`:37976`): 0 → state 3 (shell), 1 → state 4 (leap,
//! noTileCollide + vy −8), 2 → state 6 (charge); the get-fixed-world
//! `Next(2)` override (`:37993`, type 476 + state 3 only) flips to
//! state 8 (the stuff cannon). The >600 px bail (`:37925`) → state 5.
//!
//! State 3 shell (`:38003-38019`): vx ×0.85, dontTakeDamage, the
//! 180-tick timer, and the EXPERT projectile reflection
//! (`ReflectProjectiles(Hitbox)`, `NPC.cs:67256-67265` — the
//! projectile-pool seam: [`Style87Outcome::reflect_projectiles`] is
//! the request, the sim's projectile pass owns the mutation + its
//! draws; `reflectsProjectiles = true`).
//!
//! State 4 leap (`:38020-38069`): noTileCollide + noGravity + kb 0,
//! direction from vx, retarget; hover at player Center −350 Y with
//! the ×12 / 6-weight steer; within 40 X and 300 above → the
//! `ai[2] = 1` dive latch, the ×8 / 5-weight steer for 6 ticks, then
//! state 4.1 with `velocity = vector166` verbatim.
//!
//! State 4.1 fall (`:38070-38104`): the LOS + free-space latch, the
//! bottom-edge/ascending 10-tick timer → state 2 (or 5 when inside
//! solids), else the noTileCollide/noGravity re-arm; vy += 0.2 capped 16.
//!
//! State 5 retreat (`:38105-38135`): noTileCollide/noGravity/kb 0,
//! the (player −4 Y) ×10 / 5-weight steer, the <200 px + free-space
//! return to state 2; the ≤10 px delta is NOT normalized (verbatim).
//!
//! State 6 charge (`:38136-38201`): grounded hops every 6th grounded tick
//! (`ai[1]++ > 5`) with the SIX stacked player-height kicks (−1.25/−1.5/−1.75/−2/
//! −2.25/−2.5 past cy−0/40/80/120/160/200) + the LOS-missed −2,
//! vx = 12·direction; airborne ×0.98 with the ±8 floors; 3 hops
//! grounded → state 2.
//!
//! State 7 despawn (`:38202-38214`): damage 0, life = lifeMax,
//! defense 9999, noTileCollide, alpha +7 capped 255, vx ×0.98.
//!
//! State 8 stuff cannon (`:38215-38236`): vx ×0.85; NOT
//! get-fixed-world OR ≥180 ticks → state 2, else every 20 ticks
//! `AI_87_BigMimic_FireStuffCannonBurst` (`NPC.cs:45334-45360`):
//! 10 × [`shoot_item`] — the item roll `Next(50)` over
//! `ItemID.Sets.ItemsForStuffCannon` (`ID/ItemID.cs:96-103`), the
//! speed `Next(10,26)`, the aim at player Center −(0,120) with the
//! ±5 jitter, the ×num4 normalize and the ±5 velocity jitter. The
//! `Item.NewItem` call passes an explicit velocity → its fallback
//! draws never fire (`Item.cs:41930-41943`); the slot picker is
//! draw-free (`Item.cs:41966-42027`) and `Prefix(-1)` on the block
//! items bails at `CanHavePrefixes` (`Item.cs:509-512`) — 6 explicit
//! draws per shot, the item spawn itself is the
//! [`Style87Outcome::stuff_cannon_items`] request seam.
//!
//! ## RNG census (by construction)
//!
//! The arm's explicit `Main.rand` draws, in C# order:
//! 1. State 2's attack roll `Next(3)` (`:37976`) — only when
//!    `ai[2] > 210` AND grounded AND netMode != 1.
//! 2. The get-fixed-world override `Next(2)` (`:37993`) — only when
//!    `Main.tenthAnniversaryWorld && type == 476 && ai[0] == 3`
//!    (i.e. only after roll 0).
//! 3. State 8's burst (`:38231-38234` → `:45339`/`:45346-45359`):
//!    every 20 ticks, 10 × (Next(50), Next(10,26), Next(-50,51),
//!    Next(-50,51), Next(-50,51), Next(-50,51)).
//! Everything else (TargetClosest, CanHit, the steers) is
//! deterministic. The witnesses replay the sequences against a
//! mirrored oracle stream.
//!
//! ## Seams (the wiring obligations)
//!
//! * The gravity kinds integrate through the caller's movement step
//!   (`NPC.UpdateNPC`'s tail, the style50 split) — the outcome's
//!   `no_tile_collide`/`no_gravity` pick the branch.
//! * `Collision_DecideFallThroughPlatforms`'s aiStyle-87 rule
//!   (`NPC.cs:94291-94294`) rides [`Style87Outcome::fall_through`],
//!   evaluated AFTER `AI()` (as `UpdateCollision()` does, `:93820`) so
//!   it reads the post-AI `npc.target` and position; the
//!   movement step (`npc.rs::axis_style87` → `axis_band_integrate_fall` →
//!   `integrate_flyer_collision_fall`) passes it as the descending probe's
//!   `fall`: TRUE drops through one-way platforms (the style49
//!   `TileCollision(fall, fall2)` shape), FALSE lands on them
//!   (`crate::player::collides_rect_platforms`).
//! * `Collision.CanHit(Center,1,1,player.Center,1,1)` rides
//!   `crate::projectile::can_hit` (the ported LOS walk);
//!   `Collision.SolidCollision` rides `Player::solid_collision`.
//! * The expert reflection + the stuff-cannon item spawns are
//!   REQUESTS — the projectile/item passes own their draws.
//! * `Main.netMode` is read from the live NPC mirror (`NpcBuffs::net_mode`,
//!   the style3/style59 convention — audit 5 c0324): every C#
//!   `Main.netMode != 1` gate (the head strike hook `:82289`, state-0 wake
//!   `:37905`, state-1 timer `:37915`, state-2 bail `:37925` and hop
//!   `:37945`, attack roll `:37974`, state-3 timer `:38008`, state-4
//!   dive/latch `:38045`/`:38056`, state-4.1 timer `:38080`, state-5 exit
//!   `:38121`, state-6 exit `:38193`, state-8 cannon `:38223`) folds
//!   `net_mode != 1`; a client (`1`) skips those RNG rolls, transitions and
//!   requests while still running the deterministic motion (damping, the
//!   `ai[]` increments, steers).
//!
//! See docs/ANALYSIS.md "The Big Mimics (W4-d32 aiStyle-87, code-only)".

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::{UnifiedRandom, World};

/// The grouped 473-476 `SetDefaults` row (`NPC.cs:14548-14561`),
/// verbatim — all four Big Mimics share it.
#[allow(dead_code)] // asserted by the witness tests; no live reader yet
pub struct BigMimicDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCHit4` (`ID/SoundID.cs:168`).
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` — `SoundID.NPCDeath6` (`ID/SoundID.cs:288`).
    pub death_sound: (i32, i32),
    pub value: f32,
    pub knock_back_resist: f32,
    pub rarity: i32,
}

/// `NPC.cs:14548-14561` — `else if (this.type == 473 || 474 || 475 || 476)`.
#[allow(dead_code)] // asserted by the witness tests; no live reader yet
pub const BIG_MIMIC: BigMimicDefaults = BigMimicDefaults {
    width: 28,
    height: 44,
    ai_style: 87,
    damage: 90,
    defense: 34,
    life_max: 3500,
    hit_sound: (3, 4),
    death_sound: (4, 6),
    value: 30000.0,
    knock_back_resist: 0.1,
    rarity: 5,
};

/// `ItemID.Sets.ItemsForStuffCannon` (`ID/ItemID.cs:96-103`) — the
/// 50-item block roster the state-8 cannon rolls over, in table order.
pub const ITEMS_FOR_STUFF_CANNON: [i32; 50] = [
    2, 3, 61, 836, 409, 593, 664, 169, 370, 1246,
    408, 3271, 3277, 3339, 3276, 3272, 3274, 3275, 3338, 176,
    172, 424, 1103, 3087, 3066, 9, 2503, 2504, 619, 911,
    621, 620, 1727, 276, 4564, 751, 1124, 1125, 824, 129,
    131, 607, 594, 883, 414, 413, 609, 4050, 192, 412,
];

/// The per-tick environment (the `Style86Env` shape + the style74
/// difficulty seam).
pub struct Style87Env<'a> {
    /// The read-only world `TargetClosest`/`CanHit`/`SolidCollision` read.
    pub world: &'a World,
    /// The `Main.player` slots as `TargetClosest` sees them.
    pub players: &'a [TargetCandidate],
    /// `Main.EverLastingTicker` for the `targetSetFrame` stamp.
    pub ticker: u64,
    /// `this.difficulty` (`NPC.cs:7067`) — the kb curve's input.
    pub difficulty: f32,
    /// `Main.expertMode` — the state-3 reflection gate (`:38014`).
    pub expert: bool,
    /// `Main.tenthAnniversaryWorld` — the get-fixed-world gates
    /// (`:37993`, `:38225`).
    pub tenth_anniversary: bool,
    /// The `Main.rand` stream — every draw cited in the module header
    /// rides it.
    pub rng: &'a mut UnifiedRandom,
}

/// One stuff-cannon item spawn request (`AI_87_BigMimic_ShootItem`'s
/// `Item.NewItem` arguments, `NPC.cs:45359`).
#[derive(Debug, PartialEq)]
pub struct StuffCannonItem {
    pub item_type: i32,
    /// The `NewItem` X/Y/Width/Height box — the NPC's position + size.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// The explicit velocity (the `NewItem` fallback draws never fire).
    pub vx: f32,
    pub vy: f32,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Default, Debug, PartialEq)]
pub struct Style87Outcome {
    /// The head/state kb writes (`:37884` scaled 0.2, the airborne/
    /// dive/retreat/charge/shell-adjacent 0 rows) — the style74 seam.
    pub knock_back_resist: Option<f32>,
    /// The head's `noTileCollide = false` (`:37886`) + the state
    /// overrides — the caller's integration split.
    pub no_tile_collide: bool,
    /// The head's `noGravity = false` (`:37887`) + the state overrides.
    pub no_gravity: bool,
    /// The head's `dontTakeDamage = false` (`:37885`) + state 3's true
    /// (`:38006`) — written to the NPC directly AND mirrored here for
    /// the witnesses.
    pub dont_take_damage: bool,
    /// The head's `reflectsProjectiles = false` (`:37888`) + the
    /// expert state-3 true (`:38017`).
    pub reflects_projectiles: bool,
    /// The expert state-3 `ReflectProjectiles(Hitbox)` request
    /// (`:38016`, `NPC.cs:67256-67265`) — the projectile pass owns it.
    pub reflect_request: bool,
    /// `Collision_DecideFallThroughPlatforms`'s aiStyle-87 rule
    /// (`NPC.cs:94291-94294`): a mimic whose target stands below its feet
    /// drops through one-way platforms. `npc.rs::axis_style87` passes it to
    /// `axis_band_integrate_fall` → `integrate_flyer_collision_fall`, which
    /// uses it as the DOWN probe's `fall`: TRUE keeps the solid-only
    /// [`crate::player::collides_rect`] (drops through), FALSE swaps in
    /// [`crate::player::collides_rect_platforms`] (lands on the platform).
    pub fall_through: bool,
    /// The state-7 damage/defense writes (`:38204`/`:38206`) — the step
    /// writes the NPC's override fields directly (the C# field writes);
    /// the flag remains as the witness/compat mirror.
    pub despawn_stats: bool,
    /// The state-8 burst's item spawn requests, in draw order.
    pub stuff_cannon_items: Vec<StuffCannonItem>,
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

/// `GameDifficultyData.KnockbackToEnemiesMultiplier`
/// (`DataStructures/GameDifficultyData.cs:69`): Classic 1→1, Master 3→0.8 — the
/// style74 curve, clamped at the ends.
fn knockback_scaled(normal: f32, difficulty: f32) -> f32 {
    let m = if difficulty <= 1.0 {
        1.0
    } else if difficulty >= 3.0 {
        0.8
    } else {
        (difficulty - 1.0) * (0.8 - 1.0) / (3.0 - 1.0) + 1.0
    };
    normal * m
}

/// The target slot's candidate — the C# indexes `Main.player[this.target]`,
/// 255 slots always exist (`Main.cs:1834`); the unset 255 sentinel or a
/// stale slot is the inactive origin dummy [`NO_TARGET`]
/// (`npc_target.rs:63-82`), never slot 0 (the live session player).
fn target_of<'a>(npc: &Npc, players: &'a [TargetCandidate]) -> &'a TargetCandidate {
    players.get(npc.target as usize).unwrap_or(&NO_TARGET)
}

/// `Entity.Center` for a player candidate (the style74 shape):
/// `position.X + (float)width / 2f`, `position.Y + (float)height / 2f`
/// (`Entity.cs:50-55`) — FLOAT division, never integer truncation.
fn candidate_center(p: &TargetCandidate) -> (f32, f32) {
    (p.x + p.width as f32 / 2.0, p.y + p.height as f32 / 2.0)
}

/// `Collision.CanHit(base.Center, 1, 1, player.Center, 1, 1)` — the
/// ported LOS walk (`crate::projectile::can_hit`).
fn can_hit_player(npc: &Npc, env: &Style87Env<'_>, p: &TargetCandidate) -> bool {
    let (cx, cy) = npc.center();
    let (px, py) = candidate_center(p);
    crate::projectile::can_hit(env.world, cx, cy, 1.0, 1.0, px, py, 1.0, 1.0)
}

/// `Collision.SolidCollision(base.position, base.width, base.height)`.
fn solid_collision(npc: &Npc, world: &World) -> bool {
    let (w, h) = npc.size();
    crate::player::Player::solid_collision(world, npc.x, npc.y, w, h)
}

/// `AI_87_BigMimic_ShootItem` (`NPC.cs:45344-45360`) — ONE shot: the
/// 5 explicit draws after the caller's item roll, the aim maths, the
/// `Item.NewItem` request (the spawn's own draws are cited no-ops —
/// module docs).
fn shoot_item(npc: &Npc, env: &mut Style87Env<'_>, item_type: i32, out: &mut Style87Outcome) {
    // `:45346` — the speed roll.
    let num = env.rng.next_range(10, 26) as f32;
    // `:45347-45350` — the NPC centre and the (player −120 Y) aim.
    let (cx, cy) = npc.center();
    let p = target_of(npc, env.players);
    let (pcx, pcy) = candidate_center(p);
    let mut num2 = pcx - cx;
    let mut num3 = (pcy - 120.0) - cy;
    // `:45351-45352` — the ±5 aim jitter.
    num2 += env.rng.next_range(-50, 51) as f32 * 0.1;
    num3 += env.rng.next_range(-50, 51) as f32 * 0.1;
    // `:45353-45354` — the normalize scale.
    let num4 = num / sqrt_f32(num2, num3);
    // `:45357-45359` — the ±5 velocity jitter inside the NewItem velocity.
    let (w, h) = npc.size();
    out.stuff_cannon_items.push(StuffCannonItem {
        item_type,
        x: npc.x as i32,
        y: npc.y as i32,
        width: w as i32,
        height: h as i32,
        vx: num2 * num4 + env.rng.next_range(-50, 51) as f32 * 0.1,
        vy: num3 * num4 + env.rng.next_range(-50, 51) as f32 * 0.1,
    });
}

/// One fixed step of the aiStyle-87 arm (`NPC.cs:37882-38237`), in
/// C# order. `npc` is the mimic, `ty` its vanilla type (the census
/// seam — 473/474/475/476). The caller owns the movement integration
/// after `AI()` (the outcome's flags) and drains the requests.
pub fn style87_step(npc: &mut Npc, ty: i32, env: &mut Style87Env<'_>) -> Style87Outcome {
    let mut out = Style87Outcome::default();
    // Audit 5 c0324 — `Main.netMode != 1` read from the NPC's stamped mirror
    // (the style3/style59 convention; 0 solo/host, 1 client, 2 host).
    let host = npc.buffs.net_mode != 1;
    // `NPC.cs:82289-82294` — `StrikeNPC_Inner`'s aiStyle-87 hook: a strike
    // on a dormant mimic (`netMode != 1 && aiStyle == 87 && ai[0] == 0f`)
    // flips `ai[0] = 1f`, `ai[1] = 0f`, `netUpdate = true` BEFORE `AI()`
    // runs. The port's strike paths live in `npc.rs` (out of this module)
    // and arm the one-tick `just_hit` flag (`NPC.cs:82258`, cleared at the
    // update tail `:91755`), so the hook's write is folded here at the AI
    // head — still before every state arm, so on the strike tick the
    // state-1 arm's `ai[1]++` (`:37914`) is the only timer write and the
    // state-0 arm (`TargetClosest()` at `:37903`, the facing it sets)
    // never runs. c1132: when `npc.rs` grows the real hook, delete this
    // fold and the `just_hit` term in the state-0 wake below.
    if host && npc.just_hit && npc.ai[0] == 0.0 {
        npc.ai[0] = 1.0;
        npc.ai[1] = 0.0;
        npc.net_update = true;
    }
    // `:37884-37888` — the head.
    out.knock_back_resist = Some(knockback_scaled(0.2, env.difficulty));
    npc.dont_take_damage = false;
    out.dont_take_damage = false;
    out.no_tile_collide = false;
    out.no_gravity = false;
    out.reflects_projectiles = false;
    // `:37889-37900` — the dead-target bail. The C# indexes
    // `Main.player[this.target]` — an unset 255 slot is inactive
    // (dead false); the range check stands in for it.
    let target_dead = |n: &Npc| -> bool {
        n.target >= 0
            && (n.target as usize) < env.players.len()
            && env.players[n.target as usize].dead
    };
    if npc.ai[0] != 7.0 && target_dead(npc) {
        target_closest(npc, env.world, env.players, true, 87, env.ticker);
        if target_dead(npc) {
            npc.ai[0] = 7.0;
            npc.ai[1] = 0.0;
            npc.ai[2] = 0.0;
            npc.ai[3] = 0.0;
            npc.net_update = true;
        }
    }
    if npc.ai[0] == 0.0 {
        // `:37901-37911` — dormant.
        target_closest(npc, env.world, env.players, true, 87, env.ticker);
        let p = target_of(npc, env.players);
        let (pcx, pcy) = candidate_center(p);
        let (cx, cy) = npc.center();
        let len = sqrt_f32(pcx - cx, pcy - cy);
        // `:37905` — `Main.netMode != 1 && (...)`: a client never wakes.
        if host && (npc.vx != 0.0 || npc.vy > 100.0 || npc.just_hit || len < 80.0) {
            // `:37907-37909` — `ai[0] = 1f; ai[1] = 0f; netUpdate = true`.
            // The C# writes `ai[1] = 0` unconditionally; a `justHit` wake
            // was already flipped to state 1 at the AI head (the
            // `:82289-82294` hook fold above), so this arm only runs for
            // the velocity/proximity wakes (c1132).
            npc.ai[1] = 0.0;
            npc.ai[0] = 1.0;
            npc.net_update = true;
        }
    } else if npc.ai[0] == 1.0 {
        // `:37912-37921` — the awakening timer (`:37915` netMode gate: the
        // client still increments `ai[1]` but never advances to state 2).
        npc.ai[1] += 1.0;
        if host && npc.ai[1] > 36.0 {
            npc.ai[0] = 2.0;
            npc.ai[1] = 0.0;
            npc.net_update = true;
        }
    } else if npc.ai[0] == 2.0 {
        // `:37922-38002` — the hop cycle.
        {
            let p = target_of(npc, env.players);
            let (pcx, pcy) = candidate_center(p);
            let (cx, cy) = npc.center();
            // `:37925` — `Main.netMode != 1 &&` the >600 px bail.
            if host && sqrt_f32(pcx - cx, pcy - cy) > 600.0 {
                npc.ai[0] = 5.0;
                npc.ai[1] = 0.0;
                npc.ai[2] = 0.0;
                npc.ai[3] = 0.0;
                npc.net_update = true;
            }
        }
        if npc.vy == 0.0 {
            // `:37933-37959` — grounded.
            target_closest(npc, env.world, env.players, true, 87, env.ticker);
            npc.vx *= 0.85;
            npc.ai[1] += 1.0;
            let life_frac = npc.hp as f32 / npc.max_hp as f32;
            let num1226 = 15.0 + 30.0 * life_frac;
            let mut num1227 = 3.0 + 4.0 * (1.0 - life_frac);
            let mut num1228 = 4.0f32;
            let p = target_of(npc, env.players);
            if !can_hit_player(npc, env, p) {
                num1228 += 2.0;
            }
            // `:37945` — `Main.netMode != 1 && ai[1] > num1299`: a client
            // increments `ai[1]` (:37937) but never hops.
            if host && npc.ai[1] > num1226 {
                npc.ai[3] += 1.0;
                if npc.ai[3] >= 3.0 {
                    npc.ai[3] = 0.0;
                    num1228 *= 2.0;
                    num1227 /= 2.0;
                }
                npc.ai[1] = 0.0;
                npc.vy -= num1228;
                npc.vx = num1227 * npc.facing as f32;
                npc.net_update = true;
            }
        } else {
            // `:37960-37972` — airborne.
            out.knock_back_resist = Some(0.0);
            npc.vx *= 0.99;
            if npc.facing < 0 && npc.vx > -1.0 {
                npc.vx = -1.0;
            }
            if npc.facing > 0 && npc.vx < 1.0 {
                npc.vx = 1.0;
            }
        }
        npc.ai[2] += 1.0;
        // `:37974-38001` — the attack roll (>210 as f64, grounded,
        // `Main.netMode != 1`: no client draw, no state transition).
        if host && (npc.ai[2] as f64) > 210.0 && npc.vy == 0.0 {
            match env.rng.next_max(3) {
                0 => npc.ai[0] = 3.0,
                1 => {
                    npc.ai[0] = 4.0;
                    out.no_tile_collide = true;
                    npc.vy = -8.0;
                }
                2 => npc.ai[0] = 6.0,
                _ => npc.ai[0] = 2.0,
            }
            // `:37993-37996` — the get-fixed-world override.
            if env.tenth_anniversary && ty == 476 && npc.ai[0] == 3.0 && env.rng.next_max(2) == 0 {
                npc.ai[0] = 8.0;
            }
            npc.ai[1] = 0.0;
            npc.ai[2] = 0.0;
            npc.ai[3] = 0.0;
            npc.net_update = true;
        }
    } else if npc.ai[0] == 3.0 {
        // `:38003-38019` — the shell.
        npc.vx *= 0.85;
        npc.dont_take_damage = true;
        out.dont_take_damage = true;
        npc.ai[1] += 1.0;
        // `:38008` — `Main.netMode != 1 && ai[1] >= 180f`.
        if host && npc.ai[1] >= 180.0 {
            npc.ai[0] = 2.0;
            npc.ai[1] = 0.0;
            npc.net_update = true;
        }
        if env.expert {
            out.reflect_request = true;
            out.reflects_projectiles = true;
        }
    } else if npc.ai[0] == 4.0 {
        // `:38020-38069` — the leap.
        out.no_tile_collide = true;
        out.no_gravity = true;
        out.knock_back_resist = Some(0.0);
        npc.facing = if npc.vx < 0.0 { -1 } else { 1 };
        npc.sprite_dir = npc.facing;
        target_closest(npc, env.world, env.players, true, 87, env.ticker);
        let p = target_of(npc, env.players);
        let (pcx, pcy) = candidate_center(p);
        let (cx, cy) = npc.center();
        // `:38035-38037` — the hover point 350 above the player.
        let mut dx = pcx - cx;
        let mut dy = (pcy - 350.0) - cy;
        if npc.ai[2] == 1.0 {
            // `:38038-38053` — the dive latch's 6-tick steer.
            npc.ai[1] += 1.0;
            dx = pcx - cx;
            dy = pcy - cy;
            let (nx, ny) = normalize_xna(dx, dy);
            let (tx, ty2) = (nx * 8.0, ny * 8.0);
            npc.vx = (npc.vx * 4.0 + tx) / 5.0;
            npc.vy = (npc.vy * 4.0 + ty2) / 5.0;
            // `:38045` — `Main.netMode != 1 && ai[1] > 6f`.
            if host && npc.ai[1] > 6.0 {
                npc.ai[1] = 0.0;
                npc.ai[0] = 4.1;
                npc.ai[2] = 0.0;
                npc.vx = tx;
                npc.vy = ty2;
                npc.net_update = true;
            }
        } else if (cx - pcx).abs() < 40.0 && cy < pcy - 300.0 {
            // `:38054-38062` — the latch (`:38056` `if (Main.netMode != 1)`).
            if host {
                npc.ai[1] = 0.0;
                npc.ai[2] = 1.0;
                npc.net_update = true;
            }
        } else {
            // `:38063-38068` — the ×12 / 6-weight hover steer.
            let (nx, ny) = normalize_xna(dx, dy);
            npc.vx = (npc.vx * 5.0 + nx * 12.0) / 6.0;
            npc.vy = (npc.vy * 5.0 + ny * 12.0) / 6.0;
        }
    } else if npc.ai[0] == 4.1 {
        // `:38070-38104` — the fall.
        out.knock_back_resist = Some(0.0);
        let p = target_of(npc, env.players);
        if npc.ai[2] == 0.0 && can_hit_player(npc, env, p) && !solid_collision(npc, env.world) {
            npc.ai[2] = 1.0;
        }
        if npc.y + npc.size().1 >= p.y || npc.vy <= 0.0 {
            npc.ai[1] += 1.0;
            // `:38080` — `Main.netMode != 1 && ai[1] > 10f`.
            if host && npc.ai[1] > 10.0 {
                npc.ai[0] = 2.0;
                npc.ai[1] = 0.0;
                npc.ai[2] = 0.0;
                npc.ai[3] = 0.0;
                npc.net_update = true;
                if solid_collision(npc, env.world) {
                    npc.ai[0] = 5.0;
                }
            }
        } else if npc.ai[2] == 0.0 {
            out.no_tile_collide = true;
            out.no_gravity = true;
            out.knock_back_resist = Some(0.0);
        }
        npc.vy += 0.2;
        if npc.vy > 16.0 {
            npc.vy = 16.0;
        }
    } else if npc.ai[0] == 5.0 {
        // `:38105-38135` — the retreat.
        npc.facing = if npc.vx > 0.0 { 1 } else { -1 };
        npc.sprite_dir = npc.facing;
        out.no_tile_collide = true;
        out.no_gravity = true;
        out.knock_back_resist = Some(0.0);
        let p = target_of(npc, env.players);
        let (pcx, pcy) = candidate_center(p);
        let (cx, cy) = npc.center();
        let mut dx = pcx - cx;
        let mut dy = pcy - cy;
        dy -= 4.0;
        let len = sqrt_f32(dx, dy);
        // `:38121` — `Main.netMode != 1 && vector167.Length() < 200f &&`.
        if host && len < 200.0 && !solid_collision(npc, env.world) {
            npc.ai[0] = 2.0;
            npc.ai[1] = 0.0;
            npc.ai[2] = 0.0;
            npc.ai[3] = 0.0;
            npc.net_update = true;
        }
        // `:38129-38133` — normalize ONLY past 10 px (verbatim).
        if len > 10.0 {
            let (nx, ny) = normalize_xna(dx, dy);
            dx = nx * 10.0;
            dy = ny * 10.0;
        }
        npc.vx = (npc.vx * 4.0 + dx) / 5.0;
        npc.vy = (npc.vy * 4.0 + dy) / 5.0;
    } else if npc.ai[0] == 6.0 {
        // `:38136-38201` — the charge.
        out.knock_back_resist = Some(0.0);
        if npc.vy == 0.0 {
            target_closest(npc, env.world, env.players, true, 87, env.ticker);
            npc.vx *= 0.8;
            npc.ai[1] += 1.0;
            if npc.ai[1] > 5.0 {
                npc.ai[1] = 0.0;
                npc.vy -= 4.0;
                let p = target_of(npc, env.players);
                let p_bottom = p.y + p.height as f32;
                let (_, cy) = npc.center();
                // `:38148-38171` — the SIX stacked height kicks.
                if p_bottom < cy {
                    npc.vy -= 1.25;
                }
                if p_bottom < cy - 40.0 {
                    npc.vy -= 1.5;
                }
                if p_bottom < cy - 80.0 {
                    npc.vy -= 1.75;
                }
                if p_bottom < cy - 120.0 {
                    npc.vy -= 2.0;
                }
                if p_bottom < cy - 160.0 {
                    npc.vy -= 2.25;
                }
                if p_bottom < cy - 200.0 {
                    npc.vy -= 2.5;
                }
                // `:38172-38175` — the LOS-missed kick.
                if !can_hit_player(npc, env, p) {
                    npc.vy -= 2.0;
                }
                npc.vx = 12.0 * npc.facing as f32;
                npc.ai[2] += 1.0;
                npc.net_update = true;
            }
        } else {
            // `:38181-38192` — airborne.
            npc.vx *= 0.98;
            if npc.facing < 0 && npc.vx > -8.0 {
                npc.vx = -8.0;
            }
            if npc.facing > 0 && npc.vx < 8.0 {
                npc.vx = 8.0;
            }
        }
        // `:38193-38200` — 3 hops grounded → back to the hop cycle
        // (`Main.netMode != 1`).
        if host && npc.ai[2] >= 3.0 && npc.vy == 0.0 {
            npc.ai[0] = 2.0;
            npc.ai[1] = 0.0;
            npc.ai[2] = 0.0;
            npc.ai[3] = 0.0;
            npc.net_update = true;
        }
    } else if npc.ai[0] == 7.0 {
        // `:38202-38214` — the despawn fade. The C# writes the three
        // stats on the NPC itself (`:38204-38206`); the port's override
        // seams are those fields' spelling, so the writes land here and
        // cannot be dropped by a caller that ignores `despawn_stats`.
        npc.damage_override = Some(0);
        npc.hp = npc.max_hp;
        npc.defense_override = Some(9999);
        out.despawn_stats = true;
        out.no_tile_collide = true;
        npc.alpha = npc.alpha.saturating_add(7);
        npc.vx *= 0.98;
    } else if npc.ai[0] == 8.0 {
        // `:38215-38236` — the stuff cannon. `vx *= 0.85` and `ai[1]++` are
        // outside the gate; the exit / burst block is under `:38223`
        // `if (Main.netMode != 1)`.
        npc.vx *= 0.85;
        npc.ai[1] += 1.0;
        if host {
            if !env.tenth_anniversary || npc.ai[1] >= 180.0 {
                npc.ai[0] = 2.0;
                npc.ai[1] = 0.0;
                npc.net_update = true;
            } else if npc.ai[1] % 20.0 == 0.0 {
                // `AI_87_BigMimic_FireStuffCannonBurst` (`:45334-45341`).
                for _ in 0..10 {
                    let item = ITEMS_FOR_STUFF_CANNON[env.rng.next_max(50) as usize];
                    shoot_item(npc, env, item, &mut out);
                }
            }
        }
    }
    // `NPC.cs:94291-94294` — the fall-through-platform gate:
    // `if (aiStyle == 87 && Main.player[target].position.Y > position.Y +
    // (float)height) result = true;`. Evaluated AFTER the state arms
    // because `UpdateCollision()` calls it after `AI()` (`:93820`), so it
    // reads the target selected by the arm's last `TargetClosest()` (and
    // the post-AI feet). c1131.
    let ft = target_of(npc, env.players);
    out.fall_through = ft.y > npc.y + npc.size().1;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A 473-shaped NPC: no kind yet, so the fixture rides a
    /// placeholder with the C# box through `size_override` (the
    /// style86 apparition convention).
    fn mimic(x: f32, y: f32) -> Npc {
        let d = &BIG_MIMIC;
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

    fn env<'a>(
        w: &'a World,
        players: &'a [TargetCandidate],
        rng: &'a mut UnifiedRandom,
    ) -> Style87Env<'a> {
        Style87Env {
            world: w,
            players,
            ticker: 0,
            difficulty: 1.0,
            expert: false,
            tenth_anniversary: false,
            rng,
        }
    }

    /// `NPC.cs:14548-14561` — the grouped SetDefaults row, field by
    /// field; the 50-item cannon roster's bounds.
    #[test]
    fn w4_d32_s87_the_defaults_row_and_the_cannon_roster() {
        let d = &BIG_MIMIC;
        assert_eq!((d.width, d.height), (28, 44));
        assert_eq!(d.ai_style, 87);
        assert_eq!((d.damage, d.defense, d.life_max), (90, 34, 3500));
        assert_eq!(d.hit_sound, (3, 4), "SoundID.NPCHit4");
        assert_eq!(d.death_sound, (4, 6), "SoundID.NPCDeath6");
        assert_eq!(d.value, 30000.0);
        assert_eq!(d.knock_back_resist, 0.1);
        assert_eq!(d.rarity, 5);
        assert_eq!(ITEMS_FOR_STUFF_CANNON.len(), 50);
        assert_eq!(ITEMS_FOR_STUFF_CANNON[0], 2);
        assert_eq!(ITEMS_FOR_STUFF_CANNON[49], 412);
    }

    /// `:37884-37888` — the head: the scaled 0.2 kb, the four flag
    /// resets, every tick.
    #[test]
    fn w4_d32_s87_the_head_resets_the_flags_and_scales_the_kb() {
        let w = air();
        let players = [cand(2000.0, 2000.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 9.0; // no state arm
        n.dont_take_damage = true;
        let mut e = env(&w, &players, &mut rng);
        let out = style87_step(&mut n, 473, &mut e);
        assert_eq!(out.knock_back_resist, Some(0.2));
        assert!(!out.no_tile_collide);
        assert!(!out.no_gravity);
        assert!(!n.dont_take_damage);
        assert!(!out.reflects_projectiles);
        // The Master curve: 0.2 × 0.8.
        e.difficulty = 3.0;
        let out = style87_step(&mut n, 473, &mut e);
        assert_eq!(out.knock_back_resist, Some(0.2 * 0.8));
    }

    /// `:37889-37900` — a dead target (even after the retarget)
    /// latches state 7 with ai[1..3] zeroed.
    #[test]
    fn w4_d32_s87_the_dead_target_latches_the_despawn_state() {
        let w = air();
        let mut dead = cand(200.0, 100.0);
        dead.dead = true;
        let players = [dead];
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.ai = [2.0, 5.0, 6.0, 1.0];
        n.target = 0; // the dead slot-0 player (the C# gate reads it)
        let mut e = env(&w, &players, &mut rng);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 7.0);
        assert_eq!((n.ai[1], n.ai[2], n.ai[3]), (0.0, 0.0, 0.0));
        assert!(n.net_update);
        // State 7 itself: the fade + the direct stat writes (`NPC.cs:38204-38206`).
        n.alpha = 250;
        n.vx = 10.0;
        n.hp = 1;
        n.damage_override = None;
        n.defense_override = None;
        let out = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.alpha, 255, "the +7 fade caps at 255");
        assert_eq!(n.vx, 10.0 * 0.98);
        assert_eq!(n.hp, n.max_hp, "life = lifeMax");
        assert_eq!(n.damage_override, Some(0), "damage = 0");
        assert_eq!(n.defense_override, Some(9999), "defense = 9999");
        assert!(out.despawn_stats);
        assert!(out.no_tile_collide);
    }

    /// `:37901-37921` — the dormant wake (the 80-px proximity arm)
    /// and the 36-tick awakening timer.
    #[test]
    fn w4_d32_s87_the_dormant_wake_and_the_36_tick_timer() {
        let w = air();
        let players = [cand(140.0, 100.0)]; // within 80 px of the centre
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        let mut e = env(&w, &players, &mut rng);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.ai[1], 0.0, "the state-0 arm writes ai[1] = 0 (:37908)");
        for _ in 0..36 {
            let _ = style87_step(&mut n, 473, &mut e);
        }
        assert_eq!(n.ai[0], 1.0, "36 ticks is not > 36");
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 2.0);
        assert_eq!(n.ai[1], 0.0);
    }

    /// `:37938-37957` — the life-scaled hop: at FULL life the wait is
    /// 45 and the speed 3; every 3rd hop doubles the jump (4 → 8) and
    /// halves the speed (3 → 1.5).
    #[test]
    fn w4_d32_s87_the_hop_wait_and_the_every_third_double_jump() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 2.0;
        n.ai[1] = 45.0; // the next grounded tick hops
        let mut e = env(&w, &players, &mut rng);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.vy, -4.0, "the base jump (LOS clear in air world)");
        assert_eq!(n.vx, 3.0 * n.facing as f32);
        assert_eq!(n.ai[3], 1.0);
        // Hops 2 and 3: the third doubles.
        for hop in 2..=3 {
            n.vy = 0.0;
            n.ai[1] = 45.0;
            let _ = style87_step(&mut n, 473, &mut e);
            if hop == 3 {
                assert_eq!(n.vy, -8.0, "the every-3rd double jump");
                assert_eq!(n.vx, 1.5 * n.facing as f32, "the halved speed");
                assert_eq!(n.ai[3], 0.0, "the cycle resets");
            }
        }
    }

    /// `:37974-38001` — the attack roll consumes exactly ONE Next(3)
    /// (no get-fixed-world override on a non-476); the mirrored
    /// oracle pins the stream.
    #[test]
    fn w4_d32_s87_the_attack_roll_draws_one_next3() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(87);
        let mut oracle = UnifiedRandom::new(87);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 2.0;
        n.ai[2] = 210.0; // the bump makes 211 > 210
        let mut e = env(&w, &players, &mut rng);
        let _ = style87_step(&mut n, 473, &mut e);
        let roll = oracle.next_max(3);
        assert_eq!(rng.peek(), oracle.peek(), "exactly one draw");
        let expect = match roll {
            0 => 3.0,
            1 => 4.0,
            _ => 6.0,
        };
        assert_eq!(n.ai[0], expect);
        assert_eq!((n.ai[1], n.ai[2], n.ai[3]), (0.0, 0.0, 0.0));
    }

    /// `:37993-37996` — the get-fixed-world override: type 476 +
    /// roll 0 draws the SECOND Next(2); a non-476 never draws it.
    #[test]
    fn w4_d32_s87_the_getfixed_override_is_476_only() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        // Find a seed whose Next(3) is 0 (the shell roll).
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(3) != 0 {
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut oracle = UnifiedRandom::new(seed);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 2.0;
        n.ai[2] = 210.0;
        let mut e = env(&w, &players, &mut rng);
        e.tenth_anniversary = true;
        let _ = style87_step(&mut n, 476, &mut e);
        oracle.next_max(3);
        let flip = oracle.next_max(2);
        assert_eq!(rng.peek(), oracle.peek(), "the override draws Next(2)");
        assert_eq!(n.ai[0], if flip == 0 { 8.0 } else { 3.0 });
        // A non-476 type with the same get-fixed-world gate and shell roll
        // never draws the second Next(2) (`NPC.cs:37993`, the `type == 476`).
        for ty in [473, 474, 475] {
            let mut rng = UnifiedRandom::new(seed);
            let mut oracle = UnifiedRandom::new(seed);
            let mut n = mimic(100.0, 100.0);
            n.ai[0] = 2.0;
            n.ai[2] = 210.0;
            let mut e = env(&w, &players, &mut rng);
            e.tenth_anniversary = true;
            let _ = style87_step(&mut n, ty, &mut e);
            assert_eq!(oracle.next_max(3), 0, "the seed's shell roll");
            assert_eq!(n.ai[0], 3.0, "type {ty}: no get-fixed override");
            assert_eq!(
                rng.peek(),
                oracle.peek(),
                "type {ty}: exactly one Next(3), no Next(2)"
            );
        }
    }

    /// `:38003-38019` — the shell: dontTakeDamage, the 180-tick
    /// timer, the expert-only reflection request.
    #[test]
    fn w4_d32_s87_the_shell_reflects_only_in_expert() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 3.0;
        n.vx = 10.0;
        let mut e = env(&w, &players, &mut rng);
        let out = style87_step(&mut n, 473, &mut e);
        assert!(n.dont_take_damage);
        assert_eq!(n.vx, 8.5);
        assert!(!out.reflect_request, "classic: no reflection");
        e.expert = true;
        let out = style87_step(&mut n, 473, &mut e);
        assert!(out.reflect_request);
        assert!(out.reflects_projectiles);
        n.ai[1] = 179.0;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 2.0, "the 180th tick exits the shell");
    }

    /// `:38215-38236` + `:45334-45360` — the state-8 burst: every 20
    /// ticks, 10 shots × 6 draws (the item roll + speed + 2 aim + 2
    /// velocity jitters); the mirrored oracle replays the sequence
    /// and the requests carry the rolled items.
    #[test]
    fn w4_d32_s87_the_cannon_burst_draws_ten_times_six() {
        let w = air();
        let players = [cand(300.0, 400.0)];
        let mut rng = UnifiedRandom::new(476);
        let mut oracle = UnifiedRandom::new(476);
        let mut n = mimic(100.0, 100.0);
        n.target = 0; // `Main.player[target]` — the live slot the aim reads
        n.ai[0] = 8.0;
        n.ai[1] = 19.0; // the bump makes 20 → the burst
        let mut e = env(&w, &players, &mut rng);
        e.tenth_anniversary = true;
        let out = style87_step(&mut n, 476, &mut e);
        assert_eq!(out.stuff_cannon_items.len(), 10);
        for shot in &out.stuff_cannon_items {
            let item = ITEMS_FOR_STUFF_CANNON[oracle.next_max(50) as usize];
            // `NPC.cs:45346-45358` — speed, aim jitter (x, y), velocity
            // jitter (x, y), in that draw order.
            let speed = oracle.next_range(10, 26) as f32;
            let ax = oracle.next_range(-50, 51) as f32;
            let ay = oracle.next_range(-50, 51) as f32;
            let jx = oracle.next_range(-50, 51) as f32;
            let jy = oracle.next_range(-50, 51) as f32;
            // The C# aim maths: `Center - (0, 120)` from the NPC centre.
            let (cx, cy) = (100.0f32 + 28.0 / 2.0, 100.0f32 + 44.0 / 2.0);
            let (pcx, pcy) = (300.0f32 + 20.0 / 2.0, 400.0f32 + 42.0 / 2.0);
            let mut n2 = pcx - cx;
            let mut n3 = (pcy - 120.0) - cy;
            n2 += ax * 0.1;
            n3 += ay * 0.1;
            let n4 = speed / sqrt_f32(n2, n3);
            n2 = n2 * n4;
            n3 = n3 * n4;
            n2 += jx * 0.1;
            n3 += jy * 0.1;
            assert_eq!(shot.item_type, item, "the rolled roster item");
            assert_eq!((shot.x, shot.y, shot.width, shot.height), (100, 100, 28, 44));
            assert_eq!(shot.vx, n2, "the aimed + jittered X velocity");
            assert_eq!(shot.vy, n3, "the aimed + jittered Y velocity");
        }
        assert_eq!(e.rng.peek(), oracle.peek(), "the 60-draw burst order");
        // The 180-tick exit (get-fixed-world keeps firing until then).
        n.ai[1] = 179.0;
        let out = style87_step(&mut n, 476, &mut e);
        assert_eq!(n.ai[0], 2.0);
        assert!(out.stuff_cannon_items.is_empty());
    }

    /// `:38136-38179` — the charge hop: the six stacked height kicks
    /// fire when the player's bottom is 200+ px above the centre
    /// (−4 −1.25 −1.5 −1.75 −2 −2.25 −2.5 = −15.25), vx = 12·direction.
    #[test]
    fn w4_d32_s87_the_charge_hop_stacks_the_six_height_kicks() {
        let w = air();
        // The player far ABOVE: bottom (y+42) < cy−200.
        let players = [cand(300.0, -400.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 6.0;
        n.ai[1] = 5.0; // the next grounded tick hops
        let mut e = env(&w, &players, &mut rng);
        let _ = style87_step(&mut n, 473, &mut e);
        // cy = 122; p_bottom = −358 < 122−200 = −78 → all six fire.
        // LOS in the air world is clear → no extra −2.
        assert_eq!(n.vy, -15.25);
        assert_eq!(n.vx, 12.0 * n.facing as f32);
        assert_eq!(n.ai[2], 1.0);
    }

    /// c1131 — `Collision_DecideFallThroughPlatforms`'s aiStyle-87 rule
    /// (`NPC.cs:94291-94294`) runs AFTER `AI()` (`UpdateCollision`,
    /// `:93820`), so `fall_through` reads the target the arm's last
    /// `TargetClosest()` selected, not the pre-AI `npc.target`.
    #[test]
    fn c1131_fall_through_reads_the_post_ai_target() {
        let w = air();
        let mut rng = UnifiedRandom::new(7);
        // Case A: pre target (slot 0) stands below the feet (true); the
        // state-0 arm retargets to the nearer slot 1 ABOVE the feet.
        {
            let players = [cand(300.0, 500.0), cand(120.0, 100.0)];
            let mut n = mimic(100.0, 100.0); // box 28x44; feet = y + 44 = 144
            n.target = 0;
            n.ai[0] = 0.0;
            let mut e = env(&w, &players, &mut rng);
            let out = style87_step(&mut n, 473, &mut e);
            assert_eq!(n.target, 1, "state-0 TargetClosest picked the closer slot");
            assert_eq!(n.ai[0], 1.0, "proximity wake < 80 px");
            assert!(!out.fall_through, "slot 1 y = 100 is above the feet (144)");
        }
        // Case B: pre target (slot 0) is above (false); the retarget picks
        // slot 1, whose position.Y = 150 is below the feet (> 144).
        {
            let players = [cand(200.0, 100.0), cand(125.0, 150.0)];
            let mut n = mimic(100.0, 100.0);
            n.target = 0;
            let mut e = env(&w, &players, &mut rng);
            let out = style87_step(&mut n, 473, &mut e);
            assert_eq!(n.target, 1);
            assert!(out.fall_through, "slot 1 y = 150 > 144 (post-AI target)");
        }
    }

    /// c1132 — `StrikeNPC_Inner`'s aiStyle-87 hook (`NPC.cs:82289-82294`)
    /// flips `ai[0] = 1`, `ai[1] = 0`, `netUpdate` BEFORE `AI()`: on the
    /// strike tick the state-1 arm's `ai[1]++` gives 1 and the state-0
    /// arm's `TargetClosest()`/facing (`:37903`) never runs.
    #[test]
    fn c1132_just_hit_wake_skips_the_state0_target_closest() {
        let w = air();
        let players = [cand(4000.0, 100.0)]; // far: no proximity wake
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0); // Npc::new: target 255, facing 1
        n.facing = -1;
        n.direction_y = -1;
        n.sprite_dir = -1;
        n.ai = [0.0, 0.0, 0.0, 0.0];
        n.just_hit = true;
        let mut e = env(&w, &players, &mut rng);
        let out = style87_step(&mut n, 473, &mut e);
        // The hook fold set ai[0] = 1 / ai[1] = 0 at the head; state 1's
        // ++ is the only timer write on this tick (`:37914`).
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.ai[1], 1.0, "state-1 arm's ++ after the hook's ai[1] = 0");
        assert!(n.net_update);
        // No state-0 TargetClosest side effects: target stays the 255
        // sentinel, facing/direction_y/sprite_dir/target_set_frame keep.
        assert_eq!(n.target, 255, "state-0 TargetClosest (:37903) did not run");
        assert_eq!(n.facing, -1);
        assert_eq!(n.direction_y, -1);
        assert_eq!(n.sprite_dir, -1);
        assert_eq!(n.target_set_frame, 0);
        assert!(!out.fall_through, "target 255 reads NO_TARGET (y = 0, above the feet)");
        // Next tick: the timer keeps growing (1 -> 2), no re-wake arm.
        n.just_hit = false;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.ai[1], 2.0);
    }

    /// The state machine's zero-draw census: the hop/leap/charge
    /// states away from the attack-roll threshold consume NO
    /// `Main.rand` (TargetClosest/CanHit/steers are deterministic).
    #[test]
    fn w4_d32_s87_the_states_away_from_the_roll_draw_nothing() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(87);
        let mut n = mimic(100.0, 100.0);
        n.ai[0] = 2.0;
        let mut e = env(&w, &players, &mut rng);
        for _ in 0..200 {
            let _ = style87_step(&mut n, 473, &mut e);
            n.vy = 0.0; // stay grounded, ai[2] never passes 210
            n.ai[2] = 0.0;
        }
        assert_eq!(rng.peek(), UnifiedRandom::new(87).peek(), "no draws");
    }

    /// Audit 5 c0324 — `Main.netMode != 1` gates of aiStyle 87 read the
    /// NPC's stamped `NpcBuffs::net_mode` mirror: a client (`1`) skips the
    /// host-only RNG rolls, state transitions and stuff-cannon requests
    /// while still running the deterministic motion; the host (`0`) runs
    /// the same states verbatim.
    #[test]
    fn a5_c0324_style87_client_skips_host_only_gates() {
        let w = air();
        let players = [cand(300.0, 100.0)];

        // State 2: the attack roll (`:37974`) — client: no Next(3), no state
        // change; host: one draw and a new state.
        let mut rng_c = UnifiedRandom::new(87);
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 2.0;
        n.ai[2] = 210.0;
        n.target = 0;
        let mut e = env(&w, &players, &mut rng_c);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(rng_c.peek(), UnifiedRandom::new(87).peek(), "client: no attack roll draw");
        assert_eq!(n.ai[0], 2.0, "client: state stays 2");
        assert_eq!(n.ai[2], 211.0, "client: ai[2]++ still runs (:37973)");
        let mut rng_h = UnifiedRandom::new(87);
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 2.0;
        nh.ai[2] = 210.0;
        nh.target = 0;
        let mut eh = env(&w, &players, &mut rng_h);
        let _ = style87_step(&mut nh, 473, &mut eh);
        assert_ne!(rng_h.peek(), UnifiedRandom::new(87).peek(), "host: the attack roll draws");
        assert_ne!(nh.ai[0], 2.0, "host: the roll picks the next state");

        // State 2 hop (`:37945`): client increments ai[1] but never hops.
        let mut rng_c = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 2.0;
        n.ai[1] = 45.0; // next grounded tick would hop
        n.target = 0;
        let mut e = env(&w, &players, &mut rng_c);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[1], 46.0, "client: hop timer keeps counting");
        assert_eq!(n.vy, 0.0, "client: no hop velocity");
        assert_eq!(n.ai[3], 0.0, "client: no hop-cycle bump");

        // State 1 (`:37915`): client timer never advances to state 2.
        let mut rng = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 1.0;
        n.ai[1] = 36.0;
        let mut e = env(&w, &players, &mut rng);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!((n.ai[0], n.ai[1]), (1.0, 37.0), "client: state 1 holds");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 1.0;
        nh.ai[1] = 36.0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!((nh.ai[0], nh.ai[1]), (2.0, 0.0), "host: advances to state 2");

        // State 0 wake (`:37905`): client never wakes on motion.
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.vx = 1.0;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 0.0, "client: dormant wake gated");
        let mut nh = mimic(100.0, 100.0);
        nh.vx = 1.0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!(nh.ai[0], 1.0, "host: wakes on motion");

        // State 3 shell timer (`:38008`): client stays in the shell.
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 3.0;
        n.ai[1] = 179.0;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!((n.ai[0], n.ai[1]), (3.0, 180.0), "client: shell holds");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 3.0;
        nh.ai[1] = 179.0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!(nh.ai[0], 2.0, "host: shell exits after 180");

        // State 4 dive (`:38045`): client bumps ai[1] but never enters 4.1.
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 4.0;
        n.ai[1] = 6.0;
        n.ai[2] = 1.0;
        n.target = 0;
        n.vx = 5.0;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!((n.ai[0], n.ai[1], n.ai[2]), (4.0, 7.0, 1.0), "client: dive holds");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 4.0;
        nh.ai[1] = 6.0;
        nh.ai[2] = 1.0;
        nh.target = 0;
        nh.vx = 5.0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!((nh.ai[0], nh.ai[1], nh.ai[2]), (4.1, 0.0, 0.0), "host: enters 4.1");

        // State 4 latch (`:38056`): client does not set the dive latch. The
        // mimic centre is (114, 122); the player centre (110, 471) is within
        // 40 px in X and more than 300 px below.
        let below = [cand(100.0, 450.0)];
        let mut rng_l = UnifiedRandom::new(7);
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 4.0;
        n.ai[2] = 0.0;
        n.target = 0;
        let mut e2 = env(&w, &below, &mut rng_l);
        let _ = style87_step(&mut n, 473, &mut e2);
        assert_eq!(n.ai[2], 0.0, "client: dive latch gated");
        assert_eq!(n.ai[1], 0.0, "client: latch timer untouched");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 4.0;
        nh.ai[2] = 0.0;
        nh.target = 0;
        let _ = style87_step(&mut nh, 473, &mut e2);
        assert_eq!(nh.ai[2], 1.0, "host: the dive latch arms");

        // State 4.1 timer (`:38080`): client stays in 4.1.
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 4.1;
        n.ai[1] = 10.0;
        n.ai[2] = 1.0;
        n.vy = 1.0;
        n.target = 0;
        let mut e = env(&w, &players, &mut rng_c);
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!((n.ai[0], n.ai[1]), (4.1, 11.0), "client: 4.1 holds");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 4.1;
        nh.ai[1] = 10.0;
        nh.ai[2] = 1.0;
        nh.vy = 1.0;
        nh.target = 0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!(nh.ai[0], 2.0, "host: 4.1 exits to state 2");

        // State 5 retreat (`:38121`): client stays in 5.
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 5.0;
        n.target = 0;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!(n.ai[0], 5.0, "client: retreat exit gated");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 5.0;
        nh.target = 0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!(nh.ai[0], 2.0, "host: retreat exits to state 2");

        // State 6 exit (`:38193`): client stays in 6 after 3 hops.
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 6.0;
        n.ai[1] = 0.0;
        n.ai[2] = 3.0;
        n.vy = 0.0;
        n.target = 0;
        let _ = style87_step(&mut n, 473, &mut e);
        assert_eq!((n.ai[0], n.ai[2]), (6.0, 3.0), "client: charge exit gated");
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 6.0;
        nh.ai[1] = 0.0;
        nh.ai[2] = 3.0;
        nh.vy = 0.0;
        nh.target = 0;
        let _ = style87_step(&mut nh, 473, &mut e);
        assert_eq!(nh.ai[0], 2.0, "host: 3 hops exit to state 2");

        // State 8 stuff cannon (`:38223`): client advances the timer/damps
        // vx but fires nothing and draws nothing; host fires 10 × 6 draws.
        let mut rng_c = UnifiedRandom::new(476);
        let mut n = mimic(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 8.0;
        n.ai[1] = 19.0;
        n.vx = 2.0;
        n.target = 0;
        let mut ec = env(&w, &players, &mut rng_c);
        ec.tenth_anniversary = true;
        let out = style87_step(&mut n, 476, &mut ec);
        assert_eq!(n.vx, 2.0 * 0.85, "client: vx damp still runs (:38221)");
        assert_eq!(n.ai[1], 20.0, "client: ai[1]++ still runs (:38222)");
        assert_eq!(n.ai[0], 8.0, "client: cannon block gated");
        assert!(out.stuff_cannon_items.is_empty(), "client: no item spawns");
        assert_eq!(rng_c.peek(), UnifiedRandom::new(476).peek(), "client: no cannon draws");
        let mut rng_h = UnifiedRandom::new(476);
        let mut nh = mimic(100.0, 100.0);
        nh.ai[0] = 8.0;
        nh.ai[1] = 19.0;
        nh.vx = 2.0;
        nh.target = 0;
        let mut eh = env(&w, &players, &mut rng_h);
        eh.tenth_anniversary = true;
        let out = style87_step(&mut nh, 476, &mut eh);
        assert_eq!(out.stuff_cannon_items.len(), 10, "host: the burst fires");
        assert_ne!(rng_h.peek(), UnifiedRandom::new(476).peek(), "host: the burst draws");
    }
}
