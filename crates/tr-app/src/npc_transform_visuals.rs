//! W4-c10 sweep — `NPC.TransformVisuals(int oldType, int newType)`
//! (`NPC.cs:81943-82013`), the visuals half of `NPC.Transform`
//! (`:82116` calls it after the SetDefaults swap + the ai overrides).
//! The body is censused in the C# draw order (the dust/gore BODIES are
//! the documented visual skip, the `npc_ai_empress.rs::new_dust_draws`
//! convention) and returns the one sound cue as an intent (the
//! `wants_sound` pattern).
//!
//! POOL PRESSURE: [`transform_visuals`] is the pool-less entry — it
//! assumes the census's empty pool and so rolls ONLY the six
//! default-block draws (`Dust.cs:177-197`).
//! [`transform_visuals_with_pressure`] models the pressure bands when
//! handed the live pool slot; [`transform_visuals_with_pool`] additionally
//! runs the allocator's first gate, the off-screen 10×10-box cull
//! (`:102-108`), when handed a [`DustSpawn`]. `Dust.NewDust` scans from the
//! first inactive slot and rolls ONE pressure-band draw there
//! (`Dust.cs:102-155`) — `Next(4)`/`Next(3)`/`Next(2)`/`Next(4)`/
//! `Next(5)` above the 0.9/0.8/0.7/0.6/0.5 fractions of
//! `Main.maxDustToDraw` — and a refusal returns 6000 BEFORE the six
//! internals. The caller's post-spawn draws still run on a refusal
//! (`:81961`/`:81983-81985`), so only the six are skipped. This is the
//! band block `tr_core::particles::DustPool::new_dust` already ports
//! (`particles.rs:574-651`).
//!
//! LIVE WIRING (W4-c10 live, a04-s412): the live `npc.rs` call sites are
//! wired. The three dust-producing transforms call
//! [`transform_visuals_live`] — the stardust growth 406→405
//! (`npc.rs::update_stardust_cell`), the larva 428→427
//! (`npc.rs::update_vortex_headcrab`) and the hornet 427→426
//! (`npc.rs::update_vortex_alien`) — and the vampire 158↔159 flip calls it
//! from the sim's `wants_transform` drain (`world_sim/npcs.rs::update_npcs`,
//! A02-0017, its `Item8` cue played first) — which spawns the real dust/gore
//! BODIES through `DustPool::new_dust` / `GorePool::new_gore`, so the
//! `Dust.NewDust` guards (`Dust.cs:77-101`), the off-screen 10×10 cull
//! (`:102-108`), the pressure bands (`:121-155`), the low-slot
//! `dCount = 0` reset (`:156-159`) and `Gore.NewGore`'s refusal paths
//! (`Gore.cs:1362-1394`) all run live. The two waterfowl sites
//! (`npc.rs::ai_068_waterfowl` landing, `npc.rs::waterfowl_walker_step`
//! takeoff) match no arm and stay on the pool-less [`transform_visuals`]
//! (zero draws either way); the stardust witness test is
//! `npc.rs::tests::w4_c10_final_the_stardust_growth_flip_draws_the_ring`.
//! Citations name the `npc.rs` symbols (not pinned line numbers: `npc.rs`
//! is edited concurrently and the old 14129/25159/28528/30955/31073/59699
//! numbers were stale). [`transform_visuals`],
//! [`transform_visuals_with_pressure`] and [`transform_visuals_with_pool`]
//! remain the draw-order CENSUS for the module witnesses (empty pool,
//! guards clear); the live path keeps the same `Main.rand` order.
//!
//! THE WATERFOWL VERDICT (the W4-c10 census): NONE of the eight
//! waterfowl transform pairs — the dry landing's 363→362 / 365→364 /
//! 603→602 / 609→608 (`NPC.cs:35123`) and the takeoff's 362→363 /
//! 364→365 / 602→603 / 608→609 (`:53795`) — matches ANY arm below.
//! The takeoff/landing transforms are VISUALLY SILENT: zero draws,
//! zero cues. The `netOffset` add/subtract pair (`:81945`/`:82012`)
//! brackets the whole body but is zero on the host/single-player
//! (the port's `net_offset` doc, `npc.rs`), so it folds to a no-op.
//!
//! The five arms (the C#'s exact structure — the first three are an
//! if/else-if chain, the last two are INDEPENDENT ifs, `:81988`/
//! `:82000`; no pair matches two arms, so the distinction is
//! unreachable but kept):
//! * 158↔159 (VampireBat↔Vampire, `:81946-81955`): `SoundID.Item8`
//!   at `base.position` + THREE gore-99 spawns at (x, y−10),
//!   (x, y+h/2−10), (x, y+h−10) — the INTEGER `base.height / 2`
//!   (`(float)(base.height / 2)`), each `velocity *= 0.3`. Per gore
//!   `Gore.NewGore` draws its two kicks: `Next(10, 31)` Y then
//!   `Next(-20, 21)` X (`Gore.cs:1401-1402`; `ChildSafety.Disabled`
//!   is true, `GameContent/ChildSafety.cs:15`, so the dangerous-gore re-roll
//!   never fires). SIX draws + the cue. Both kinds are live roster
//!   (W4-g8); WIRED (A02-0017): the sim's `wants_transform` drain
//!   (`world_sim/npcs.rs::update_npcs`) plays `Item8` first (gate +
//!   one `Next(-6, 7)` pitch roll, `LegacySoundPlayer.cs:632`) and then
//!   runs [`transform_visuals_live`] over the live `Main.gore` pool.
//! * 478→479 (MothronEgg→MothronSpawn, `:81956-81969`): THIRTY
//!   dust-238 (`NewDust(position, w, h, 238, 0, -2)` — six internal
//!   draws each, `Dust.cs:177-182`/`:197`; 238 matches no type arm
//!   `:895-2404`) each followed by the `Next(2)` noGravity gate; then
//!   FOUR gores 684/685/686/684+`Next(3)` — the last's `Next(3)` is
//!   an ARGUMENT, drawn BEFORE that gore's two kicks. 30×7 + 3×2 +
//!   (1+2) = 219 draws. Neither kind is ported.
//! * 406→405 (StardustCellSmall→Big, `:81971-81987`): the count
//!   `Next(10, 21)` (`:81973`) then the angle `NextFloat` (`:81974`);
//!   per dust: `NewDust(Center, 0, 0, 229)` (w/h clamp to 5 → six
//!   internals) THEN the scale `NextFloat` (`:81983`) THEN the
//!   fadeIn `NextFloat` (`:81985`) — the position/velocity writes
//!   between them draw nothing. 2 + count×8 draws. Both kinds ARE
//!   ported; WIRED (W4-c10 final): `update_stardust_cell`'s growth
//!   flip calls the census at the C# position (after the kind swap).
//! * 428→427 (VortexLarva→VortexHornet, `:81988-81998`): TWENTY
//!   dust, each `Utils.SelectRandom(Main.rand, 229, 240)` =
//!   `Next(2)` (`Utils.cs:2620-2623`, drawn as the NewDust type
//!   ARGUMENT, before the six internals) then the scale `NextFloat`
//!   (`:81995`). 20×8 = 160 draws. Ported as VortexHeadcrab→
//!   VortexAlien; WIRED (W4-c10 final): `update_vortex_headcrab`'s
//!   metamorphosis flip calls the census.
//! * 427→426 (VortexHornet→VortexHornetQueen, `:82000-82011`):
//!   THIRTY dust, each `SelectRandom(Main.rand, 229, 240, 240)` =
//!   `Next(3)` then six internals then the scale `NextFloat`
//!   (`:82007`). 30×8 = 240 draws. Ported as VortexAlien→
//!   VortexHunter; WIRED (W4-c10 final): `update_vortex_alien`'s
//!   metamorphosis flip calls the census.
//!
//! ACTIVATION CONTRACT (W4-c10 final, the per-kind flip-site census):
//! the three PORTED pairs above are wired at their in-place kind
//! flips (`npc.rs`); the 158↔159 pair (VampireBat/Vampire — both live
//! roster since W4-g8) is wired at the sim's `wants_transform` drain
//! (`world_sim/npcs.rs::update_npcs`, A02-0017): the drain plays the
//! arm's `SoundID.Item8` cue inline BEFORE the gore rolls (C# plays the
//! sound first, `:81948`) and then calls [`transform_visuals_live`]
//! with the NEW type's SetDefaults box. 478→479 (MothronEgg/MothronSpawn)
//! is handled in-place by `npc_ai_style89` (`research/273` §3, the
//! hatch-gore arm); its census arm here stays module-ready.
//!
//! CODE-ONLY MODE (W4-c10 sweep): the witnesses at the bottom are
//! WRITTEN NOT RUN; every expected count is hand-derived from the
//! cited lines.
#![allow(dead_code)] // the mothron census arm awaits its lane's kind (the activation contract above)

use glam::Vec2;
use tr_core::gore::{GorePool, GORE_SLOTS};
use tr_core::particles::{Color, DustPool, SpawnCtx, DUST_SENTINEL};
use tr_core::{UnifiedRandom, World};

/// The cue `TransformVisuals` plays: `SoundID.Item8` =
/// `LegacySoundStyle(2, 8)` at `base.position` (the 158↔159 arm,
/// `:81948`). The live caller plays it inline AHEAD of the gore rolls
/// (C# plays the sound first, so its pitch roll precedes the six kicks);
/// the returned value is the cue token the census witnesses compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformCue {
    Item8,
}

/// The live `DustPool` state that `Dust.NewDust`'s pressure bands key on
/// (`Dust.cs:121-155`). `first_free_slot` is the first inactive index
/// the allocator's scan reaches (the C# `i`); `max_dust_to_draw` is
/// `Main.maxDustToDraw`. The pool must not spawn between a transform's
/// dust calls while the band cursor is threaded through — the C# loop is
/// synchronous, so the admitted slots stay consecutive.
///
/// This is the BAND-only stamp (the shape the lacewing seam shares). The
/// allocator's first gate — the off-screen cull (`Dust.cs:102-108`) — rides
/// separately as [`DustSpawn`], so callers that know the live screen pass it
/// to [`transform_visuals_with_pool`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DustPressure {
    /// `Dust.cs:110-116` — the scanned slot `i`.
    pub first_free_slot: usize,
    /// `Main.maxDustToDraw` (`Dust.cs:121` passim).
    pub max_dust_to_draw: i32,
}

/// The `Dust.NewDust` off-screen gate inputs (`Dust.cs:102-108`): the live
/// `Main.screenPosition` / `Main.screenWidth` / `Main.screenHeight`, the
/// pool's `Dust.dCount` and the calling NPC's `position`. Each dust call
/// adds its own box origin on top of `position` — `Center` for the
/// stardust arm (`NPC.cs:81978`), plain `position` for the mothron/vortex
/// arms (`:81960`/`:81993`/`:82005`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DustSpawn {
    /// The calling NPC's `position` (`Dust.cs:104` box origin, arm-relative).
    pub position_x: f32,
    pub position_y: f32,
    /// `Main.screenPosition.X/Y` — the UNSCALED world-px top-left.
    pub screen_x: i32,
    pub screen_y: i32,
    /// `Main.screenWidth/Height` — the unscaled screen box.
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Dust.dCount` — the live pool-pressure fraction (`:102`). The
    /// low-slot admission arm clears it to 0 (`:156-159`).
    pub d_count: f32,
}

impl DustSpawn {
    /// `Dust.cs:102-108` — `Rectangle.Intersects` of the spawn's 10×10 box
    /// (`value`, `:104`) against the screen rect inflated by
    /// `num = (int)(400f * (1f - dCount))` (`:102-103`). XNA's
    /// `Intersects` is STRICT on all four edges.
    fn admits(&self, box_x: f32, box_y: f32) -> bool {
        let num = (400.0f32 * (1.0 - self.d_count)) as i32; // `:102` `(int)`
        let left = self.screen_x - num;
        let top = self.screen_y - num;
        let right = left + self.screen_width + num * 2;
        let bottom = top + self.screen_height + num * 2;
        let bx = box_x as i32; // `:104` `(int)Position.X`
        let by = box_y as i32; // `:104` `(int)Position.Y`
        bx < right && left < bx + 10 && by < bottom && top < by + 10 // `:105`
    }
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`,
/// `:197`) — the `npc_ai_empress.rs::new_dust_draws` shape, kept
/// local so that file stays byte-identical this round. Callers that
/// know the pool's occupancy go through [`census_new_dust`], which rolls
/// the pressure band first (`Dust.cs:121-155`).
fn new_dust_draws(rng: &mut UnifiedRandom, width: i32, height: i32) {
    let w = width.max(5); // `Dust.cs:162-169`
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // :177 position.X
    let _ = rng.next_max(h - 4); // :178 position.Y
    let _ = rng.next_range(-20, 21); // :179 velocity.X
    let _ = rng.next_range(-20, 21); // :180 velocity.Y
    let _ = rng.next_max(3); // :182 frame.Y
    let _ = rng.next_range(-20, 21); // :197 scale
}

/// The five `Dust.NewDust` pool-pressure bands (`Dust.cs:121-155`): one
/// `Next(…)` roll on the caller's stream for the scanned first-free slot,
/// `false` for the C# `return 6000` refusal (the six internals are then
/// skipped). An exhausted scan (`i >= DUST_SENTINEL`) refuses with zero
/// draws (`Dust.cs:109-116`). The low-slot `else` arm's `dCount = 0`
/// (`:156-159`) lands on the caller's live [`DustSpawn`] when one is
/// threaded through, so the NEXT call's cull margin (`:102`) reads 0.
fn new_dust_admitted(
    rng: &mut UnifiedRandom,
    slot: usize,
    max_dust_to_draw: i32,
    spawn: Option<&mut DustSpawn>,
) -> bool {
    if slot >= DUST_SENTINEL {
        return false;
    }
    let i = slot as f64;
    let max = max_dust_to_draw as f64;
    if i > max * 0.9 {
        rng.next_max(4) == 0 // `:121-127`
    } else if i > max * 0.8 {
        rng.next_max(3) == 0 // `:128-134`
    } else if i > max * 0.7 {
        rng.next_max(2) != 0 // `:135-141`
    } else if i > max * 0.6 {
        rng.next_max(4) != 0 // `:142-148`
    } else if i > max * 0.5 {
        rng.next_max(5) != 0 // `:149-155`
    } else {
        if let Some(spawn) = spawn {
            spawn.d_count = 0.0; // `:156-159` `dCount = 0f`
        }
        true
    }
}

/// One `Dust.NewDust` census: the off-screen cull for the spawn's 10×10
/// box (`Dust.cs:102-108`, when `spawn` is known), the pressure band for
/// `slot` (`:121-155`), then — only when admitted — the six
/// default-block draws. `origin` is the C# `Position` argument of this
/// call. `slot` advances past the newly occupied index on an admit and
/// stays put on a refusal (the next call rescans to the same index,
/// `:110-116`). `pressure = None` is the pool-less census (the documented
/// assumed-empty pool); it always rolls the six. Returns whether the
/// spawn was admitted.
fn census_new_dust(
    rng: &mut UnifiedRandom,
    width: i32,
    height: i32,
    origin: (f32, f32),
    slot: &mut usize,
    pressure: Option<DustPressure>,
    spawn: Option<&mut DustSpawn>,
) -> bool {
    if let Some(spawn) = spawn.as_deref() {
        if !spawn.admits(origin.0, origin.1) {
            return false; // `:105-108` — 6000 with ZERO draws (before the scan)
        }
    }
    let Some(p) = pressure else {
        new_dust_draws(rng, width, height);
        return true;
    };
    if !new_dust_admitted(rng, *slot, p.max_dust_to_draw, spawn) {
        return false;
    }
    new_dust_draws(rng, width, height);
    *slot += 1;
    true
}

/// `Gore.NewGore`'s refusal gates (`Gore.cs:1362-1394`) — the gore-side
/// twin of [`DustPressure`]. `blocked` folds the server / pause / worldgen
/// guards (any of them returns 600 before drawing); `free_slots` is the
/// number of inactive slots in `Main.gore[0..600]` (`:1382-1394`), `0`
/// when the pool is full. A refusal returns 600 BEFORE the two velocity
/// kicks (`:1401-1402`), so [`new_gore_kicks`] draws nothing then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoreAdmission {
    /// `Main.netMode == 2` (`:1362-1365`, A05-0093: `GorePool::net_mode`)
    /// `|| Main.gamePaused` (`:1366-1369`)
    /// `|| WorldGen.isGeneratingOrLoadingWorld` (`:1370-1373`).
    pub blocked: bool,
    /// Inactive `Main.gore[0..600]` slots left (`Gore.cs:1382-1390`).
    pub free_slots: usize,
}

impl GoreAdmission {
    /// The live `Main.gore` stamp (`Gore.cs:1362-1394`), read off the pool
    /// the way [`DustPressure`] reads `Main.dust`.
    pub fn from_pool(pool: &GorePool) -> Self {
        let free_slots = pool
            .slots()
            .iter()
            .take(GORE_SLOTS)
            .filter(|g| !g.active)
            .count();
        Self {
            blocked: pool.net_mode == 2 || pool.game_paused || pool.generating,
            free_slots,
        }
    }
}

/// `Gore.NewGore`'s two velocity kicks (`Gore.cs:1401-1402`): the Y
/// lift `Next(10, 31)` FIRST, then the X kick `Next(-20, 21)`. The
/// body (frame/sticky/scale) draws nothing else —
/// `ChildSafety.Disabled` is true (`GameContent/ChildSafety.cs:15`).
/// With a live [`GoreAdmission`] a gore that `Gore.NewGore` would refuse
/// with 600 (a guard, or the full 600-slot pool, `Gore.cs:1362-1394`)
/// draws NOTHING, exactly like the C#; `None` is the pool-less census
/// (assumed-empty 600-slot pool, guards clear). Returns whether the gore
/// was admitted. The caller's ARGUMENT draws (the 478→479 `Next(3)`
/// type pick, `NPC.cs:81969`) stay unconditional either way.
fn new_gore_kicks(rng: &mut UnifiedRandom, gore: Option<&mut GoreAdmission>) -> bool {
    if let Some(g) = gore {
        if g.blocked || g.free_slots == 0 {
            return false; // `Gore.cs:1362-1373`/`:1391-1394` — 600, zero draws
        }
        g.free_slots -= 1;
    }
    let _ = rng.next_range(10, 31);
    let _ = rng.next_range(-20, 21);
    true
}

/// Live `NPC.TransformVisuals` (`NPC.cs:81943-82013`) over the REAL
/// pools: the same arm order and `Main.rand` sequence as
/// [`transform_visuals`], but each dust spawn goes through
/// [`DustPool::new_dust`] (guards `Dust.cs:77-101`, the off-screen 10×10
/// cull `:102-108`, the pressure bands `:121-155`, the six default draws
/// `:177-197`, the low-slot `dCount = 0` reset `:156-159`) and each gore
/// through `GorePool::new_gore` (guards + the 600-slot scan
/// `Gore.cs:1362-1394` + the two kicks `:1401-1402`), so the dust/gore
/// BODIES are spawned with the arm's post-writes (position, velocity,
/// scale, fadeIn, noGravity) instead of only replaying the draws.
///
/// `position` is the NPC's top-left AFTER the `Transform` swap/reposition
/// (with `netOffset` added, `:81945`/`:82012`), `velocity` its
/// `(vx, vy)`, `scale` its current scale, and `width`/`height` the NEW
/// type's box. `gore = None` runs a gore arm through a scratch 600-slot
/// pool (identical stream — the pool-less assumption; only the retained
/// gore bodies are dropped).
#[allow(clippy::too_many_arguments)]
pub fn transform_visuals_live(
    old_type: i32,
    new_type: i32,
    width: i32,
    height: i32,
    position: (f32, f32),
    velocity: (f32, f32),
    scale: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: Option<&mut GorePool>,
    world: &World,
) -> Option<TransformCue> {
    let (px, py) = position;
    let (vx, vy) = velocity;
    let pos = Vec2::new(px, py);
    let vel = Vec2::new(vx, vy);
    // `:81946-81955` — the vampire flip: Item8 + three gore-99 puffs at
    // y−10, y + INTEGER height/2 − 10 (`:81951`) and y + height − 10, each
    // `velocity *= 0.3` (the `Main.gore[600]` sentinel slot included).
    // The sound cue is returned, not drawn here: the live caller
    // (`world_sim/npcs.rs::update_npcs`, A02-0017) plays it BEFORE this
    // call so its gate + `Next(-6, 7)` pitch roll precede the six kicks.
    if (old_type == 158 && new_type == 159) || (old_type == 159 && new_type == 158) {
        let mut scratch = GorePool::new();
        let g = match gore {
            Some(g) => g,
            None => &mut scratch,
        };
        for gy in [
            py - 10.0,
            py + (height / 2) as f32 - 10.0,
            py + height as f32 - 10.0,
        ] {
            let idx = g.new_gore(rng, world, Vec2::new(px, gy), vel, 99, scale);
            g.slot_mut(idx).velocity *= 0.3; // `:81950`/`:81952`/`:81954`
        }
        return Some(TransformCue::Item8);
    }
    // `:81956-81969` — the mothron hatch: 30× dust-238 (`SpeedY = −2f`)
    // each followed by the `Next(2)` noGravity gate (`:81961-81964`), then
    // gores 684 / 685 / 686 and `684 + Next(3)` — the type is an ARGUMENT
    // drawn BEFORE that gore's allocator (`:81969`).
    if old_type == 478 && new_type == 479 {
        for _ in 0..30 {
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                pos,
                width,
                height,
                238,
                0.0,
                -2.0,
                0,
                Color::default(),
                1.0,
            );
            if rng.next_max(2) == 0 {
                dust.slot_mut(idx).no_gravity = true;
            }
        }
        let mut scratch = GorePool::new();
        let g = match gore {
            Some(g) => g,
            None => &mut scratch,
        };
        for t in [684, 685, 686] {
            let _ = g.new_gore(rng, world, pos, vel, t, scale);
        }
        let t = 684 + rng.next_max(3); // `:81969` the 684+Next(3) pick
        let _ = g.new_gore(rng, world, pos, vel, t, scale);
        return None;
    }
    // `:81971-81987` — the stardust growth ring: `Next(10, 21)` count as
    // a float, the `NextFloat` phase, then per dust the `Center` 0×0
    // type-229 spawn, the UnitY.RotatedBy seat, `×(22,22)/2` position
    // offset, and the scale / fadeIn `NextFloat` pair (scale FIRST).
    if old_type == 406 && new_type == 405 {
        let count = rng.next_range(10, 21) as f32; // `:81973`
        let angle0 = (std::f32::consts::PI * 2.0) * rng.next_float(); // `:81974`
        // `Center` (`Entity.cs:50-57`) = position + (width/2f, height/2f).
        let center = Vec2::new(px + width as f32 * 0.5, py + height as f32 * 0.5);
        let vector = Vec2::new(22.0, 22.0);
        let mut n = 0.0f32;
        while n < count {
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                center,
                0,
                0,
                229,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0,
            );
            // `:81979` — `num5 * ((float)Math.PI * 2f) / num3 + num4`, then
            // `UnitY.RotatedBy(angle) = (−sin, cos)` (double sin/cos → f32).
            let angle = n * (std::f32::consts::PI * 2.0) / count + angle0;
            let unit = Vec2::new(
                -(angle as f64).sin() as f32,
                (angle as f64).cos() as f32,
            );
            let d_scale = 0.6 + rng.next_float() * 1.8; // `:81983`
            let d_fade = rng.next_float() * 2.0; // `:81985`
            let d = dust.slot_mut(idx);
            d.position = center + unit * vector / 2.0; // `:81980`
            d.velocity = unit; // `:81981`
            d.no_gravity = true; // `:81982`
            d.scale = d_scale; // `:81983`
            d.velocity *= d.scale; // `:81984`
            d.fade_in = d_fade; // `:81985`
            n += 1.0;
        }
        return None;
    }
    // `:81988-81998` — the larva→hornet ring (an INDEPENDENT if): 20×
    // `SelectRandom(Main.rand, 229, 240)` (Next(2), the type ARGUMENT),
    // noGravity, scale `0.6 + NextFloat * 1.8`, fadeIn 0.25,
    // `velocity *= scale / 2`.
    if old_type == 428 && new_type == 427 {
        for _ in 0..20 {
            let t = [229, 240][rng.next_max(2) as usize]; // `:81992`
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                pos,
                width,
                height,
                t,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0,
            );
            let d_scale = 0.6 + rng.next_float() * 1.8; // `:81995`
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:81994`
            d.scale = d_scale; // `:81995`
            d.fade_in = 0.25; // `:81996`
            d.velocity *= d_scale / 2.0; // `:81997`
        }
    }
    // `:82000-82011` — the hornet→queen ring: 30×
    // `SelectRandom(Main.rand, 229, 240, 240)` (Next(3)), `velocity *=
    // scale * 0.75` (not /2).
    if old_type == 427 && new_type == 426 {
        for _ in 0..30 {
            let t = [229, 240, 240][rng.next_max(3) as usize]; // `:82004`
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                pos,
                width,
                height,
                t,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0,
            );
            let d_scale = 0.6 + rng.next_float() * 1.8; // `:82007`
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:82006`
            d.scale = d_scale; // `:82007`
            d.fade_in = 0.25; // `:82008`
            d.velocity *= d_scale * 0.75; // `:82009`
        }
    }
    None
}

/// `NPC.TransformVisuals` (`NPC.cs:81943-82013`) — the draw census +
/// the cue intent. `old_type`/`new_type` are the VANILLA ids (the
/// C#'s `this.type`; the port's `cs_id`), `width`/`height` the NEW
/// type's `SetDefaults` box (the body runs after the swap). Returns
/// the one cue the matched arm plays, `None` for every silent pair
/// (including ALL EIGHT waterfowl pairs — the census verdict).
///
/// This is the pool-less CENSUS entry: the `Dust.NewDust` pressure bands
/// and gore pool are assumed clear (empty pool, guards clear — the
/// module witnesses' draw-order oracle; the live callers use
/// [`transform_visuals_live`]). [`transform_visuals_with_pressure`] and
/// [`transform_visuals_with_pool`] are the same census with the dust
/// admission inputs threaded.
pub fn transform_visuals(
    old_type: i32,
    new_type: i32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
) -> Option<TransformCue> {
    transform_visuals_with_pool(old_type, new_type, width, height, rng, None, None, (0.0, 0.0))
}

/// `NPC.TransformVisuals` with the live `Dust.NewDust` pool state:
/// `pressure = Some(..)` runs the real pressure band (`Dust.cs:121-155`)
/// before each dust spawn, skipping its six internals on a refusal,
/// exactly like the C# allocator. `None` reproduces the pool-less census.
/// The allocator's OTHER gate — the off-screen cull (`:102-108`) — needs
/// [`DustSpawn`] and therefore [`transform_visuals_with_pool`].
pub fn transform_visuals_with_pressure(
    old_type: i32,
    new_type: i32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    pressure: Option<DustPressure>,
) -> Option<TransformCue> {
    transform_visuals_with_pool(old_type, new_type, width, height, rng, pressure, None, (0.0, 0.0))
}

/// `NPC.TransformVisuals` with BOTH `Dust.NewDust` admission gates: the
/// live pool state (`pressure`, `:121-155`) and the live screen cull
/// (`spawn`, `:102-108`). A spawn whose 10×10 box misses the
/// `400 * (1 - dCount)`-inflated screen rect is refused with ZERO draws,
/// before the scan and the band, exactly like the C# `return 6000`.
/// `spawn` is borrowed `&mut` so the low-slot `dCount = 0` reset
/// (`Dust.cs:156-159`) lands on the caller's live value for the following
/// calls in the same tick; `net_offset` is the NPC's `netOffset` added to
/// `position` at `NPC.cs:81945` (the `Center` origin shifts with it too).
#[allow(clippy::too_many_arguments)]
pub fn transform_visuals_with_pool(
    old_type: i32,
    new_type: i32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    pressure: Option<DustPressure>,
    spawn: Option<&mut DustSpawn>,
    net_offset: (f32, f32),
) -> Option<TransformCue> {
    let mut slot = pressure.map_or(0, |p| p.first_free_slot);
    // The live `DustSpawn` is threaded by `&mut` through the dust calls: the
    // C# `dCount` is a global the low-slot admission arm clears to 0
    // (`Dust.cs:156-159`), so later calls in this synchronous loop read the
    // cleared value in their cull margin (`:102`).
    // `NPC.cs:81945` — `TransformVisuals` opens with `position += netOffset`
    // (undone at `:82012`); the cull/`Center` origins below read that offset
    // position, so a multiplayer client's spawn box matches the C#.
    let (off_x, off_y) = net_offset;
    // The C# `Dust.NewDust` box origin (`Dust.cs:104`): the NPC `position`
    // for every arm except the stardust ring, which passes `Center`
    // (`NPC.cs:81978`) — that arm offsets by `width/2`, `height/2`.
    let mut spawn = spawn;
    let position_origin = spawn
        .as_deref()
        .map_or((0.0, 0.0), |s| (s.position_x + off_x, s.position_y + off_y));
    // `:81946-81955` — the vampire flip: Item8 + three gore-99.
    if (old_type == 158 && new_type == 159) || (old_type == 159 && new_type == 158) {
        for _ in 0..3 {
            let _ = new_gore_kicks(rng, None); // pool-less census: admitted
        }
        return Some(TransformCue::Item8);
    } else if old_type == 478 && new_type == 479 {
        // `:81958-81965` — thirty dust-238 + the Next(2) gate each.
        for _ in 0..30 {
            let _ = census_new_dust(
                rng,
                width,
                height,
                position_origin,
                &mut slot,
                pressure,
                spawn.as_deref_mut(),
            );
            let _ = rng.next_max(2); // :81961 noGravity gate
        }
        // `:81966-81969` — gores 684/685/686 then 684 + Next(3):
        // the type roll is the ARGUMENT, drawn before the kicks.
        for _ in 0..3 {
            let _ = new_gore_kicks(rng, None); // pool-less census: admitted
        }
        let _ = rng.next_max(3); // :81969 the 684+Next(3) pick
        let _ = new_gore_kicks(rng, None);
        return None;
    } else if old_type == 406 && new_type == 405 {
        // `:81973-81974` — the count then the angle.
        let count = rng.next_range(10, 21);
        let _ = rng.next_float();
        // `NPC.Center` = `position + (width/2, height/2)` — the NewDust
        // `Position` argument of this arm (`:81978`).
        let center_origin = spawn.as_deref().map_or((0.0, 0.0), |s| {
            (
                s.position_x + off_x + width as f32 * 0.5,
                s.position_y + off_y + height as f32 * 0.5,
            )
        });
        for _ in 0..count {
            // `:81978` — NewDust(Center, 0, 0, 229): w/h clamp to 5.
            let _ = census_new_dust(
                rng,
                0,
                0,
                center_origin,
                &mut slot,
                pressure,
                spawn.as_deref_mut(),
            );
            let _ = rng.next_float(); // :81983 scale
            let _ = rng.next_float(); // :81985 fadeIn
        }
        return None;
    }
    // `:81988-81998` — the larva→hornet dust ring (an INDEPENDENT if
    // in the C#, kept as its own test).
    if old_type == 428 && new_type == 427 {
        for _ in 0..20 {
            let _ = rng.next_max(2); // :81992 SelectRandom(229, 240)
            let _ = census_new_dust(
                rng,
                width,
                height,
                position_origin,
                &mut slot,
                pressure,
                spawn.as_deref_mut(),
            );
            let _ = rng.next_float(); // :81995 scale
        }
    }
    // `:82000-82011` — the hornet→queen dust ring.
    if old_type == 427 && new_type == 426 {
        for _ in 0..30 {
            let _ = rng.next_max(3); // :82004 SelectRandom(229, 240, 240)
            let _ = census_new_dust(
                rng,
                width,
                height,
                position_origin,
                &mut slot,
                pressure,
                spawn.as_deref_mut(),
            );
            let _ = rng.next_float(); // :82007 scale
        }
    }
    None
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;

    /// THE WATERFOWL SILENCE — all eight takeoff/landing pairs
    /// (`NPC.cs:35123` / `:53795`) match no arm: zero draws, no cue.
    #[test]
    fn the_waterfowl_transforms_are_visually_silent() {
        for (old, new) in [
            (363, 362), (365, 364), (603, 602), (609, 608), // the dry landing
            (362, 363), (364, 365), (602, 603), (608, 609), // the takeoff
        ] {
            let mut rng = UnifiedRandom::new(42);
            let before = rng.clone();
            let cue = transform_visuals(old, new, 22, 26, &mut rng);
            assert_eq!(cue, None, "{old}→{new}: no cue");
            assert_eq!(rng, before, "{old}→{new}: zero draws");
        }
    }

    /// `:81946-81955` — the vampire flip: Item8 + 3×2 gore kicks,
    /// both directions.
    #[test]
    fn the_vampire_flip_plays_item8_and_six_kick_draws() {
        for (old, new) in [(158, 159), (159, 158)] {
            let mut a = UnifiedRandom::new(7);
            let mut b = UnifiedRandom::new(7);
            let cue = transform_visuals(old, new, 24, 26, &mut a);
            assert_eq!(cue, Some(TransformCue::Item8));
            for _ in 0..3 {
                let _ = b.next_range(10, 31);
                let _ = b.next_range(-20, 21);
            }
            assert_eq!(a, b, "{old}→{new}: exactly the six kicks");
        }
    }

    /// `:81956-81969` — the mothron hatch: 30×(6 dust + Next(2)) +
    /// 3×2 kicks + Next(3) + 2 kicks = 219 draws, no cue.
    #[test]
    fn the_mothron_hatch_censuses_219_draws() {
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        assert_eq!(transform_visuals(478, 479, 30, 30, &mut a), None);
        for _ in 0..30 {
            for _ in 0..2 {
                let _ = b.next_max(26); // max(30,5)-4
            }
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(2);
        }
        for _ in 0..3 {
            let _ = b.next_range(10, 31);
            let _ = b.next_range(-20, 21);
        }
        let _ = b.next_max(3);
        let _ = b.next_range(10, 31);
        let _ = b.next_range(-20, 21);
        assert_eq!(a, b, "the 219-draw order");
    }

    /// `:81971-81987` — the stardust growth: Next(10,21) count +
    /// NextFloat angle + count×(6 internals + 2 NextFloat), the
    /// count drawn from the SAME stream (the mirror replays it).
    #[test]
    fn the_stardust_growth_censuses_the_drawn_count() {
        for seed in 0..16 {
            let mut a = UnifiedRandom::new(seed);
            let mut b = UnifiedRandom::new(seed);
            assert_eq!(transform_visuals(406, 405, 44, 44, &mut a), None);
            let count = b.next_range(10, 21);
            let _ = b.next_float();
            for _ in 0..count {
                // NewDust(Center, 0, 0, 229): the 5-clamp.
                let _ = b.next_max(1);
                let _ = b.next_max(1);
                let _ = b.next_range(-20, 21);
                let _ = b.next_range(-20, 21);
                let _ = b.next_max(3);
                let _ = b.next_range(-20, 21);
                let _ = b.next_float(); // scale
                let _ = b.next_float(); // fadeIn
            }
            assert_eq!(a, b, "seed {seed}: 2 + count×8 draws");
        }
    }

    /// `:81988-82011` — the two vortex rings: 20×(Next(2)+6+float)
    /// and 30×(Next(3)+6+float); the SelectRandom draw precedes the
    /// NewDust internals (the type argument).
    #[test]
    fn the_vortex_rings_census_the_select_random_first() {
        let mut a = UnifiedRandom::new(3);
        let mut b = UnifiedRandom::new(3);
        assert_eq!(transform_visuals(428, 427, 40, 28, &mut a), None);
        for _ in 0..20 {
            let _ = b.next_max(2);
            let _ = b.next_max(36); // max(40,5)-4
            let _ = b.next_max(24); // max(28,5)-4
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_float();
        }
        assert_eq!(a, b, "the larva ring: 160 draws");
        let mut a = UnifiedRandom::new(4);
        let mut b = UnifiedRandom::new(4);
        assert_eq!(transform_visuals(427, 426, 50, 62, &mut a), None);
        for _ in 0..30 {
            let _ = b.next_max(3);
            let _ = b.next_max(46);
            let _ = b.next_max(58);
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_float();
        }
        assert_eq!(a, b, "the queen ring: 240 draws");
    }

    /// The live pool stamp: an empty 6000-slot pool (slot 0 sits in the
    /// unpressured band, so no band draw fires).
    fn empty_pool() -> DustPressure {
        DustPressure {
            first_free_slot: 0,
            max_dust_to_draw: 6000,
        }
    }

    /// The `Dust.cs:102-108` cull inputs: a 1920x1080 screen at the origin and
    /// the calling NPC's `position`.
    fn spawn_at(npc_x: f32, npc_y: f32, d_count: f32) -> DustSpawn {
        DustSpawn {
            position_x: npc_x,
            position_y: npc_y,
            screen_x: 0,
            screen_y: 0,
            screen_width: 1920,
            screen_height: 1080,
            d_count,
        }
    }

    /// `Dust.cs:102-108` — an off-screen 10×10 box refuses BEFORE the scan
    /// and before the six internals: the mothron hatch then rolls only its
    /// `Next(2)` gates + the four gore rolls, no sixes.
    #[test]
    fn the_off_screen_spawn_is_refused_with_zero_dust_draws() {
        let mut a = UnifiedRandom::new(11);
        let mut b = UnifiedRandom::new(11);
        let cue = transform_visuals_with_pool(
            478,
            479,
            30,
            30,
            &mut a,
            Some(empty_pool()),
            Some(&mut spawn_at(100_000.0, 100_000.0, 0.0)),
            (0.0, 0.0),
        );
        assert_eq!(cue, None);
        for _ in 0..30 {
            let _ = b.next_max(2); // `:81961` still runs on the 6000 refusal
        }
        for _ in 0..3 {
            let _ = b.next_range(10, 31);
            let _ = b.next_range(-20, 21);
        }
        let _ = b.next_max(3);
        let _ = b.next_range(10, 31);
        let _ = b.next_range(-20, 21);
        assert_eq!(a, b, "the cull skipped exactly the six internals per dust");
    }

    /// `Dust.cs:102-103` — the `400 * (1 - dCount)` margin is part of the
    /// screen rect: a spawn 300 px left of the screen is admitted at
    /// `dCount = 0` (margin 400), one 500 px left is not.
    #[test]
    fn the_screen_margin_admits_and_refuses_at_its_edge() {
        // Admitted: the full six internals per dust roll (the 219 census).
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        assert_eq!(
            transform_visuals_with_pool(
                478,
                479,
                30,
                30,
                &mut a,
                Some(empty_pool()),
                Some(&mut spawn_at(-300.0, 16.0, 0.0)),
                (0.0, 0.0),
            ),
            None
        );
        for _ in 0..30 {
            let _ = b.next_max(26);
            let _ = b.next_max(26);
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(2);
        }
        for _ in 0..3 {
            let _ = b.next_range(10, 31);
            let _ = b.next_range(-20, 21);
        }
        let _ = b.next_max(3);
        let _ = b.next_range(10, 31);
        let _ = b.next_range(-20, 21);
        assert_eq!(a, b, "inside the 400 px margin the six roll");
        // Refused: 500 px out (> the margin) -> the six are skipped.
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        assert_eq!(
            transform_visuals_with_pool(
                478,
                479,
                30,
                30,
                &mut a,
                Some(empty_pool()),
                Some(&mut spawn_at(-500.0, 16.0, 0.0)),
                (0.0, 0.0),
            ),
            None
        );
        for _ in 0..30 {
            let _ = b.next_max(2);
        }
        for _ in 0..3 {
            let _ = b.next_range(10, 31);
            let _ = b.next_range(-20, 21);
        }
        let _ = b.next_max(3);
        let _ = b.next_range(10, 31);
        let _ = b.next_range(-20, 21);
        assert_eq!(a, b, "outside the margin the six are culled");
    }

    /// `NPC.cs:81978` — the stardust arm's `NewDust` box origin is `Center`
    /// (`position + (width/2, height/2)`, `Entity.cs:50-57`; 405's box is
    /// 44×44, `NPC.cs:15062-15064`), not `position`. `Dust.cs:102-104`
    /// culls the spawn's 10×10 box against the screen rect inflated by
    /// `num = (int)(400 * (1 - dCount))` (= 400 at `dCount = 0`), so a body
    /// that starts outside that margin keeps its dust when its centre is
    /// inside it. An admitted dust rolls its six internals; a culled one
    /// skips them but the loop still rolls the two post-call `NextFloat`s
    /// (`:81983`/`:81985`) — `2 + count*8` vs `2 + count*2` draws.
    #[test]
    fn the_stardust_cull_origin_is_the_npc_center() {
        let check = |npc_x: f32, expect_six: bool| {
            let mut a = UnifiedRandom::new(5);
            let mut b = UnifiedRandom::new(5);
            assert_eq!(
                transform_visuals_with_pool(
                    406,
                    405,
                    44,
                    44,
                    &mut a,
                    Some(empty_pool()),
                    Some(&mut spawn_at(npc_x, 16.0, 0.0)),
                    (0.0, 0.0),
                ),
                None
            );
            let count = b.next_range(10, 21);
            let _ = b.next_float();
            for _ in 0..count {
                if expect_six {
                    let _ = b.next_max(1); // max(0,5)-4
                    let _ = b.next_max(1);
                    let _ = b.next_range(-20, 21);
                    let _ = b.next_range(-20, 21);
                    let _ = b.next_max(3);
                    let _ = b.next_range(-20, 21);
                }
                let _ = b.next_float(); // scale
                let _ = b.next_float(); // fadeIn
            }
            assert_eq!(a, b, "npc_x {npc_x}: six internals = {expect_six}");
        };
        // Center.x = -420 + 22 = -398: the position box [-420, -410] lies
        // fully left of the -400 margin, but the centre box [-398, -388]
        // intersects it — had the arm used `position`, this dust would cull.
        check(-420.0, true);
        // Center.x = -450 + 22 = -428: the centre box [-428, -418] is
        // outside the margin too, so the six internals are skipped.
        check(-450.0, false);
    }

    /// `Dust.cs:156-159` — the low-slot admission arm (`i <= max * 0.5`)
    /// clears the global `dCount` to 0, so the NEXT `Dust.NewDust` in the
    /// same synchronous loop computes its cull margin (`:102`) from 0.
    #[test]
    fn the_low_slot_admission_resets_d_count_for_the_next_call() {
        let mut rng = UnifiedRandom::new(13);
        let mut slot = 0usize;
        let mut spawn = spawn_at(-35.0, 16.0, 0.9); // margin = (int)(400*0.1) = 40
        assert!(census_new_dust(
            &mut rng,
            30,
            30,
            (-35.0, 16.0),
            &mut slot,
            Some(empty_pool()),
            Some(&mut spawn),
        ));
        assert_eq!(slot, 1);
        assert_eq!(spawn.d_count, 0.0, "the low-slot arm cleared dCount");
        // x = -300 is outside the stale 40-px margin but inside the 400-px
        // margin the cleared dCount now yields.
        assert!(census_new_dust(
            &mut rng,
            30,
            30,
            (-300.0, 16.0),
            &mut slot,
            Some(empty_pool()),
            Some(&mut spawn),
        ));
        assert_eq!(slot, 2);
    }

    /// A high-band slot (`i > max * 0.5`) must NOT clear `dCount`.
    #[test]
    fn the_high_band_admission_keeps_d_count() {
        let mut rng = UnifiedRandom::new(13);
        let mut spawn = spawn_at(-35.0, 16.0, 0.9);
        // max = 10 -> slot 6 sits in the `> 0.5` band (`Next(5) != 0`): try
        // seeds until that band admits, then verify dCount is untouched.
        let mut admitted = false;
        for seed in 0..64 {
            let mut r = UnifiedRandom::new(seed);
            if new_dust_admitted(&mut r, 6, 10, Some(&mut spawn)) {
                admitted = true;
                break;
            }
        }
        assert!(admitted, "one of the seeds admits the 0.5 band");
        assert_eq!(spawn.d_count, 0.9, "a high-band admit leaves dCount alone");
        // Slot 0 with the same pool is in the low band and clears it.
        assert!(new_dust_admitted(&mut rng, 0, 10, Some(&mut spawn)));
        assert_eq!(spawn.d_count, 0.0);
    }

    /// `Dust.cs:156-159` through the public entry: the low-slot reset is
    /// written back to the caller's live `DustSpawn` (`&mut`), not a local
    /// copy, so the next `Dust.NewDust` in the same tick reads `dCount = 0`.
    #[test]
    fn transform_visuals_with_pool_propagates_the_d_count_reset() {
        let mut rng = UnifiedRandom::new(13);
        let mut spawn = spawn_at(-35.0, 16.0, 0.9); // margin 40
        let _ = transform_visuals_with_pool(
            478,
            479,
            30,
            30,
            &mut rng,
            Some(empty_pool()),
            Some(&mut spawn),
            (0.0, 0.0),
        );
        assert_eq!(spawn.d_count, 0.0, "the low-slot reset reached the caller");
    }

    /// `NPC.cs:81945` — `TransformVisuals` adds `netOffset` to `position`
    /// before the dust cull. `x = -430` is 30 px left of the 400-px margin
    /// at offset 0 (culled), but with `netOffset.x = 100` the box sits at
    /// -330 and is admitted (the full 219-draw census).
    #[test]
    fn the_net_offset_shifts_the_cull_origin() {
        let mirror_gores = |b: &mut UnifiedRandom| {
            for _ in 0..3 {
                let _ = b.next_range(10, 31);
                let _ = b.next_range(-20, 21);
            }
            let _ = b.next_max(3);
            let _ = b.next_range(10, 31);
            let _ = b.next_range(-20, 21);
        };
        // With the offset: admitted -> 30×(6 internals + Next(2)) + gores.
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        let mut spawn = spawn_at(-430.0, 16.0, 0.0);
        assert_eq!(
            transform_visuals_with_pool(
                478,
                479,
                30,
                30,
                &mut a,
                Some(empty_pool()),
                Some(&mut spawn),
                (100.0, 0.0),
            ),
            None
        );
        for _ in 0..30 {
            let _ = b.next_max(26);
            let _ = b.next_max(26);
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(2);
        }
        mirror_gores(&mut b);
        assert_eq!(a, b, "netOffset moves the box inside the margin");
        // Without the offset: culled -> only the 30 Next(2) gates + gores.
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        let mut spawn = spawn_at(-430.0, 16.0, 0.0);
        let _ = transform_visuals_with_pool(
            478,
            479,
            30,
            30,
            &mut a,
            Some(empty_pool()),
            Some(&mut spawn),
            (0.0, 0.0),
        );
        for _ in 0..30 {
            let _ = b.next_max(2);
        }
        mirror_gores(&mut b);
        assert_eq!(a, b, "offset 0 leaves the box outside the margin");
    }

    /// A02-0017 — `NPC.Transform`'s visuals half (`NPC.cs:82116` →
    /// `TransformVisuals`, `:81946-81955`) is wired into the sim's
    /// `wants_transform` drain: the live VampireBat 158 → Vampire 159 flip
    /// plays `SoundID.Item8` (attenuation gate + one `Next(-6, 7)` pitch
    /// roll, `LegacySoundPlayer.cs:632`) BEFORE the three gore-99 puffs at
    /// y−10, y + height/2 − 10 and y + height − 10 (height = the NEW 40),
    /// each `velocity *= 0.3` — exactly 1 + 3×2 draws on the `UpdateNPCs`
    /// stream and three live `Main.gore` bodies.
    #[test]
    fn a02_0017_vampirebat_flip_drains_item8_and_three_gore_99_puffs() {
        use crate::app::RngKey;
        use crate::npc::{Npc, NpcKind};
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 200, 120);
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 1100.0;
        player.y = 1000.0;
        app.player = Some(player);
        // Put the Item8 attenuation camera on the NPC so the pitch roll is
        // admitted (within the 2500-px radius, `LegacySoundPlayer.cs:160`).
        let mut listener = app.audio.listener();
        listener.camera_center = (1000.0, 1000.0);
        app.audio.set_listener(listener);
        // The player centre is within 200 px: `bat_ai` queues Transform(159)
        // and the same tick's drain resolves it.
        let mut bat = Npc::new(NpcKind::VampireBat, 1000.0, 1000.0, 1, 0.0);
        bat.hp = bat.max_hp;
        app.npcs.push(bat);
        let before = app.rngs.stream(RngKey::UpdateNpcs).clone();
        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
        let vamp = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Vampire)
            .expect("the bat's Transform(159) drains into the Vampire");
        assert!(vamp.wants_transform.is_none(), "the request drained");
        let (px, py) = (vamp.x + vamp.net_offset.x, vamp.y + vamp.net_offset.y);
        let (vx, vy) = (vamp.vx, vamp.vy);
        let scale = vamp.scale;
        // The C# replay: sound gate + pitch roll FIRST, then the three
        // gore-99 spawns (each `Next(10, 31)` then `Next(-20, 21)`), each
        // `velocity *= 0.3` (`:81949-81954`).
        let mut witness = before;
        let _pitch = witness.next_range(-6, 7);
        let mut twin = GorePool::new();
        let world = app.world.clone();
        for gy in [py - 10.0, py + 20.0 - 10.0, py + 40.0 - 10.0] {
            let idx = twin.new_gore(
                &mut witness,
                &world,
                Vec2::new(px, gy),
                Vec2::new(vx, vy),
                99,
                scale,
            );
            twin.slot_mut(idx).velocity *= 0.3;
        }
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateNpcs),
            witness,
            "exactly the Item8 pitch roll + 3×2 gore kicks on UpdateNPCs"
        );
        let live: Vec<_> = app
            .gore
            .slots()
            .iter()
            .filter(|g| g.active && g.gore_type == 99)
            .collect();
        let expected: Vec<_> = twin
            .slots()
            .iter()
            .filter(|g| g.active && g.gore_type == 99)
            .collect();
        assert_eq!(live.len(), 3, "three gore-99 puffs (`:81949-81954`)");
        assert_eq!(live.len(), expected.len());
        for (k, (g, w)) in live.iter().zip(expected.iter()).enumerate() {
            assert_eq!(g.position, w.position, "gore {k} position");
            assert_eq!(g.velocity, w.velocity, "gore {k} velocity (×0.3)");
            assert_eq!(g.scale, w.scale, "gore {k} scale");
        }
    }
}
