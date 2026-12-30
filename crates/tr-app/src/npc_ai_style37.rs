//! The Destroyer's machine — `NPC.AI_037_Destroyer` (`NPC.cs:50344-50840`,
//! dispatched by `else if (this.aiStyle == 37)` at `NPC.cs:29198-29201`).
//! S1-D-3 (aiStyle-37) machine + **S1-D-3-wire-destroyer wiring**: the sim
//! runs the family through `world_sim/npcs.rs::update_destroyers` (the
//! `destroyer_family_step` driver below) — the aiStyle-6 worm pass skips the
//! family (`is_worm()` no longer lists it) and `npc.rs`'s kind arm is a no-op
//! with the machine claimed here. See docs/ANALYSIS.md "The Destroyer
//! machine (aiStyle-37)".
//!
//! The C# family is three types — the head (134), the body (135) and the tail
//! (136), all aiStyle 37 (`SetDefaults`, `NPC.cs:10699-10739`: 38×38, scale
//! 1.25, noGravity/noTileCollide, alpha 255, lifeMax 80000; the head dmg 70 /
//! def 0 / value 120000 / boss, the body dmg 55 / def 30, the tail dmg 40 /
//! def 35). The port ships all three (`NpcKind::TheDestroyer/Body/Tail`);
//! the machine stays **type-parameterised** (`DestroyerCtx::npc_type`).
//!
//! Determinism: the machine's `Main.rand` draws are, in source order, the
//! fade-in dust — two `Dust.NewDust` (type 182) draws per fading tick while
//! `alpha != 0` (head always, link when parent `alpha < 128`; `NPC.cs:50387-
//! 50392`) — then the body's laser cadence: `Next(4)` (`NPC.cs:50446`) and
//! `Next(1400, 26000)` (`:50447`) **every tick** (the threshold comparison
//! draws even when it fails), then four `Next(-20, 21)` draws (`:50454`,
//! `:50455`, `:50460`, `:50461`) only inside the `Collision.CanHit` gate, in
//! that order. All take the caller's [`UnifiedRandom`] (the exact
//! `Main.rand` stream) in source order. The witness tests replay the stream
//! draw-for-draw against a clone.
//!
//! Pool indices: the C# reads `Main.npc[(int)this.ai[1]]` (the previous
//! segment) and walks the Mech Queen chain over the 200-slot `Main.npc`
//! array (`Main.maxNPCs = 200`, `InitData.cs:9`; `Main.npc.Length = 201`,
//! `Main.cs:1724`). The port's `App::npcs` compacts every frame, so the
//! caller passes the pool slice + this NPC's index; an `ai[1]` slot outside
//! the slice reads as "missing link" (the C#'s `try/catch` at `:50592-50600`
//! swallows the same failure and keeps the pre-branch aim).

use crate::npc::{Npc, NpcKind, SeedAdjust};
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::tiledata as td;
use tr_core::{UnifiedRandom, World};

/// The family membership (`NPC.cs:50353`'s `type >= 134 && type <= 136`).
pub fn is_destroyer_family(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::TheDestroyer | NpcKind::TheDestroyerBody | NpcKind::TheDestroyerTail
    )
}

/// The vanilla type of a family kind (`SetDefaults`, `NPC.cs:10699-10739`).
pub fn family_npc_type(kind: NpcKind) -> i32 {
    match kind {
        NpcKind::TheDestroyer => 134,
        NpcKind::TheDestroyerBody => 135,
        NpcKind::TheDestroyerTail => 136,
        _ => unreachable!("the driver gates on is_destroyer_family"),
    }
}

/// `Main.maxNPCs` (`InitData.cs:9`) — the Mech Queen chain walk's bound
/// (`NPC.cs:50351`).
const MAX_NPCS: i32 = 200;
/// `Main.npc.Length` (`Main.cs:1724`: `new NPC[Main.maxNPCs + 1]`) — the
/// follower branch's bound (`NPC.cs:50589`).
const NPC_ARRAY_LEN: i32 = MAX_NPCS + 1;

/// The Mech Queen's per-tick pose the Destroyer head rides
/// (`NPC.cs:50826-50838`): `GetMechQueenCenter()` (`:51560-51567` — the
/// 127's centre 14 px up) plus the Queen's velocity vector. The family
/// driver snapshots it from the real pool (the Queen is not a family
/// member, so it never enters the scratch pool the machine runs on).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MechQueenPose {
    pub center_x: f32,
    pub center_y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// The per-NPC inputs the machine reads that `Npc` does not carry yet (or
/// that live on `Main` in the C#). The family driver resolves the pool
/// reads (`Main.getGoodWorld`, `Main.Difficulty`, `IsMechQueenUp` + the
/// Queen's pose) and the stock `DestroyerCtx::head` keeps the classic
/// single-player defaults (the same convention as the other
/// difficulty-gated machines, `npc.rs`).
#[derive(Clone, Debug)]
pub struct DestroyerCtx {
    /// `this.type` — 134 (head) / 135 (body) / 136 (tail), mapped from
    /// `NpcKind::TheDestroyer` / `_Body` / `_Tail` by
    /// [`family_npc_type`].
    pub npc_type: i32,
    /// `base.whoAmI` — this NPC's index in the pool slice.
    pub who_am_i: i32,
    /// `Main.netMode` — the spawn/laser block runs when `!= 1`
    /// (`NPC.cs:50419`); the port is single-player → 0.
    pub net_mode: i32,
    /// `NPC.soundDelay` — no `Npc` field yet; the caller owns the counter
    /// (the C# decrements it in `UpdateNPC`, `NPC.cs:91615-91617`, before
    /// the AI runs).
    pub sound_delay: i32,
    /// `NPC.justHit` (`NPC.cs:50813`) — the one-tick strike flag
    /// (`NPC.cs:81274`), not the `hurt_cd` cooldown. The deferred family
    /// pass consumes it before `update_destroyers` clears it.
    pub just_hit: bool,
    /// `NPC.IsMechQueenUp` (`NPC.cs:6899-6914`) — true while the
    /// registered type-127 (the latched `SkeletronPrime`) is alive. The
    /// family driver derives it from the real pool; `DestroyerCtx::head`
    /// keeps it false.
    pub mech_queen_up: bool,
    /// The Queen's pose for the head's ride (`NPC.cs:50826-50838`) and
    /// for the chain walk's depth compression (`:50601-50618`). `None`
    /// while `mech_queen_up` is false.
    pub mech_queen_pose: Option<MechQueenPose>,
    /// `Main.getGoodWorld` — the driver reads the port's For-the-Worthy
    /// seed (`world.seeds`, the `npc.rs` style-55/121 convention): the
    /// 1.2× accel and the 100-segment count (`NPC.cs:50574-50577`,
    /// `:51551-51558`).
    pub get_good_world: bool,
    /// `NPC.difficulty` (`GameDifficultyLevel.cs:17-21`: Journey 0.5,
    /// Classic 1, Expert 2, Master 3, Legendary 4). [`DestroyerCtx::head`]
    /// keeps classic 1.0; the family driver overwrites it with its
    /// `difficulty` argument (`NPC.cs:50462`, `:18194`).
    pub difficulty: f32,
    /// A05 c0317/c0318 — in-place family-driver parent link:
    /// `Some(Some(parent_pool_index))` when this link has a real parent,
    /// `Some(None)` for a head/seg-0 (or an orphaned link with no parent in
    /// the family); `None` = direct-call contract, where `ai[1]` itself is
    /// the parent slot (and `ai[1] <= 0` means none). `Some` also tells the
    /// Mech Queen chain walk that `ai[1]` values are real pool indices, where
    /// `0` can be a valid parent slot.
    pub(crate) pool_parent: Option<Option<usize>>,
}

impl DestroyerCtx {
    /// The port's stock context for a head-kind Destroyer at pool index
    /// `who_am_i` (single-player, classic, no flags).
    pub fn head(who_am_i: i32) -> Self {
        Self {
            npc_type: 134,
            who_am_i,
            net_mode: 0,
            sound_delay: 0,
            just_hit: false,
            mech_queen_up: false,
            mech_queen_pose: None,
            get_good_world: false,
            difficulty: 1.0,
            pool_parent: None,
        }
    }
}

/// The body's laser shot intent (`NPC.cs:50453-50467`): projectile type 100
/// (`num11`), the aim already offset by `velocity * 5`, `timeLeft = 300`
/// (`:50467`). The caller resolves `Projectile.NewProjectile` +
/// `GetSpawnSource_ForProjectile` (the sim's projectile pass, the
/// `wants_sphere` convention).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaserShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// `GetAttackDamage_ForProjectiles(22f, 18f)` (`NPC.cs:50462`).
    pub damage: i32,
    pub proj_type: i32,
    pub time_left: i32,
}

/// The side effects the machine cannot apply itself (the port has no dust /
/// lighting / sound / NPC-slot-allocation seams inside `Npc::update`). The
/// caller resolves them; everything the `Npc` struct carries (position,
/// velocity, `ai`, `localAI`, `alpha`, `rotation`, `target`, `netUpdate`) is
/// written in place, in C# order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DestroyerEvents {
    /// `this.realLife` (`NPC.cs:50374`, `:50424`) — the port's carrier
    /// identity is `worm_id`/`seg_index` (`Npc::carrier_index`), so the
    /// index write rides the caller. `None` = untouched this tick.
    pub real_life: Option<i32>,
    /// The fade-in dust burst: 2× `Dust.NewDust(position, w, h, 182, 0, 0,
    /// 100, default, 2f)` with `noGravity`/`noLight` (`NPC.cs:50387-50392`)
    /// — 0 or 2.
    pub fade_dust: u32,
    /// The orphaned-segment death (`NPC.cs:50412-50417`): `life = 0` is
    /// written in place; `HitEffect()` + `checkDead()` ride the caller.
    pub wants_death: bool,
    /// The head's first-tick chain spawn (`NPC.cs:50421-50443`):
    /// `GetDestroyerSegmentsCount()` links — `j == count` is the tail (136),
    /// the rest bodies (135), each spawned at the parent's bottom-centre
    /// (`(int)(pos.X + width/2), (int)(pos.Y + height)`, `:50435`) with
    /// `ai[3] = realLife = head.whoAmI`, `ai[1] = parent`,
    /// `parent.ai[0] = child` (`:50436-50439`) and a `NetMessage.SendData(23)`
    /// per link (`:50440`). The slot allocation is the sim's job (the
    /// `wants_limbs` convention); `ai[3]` is written in place.
    pub spawn_segments: Option<i32>,
    /// The body's laser (`NPC.cs:50466-50467`).
    pub laser: Option<LaserShot>,
    /// `Lighting.AddLight((int)(centre.X/16), (int)(centre.Y/16),
    /// 0.3f, 0.1f, 0.05f)` (`NPC.cs:50518`) — the tile coords; the colour is
    /// the fixed literal.
    pub add_light: Option<(i32, i32)>,
    /// The daytime escape past the rock layer (`NPC.cs:50556-50570`):
    /// every NPC with `aiStyle == 37` goes `active = false`. The port's
    /// pool has no `active` field — the caller retains.
    pub despawn_family: bool,
    /// `SoundEngine.PlaySound(15, (int)pos.X, (int)pos.Y)` (`NPC.cs:50688`)
    /// — the burrow roar; `ctx.sound_delay` carries the cooldown.
    pub roar: bool,
}

/// `NPC.GetDestroyerSegmentsCount` (`NPC.cs:51551-51558`): 100 on
/// getGoodWorld, else 80.
pub fn destroyer_segments_count(get_good_world: bool) -> i32 {
    if get_good_world {
        return 100;
    }
    80
}

/// `NPC.GetEaterOfWorldsSegmentsCount` (`NPC.cs:51533-51540`): 65 on
/// Classic, 70 when `Main.expertMode` (Expert/Master, or the For-the-Worthy
/// seed's forced expert via [`crate::npc::npc_expert_mode`]).
pub fn eater_of_worlds_segments_count(expert: bool) -> i32 {
    if expert {
        return 70;
    }
    65
}

/// The probe launch gate — `NPC.HitEffect`'s type-135 arm
/// (`NPC.cs:90485-90504`), called from `StrikeNPC_Inner` (`:82218`) after
/// the knockback: a LIVING body (`life > 0`, host only) that has not
/// launched yet (`ai[2] == 0`) rolls `Main.rand.Next(25)` (50 with the Mech
/// Queen); a 0 sets `ai[2] = 1`, spawns the Probe (139) at the body's
/// bottom-centre (`(int)(pos.X + width/2), (int)(pos.Y + height)`,
/// `:90497`) and flags `netUpdate`.
///
/// RNG: the `Next(maxValue)` draw happens ONLY when `ai[2] == 0` — the C#'s
/// `&&` short-circuits (`:90494`), so a launched body never draws again.
/// The roll rides the STRIKE's stream (the C# `HitEffect` runs inside
/// `StrikeNPC`, under the projectile/melee update's `Main.rand` swap), not
/// the NPC pass's. The caller resolves the returned bottom-centre into a
/// `NpcKind::Probe` spawn (the port's slot allocation is the sim's job).
pub fn probe_launch_on_hit(
    n: &mut Npc,
    rng: &mut dyn tr_core::loot::DropRng,
    mech_queen_up: bool,
    net_mode: i32,
) -> Option<(f32, f32)> {
    // `:90487` — type 135, alive, host (`Main.netMode != 1`): a client never
    // draws, never sets `ai[2]` and never spawns the Probe.
    if n.kind != NpcKind::TheDestroyerBody || n.hp <= 0 || net_mode == 1 {
        return None;
    }
    let max_value = if mech_queen_up { 50 } else { 25 };
    // `:90494` — the `ai[2] == 0` gate BEFORE the draw (short-circuit).
    // `next_range(0, max)` is the same single Sample()*max draw as the
    // concrete `next_max` (UnifiedRandom.cs:126-130 vs :140) — the strike
    // paths hand a `dyn DropRng` (the projectile pass's stream seam).
    if n.ai[2] == 0.0 && rng.next_range(0, max_value) == 0 {
        n.ai[2] = 1.0;
        n.net_update = true;
        let (w, h) = n.size();
        // `:90497` — the NewNPC bottom-centre anchor (the integer casts).
        // `base.width / 2` is INTEGER division (47/2 = 23); the Bottom
        // setter then subtracts the FLOAT half again (`Entity.cs:130`).
        return Some((
            (n.x + (w as i32 / 2) as f32) as i32 as f32,
            (n.y + h) as i32 as f32,
        ));
    }
    None
}

/// `NPC.GetAttackDamage_ForProjectiles` (`NPC.cs:7086-7089`):
/// `(int)Utils.Remap(difficulty, Classic(1), Expert(2), normal, expert)` —
/// `Remap` is `Lerp(toMin, toMax, GetLerpValue(from, to, t, clamped: true))`
/// (`Utils.cs:345-348`, `:315-343`); the clamp keeps Master at the expert
/// value.
pub fn attack_damage_for_projectiles(difficulty: f32, normal: f32, expert: f32) -> i32 {
    // `GetLerpValue(1, 2, difficulty, clamped: true)` (`Utils.cs:317-342`).
    let t = if difficulty < 1.0 {
        0.0
    } else if difficulty > 2.0 {
        1.0
    } else {
        (difficulty - 1.0) / (2.0 - 1.0)
    };
    // `MathHelper.Lerp` — `toMin + (toMax - toMin) * t`.
    let remapped = normal + (expert - normal) * t;
    remapped as i32
}

/// `Utils.RotatedBy(this Vector2, double radians, Vector2 center)`
/// (`Utils.cs:1744-1753`) — the float cos/sin of the double angle, the
/// centre-relative spin. Used by the Mech Queen ride (`NPC.cs:50826-50838`).
pub fn rotated_by(px: f32, py: f32, radians: f64, cx: f32, cy: f32) -> (f32, f32) {
    let num = radians.cos() as f32;
    let num2 = radians.sin() as f32;
    let vx = px - cx;
    let vy = py - cy;
    // `result.X += vector.X * num - vector.Y * num2` (`Utils.cs:1750-1751`):
    // the rotated offset is computed first, then added to the centre.
    (cx + (vx * num - vy * num2), cy + (vx * num2 + vy * num))
}

/// `NPC.GetMechQueenCenter` (`NPC.cs:51560-51567`): `IsMechQueenUp && type ==
/// 127` rides the centre 14 px up; every other case is `base.Center` (a
/// type-127 NPC with no Mech Queen up is NOT offset).
pub fn mech_queen_center(queen: &Npc, queen_type: i32, is_mech_queen_up: bool) -> (f32, f32) {
    let (cx, cy) = queen.center();
    if is_mech_queen_up && queen_type == 127 {
        return (cx, cy - 14.0);
    }
    (cx, cy)
}

/// The family type of a pool NPC for the Mech Queen chain walk
/// (`NPC.cs:50353`: `type >= 134 && type <= 136`).
fn family_type(n: &Npc) -> Option<i32> {
    match n.kind {
        NpcKind::TheDestroyer => Some(134),
        NpcKind::TheDestroyerBody => Some(135),
        NpcKind::TheDestroyerTail => Some(136),
        _ => None,
    }
}

/// The `Main.player[this.target]` read after a selection. The C# indexes the
/// fixed 256-slot `Main.player` array (`Main.cs:1834`), where an absent or
/// stale slot reads as the inactive dummy — position `Vector2.Zero`, every
/// flag false ([`NO_TARGET`]). The port's slice is shorter, so the read must
/// fall back to that dummy instead of indexing (`TargetClosest`,
/// `NPC.cs:78605`).
fn target_player(players: &[TargetCandidate], target: i32) -> TargetCandidate {
    players
        .get(target as usize)
        .copied()
        .unwrap_or(NO_TARGET)
}

/// XNA `Rectangle.Intersects` — the strict four-edge overlap
/// (`a.Left < b.Right && b.Left < a.Right && a.Top < b.Bottom &&
/// b.Top < a.Bottom`), used by the head's dive gate (`NPC.cs:50533`).
fn rects_intersect(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// `NPC.AI_GlobalFiringDistanceCheck` (`NPC.cs:56475-56481`):
/// `Utils.CenteredRectangle(targetPos.ToPoint(), Main.MaxWorldViewSize)`
/// (`:56478`, `MaxWorldViewSize = (1920, 1200)` at `Main.cs:762`), then
/// `Inflate(-50, -50)`, then `Rectangle.Contains(shootPos.ToPoint())`.
/// `ToPoint()` truncates toward zero; `Contains` is half-open (left/top
/// inclusive, right/bottom exclusive). Used by the Probe's fire gate
/// (`:51212`).
fn firing_distance_check(shooter: (f32, f32), target: (f32, f32)) -> bool {
    let cx = target.0 as i32;
    let cy = target.1 as i32;
    let sx = shooter.0 as i32;
    let sy = shooter.1 as i32;
    // `Utils.CenteredRectangle(target.ToPoint(), MaxWorldViewSize)` →
    // `[cx-960, cx+960)`; `Rectangle.Inflate(-50, -50)` shrinks it by 100 per
    // axis while moving the origin INWARD (`X += 50`, `Width -= 100`), so the
    // window is `[cx-910, cx+910)` — not the outward `[cx-1010, cx+810)`.
    let left = cx - 1920 / 2 + 50;
    let top = cy - 1200 / 2 + 50;
    sx >= left && sx < left + (1920 - 2 * 50) && sy >= top && sy < top + (1200 - 2 * 50)
}

/// The tile-overlap scan (`NPC.cs:50473-50513`): the NPC's box expanded by
/// one tile left/up and two right/down, clamped to the world; a tile counts
/// when `(nactive() && (tileSolid[type] || (tileSolidTop[type] &&
/// frameY == 0))) || liquid > 64` (`:50501`) and its 16×16 box strictly
/// overlaps the NPC's (`:50505`). `nactive()` is `active() && !inactive()`
/// (`Tile.cs:240-246`): an actuated-off solid is NOT counted.
fn overlaps_solid_or_liquid(world: &World, n: &Npc) -> bool {
    let (w, h) = n.size();
    // `:50473-50476` — the C# `(int)` cast truncates toward zero (kept
    // explicit: `.floor()` would differ for off-world negative positions).
    let mut x0 = (n.x / 16.0).trunc() as i32 - 1;
    let mut x1 = ((n.x + w) / 16.0).trunc() as i32 + 2;
    let mut y0 = (n.y / 16.0).trunc() as i32 - 1;
    let mut y1 = ((n.y + h) / 16.0).trunc() as i32 + 2;
    // `:50477-50492` — the world clamps.
    if x0 < 0 {
        x0 = 0;
    }
    if x1 > world.width {
        x1 = world.width;
    }
    if y0 < 0 {
        y0 = 0;
    }
    if y1 > world.height {
        y1 = world.height;
    }
    // `:50497-50512` — the column-major scan, first overlap wins.
    for k in x0..x1 {
        for l in y0..y1 {
            let Some(t) = world.tile(k, l) else {
                continue; // `Main.tile[k, l] != null`
            };
            // `:50501` — a bare `Main.tileSolid[type]`: tile 192 (Living
            // Leaves) IS solid here. The generation-local
            // `tileSolid[192] = false` (`WorldGen.cs:15800/16708`) is
            // restored at `WorldGen.cs:19609` and the static table sets it
            // at `Main.cs:10544`.
            let solid = t.active()
                && !t.inactive()
                && (td::TILE_SOLID.has(t.kind)
                    || (td::TILE_SOLID_TOP.has(t.kind) && t.frame_y == 0));
            if solid || t.liquid > 64 {
                let tx = (k * 16) as f32;
                let ty = (l * 16) as f32;
                if n.x + w > tx && n.x < tx + 16.0 && n.y + h > ty && n.y < ty + 16.0 {
                    return true;
                }
            }
        }
    }
    false
}

/// `NPC.AI_037_Destroyer` (`NPC.cs:50344-50840`) — one tick for the NPC at
/// pool index `me`. `players` is the target-scan slice (the
/// `npc_target::target_closest` convention); `ticker` is
/// `Main.EverLastingTicker` for the `targetSetFrame` stamp (0 until the
/// caller migration, the S1-D-3p convention).
pub fn destroyer_step(
    npcs: &mut [Npc],
    me: usize,
    ctx: &mut DestroyerCtx,
    world: &World,
    players: &[TargetCandidate],
    rng: &mut UnifiedRandom,
    ticker: u64,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> DestroyerEvents {
    let mut ev = DestroyerEvents::default();
    let npc_type = ctx.npc_type;
    // A03-0002 — `SetDefaults`' seed tail (`NPC.cs:17883-18136`) for a
    // Destroyer built outside the spawn helper (tests / direct AI callers):
    // FTW 134-136 `scale *= 1.3f` over base 1.25 -> 1.625 and the
    // (int)(47 * 1.625) = 76 box; tenth 0.5x; zenith life *0.8. Spawned
    // links already carry it (`size_override` is the tail-applied marker).
    if npcs[me].size_override.is_none() {
        npcs[me].apply_seed_adjustments(SeedAdjust::from_world(world));
    }
    // `:50346-50347` — `num` (the Mech Queen chain depth) and `num2` (10).
    let mut num = 0i32;
    let num2 = 10i32;
    // A05 c0317/c0318: in-place driver mode carries the real parent link in
    // `ctx.pool_parent`; the direct-call contract keeps reading `ai[1]`.
    let in_pool = ctx.pool_parent.is_some();
    let pool_parent = ctx.pool_parent.flatten();
    // `:50348-50371` — the Mech Queen chain walk (non-head types only):
    // follow `ai[1]` up the chain while the links are active family
    // segments; the head ends the count, ten links without a head reset it.
    if ctx.mech_queen_up && npc_type != 134 {
        if in_pool {
            let mut cur = pool_parent;
            while let Some(link_idx) = cur {
                let Some(link) = npcs.get(link_idx) else {
                    num = 0;
                    break;
                };
                let Some((t, next)) = (if link.hp > 0 {
                    family_type(link).map(|t| (t, link.ai[1]))
                } else {
                    None
                }) else {
                    num = 0;
                    break;
                };
                num += 1;
                if t == 134 {
                    break;
                }
                if num >= num2 {
                    num = 0;
                    break;
                }
                let next_i = next as i32;
                if next_i < 0 {
                    num = 0;
                    break;
                }
                cur = Some(next_i as usize);
            }
        } else {
            let mut num3 = npcs[me].ai[1] as i32;
            while num3 > 0 && num3 < MAX_NPCS {
                let link = usize::try_from(num3)
                    .ok()
                    .and_then(|i| npcs.get(i))
                    // `:50353` — `active`: a dead/despawned link is not a chain
                    // member (the port models activity as `hp > 0`).
                    .and_then(|n| if n.hp > 0 { family_type(n).map(|t| (t, n.ai[1])) } else { None });
                match link {
                    Some((t, next)) => {
                        num += 1;
                        if t == 134 {
                            break;
                        }
                        if num >= num2 {
                            num = 0;
                            break;
                        }
                        num3 = next as i32;
                    }
                    None => {
                        num = 0;
                        break;
                    }
                }
            }
        }
    }
    // `:50372-50375` — `ai[3] > 0` mirrors into `realLife`.
    if npcs[me].ai[3] > 0.0 {
        ev.real_life = Some(npcs[me].ai[3] as i32);
    }
    // `:50376-50379` — the invalid/dead target re-pick. The `== 255`
    // sentinel short-circuits before the player read (the C#'s `||` order).
    {
        let t = npcs[me].target;
        let invalid = t < 0
            || t == 255
            || players.get(t as usize).map_or(false, |p| p.dead);
        if invalid {
            target_closest(&mut npcs[me], world, players, true, 37, ticker);
        }
    }
    // `:50380-50400` — the family fade-in. `:50382`'s `velocity.Length()`
    // is a discarded read. The head always fades; a link fades only while
    // its parent (`ai[1]`) is already half-visible (`alpha < 128`).
    if (134..=136).contains(&npc_type) {
        let parent_alpha = if npc_type == 134 {
            0 // the head's own arm of the `||` — the parent read is skipped
        } else if ctx.pool_parent.is_some() {
            pool_parent
                .and_then(|i| npcs.get(i))
                .map_or(255, |n| n.alpha as i32)
        } else {
            usize::try_from(npcs[me].ai[1] as i32)
                .ok()
                .and_then(|i| npcs.get(i))
                .map_or(255, |n| n.alpha as i32)
        };
        if npc_type == 134 || parent_alpha < 128 {
            if npcs[me].alpha != 0 {
                // `:50387-50392` — 2× dust 182, noGravity/noLight, scale 2.
                // W4-f4 (site 50389): the fade burst now rolls the live
                // pool on the caller's UpdateNPCs stream — ZERO explicit
                // rand draws (type 182 hits no per-type tweak). The
                // position is the pre-integration box (the family driver
                // integrates AFTER this step, the C#'s AI-before-move
                // order). `ev.fade_dust` stays the count for the witnesses.
                ev.fade_dust = 2;
                let (fw, fh) = npcs[me].size();
                for _ in 0..2 {
                    let idx = dust.new_dust(
                        rng, dust_ctx, world,
                        glam::Vec2::new(npcs[me].x, npcs[me].y),
                        fw as i32, fh as i32, 182, 0.0, 0.0, 100,
                        Color::default(), 2.0,
                    );
                    let dd = dust.slot_mut(idx);
                    dd.no_gravity = true;
                    dd.no_light = true;
                }
            }
            // `:50394-50398` — `alpha -= 42`, floored at 0 (the port's u8
            // saturates identically for a non-negative start).
            npcs[me].alpha = npcs[me].alpha.saturating_sub(42);
        }
    }
    // `:50401-50418` — an orphaned link dies: `ai[1] <= 0` or the parent's
    // `life <= 0` → `life = 0` + `HitEffect()` + `checkDead()`.
    if npc_type > 134 {
        let orphan = if in_pool {
            pool_parent.map_or(true, |i| npcs.get(i).map_or(true, |n| n.hp <= 0))
        } else {
            let ai1 = npcs[me].ai[1];
            ai1 <= 0.0
                || usize::try_from(ai1 as i32)
                    .ok()
                    .and_then(|i| npcs.get(i))
                    .map_or(true, |n| n.hp <= 0)
        };
        if orphan {
            npcs[me].hp = 0;
            ev.wants_death = true;
        }
    }
    // `:50419-50471` — the host-only block (`Main.netMode != 1`).
    if ctx.net_mode != 1 {
        // `:50421-50443` — the head's first tick spawns the chain.
        if npcs[me].ai[0] == 0.0 && npc_type == 134 {
            // `:50423-50424` — `ai[3] = realLife = whoAmI`; the C#'s whoAmI
            // is always >= 1 for 134-136 (`CannotSpawnInSlot0`), so 0 stays
            // the "no realLife" sentinel: never stamp it.
            let who = ctx.who_am_i.max(1);
            npcs[me].ai[3] = who as f32;
            ev.real_life = Some(who);
            let count = destroyer_segments_count(ctx.get_good_world);
            // The link plan (`:50428-50442`): j in 0..=count, type 135
            // (136 at j == count), each at the parent's bottom-centre with
            // ai[3]/realLife = head, ai[1] = parent, parent.ai[0] = child.
            // The slot writes need NewNPC's allocation — the caller's pass.
            ev.spawn_segments = Some(count);
        }
        // `:50444-50470` — the body's laser cadence.
        if npc_type == 135 {
            // `:50446` — `localAI[0] += Main.rand.Next(4)` EVERY tick.
            npcs[me].local_ai[0] += rng.next_max(4) as f32;
            // `:50447` — the threshold draw happens every tick too (the
            // comparison's right side is evaluated regardless).
            let threshold = rng.next_range(1400, 26000) as f32;
            if npcs[me].local_ai[0] >= threshold {
                npcs[me].local_ai[0] = 0.0;
                // `:50450` — the re-aim before the sight gate.
                target_closest(&mut npcs[me], world, players, true, 37, ticker);
                let p = target_player(players, npcs[me].target);
                let (w, h) = npcs[me].size();
                // `:50451` — `Collision.CanHit(position, w, h, player...)`.
                if crate::projectile::can_hit(
                    world,
                    npcs[me].x,
                    npcs[me].y,
                    w,
                    h,
                    p.x,
                    p.y,
                    p.width as f32,
                    p.height as f32,
                ) {
                    // `:50453` — the muzzle: X float half, Y INTEGER half.
                    let mut mx = npcs[me].x + w * 0.5;
                    let mut my = npcs[me].y + (h as i32 / 2) as f32;
                    // `:50454-50455` — the player centre (float halves)
                    // minus the muzzle, plus the two aim jitters.
                    let mut num8 = p.x + p.width as f32 * 0.5 - mx
                        + rng.next_range(-20, 21) as f32;
                    let mut num9 = p.y + p.height as f32 * 0.5 - my
                        + rng.next_range(-20, 21) as f32;
                    // `:50456-50458` — normalise to speed 8.
                    let num10 = 8.0 / (num8 * num8 + num9 * num9).sqrt();
                    num8 *= num10;
                    num9 *= num10;
                    // `:50460-50461` — the two spread jitters (×0.05).
                    num8 += rng.next_range(-20, 21) as f32 * 0.05;
                    num9 += rng.next_range(-20, 21) as f32 * 0.05;
                    // `:50462-50467` — damage 22/18, type 100, muzzle
                    // offset ×5, timeLeft 300.
                    let damage =
                        attack_damage_for_projectiles(ctx.difficulty, 22.0, 18.0);
                    mx += num8 * 5.0;
                    my += num9 * 5.0;
                    ev.laser = Some(LaserShot {
                        x: mx,
                        y: my,
                        vx: num8,
                        vy: num9,
                        damage,
                        proj_type: 100,
                        time_left: 300,
                    });
                    npcs[me].net_update = true;
                }
            }
        }
    }
    // `:50473-50513` — the tile-overlap probe (`flag2`).
    let mut flag2 = overlaps_solid_or_liquid(world, &npcs[me]);
    // `:50514-50546` — the air/light/dive-gate block.
    if !flag2 {
        // `:50516-50519` — the light rides every family type except a
        // body in its `ai[2] == 1` state.
        if npc_type != 135 || npcs[me].ai[2] != 1.0 {
            let (w, h) = npcs[me].size();
            ev.add_light = Some((
                ((npcs[me].x + (w as i32 / 2) as f32) / 16.0) as i32,
                ((npcs[me].y + (h as i32 / 2) as f32) / 16.0) as i32,
            ));
        }
        npcs[me].local_ai[1] = 1.0;
        // `:50521-50541` — the head dives back down when it has risen
        // above the target and no active player sits within 1000 px.
        if npc_type == 134 {
            let (w, h) = npcs[me].size();
            let rect = (npcs[me].x as i32, npcs[me].y as i32, w as i32, h as i32);
            let p = target_player(players, npcs[me].target);
            if npcs[me].y > p.y {
                let mut far = true;
                for q in players.iter() {
                    if q.active
                        && rects_intersect(
                            rect,
                            (q.x as i32 - 1000, q.y as i32 - 1000, 2000, 2000),
                        )
                    {
                        far = false;
                        break;
                    }
                }
                if far {
                    flag2 = true;
                }
            }
        }
    } else {
        npcs[me].local_ai[1] = 0.0;
    }
    // `:50552-50571` — the daytime escape: sink, double-sink below the
    // surface, despawn the whole family below the rock layer.
    let mut num18 = 16.0f32;
    let p = target_player(players, npcs[me].target);
    // `Main.IsItDay()` (`Main.cs:64539-64546`) — a Remix world always
    // reports false before it reads `dayTime` (the style31/32 fold).
    let is_day = !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) && world.day_time;
    if is_day || p.dead {
        flag2 = false;
        npcs[me].vy += 1.0;
        if (npcs[me].y as f64) > world.world_surface * 16.0 {
            npcs[me].vy += 1.0;
            num18 = 32.0;
        }
        if (npcs[me].y as f64) > world.rock_layer * 16.0 {
            ev.despawn_family = true;
        }
    }
    // `:50572-50578` — the accel pair, ×1.2 on getGoodWorld.
    let mut num19 = 0.1f32;
    let mut num20 = 0.15f32;
    if ctx.get_good_world {
        num19 *= 1.2;
        num20 *= 1.2;
    }
    // `:50579-50588` — the snapped aim: both centres floored to the 16-px
    // grid (the player's halves are INTEGER divisions, the NPC's centre
    // uses float halves before the snap).
    let (w, h) = npcs[me].size();
    let mut vector3 = (npcs[me].x + w * 0.5, npcs[me].y + h * 0.5);
    let mut num21 = p.x + (p.width / 2) as f32;
    let mut num22 = p.y + (p.height / 2) as f32;
    num21 = (num21 / 16.0).trunc() * 16.0;
    num22 = (num22 / 16.0).trunc() * 16.0;
    vector3.0 = (vector3.0 / 16.0).trunc() * 16.0;
    vector3.1 = (vector3.1 / 16.0).trunc() * 16.0;
    num21 -= vector3.0;
    num22 -= vector3.1;
    let mut num23 = (((num21 * num21 + num22 * num22) as f64).sqrt()) as f32;
    // `:50589-50629` — the follower branch: a link chases its parent.
    let follow_parent = if in_pool {
        pool_parent.is_some()
    } else {
        npcs[me].ai[1] > 0.0 && npcs[me].ai[1] < NPC_ARRAY_LEN as f32
    };
    if follow_parent {
        let mut num24 = (44.0 * npcs[me].scale) as i32;
        // `:50594-50595` — re-aim at the parent's centre (INTEGER halves);
        // the `try/catch` (`:50592-50600`) keeps the snapped player aim
        // when the slot is gone.
        vector3 = (npcs[me].x + w * 0.5, npcs[me].y + h * 0.5);
        let parent_idx = if in_pool {
            pool_parent
        } else {
            usize::try_from(npcs[me].ai[1] as i32).ok()
        };
        let parent = parent_idx
            .and_then(|i| npcs.get(i))
            .map(|n| {
                let (pw, ph) = n.size();
                (n.x, n.y, pw, ph)
            });
        if let Some((px, py, pw, ph)) = parent {
            num21 = px + (pw as i32 / 2) as f32 - vector3.0;
            num22 = py + (ph as i32 / 2) as f32 - vector3.1;
        }
        // `:50601-50626` — the C# runs the spacing snap even when the
        // parent read threw (the catch keeps the snapped player aim).
        {
            // `:50601-50613` — the Mech Queen compression: each chain
            // depth shrinks the spacing 10%, floored at 0.
            if num > 0 {
                let mut num25 = num24 as f32 - num24 as f32 * ((num as f32 - 1.0) * 0.1);
                if num25 < 0.0 {
                    num25 = 0.0;
                }
                if num25 > num24 as f32 {
                    num25 = num24 as f32;
                }
                // The C# re-reads the parent here too; a missing slot
                // throws out of the whole branch (the try ends at :50600,
                // so this read is UNGUARDED in the source — the port keeps
                // the aim when the slot is gone, the same net effect as
                // the head's own despawn on a broken chain).
                if let Some((_, py, _, ph)) = parent {
                    num22 = py + (ph as i32 / 2) as f32 + num25 - vector3.1;
                }
            }
            // `:50614-50626` — the spacing snap: rotate toward the parent,
            // then teleport to exactly `num24` px away (velocity zeroed).
            npcs[me].rotation = ((num22 as f64).atan2(num21 as f64)) as f32 + 1.57;
            num23 = (((num21 * num21 + num22 * num22) as f64).sqrt()) as f32;
            if num > 0 {
                // `:50618` — INTEGER division first: `num24 / num2 * num`.
                num24 = num24 / num2 * num;
            }
            num23 = (num23 - num24 as f32) / num23;
            num21 *= num23;
            num22 *= num23;
            npcs[me].vx = 0.0;
            npcs[me].vy = 0.0;
            npcs[me].x += num21;
            npcs[me].y += num22;
            // `:50626` — the final rotation re-reads the parent's centre
            // against the PRE-move centre (the decompiler's `x:`/`y:`
            // named args are the standard `Atan2(y, x)` order).
            if let Some((px, py, pw, ph)) = parent {
                npcs[me].rotation = ((py + (ph as i32 / 2) as f32 - vector3.1) as f64)
                    .atan2((px + (pw as i32 / 2) as f32 - vector3.0) as f64)
                    as f32
                    + 1.57;
            }
        }
    } else {
        // `:50630-50800` — the head's free movement.
        if !flag2 {
            // `:50634-50672` — the air approach: re-pick, gravity 0.15
            // toward the cap, then the three-way horizontal steer.
            target_closest(&mut npcs[me], world, players, true, 37, ticker);
            npcs[me].vy += 0.15;
            if npcs[me].vy > num18 {
                npcs[me].vy = num18;
            }
            if ((npcs[me].vx.abs() + npcs[me].vy.abs()) as f64) < num18 as f64 * 0.4 {
                if npcs[me].vx < 0.0 {
                    npcs[me].vx -= num19 * 1.1;
                } else {
                    npcs[me].vx += num19 * 1.1;
                }
            } else if npcs[me].vy == num18 {
                if npcs[me].vx < num21 {
                    npcs[me].vx += num19;
                } else if npcs[me].vx > num21 {
                    npcs[me].vx -= num19;
                }
            } else if npcs[me].vy > 4.0 {
                if npcs[me].vx < 0.0 {
                    npcs[me].vx += num19 * 0.9;
                } else {
                    npcs[me].vx -= num19 * 0.9;
                }
            }
        } else {
            // `:50674-50689` — the burrow roar on the sound cooldown.
            if ctx.sound_delay == 0 {
                let mut num26 = num23 / 40.0;
                if num26 < 10.0 {
                    num26 = 10.0;
                }
                if num26 > 20.0 {
                    num26 = 20.0;
                }
                ctx.sound_delay = num26 as i32;
                ev.roar = true;
            }
            // `:50690-50695` — re-normalise the snapped aim to the cap;
            // `num27`/`num28` latch the UNSCALED magnitudes.
            num23 = (((num21 * num21 + num22 * num22) as f64).sqrt()) as f32;
            let num27 = num21.abs();
            let num28 = num22.abs();
            let num29 = num18 / num23;
            num21 *= num29;
            num22 *= num29;
            // `:50696-50714` — both axes aligned: the fast 0.15 approach.
            let vx = npcs[me].vx;
            let vy = npcs[me].vy;
            if ((vx > 0.0 && num21 > 0.0) || (vx < 0.0 && num21 < 0.0))
                && ((vy > 0.0 && num22 > 0.0) || (vy < 0.0 && num22 < 0.0))
            {
                if npcs[me].vx < num21 {
                    npcs[me].vx += num20;
                } else if npcs[me].vx > num21 {
                    npcs[me].vx -= num20;
                }
                if npcs[me].vy < num22 {
                    npcs[me].vy += num20;
                } else if npcs[me].vy > num22 {
                    npcs[me].vy -= num20;
                }
            }
            // `:50715-50755` — any axis aligned: the 0.1 approach plus the
            // two perpendicular turn boosts.
            let vx = npcs[me].vx;
            let vy = npcs[me].vy;
            if (vx > 0.0 && num21 > 0.0)
                || (vx < 0.0 && num21 < 0.0)
                || (vy > 0.0 && num22 > 0.0)
                || (vy < 0.0 && num22 < 0.0)
            {
                if npcs[me].vx < num21 {
                    npcs[me].vx += num19;
                } else if npcs[me].vx > num21 {
                    npcs[me].vx -= num19;
                }
                if npcs[me].vy < num22 {
                    npcs[me].vy += num19;
                } else if npcs[me].vy > num22 {
                    npcs[me].vy -= num19;
                }
                if (num22.abs() as f64) < num18 as f64 * 0.2
                    && ((npcs[me].vx > 0.0 && num21 < 0.0)
                        || (npcs[me].vx < 0.0 && num21 > 0.0))
                {
                    if npcs[me].vy > 0.0 {
                        npcs[me].vy += num19 * 2.0;
                    } else {
                        npcs[me].vy -= num19 * 2.0;
                    }
                }
                if (num21.abs() as f64) < num18 as f64 * 0.2
                    && ((npcs[me].vy > 0.0 && num22 < 0.0)
                        || (npcs[me].vy < 0.0 && num22 > 0.0))
                {
                    if npcs[me].vx > 0.0 {
                        npcs[me].vx += num19 * 2.0;
                    } else {
                        npcs[me].vx -= num19 * 2.0;
                    }
                }
            } else if num27 > num28 {
                // `:50756-50777` — the horizontal-dominant turn.
                if npcs[me].vx < num21 {
                    npcs[me].vx += num19 * 1.1;
                } else if npcs[me].vx > num21 {
                    npcs[me].vx -= num19 * 1.1;
                }
                if ((npcs[me].vx.abs() + npcs[me].vy.abs()) as f64)
                    < num18 as f64 * 0.5
                {
                    if npcs[me].vy > 0.0 {
                        npcs[me].vy += num19;
                    } else {
                        npcs[me].vy -= num19;
                    }
                }
            } else {
                // `:50778-50799` — the vertical-dominant turn.
                if npcs[me].vy < num22 {
                    npcs[me].vy += num19 * 1.1;
                } else if npcs[me].vy > num22 {
                    npcs[me].vy -= num19 * 1.1;
                }
                if ((npcs[me].vx.abs() + npcs[me].vy.abs()) as f64)
                    < num18 as f64 * 0.5
                {
                    if npcs[me].vx > 0.0 {
                        npcs[me].vx += num19;
                    } else {
                        npcs[me].vx -= num19;
                    }
                }
            }
        }
        // `:50801` — the velocity tilt (the 1.57f literal, NOT π/2).
        npcs[me].rotation = ((npcs[me].vy as f64).atan2(npcs[me].vx as f64)) as f32 + 1.57;
        // `:50802-50824` — the head's net-sync flags: the burrow state
        // flip and the velocity sign reversals (unless justHit).
        if npc_type == 134 {
            if flag2 {
                if npcs[me].local_ai[0] != 1.0 {
                    npcs[me].net_update = true;
                }
                npcs[me].local_ai[0] = 1.0;
            } else {
                if npcs[me].local_ai[0] != 0.0 {
                    npcs[me].net_update = true;
                }
                npcs[me].local_ai[0] = 0.0;
            }
            if ((npcs[me].vx > 0.0 && npcs[me].old_vx < 0.0)
                || (npcs[me].vx < 0.0 && npcs[me].old_vx > 0.0)
                || (npcs[me].vy > 0.0 && npcs[me].old_vy < 0.0)
                || (npcs[me].vy < 0.0 && npcs[me].old_vy > 0.0))
                && !ctx.just_hit
            {
                npcs[me].net_update = true;
            }
        }
    }
    // `:50826-50838` — the Mech Queen ride: the head hangs 100 px below
    // the Queen's centre, spun by her horizontal velocity.
    if ctx.mech_queen_up && npc_type == 134 {
        if let Some(q) = ctx.mech_queen_pose {
            let qcx = q.center_x;
            let qcy = q.center_y;
            let num30 = q.vx * 0.025;
            let (rx, ry) = rotated_by(qcx, qcy + 100.0, num30 as f64, qcx, qcy);
            let (w, h) = npcs[me].size();
            npcs[me].x = rx - w / 2.0 + q.vx;
            npcs[me].y = ry - h / 2.0 + q.vy;
            npcs[me].vx = 0.0;
            npcs[me].vy = 0.0;
            npcs[me].rotation = num30 * 0.75 + std::f32::consts::PI;
        }
    }
    ev
}

/// The Probe's shot intent (`NPC.cs:51209-51225`): projectile type 84 at
/// the SNAPPED centre (`vector`, the 8-px grid), velocity = the snapped aim
/// (`num4`/`num5` — NOT re-normalised in the classic fight), damage
/// `GetAttackDamage_ForProjectiles(25, 22)` (`:51214`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub proj_type: i32,
}

/// The Probe's machine — `AI_005_EaterOfSouls`'s type-139 path
/// (`NPC.cs:50841-51521`, the arm dispatched by aiStyle 5). The classic
/// solo port (no Mech Queen, no zenithWorld, single-player host):
///
/// * `:50847-50849` — the target re-pick runs EVERY tick (the C#'s
///   `target <= 255` middle term is always true — the port's
///   `target_closest`, aiStyle 5).
/// * `:50890-50898` — `GetTargetData()` (via `HasValidTarget`,
///   `:6688-6702`) rejects an inactive/dead/ghost player: the data is the
///   struct default (`Type None`, zero Position/Size → aim origin) and the
///   fire gate's `Type != None` term fails.
/// * `:50899-50900` — `num = 6`, `num2 = 0.05` (the default row; 139's own
///   `num = 3` branch is zenithWorld-only, `:51012-51015`).
/// * `:51016-51042` — the 8-px snapped aim at speed `num`.
/// * `:51043-51077` — the `num8` wobble: 139 IS in the `num8` set, so while
///   the raw distance > 100 the `ai[0]` counter drives the ±0.023 drifts
///   (the same family block the Eater of Souls rides).
/// * `:51078-51082` — the `flag` flee vector is dead code: `flag` is read
///   only when `targetData.Type == Player`, and a dead player already fails
///   `HasValidTarget`, so the arm is never reached.
/// * `:51087-51142` — the `ai[3] != 0` Mech-Queen ride is constants-off;
///   the else arm clears `dontTakeDamage` (`:51143-51146`) and runs the
///   plain approach (`flag5` false for 139 — no double-add, `:51045`).
/// * `:51193-51243` — the laser cadence: `localAI[0]++` every tick
///   (`+2` more while riding, `justHit` resets), fires at ≥ 120 behind the
///   `Main.netMode != 1` gate (`:51209`, the client keeps its counter and
///   emits nothing) when the target exists, the firing-distance rect holds
///   and `CanHit` passes;
///   then the tile-light probe and the sprite-aim rotation
///   (`atan2(num5, num4)`, +3.14 when the aim points left — `:51234-51243`).
/// * `:51258-51309` — the collide-bounce block: 139 is on the family list
///   (`num14 = 0.7`) but `noTileCollide` (`SetDefaults :10732`) means the
///   port integrates straight through (the `hover_step` convention); the
///   trail dust excludes 139 (`:51297`), so NO rand draws ride it.
/// * `:51417-51434` — the far-chase boost: when the snapped distance > 600
///   and the velocity aligns with the aim, `vx *= 1.05` below 12; else
///   `vx *= 0.9`. The C# mutates velocity here and the framework integrates
///   afterwards (`:91741`), so the boost affects THIS tick's move.
/// * `:51512-51515` — the day sink: 139 is not in the exclusion list, so at
///   dawn it sinks `num2 * 2` and `EncourageDespawn(10)`s.
/// * `:51517-51520` — the velocity-reversal resync (kept; never arms here
///   because `oldVelocity` is refreshed only by `UpdateCollision`
///   (`:93821`), which `noTileCollide` skips, `:91724-91741`).
///
/// RNG: the type-139 path draws NOTHING from `Main.rand` (the wobble is a
/// counter, the dust arms exclude 139) — the function takes no rng, so the
/// `UpdateNPCs` stream is untouched BY CONSTRUCTION.
///
/// The production caller uses [`probe_step_with_difficulty`]; this classic
/// (difficulty 1.0) form is the in-file witness seam.
#[allow(dead_code)]
pub fn probe_step(
    n: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    just_hit: bool,
    ticker: u64,
) -> Option<ProbeShot> {
    probe_step_with_difficulty(n, world, players, just_hit, ticker, 1.0)
}

/// [`probe_step`] with `Main.Difficulty` (`Main.cs:2702-2727`) threaded for
/// the shot's `GetAttackDamage_ForProjectiles(25f, 22f)` (`NPC.cs:51214`,
/// `:7086-7089`): 25 on Classic, 22 on Expert. The classic caller keeps
/// [`probe_step`]'s 1.0 and the single-player `net_mode` 0; the
/// net-mode-aware form is [`probe_step_with_net_mode`].
pub fn probe_step_with_difficulty(
    n: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    just_hit: bool,
    ticker: u64,
    difficulty: f32,
) -> Option<ProbeShot> {
    probe_step_with_net_mode(n, world, players, just_hit, ticker, difficulty, 0)
}

/// The Destroyer head (type 134) an `ai[3] != 0` Mech Queen probe mounts on
/// (`NPC.cs:51093-51120`), resolved by the caller against the live pool:
/// `(int)ai[2]` when inside `0..Main.maxNPCs` (200), else `FindFirstNPC(134)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeHead {
    /// `(int)ai[2]` was out of range: C# ran `FindFirstNPC(134)`, wrote
    /// `ai[2] = num9` and set `netUpdate = true` (`:51094-51099`).
    pub rescanned: bool,
    /// The resolved `num9` (`-1` = `FindFirstNPC` found no head).
    pub index: i32,
    /// `Some((Center.X, Center.Y, rotation))` when `index` holds an active
    /// type-134 head; `None` takes the C# clear arm (`:51103-51110`).
    pub pose: Option<(f32, f32, f32)>,
}

/// The Probe's per-tick env — the style32/39 convention: the inputs the
/// pure machine cannot read off `Npc` itself. The classic wrappers
/// ([`probe_step`], [`probe_step_with_difficulty`],
/// [`probe_step_with_net_mode`]) fill the single-player, no-Queen
/// defaults; once the sim's Probe pass threads the live values it should
/// call [`probe_step_with_env`] (`net_mode` from
/// `crate::bug_net::app_net_mode(app)` — the F446 c1107 note,
/// `mech_queen_up` from the pool's latched 127, `target_velocity` from
/// the session player).
#[derive(Clone, Copy, Debug)]
pub struct ProbeEnv {
    /// `NPC.justHit` (`NPC.cs:51200-51203` — the one-tick strike flag).
    pub just_hit: bool,
    /// `Main.EverLastingTicker` for `TargetClosest`'s stamp — 0 until the
    /// caller migration.
    pub ticker: u64,
    /// `Main.Difficulty` (`NPC.cs:51214` — the shot damage remap).
    pub difficulty: f32,
    /// `Main.netMode` (`NPC.cs:51209`) — 0 single-player / 2 host pass;
    /// a client (1) never resets `localAI[0]` and never fires.
    pub net_mode: i32,
    /// `NPC.IsMechQueenUp` (`NPC.cs:6899-6914`): the 360-tick cadence
    /// (`:51205-51208`) and the lead-homing shot (`:51217-51222`).
    pub mech_queen_up: bool,
    /// The target player's `velocity` (`NPCAimedTarget.Velocity`,
    /// `DataStructures/NPCAimedTarget.cs:43`, built at `NPC.cs:6942`) —
    /// read only by the queen's lead-homing arm (`:51219`).
    pub target_velocity: (f32, f32),
    /// The Mech Queen's `velocity` (`NPC.cs:51117` — the `ai[3] != 0`
    /// mounted probe copies it verbatim).
    pub mech_queen_velocity: (f32, f32),
    /// The Destroyer head (134) for the `ai[3] != 0` mount
    /// (`NPC.cs:51093-51120`); `None` = no head (the clear arm).
    pub mount_head: Option<ProbeHead>,
}

impl Default for ProbeEnv {
    fn default() -> Self {
        Self {
            just_hit: false,
            ticker: 0,
            difficulty: 1.0,
            net_mode: 0,
            mech_queen_up: false,
            target_velocity: (0.0, 0.0),
            mech_queen_velocity: (0.0, 0.0),
            mount_head: None,
        }
    }
}

/// [`probe_step_with_difficulty`] with `Main.netMode` (`NPC.cs:51209`)
/// threaded for the fire gate `if (Main.netMode != 1 && localAI[0] >=
/// num10)`: a client (1) never resets `localAI[0]` and never emits the
/// shot, while the `localAI[0]++` increment (`:51195`), the `justHit`
/// reset (`:51200-51203`) and the sprite-aim rotation (`:51234-51243`)
/// stay unconditional. Single-player / host are 0 / 2 (both pass).
pub fn probe_step_with_net_mode(
    n: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    just_hit: bool,
    ticker: u64,
    difficulty: f32,
    net_mode: i32,
) -> Option<ProbeShot> {
    probe_step_with_env(
        n,
        world,
        players,
        &ProbeEnv { just_hit, ticker, difficulty, net_mode, ..ProbeEnv::default() },
    )
}

/// [`probe_step_with_net_mode`] with the full env — the Mech Queen
/// branches (`NPC.cs:51205-51208` 360-tick cadence, `:51217-51222`
/// lead-homing shot at `targetData.Center - Center - targetData.Velocity
/// * 20` normalised to speed 8, `:51419-51424` the 5-cap far chase,
/// `:51436-51445` the 120-px leash) read `env.mech_queen_up` and
/// `env.target_velocity`; `:51087-51140`'s `ai[3] != 0` mount/clear arm
/// reads `env.mount_head` / `env.mech_queen_velocity`, and
/// `:51196-51199`'s `ai[3] != 0` +2 reads the probe's own (post-branch)
/// `ai[3]`. The false default keeps the classic 120-tick snapped-aim shot.
pub fn probe_step_with_env(
    n: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    env: &ProbeEnv,
) -> Option<ProbeShot> {
    // A03-0002 — `SetDefaults`' seed tail (`NPC.cs:17883-18136`) for a Probe
    // built outside the spawn helper (tests / direct AI callers): FTW 139
    // `scale *= 1.6f` + the (int)(30 * 1.6) = 48 box, tenth 0.5x, zenith
    // life *0.8. `size_override == None` is the "tail not applied" marker;
    // spawned Probes already carry it from `Npc::spawn_seed_adjusted`.
    if n.size_override.is_none() {
        n.apply_seed_adjustments(SeedAdjust::from_world(world));
    }
    // `:50847-50849` — `target < 0 || target <= 255 || dead`: the middle
    // term is ALWAYS true (the 255-slot array), so AI_005 re-picks the
    // target EVERY tick — unlike AI_037's `== 255` sentinel gate.
    target_closest(n, world, players, true, 5, env.ticker);
    let p = target_player(players, n.target);
    // `:50890-50898` + `GetTargetData` (`:6932-6943`): `HasValidTarget`
    // (`:6688-6702`) rejects an inactive/dead/ghost player, returning the
    // struct default (Type None, zero Position and Size → centre origin).
    let target_valid = p.active && !p.dead && !p.ghost;
    let (tp_x, tp_y, tp_w, tp_h) = if target_valid {
        (p.x, p.y, p.width, p.height)
    } else {
        (0.0f32, 0.0f32, 0i32, 0i32)
    };
    // A02-0121 / `NPC.cs:50897` — `flag2 = AI_GlobalFiringDistanceCheck(
    // Center, player.Center)` is latched at the AI head, BEFORE the mount
    // arm (`:51116`) rewrites `Center`; the `:51212` gate reads this
    // snapshot. The firing-distance rect (`AI_GlobalFiringDistanceCheck`,
    // `NPC.cs:56475-56481`): the target centre's 1920×1200 view rect
    // deflated 50, containing the probe's tick-start centre.
    let in_range = target_valid
        && firing_distance_check(
            n.center(),
            (p.x + p.width as f32 * 0.5, p.y + p.height as f32 * 0.5),
        );
    // `:50899-50900` — the default speed pair; `:51012-51015` — type 139 in
    // `Main.zenithWorld` drops the aim speed to 3 (`SeedFlags::ZENITH`).
    let mut num = 6.0f32;
    if world.seeds.contains(tr_core::seeds::SeedFlags::ZENITH) {
        num = 3.0;
    }
    let num2 = 0.05f32;
    let (w, h) = n.size();
    // `:51016-51024` — the 8-px snap on both centres (the target's halves
    // are INTEGER divisions, `:51017-51018`).
    let mut vector = (n.x + w * 0.5, n.y + h * 0.5);
    let mut num4 = tp_x + (tp_w / 2) as f32;
    let mut num5 = tp_y + (tp_h / 2) as f32;
    num4 = (num4 / 8.0).trunc() * 8.0;
    num5 = (num5 / 8.0).trunc() * 8.0;
    vector.0 = (vector.0 / 8.0).trunc() * 8.0;
    vector.1 = (vector.1 / 8.0).trunc() * 8.0;
    num4 -= vector.0;
    num5 -= vector.1;
    let mut num6 = (num4 * num4 + num5 * num5).sqrt();
    let num7 = num6;
    // `:51027-51031` — `flag3` (the > 600 px chase flag).
    let flag3 = num6 > 600.0;
    // `:51032-51042` — the normalised aim; a zero distance keeps velocity.
    if num6 == 0.0 {
        num4 = n.vx;
        num5 = n.vy;
    } else {
        num6 = num / num6;
        num4 *= num6;
        num5 *= num6;
    }
    // `:51043-51071` — the `num8` wobble (139 is in the set, `:51043`;
    // `flag4` false). The `|` operands are plain bools — no short-circuit
    // difference. The inner gate is the RAW distance > 100.
    if num7 > 100.0 {
        n.ai[0] += 1.0;
        if n.ai[0] > 0.0 {
            n.vy += 0.023;
        } else {
            n.vy -= 0.023;
        }
        if n.ai[0] < -100.0 || n.ai[0] > 100.0 {
            n.vx += 0.023;
        } else {
            n.vx -= 0.023;
        }
        if n.ai[0] > 200.0 {
            n.ai[0] = -200.0;
        }
    }
    // `:51078-51082` — the `flag` flee vector is unreachable (a dead player
    // fails `GetTargetData`'s `HasValidTarget`); the aim above already used
    // the default (origin) target centre.
    // `:51087-51179` — type 139 with `ai[3] != 0` (the Mechdusa-spawned
    // probes) takes the mount/clear arm INSTEAD of the approach: with the
    // Mech Queen up and a live type-134 Destroyer head it rides the head at
    // `(26 * ai[3], 0)` rotated by the head's rotation, copies the Queen's
    // velocity and is invulnerable; otherwise it clears `ai[3]` (flagging
    // `netUpdate` when `ai[3] > 0`). The else arm clears the shield
    // (`:51143-51145`) and approaches (`flag5` false for 139).
    if n.ai[3] != 0.0 {
        let mut mounted = false;
        if env.mech_queen_up {
            let head = env.mount_head.unwrap_or(ProbeHead {
                rescanned: false,
                index: -1,
                pose: None,
            });
            let num9 = head.index;
            // `:51094-51099` — out-of-range slot re-scans for a 134 head.
            if head.rescanned {
                n.ai[2] = num9 as f32;
                n.net_update = true;
            }
            // `:51100-51120` — a live type-134 head mounts the probe.
            if num9 > -1 {
                if let Some((hcx, hcy, hrotation)) = head.pose {
                    let (rx, ry) = rotated_by(
                        hcx + 26.0 * n.ai[3],
                        hcy,
                        hrotation as f64,
                        hcx,
                        hcy,
                    );
                    let (w, h) = n.size();
                    n.x = rx - w * 0.5;
                    n.y = ry - h * 0.5;
                    n.vx = env.mech_queen_velocity.0;
                    n.vy = env.mech_queen_velocity.1;
                    n.dont_take_damage = true;
                    mounted = true;
                }
            }
        }
        if !mounted {
            // `:51105-51110`, `:51121-51129`, `:51131-51139` — the clear arm.
            n.dont_take_damage = false;
            if n.ai[3] > 0.0 {
                n.net_update = true;
            }
            n.ai[3] = 0.0;
        }
    } else {
        n.dont_take_damage = false;
        if n.vx < num4 {
            n.vx += num2;
        } else if n.vx > num4 {
            n.vx -= num2;
        }
        if n.vy < num5 {
            n.vy += num2;
        } else if n.vy > num5 {
            n.vy -= num2;
        }
    }
    // `:51193-51243` — the laser cadence + the sprite-aim rotation.
    let mut shot = None;
    n.local_ai[0] += 1.0;
    // `:51196-51199` — the Mechdusa-spawned probes (`ai[3] = ±1`,
    // `NPC.cs:19855-19856`) earn +2 on the cadence every tick.
    if n.ai[3] != 0.0 {
        n.local_ai[0] += 2.0;
    }
    // `:51200-51203` — `justHit` resets the counter (the one-tick flag the
    // caller now supplies; NOT the `hurt_cd` window).
    if env.just_hit {
        n.local_ai[0] = 0.0;
    }
    // `:51204-51208` — the 120-tick threshold, 360 with the Mech Queen,
    // behind the `Main.netMode != 1` gate: a client leaves the counter
    // and does not fire (the increment above and the rotation below stay
    // unconditional, as in the C#).
    let num10 = if env.mech_queen_up { 360.0 } else { 120.0 };
    if env.net_mode != 1 && n.local_ai[0] >= num10 {
        n.local_ai[0] = 0.0;
        // `:51212` — `(targetData.Type != None) & flag2` then `CanHit`;
        // `flag2` is the pre-mount snapshot latched at `:50897` (A02-0121).
        if in_range
            && crate::projectile::can_hit(
                world,
                n.x,
                n.y,
                w,
                h,
                p.x,
                p.y,
                p.width as f32,
                p.height as f32,
            )
        {
            // `:51214-51225` — damage 25/22, type 84, the SNAPPED centre;
            // velocity is the snapped aim, or the Queen's lead-homing
            // `(targetData.Center - Center - targetData.Velocity * 20)`
            // `SafeNormalize(Vector2.UnitY) * 8` (`:51217-51222`).
            let mut vx = num4;
            let mut vy = num5;
            if env.mech_queen_up {
                let tcx = tp_x + tp_w as f32 * 0.5;
                let tcy = tp_y + tp_h as f32 * 0.5;
                let pcx = n.x + w * 0.5;
                let pcy = n.y + h * 0.5;
                let mut dx = tcx - pcx - env.target_velocity.0 * 20.0;
                let mut dy = tcy - pcy - env.target_velocity.1 * 20.0;
                // `Utils.SafeNormalize` (`Utils.cs:1928-1935`): the zero /
                // NaN vector falls back to `Vector2.UnitY` = (0, 1).
                if (dx == 0.0 && dy == 0.0) || dx.is_nan() || dy.is_nan() {
                    dx = 0.0;
                    dy = 1.0;
                } else {
                    let len = (dx * dx + dy * dy).sqrt();
                    dx /= len;
                    dy /= len;
                }
                vx = dx * 8.0;
                vy = dy * 8.0;
            }
            shot = Some(ProbeShot {
                x: vector.0,
                y: vector.1,
                vx,
                vy,
                damage: attack_damage_for_projectiles(env.difficulty, 25.0, 22.0),
                proj_type: 84,
            });
        }
    }
    // `:51226-51233` — the tile-light probe (no port lighting seam inside
    // the AI; the fixed 0.3/0.1/0.05 colour rides the sim's light pass
    // convention — SKIPPED like the other machines' AddLight lines).
    // `:51234-51243` — the sprite-aim rotation (the type-23 shape).
    if num4 > 0.0 {
        n.sprite_dir = 1;
        n.rotation = num5.atan2(num4);
    }
    if num4 < 0.0 {
        n.sprite_dir = -1;
        n.rotation = num5.atan2(num4) + 3.14;
    }
    // `:51258-51309` — the bounce block: `noTileCollide` (`:10732`) means
    // the direct integration (the collideX/Y flags never arm); the dust
    // arm excludes 139 (`:51297`) — no draws.
    // `:51417-51434` — the far-chase boost (the non-short-circuit `&` is
    // two plain bools). The C# boosts the velocity BEFORE the framework's
    // integration, so this tick's move uses it.
    if flag3 {
        if (n.vx > 0.0 && num4 > 0.0) || (n.vx < 0.0 && num4 < 0.0) {
            // `:51419-51424` — the far-chase cap is 12, or 5 with the
            // Mech Queen.
            let num27 = if env.mech_queen_up { 5.0f32 } else { 12.0f32 };
            if n.vx.abs() < num27 {
                n.vx *= 1.05;
            }
        } else {
            n.vx *= 0.9;
        }
    }
    // `:51436-51445` — the Queen's 120-px leash: while `ai[2] == 0` the
    // probe is pushed back to `Center = center - v.SafeNormalize(UnitY) *
    // 120` from the target centre (`GetTargetData().Center`).
    if env.mech_queen_up && n.ai[2] == 0.0 {
        let tcx = tp_x + tp_w as f32 * 0.5;
        let tcy = tp_y + tp_h as f32 * 0.5;
        let vx = tcx - (n.x + w * 0.5);
        let vy = tcy - (n.y + h * 0.5);
        let len = (vx * vx + vy * vy).sqrt();
        if len < 120.0 {
            let (nx, ny) = if (vx == 0.0 && vy == 0.0) || vx.is_nan() || vy.is_nan() {
                (0.0f32, 1.0f32)
            } else {
                (vx / len, vy / len)
            };
            n.x = tcx - nx * 120.0 - w * 0.5;
            n.y = tcy - ny * 120.0 - h * 0.5;
        }
    }
    // `:51512-51515` — the day/dead despawn sink. `flag` (`player.dead`) is
    // unreachable (see `GetTargetData`), and 139 is not in the C#
    // exclusion list, so a daytime Probe sinks and starts its 10-tick
    // despawn window. `Main.IsItDay()` (`Main.cs:64539-64546`) is hard
    // false on a Remix world before it reads `dayTime` (the style31/32 fold).
    if !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) && world.day_time {
        n.vy -= num2 * 2.0;
        n.encourage_despawn_post_tick(10);
    }
    // `:51517-51520` — the velocity-reversal resync. Kept verbatim, but it
    // cannot fire: the C# `oldVelocity` is only written inside
    // `UpdateCollision` (`:93821`), which `noTileCollide` skips
    // (`:91724-91741`), so the comparison runs against the stale/zero
    // value.
    if ((n.vx > 0.0 && n.old_vx < 0.0)
        || (n.vx < 0.0 && n.old_vx > 0.0)
        || (n.vy > 0.0 && n.old_vy < 0.0)
        || (n.vy < 0.0 && n.old_vy > 0.0))
        && !env.just_hit
    {
        n.net_update = true;
    }
    // `:91729-91741` — the `noTileCollide` framework integration, AFTER the
    // AI's velocity writes (the C# `UpdateNPC` position += velocity). No
    // off-world kill here: `UpdateNPC`/`AI_005` have no such rule for 139
    // (`NPC.cs:91733-91742`), and C# only moves position + checks water.
    // A02-0098 / `NPC.cs:91729-91741` — the framework noTileCollide tail:
    // dead-band + oldPosition/oldDirection latch + WetCollision buff strip.
    n.integrate_no_tile_collide(world);
    shot
}

/// One tick of the whole family — the sim driver's core (the pieces the
/// tests drive directly). Runs AFTER the per-NPC step (the `AI_006` pass's
/// position, `world_sim/npcs.rs::update_destroyers`):
///
/// 1. the head's first tick allocates the chain (the C#'s `NewNPC` loop,
///    `NPC.cs:50421-50443` — j 0..=count, 135s then the 136 at j == count,
///    each at the parent's bottom-centre; `NewNPC` draws no rand);
/// 2. the `realLife` pool pays parked damage and mirrors the head's life
///    onto the links (`NPC.cs:82358-82362`, the worm pass's precedent);
/// 3. every family slot runs `destroyer_step` in pool order (the C#'s
///    `UpdateNPC` slot order — the head's slot is below its children's,
///    `GetAvailableNPCSlot` searches upward from the head's `Start`).
///
/// Slot mapping (A05 c0317/c0318: in place over the real pool, like the C#
/// `AI_037_Destroyer`): the port's compacting pool has no stable `ai[1]`/
/// `ai[3]` slot links, so the driver temporarily stamps `ai[1]` with the real
/// pool slot of each segment's parent (resolved by `worm_id`/`seg_index`) and
/// passes the link through `DestroyerCtx::pool_parent` (where pool slot 0 is
/// a valid parent), then restores the original `ai[1]`. No scratch Npc copies
/// and no per-tick HashMaps.
///
/// RNG: `destroyer_step`'s body cadence draws (2 per body per tick,
/// +4 on a firing tick), in pool order on the caller's `UpdateNPCs`
/// stream, plus the For-the-Worthy `NewNPC` `Next(3)` per spawned link
/// (`NPC.cs:81731-81741`, 101 calls on the head's spawn tick, after the
/// head's fade dust and before the body cadence, `:50380-50444`). In a
/// normal world the chain spawn and the pool mirror draw NOTHING.
///
/// Returns `(pool_index, events)` per family slot, in tick order.
///
/// This classic (difficulty 1.0) form is the in-file witness seam; the
/// production caller uses [`destroyer_family_step_with_net_mode`]. The
/// getGoodWorld reads come from the world slice (`world.seeds`), so a
/// For-the-Worthy world gets the 100-link chain here too.
#[allow(dead_code)] // the production driver threads Main.Difficulty (a04-s095-2)
pub fn destroyer_family_step(
    npcs: &mut Vec<Npc>,
    world: &World,
    players: &[TargetCandidate],
    rng: &mut UnifiedRandom,
    next_worm_id: &mut u32,
    ticker: u64,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> Vec<(usize, DestroyerEvents)> {
    destroyer_family_step_with_difficulty(
        npcs, world, players, rng, next_worm_id, ticker, dust, dust_ctx, 1.0,
    )
}

/// [`destroyer_family_step`] with `Main.Difficulty` (`Main.cs:2702-2727`)
/// threaded for the body laser's `GetAttackDamage_ForProjectiles(22f, 18f)`
/// (`NPC.cs:50462`, `:7086-7089`): 22 on Classic, 18 on Expert/Master. The
/// classic caller keeps [`destroyer_family_step`]'s 1.0 and the
/// single-player `net_mode` 0; the net-mode-aware form is
/// [`destroyer_family_step_with_net_mode`].
pub fn destroyer_family_step_with_difficulty(
    npcs: &mut Vec<Npc>,
    world: &World,
    players: &[TargetCandidate],
    rng: &mut UnifiedRandom,
    next_worm_id: &mut u32,
    ticker: u64,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    difficulty: f32,
) -> Vec<(usize, DestroyerEvents)> {
    destroyer_family_step_with_net_mode(
        npcs, world, players, rng, next_worm_id, ticker, dust, dust_ctx, 0, difficulty,
    )
}

/// [`destroyer_family_step_with_difficulty`] with `Main.netMode`
/// (`NPC.cs:50419`: the chain spawn and the type-135 cadence/laser run only
/// when `netMode != 1`) threaded. The production caller passes
/// `crate::bug_net::app_net_mode(app) as i32`; a client skips the spawn and
/// the body RNG/laser exactly as the C#.
pub fn destroyer_family_step_with_net_mode(
    npcs: &mut Vec<Npc>,
    world: &World,
    players: &[TargetCandidate],
    rng: &mut UnifiedRandom,
    next_worm_id: &mut u32,
    ticker: u64,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    net_mode: i32,
    difficulty: f32,
) -> Vec<(usize, DestroyerEvents)> {
    // `Main.getGoodWorld` (`NPC.cs:50574`, `:51551-51558`): the port reads
    // the For-the-Worthy seed off the world (the `npc.rs` style-55/121
    // convention, `world_sim/npcs.rs`'s own difficulty derivation).
    let get_good_world =
        world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    // 1. The chain spawn (the head's first tick, `ai[0] == 0`), host-only
    // (`NPC.cs:50419`: `if (Main.netMode != 1)`).
    let head_idx = if net_mode != 1 {
        npcs.iter()
            .position(|n| n.kind == NpcKind::TheDestroyer && n.hp > 0 && n.ai[0] == 0.0)
    } else {
        None
    };
    if let Some(head) = head_idx {
        if npcs[head].worm_id == 0 {
            npcs[head].worm_id = *next_worm_id;
            *next_worm_id += 1;
        }
        let count = destroyer_segments_count(get_good_world);
        // `:50423-50424` — `ai[3] = realLife = whoAmI`. The C# forbids
        // 134-136 in slot 0 (`CannotSpawnInSlot0`), so whoAmI is always >= 1
        // and 0 is the "no realLife" sentinel: stamp the positive pool
        // index + 1, never the compacting index (`npcs[0]` would give 0).
        let who = (head + 1) as f32;
        npcs[head].ai[3] = who;
        // A03-0002 — `SetDefaults`' seed tail for a head built outside the
        // spawn helper (tests / direct calls): FTW 134 FTW 1.3x -> 1.625 /
        // 76 box; spawned heads already carry it (`size_override` marker).
        if npcs[head].size_override.is_none() {
            npcs[head].apply_seed_adjustments(SeedAdjust::from_world(world));
        }
        let (hw, hh) = npcs[head].size();
        // `:50435` — the bottom-centre anchor (the integer casts;
        // `base.width / 2` is INTEGER division).
        let spawn_x = (npcs[head].x + (hw as i32 / 2) as f32) as i32 as f32;
        let spawn_y = (npcs[head].y + hh) as i32 as f32;
        let first_child_idx = npcs.len();
        let wid = npcs[head].worm_id;
        for j in 0..=count {
            // `:50430-50434` — 136 at j == count, else 135.
            let kind = if j == count {
                NpcKind::TheDestroyerTail
            } else {
                NpcKind::TheDestroyerBody
            };
            // `NPC.cs:81747` + `:18113-18119`, `:18134-18135` — each link is a
            // `NewNPC` whose `SetDefaults` runs the seed tail (A03-0002: FTW
            // 135/136 scale 1.625 / 76 box, tenth 0.5x; zenith life *0.8)
            // and places `Bottom = (X, Y)` (`:81749`) on the chain anchor.
            let mut link = Npc::spawn_seed_adjusted(
                kind,
                spawn_x,
                spawn_y,
                1,
                0.0,
                SeedAdjust::from_world(world),
            );
            link.hp = link.max_hp;
            link.worm_id = wid;
            link.seg_index = (j + 1) as u32;
            link.ai[3] = who;
            // `:50439` — `Main.npc[num6].ai[0] = num5`: every parent points
            // at the next pushed slot; the tail (j == count) is never a
            // parent and keeps ai[0] = 0.
            if j < count {
                link.ai[0] = (first_child_idx + j as usize + 1) as f32;
            }
            npcs.push(link);
        }
        // `:50435-50439` — `num5 = NewNPC(..., whoAmI)` returns the first
        // free slot `>= whoAmI` (`:81776-81799`), which in the port's
        // compacting pool is the first pushed link (the pre-loop
        // `npcs.len()`), and `Main.npc[num6].ai[0] = num5` writes that
        // real child slot onto the head (not `head + 1`, which would be a
        // bystander whenever the head is not the pool's last entry).
        npcs[head].ai[0] = first_child_idx as f32;
    }
    // 2. The realLife pool (`NPC.cs:82358-82363`): a parked strike pays the
    // carrier and then mirrors the carrier's life/lifeMax onto ONLY the
    // segment that was actually struck (`this.life = realLife.life`). The
    // other links keep their own (spawn-time) values, as in the C#.
    // A05 c0317/c0318: the realLife carrier is resolved by a reverse pool
    // scan only for segments that actually carry parked damage — no
    // per-tick `HashMap` allocation.
    for i in 0..npcs.len() {
        if !is_destroyer_family(npcs[i].kind) {
            continue;
        }
        let dmg = npcs[i].pending_pool_damage;
        if dmg != 0 {
            npcs[i].pending_pool_damage = 0;
            let wid = npcs[i].worm_id;
            let carrier = npcs
                .iter()
                .enumerate()
                .rev()
                .find(|(_, n)| {
                    is_destroyer_family(n.kind)
                        && n.seg_index == 0
                        && n.worm_id != 0
                        && n.worm_id == wid
                })
                .map(|(idx, _)| idx);
            if let Some(c) = carrier {
                npcs[c].hp -= dmg;
                npcs[i].hp = npcs[c].hp;
                npcs[i].max_hp = npcs[c].max_hp;
            }
        }
    }
    // 3. The machine pass over the real pool (A05 c0317/c0318: in place).
    let family: Vec<usize> = npcs
        .iter()
        .enumerate()
        .filter(|(_, n)| is_destroyer_family(n.kind) && n.hp > 0)
        .map(|(i, _)| i)
        .collect();
    if family.is_empty() {
        return Vec::new();
    }
    // `NPC.IsMechQueenUp` (`NPC.cs:6899-6914`): the registered 127 is
    // alive. The port's registration is `Npc::mech_queen_latch` on the
    // `SkeletronPrime` (the sim's `mech_queen_anchor` read), so a latched
    // 127 with `hp > 0` is the Mech Queen up; `GetMechQueenCenter()`
    // (`:51560-51567`) rides the centre 14 px up and the Queen's velocity
    // feeds the head's ride (`:50826-50838`). The Queen is not a family
    // member, so its pose is snapshotted here alongside the pool pass.
    let mech_queen_pose = npcs
        .iter()
        .find(|n| n.kind == NpcKind::SkeletronPrime && n.hp > 0 && n.mech_queen_latch)
        .map(|q| {
            let (cx, cy) = mech_queen_center(q, 127, true);
            MechQueenPose { center_x: cx, center_y: cy, vx: q.vx, vy: q.vy }
        });
    // A05 c0317/c0318: run the machine IN PLACE over the real pool (the C#
    // `AI_037_Destroyer` mutates `Main.npc[]` directly). `ai[1]` is stamped
    // with the real parent pool slot for the duration of the pass (so the
    // Mech Queen chain walk can follow links), `ctx.pool_parent` tells the
    // machine this link's parent (distinguishing "no parent" from parent at
    // pool slot 0), and the original `ai[1]` values are restored afterwards.
    // No Npc clones, no HashMaps per tick.
    let mut saved_ai1: Vec<f32> = Vec::with_capacity(family.len());
    let mut parent_of: Vec<Option<usize>> = Vec::with_capacity(family.len());
    for &i in &family {
        saved_ai1.push(npcs[i].ai[1]);
        let parent = if npcs[i].seg_index == 0 {
            None
        } else {
            let wid = npcs[i].worm_id;
            let prev_seg = npcs[i].seg_index - 1;
            // The old `parent_slot` map inserted in pool order, so the LAST
            // matching family entry won; reverse scan keeps that tie-break.
            family
                .iter()
                .rev()
                .copied()
                .find(|&j| npcs[j].worm_id == wid && npcs[j].seg_index == prev_seg)
        };
        parent_of.push(parent);
    }
    for (k, &i) in family.iter().enumerate() {
        npcs[i].ai[1] = parent_of[k].map_or(0.0, |p| p as f32);
    }
    let mut out = Vec::with_capacity(family.len());
    let mut despawn_family = false;
    for (k, &i) in family.iter().enumerate() {
        // `NPC.cs:50561-50569` — the dawn loop sets `active = false` on
        // every aiStyle-37 NPC; `UpdateNPC` returns before the AI of the
        // slots that have not run yet (`NPC.cs:91541-91544`), so those
        // segments draw NO `Main.rand` (the body cadence) and emit no
        // laser/roar. Stop the pass once a member has flagged the
        // family despawn (the head sits in a lower slot than its links,
        // the same order as the pool).
        if despawn_family {
            break;
        }
        // `NPC.cs:93821`'s `oldVelocity = velocity` lives inside
        // `UpdateCollision`, which `noTileCollide` SKIPS (`:91724-91741`):
        // the family never refreshes `oldVelocity`, so the sign-flip
        // `netUpdate` gate below reads the stale/zero value and cannot arm.
        // (The driver must NOT stamp it here; the old comment cited the
        // wrong line.)
        let mut ctx = DestroyerCtx::head(i as i32);
        ctx.pool_parent = Some(parent_of[k]);
        ctx.npc_type = family_npc_type(npcs[i].kind);
        // `IsMechQueenUp` + the Queen's pose, resolved off the real pool
        // above (`:50348`, `:50601-50618`, `:50826-50838`).
        ctx.mech_queen_up = mech_queen_pose.is_some();
        ctx.mech_queen_pose = mech_queen_pose;
        // `NPC.difficulty` (`NPC.cs:18194` seeds it from `Main.Difficulty`)
        // and `Main.getGoodWorld` — both resolved above by the driver.
        ctx.difficulty = difficulty;
        ctx.get_good_world = get_good_world;
        // `Main.netMode` (`NPC.cs:50419`) — the body cadence/laser gate.
        ctx.net_mode = net_mode;
        // `NPC.justHit` (`NPC.cs:81274`, cleared at `:91624`) — the
        // one-tick strike flag, NOT the `hurt_cd` cooldown.
        ctx.just_hit = npcs[i].just_hit;
        // A02-0122 / `NPC.cs:91615-91618` — `soundDelay--` runs exactly once
        // per update BEFORE AI() in the per-slot preamble
        // (`Npc::update_preamble_with`, which already ran for this slot);
        // the old second decrement here halved the burrow-roar cooldown.
        ctx.sound_delay = npcs[i].sound_delay;
        let ev = destroyer_step(npcs, i, &mut ctx, world, players, rng, ticker, dust, dust_ctx);
        npcs[i].sound_delay = ctx.sound_delay;
        if ev.despawn_family {
            despawn_family = true;
        }
        // `noTileCollide` (`NPC.cs:10710-10711`): the direct integration
        // (`NPC.cs:91729-91741`, the `integrate_no_tile_collide` shape).
        // The follower branch zeroed the velocity, so its snap position
        // rides unchanged; the head integrates its steer.
        // A02-0098 / `NPC.cs:10710-10711`, `:91729-91741`: the noTileCollide
        // framework tail (dead-band + old latch + water-perishable strip).
        npcs[i].integrate_no_tile_collide(world);
        // `NPC.cs:81731-81741` — in For-the-Worthy every `NewNPC` call
        // draws `Main.rand.Next(3)` before allocating the slot. The head's
        // chain spawn is `count + 1` calls (`:50428-50442`) on the caller's
        // UpdateNPCs stream, at the C# position: after the head's fade dust
        // (`:50380-50400`) and before the links' cadence (`:50444`). The
        // head's remaining AI draws nothing else, so paying it right after
        // the head's tick is source-order exact.
        if head_idx == Some(i) && get_good_world {
            let links = destroyer_segments_count(get_good_world) as usize + 1;
            for _ in 0..links {
                let _ = rng.next_max(3);
            }
        }
        out.push((i, ev));
    }
    // Restore the port-semantic `ai[1]` for every family slot, including the
    // segments skipped after a despawn flag.
    for (k, &i) in family.iter().enumerate() {
        npcs[i].ai[1] = saved_ai1[k];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn air() -> World {
        let mut w = World::new("t".into(), 200, 120);
        w.day_time = false;
        w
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

    fn head(x: f32, y: f32) -> Npc {
        // The port's Destroyer row: 47×47 (the C#'s 38×38 at scale 1.25,
        // `(int)(38 * 1.25) = 47`), scale 1.25 in the port (`npc.rs:6989-6992`;
        // the size rides the box) — the spacing tests set scale explicitly
        // where the C# reads it.
        let mut n = Npc::new(NpcKind::TheDestroyer, x, y, 1, 0.0);
        n.alpha = 255; // the SetDefaults fade-in start (`NPC.cs:10718`)
        n.boss = true;
        n
    }

    /// `NPC.cs:51551-51558` — 80 segments, 100 on getGoodWorld.
    #[test]
    fn s1_d_3_s37_the_segment_count_matches_the_csharp() {
        assert_eq!(destroyer_segments_count(false), 80);
        assert_eq!(destroyer_segments_count(true), 100);
    }

    /// `NPC.cs:7086-7089` + `Utils.cs:315-348` — the laser damage remaps
    /// 22 → 18 across Classic → Expert and clamps past Expert.
    #[test]
    fn s1_d_3_s37_the_laser_damage_remaps_and_clamps() {
        assert_eq!(attack_damage_for_projectiles(1.0, 22.0, 18.0), 22);
        assert_eq!(attack_damage_for_projectiles(2.0, 22.0, 18.0), 18);
        assert_eq!(attack_damage_for_projectiles(3.0, 22.0, 18.0), 18);
        assert_eq!(attack_damage_for_projectiles(0.5, 22.0, 18.0), 22);
        assert_eq!(attack_damage_for_projectiles(1.5, 22.0, 18.0), 20);
    }

    /// `NPC.cs:50380-50399` — the head fades 42/tick from 255 with a
    /// 2-dust burst while visible, floored at 0; a body whose parent is
    /// still opaque (`alpha >= 128`) does not fade.
    #[test]
    fn s1_d_3_s37_the_fade_in_steps_42_and_gates_on_the_parent() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut pool = [head(500.0, 500.0)];
        let mut ctx = DestroyerCtx::head(0);
        let ev = destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(pool[0].alpha, 213, "255 - 42 (:50394)");
        assert_eq!(ev.fade_dust, 2);
        // The body behind an opaque parent keeps its alpha.
        let mut pool2 = [head(500.0, 500.0), head(500.0, 548.0)];
        pool2[1].ai[1] = 0.0; // parent slot 0, alpha 255
        let mut ctx2 = DestroyerCtx::head(1);
        ctx2.npc_type = 135;
        let ev2 = destroyer_step(&mut pool2, 1, &mut ctx2, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(pool2[1].alpha, 255, "the parent is not half-visible yet");
        assert_eq!(ev2.fade_dust, 0);
        // Once the parent drops below 128 the body fades too.
        pool2[0].alpha = 127;
        destroyer_step(&mut pool2, 1, &mut ctx2, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(pool2[1].alpha, 213);
    }

    /// W4-f4 — site 50389 (`NPC.cs:50387-50392`): the fade burst rolls the
    /// live pool on the caller's stream. A fading body (parent alpha 100 <
    /// 128) draws 2× new_dust internals (type 182, no per-type tweak) THEN
    /// the cadence Next(4)+Next(1400,26000) — the fade block (`:50380`)
    /// precedes the type-135 laser arm (`:50444`). The mirror replays
    /// exactly that; the dust records match the mirrored pool draw-for-
    /// draw, with the noGravity/noLight posts. The opaque-parent gate
    /// spawns NOTHING (the cadence draws alone). WRITTEN NOT RUN.
    #[test]
    fn w4_f4_the_destroyer_fade_dust_mirrors_site_50389() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut pool = [head(500.0, 500.0), head(500.0, 548.0)];
        pool[0].alpha = 100; // the parent is half-visible
        pool[1].ai[1] = 0.0; // parent slot 0
        let mut ctx = DestroyerCtx::head(1);
        ctx.npc_type = 135;
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let (bw, bh) = pool[1].size();
        let mut rng = UnifiedRandom::new(23);
        let mut witness = rng.clone();
        let mut mirror = DustPool::new();
        for _ in 0..2 {
            let idx = mirror.new_dust(
                &mut witness, &dctx, &w,
                glam::Vec2::new(pool[1].x, pool[1].y),
                bw as i32, bh as i32, 182, 0.0, 0.0, 100,
                Color::default(), 2.0,
            );
            let dd = mirror.slot_mut(idx);
            dd.no_gravity = true;
            dd.no_light = true;
        }
        let _ = witness.next_max(4);
        let _ = witness.next_range(1400, 26000);
        let mut dust = DustPool::new();
        let ev = destroyer_step(&mut pool, 1, &mut ctx, &w, &players, &mut rng, 0, &mut dust, &dctx);
        assert_eq!(rng, witness, "2 fade bursts then the cadence, in source order");
        assert_eq!(ev.fade_dust, 2);
        assert_eq!(pool[1].alpha, 213, "the fade still steps 42");
        assert_eq!(pool[0].alpha, 100, "the parent is untouched");
        let active: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(active.len(), 2, "the 2-dust burst");
        for (j, &i) in active.iter().enumerate() {
            let d = dust.slot(i);
            let m = mirror.slot(j);
            assert_eq!(d.dust_type, 182);
            assert!(d.no_gravity && d.no_light);
            assert_eq!(d.position, m.position);
            assert_eq!(d.velocity, m.velocity);
            assert_eq!(d.scale, m.scale);
            assert_eq!(d.alpha, 100);
            assert_eq!(d.color, Color::default());
        }
        // The opaque-parent gate: no fade, no dust — the cadence alone.
        let mut pool2 = [head(500.0, 500.0), head(500.0, 548.0)];
        pool2[1].ai[1] = 0.0; // parent slot 0, alpha 255
        let mut ctx2 = DestroyerCtx::head(1);
        ctx2.npc_type = 135;
        let mut rng2 = UnifiedRandom::new(23);
        let mut witness2 = rng2.clone();
        let _ = witness2.next_max(4);
        let _ = witness2.next_range(1400, 26000);
        let mut dust2 = DustPool::new();
        let ev2 = destroyer_step(&mut pool2, 1, &mut ctx2, &w, &players, &mut rng2, 0, &mut dust2, &dctx);
        assert_eq!(rng2, witness2, "the gated fade draws nothing");
        assert_eq!(ev2.fade_dust, 0);
        assert!((0..6000).all(|i| !dust2.slot(i).active), "no dust behind an opaque parent");
    }

    /// `NPC.cs:50446-50447` — the cadence draws `Next(4)` then
    /// `Next(1400, 26000)` EVERY tick, in that order; a non-firing tick
    /// consumes exactly those two draws (witness: the stream state equals
    /// a clone advanced by the same two calls).
    #[test]
    fn s1_d_3_s37_the_laser_cadence_draws_two_per_tick_in_order() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut pool = [head(500.0, 500.0)];
        pool[0].ai[1] = 0.0;
        let mut ctx = DestroyerCtx::head(0);
        ctx.npc_type = 135;
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let d1 = witness.next_max(4);
        let d2 = witness.next_range(1400, 26000);
        let ev = destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(rng, witness, "exactly Next(4) + Next(1400,26000), in order");
        assert_eq!(pool[0].local_ai[0], d1 as f32);
        assert!(ev.laser.is_none(), "the accumulator starts far below the threshold");
        let _ = d2;
    }

    /// `NPC.cs:50447-50466` — a firing tick consumes the two cadence draws
    /// plus FOUR `Next(-20, 21)` draws (aim X, aim Y, spread X, spread Y —
    /// `:50454`, `:50455`, `:50460`, `:50461`), and the shot is type 100 /
    /// damage 22 / timeLeft 300 at speed ~8 offset ×5 from the muzzle.
    #[test]
    fn s1_d_3_s37_the_firing_tick_draws_four_jitters_and_spawns_type_100() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let mut pool = [head(500.0, 500.0)];
        pool[0].local_ai[0] = 30000.0; // above any threshold draw
        let mut ctx = DestroyerCtx::head(0);
        ctx.npc_type = 135;
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let _ = witness.next_max(4);
        let _ = witness.next_range(1400, 26000);
        for _ in 0..4 {
            let _ = witness.next_range(-20, 21);
        }
        let ev = destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(rng, witness, "2 cadence + 4 jitter draws, in source order");
        let shot = ev.laser.expect("the sight line is clear");
        assert_eq!(shot.proj_type, 100);
        assert_eq!(shot.damage, 22);
        assert_eq!(shot.time_left, 300);
        assert_eq!(pool[0].local_ai[0], 0.0, "the accumulator resets (:50449)");
        assert!(pool[0].net_update);
        // Speed 8 ± the 1-px spread, direction +X toward the player.
        let speed = (shot.vx * shot.vx + shot.vy * shot.vy).sqrt();
        assert!((speed - 8.0).abs() < 1.5, "speed {speed}");
        assert!(shot.vx > 0.0);
    }

    /// `NPC.cs:50401-50417` — a body whose parent slot is dead dies
    /// (`life = 0` + the HitEffect/checkDead intent), and a body with
    /// `ai[1] <= 0` dies through the first branch (`:50404`).
    #[test]
    fn s1_d_3_s37_an_orphaned_link_dies() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut rng = UnifiedRandom::new(1);
        // The dead-parent branch (`:50408-50410`): `ai[1] = 1.0` (> 0, so
        // the `ai[1] <= 0f` arm is FALSE) and the parent at slot 1 is dead.
        let mut parent = head(500.0, 500.0);
        parent.hp = 0;
        let mut body = head(500.0, 548.0);
        body.hp = body.max_hp;
        body.ai[1] = 1.0;
        let mut pool = [head(0.0, 0.0), parent, body];
        let mut ctx = DestroyerCtx::head(2);
        ctx.npc_type = 135;
        let ev = destroyer_step(&mut pool, 2, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert!(ev.wants_death, "the dead parent at slot 1 kills the link (:50408)");
        assert_eq!(pool[2].hp, 0);
        // The no-parent branch (`:50404`): `ai[1] <= 0` short-circuits the
        // parent read even with a live parent at slot 0.
        let mut pool2 = [head(500.0, 500.0), head(500.0, 548.0)];
        pool2[1].hp = pool2[1].max_hp;
        pool2[1].ai[1] = 0.0;
        let mut ctx2 = DestroyerCtx::head(1);
        ctx2.npc_type = 135;
        let ev2 = destroyer_step(&mut pool2, 1, &mut ctx2, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert!(ev2.wants_death, "ai[1] <= 0 dies through :50404");
        assert_eq!(pool2[1].hp, 0);
    }

    /// `NPC.cs:50589-50629` — the follower snaps to exactly `(int)(44 *
    /// scale)` px from the parent's centre with zero velocity, and the
    /// rotation is `Atan2(dy, dx) + 1.57f`.
    #[test]
    fn s1_d_3_s37_the_follower_snaps_to_the_44_scale_spacing() {
        let w = air();
        let players = [cand(5000.0, 5000.0)];
        let mut rng = UnifiedRandom::new(3);
        // The link at slot 0, its parent (the head) at slot 1 — the C#'s
        // `ai[1] > 0` gate needs a non-zero parent slot.
        let mut pool = [head(1200.0, 1000.0), head(1000.0, 1000.0)];
        pool[0].ai[1] = 1.0;
        pool[0].scale = 1.25; // the SetDefaults row (`NPC.cs:10715`)
        pool[0].alpha = 0; // skip the fade noise
        let mut ctx = DestroyerCtx::head(0);
        ctx.npc_type = 135;
        destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        // num24 = (int)(44 * 1.25) = 55; the parent's integer centre is
        // (1023, 1023) (the port's 47-box integer halves), the link's
        // pre-move centre (1223.5, 1023.5) sits 55 px short of it along +X
        // after the snap.
        let (pw, ph) = pool[1].size();
        let pcx = pool[1].x + (pw as i32 / 2) as f32;
        let pcy = pool[1].y + (ph as i32 / 2) as f32;
        let (lw, lh) = pool[0].size();
        let lcx = pool[0].x + lw * 0.5;
        let lcy = pool[0].y + lh * 0.5;
        let dist = ((lcx - pcx) * (lcx - pcx) + (lcy - pcy) * (lcy - pcy)).sqrt();
        assert!((dist - 55.0).abs() < 0.01, "spacing {dist}");
        assert_eq!(pool[0].vx, 0.0);
        assert_eq!(pool[0].vy, 0.0);
        // The link is to the RIGHT of the parent. I4-4: the Destroyer's
        // 47-px box makes the integer parent half (23) differ from the
        // link's float half (23.5) by -0.5, so the exact angle is
        // atan2(-0.5, -55) + 1.57 (not the even-box π + 1.57).
        let expected = (pcy - lcy).atan2(pcx - lcx) + 1.57;
        assert!((pool[0].rotation - expected).abs() < 0.001);
    }

    /// `NPC.cs:50552-50571` — the daytime escape adds 1 to vy (2 below the
    /// surface, cap 32) and flags the family despawn below the rock layer.
    #[test]
    fn s1_d_3_s37_the_daytime_escape_sinks_and_despawns() {
        let mut w = air();
        w.day_time = true;
        w.world_surface = 30.0; // px 480
        w.rock_layer = 60.0; // px 960
        let players = [cand(1000.0, 100.0)];
        let mut rng = UnifiedRandom::new(5);
        // Above the surface: one sink tick.
        let mut pool = [head(500.0, 100.0)];
        let mut ctx = DestroyerCtx::head(0);
        let ev = destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert!(pool[0].vy >= 1.0);
        assert!(!ev.despawn_family);
        // Below the rock layer: the despawn flag.
        let mut pool2 = [head(500.0, 1000.0)];
        let mut ctx2 = DestroyerCtx::head(0);
        let ev2 = destroyer_step(&mut pool2, 0, &mut ctx2, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert!(ev2.despawn_family);
        assert!(pool2[0].vy >= 2.0, "the double sink below the surface");
    }

    /// `NPC.cs:50473-50513` — the tile probe counts solid tiles and
    /// liquid > 64, but not liquid <= 64; `localAI[1]` mirrors the result
    /// (`:50520`/`:50549`).
    #[test]
    fn s1_d_3_s37_the_tile_probe_reads_solids_and_deep_liquid() {
        let mut w = air();
        let players = [cand(5000.0, 5000.0)];
        let mut rng = UnifiedRandom::new(9);
        // A solid tile under the head's box (500..548 x, 500..548 y →
        // tiles 31..34): tile (32, 33) sits inside.
        let i = w.index(32, 33);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut pool = [head(500.0, 500.0)];
        let mut ctx = DestroyerCtx::head(0);
        destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(pool[0].local_ai[1], 0.0, "in tiles (:50549)");
        // Shallow liquid (64) does not count; deep (65) does.
        let mut w2 = air();
        let j = w2.index(32, 33);
        w2.tiles[j].liquid = 64;
        let mut pool2 = [head(500.0, 500.0)];
        let mut ctx2 = DestroyerCtx::head(0);
        destroyer_step(&mut pool2, 0, &mut ctx2, &w2, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(pool2[0].local_ai[1], 1.0, "liquid 64 is not > 64 (:50501)");
        w2.tiles[j].liquid = 65;
        let mut pool3 = [head(500.0, 500.0)];
        let mut ctx3 = DestroyerCtx::head(0);
        destroyer_step(&mut pool3, 0, &mut ctx3, &w2, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(pool3[0].local_ai[1], 0.0);
    }

    /// `NPC.cs:50826-50838` + `Utils.cs:1744-1753` — RotatedBy spins the point
    /// about the centre: +90° maps (0, 100) below the origin to (-100, 0).
    #[test]
    fn s1_d_3_s37_rotated_by_spins_about_the_centre() {
        let (x, y) = rotated_by(0.0, 100.0, std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        assert!((x + 100.0).abs() < 0.001, "x {x}");
        assert!(y.abs() < 0.001, "y {y}");
        // The Mech Queen centre offset (`NPC.cs:51562-51565`): type 127 with
        // `IsMechQueenUp` rides 14 px up; without the Queen it is base.Center.
        let q = head(100.0, 100.0);
        let (bx, by) = q.center();
        let (cx, cy) = mech_queen_center(&q, 127, true);
        assert_eq!((cx, cy), (bx, by - 14.0));
        assert_eq!(mech_queen_center(&q, 127, false), (bx, by), "no Queen gate");
        assert_eq!(mech_queen_center(&q, 134, true), (bx, by));
    }

    /// `NPC.cs:50421-50443` — the head's first tick (ai[0] == 0) stamps
    /// ai[3] = whoAmI and requests the 80-link chain; a later tick
    /// (ai[0] != 0) does not re-spawn.
    #[test]
    fn s1_d_3_s37_the_head_spawns_its_chain_once() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut rng = UnifiedRandom::new(11);
        let mut pool = [head(500.0, 500.0)];
        let mut ctx = DestroyerCtx::head(3);
        let ev = destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(ev.spawn_segments, Some(80));
        assert_eq!(pool[0].ai[3], 3.0);
        assert_eq!(ev.real_life, Some(3));
        pool[0].ai[0] = 4.0; // the first child's slot, as the caller writes
        let ev2 = destroyer_step(&mut pool, 0, &mut ctx, &w, &players, &mut rng, 0, &mut DustPool::new(), &crate::npc::permissive_dust_ctx(&w));
        assert_eq!(ev2.spawn_segments, None);
    }

    /// `NPC.cs:50435-50439` — `parent.ai[0] = num5` is the first child's
    /// real slot (the first free slot `>= whoAmI`, `:81776-81799`), not
    /// `head + 1`: with an unrelated NPC behind the head the pushed links
    /// start at pool index 2 and the head must point there, not at index
    /// 1 (the bystander).
    #[test]
    fn s1_d_3_s37_the_head_ai0_points_at_the_first_child_slot() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let h = head(500.0, 500.0);
        let bystander = Npc::new(NpcKind::Zombie, 100.0, 100.0, 1, 0.0);
        let mut npcs = vec![h, bystander];
        let mut rng = UnifiedRandom::new(5);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(npcs.len(), 83, "head + bystander + 80 bodies + tail");
        assert_eq!(npcs[0].ai[0], 2.0, "the first child's real slot (:50439)");
        assert_eq!(npcs[2].kind, NpcKind::TheDestroyerBody);
        assert_eq!(npcs[2].seg_index, 1);
    }

    // ---- S1-D-3-wire-destroyer: the wiring witnesses (WRITTEN NOT RUN,
    // code-only mode — no compiler invoked on this branch). ----

    /// `NPC.cs:90485-90504` — the probe gate draws Next(25) ONLY while
    /// `ai[2] == 0` (the `&&` short-circuit); a launched body never draws
    /// again. Witness: the stream state equals a clone advanced by exactly
    /// the gated rolls.
    #[test]
    fn s1_d_3_wire_the_probe_gate_draws_only_before_launch() {
        let mut body = head(500.0, 500.0);
        body.kind = NpcKind::TheDestroyerBody;
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        // Roll until the launch fires (the 1/25 gate); every roll is one
        // Next(25) on both streams.
        let mut anchor = None;
        for _ in 0..1000 {
            let d = witness.next_max(25);
            anchor = probe_launch_on_hit(&mut body, &mut rng, false, 0);
            assert_eq!(rng, witness, "one Next(25) per gated roll");
            if anchor.is_some() {
                assert_eq!(d, 0, "the launch fires on the 0 roll");
                break;
            }
        }
        let (ax, ay) = anchor.expect("a 0 rolls within 1000 tries");
        assert_eq!(body.ai[2], 1.0);
        assert!(body.net_update);
        // The bottom-centre anchor (`:90497`, the integer casts). I4-4:
        // the Destroyer body's 47-px box gives width/2 = 23 and height 47.
        assert_eq!(ax, (500.0 + 23.0) as i32 as f32);
        assert_eq!(ay, (500.0 + 47.0) as i32 as f32);
        // After the launch: NO draws (the ai[2] gate short-circuits).
        let before = rng.clone();
        assert!(probe_launch_on_hit(&mut body, &mut rng, false, 0).is_none());
        assert_eq!(rng, before, "the launched body never draws");
        // The head and the tail never roll (`:90487`'s type gate).
        let mut h = head(500.0, 500.0);
        let before = rng.clone();
        assert!(probe_launch_on_hit(&mut h, &mut rng, false, 0).is_none());
        assert_eq!(rng, before);
    }

    /// `NPC.cs:50419-50472` — `Main.netMode != 1` gates the head's chain
    /// spawn and the type-135 cadence/laser: a client (1) spawns no links,
    /// draws no cadence and fires no laser; the host (2) does both.
    #[test]
    fn s1_d_3_s37_the_family_spawn_and_body_laser_are_gated_on_net_mode_not_client() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        // Client chain-spawn gate: alpha 0 keeps the head fade (which is
        // OUTSIDE the netMode gate) from drawing.
        let mut h0 = head(500.0, 500.0);
        h0.alpha = 0;
        let mut npcs = vec![h0];
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let _ = destroyer_family_step_with_net_mode(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx, 1, 1.0,
        );
        assert_eq!(npcs.len(), 1, "netMode 1 never spawns the chain (:50419)");
        assert_eq!(rng, witness, "the client head leaves the stream untouched");
        // Client body cadence/laser gate (the chain already spawned).
        let mut h = head(500.0, 500.0);
        h.alpha = 0;
        h.worm_id = 7;
        h.ai[0] = 1.0;
        let mut b = Npc::new(NpcKind::TheDestroyerBody, 500.0, 548.0, 1, 0.0);
        b.hp = b.max_hp;
        b.alpha = 0;
        b.worm_id = 7;
        b.seg_index = 1;
        b.local_ai[0] = 30000.0; // above any threshold draw
        let mut rng = UnifiedRandom::new(9);
        let witness = rng.clone();
        let mut npcs = vec![h.clone(), b.clone()];
        let events = destroyer_family_step_with_net_mode(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx, 1, 1.0,
        );
        assert_eq!(rng, witness, "a client draws no body cadence (:50444-50471)");
        assert!(events.iter().all(|(_, ev)| ev.laser.is_none()), "a client never fires");
        // Host (netMode 2): the same body draws and fires.
        let mut npcs2 = vec![h, b];
        let mut rng2 = UnifiedRandom::new(9);
        let events2 = destroyer_family_step_with_net_mode(
            &mut npcs2, &w, &players, &mut rng2, &mut next_id, 0, &mut dust, &dctx, 2, 1.0,
        );
        assert!(events2.iter().any(|(_, ev)| ev.laser.is_some()), "the host fires (:50462)");
        assert_ne!(rng2, witness);
    }

    /// `NPC.cs:50423-50439` — the driver stamps a positive `ai[3]`
    /// (`whoAmI >= 1`, `CannotSpawnInSlot0`) even with the head at pool
    /// index 0, and chains `ai[0]` parent→child (tail stays 0).
    #[test]
    fn s1_d_3_s37_the_driver_stamps_a_positive_carrier_id_and_chain_ai0() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut npcs = vec![head(500.0, 500.0)];
        let mut rng = UnifiedRandom::new(5);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let events = destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(npcs[0].ai[3], 1.0, "head at pool 0 stamps a positive carrier id");
        assert_eq!(npcs[1].ai[3], 1.0, "links carry the head's id");
        assert_eq!(events[0].1.real_life, Some(1), "ai[3] > 0 mirrors into realLife");
        assert_eq!(npcs[0].ai[0], 1.0, "head -> first child (:50439)");
        assert_eq!(npcs[1].ai[0], 2.0, "body 1 -> body 2");
        assert_eq!(npcs[80].ai[0], 81.0, "last body -> tail");
        assert_eq!(npcs[81].ai[0], 0.0, "the tail is never a parent");
    }

    /// `NPC.cs:81731-81741` + `:50428-50442` — in For-the-Worthy every
    /// `NewNPC` call draws `Main.rand.Next(3)`: 101 calls for the
    /// 100-segment chain, after the head's fade dust and before the links'
    /// cadence.
    #[test]
    fn s1_d_3_s37_the_ftw_chain_spawn_pays_the_new_npc_next3_draws() {
        let mut w = air();
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let players = [cand(1000.0, 1000.0)];
        let mut h = head(500.0, 500.0);
        h.alpha = 0; // isolate the spawn draws from the head fade dust
        h.hp = h.max_hp;
        let mut npcs = vec![h];
        let mut rng = UnifiedRandom::new(5);
        let mut witness = rng.clone();
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let _ = destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(npcs.len(), 102, "head + 100 bodies + tail");
        // Replay: 101× Next(3) (the head's NewNPC loop), the first body's
        // fade burst (its parent, the head, has alpha 0), then the 100
        // bodies' cadence (`:50446-50447`).
        for _ in 0..=100 {
            let _ = witness.next_max(3);
        }
        let mut mirror = DustPool::new();
        let (bw, bh) = npcs[1].size();
        for _ in 0..2 {
            let _ = mirror.new_dust(
                &mut witness, &dctx, &w,
                glam::Vec2::new(499.5, 500.0),
                bw as i32, bh as i32, 182, 0.0, 0.0, 100,
                Color::default(), 2.0,
            );
        }
        for _ in 0..100 {
            let _ = witness.next_max(4);
            let _ = witness.next_range(1400, 26000);
        }
        assert_eq!(rng, witness, "101 Next(3) (NewNPC) then the 100 body cadences");
    }

    /// `NPC.cs:51193-51225` — the probe's cadence: localAI[0]++ per tick,
    /// justHit resets, the fire at >= 120 needs the sight line; the shot
    /// is type 84 / damage 25 at the SNAPPED centre with the snapped aim
    /// velocity. The machine draws NOTHING (witness: no rng parameter).
    #[test]
    fn s1_d_3_wire_the_probe_fires_at_120_ticks_on_the_snapped_aim() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let mut n = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        n.hp = n.max_hp;
        // 119 quiet ticks (the counter climbs; the probe drifts toward the
        // player — the sight line stays clear, no fire before 120).
        for _ in 0..119 {
            assert!(probe_step(&mut n, &w, &players, false, 0).is_none());
        }
        assert_eq!(n.local_ai[0], 119.0);
        // The 120th tick fires at the CURRENT snapped centre/aim.
        let (cx, cy) = (n.x + 15.0, n.y + 15.0);
        let sx = (cx / 8.0).trunc() * 8.0;
        let sy = (cy / 8.0).trunc() * 8.0;
        let shot = probe_step(&mut n, &w, &players, false, 0)
            .expect("the 120th tick fires");
        assert_eq!(n.local_ai[0], 0.0, "the fire resets the counter");
        assert_eq!(shot.proj_type, 84);
        assert_eq!(shot.damage, 25);
        assert_eq!((shot.x, shot.y), (sx, sy), "the snapped centre");
        // The aim: the player centre (1010, 521) snaps to (1008, 520);
        // the difference normalised to speed 6 (the num=6 row).
        let sp = (shot.vx * shot.vx + shot.vy * shot.vy).sqrt();
        assert!((sp - 6.0).abs() < 0.01, "the num=6 aim ({sp})");
        assert!(shot.vx > 0.0);
        // justHit resets the counter mid-climb (`:51200-51203`).
        n.local_ai[0] = 50.0;
        probe_step(&mut n, &w, &players, true, 0);
        assert_eq!(n.local_ai[0], 0.0);
    }

    /// `NPC.cs:51209-51211` — `Main.netMode != 1` gates the fire and the
    /// reset inside it: a client (1) keeps `localAI[0]` climbing past 120
    /// and emits no shot, while the increment, the `justHit` reset and the
    /// sprite-aim rotation stay unconditional; the host (2) fires.
    #[test]
    fn s1_d_3_wire_the_probe_fire_is_gated_on_net_mode_not_client() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let mut n = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        n.hp = n.max_hp;
        n.local_ai[0] = 119.0;
        // The client tick: the counter reaches 120, no reset, no shot.
        let out = probe_step_with_net_mode(&mut n, &w, &players, false, 0, 1.0, 1);
        assert!(out.is_none(), "netMode 1 never fires (:51209)");
        assert_eq!(n.local_ai[0], 120.0, "the counter keeps climbing on a client");
        assert_eq!(n.sprite_dir, 1, "the aim rotation runs outside the gate");
        assert!(n.rotation > 0.0, "the rightward aim sets atan2 (:51237)");
        // The host tick (netMode 2 != 1): the same counter fires and resets.
        let shot = probe_step_with_net_mode(&mut n, &w, &players, false, 0, 1.0, 2)
            .expect("the host fires (:51209)");
        assert_eq!(n.local_ai[0], 0.0, "the fire resets the counter (:51211)");
        assert_eq!(shot.proj_type, 84);
        // justHit still resets on a client (`:51200-51203` before the gate).
        let mut m = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        m.hp = m.max_hp;
        m.local_ai[0] = 50.0;
        probe_step_with_net_mode(&mut m, &w, &players, true, 0, 1.0, 1);
        assert_eq!(m.local_ai[0], 0.0, "justHit resets outside the netMode gate");
    }

    /// `NPC.cs:51417-51434` — the far-chase boost: past 600 px the aligned
    /// velocity grows 1.05 below 12; the misaligned decays 0.9. (The
    /// wobble's ±0.023 and the approach's ±0.05 run FIRST — the witness
    /// arithmetic carries them.)
    #[test]
    fn s1_d_3_wire_the_probe_boosts_when_far_and_aligned() {
        let w = air();
        // The player 1000 px right: the snapped distance > 600.
        let players = [cand(1500.0, 500.0)];
        let mut n = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        n.hp = n.max_hp;
        n.vx = 5.0; // aligned (+X toward the aim), below 12
        probe_step(&mut n, &w, &players, false, 0);
        // ai[0] 0→1: the wobble's vx −0.023 (ai[0] ≤ 100), then the
        // approach +0.05 (5.027 < num4 ≈ 6), then ×1.05.
        assert!((n.vx - (5.0 - 0.023 + 0.05) * 1.05).abs() < 0.001, "vx {}", n.vx);
        // Misaligned: the approach +0.05 first (−5 → −4.973), then ×0.9.
        let mut m = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        m.hp = m.max_hp;
        m.vx = -5.0;
        probe_step(&mut m, &w, &players, false, 0);
        assert!((m.vx - (-5.0 - 0.023 + 0.05) * 0.9).abs() < 0.001, "vx {}", m.vx);
    }

    /// The driver: the chain spawn (82 slots, the body/tail kinds), the
    /// realLife mirror, the once-only gate, and the RNG order — the spawn
    /// draws nothing, the bodies draw 2/tick each in pool order.
    #[test]
    fn s1_d_3_wire_the_driver_spawns_the_chain_and_mirrors_the_pool() {
        let w = air();
        let players = [cand(1000.0, 1000.0)];
        let mut h = head(500.0, 500.0);
        h.slot = 0;
        let mut npcs = vec![h];
        let mut rng = UnifiedRandom::new(5);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        // Tick 1: the spawn draws NOTHING (the C# NewNPC has no rand).
        let events = destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0,
            &mut dust, &dctx,
        );
        assert_eq!(npcs.len(), 82, "head + 80 bodies + tail");
        assert_eq!(npcs[81].kind, NpcKind::TheDestroyerTail);
        // W4-f4: the fade-in dust (site 50389) rolls the live pool. Every
        // segment that fades reports fade_dust == 2 and spawns exactly 2
        // type-182 dusts (noGravity/noLight, scale 2). The head always
        // fades; a link fades only while its parent is half-visible. The
        // total active dust is 2× the fading-segment count.
        let fading: usize = events.iter().filter(|(_, ev)| ev.fade_dust == 2).count();
        assert!(fading >= 1, "the head always fades");
        let active: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(active.len(), fading * 2, "2 dusts per fading segment");
        for &i in &active {
            assert_eq!(dust.slot(i).dust_type, 182);
            assert!(dust.slot(i).no_gravity && dust.slot(i).no_light);
            // new_dust rolls scale = (1 + Next(-20,21)*0.01) * 2.0 —
            // the 2f argument times the jitter band [0.8, 1.2].
            let s = dust.slot(i).scale;
            assert!((1.6..=2.4).contains(&s), "the 2f scale band ({s})");
            assert_eq!(dust.slot(i).alpha, 100, "the 100 alpha argument");
            assert_eq!(dust.slot(i).color, Color::default(), "default(Color)");
        }
        // The 80 bodies each drew Next(4)+Next(1400,26000) (the cadence);
        // the fade adds pool-internal draws. The stream advanced past the
        // cadence-only baseline (the dust rolls are real).
        let mut cadence_only = UnifiedRandom::new(5);
        for _ in 0..80 {
            let _ = cadence_only.next_max(4);
            let _ = cadence_only.next_range(1400, 26000);
        }
        assert_ne!(rng, cadence_only, "the fade dust advanced the stream beyond the cadence");
        assert_eq!(events.len(), 82);
        // The pool mirror: a strike on a body lands on the head's pool.
        npcs[40].pending_pool_damage = 100;
        let hp_before = npcs[0].hp;
        destroyer_family_step(&mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx);
        assert_eq!(npcs[0].hp, hp_before - 100);
        assert_eq!(npcs[40].hp, npcs[0].hp, "the mirror (:82362-82363)");
        // The once-only gate: no re-spawn on the later ticks.
        assert_eq!(npcs.len(), 82);
    }

    /// `NPC.cs:51551-51558` — `Main.getGoodWorld` gives 100 links (not 80):
    /// the driver reads the port's For-the-Worthy seed off the world, so a
    /// For-the-Worthy world spawns 102 family slots (head + 100 + tail).
    #[test]
    fn s1_d_3_s37_the_driver_reads_for_the_worthy() {
        let mut w = air();
        w.seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let players = [cand(1000.0, 1000.0)];
        let h = head(500.0, 500.0);
        let mut npcs = vec![h];
        let mut rng = UnifiedRandom::new(5);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(npcs.len(), 102, "head + 100 bodies + tail (:51553-51556)");
        assert_eq!(npcs[101].kind, NpcKind::TheDestroyerTail);
    }

    /// `NPC.cs:50462` + `:18194` — the driver threads the session difficulty
    /// into the body ctx, so the laser reads `GetAttackDamage_ForProjectiles`
    /// (22 Classic, 18 Expert) instead of the pinned classic row.
    #[test]
    fn s1_d_3_s37_the_driver_threads_the_session_difficulty() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        // The chain already spawned (ai[0] != 0) and the body is linked to
        // the head (same worm_id, seg 1 -> parent seg 0): no 81-link spawn
        // and no orphan branch, so only the difficulty remap is exercised.
        let mut h = head(500.0, 500.0);
        h.ai[0] = 1.0;
        h.worm_id = 7;
        h.seg_index = 0;
        let mut body = Npc::new(NpcKind::TheDestroyerBody, 500.0, 548.0, 1, 0.0);
        body.hp = body.max_hp;
        body.worm_id = 7;
        body.seg_index = 1;
        body.local_ai[0] = 30000.0; // above any cadence threshold
        let mut npcs = vec![h, body];
        let mut rng = UnifiedRandom::new(42);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let events = destroyer_family_step_with_difficulty(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx, 2.0,
        );
        assert_eq!(npcs.len(), 2, "no chain spawn (ai[0] != 0)");
        assert!(
            events.iter().all(|(_, e)| e.spawn_segments.is_none()),
            "no spawn_segments event"
        );
        let ev = events
            .iter()
            .find(|(i, _)| *i == 1)
            .map(|(_, ev)| *ev)
            .expect("the struck body runs");
        assert_eq!(ev.laser.expect("the sight line is clear").damage, 18);
        assert!(!ev.wants_death, "the linked body is not an orphan");
        assert_eq!(npcs[1].hp, npcs[1].max_hp, "the linked body stays alive");
        assert!(npcs[0].hp > 0, "the head stays alive");
    }

    /// `NPC.cs:50561-50569` + `:91541-91544` — the dawn loop sets
    /// `active = false` on every aiStyle-37 NPC, so slots later than the
    /// triggering member return before their AI: no `Main.rand` cadence
    /// draws, no laser/roar and no integration.
    #[test]
    fn s1_d_3_s37_the_dawn_despawn_stops_the_family_pass_and_its_draws() {
        let mut w = air();
        w.day_time = true;
        w.world_surface = 30.0; // px 480
        w.rock_layer = 60.0; // px 960
        let players = [cand(1000.0, 100.0)];
        let mut h = head(500.0, 1000.0);
        h.alpha = 0;
        h.hp = h.max_hp;
        h.ai[0] = 1.0; // the chain already spawned
        h.worm_id = 7;
        h.seg_index = 0;
        let mut b1 = Npc::new(NpcKind::TheDestroyerBody, 500.0, 1048.0, 1, 0.0);
        b1.hp = b1.max_hp;
        b1.alpha = 0;
        b1.worm_id = 7;
        b1.seg_index = 1;
        let mut b2 = Npc::new(NpcKind::TheDestroyerBody, 500.0, 1096.0, 1, 0.0);
        b2.hp = b2.max_hp;
        b2.alpha = 0;
        b2.worm_id = 7;
        b2.seg_index = 2;
        let mut npcs = vec![h, b1, b2];
        let mut rng = UnifiedRandom::new(5);
        let witness = rng.clone();
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let events = destroyer_family_step_with_difficulty(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx, 1.0,
        );
        assert_eq!(events.len(), 1, "the links after the head never run");
        assert_eq!(events[0].0, 0);
        assert!(events[0].1.despawn_family);
        assert_eq!(rng, witness, "the skipped links draw no Main.rand cadence");
        assert_eq!(npcs[1].y, 1048.0, "the skipped link is not integrated");
        assert_eq!(npcs[2].y, 1096.0, "the skipped link is not integrated");
    }

    /// `NPC.cs:50348-50371` + `:50826-50838` — with a latched Mech Queen
    /// in the pool the family driver turns `IsMechQueenUp` on: the head
    /// rides `GetMechQueenCenter()` + (0, 100) spun by `queen.vx * 0.025`,
    /// takes the Queen's velocity and `rotation = num30 * 0.75 + π`.
    #[test]
    fn s1_d_3_s37_the_mech_queen_drives_the_head_ride() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let (qw, qh) = NpcKind::SkeletronPrime.size();
        let (hw, hh) = NpcKind::TheDestroyer.size();
        // vx == 0: num30 = 0, so the ride is the plain offset.
        let mut queen = Npc::new(NpcKind::SkeletronPrime, 1000.0, 800.0, 1, 0.0);
        queen.hp = queen.max_hp;
        queen.mech_queen_latch = true;
        let mut h = head(500.0, 500.0);
        h.alpha = 0;
        h.hp = h.max_hp;
        h.ai[0] = 1.0;
        let mut npcs = vec![queen, h];
        let mut rng = UnifiedRandom::new(7);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let events = destroyer_family_step_with_difficulty(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx, 1.0,
        );
        assert_eq!(events.len(), 1);
        let qcx = 1000.0 + qw * 0.5;
        let qcy = 800.0 + qh * 0.5 - 14.0; // GetMechQueenCenter
        assert!((npcs[1].x - (qcx - hw * 0.5)).abs() < 1e-3, "x {}", npcs[1].x);
        assert!(
            (npcs[1].y - (qcy + 100.0 - hh * 0.5)).abs() < 1e-3,
            "y {}",
            npcs[1].y
        );
        assert_eq!(npcs[1].vx, 0.0);
        assert_eq!(npcs[1].vy, 0.0);
        assert!((npcs[1].rotation - std::f32::consts::PI).abs() < 1e-5);
        // Moving Queen: the spin and the velocity ride (`:50827-50836`).
        let mut queen2 = Npc::new(NpcKind::SkeletronPrime, 1000.0, 800.0, 1, 0.0);
        queen2.hp = queen2.max_hp;
        queen2.mech_queen_latch = true;
        queen2.vx = 4.0;
        queen2.vy = -2.0;
        let mut h2 = head(500.0, 500.0);
        h2.alpha = 0;
        h2.hp = h2.max_hp;
        h2.ai[0] = 1.0;
        let mut npcs2 = vec![queen2, h2];
        destroyer_family_step_with_difficulty(
            &mut npcs2, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx, 1.0,
        );
        let num30 = 4.0f32 * 0.025;
        let (rx, ry) = rotated_by(qcx, qcy + 100.0, num30 as f64, qcx, qcy);
        assert!((npcs2[1].x - (rx - hw * 0.5 + 4.0)).abs() < 1e-3, "x {}", npcs2[1].x);
        assert!((npcs2[1].y - (ry - hh * 0.5 - 2.0)).abs() < 1e-3, "y {}", npcs2[1].y);
        assert!(
            (npcs2[1].rotation - (num30 * 0.75 + std::f32::consts::PI)).abs() < 1e-4
        );
    }

    /// `NPC.cs:50601-50618` — the Queen's chain compression: with
    /// `num == 1` the 55-px spacing (`44 * 1.25`) collapses to
    /// `55 / 10 * 1 = 5`; without the Queen `num == 0` keeps the 55-px gap.
    #[test]
    fn s1_d_3_s37_the_mech_queen_compresses_the_chain_spacing() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let build = |latch: bool| {
            let mut queen = Npc::new(NpcKind::SkeletronPrime, 1000.0, 800.0, 1, 0.0);
            queen.hp = queen.max_hp;
            queen.mech_queen_latch = latch;
            let mut h = head(500.0, 500.0);
            h.alpha = 0;
            h.hp = h.max_hp;
            h.ai[0] = 1.0;
            h.worm_id = 11;
            h.seg_index = 0;
            let mut b = Npc::new(NpcKind::TheDestroyerBody, 700.0, 500.0, 1, 0.0);
            b.hp = b.max_hp;
            b.alpha = 0;
            b.worm_id = 11;
            b.seg_index = 1;
            vec![queen, h, b]
        };
        let mut next_id = 1u32;
        let dctx = crate::npc::permissive_dust_ctx(&w);
        // Queen latched: the body snaps to 5 px from the aim point
        // (parent's integer-half centre + 55 px down, `:50601-50626`).
        let mut npcs = build(true);
        let mut rng = UnifiedRandom::new(9);
        destroyer_family_step_with_difficulty(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0,
            &mut DustPool::new(), &dctx, 1.0,
        );
        let head = &npcs[1];
        let body = &npcs[2];
        let aim = (head.x + 23.0, head.y + 23.0 + 55.0);
        let dq = ((body.x + 23.5 - aim.0).powi(2) + (body.y + 23.5 - aim.1).powi(2)).sqrt();
        assert!((dq - 5.0).abs() < 0.05, "the queen gap {dq}");
        // No Queen: num == 0 keeps the 55-px spacing to the parent centre.
        let mut npcs_nq = build(false);
        let mut rng2 = UnifiedRandom::new(9);
        destroyer_family_step_with_difficulty(
            &mut npcs_nq, &w, &players, &mut rng2, &mut next_id, 0,
            &mut DustPool::new(), &dctx, 1.0,
        );
        let head2 = &npcs_nq[1];
        let body2 = &npcs_nq[2];
        let aim2 = (head2.x + 23.0, head2.y + 23.0);
        let dn = ((body2.x + 23.5 - aim2.0).powi(2) + (body2.y + 23.5 - aim2.1).powi(2)).sqrt();
        assert!((dn - 55.0).abs() < 0.05, "the plain gap {dn}");
    }

    /// `NPC.cs:51196-51199`, `:51204-51208`, `:51217-51222`, `:51419-51424`
    /// and `:51436-51445` — the Probe's Mech Queen branches under
    /// `ProbeEnv`: the +2 `ai[3]` cadence bonus, the 360-tick threshold,
    /// the lead-homing speed-8 shot, the 5-cap far-chase and the 120-px
    /// leash.
    #[test]
    fn s1_d_3_s37_the_probe_env_reads_the_mech_queen_branches() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let env = ProbeEnv {
            mech_queen_up: true,
            difficulty: 1.0,
            // `NPC.cs:51089-51118` — a live type-134 head at (489, 515)
            // with rotation 0: the `26 * ai[3]` orbit (ai[3] = 1) lands the
            // mounted probe's centre on (515, 515) (its old spot) and the
            // queen's velocity (0, 0) holds it there.
            mount_head: Some(ProbeHead {
                rescanned: false,
                index: 1,
                pose: Some((489.0, 515.0, 0.0)),
            }),
            mech_queen_velocity: (0.0, 0.0),
            ..ProbeEnv::default()
        };
        // `ai[3] = 1` adds +2: 356 + 1 + 2 = 359 < 360 does not fire.
        let mut n = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[2] = 1.0; // the live 134 head's slot (ProbeHead.index)
        n.ai[3] = 1.0;
        n.local_ai[0] = 356.0;
        assert!(probe_step_with_env(&mut n, &w, &players, &env).is_none());
        assert_eq!(n.local_ai[0], 359.0);
        // 357 + 1 + 2 = 360 fires the lead-homing shot.
        let mut n2 = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        n2.hp = n2.max_hp;
        n2.ai[2] = 1.0;
        n2.ai[3] = 1.0;
        n2.local_ai[0] = 357.0;
        let env_home = ProbeEnv {
            target_velocity: (1.5, -0.5),
            ..env
        };
        let shot = probe_step_with_env(&mut n2, &w, &players, &env_home)
            .expect("the 360th tick fires");
        assert_eq!(n2.local_ai[0], 0.0);
        assert_eq!(shot.proj_type, 84);
        assert_eq!(shot.damage, 25);
        // Queen up but no live 134 head (ai[2] = 0): C# clears ai[3]
        // before the cadence, so no +2: 356 -> 357 -> 358, no shot.
        let env_nohead =
            ProbeEnv { mech_queen_up: true, difficulty: 1.0, ..ProbeEnv::default() };
        let mut nh = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        nh.hp = nh.max_hp;
        nh.ai[3] = 1.0;
        nh.local_ai[0] = 356.0;
        assert!(probe_step_with_env(&mut nh, &w, &players, &env_nohead).is_none());
        assert_eq!(nh.ai[3], 0.0, "no live head clears ai[3] (:51103-51110)");
        assert_eq!(nh.local_ai[0], 357.0, "cleared ai[3] gets no +2");
        assert!(probe_step_with_env(&mut nh, &w, &players, &env_nohead).is_none());
        assert_eq!(nh.local_ai[0], 358.0, "1/tick after the clear, no shot");
        // targetData.Center (1010, 521) - probe Center (515, 515) - v * 20.
        let dx = 1010.0f32 - 515.0 - 1.5 * 20.0;
        let dy = 521.0f32 - 515.0 - (-0.5) * 20.0;
        let len = (dx * dx + dy * dy).sqrt();
        assert!((shot.vx - dx / len * 8.0).abs() < 1e-3, "{}", shot.vx);
        assert!((shot.vy - dy / len * 8.0).abs() < 1e-3, "{}", shot.vy);
        // The 120-px leash: `ai[2] == 0` keeps the probe 120 px from the
        // target centre; without the Queen it drifts onto the player.
        let mut near = Npc::new(NpcKind::Probe, 990.0, 505.0, 1, 0.0);
        near.hp = near.max_hp;
        probe_step_with_env(&mut near, &w, &players, &env);
        let dq = ((near.x + 15.0 - 1010.0).powi(2) + (near.y + 15.0 - 521.0).powi(2)).sqrt();
        assert!((dq - 120.0).abs() < 0.5, "the queen leash {dq}");
        let mut plain = Npc::new(NpcKind::Probe, 990.0, 505.0, 1, 0.0);
        plain.hp = plain.max_hp;
        probe_step_with_env(&mut plain, &w, &players, &ProbeEnv::default());
        let dp =
            ((plain.x + 15.0 - 1010.0).powi(2) + (plain.y + 15.0 - 521.0).powi(2)).sqrt();
        assert!(dp < 30.0, "no queen: the probe sits on the player ({dp})");
        // The far-chase cap is 5 under the Queen, 12 without.
        let far = [cand(1500.0, 500.0)];
        let mut q = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        q.hp = q.max_hp;
        q.vx = 6.0;
        probe_step_with_env(&mut q, &w, &far, &env);
        assert!((q.vx - (6.0 - 0.023 + 0.05)).abs() < 1e-3, "queen cap {}", q.vx);
        let mut c = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        c.hp = c.max_hp;
        c.vx = 6.0;
        probe_step_with_env(&mut c, &w, &far, &ProbeEnv::default());
        assert!(
            (c.vx - (6.0 - 0.023 + 0.05) * 1.05).abs() < 1e-3,
            "classic cap {}",
            c.vx
        );
    }

    /// `NPC.cs:51012-51015` — type 139 in `Main.zenithWorld` aims at speed 3
    /// instead of the default 6 (`SeedFlags::ZENITH`).
    #[test]
    fn s1_d_3_s37_the_probe_zenith_speed_is_3() {
        let w = air();
        let mut wz = air();
        wz.seeds |= tr_core::seeds::SeedFlags::ZENITH;
        let players = [cand(1000.0, 500.0)];
        let fire = |world: &World| -> f32 {
            let mut n = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
            n.hp = n.max_hp;
            n.local_ai[0] = 119.0;
            let shot = probe_step(&mut n, world, &players, false, 0)
                .expect("the 120th tick fires");
            (shot.vx * shot.vx + shot.vy * shot.vy).sqrt()
        };
        let plain = fire(&w);
        let zenith = fire(&wz);
        assert!((plain - 6.0).abs() < 0.01, "the default num=6 aim ({plain})");
        assert!((zenith - 3.0).abs() < 0.01, "the zenith num=3 aim ({zenith})");
    }

    /// `NPC.cs:51087-51140` — type 139 with `ai[3] != 0` takes the
    /// mount/clear arm INSTEAD of the approach: with the Mech Queen up and
    /// a live type-134 Destroyer head the probe rides the head at
    /// `(26 * ai[3], 0)` rotated by the head's rotation, copies the Queen's
    /// velocity and is invulnerable (approach skipped, `ai[3]` kept); with
    /// no Queen / no live head it clears `ai[3]` (flagging `netUpdate` when
    /// `ai[3] > 0`), clears the shield and skips the approach.
    #[test]
    fn s1_d_3_s37_the_probe_ai3_mounts_or_clears() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        // Queen down: ai[3] clears, no +2, no approach (+0.05) this tick.
        let mut down = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        down.hp = down.max_hp;
        down.ai[3] = 1.0;
        down.net_update = false;
        let shot = probe_step_with_env(&mut down, &w, &players, &ProbeEnv::default());
        assert!(shot.is_none());
        assert_eq!(down.ai[3], 0.0, "queen down clears ai[3]");
        assert!(down.net_update, "ai[3] > 0 flags netUpdate");
        assert!(!down.dont_take_damage);
        // Wobble only (-0.023), no approach step (+0.05 would give +0.027).
        assert!((down.vx - (-0.023)).abs() < 1e-4, "approach skipped {}", down.vx);
        assert_eq!(down.local_ai[0], 1.0, "cleared ai[3] gets no +2");
        // Negative ai[3] clears without netUpdate. Pre-align target/oldTarget
        // so `target_closest`'s target-change check (`NPC.cs:78732-78735`) does
        // not flag netUpdate itself (the fresh NPC's sentinel 255 -> 0).
        let mut neg = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        neg.hp = neg.max_hp;
        neg.ai[3] = -1.0;
        neg.target = 0;
        neg.old_target = 0;
        neg.net_update = false;
        probe_step_with_env(&mut neg, &w, &players, &ProbeEnv::default());
        assert_eq!(neg.ai[3], 0.0);
        assert!(!neg.net_update, "ai[3] < 0 does not flag netUpdate");
        // Queen up + live head: mounted at head.Center + rotated (26*ai[3], 0).
        let env = ProbeEnv {
            mech_queen_up: true,
            mech_queen_velocity: (2.0, -1.0),
            mount_head: Some(ProbeHead {
                rescanned: false,
                index: 3,
                pose: Some((489.0, 515.0, 0.0)),
            }),
            ..ProbeEnv::default()
        };
        let mut up = Npc::new(NpcKind::Probe, 100.0, 100.0, 1, 0.0);
        up.hp = up.max_hp;
        up.ai[2] = 3.0;
        up.ai[3] = 1.0;
        probe_step_with_env(&mut up, &w, &players, &env);
        assert_eq!(up.ai[3], 1.0, "mounted probe keeps ai[3]");
        assert!(up.dont_take_damage, "mounted probe is invulnerable");
        // Centre (515, 515); far-chase (`flag3`, precomputed from the old
        // centre > 600 px, aligned `num4 > 0`) boosts the copied 2.0 to 2.1,
        // and the framework integrates the Queen's velocity this tick.
        assert!((up.x - 502.1).abs() < 1e-3, "the orbit x ({})", up.x);
        assert!((up.y - 499.0).abs() < 1e-3, "the orbit y ({})", up.y);
        assert!((up.vx - 2.1).abs() < 1e-3, "queen vx ({})", up.vx);
        assert!((up.vy + 1.0).abs() < 1e-3, "queen vy ({})", up.vy);
        assert_eq!(up.local_ai[0], 3.0, "+1 +2 while still mounted");
        // Out-of-range ai[2]: the rescan writes ai[2] and flags netUpdate;
        // no live head at the result takes the clear arm.
        let env_scan = ProbeEnv {
            mount_head: Some(ProbeHead { rescanned: true, index: 7, pose: None }),
            ..env
        };
        let mut scan = Npc::new(NpcKind::Probe, 100.0, 100.0, 1, 0.0);
        scan.hp = scan.max_hp;
        scan.ai[2] = -1.0;
        scan.ai[3] = 1.0;
        scan.net_update = false;
        probe_step_with_env(&mut scan, &w, &players, &env_scan);
        assert_eq!(scan.ai[2], 7.0, "ai[2] = FindFirstNPC(134) result");
        assert!(scan.net_update);
        assert_eq!(scan.ai[3], 0.0, "no live head -> clear arm");
        assert!(!scan.dont_take_damage);
    }

    /// `NPC.cs:90490-90493` — under the Mech Queen the body-hit probe gate
    /// rolls `Next(50)` (50/50) instead of `Next(25)`.
    #[test]
    fn s1_d_3_s37_the_probe_gate_rolls_50_under_the_mech_queen() {
        let mut body = head(500.0, 500.0);
        body.kind = NpcKind::TheDestroyerBody;
        let mut rng = UnifiedRandom::new(7);
        let mut witness = rng.clone();
        let mut anchor = None;
        for _ in 0..1000 {
            let d = witness.next_max(50);
            anchor = probe_launch_on_hit(&mut body, &mut rng, true, 0);
            assert_eq!(rng, witness, "one Next(50) per gated roll under the Queen");
            if anchor.is_some() {
                assert_eq!(d, 0, "the launch fires on the 0 roll");
                break;
            }
        }
        assert!(anchor.is_some(), "a 0 rolls within 1000 tries");
        assert_eq!(body.ai[2], 1.0);
        // `:90487` — a client (`Main.netMode == 1`) never draws or launches.
        let mut client_body = head(500.0, 500.0);
        client_body.kind = NpcKind::TheDestroyerBody;
        // `SetDefaults` starts a fresh NPC at netUpdate = true (`:8570`); clear
        // it so the assertion checks the client path leaves the flag untouched.
        client_body.net_update = false;
        let before = rng.clone();
        assert!(probe_launch_on_hit(&mut client_body, &mut rng, true, 1).is_none());
        assert_eq!(rng, before, "the client leaves the stream untouched");
        assert_eq!(client_body.ai[2], 0.0);
        assert!(!client_body.net_update);
    }

    /// `NPC.cs:51512-51515` + `Main.cs:64539-64546` — the Probe day sink
    /// reads `Main.IsItDay()` (false on a Remix world), and `:91729-91742`
    /// has no off-world kill; FTW `getGoodAdjustments` (`:18121-18135`)
    /// gives Probe scale 1.6 / 48 box and the 135/136 chain 1.625 / 76.
    #[test]
    fn s1_d_3_s37_probe_remix_day_and_ftw_sizes() {
        let players = [cand(5000.0, 5000.0)];
        // Remix daytime: no sink, no EncourageDespawn(10).
        let mut remix = air();
        remix.day_time = true;
        remix.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        let mut a = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        a.hp = a.max_hp;
        probe_step_with_env(&mut a, &remix, &players, &ProbeEnv::default());
        // Non-remix daytime: sink (-0.1) + EncourageDespawn(10).
        let mut day = air();
        day.day_time = true;
        let mut b = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        b.hp = b.max_hp;
        probe_step_with_env(&mut b, &day, &players, &ProbeEnv::default());
        assert!(
            (a.vy - b.vy - 0.1).abs() < 1e-4,
            "remix day does not sink: {} vs {}",
            a.vy,
            b.vy
        );
        assert!(a.despawn_timer != 9, "remix: no EncourageDespawn(10)");
        assert_eq!(b.despawn_timer, 9, "EncourageDespawn(10) post-tick -> 9");
        // Off-world: no port-only kill below the world.
        let w = air();
        let mut low = Npc::new(NpcKind::Probe, 500.0, w.height as f32 * 16.0 + 500.0, 1, 0.0);
        low.hp = low.max_hp;
        probe_step_with_env(&mut low, &w, &players, &ProbeEnv::default());
        assert!(low.hp > 0, "no off-world kill (NPC.cs:91729-91742)");
        // FTW: Probe scale 1.6 / 48 box; head + chain links 1.625 / 76 box.
        let mut ftw = air();
        ftw.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut p = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        p.hp = p.max_hp;
        probe_step_with_env(&mut p, &ftw, &players, &ProbeEnv::default());
        assert_eq!(p.size(), (48.0, 48.0));
        assert!((p.scale - 1.6).abs() < 1e-4);
        let h = head(500.0, 500.0);
        let mut npcs = vec![h];
        let mut rng = UnifiedRandom::new(5);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&ftw);
        destroyer_family_step(
            &mut npcs, &ftw, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(npcs[0].size(), (76.0, 76.0), "FTW head 76 box");
        assert_eq!(npcs[1].size(), (76.0, 76.0), "FTW body 76 box");
        assert!((npcs[1].scale - 1.625).abs() < 1e-4);
        assert_eq!(npcs[101].size(), (76.0, 76.0), "FTW tail 76 box");
    }

    /// A02-0121 / `NPC.cs:50897`, `:51116`, `:51212` — `flag2` is latched from
    /// the tick-start `Center` BEFORE the Mech Queen mount arm rewrites the
    /// probe's position; the fire gate reads that snapshot (while `CanHit`
    /// still reads the mounted position).
    #[test]
    fn a02_0121_probe_fire_gate_reads_the_pre_mount_firing_range() {
        let w = air();
        // Target centre (1010, 521): the deflated 1920x1200 window is
        // x in [100, 1920), y in [-29, 1071) (`NPC.cs:56475-56481`).
        let players = [cand(1000.0, 500.0)];
        let env_to = |hcx: f32, hcy: f32| ProbeEnv {
            mech_queen_up: true,
            mech_queen_velocity: (0.0, 0.0),
            mount_head: Some(ProbeHead {
                rescanned: false,
                index: 1,
                pose: Some((hcx, hcy, 0.0)),
            }),
            ..ProbeEnv::default()
        };
        // In range at tick start (centre 515,515), mounted OUT of range at
        // centre (2000,515): C# still fires (flag2 latched true).
        let mut a = Npc::new(NpcKind::Probe, 500.0, 500.0, 1, 0.0);
        a.hp = a.max_hp;
        a.ai[2] = 1.0;
        a.ai[3] = 1.0;
        a.local_ai[0] = 357.0; // 357 + 1 + 2 = 360
        let shot = probe_step_with_env(&mut a, &w, &players, &env_to(1974.0, 515.0))
            .expect("flag2 is the pre-mount snapshot");
        assert_eq!(shot.proj_type, 84);
        assert_eq!(a.local_ai[0], 0.0);
        assert!(
            (a.x + 15.0 - 2000.0).abs() < 1e-2,
            "mounted centre x {}",
            a.x + 15.0
        );
        // Out of range at tick start (centre 2000,515), mounted IN range at
        // centre (515,515): flag2 was latched false, so no shot.
        let mut b = Npc::new(NpcKind::Probe, 1985.0, 500.0, 1, 0.0);
        b.hp = b.max_hp;
        b.ai[2] = 1.0;
        b.ai[3] = 1.0;
        b.local_ai[0] = 357.0;
        let shot_b = probe_step_with_env(&mut b, &w, &players, &env_to(489.0, 515.0));
        assert!(shot_b.is_none(), "pre-mount out-of-range blocks the shot");
        assert_eq!(b.local_ai[0], 0.0, "the gate still resets the cadence");
        assert!(
            (b.x + 15.0 - 515.0).abs() < 1e-2,
            "mounted centre x {}",
            b.x + 15.0
        );
    }

    /// A02-0122 / `NPC.cs:91615-91618` — the per-tick `soundDelay--` is owned
    /// by the per-slot preamble (`Npc::update_preamble_with`); the family
    /// driver must not decrement it a second time (the burrow-roar cooldown
    /// was halved).
    #[test]
    fn a02_0122_destroyer_family_driver_leaves_sound_delay_to_the_preamble() {
        let mut w = air();
        // A solid tile inside the head's box makes the tile probe flag2 true
        // (`NPC.cs:50473-50513`), the branch that hosts the burrow roar.
        let i = w.index(32, 33);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let players = [cand(5000.0, 5000.0)];
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let mut rng = UnifiedRandom::new(7);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        // sound_delay = 2 comes in already decremented by the preamble:
        // the driver keeps 2 (no second decay) and does not roar.
        let mut h = head(500.0, 500.0);
        h.sound_delay = 2;
        let mut npcs = vec![h];
        let events = destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(npcs[0].sound_delay, 2, "single decrement per tick (preamble only)");
        assert!(!events.iter().any(|(_, ev)| ev.roar), "cooldown still armed");
        // sound_delay = 0: the head's burrow roar fires once and re-arms
        // clamp(distance/40, 10, 20) (`NPC.cs:50678-50688`).
        let mut h0 = head(500.0, 500.0);
        h0.sound_delay = 0;
        let mut npcs0 = vec![h0];
        let events0 = destroyer_family_step(
            &mut npcs0, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert!(events0.iter().any(|(_, ev)| ev.roar), "the zero cooldown roars");
        assert!(
            (10..=20).contains(&npcs0[0].sound_delay),
            "re-armed cooldown {}",
            npcs0[0].sound_delay
        );
    }

    /// A05 c0317 — the Destroyer family driver runs the machine in place:
    /// no per-tick `Npc::clone` and no `HashMap` in
    /// `destroyer_family_step_with_net_mode`.
    #[test]
    fn a5_c0317_destroyer_driver_has_no_clone_or_hashmap_per_tick() {
        let src = include_str!("npc_ai_style37.rs");
        let body = src
            .split("pub fn destroyer_family_step_with_net_mode")
            .nth(1)
            .expect("driver fn present")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        // The driver's own comments explain the absent HashMap / clone pool;
        // scan only code lines so comments do not trip the source check.
        let code: String = body
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!code.contains("HashMap"), "no per-tick HashMap in the driver");
        assert!(!code.contains(".clone()"), "no per-tick Npc clone in the driver");
        assert!(!code.contains("scratch.push"), "no scratch clone pool");
    }

    /// A05 c0318 — the in-place driver resolves a parent sitting at real pool
    /// slot 0 (the scratch pool's dummy slot used to absorb that case) and
    /// keeps/restores `ai[1]` without cloning the family.
    #[test]
    fn a5_c0318_destroyer_driver_in_place_handles_parent_at_pool_zero() {
        let w = air();
        let players = [cand(1000.0, 500.0)];
        let mut h = head(500.0, 500.0);
        h.alpha = 0;
        h.ai[0] = 1.0;
        h.worm_id = 3;
        h.seg_index = 0;
        let mut b = Npc::new(NpcKind::TheDestroyerBody, 500.0, 548.0, 1, 0.0);
        b.alpha = 0;
        b.hp = b.max_hp;
        b.worm_id = 3;
        b.seg_index = 1;
        b.ai[0] = 0.0;
        let mut npcs = vec![h, b];
        let mut rng = UnifiedRandom::new(5);
        let mut next_id = 1u32;
        let mut dust = DustPool::new();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let events = destroyer_family_step(
            &mut npcs, &w, &players, &mut rng, &mut next_id, 0, &mut dust, &dctx,
        );
        assert_eq!(events.len(), 2, "head + one body ran in place");
        let body = events.iter().find(|(i, _)| *i == 1).map(|(_, e)| *e).unwrap();
        assert!(!body.wants_death, "the body's parent at pool slot 0 resolves");
        assert!(npcs[1].hp > 0, "the linked body stays alive");
        assert_eq!(npcs[1].ai[1], 0.0, "the original ai[1] is restored after the pass");
        assert_eq!(npcs[0].ai[1], 0.0, "the head's original ai[1] is restored");
        assert_eq!(npcs[0].ai[0], 1.0, "the head chain link is untouched");
    }
}
