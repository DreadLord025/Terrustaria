//! The Wyvern's head machine — the type-87 arms of `NPC.AI_006_Worms`
//! (`NPC.cs:51569-52883`, dispatched by `aiStyle == 6`, `SetDefaults`
//! `NPC.cs:9979-10086`). S1-D-3 (wyvern) + N16 (wiring): the machine is ported
//! here as pure functions over the NPC pool; the live route is the sim's
//! `world_sim/npcs.rs::update_wyverns` pool pass (the Destroyer
//! precedent — the family is NOT `is_worm()`, the shared worm pass
//! `update_worms_in` is R77's lane and stays untouched). See
//! docs/ANALYSIS.md "The Wyvern family (S1-D-3, code-only mode)" + "The
//! wyvern wiring (N16)".
//!
//! The C# family is six types — the head (87), the legs (88, chain
//! indices 1/8), the body (89, the default), body2 (90, index 11), body3
//! (91, index 12) and the tail (92, index 13), all aiStyle 6, 32×32,
//! lifeMax 4000, noGravity/noTileCollide/netAlways, kb 0
//! (`SetDefaults`, `NPC.cs:9979-10086`; the head dmg 80 / def 10 /
//! npcSlots 5 / value 10000, the segments dmg 40 / def 20 / dontCountMe,
//! value 10000 except the plain body's 2000). The port has all six
//! `NpcKind`s; the stats ride `npc/data.rs`'s tables.
//!
//! What is Wyvern-specific vs the shared worm sim-pass (the audit
//! `docs/research/55-audit-worms.md` T3a, distrust-verbatim):
//! - the **fixed 14-link chain** with per-index kinds (`:51761-51797`) —
//!   NOT the budget model; [`wyvern_chain_kind`] + [`assemble_wyvern_chain`]
//!   port the spawn block whole;
//! - `flag3 = true` always (`:52155-52158`) — the sky flyer never digs, so
//!   the tile scan (`:52180-52204`), the 1000-px dig override
//!   (`:52205-52226`) and the air-stumble branch (`:52536-52584`) are all
//!   unreachable for 87-92;
//! - the spriteDirection flips from the velocity sign (`:52227-52237`)
//!   and, on the followers, from the step sign (`:52522-52532`);
//! - the tunables 11/0.25 (`:52331-52335`), the segment spacing 42
//!   (`:52492-52495`);
//! - the **altitude gates** (`flag8`, `:52663-52690`): the reversal
//!   turn-boost inside 300 px and the climb rule (head below the player's
//!   centre, or the player below `worldSurface`, or dead);
//! - the sound gate `this.type != 87` (`:52587`) — the wyvern head plays
//!   no dig sound.
//! The shared three-arm accel steer (`:52723-52810`) and the head rotation
//! (`:52812`) are NOT wyvern-specific — they serve every AI_006 head; they
//! are ported here verbatim for the wyvern path because the live
//! `worm_head_step` is a velocity-snap stand-in (audit T1b/T1a). The
//! shared pass's own repair is R77's; the wyvern family never enters it
//! (`is_worm()` excludes 87-92), so this module duplicates nothing it
//! owns at runtime.
//!
//! Determinism — the machine's own AI body is RNG-free:
//! [`assemble_wyvern_chain`], [`wyvern_head_step`] and
//! [`wyvern_follower_step`] take no RNG parameter and read no global
//! generator. No test can pin that absence (an unchanged-`UnifiedRandom`
//! assertion around a call that never receives the stream is vacuous —
//! the old witness was removed); the death half is the death pass's.
//! The 87-92 arm of `AI_006_Worms` itself has no `Main.rand` draw: the 117
//! leech dust (`:51580-51583`), the 454-459/621-623 fade dust
//! (`:51597`/`:51619`/`:51630-51632`), the 402 stardust burst (`:51645-51666`),
//! the expert EoW VileSpit rolls (`:51693`/`:51707`), the 513 chain's
//! `Next(6,10)` (`:51842`), the 510 chain's `Next(12,21)` (`:51866`), the
//! budget rolls `Next(8,13)` etc. (`:51917-51953` — the type list `:51908`
//! excludes 87), the tile-scan crumble `Next(100)` (`:52197` —
//! unreachable, flag3 true) and the 412 crawltipede dust (`:52267`/
//! `:52273`) all belong to other types. The `NewNPC` getGoodWorld roll
//! (`:81731`) is gated on `Main.getGoodWorld` (false in the port).
//!
//! One real draw site is the ORPHAN-DEATH `HitEffect()` call inside the AI
//! (`:52032-52040`/`:52075-52083`): for 87-92 with `life = 0` it runs the
//! death half (`:90082-90109`) — 10 `Dust.NewDust` calls at six draws each
//! (two box, two velocity, frame, scale; `ChildSafety.Disabled` skips the
//! seventh) = 60 draws, then `Next(1,4)` and one `Next(11,14)` per gore
//! (1..=3) → 62-64 draws per dying link. The port models the orphan death as
//! `hp = 0` and pays the death half on the death retain (later in the SAME
//! tick, `world_sim/npcs.rs`) instead of inside the AI:
//! `npc_death_dust::death_dust`'s `87` arm (the 88-92 segments fold onto
//! the head's cs_id, `NPC.cs:90082`) draws the 10 dust puffs, and
//! `npc_hit_effect_d::wyvern_death` draws the gore tail (`Next(1,4)` + one
//! `Next(11,14)` per gore + the gore bodies). Every link death therefore
//! consumes the same 62-64 draws as the C#, but later on the tick's
//! `UpdateNPCs` stream than the C#'s within-AI call — after every NPC slot
//! instead of at the link's own AI turn (the recorded S1-E-21c death-batch
//! deviation, A02-0067: the draw count is equal, the stream position is
//! not). Moving the draws inline needs the per-slot NPC-loop refactor plus
//! de-batching every death HitEffect draw (docs/ANALYSIS.md "The wyvern
//! wiring (N16)").
//! This module holds no RNG: the machine is RNG-free and the draws live in
//! the death pass.
//!
//! Pool indices: the C# links are `Main.npc` slot indices (`ai[0]` the
//! follower, `ai[1]` the leader, `ai[3]`/`realLife` the head). The port's
//! `App::npcs` compacts every frame, so the chain's stable identity is
//! `worm_id` + `seg_index` (the `carrier_index` convention, `npc.rs`);
//! [`assemble_wyvern_chain`] writes both the ai[] links (pool indices at
//! assembly time, the C#'s values) and the stable identity. The follower
//! step resolves its leader through the stable identity, never a stale
//! index.
//!
//! The C# head-vs-follower dispatch reads the stored `ai[1] > 0f &&
//! ai[1] < (float)Main.npc.Length` (a leader SLOT, with 0 the sentinel,
//! `NPC.cs:52478`); the port keys a resolved leader on `seg_index`/stable
//! identity and records the head-at-pool-slot-0 quirk (a first link
//! carrying `ai[1] == 0` flies the head machine in the C#) as a
//! deliberate deviation in the driver's follower branch. A leader that is
//! gone from the compacting pool takes the C# `else` head-flight branch
//! (`:52534-52812`, 88-92 tunables 8/0.07, `:52281-52282`) instead of
//! freezing; an in-range but inactive leader slot is modeled by passing
//! its last-Center link to [`wyvern_follower_step`] (the C# gate has no
//! `active` test, `:52482-52484`).
//!
//! Wiring (N16): `world_sim/npcs.rs::update_wyverns` calls
//! [`wyvern_family_step`] after the per-NPC step (the Destroyer
//! precedent): the pool driver assembles the chain through
//! [`assemble_wyvern_chain`] at the head's first AI turn (the
//! [`WyvernEvents::wants_chain`] gate, drained in-tick BEFORE the orphan
//! switches), resolves each follower's leader by `worm_id`/`seg_index -
//! 1`, runs the orphan deaths (`:52032-52040` / `:52075-52083`) and the
//! noGravity/noTileCollide integration tail (`NPC.cs:91704-91715`/`:91729-91742`). The
//! `realLife` mirror rides `shares_carrier_life` + `carrier_index` (the
//! pool already carries it); the death half's draws are the death pass's
//! (`npc_death_dust` + `npc_hit_effect_d::wyvern_death`).

use crate::npc::{Npc, NpcKind};
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::World;

/// The family membership — the C#'s `type >= 87 && type <= 92` arms
/// (`NPC.cs:52155`/`:52227`/`:52492`/`:52522`/`:90082`). NOT `is_worm()`
/// (the deliberate membership choice — the fixed-count sky flyer never
/// enters the shared worm pass; ANALYSIS "The Wyvern family").
pub fn is_wyvern_family(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::WyvernHead
            | NpcKind::WyvernLegs
            | NpcKind::WyvernBody
            | NpcKind::WyvernBody2
            | NpcKind::WyvernBody3
            | NpcKind::WyvernTail
    )
}

/// The chain length — `for (int m = 0; m < 14; m++)` (`NPC.cs:51769`).
pub const WYVERN_CHAIN_LINKS: u32 = 14;

/// The per-index segment kind (`NPC.cs:51771-51787`): the default 89,
/// legs 88 at m = 1/8, body2 90 at m = 11, body3 91 at m = 12, tail 92
/// at m = 13. `m` is the loop index — the head is NOT one of the 14
/// links (the chain is 15 NPCs long, head + 14).
pub fn wyvern_chain_kind(m: u32) -> NpcKind {
    match m {
        1 | 8 => NpcKind::WyvernLegs,
        11 => NpcKind::WyvernBody2,
        12 => NpcKind::WyvernBody3,
        13 => NpcKind::WyvernTail,
        _ => NpcKind::WyvernBody,
    }
}

/// The follower spacing — `num63 = 42f` for types 87-92
/// (`NPC.cs:52492-52495`; the base `num63 = base.width` never applies).
pub const WYVERN_SEGMENT_SPACING: f32 = 42.0;

/// The head's tunables — `num45 = 11f`, `num46 = 0.25f`
/// (`NPC.cs:52331-52335`; `npc/data.rs::worm_tunables` carries the same
/// row for the shared table's readers).
pub const WYVERN_MAX_SPEED: f32 = 11.0;
pub const WYVERN_ACCEL: f32 = 0.25;

/// The 88-92 default tunables — the C#'s `num46 = 8f`, `num47 = 0.07f`
/// (`NPC.cs:52281-52282`; only the type-87 head overrides to 11/0.25,
/// `:52331-52335`). Read by a follower's head-flight branch (`:52534-52812`)
/// when its stored `ai[1]` leader slot is out of range.
const WYVERN_SEGMENT_MAX_SPEED: f32 = 8.0;
const WYVERN_SEGMENT_ACCEL: f32 = 0.07;

/// The fixed 14-link chain assembly (`NPC.cs:51761-51797`), the
/// `netMode != 1 && type == 87 && ai[0] == 0` block ported whole.
///
/// The C# spawns each link with
/// `NewNPC(source, (int)(pos.X + width/2), (int)(pos.Y + height), kind,
/// whoAmI)` — `NewNPC` sets `Bottom = (X, Y)` (`NPC.cs:81749`), i.e. the
/// child's bottom-centre lands on the parent's bottom-centre
/// (`Entity.cs:128-131`: `position = (X - width/2, Y - height)`). Every
/// link therefore starts stacked on the head's bottom-centre; the first
/// follower pass spreads them. The pixel truncation is the C#'s `(int)`
/// casts (toward zero — `.trunc()`, not `.floor()`).
///
/// `ai[3] = realLife = head` on the head and every link (`:51765-51766`,
/// `:51789-51790`); `ai[1]` the leader's slot, `ai[0]` the follower's
/// slot (`:51791`/`:51793`). `CopyInteractions` (`:51792`) copies the
/// player-interaction flags — the port's fresh head has none set at
/// assembly time (the sim assembles on the spawn tick), so the copy is
/// the identity; the wiring re-copies if it ever assembles later.
///
/// Returns the number of links actually pushed. The C#'s `NewNPC` returns
/// `Main.maxNPCs` (200) when the pool is full (`:81773`), truncating the
/// chain; a 200-slot budget mirrors that here, so a nearly full pool gets
/// a shorter chain instead of an unbounded one.
pub fn assemble_wyvern_chain(npcs: &mut Vec<Npc>, head: usize, next_worm_id: &mut u32) -> u32 {
    // The id-less head takes the next chain id (the port's stable
    // identity — the `update_worms_in` init convention).
    if npcs[head].worm_id == 0 {
        npcs[head].worm_id = *next_worm_id;
        *next_worm_id += 1;
    }
    let wid = npcs[head].worm_id;
    // `:51765-51766` — ai[3] = whoAmI; realLife = whoAmI.
    npcs[head].ai[3] = head as f32;
    npcs[head].seg_index = 0;
    npcs[head].worm_inited = true;
    let (hw, hh) = npcs[head].size();
    // The spawn anchor: `(int)(position.X + width/2), (int)(position.Y +
    // height)` — the head's bottom-centre, truncated (`:51788`).
    let spawn_x = (npcs[head].x + hw * 0.5).trunc();
    let spawn_y = (npcs[head].y + hh).trunc();
    let mut leader = head;
    // `Main.maxNPCs` = 200: the pool budget the C#'s NewNPC loop cannot
    // exceed (`NPC.cs:81773`).
    let free = 200usize.saturating_sub(npcs.len());
    let mut pushed = 0u32;
    for m in 0..WYVERN_CHAIN_LINKS.min(free as u32) {
        let kind = wyvern_chain_kind(m);
        let (cw, ch) = kind.size();
        // `NewNPC`'s Bottom placement (`:81749`, `Entity.cs:130`).
        let mut child = Npc::new(kind, spawn_x - cw * 0.5, spawn_y - ch, 1, 0.0);
        child.worm_id = wid;
        child.seg_index = m + 1;
        child.worm_inited = true;
        let slot = npcs.len();
        // `:51789-51791` — ai[3] = head; realLife = head; ai[1] = leader.
        child.ai[3] = head as f32;
        child.ai[1] = leader as f32;
        npcs.push(child);
        // `:51793` — the leader's ai[0] points at the new link.
        npcs[leader].ai[0] = slot as f32;
        leader = slot;
        pushed += 1;
    }
    pushed
}

/// The per-NPC inputs the machine reads that live on `Main` in the C#.
/// The wiring passes the port's stock values (single-player, classic).
#[derive(Clone, Copy, Debug)]
pub struct WyvernCtx {
    /// `Main.netMode` — the chain-assembly block runs when `!= 1`
    /// (`NPC.cs:51761`); the port is single-player → 0.
    pub net_mode: i32,
    /// `Main.worldSurface` (`Main.cs`'s tile row, `tr_core::World`'s
    /// `world_surface` f64) — the climb gate's player-below-surface test
    /// (`NPC.cs:52674`) compares in TILES against this f64, exactly like
    /// the C#'s `(double)(Center.Y / 16f) > Main.worldSurface`.
    pub world_surface: f64,
    /// The session player's `ZoneCorrupt` (`Main.player[j].ZoneCorrupt`,
    /// the `scene_metrics.zone_corrupt` wiring of `world_sim/npcs.rs::
    /// update_wyverns`, the Plantera `zone_jungle` precedent) — the flag7
    /// scan (`NPC.cs:52629-52636`: any active, non-dead player whose
    /// `ZoneCorrupt` is set clears flag7). The port models one session
    /// player, so the 255-slot scan folds onto this flag times the
    /// `players` slice's live-slot test.
    pub zone_corrupt: bool,
}

/// The side effects the machine cannot apply itself. Everything the
/// `Npc` struct carries (position, velocity, ai, rotation, sprite_dir,
/// target, despawn_timer) is written in place, in C# order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WyvernEvents {
    /// The chain-assembly request (`NPC.cs:51763`: `type == 87 &&
    /// ai[0] == 0` under `netMode != 1`). The caller resolves it through
    /// [`assemble_wyvern_chain`] (the pool + the id counter live outside
    /// the per-NPC step).
    pub wants_chain: bool,
    /// `NPC.realLife` (`NPC.cs:51740-51743`: `ai[3] > 0` mirrors into
    /// realLife). The port's carrier resolution reads the stable
    /// identity instead (`shares_carrier_life` + `worm_id`); the event
    /// carries the C#'s value for the wiring's net sync.
    pub real_life: Option<i32>,
}

/// The `Main.player[this.target]` read after a selection: the C# indexes
/// the 255-slot `Main.player` array (an absent slot is an inactive,
/// non-dead player at the origin, box 20×42); the port's slice holds the
/// session player(s), so an absent/out-of-range slot takes that same
/// `NO_TARGET` origin dummy instead of borrowing `players[0]` (the C#
/// out-of-range fallback to slot 0 belongs to `TargetClosest`'s own commit,
/// `SetTargetTrackingValues`, `NPC.cs:78685-78688`). The style-37 + eye +
/// caster convention.
fn target_player<'a>(players: &'a [TargetCandidate], target: i32) -> &'a TargetCandidate {
    players
        .get(target as usize)
        .unwrap_or(&NO_TARGET)
}

/// `Entity.Center` (`Entity.cs:54`): `position + (width, height) / 2f` —
/// FLOAT halves of the int box (the 32×32 wyvern halves exactly).
fn center(n: &Npc) -> (f32, f32) {
    let (w, h) = n.size();
    (n.x + w * 0.5, n.y + h * 0.5)
}

/// The shared `AI_006_Worms` prologue (`NPC.cs:51717-51763`): the realLife
/// mirror (`:51740-51743`), the invalid/dead-target re-pick (`:51744-51747`),
/// the dead-target `EncourageDespawn(300)` (`:51748-51755`) and the chain
/// assembly request (`:51761-51763`). The driver runs this before the
/// `netMode != 1` orphan switches (`:52000-52085`) — the C# order.
fn wyvern_head_prologue(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
    ticker: u64,
) -> WyvernEvents {
    let mut ev = WyvernEvents::default();
    // `:51717-51735` — the surface-gate `flag` switch: 87 has no case,
    // flag stays false (the wyvern never despawns for altitude).
    // `:51740-51743` — the realLife mirror (13-15's -1 arm excludes 87).
    if npc.ai[3] > 0.0 {
        ev.real_life = Some(npc.ai[3] as i32);
    }
    // `:51744-51747` — the invalid/dead target re-pick. The `== 255`
    // sentinel short-circuits before the player read (the C#'s `||`
    // order); `flag` false drops the surface term.
    {
        let t = npc.target;
        let invalid =
            t < 0 || t == 255 || players.get(t as usize).map_or(false, |p| p.dead);
        if invalid {
            target_closest(npc, world, players, true, 6, ticker);
        }
    }
    // `:51748-51755` — the dead-target despawn discouragement. `flag`
    // false: no `velocity.Y += num10` (that is the diggers' sink).
    let p = target_player(players, npc.target);
    if p.dead {
        npc.encourage_despawn_post_tick(300);
    }
    // `:51761-51763` — the chain assembly (the request; the pool lives
    // outside this step). `ai[0] == 0` is the C#'s exact float compare.
    if ctx.net_mode != 1 && npc.ai[0] == 0.0 {
        ev.wants_chain = true;
    }
    ev
}

/// The wyvern head's per-tick machine — the type-87 path through
/// `AI_006_Worms` (`NPC.cs:51569-52812`), in source order: the prologue
/// plus the no-leader `else` fly path (`:52534-52812`). The follower
/// branch is [`wyvern_follower_step`]. [`wyvern_family_step`] calls the
/// split [`wyvern_head_prologue`] / [`wyvern_head_fly`] pair directly so
/// the head's orphan-follower switch (`:52051`/`:52075-52083`) lands
/// between them, exactly like the C# (`:51744-51755` before `:52075`).
///
/// RNG-free by construction (module docs) — no RNG parameter.
pub fn wyvern_head_step(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
    ticker: u64,
) -> WyvernEvents {
    let ev = wyvern_head_prologue(npc, world, players, ctx, ticker);
    wyvern_head_fly(npc, world, players, ctx);
    ev
}

/// The type-87 fly tail after the prologue and the orphan switch
/// (`NPC.cs:52227-52812`): `flag3 = true` always (`:52155-52158`), the
/// velocity-sign sprite flip (`:52227-52237`), the 11/0.25 tunables
/// (`:52331-52335`) and the shared fly machine (no dig sound: type 87 is
/// excluded at `:52587`; the `:52813-52865` tail excludes 87 as well).
fn wyvern_head_fly(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
) {
    // `:52227-52237` — the spriteDirection flip from the velocity sign.
    if npc.vx < 0.0 {
        npc.sprite_dir = 1;
    } else if npc.vx > 0.0 {
        npc.sprite_dir = -1;
    }
    wyvern_fly_machine(
        npc,
        world,
        players,
        ctx,
        WYVERN_MAX_SPEED,
        WYVERN_ACCEL,
        true,
    );
}

/// The shared fly machine of the 87-92 head-flight branch
/// (`NPC.cs:52385-52812`): the snapped player aim scaled to the max speed,
/// the flag6/flag7 corruption gate (`:52614-52662`), the type-87-only
/// altitude gates (`:52663-52690`), the shared three-arm accel steer
/// (`:52723-52810`) and the `atan2 + PI/2` rotation (`:52812`).
///
/// `max_speed`/`accel` are the C#'s `num46`/`num47`: 11/0.25 for the
/// type-87 head (`:52331-52335`), the 88-92 default row 8/0.07 for a
/// follower running the `else` branch (`:52281-52282`). `type_87_gates`
/// enables the `if (type == 87)` arm (`:52664`) and selects the head's
/// no-dig-sound gate: the dig roar (`:52587-52607`) plays for every type
/// except 87/117/412/454/621, so 88-92 reach it and type 87 does not.
fn wyvern_fly_machine(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
    max_speed: f32,
    accel: f32,
    type_87_gates: bool,
) {
    // `:52385-52387` — the aim starts at the player's Centre.
    let (mut cx, mut cy) = center(npc);
    let p = target_player(players, npc.target);
    let mut num48 = p.x + p.width as f32 * 0.5;
    let mut num49 = p.y + p.height as f32 * 0.5;
    // `:52466-52471` — the 16-px snap: `(int)(v / 16f) * 16` on both
    // ends, then the delta. The `(int)` casts truncate toward zero.
    num48 = ((num48 / 16.0).trunc() as i32 * 16) as f32;
    num49 = ((num49 / 16.0).trunc() as i32 * 16) as f32;
    cx = ((cx / 16.0).trunc() as i32 * 16) as f32;
    cy = ((cy / 16.0).trunc() as i32 * 16) as f32;
    num48 -= cx;
    num49 -= cy;
    // `:52477` — the pre-branch snapped distance (`num63`).
    let num62 = (num48 * num48 + num49 * num49).sqrt();
    // `:52587-52607` — the dig-roar block (type 87 is in the exclusion
    // list; the 88-92 follower head-flight branch reaches it). The delay
    // is `(int)clamp(num63 / 40, 10, 20)` and the sound is PlaySound(15).
    if !type_87_gates && npc.sound_delay == 0 {
        npc.sound_delay = (num62 / 40.0).clamp(10.0, 20.0) as i32;
        npc.wants_sound.push(crate::npc::NpcSoundRequest {
            cue: crate::npc::NpcSoundCue::Roar(1),
            x: npc.x,
            y: npc.y,
        });
    }
    // `:52608-52613` — the snapped aim scaled to the max speed. num62 is
    // computed from the snapped delta (the C# recomputes `num63`). The
    // zero-distance case (the aim lands on the snapped player centre)
    // divides by zero exactly like the C# — num67 = ∞, the zero deltas
    // become NaN, and every comparison below is false on NaN in BOTH
    // languages (IEEE), so the steer takes the same arms; verbatim.
    let num65 = num48.abs();
    let num66 = num49.abs();
    let num67 = max_speed / num62;
    num48 *= num67;
    num49 *= num67;
    // `:52614-52626` — flag6. The type-tested terms (7/13 corrupt,
    // 513/510 desert) never fire for 87-92, but the `|| player.dead`
    // disjunct is NOT type-gated: a dead target arms flag6 for the
    // wyvern too.
    if p.dead {
        // `:52629-52636` — flag7: no active, non-dead player in the
        // corruption (`Main.player[j].ZoneCorrupt`). The C# scans all 255
        // slots; the port models the one session player, whose
        // `ZoneCorrupt` rides `ctx.zone_corrupt` (`scene_metrics.
        // zone_corrupt`, wired in `world_sim/npcs.rs::update_wyverns`).
        let flag7 = !(ctx.zone_corrupt && players.iter().any(|q| q.active && !q.dead));
        if flag7 {
            // `:52639-52658` — the `netMode != 1` deep-underground chain
            // kill. `(double)(position.Y / 16f)` is an f32 divide then
            // an f64 compare; `Main.maxTilesY` is the world height. The
            // C# silently deactivates the head (`active = false`, `life = 0`)
            // and walks `ai[0]` deactivating every downstream link in the
            // same block — NO HitEffect/checkDead/loot/RNG. The port's
            // `hp = 0` + `moon_despawn_kill` is the silent `active = false`
            // bypass; the driver (`wyvern_family_step`) cascades it over the
            // rest of the chain before the next slot runs.
            if ctx.net_mode != 1
                && (npc.y / 16.0) as f64 > (world.rock_layer + world.height as f64) / 2.0
            {
                npc.hp = 0;
                npc.moon_despawn_kill = true;
            }
            // `:52659-52660` — the snapped aim is replaced with straight
            // down. The type-87 climb gate below also fires on
            // `player.dead` regardless; for 88-92 there is no altitude
            // gate and the steer reads this overridden aim.
            num48 = 0.0;
            num49 = max_speed;
        }
    }
    // `:52663-52690` — the ALTITUDE GATES (flag8), the `if (type == 87)`
    // arm only; 88-92 keep flag8 false and go straight to the steer.
    let mut flag8 = false;
    if type_87_gates {
        // `:52666-52673` — the reversal turn-boost: any axis of the
        // velocity opposes the aim, the Manhattan speed exceeds
        // `accel/2`, and the snapped distance is under 300 px → flag8;
        // below the max speed the whole velocity scales ×1.1 (BOTH axes,
        // one Vector2 multiply).
        if ((npc.vx > 0.0 && num48 < 0.0)
            || (npc.vx < 0.0 && num48 > 0.0)
            || (npc.vy > 0.0 && num49 < 0.0)
            || (npc.vy < 0.0 && num49 > 0.0))
            && npc.vx.abs() + npc.vy.abs() > accel / 2.0
            && num62 < 300.0
        {
            flag8 = true;
            if npc.vx.abs() + npc.vy.abs() < max_speed {
                npc.vx *= 1.1;
                npc.vy *= 1.1;
            }
        }
        // `:52674-52689` — the climb rule: the head's centre below the
        // player's centre, OR the player's centre below the surface (the
        // f64 tile compare), OR the player dead → flag8; keep the
        // horizontal speed under max_speed/2 (the ×1.1 ramp, the vx == 0
        // kick `-direction`) else climb while vy > -max_speed.
        let (_, hcy) = center(npc);
        let pcy = p.y + p.height as f32 * 0.5;
        if hcy > pcy || ((pcy / 16.0) as f64) > ctx.world_surface || p.dead {
            flag8 = true;
            if npc.vx.abs() < max_speed / 2.0 {
                if npc.vx == 0.0 {
                    npc.vx -= npc.facing as f32;
                }
                npc.vx *= 1.1;
            } else if npc.vy > 0.0 - max_speed {
                npc.vy -= accel;
            }
        }
    }
    // `:52723-52810` — the shared three-arm accel steer, verbatim. The
    // type-87 head reaches it whenever neither altitude gate fired; the
    // 88-92 followers always reach it (flag8 stays false).
    if !flag8 {
        steer_toward_aim(npc, num48, num49, num65, num66, max_speed, accel);
    }
    // `:52812` — the head rotation: atan2(vy, vx) + PI/2 (the C#'s
    // `(float)Math.PI / 2f`, NOT the followers' 1.57f literal — the two
    // constants differ in the last ulp and stay distinct).
    npc.rotation = (npc.vy as f64).atan2(npc.vx as f64) as f32 + std::f32::consts::FRAC_PI_2;
}

/// The shared three-arm accel steer (`NPC.cs:52723-52810`), verbatim —
/// the same-sign arm with the two cross-brakes, the |num48| > |num49|
/// arm and its mirror. `num65`/`num66` are the PRE-scale |aim| halves
/// (`:52609-52610`), captured before the ×num67 scale.
fn steer_toward_aim(
    npc: &mut Npc,
    num48: f32,
    num49: f32,
    num65: f32,
    num66: f32,
    num45: f32,
    num46: f32,
) {
    // `:52725-52765` — any axis already agrees with the aim.
    if (npc.vx > 0.0 && num48 > 0.0)
        || (npc.vx < 0.0 && num48 < 0.0)
        || (npc.vy > 0.0 && num49 > 0.0)
        || (npc.vy < 0.0 && num49 < 0.0)
    {
        // `:52727-52742` — ±num46 per axis toward the aim.
        if npc.vx < num48 {
            npc.vx += num46;
        } else if npc.vx > num48 {
            npc.vx -= num46;
        }
        if npc.vy < num49 {
            npc.vy += num46;
        } else if npc.vy > num49 {
            npc.vy -= num46;
        }
        // `:52743-52753` — the Y cross-brake: the aim is nearly
        // horizontal (|num49| < num45*0.2) and X opposes it → vy ±num46*2
        // along its own sign.
        if num49.abs() < num45 * 0.2
            && ((npc.vx > 0.0 && num48 < 0.0) || (npc.vx < 0.0 && num48 > 0.0))
        {
            if npc.vy > 0.0 {
                npc.vy += num46 * 2.0;
            } else {
                npc.vy -= num46 * 2.0;
            }
        }
        // `:52754-52764` — the X mirror.
        if num48.abs() < num45 * 0.2
            && ((npc.vy > 0.0 && num49 < 0.0) || (npc.vy < 0.0 && num49 > 0.0))
        {
            if npc.vx > 0.0 {
                npc.vx += num46 * 2.0;
            } else {
                npc.vx -= num46 * 2.0;
            }
        }
    }
    // `:52766-52787` — the X-dominant arm: ±num46*1.1 on X, and below
    // half speed the Y sign-assist ±num46.
    else if num65 > num66 {
        if npc.vx < num48 {
            npc.vx += num46 * 1.1;
        } else if npc.vx > num48 {
            npc.vx -= num46 * 1.1;
        }
        if npc.vx.abs() + npc.vy.abs() < num45 * 0.5 {
            if npc.vy > 0.0 {
                npc.vy += num46;
            } else {
                npc.vy -= num46;
            }
        }
    }
    // `:52788-52810` — the Y mirror.
    else {
        if npc.vy < num49 {
            npc.vy += num46 * 1.1;
        } else if npc.vy > num49 {
            npc.vy -= num46 * 1.1;
        }
        if npc.vx.abs() + npc.vy.abs() < num45 * 0.5 {
            if npc.vx > 0.0 {
                npc.vx += num46;
            } else {
                npc.vx -= num46;
            }
        }
    }
}

/// The follower's `else` head-flight branch (`NPC.cs:52534-52812`) for the
/// 88-92 links: `flag3` is true (`:52155-52158`), the tunables are the
/// 88-92 defaults 8/0.07 (`:52281-52282`), and the `if (type == 87)`
/// altitude gates (`:52664-52690`) do not run — only the shared fly
/// machine (including the dig roar, `:52587-52607`).
fn wyvern_follower_fly(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
) {
    wyvern_fly_machine(
        npc,
        world,
        players,
        ctx,
        WYVERN_SEGMENT_MAX_SPEED,
        WYVERN_SEGMENT_ACCEL,
        false,
    );
}

/// The wyvern follower's per-tick step — the `ai[1]` dispatch of
/// `AI_006_Worms` (`NPC.cs:52227-52533`). The shared follow model is
/// FAITHFUL per the audit (T2a: a direct leader snap, not position
/// history); this fn is the wyvern-parameterised copy the family driver
/// calls — the shared worm pass keeps its own (R77's lane; the family
/// never enters it).
///
/// `Some(leader)` is the in-range follower branch (`:52478-52533`): the
/// C# gate is only `ai[1] > 0f && ai[1] < (float)Main.npc.Length`
/// (`Main.npc.Length = 201`, `Main.cs:1724`) — NO `active` test, so an
/// inactive slot still supplies its last `Center` (`:52482-52484`; the
/// `try/catch` cannot throw for an in-range index). `leader` is that
/// last-Center link; the fn rotates `+1.57f` (`:52489`), snaps to the
/// 42-px spacing (87-92, `:52492-52495`), zeroes the velocity and moves
/// the position (`:52519-52521`), then flips the sprite from the step
/// sign (`:52522-52532`). The pre-branch velocity-sign flip
/// (`:52227-52237`) runs before both branches for every 87-92 link.
///
/// `None` is the `else` branch (`:52534-52812`): `ai[1] <= 0` or out of
/// range — the head-flight machine (`wyvern_follower_fly`). The orphan
/// switches are the driver's (`:52000-52085`), not this fn's.
///
/// The port's stable-identity leader resolution keeps the documented
/// `ai[1] == 0` dispatch deviation (a resolved leader is `Some` even at
/// pool slot 0); a link whose leader is gone from the compacting pool is
/// `None` and takes the head-flight branch (the C# fallback for a slot
/// out of range; the pool does not retain an inactive slot's last Center).
pub fn wyvern_follower_step(
    npc: &mut Npc,
    leader: Option<&Npc>,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
) {
    // `NPC.cs:52227-52237` — the pre-branch velocity-sign sprite flip runs
    // for every 87-92 link, followers included, BEFORE the leader dispatch
    // (the follower branch zeroes the velocity afterwards and re-flips from
    // the scaled step sign below). A struck segment still carries the
    // knockback velocity on this tick.
    if npc.vx < 0.0 {
        npc.sprite_dir = 1;
    } else if npc.vx > 0.0 {
        npc.sprite_dir = -1;
    }
    let Some(leader) = leader else {
        // `:52534-52812` — the head-flight branch (`flag3` true).
        wyvern_follower_fly(npc, world, players, ctx);
        return;
    };
    let (cx, cy) = center(npc);
    let (lcx, lcy) = center(leader);
    let mut num48 = lcx - cx;
    let mut num49 = lcy - cy;
    // `:52489` — the follower rotation: atan2 + the 1.57f LITERAL (the
    // C# uses 1.57f here, Math.PI/2 on the head — distinct constants).
    npc.rotation = (num49 as f64).atan2(num48 as f64) as f32 + 1.57;
    // `:52490-52518` — the spacing snap: num64 = 42 for 87-92
    // (`:52492-52495`), num63 = (dist - 42) / dist.
    let num62 = (num48 * num48 + num49 * num49).sqrt();
    let num63 = WYVERN_SEGMENT_SPACING;
    let scale = (num62 - num63) / num62;
    num48 *= scale;
    num49 *= scale;
    // `:52519-52521` — velocity zeroed, position stepped.
    npc.vx = 0.0;
    npc.vy = 0.0;
    npc.x += num48;
    npc.y += num49;
    // `:52522-52532` — the step-sign sprite flip (the wyvern arm of the
    // 87-92/454-459/621-623 group).
    if num48 < 0.0 {
        npc.sprite_dir = 1;
    } else if num48 > 0.0 {
        npc.sprite_dir = -1;
    }
}

/// The orphan switches' slot read (`NPC.cs:52032`/`:52075`): the linked
/// slot is "alive" when the chain carries that `seg_index` with hp > 0
/// and aiStyle 6 — the port's `Main.npc[ai[x]].active && aiStyle ==`
/// stand-in over the stable identity (the compacting pool has no dead
/// slots; a struck-to-death link's hp = 0 is the `active = false`).
fn wyvern_link_alive(npcs: &[Npc], wid: u32, seg: u32) -> bool {
    npcs.iter()
        .any(|n| n.worm_id == wid && n.seg_index == seg && n.hp > 0 && n.kind.ai_style() == 6)
}

/// The family's POOL driver (N16 wiring) — the whole type-87..92 path of
/// `AI_006_Worms` over the pool, in the C#'s per-slot order: the head's
/// chain assembly FIRST (`:51763-51796` — the assembly runs before the
/// orphan switches in the same tick, so a fresh head always has its
/// follower by the `:52075` check), the realLife pool (`NPC.cs:82358-
/// 82363` — parked damage pays the carrier, then every link mirrors the
/// head's life/lifeMax; the destroyer driver's convention), then one
/// pass in ascending slot order (= ascending `seg_index` within a chain,
/// the spawn pushes head→tail — each follower reads its leader's
/// already-updated SAME-TICK position):
/// - the head (seg 0): the prologue (`:51736-51760`), the orphan-follower
///   death (`:52051`/`:52075-52083`), the type-87 fly tail
///   (`:52227-52812`), the noGravity/noTileCollide integration tail
///   (`NPC.cs:91712-91715` dead-band X snap + `:91735-91737` stamps + raw
///   `position += velocity`);
/// - a follower (seg > 0): the shared prologue's target re-pick
///   (`:51744-51747`), the dead-target `EncourageDespawn(300)`
///   (`:51748-51755` — 87-92 have no surface-gate case), the orphan-leader
///   death (`:52000-52042` + `:52043-52085`), [`wyvern_follower_step`] with
///   the leader resolved by `worm_id`/`seg_index - 1` (never a stale ai[]
///   index), the same integration tail (the follower's velocity is zeroed —
///   a no-op move, the C#'s own).
///
/// The orphan deaths write `hp = 0` (the port's `active = false`
/// convention); the death retain + the death-sound pass own the rest.
/// The C#'s `checkDead` runs per slot there — the port batches it (the
/// recorded S1-E-21c deviation); the HitEffect death half is paid on that
/// retain (`npc_death_dust`'s 87 arm + `npc_hit_effect_d::wyvern_death`)
/// for the head AND (since `checkDead` returns early for a carrier link,
/// `NPC.cs:78998`, but `HitEffect()` runs before it at `:52035`/`:52078`)
/// for every dead wyvern follower, not inside this pass. A02-0067: those
/// 62-64 draws therefore land at the death retain later in the same tick
/// (pool order, after every NPC slot), not at the link's own AI turn — the
/// documented RNG-order deviation (S1-E-21c; ANALYSIS "The wyvern wiring
/// (N16)"); the flag7
/// deep-underground kill (`:52639-52658`) is a silent `active = false`
/// (`hp = 0` + `moon_despawn_kill`, no HitEffect/checkDead/RNG, draw-free
/// in both) and drops the whole chain in the head's own tick.
///
/// The step takes no RNG parameter: [`wyvern_head_step`],
/// [`wyvern_follower_step`] and [`assemble_wyvern_chain`] draw nothing, so
/// no caller stream is needed here (the death half draws on the
/// `UpdateNpcs` stream from the death pass).
pub fn wyvern_family_step(
    npcs: &mut Vec<Npc>,
    world: &World,
    players: &[TargetCandidate],
    ctx: &WyvernCtx,
    next_worm_id: &mut u32,
    ticker: u64,
) {
    // The C# reads `Main.player[target]` from the fixed 255-slot array
    // (`NPC.cs:52386-52387`): an absent slot is an inactive, non-dead
    // player at the origin (20×42), so vanilla wyverns keep flying with no
    // player on the map. Substitute the same `NO_TARGET` dummy for an
    // empty slice instead of freezing the family (`target_player` falls
    // back to slot 0 like `TargetClosest`'s clamp, `:78685-78688`).
    let default_players = [crate::npc_target::NO_TARGET];
    let players: &[TargetCandidate] = if players.is_empty() {
        &default_players
    } else {
        players
    };
    // 1. The chain assembly at the head's first AI turn (`ai[0] == 0`
    // under netMode != 1 — the exact `:51761-51763` gates). The request
    // comes from the same step the head runs below; draining it here
    // keeps the C#'s within-tick order (assembly BEFORE the orphan
    // switch). `CopyInteractions` (`:51792`) is the identity — the sim
    // assembles on the spawn tick (the module docs).
    if ctx.net_mode != 1 {
        let heads: Vec<usize> = npcs
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == NpcKind::WyvernHead && n.hp > 0 && n.ai[0] == 0.0)
            .map(|(i, _)| i)
            .collect();
        for head in heads {
            assemble_wyvern_chain(npcs, head, next_worm_id);
        }
    }
    // 2. The realLife pool (`NPC.cs:82358-82363`) — the destroyer
    // driver's convention: parked damage pays the carrier, then the
    // links mirror the head's life/lifeMax.
    let mut carrier_of = std::collections::HashMap::new();
    for (i, n) in npcs.iter().enumerate() {
        if n.kind == NpcKind::WyvernHead && n.seg_index == 0 && n.worm_id != 0 {
            carrier_of.insert(n.worm_id, i);
        }
    }
    for i in 0..npcs.len() {
        if !is_wyvern_family(npcs[i].kind) {
            continue;
        }
        let dmg = npcs[i].pending_pool_damage;
        if dmg != 0 {
            npcs[i].pending_pool_damage = 0;
            if let Some(&c) = carrier_of.get(&npcs[i].worm_id) {
                npcs[c].hp -= dmg;
            }
        }
    }
    for i in 0..npcs.len() {
        if !is_wyvern_family(npcs[i].kind) || npcs[i].seg_index == 0 {
            continue;
        }
        if let Some(&c) = carrier_of.get(&npcs[i].worm_id) {
            npcs[i].hp = npcs[c].hp;
            npcs[i].max_hp = npcs[c].max_hp;
        }
    }
    // 3. The machine pass, ascending slot order (the worm pass's
    // heads-first convention — one chain's head precedes its links).
    for i in 0..npcs.len() {
        if !is_wyvern_family(npcs[i].kind) || npcs[i].hp <= 0 {
            continue;
        }
        if npcs[i].seg_index == 0 {
            // `NPC.cs:51736-51760` — the AI prologue (realLife mirror,
            // invalid/dead-target re-pick, dead-target
            // `EncourageDespawn(300)`) plus the chain gate
            // (`:51761-51763`; assembly `:51765-51796`) runs BEFORE the
            // `netMode != 1` orphan switches (`:52000-52085`), so the
            // head's orphan-FOLLOWER switch (`:52051` + `:52075-52083`,
            // 87 checks `ai[0]`) lands after it, exactly like the C#.
            // `hp > 0` is the port's `active` stand-in — the compacting
            // pool has no dead slots (the worm pass's convention).
            let _ev = wyvern_head_prologue(&mut npcs[i], world, players, ctx, ticker);
            // `:52051` + `:52075-52083` — the head's orphan-follower
            // switch. The C# `return` at `:52082` exits `AI_006_Worms`
            // only: the fly tail is skipped, but `NPC.UpdateNPC` still
            // runs its integration tail below (`NPC.cs:91712-91715` +
            // `:91735-91742`).
            let orphan_dead = ctx.net_mode != 1 && !wyvern_link_alive(npcs, npcs[i].worm_id, 1);
            if orphan_dead {
                npcs[i].hp = 0;
            } else {
                // `:52227-52812` — the head fly tail.
                // The `wants_chain` request was drained in step 1 (the same
                // gate); `real_life` rides the carrier mirror above — the
                // port's net sync reads `worm_id` (the module docs).
                wyvern_head_fly(&mut npcs[i], world, players, ctx);
                // `:52641-52653` — the flag7 deep-underground kill
                // deactivates the whole chain in the same block (the C#
                // walks `ai[0]`): silently drop every downstream link now
                // so the followers never run their prologue this tick
                // (the C# `if (!active) return;`, `NPC.cs:91541-91544`).
                if ctx.net_mode != 1
                    && npcs[i].moon_despawn_kill
                    && npcs[i].kind == NpcKind::WyvernHead
                {
                    let (wid, seg) = (npcs[i].worm_id, npcs[i].seg_index);
                    if wid != 0 {
                        for j in 0..npcs.len() {
                            if npcs[j].worm_id == wid
                                && npcs[j].seg_index > seg
                                && npcs[j].kind.ai_style() == 6
                            {
                                npcs[j].hp = 0;
                                npcs[j].moon_despawn_kill = true;
                            }
                        }
                    }
                }
            }
        } else {
            // `:51744-51747` — the shared prologue's target re-pick runs
            // for EVERY family NPC, followers included, before the orphan
            // switches; the head's step already ran its own copy. `flag`
            // is false for 87-92 (no surface-gate case, `:51717-51735`),
            // so only the invalid/dead terms remain; `== 255`
            // short-circuits the player read (the C#'s `||` order).
            let t = npcs[i].target;
            let invalid =
                t < 0 || t == 255 || players.get(t as usize).map_or(false, |p| p.dead);
            if invalid {
                target_closest(&mut npcs[i], world, players, true, 6, ticker);
            }
            // `:51748-51755` — the dead-target despawn discouragement
            // (before the orphan switches in the C#). No flag sink
            // (87-92 have no surface-gate case); the head's own step ran
            // this too.
            if target_player(players, npcs[i].target).dead {
                npcs[i].encourage_despawn_post_tick(300);
            }
            // The orphan-LEADER death — the FIRST switch (`:52000-52042`,
            // case 88-92): 88-92 check `ai[1]` (the leader). `:52478` —
            // the C# DISPATCH gate is the stored `ai[1] > 0f && ai[1] <
            // (float)Main.npc.Length`, a stored leader slot, not the stable
            // segment identity. For a genuine wyvern chain that gate is
            // always true: 87-92 are in `NPCID.Sets.CannotSpawnInSlot0`
            // (`NPCID.cs:4813`) and `GetAvailableNPCSlot` forces the start
            // slot to 1 (`NPC.cs:81780-81783`), so the head never occupies
            // slot 0 and the first link's `ai[1]` is never 0 (the old
            // ai[1] == 0 quirk note is refuted). The port keys the dispatch
            // on `seg_index`/`worm_id` (the compacting pool has no stable
            // spawn slot); the one remaining, client-only deviation — a
            // dead leader's last Center (`:52483-52484`) — is declared in
            // the client branch below and docs/ANALYSIS.md.
            let (wid, seg) = (npcs[i].worm_id, npcs[i].seg_index);
            let li = npcs.iter().position(|n| {
                n.worm_id == wid && n.seg_index == seg - 1 && n.hp > 0 && n.kind.ai_style() == 6
            });
            // The orphan-FOLLOWER death — the SECOND switch ALSO lists
            // 88/89/90/91 (`:52043-52085`): every segment but the TAIL
            // (92) checks `ai[0]` too. A removed middle link therefore
            // kills the chain BOTH ways in one pass: the downstream
            // links lose their leader, the upstream links lose their
            // follower (the just-written hp = 0 is visible to the next
            // slot — the C#'s `active = false` + slot order).
            let follower_gone =
                npcs[i].kind != NpcKind::WyvernTail && !wyvern_link_alive(npcs, wid, seg + 1);
            match li {
                // The leader always precedes the follower in the pool
                // (the assembly pushes head→tail; `NewNPC`'s
                // `Start = whoAmI` gives every child a higher slot,
                // `NPC.cs:81729`) — the guard keeps the split sound.
                Some(li) if li < i && !(ctx.net_mode != 1 && follower_gone) => {
                    let (front, rest) = npcs.split_at_mut(i);
                    wyvern_follower_step(&mut rest[0], Some(&front[li]), world, players, ctx);
                }
                _ => {
                    if ctx.net_mode != 1 {
                        // `:52032-52039` / `:52075-52082` — the orphan
                        // switch's `return` exits `AI_006_Worms` only: the
                        // follower step is skipped, but the `UpdateNPC`
                        // integration tail below still runs this tick.
                        npcs[i].hp = 0;
                    } else if let Some(li) = li.filter(|&l| l < i) {
                        // The client keeps flying (the orphan switches
                        // never ran). `NPC.cs:52478-52533` reads
                        // `Main.npc[(int)ai[1]].Center` without an `active`
                        // test (`:52483-52484`), so an inactive/dead leader
                        // slot still snaps to its last Center. The compacting
                        // pool resolves only live links (`li` requires
                        // `hp > 0`), so a dead/removed leader takes the
                        // `else` head-flight branch (`:52534-52812`) instead
                        // of snapping — documented deviation (needs a
                        // last-Center tombstone for exact parity).
                        let (front, rest) = npcs.split_at_mut(i);
                        wyvern_follower_step(&mut rest[0], Some(&front[li]), world, players, ctx);
                    } else {
                        wyvern_follower_step(&mut npcs[i], None, world, players, ctx);
                    }
                }
            }
        }
        // The noGravity/noTileCollide integration tail (`NPC.cs:91712-
        // 91715` + `:91735-91742`): the dead-band X snap (the DOUBLE
        // compare), then the raw move. `integrate_no_tile_collide` itself
        // re-runs the same X snap and stamps `oldPosition`/`oldDirection`
        // (`NPC.cs:91735-91737`), so the stamps live only there (the C#
        // keeps them INSIDE the noTileCollide integration, after the snap).
        // The WetCollision water-perishable tail (`:91738-91741`) runs
        // inside `integrate_no_tile_collide` (`npc.rs`: `remove_buff`
        // 24/323/120); the family's only immunity row is [31] (Confused,
        // `BuffID.cs:215`).
        if (npcs[i].vx as f64) < 0.005 && (npcs[i].vx as f64) > -0.005 {
            npcs[i].vx = 0.0;
        }
        npcs[i].integrate_no_tile_collide(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 50.0;
        w
    }

    fn head(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::WyvernHead, x, y, 1, 0.0);
        n.target = 0;
        n
    }

    fn ctx() -> WyvernCtx {
        WyvernCtx { net_mode: 0, world_surface: 50.0, zone_corrupt: false }
    }

    /// `NPC.cs:9979-10086` — the six SetDefaults rows, field by field,
    /// through the port's kind tables.
    #[test]
    fn the_wyvern_defaults_match_the_csharp_rows() {
        let kinds = [
            NpcKind::WyvernHead,
            NpcKind::WyvernLegs,
            NpcKind::WyvernBody,
            NpcKind::WyvernBody2,
            NpcKind::WyvernBody3,
            NpcKind::WyvernTail,
        ];
        for k in kinds {
            assert_eq!(k.size(), (32.0, 32.0), "{k:?} box");
            assert_eq!(k.max_hp(), 4000, "{k:?} lifeMax");
            assert_eq!(k.ai_style(), 6, "{k:?} aiStyle");
            let n = Npc::new(k, 0.0, 0.0, 1, 0.0);
            assert_eq!(n.knock_back_resist(), 0.0, "{k:?} kb");
        }
        assert_eq!(NpcKind::WyvernHead.contact_damage(), 80);
        assert_eq!(Npc::new(NpcKind::WyvernHead, 0.0, 0.0, 1, 0.0).defense(), 10);
        for k in &kinds[1..] {
            assert_eq!(k.contact_damage(), 40, "{k:?} dmg");
            assert_eq!(Npc::new(*k, 0.0, 0.0, 1, 0.0).defense(), 20, "{k:?} def");
        }
        // The value rows: 10000 everywhere except the plain body's 2000
        // (`NPC.cs:10029`).
        assert_eq!(Npc::new(NpcKind::WyvernHead, 0.0, 0.0, 1, 0.0).value(), 10000.0);
        assert_eq!(Npc::new(NpcKind::WyvernBody, 0.0, 0.0, 1, 0.0).value(), 2000.0);
        assert_eq!(Npc::new(NpcKind::WyvernTail, 0.0, 0.0, 1, 0.0).value(), 10000.0);
        // The hit/death cues (`NPC.cs:9990-9991`).
        assert_eq!(NpcKind::WyvernHead.hit_sound(), Some("NPC_Hit_7"));
        assert_eq!(NpcKind::WyvernTail.death_sound(), Some("NPC_Killed_8"));
        // The tunables + spacing (`:52331-52335`, `:52492-52495`).
        assert_eq!(NpcKind::WyvernHead.worm_tunables(), (11.0, 0.25));
        assert_eq!(WYVERN_SEGMENT_SPACING, 42.0);
    }

    /// `NPC.cs:51771-51787` — the per-index kind table: legs at 1/8,
    /// body2 at 11, body3 at 12, tail at 13, body everywhere else.
    #[test]
    fn the_chain_kinds_follow_the_index_table() {
        let expect = [
            NpcKind::WyvernBody,  // m=0
            NpcKind::WyvernLegs,  // m=1
            NpcKind::WyvernBody,  // m=2
            NpcKind::WyvernBody,  // m=3
            NpcKind::WyvernBody,  // m=4
            NpcKind::WyvernBody,  // m=5
            NpcKind::WyvernBody,  // m=6
            NpcKind::WyvernBody,  // m=7
            NpcKind::WyvernLegs,  // m=8
            NpcKind::WyvernBody,  // m=9
            NpcKind::WyvernBody,  // m=10
            NpcKind::WyvernBody2, // m=11
            NpcKind::WyvernBody3, // m=12
            NpcKind::WyvernTail,  // m=13
        ];
        for (m, k) in expect.iter().enumerate() {
            assert_eq!(wyvern_chain_kind(m as u32), *k, "m={m}");
        }
    }

    /// `NPC.cs:51761-51797` — the assembly: 14 links, the ai[]/realLife
    /// links, the Bottom placement (every link stacked on the head's
    /// bottom-centre, `:81749` + `Entity.cs:130`), the stable identity.
    #[test]
    fn the_chain_assembles_fourteen_links_with_the_csharp_links() {
        let mut npcs = vec![head(1000.0, 500.0)];
        let mut next_id = 7u32;
        let n = assemble_wyvern_chain(&mut npcs, 0, &mut next_id);
        assert_eq!(n, 14);
        assert_eq!(npcs.len(), 15);
        assert_eq!(next_id, 8);
        assert_eq!(npcs[0].worm_id, 7);
        assert_eq!(npcs[0].ai[3], 0.0); // ai[3] = whoAmI = 0
        // The head's bottom-centre: (1000 + 16, 500 + 32) = (1016, 532).
        // Every 32x32 link's top-left: (1016 - 16, 532 - 32) = (1000, 500).
        for m in 0..14u32 {
            let i = m as usize + 1;
            assert_eq!(npcs[i].kind, wyvern_chain_kind(m), "link {m}");
            assert_eq!(npcs[i].x, 1000.0, "link {m} x (Bottom placement)");
            assert_eq!(npcs[i].y, 500.0, "link {m} y");
            assert_eq!(npcs[i].worm_id, 7);
            assert_eq!(npcs[i].seg_index, m + 1);
            assert_eq!(npcs[i].ai[3], 0.0, "ai[3] = head slot");
            assert_eq!(npcs[i].ai[1], (i - 1) as f32, "ai[1] = leader slot");
            assert_eq!(npcs[i - 1].ai[0], i as f32, "leader ai[0] = follower");
            assert_eq!(npcs[i].hp, 4000);
        }
        // The tail's ai[0] stays 0 — it ends the chain.
        assert_eq!(npcs[14].ai[0], 0.0);
    }

    /// The assembly truncates the spawn anchor toward zero (the C#'s
    /// `(int)` casts, `:51788`) — a fractional head position lands the
    /// links on the truncated bottom-centre, not the rounded one.
    #[test]
    fn the_chain_spawn_anchor_truncates_like_the_int_casts() {
        let mut npcs = vec![head(1000.9, 500.7)];
        let mut id = 1u32;
        assemble_wyvern_chain(&mut npcs, 0, &mut id);
        // (int)(1000.9 + 16) = 1016; (int)(500.7 + 32) = 532.
        assert_eq!(npcs[1].x, 1016.0 - 16.0);
        assert_eq!(npcs[1].y, 532.0 - 32.0);
        // The C#'s cast is a TRUNCATION toward zero, not `.floor()`: west of
        // x = 0 / north of y = 0 the two differ. (int)(-1000.9 + 16) =
        // (int)(-984.9) = -984 (floor: -985); (int)(-500.7 + 32) =
        // (int)(-468.7) = -468 (floor: -469).
        let mut neg = vec![head(-1000.9, -500.7)];
        let mut id = 1u32;
        assemble_wyvern_chain(&mut neg, 0, &mut id);
        assert_eq!(neg[1].x, -984.0 - 16.0);
        assert_eq!(neg[1].y, -468.0 - 32.0);
    }

    /// `NPC.cs:52664-52673` (+ the type-87 tunables `:52331-52335`) — the
    /// reversal turn-boost: an opposing aim inside 300 px with Manhattan
    /// speed over `num47 / 2f` (0.125) and under `num46` (11) scales BOTH
    /// velocity axes ×1.1 and skips the steer (flag8).
    #[test]
    fn the_reversal_gate_boosts_the_velocity_inside_300px() {
        let w = air();
        // Head at (1600, 400) centre (1616, 416); player at (1625, 400)
        // centre (1635, 421) — snapped (1632, 416) vs the head's snapped
        // (1616, 416): delta (+16, 0), the aim is +X while vx is -X (a
        // reversal), dist 16 < 300.
        let mut n = head(1600.0, 400.0);
        n.vx = -4.0;
        n.vy = 1.0; // Manhattan 5 > 0.125, < 11
        let players = [cand(1625.0, 400.0)];
        // The climb gate must NOT fire: the head centre (416) is above
        // the player centre (421)? No — 416 < 421, and the player is
        // above the surface (421/16 = 26.3 < 50), alive. Good.
        wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        assert_eq!(n.vx, -4.0 * 1.1, "the x boost");
        assert_eq!(n.vy, 1.0 * 1.1, "the y boost");
    }

    /// `NPC.cs:52674-52689` — the climb rule: the head below the
    /// player's centre keeps |vx| under 5.5 via the ×1.1 ramp (the
    /// vx == 0 kick is `-direction`), else vy -= 0.25 while vy > -11.
    #[test]
    fn the_climb_gate_ramps_x_then_climbs() {
        let w = air();
        // Head centre y = 416+... put the head BELOW the player: head
        // at (1600, 800) centre 816; player centre 421. 816 > 421 →
        // the climb gate fires.
        let mut n = head(1600.0, 800.0);
        n.vx = 2.0; // |2| < 5.5 → the ramp
        n.vy = 3.0;
        let players = [cand(1610.0, 400.0)];
        wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        assert_eq!(n.vx, 2.0 * 1.1, "the x ramp");
        assert_eq!(n.vy, 3.0, "no climb while the x ramp runs");
        // At |vx| >= 5.5 the climb arm runs instead.
        let mut n2 = head(1600.0, 800.0);
        n2.vx = 6.0;
        n2.vy = 3.0;
        wyvern_head_step(&mut n2, &w, &players, &ctx(), 0);
        assert_eq!(n2.vx, 6.0, "no x ramp past half speed");
        assert_eq!(n2.vy, 3.0 - 0.25, "the climb");
        // The vx == 0 kick: -direction (facing 1 → vx = -1, then ×1.1).
        let mut n3 = head(1600.0, 800.0);
        n3.vx = 0.0;
        n3.facing = 1;
        wyvern_head_step(&mut n3, &w, &players, &ctx(), 0);
        assert_eq!(n3.vx, -1.0 * 1.1, "the zero kick rides -direction");
    }

    /// `NPC.cs:52674` — the player-below-surface term: the head ABOVE
    /// the player still climbs when the player's centre is below
    /// `worldSurface` (the f64 tile compare).
    #[test]
    fn the_climb_gate_fires_when_the_player_is_below_the_surface() {
        let w = air(); // world_surface = 50 tiles = 800 px
        // Head centre 416 (above); player centre 900 + 21 = 921 →
        // 921/16 = 57.6 > 50 → the gate fires despite the head being
        // above the player.
        let mut n = head(1600.0, 400.0);
        n.vx = 6.0;
        n.vy = 3.0;
        let players = [cand(1610.0, 900.0)];
        wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        assert_eq!(n.vy, 3.0 - 0.25, "the below-surface climb");
    }

    /// `NPC.cs:52723-52810` — with neither gate firing the shared
    /// three-arm steer runs: the same-sign arm approaches the aim at
    /// ±num46 per axis (NOT a velocity snap — the audit T1b defect).
    #[test]
    fn the_open_sky_steer_approaches_the_aim_by_accel() {
        let w = air();
        // Head at (1600, 400), player far right at (2400, 400): snapped
        // delta (+800, 0) → dist 800 > 300 (no reversal gate); head
        // centre 416 vs player centre 421 — the head is ABOVE, player
        // above surface, alive → no climb gate. The steer runs.
        let mut n = head(1600.0, 400.0);
        n.vx = 1.0;
        n.vy = 0.0;
        let players = [cand(2400.0, 400.0)];
        wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        // The aim scales to (11, 0); same-sign X arm: vx 1 → 1.25.
        assert_eq!(n.vx, 1.25, "the +num46 approach, not the 11 snap");
        // vy 0 == num49 0: no Y write; the cross-brakes need an opposing
        // sign — none fires.
        assert_eq!(n.vy, 0.0);
        // The head rotation (`:52812`): atan2(0, 1.25) + PI/2, widened to
        // f64 before atan2 and rounded back to f32 like `(float)Math.Atan2`.
        assert_eq!(n.rotation, std::f32::consts::FRAC_PI_2);
    }

    /// `NPC.cs:52478-52533` — the follower snap: the 42-px spacing, the
    /// velocity zero, the 1.57f-literal rotation, the step-sign flip. The
    /// in-range branch has NO `active` test (an inactive slot still
    /// supplies its last Center), and `:52534-52812` is the `else`
    /// head-flight branch (`ai[1]` out of `(0, Main.npc.Length)`).
    #[test]
    fn the_follower_snaps_to_the_42px_spacing() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let c = ctx();
        let leader = head(1600.0, 400.0); // centre (1616, 416)
        let mut f = Npc::new(NpcKind::WyvernBody, 1600.0, 500.0, 1, 0.0);
        // Follower centre (1616, 516): delta (0, -100), dist 100.
        f.ai[1] = 1.0; // an in-range leader slot
        f.vx = 5.0;
        f.vy = 5.0;
        wyvern_follower_step(&mut f, Some(&leader), &w, &players, &c);
        // scale = (100 - 42)/100 = 0.58 → step (0, -58). The f32 0.58 is
        // inexact; the C# runs the same f32 ops, so the pin is a tight
        // tolerance, not a decimal literal.
        assert_eq!(f.x, 1600.0);
        assert!((f.y - (500.0 - 58.0)).abs() < 1e-3, "y {}", f.y);
        assert_eq!((f.vx, f.vy), (0.0, 0.0), "velocity zeroed");
        assert_eq!(f.rotation, (-100.0f32).atan2(0.0) + 1.57);
        // num48 == 0: no sprite flip (the C#'s strict </> tests).
        assert_eq!(f.sprite_dir, -1, "the SetDefaults default stands");
        // `:52478-52484` — an in-range slot whose NPC is INACTIVE still
        // supplies its last Center (no `active` test in the gate): the
        // rotation + 42-px snap run exactly as for a live leader.
        let mut stale = head(1600.0, 300.0); // centre (1616, 316)
        stale.hp = 0; // the port's `active = false` stand-in
        let mut g = Npc::new(NpcKind::WyvernBody, 1600.0, 500.0, 1, 0.0);
        g.ai[1] = 1.0;
        g.vx = 5.0;
        g.vy = 5.0;
        wyvern_follower_step(&mut g, Some(&stale), &w, &players, &c);
        // delta (0, 316 - 516 = -200), dist 200; scale = (200 - 42)/200
        // = 0.79 → step (0, -158), y 500 - 158 = 342.
        assert_eq!(g.x, 1600.0);
        assert!((g.y - 342.0).abs() < 1e-3, "y {}", g.y);
        assert_eq!((g.vx, g.vy), (0.0, 0.0), "velocity zeroed");
        assert_eq!(g.rotation, (-200.0f32).atan2(0.0) + 1.57);
        // `:52534-52812` — `ai[1]` out of range (0 / >= Length = 201)
        // runs the head-flight branch with the 88-92 tunables 8/0.07
        // (`:52281-52282`): the aim scales to the player and steers by
        // +accel (same-sign arm, no ×1.1), rotation = atan2 + PI/2.
        let mut h = Npc::new(NpcKind::WyvernBody, 1600.0, 400.0, 1, 0.0);
        h.target = 0;
        h.ai[1] = 0.0; // the C# zero sentinel
        h.vx = 1.0;
        h.vy = 0.0;
        wyvern_follower_step(&mut h, None, &w, &players, &c);
        assert_eq!(h.vx, 1.0 + 0.07, "the 8/0.07 steer, not the 87 11/0.25");
        assert_eq!(h.vy, 0.0);
        assert_eq!(h.rotation, std::f32::consts::FRAC_PI_2);
        // `:52587-52607` — the dig-sound gate excludes type 87 only:
        // the follower's head-flight branch arms soundDelay and queues
        // the roar (dist 784 → 784/40 = 19.6 → (int) = 19).
        assert_eq!(h.sound_delay, 19);
        assert_eq!(h.wants_sound.len(), 1);
        // The same branch from the upper out-of-range bound (>= 201).
        let mut u = Npc::new(NpcKind::WyvernBody, 1600.0, 400.0, 1, 0.0);
        u.target = 0;
        u.ai[1] = 201.0;
        u.vx = 1.0;
        wyvern_follower_step(&mut u, None, &w, &players, &c);
        assert_eq!(u.vx, 1.0 + 0.07);
        assert_eq!(u.rotation, std::f32::consts::FRAC_PI_2);
    }

    /// C0830 — head and follower rotations use `(float)Math.Atan2(f64)`
    /// (`NPC.cs:52812`, `:52489`), not f32 `atan2f`.
    #[test]
    fn a5_c0830_rotation_uses_f64_atan2_rounded_to_f32() {
        let src = include_str!("npc_ai_wyvern.rs");
        assert!(src.contains(concat!(
            "(npc.vy as f64).atan2(npc.vx as f64)",
            " as f32 + std::f32::consts::FRAC_PI_2"
        )));
        assert!(src.contains(concat!(
            "(num49 as f64).atan2(num48 as f64)",
            " as f32 + 1.57"
        )));
        assert!(!src.contains(concat!("npc.vy.", "atan2(npc.vx)")));
        assert!(!src.contains(concat!("num49.", "atan2(num48)")));
        // Follower behavioural check on a non-axis delta: rotation equals
        // the widened atan2 + 1.57f literal.
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let c = ctx();
        let mut leader = head(1600.0, 400.0);
        leader.x += 17.0; // delta (17, -100) → non-trivial atan2
        let mut f = Npc::new(NpcKind::WyvernBody, 1600.0, 500.0, 1, 0.0);
        f.ai[1] = 1.0;
        wyvern_follower_step(&mut f, Some(&leader), &w, &players, &c);
        let want = (-100.0f64).atan2(17.0f64) as f32 + 1.57f32;
        assert_eq!(f.rotation, want);
    }

    /// The follower's step-sign sprite flip (`:52522-52532`): a step
    /// toward -X sets spriteDirection 1, toward +X sets -1.
    #[test]
    fn the_follower_flips_with_the_step_sign() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let c = ctx();
        let leader = head(1600.0, 400.0); // centre (1616, 416)
        // Follower to the RIGHT at (1800, 400): centre (1816, 416),
        // delta (-200, 0) → step -X → sprite_dir 1.
        let mut f = Npc::new(NpcKind::WyvernLegs, 1800.0, 400.0, 1, 0.0);
        wyvern_follower_step(&mut f, Some(&leader), &w, &players, &c);
        assert_eq!(f.sprite_dir, 1);
        // To the LEFT: delta (+200, 0) → sprite_dir -1.
        let mut g = Npc::new(NpcKind::WyvernLegs, 1400.0, 400.0, 1, 0.0);
        wyvern_follower_step(&mut g, Some(&leader), &w, &players, &c);
        assert_eq!(g.sprite_dir, -1);
    }

    /// `NPC.cs:52227-52237` — the head's velocity-sign sprite flip runs
    /// before the steer: vx < 0 → 1, vx > 0 → -1, vx == 0 keeps.
    #[test]
    fn the_head_flips_with_the_velocity_sign() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut n = head(1600.0, 400.0);
        n.vx = -2.0;
        wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        assert_eq!(n.sprite_dir, 1);
        let mut m = head(1600.0, 400.0);
        m.vx = 2.0;
        wyvern_head_step(&mut m, &w, &players, &ctx(), 0);
        assert_eq!(m.sprite_dir, -1);
    }

    /// `NPC.cs:51748-51755` — a dead target sets EncourageDespawn(300)
    /// and the climb gate fires (the dead term); no flag sink (87 has
    /// no surface-gate case, `:51717-51735`).
    #[test]
    fn the_dead_target_encourages_despawn_and_climbs() {
        let w = air();
        let mut p = cand(2400.0, 400.0);
        p.dead = true;
        let mut n = head(1600.0, 400.0);
        n.vx = 6.0;
        n.vy = 3.0;
        wyvern_head_step(&mut n, &w, &[p], &ctx(), 0);
        assert_eq!(n.despawn_timer, 299, "the deferred EncourageDespawn(300) post-tick window");
        assert_eq!(n.vy, 3.0 - 0.25, "the dead-target climb");
    }

    /// The chain request (`:51763`): ai[0] == 0 under netMode != 1 asks
    /// for the assembly; a linked head (ai[0] != 0) or a client
    /// (netMode == 1) does not.
    #[test]
    fn the_chain_request_gates_on_ai0_and_netmode() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut n = head(1600.0, 400.0);
        let ev = wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        assert!(ev.wants_chain);
        n.ai[0] = 3.0;
        let ev = wyvern_head_step(&mut n, &w, &players, &ctx(), 0);
        assert!(!ev.wants_chain);
        n.ai[0] = 0.0;
        let client = WyvernCtx { net_mode: 1, world_surface: 50.0, zone_corrupt: false };
        let ev = wyvern_head_step(&mut n, &w, &players, &client, 0);
        assert!(!ev.wants_chain);
    }

    /// `NPC.cs:51761` (the assembly gate) and `:52000-52085` (the orphan
    /// switches inside `netMode != 1`): under `netMode == 1` the driver
    /// neither assembles nor runs the orphan switches — a broken chain
    /// keeps flying instead of unzipping. Covers both a missing follower
    /// (the head's `:52075` check) and a missing leader (the link's
    /// `:52032` check) in the same pass; the leaderless link runs the
    /// `else` head-flight branch (`:52534-52812`).
    #[test]
    fn the_client_arm_keeps_the_chain_flying_with_missing_links() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        assemble_wyvern_chain(&mut npcs, 0, &mut id);
        // Drop seg 1: the head loses its follower, seg 2 loses its leader.
        npcs.remove(1);
        assert_eq!(npcs.len(), 14);
        let head_before = (npcs[0].x, npcs[0].y);
        let seg2_before = (npcs[1].x, npcs[1].y);
        let client = WyvernCtx { net_mode: 1, world_surface: 50.0, zone_corrupt: false };
        wyvern_family_step(&mut npcs, &w, &players, &client, &mut id, 0);
        assert!(npcs.iter().all(|n| n.hp > 0), "no orphan death on a client");
        assert_eq!(npcs.len(), 14, "the client never re-assembles");
        // The head's machine still runs (it steers toward the player and
        // the integration tail moves it).
        assert_ne!((npcs[0].x, npcs[0].y), head_before, "the head keeps flying");
        // `NPC.cs:52478-52533`: a leader slot that is gone from the pool
        // cannot supply the inactive slot's last Center, so the link runs
        // the `else` head-flight branch (`:52534-52812`) instead of
        // freezing (no C# path keeps the pre-branch state).
        assert_ne!(
            (npcs[1].x, npcs[1].y),
            seg2_before,
            "the leaderless seg 2 flies the head-flight branch"
        );
    }

    /// `NPC.cs:51744-51755` runs BEFORE the `netMode != 1` orphan switch
    /// (`:52051`/`:52075-52083`): an orphaned head still re-picks and
    /// `EncourageDespawn(300)`s, then dies, and its fly tail + integration
    /// are skipped (`return` at `:52082`).
    #[test]
    fn the_orphan_head_runs_the_prologue_before_dying() {
        let w = air();
        let mut p = cand(2400.0, 400.0);
        p.dead = true;
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        assemble_wyvern_chain(&mut npcs, 0, &mut id);
        // Orphan the head: drop seg 1. The head's `ai[0]` still points at
        // slot 1, so step 1 does NOT re-assemble the chain.
        npcs.remove(1);
        assert_eq!(npcs[0].ai[0], 1.0, "linked head: no same-tick re-assembly");
        let before = (npcs[0].x, npcs[0].y, npcs[0].vx, npcs[0].vy, npcs[0].rotation);
        wyvern_family_step(&mut npcs, &w, &[p], &ctx(), &mut id, 0);
        assert_eq!(npcs[0].hp, 0, "the orphan-follower switch still kills the head");
        assert_eq!(
            npcs[0].despawn_timer, 299,
            "EncourageDespawn(300) ran in the prologue before the orphan death"
        );
        assert_eq!(
            (npcs[0].x, npcs[0].y, npcs[0].vx, npcs[0].vy, npcs[0].rotation),
            before,
            "the fly tail and integration are skipped on the orphan death tick"
        );
    }

    /// The protocol round-trip: the six kinds encode/decode through the
    /// gate-reassigned 223-228 port band (the vanilla 87-92 collide with
    /// the Scutlix/saucer ids; the branch's 213-218 collided with martian
    /// 213/214 + destroyer 216-218 + fishron 219-222 — L-C gate reassign),
    /// and the bestiary folds the segments onto the head's single entry
    /// (net 87, the Sky tag's credit).
    #[test]
    fn the_wyvern_kinds_round_trip_and_fold_their_bestiary() {
        let pairs = [
            (NpcKind::WyvernHead, 223u16),
            (NpcKind::WyvernLegs, 224),
            (NpcKind::WyvernBody, 225),
            (NpcKind::WyvernBody2, 226),
            (NpcKind::WyvernBody3, 227),
            (NpcKind::WyvernTail, 228),
        ];
        for (k, id) in pairs {
            assert_eq!(k.to_u16(), id, "{k:?} protocol id");
            assert_eq!(NpcKind::from_u16(id), Some(k));
            let e = crate::bestiary::entry_for_npc(k, crate::npc::SlimeVariant::Blue);
            assert_eq!(e.net_id, 87, "{k:?} folds onto the head's entry");
            assert_eq!(e.credit_id, "WyvernHead");
        }
        // The banner chain: every kind's net id 87 → banner 86 → item
        // 1700 (the Wyvern Banner, `BannerSystem.cs:638-644`/`:611-612`).
        assert_eq!(tr_core::bestiary::npc_to_banner(87), 86);
        assert_eq!(tr_core::bestiary::banner_to_item(86), 1700);
        // The debuff immunity: Confused (31) for all six
        // (`NPCID.cs:920-961`, `BuffID.cs:215`).
        for (k, _) in pairs {
            let b = crate::npc_buffs::NpcBuffs::for_kind(k);
            assert!(b.buff_immune[31], "{k:?} Confused immunity");
        }
    }

    /// N16 — the family driver assembles the chain on the head's first
    /// tick, BEFORE the orphan switch (`:51763` precedes `:52075` in the
    /// same `AI_006` call): a fresh head survives its first pass, and
    /// every link carries the head's mirrored life (the realLife pool).
    #[test]
    fn the_family_driver_assembles_before_the_orphan_switch() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 0);
        assert_eq!(npcs.len(), 15, "head + the fixed 14 links");
        assert!(npcs.iter().all(|n| n.hp > 0), "no first-tick orphan death");
        assert_eq!(npcs[0].worm_id, 1);
        assert_eq!(id, 2);
        // The links mirror the head's pool (all fresh 4000).
        for n in &npcs[1..] {
            assert_eq!(n.hp, npcs[0].hp);
            assert_eq!(n.max_hp, npcs[0].max_hp);
        }
        // The second pass does NOT re-assemble (ai[0] != 0 now).
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 1);
        assert_eq!(npcs.len(), 15);
        assert_eq!(id, 2);
    }

    /// N16 — the realLife pool (`NPC.cs:82358-82363`): parked damage on
    /// a segment pays the HEAD's life, then every link mirrors it (the
    /// port's per-tick mirror is a port convention, not a literal C# block).
    #[test]
    fn the_family_driver_pays_parked_damage_to_the_carrier() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 0);
        npcs[5].pending_pool_damage = 300;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 1);
        assert_eq!(npcs[5].pending_pool_damage, 0, "the park drains");
        assert_eq!(npcs[0].hp, 4000 - 300, "the carrier pays");
        for n in &npcs[1..] {
            assert_eq!(n.hp, 3700, "every link mirrors the head");
        }
    }

    /// N16 — the orphan deaths unzip the chain front-to-back in ONE
    /// pass (the C#'s slot order): kill the head mid-flight, the whole
    /// chain dies with it (`:52075-52083` the head's follower check +
    /// `:52032-52040` each link's leader check — the leader's hp = 0
    /// write is visible to the next slot in the same pass).
    #[test]
    fn the_family_driver_unzips_the_chain_when_the_head_dies() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 0);
        npcs[0].hp = 0; // the strike landed outside the pass
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 1);
        assert!(npcs.iter().all(|n| n.hp <= 0), "the whole chain unzips");
    }

    /// N16 — a follower removed mid-chain kills the chain BOTH ways
    /// (the SECOND orphan switch lists 88/89/90/91 too, `:52052-52055`):
    /// the downstream links lose their leader (`:52032`) and die in the
    /// SAME pass (the slot-order `active = false` cascade); the
    /// upstream links lose their follower one per pass (they were
    /// processed BEFORE the cut's cascade reached them — the C#'s slot
    /// order), until the head dies too. The death retain runs between
    /// passes (the live sim's frame order).
    #[test]
    fn the_family_driver_severs_both_ways_from_a_middle_cut() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 0);
        // Remove link m=6 (slot 7) outright — the compacting pool's
        // "leader/follower slot inactive" case.
        npcs.remove(7);
        for t in 1..=20u64 {
            wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, t);
            // The frame's death retain (update_npcs runs it after the
            // family pass — the orphan deaths leave the pool).
            npcs.retain(|n| n.hp > 0);
        }
        assert!(npcs.is_empty(), "the middle cut unzips the chain both ways");
    }

    /// N16 — the TAIL is exempt from the follower check (92 is not in
    /// the `:52052-52055` list): removing the tail kills ONLY the tail's
    /// leader chain via the upstream follower checks... no — the tail's
    /// leader (body3, slot 13) loses its follower and dies, cascading up
    /// to the head. The exemption means the TAIL ITSELF never dies for
    /// a missing follower (it has none by construction).
    #[test]
    fn the_tail_has_no_follower_check() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 0);
        // The tail (slot 14, seg 14) has ai[0] == 0 — the C# reads slot
        // 0, but 92 is NOT in the second switch's list, so no check
        // runs. One pass keeps it alive.
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 1);
        assert!(npcs[14].hp > 0, "the tail never orphan-dies on ai[0]");
    }

    /// N16 — the followers trail the head's SAME-TICK position (the
    /// heads-first pass order): the head moves first, then EVERY link
    /// snaps to exactly 42 px from its leader's post-move centre in the
    /// same pass — the chain spreads on the spawn tick itself (the
    /// closer-than-42 delta's negative scale pushes the link past the
    /// leader, the C#'s own `(len - 42)/len` maths).
    #[test]
    fn the_family_driver_trails_the_same_tick_positions() {
        let w = air();
        let players = [cand(2400.0, 400.0)];
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, 0);
        let c = |n: &Npc| (n.x + 16.0, n.y + 16.0);
        for i in 1..npcs.len() {
            let (lx, ly) = c(&npcs[i - 1]);
            let (fx, fy) = c(&npcs[i]);
            let d = ((lx - fx) * (lx - fx) + (ly - fy) * (ly - fy)).sqrt();
            assert!((d - 42.0).abs() < 0.01, "link {i} spacing {d}");
        }
        // The head flies on its velocity (the integration tail); the
        // followers' velocity is zeroed (the C#'s Vector2.Zero).
        assert!(npcs[0].vx != 0.0 || npcs[0].vy != 0.0);
        for n in &npcs[1..] {
            assert_eq!((n.vx, n.vy), (0.0, 0.0));
        }
        // 30 more passes keep the spacing while the head flies.
        for t in 1..=30u64 {
            wyvern_family_step(&mut npcs, &w, &players, &ctx(), &mut id, t);
        }
        for i in 1..npcs.len() {
            let (lx, ly) = c(&npcs[i - 1]);
            let (fx, fy) = c(&npcs[i]);
            let d = ((lx - fx) * (lx - fx) + (ly - fy) * (ly - fy)).sqrt();
            assert!((d - 42.0).abs() < 0.01, "link {i} spacing {d} after flight");
        }
    }

    /// N16 — the dead-target discouragement reaches EVERY segment
    /// (`:51748-51755`'s family-wide `player.dead` term), not just the
    /// head. No RNG assertion here: the driver takes no stream, so an
    /// unchanged-`UnifiedRandom` check would be vacuous.
    #[test]
    fn the_family_driver_encourages_despawn_family_wide() {
        let w = air();
        let mut p = cand(2400.0, 400.0);
        p.dead = true;
        let mut npcs = vec![head(1600.0, 400.0)];
        let mut id = 1u32;
        wyvern_family_step(&mut npcs, &w, &[p], &ctx(), &mut id, 0);
        for _ in 0..60u64 {
            wyvern_family_step(&mut npcs, &w, &[p], &ctx(), &mut id, 1);
        }
        for n in &npcs {
            assert!(n.despawn_timer > 0, "{:?} discouragement", n.kind);
        }
    }
}
