//! S1-D-3 — the aiStyle-24 bird family: the `else if (this.aiStyle == 24)`
//! arm of `NPC.AI` (`NPC.cs:25483-25707`), shared by the 11 vanilla types
//! whose `SetDefaults` rows assign `this.aiStyle = 24`:
//! Bird 74 / BirdBlue 297 / BirdRed 298 (`NPC.cs:9787-9811`), GoldBird 442
//! (`:14287-14301`), Owl 611 (`:16888-16901`), ScarletMacaw 671 / BlueMacaw
//! 672 / Toucan 673 / YellowCockatiel 674 / GrayCockatiel 675
//! (`:17540-17609`) and OwlMimic 689 (`:17711-17723`).
//!
//! **WIRED — all 11 style-24 kinds are live.** Every member carries
//! `aiStyle = 24` in the port's kind table (`npc/data.rs::ai_style`:
//! GoldBird 442, Bird 74, BirdBlue 297, BirdRed 298, Owl 611, OwlMimic
//! 689, YellowCockatiel 674, GrayCockatiel 675, ScarletMacaw 671,
//! BlueMacaw 672, Toucan 673), the style axis routes them here (`npc.rs`,
//! `24 => self.ai_024_bird_family`) and the sim's ambient pre-pass stamps
//! `cloud_alpha` + the roost `neighbors` for every one of them
//! (`world_sim/npcs.rs`, the `ai_style() == 24` gate). The poop gate's
//! player seam reads the sim-stamped `player_is_cenx`, the 1080
//! BirdDroppings request drains through `wants_hostile_shot` (the c10
//! phase-2 projectile) and the OwlMimic 689 reveal's 317 completion drain
//! is live (`world_sim/npcs.rs`).
//!
//! The three `TargetClosest()` call sites (`NPC.cs:25508`, `:25547`,
//! `:25705`) ride the shared selection helper
//! (`crate::npc_target::target_closest`, `NPC.cs:78605-78737`); the two
//! `Player.FindClosest` sites (`:25487`, `:25500`) ride
//! [`find_closest_player`] (`Player.cs:4937-4962`).
//!
//! RNG: the arm's only draw is the poop gate's
//! `Player.RollOnlyBadLuckExtreme(50)` (`NPC.cs:25489` →
//! `Player.cs:18309-18312` → `GameContent/Luck.cs:53-60`): `Main.rand.NextFloat()` is
//! consumed ONLY when `luck < 0` (the `&&` short-circuit), and a second
//! draw `Main.rand.Next(range / 10)` happens ONLY when that float came in
//! under `-luck`; a non-negative-luck player draws NOTHING and the roll
//! returns −1 (never 0 — only a Cenx-named player poops then, and the `||`
//! still evaluates the roll FIRST, `:25489`).
#![allow(dead_code)] // the public seam types (BirdDefaults/STYLE24_BIRDS/...) stay crate-visible.

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::tiledata::TILE_SOLID;
use tr_core::{UnifiedRandom, World};

/// One `SetDefaults` row of the family — the numbers the arm (and the
/// wiring's `size_override`/stats) reads. `catch_item`/`npc_slots`/`rarity`
/// ride along so the wiring step has the whole row in one place.
#[derive(Clone, Copy, Debug)]
pub struct BirdDefaults {
    pub ty: i32,
    pub width: i32,
    pub height: i32,
    pub life_max: i32,
    pub catch_item: i32,
    pub npc_slots: f32,
    pub rarity: i32,
}

/// The 11 style-24 rows. Every row: damage 0, defense 0, lifeMax 5,
/// knockBackResist 0.8, NPCHit1/NPCDeath1, value 0 (the `SetDefaults`
/// default, `NPC.cs:8584`). Citations are the per-type blocks.
pub const STYLE24_BIRDS: &[BirdDefaults] = &[
    // NPC.cs:9787-9811 — the 74/297/298 group (14×14, npcSlots 0.4).
    BirdDefaults { ty: 74, width: 14, height: 14, life_max: 5, catch_item: 2015, npc_slots: 0.4, rarity: 0 },
    BirdDefaults { ty: 297, width: 14, height: 14, life_max: 5, catch_item: 2016, npc_slots: 0.4, rarity: 0 },
    BirdDefaults { ty: 298, width: 14, height: 14, life_max: 5, catch_item: 2017, npc_slots: 0.4, rarity: 0 },
    // NPC.cs:14287-14301 — GoldBird (14×14, npcSlots 0.4, rarity 3).
    BirdDefaults { ty: 442, width: 14, height: 14, life_max: 5, catch_item: 2889, npc_slots: 0.4, rarity: 3 },
    // NPC.cs:16888-16901 — Owl (18×34, npcSlots 0.4).
    BirdDefaults { ty: 611, width: 18, height: 34, life_max: 5, catch_item: 4395, npc_slots: 0.4, rarity: 0 },
    // NPC.cs:17540-17609 — the five jungle birds (14×14, npcSlots 1).
    BirdDefaults { ty: 671, width: 14, height: 14, life_max: 5, catch_item: 5212, npc_slots: 1.0, rarity: 0 },
    BirdDefaults { ty: 672, width: 14, height: 14, life_max: 5, catch_item: 5300, npc_slots: 1.0, rarity: 0 },
    BirdDefaults { ty: 673, width: 14, height: 14, life_max: 5, catch_item: 5311, npc_slots: 1.0, rarity: 0 },
    BirdDefaults { ty: 674, width: 14, height: 14, life_max: 5, catch_item: 5312, npc_slots: 1.0, rarity: 0 },
    BirdDefaults { ty: 675, width: 14, height: 14, life_max: 5, catch_item: 5313, npc_slots: 1.0, rarity: 0 },
    // NPC.cs:17711-17723 — OwlMimic (18×34, npcSlots 0.4, NO catchItem).
    BirdDefaults { ty: 689, width: 18, height: 34, life_max: 5, catch_item: 0, npc_slots: 0.4, rarity: 0 },
];

/// `NPCID.Sets.BirdThatCanPoop` (`NPCID.cs:4779`):
/// `CreateBoolSet(74, 297, 298, 442, 363, 365, 603, 609, 671, 672, 673,
/// 674, 675)` — note it includes the four non-style-24 waterfowl (Duck2 363,
/// DuckWhite2 365, Seagull2 603, Grebe2 609 — the aiStyle-68 swimming forms,
/// `NPCID.cs:11797`/`:11801`/`:12277`/`:12289`, the `npc_ai_style68.rs`
/// family) and EXCLUDES Owl 611 / OwlMimic 689 (the owls never poop).
/// (W4-d127 census fix: the prior note mislabelled these "Cardinal 363 /
/// BlueJay 365 / Seagull 603 / Cormorant 609" — Cardinal is 298 and BlueJay
/// 297, both style-24 members of THIS family, `NPCID.cs:10751-10752`.)
pub fn bird_that_can_poop(ty: i32) -> bool {
    matches!(ty, 74 | 297 | 298 | 442 | 363 | 365 | 603 | 609 | 671 | 672 | 673 | 674 | 675)
}

/// `Player.IsThisCenx` (`Player.cs:18280-18287`): the four dev names,
/// compared after `name.ToLower()`.
pub fn is_this_cenx(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower == "cenx" || lower == "cblox" || lower == "jade lightning" || lower == "cenigit"
}

/// `Luck.RollOnlyBadLuckExtreme(float luck, int range)` (`GameContent/Luck.cs:53-60`,
/// reached via `Player.RollOnlyBadLuckExtreme`, `Player.cs:18309-18312`):
/// bad luck only — a negative-luck player rolls `NextFloat()` (one draw),
/// and on a hit rolls `Next(range / 10)` (a second draw); everything else
/// returns −1. The `&&` short-circuit means a non-negative luck consumes
/// NO draw at all.
pub fn roll_only_bad_luck_extreme(luck: f32, range: i32, rng: &mut UnifiedRandom) -> i32 {
    // :55-58 — `if (luck < 0f && Main.rand.NextFloat() < 0f - luck)`.
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        // `Main.rand.Next(range / 10)` — integer division FIRST (:57).
        return rng.next_max(range / 10);
    }
    // :59.
    -1
}

/// `Player.FindClosest(Vector2 Position, int Width, int Height)`
/// (`Player.cs:4937-4962`): the default is the FIRST active slot (even a
/// dead one, `:4944-4952`); then the Manhattan scan over active-and-alive
/// slots with the strict `<` replacement (first slot wins ties,
/// `:4953-4965`). Both halves are INTEGER divisions
/// (`(float)(width / 2)`, `:4958`). The port's slice is indexed by player
/// slot; an all-inactive slice falls back to slot 0 (the C# `result = 0`
/// initializer).
pub fn find_closest_player(players: &[TargetCandidate], x: f32, y: f32, width: i32, height: i32) -> usize {
    // :4944-4952 — the first-active default.
    let mut result = 0usize;
    for (i, p) in players.iter().enumerate() {
        if p.active {
            result = i;
            break;
        }
    }
    // :4953-4965 — the Manhattan scan; `-1` sentinel = "no pick yet".
    let mut num = -1.0f32;
    let qx = x + (width / 2) as f32;
    let qy = y + (height / 2) as f32;
    for (j, p) in players.iter().enumerate() {
        if p.active && !p.dead {
            let num2 = (p.x + (p.width / 2) as f32 - qx).abs()
                + (p.y + (p.height / 2) as f32 - qy).abs();
            if num == -1.0 || num2 < num {
                num = num2;
                result = j;
            }
        }
    }
    result
}

/// One `Main.player[j]` slot as the style-24 arm sees it: the shared
/// selection's candidate plus the two fields only the poop gate reads
/// (`luck` for the roll, the pre-computed `IsThisCenx` answer — the port's
/// session player name lives outside the sim).
#[derive(Clone, Debug)]
pub struct Style24Player {
    pub candidate: TargetCandidate,
    /// `Player.luck` (`Player.cs:3086`).
    pub luck: f32,
    /// [`is_this_cenx`] over `Player.name` — computed by the wiring.
    pub is_cenx: bool,
}

/// One `Main.npc[i]` slot as the owl's night scan sees it
/// (`NPC.cs:25515-25537`). `is_self` carries the `num328 == base.whoAmI`
/// skip so the slice keeps the C#'s slot order (the same-type `break`
/// depends on it).
#[derive(Clone, Copy, Debug)]
pub struct NeighborNpc {
    pub is_self: bool,
    /// `Main.npc[i].active` (`:25517`).
    pub active: bool,
    /// `Main.npc[i].townNPC` (`:25521`).
    pub town_npc: bool,
    /// `Main.npc[i].type` (`:25532`).
    pub ty: i32,
    /// `Main.npc[i].ai[0]` (`:25532`).
    pub ai0: f32,
    /// The box (`base.position`/`width`/`height`) for `Center` and
    /// `Collision.CanHit` (`:25523-25526`).
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
}

/// The ambient inputs the arm reads off `Main` — the minimal seam.
pub struct Style24Ctx<'a> {
    /// The player slots (the port has one session player).
    pub players: &'a [Style24Player],
    /// The NPC slots in `Main.npc` order, self included (`is_self`).
    pub neighbors: &'a [NeighborNpc],
    /// `Main.netMode` — the port runs 0 (single-player); 1 suppresses the
    /// poop/mimic/release blocks (`:25485`, `:25498`, `:25548`).
    pub net_mode: i32,
    /// `Main.cloudAlpha` (`:25513`, `:25543`).
    pub cloud_alpha: f32,
    /// `Main.dayTime` (`:25498`, `:25513`, `:25543`).
    pub day_time: bool,
    /// `NPC.releaseOwner` (`NPC.cs:6079`, default 255; `:25550`). The
    /// field has no `Npc` slot yet — the wiring passes 255 until the
    /// critter-release path lands.
    pub release_owner: i32,
    /// `Main.EverLastingTicker` for the selection's `targetSetFrame`.
    pub ticker: u64,
}

/// What the arm asks the world sim to do — the request seam (the
/// `wants_hostile_shot` pattern).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style24Outcome {
    /// `Projectile.NewProjectile(..., player.Center.X, base.Center.Y, 0f,
    /// 0f, 1080, 0, 0f)` (`NPC.cs:25662`): the BirdDroppings 1080
    /// (`ProjectileID.cs:2714`), zero velocity/damage/knockback, at the
    /// carried (x, y).
    pub poop_shot: Option<(f32, f32)>,
    /// `this.Transform(317)` (`NPC.cs:25503`) — the OwlMimic's DemonEyeOwl
    /// reveal (`NPCID.cs:11705`). The core reset is applied to the slot
    /// in-place ([`transform_core`]); the full `SetDefaults` (sounds,
    /// knockBackResist, the visuals) rides the wiring.
    pub transform: Option<i32>,
    /// The arm's last `noGravity` write (`:25495` true, `:25542` false; the
    /// `:25503` Transform's `SetDefaults` also clears it at `:8575`) — the
    /// `Npc` slot has no `noGravity` field yet.
    pub no_gravity: bool,
}

/// `Collision.CanHit(Entity, Entity)` (`Collision.cs:373-376`) over the
/// port's shared walk (`crate::projectile::can_hit`, `Collision.cs:388-480`).
fn can_hit_boxes(world: &World, ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    crate::projectile::can_hit(world, ax, ay, aw, ah, bx, by, bw, bh)
}

/// The shared selection with this arm's fixed arguments —
/// `this.TargetClosest()` defaults `faceTarget = true`
/// (`NPC.cs:78605`), `aiStyle` 24 (not the fighter 3, so the centre rule
/// applies, `:77761`). Runs on an empty slice too: C# `TargetClosest`
/// always commits (`:77731-77780` — the `target` clamp to slot 0, the
/// `targetRect` read, the centre facing and the `targetSetFrame` stamp),
/// and the helper's `NO_TARGET` fallback is the C# inactive slot for the
/// port's shorter array.
fn select_target(npc: &mut Npc, world: &World, cands: &[TargetCandidate], ticker: u64) {
    target_closest(npc, world, cands, true, 24, ticker);
}

/// The core of `NPC.Transform(317)` (`NPC.cs:82064-82125`) that the rest
/// of THIS arm observes: the ±height reposition around `SetDefaults`
/// (`:82072-82080` — old height 34 down, new height 32 up → net +2), the
/// `ai[]`/`localAI[]` zeroing (`SetDefaults`, `:8604-8611`), the
/// `ClearTarget` 255 sentinel (`:8579`), `netUpdate = true` (`:8570`), the
/// collide-flag reset (`:8567-8568`), the visual reset (`:8552`, `:8563`,
/// `:8565`, `:8566`, `:8569`, `:8576`), `timeLeft = activeTime` (`:8582`),
/// the `releaseOwner = 255` / `catchItem = 0` head resets (`:8485-8486`),
/// the `flag = value == 0f` restore (`:82082-82085`, the 689 row's value
/// is 0 so the reveal drops no coins), the `TargetClosest()` (`:82081`)
/// and the life rescale `life * lifeMax / oldLifeMax` floored at 1
/// (`:82086-82090`, integer division). The DemonEyeOwl row: 30×32, aiStyle
/// 2, lifeMax 75 (`NPC.cs:13047-13059`). The knockback/sound/visual halves
/// (`TransformVisuals`, `GiveTownUniqueDataToNPCsThatNeedIt`) are the
/// wiring's full-`Transform` job — recorded in ANALYSIS.
fn transform_core(npc: &mut Npc, world: &World, cands: &[TargetCandidate], ticker: u64) {
    let (_, old_h) = npc.size();
    let old_life = npc.hp;
    let old_life_max = npc.max_hp;
    // :82074 — `position.Y += height` (the OLD height).
    npc.y += old_h;
    // :82076 SetDefaults(317) — the observable subset.
    npc.size_override = Some((30.0, 32.0)); // :13049-13050
    npc.ai = [0.0; 4]; // :8604-8607
    npc.local_ai = [0.0; 4]; // :8608-8611
    npc.target = 255; // ClearTarget, :8579
    npc.old_target = npc.target; // :8580
    npc.target_rect = (0, 0, 0, 0); // :8581
    npc.net_update = true; // :8570
    npc.collide_x = false; // :8567-8568
    npc.collide_y = false;
    // SetDefaults head resets (:8552, :8563, :8565, :8566, :8569, :8576):
    // the visual/animation/wet state must not leak from the pre-transform
    // owl (its FindFrame writes `rotation = velocity.X * 0.1f`) into 317.
    npc.wet_count = 0; // :8552
    npc.rotation = 0.0; // :8563
    npc.alpha = 0; // :8565
    npc.color = [0; 4]; // :8566
    npc.frame_counter = 0.0; // :8569
    npc.scale = 1.0; // :8576
    // :8582 — `timeLeft = activeTime` (750): the reveal must NOT inherit
    // the critter's expiring despawn countdown.
    npc.despawn_timer = Npc::ACTIVE_TIME;
    // :8485-8486 — `releaseOwner = 255` / `catchItem = 0` (the port's
    // catch item is the kind's row; `npcSlots` (`:8550`) is static per row).
    npc.release_owner = 255;
    // :82082-82085 — the `flag = value == 0f` restore: the 689 row sets no
    // value, so the SetDefaults head write 0 (:8584) stands and the 317
    // row's 100 is zeroed back (`:13058`). The port's `Npc` has no mutable
    // `value`; `value_override` is the channel and `Npc::value()` consults it
    // first (npc.rs), so the reveal drops no coins.
    npc.value_override = Some(0.0);
    npc.max_hp = 75; // :13054
    // :82079 — `position.Y -= height` (the NEW height).
    npc.y -= 32.0;
    // :82081.
    select_target(npc, world, cands, ticker);
    // :82086-82090 — the integer rescale, floored at 1.
    npc.hp = (old_life * npc.max_hp / old_life_max).max(1);
}

/// The aiStyle-24 arm (`NPC.cs:25483-25707`), in the C#'s exact order:
/// the poop gate → `noGravity = true` → the owl/mimic block → the
/// `ai[0]` state machine (0 perched / 2 descend / else fly) → the wet
/// tail. `ty` is `this.type`; the mimic transform flips it to 317 mid-arm
/// exactly as the C# does.
pub fn ai_style_24(
    npc: &mut Npc,
    ty: i32,
    world: &World,
    ctx: &Style24Ctx,
    rng: &mut UnifiedRandom,
) -> Style24Outcome {
    let mut ty = ty;
    let mut out = Style24Outcome::default();
    // C0315 — stack buffer for the port's single session player (plus a few
    // extra slots) so the per-tick candidate list costs no heap allocation;
    // only an unusually large player slice falls back to a Vec.
    const STACK_PLAYERS: usize = 8;
    let mut stack_cands = [crate::npc_target::NO_TARGET; STACK_PLAYERS];
    let n_players = ctx.players.len().min(STACK_PLAYERS);
    for (i, p) in ctx.players.iter().take(STACK_PLAYERS).enumerate() {
        stack_cands[i] = p.candidate;
    }
    let overflow_cands: Vec<TargetCandidate>;
    let cands: &[TargetCandidate] = if ctx.players.len() <= STACK_PLAYERS {
        &stack_cands[..n_players]
    } else {
        overflow_cands = ctx.players.iter().map(|p| p.candidate).collect();
        &overflow_cands
    };
    // The C# re-reads `base.Center`/`base.width`/`base.height` at every
    // use; the only mid-arm mutation is the mimic Transform, which
    // refreshes these below.
    let (mut w, mut h) = npc.size();
    let (mut cx, mut cy) = (npc.x + w * 0.5, npc.y + h * 0.5); // Entity.Center, Entity.cs:50-55

    // :25485-25494 — the poop gate.
    if ctx.net_mode != 1 && npc.ai[0] == 1.0 && bird_that_can_poop(ty) && npc.local_ai[3] == 0.0 {
        // :25487 — Player.FindClosest(base.position, base.width, base.height).
        let j = find_closest_player(cands, npc.x, npc.y, w as i32, h as i32);
        if let Some(p) = ctx.players.get(j) {
            let pc = &p.candidate;
            // :25488-25489 — the column alignment: Center.X inside the
            // player's [Left.X, Right.X] (Entity.cs:62-84 — position.X ..
            // position.X + width), the player's Top.Y (= position.Y,
            // Entity.cs:86-96) strictly BELOW the bird's Bottom.Y
            // (= position.Y + height, Entity.cs:122-132), line of sight,
            // then the roll == 0 OR the Cenx bypass — the roll is the
            // LEFT operand, so it is evaluated (and draws) either way.
            let x = cx;
            if x >= pc.x
                && x <= pc.x + pc.width as f32
                && pc.y > npc.y + h
                && can_hit_boxes(world, npc.x, npc.y, w, h, pc.x, pc.y, pc.width as f32, pc.height as f32)
                && (roll_only_bad_luck_extreme(p.luck, 50, rng) == 0 || p.is_cenx)
            {
                // :25491-25492.
                npc.local_ai[3] = 1.0;
                let pcx = pc.x + pc.width as f32 / 2.0; // player Center.X
                out.poop_shot = Some((pcx, cy));
            }
        }
    }

    // :25495 — `this.noGravity = true`.
    out.no_gravity = true;

    // :25496-25539 — the owl / owl-mimic block.
    if ty == 611 || ty == 689 {
        // :25498-25505 — the mimic reveal: night, within 80 px of the
        // closest player, with line of sight.
        if ty == 689 && ctx.net_mode != 1 && !ctx.day_time {
            let j = find_closest_player(cands, npc.x, npc.y, w as i32, h as i32);
            if let Some(p) = ctx.players.get(j) {
                let pc = &p.candidate;
                let pcx = pc.x + pc.width as f32 / 2.0;
                let pcy = pc.y + pc.height as f32 / 2.0;
                // Vector2.Distance — the Euclidean norm (:25501).
                let dist = ((cx - pcx) * (cx - pcx) + (cy - pcy) * (cy - pcy)).sqrt();
                if dist < 80.0
                    && can_hit_boxes(world, npc.x, npc.y, w, h, pc.x, pc.y, pc.width as f32, pc.height as f32)
                {
                    // :25503 — Transform(317); the arm keeps running with
                    // the NEW type (the C# `this.type` is now 317).
                    transform_core(npc, world, cands, ctx.ticker);
                    out.transform = Some(317);
                    // :82076 `SetDefaults(317)` → :8575 — the transform
                    // unconditionally clears `noGravity` and the 317 row
                    // (:13047-13059) does not set it back, so the revealed
                    // owl leaves this tick falling (`:25542` never runs —
                    // the owl init just set `ai[0] = 1`).
                    out.no_gravity = false;
                    ty = 317;
                    // The Transform moved/resized the slot — every later
                    // `base.Center`/`width`/`height` read sees the new box.
                    (w, h) = npc.size();
                    (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
                }
            }
        }
        if npc.local_ai[0] == 0.0 {
            // :25506-25512 — the one-shot init (also runs right after the
            // transform: SetDefaults zeroed localAI[0]).
            select_target(npc, world, cands, ctx.ticker);
            npc.ai[0] = 1.0;
            npc.local_ai[0] = 1.0;
            npc.net_update = true;
        } else if npc.ai[0] == 1.0 && ctx.cloud_alpha == 0.0 && !ctx.day_time {
            // :25513-25538 — the night roost scan, in slot order.
            for n in ctx.neighbors {
                // :25517-25520 — skip self and inactive slots.
                if n.is_self || !n.active {
                    continue;
                }
                let ncx = n.x + n.width as f32 / 2.0;
                let ncy = n.y + n.height as f32 / 2.0;
                if n.town_npc {
                    // :25521-25531 — a town NPC within 96 px horizontally
                    // and 32..320 px BELOW, hidden behind tiles: descend.
                    if (cx - ncx).abs() < 96.0 {
                        let dy = ncy - cy;
                        if dy > 32.0
                            && dy < 320.0
                            && !can_hit_boxes(world, npc.x, npc.y, w, h, n.x, n.y, n.width as f32, n.height as f32)
                        {
                            npc.ai[0] = 2.0;
                        }
                    }
                } else if n.ty == ty && n.ai0 != 1.0 && (cx - ncx).abs() < 320.0 {
                    // :25532-25536 — a same-type neighbour with ai[0] != 1f
                    // (not in flight) within 320 px: stay perched-ready and
                    // STOP the scan.
                    npc.ai[0] = 1.0;
                    break;
                }
            }
        }
    }

    // :25540-25692 — the ai[0] state machine.
    if npc.ai[0] == 0.0 {
        // :25540-25568 — perched on the ground.
        out.no_gravity = false; // :25542
        if (ty == 611 || ty == 689) && (ctx.cloud_alpha > 0.0 || ctx.day_time) {
            // :25543-25546 — rain or day flushes the owl off its perch.
            npc.ai[0] = 1.0;
        }
        select_target(npc, world, cands, ctx.ticker); // :25547
        if ctx.net_mode != 1 {
            // :25550 — the release/startle gate. The C# compares
            // `(double)velocity.Y > 0.3`: the float 0.3f widens to
            // 0.30000001192… > the double literal 0.3, so vy == 0.3f
            // DOES startle — kept as the f64 compare.
            if ctx.release_owner != 255 || npc.vx != 0.0 || npc.vy < 0.0 || (npc.vy as f64) > 0.3 {
                npc.ai[0] = 1.0;
                npc.net_update = true;
                npc.facing = -npc.facing; // base.direction = -base.direction
            } else if ty != 611 && ty != 689 {
                // :25556-25566 — the proximity flutter: the player's
                // int-truncated rect vs the bird's rect grown 100 px on
                // every side, XNA Rectangle.Intersects (strict edges),
                // or any damage taken.
                // C# reads the fixed 256-slot `Main.player[target]` (a
                // missing slot is the inactive dummy NO_TARGET, 0,0 20×42)
                // and `life < lifeMax` is an unconditional OR term (:25559).
                let p = cands.get(npc.target.max(0) as usize).unwrap_or(&NO_TARGET);
                let (pw, ph) = (p.width, p.height);
                let (px, py) = (p.x as i32, p.y as i32);
                let (bx, by) = (npc.x as i32 - 100, npc.y as i32 - 100);
                let (bw, bh) = (w as i32 + 200, h as i32 + 200);
                let intersects = px < bx + bw && bx < px + pw && py < by + bh && by < py + ph;
                if intersects || npc.hp < npc.max_hp {
                    npc.ai[0] = 1.0;
                    npc.vy -= 6.0; // :25562
                    npc.net_update = true;
                    npc.facing = -npc.facing;
                }
            }
        }
    } else if npc.ai[0] == 2.0 {
        // :25569-25582 — the roost descent.
        npc.vx *= 0.98;
        if npc.vy == 0.0 {
            npc.ai[0] = 0.0;
            npc.vx = 0.0;
        }
        npc.vy += 0.05;
        if npc.vy > 2.0 {
            npc.vy = 2.0;
        }
    } else if !cands.get(npc.target.max(0) as usize).map_or(false, |p| p.dead) {
        // :25583-25692 — the flight (the target player is alive; an
        // absent slot reads like the C#'s inactive default, dead=false).
        // :25585-25589 — the macaw family flies faster.
        let mut top_speed = 3.0f32;
        if ty == 671 || ty == 672 || ty == 673 || ty == 674 || ty == 675 {
            top_speed = 4.0;
        }
        // :25590-25602 — the X bounce off oldVelocity.
        if npc.collide_x {
            npc.facing *= -1;
            npc.vx = npc.old_vx * -0.5;
            if npc.facing == -1 && npc.vx > 0.0 && npc.vx < top_speed - 1.0 {
                npc.vx = top_speed - 1.0;
            }
            if npc.facing == 1 && npc.vx < 0.0 && npc.vx > 0.0 - top_speed + 1.0 {
                npc.vx = 0.0 - top_speed + 1.0;
            }
        }
        // :25603-25614 — the Y bounce.
        if npc.collide_y {
            npc.vy = npc.old_vy * -0.5;
            if npc.vy > 0.0 && npc.vy < 1.0 {
                npc.vy = 1.0;
            }
            if npc.vy < 0.0 && npc.vy > -1.0 {
                npc.vy = -1.0;
            }
        }
        // :25615-25646 — the X steering. The inner `> num330` / `< -num330`
        // tests are the C#'s own (dead on the facing side, live after a
        // bounce pushed the velocity past the cap) — kept verbatim.
        if npc.facing == -1 && npc.vx > 0.0 - top_speed {
            npc.vx -= 0.1;
            if npc.vx > top_speed {
                npc.vx -= 0.1;
            } else if npc.vx > 0.0 {
                npc.vx -= 0.05;
            }
            if npc.vx < 0.0 - top_speed {
                npc.vx = 0.0 - top_speed;
            }
        } else if npc.facing == 1 && npc.vx < top_speed {
            npc.vx += 0.1;
            if npc.vx < 0.0 - top_speed {
                npc.vx += 0.1;
            } else if npc.vx < 0.0 {
                npc.vx += 0.05;
            }
            if npc.vx > top_speed {
                npc.vx = top_speed;
            }
        }
        // :25647-25671 — the ground probe: one column, `direction` tiles
        // ahead of the centre, 15 rows down from the feet. INTEGER
        // half-width (`(float)(base.width / 2)`, :25647); the C# (int)
        // casts truncate toward zero.
        let col = ((npc.x + (w as i32 / 2) as f32) / 16.0) as i32 + npc.facing;
        let row = ((npc.y + h) / 16.0) as i32;
        let mut no_ground = true; // flag38
        let mut ground_near = false; // flag39
        for r in row..row + 15 {
            // :25654-25657 — WorldGen.InWorld(col, r) (WorldGen.cs:9688-9695).
            if col < 0 || col >= world.width || r < 0 || r >= world.height {
                continue;
            }
            // :25658-25661 — a null tile is a fresh empty Tile (not solid,
            // no liquid) — the port's None reads the same.
            let blocked = world.tile(col, r).map_or(false, |t| {
                // :25662 — `nactive() && tileSolid[type]` (NO solidTop /
                // slope / halfBrick terms here) OR any liquid.
                (t.active() && !t.inactive() && TILE_SOLID.has(t.kind)) || t.liquid > 0
            });
            if blocked {
                if r < row + 5 {
                    ground_near = true; // :25664-25667
                }
                no_ground = false;
                break; // :25669
            }
        }
        // :25672-25691 — the hover corrections and caps.
        if no_ground {
            npc.vy += 0.05;
        } else {
            npc.vy -= 0.1;
        }
        if ground_near {
            npc.vy -= 0.2;
        }
        if npc.vy > 2.0 {
            npc.vy = 2.0;
        }
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
    }

    // :25693-25706 — the wet tail (always runs).
    if npc.wet {
        npc.ai[1] = 0.0;
        if npc.vy > 0.0 {
            npc.vy *= 0.95;
        }
        npc.vy -= 0.5;
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
        select_target(npc, world, cands, ctx.ticker); // :25705
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// A bird-shaped slot: the tests ride a carrier kind with the row's
    /// `size_override` (the arm reads the explicit `ty` + the box), so the
    /// kind table's bird rows are not needed.
    fn bird(ty: i32, x: f32, y: f32) -> Npc {
        let row = STYLE24_BIRDS.iter().find(|r| r.ty == ty).unwrap();
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((row.width as f32, row.height as f32));
        n.hp = row.life_max;
        n.max_hp = row.life_max;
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

    fn player(x: f32, y: f32, luck: f32, is_cenx: bool) -> Style24Player {
        Style24Player { candidate: cand(x, y), luck, is_cenx }
    }

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn ctx<'a>(players: &'a [Style24Player], neighbors: &'a [NeighborNpc]) -> Style24Ctx<'a> {
        Style24Ctx {
            players,
            neighbors,
            net_mode: 0,
            cloud_alpha: 0.0,
            day_time: true,
            release_owner: 255,
            ticker: 7,
        }
    }

    /// `NPC.cs:9787-9811`, `:14287-14301`, `:16888-16901`,
    /// `:17540-17609`, `:17711-17723` — the 11 SetDefaults rows.
    #[test]
    fn the_style24_rows_match_set_defaults() {
        assert_eq!(STYLE24_BIRDS.len(), 11);
        for r in STYLE24_BIRDS {
            assert_eq!(r.life_max, 5, "type {} lifeMax", r.ty);
        }
        let owl = STYLE24_BIRDS.iter().find(|r| r.ty == 611).unwrap();
        assert_eq!((owl.width, owl.height, owl.catch_item), (18, 34, 4395));
        let mimic = STYLE24_BIRDS.iter().find(|r| r.ty == 689).unwrap();
        assert_eq!((mimic.width, mimic.height, mimic.catch_item), (18, 34, 0));
        let gold = STYLE24_BIRDS.iter().find(|r| r.ty == 442).unwrap();
        assert_eq!((gold.catch_item, gold.rarity), (2889, 3));
        let macaw = STYLE24_BIRDS.iter().find(|r| r.ty == 671).unwrap();
        assert_eq!(macaw.npc_slots, 1.0, "the jungle birds keep npcSlots 1");
        let bird = STYLE24_BIRDS.iter().find(|r| r.ty == 74).unwrap();
        assert_eq!(bird.npc_slots, 0.4);
    }

    /// `NPCID.cs:4779` — the poop set includes the four non-style-24
    /// birds and excludes the owls.
    #[test]
    fn the_poop_set_matches_the_npcid_factory() {
        for ty in [74, 297, 298, 442, 363, 365, 603, 609, 671, 672, 673, 674, 675] {
            assert!(bird_that_can_poop(ty), "type {ty} poops");
        }
        for ty in [611, 689, 21, 1] {
            assert!(!bird_that_can_poop(ty), "type {ty} never poops");
        }
    }

    /// `Player.cs:18280-18287` — the four names, case-insensitive.
    #[test]
    fn the_cenx_names_are_case_insensitive() {
        for name in ["Cenx", "CBLOX", "Jade Lightning", "cenigit"] {
            assert!(is_this_cenx(name), "{name}");
        }
        assert!(!is_this_cenx("Redigit"));
        assert!(!is_this_cenx("cenx2"));
    }

    /// `GameContent/Luck.cs:53-60` — the stream witness: for every seed the roll
    /// consumes EXACTLY the draws the C# would, in order (NextFloat, then
    /// Next(5) only on the hit), and returns the same value. The manual
    /// replay pins `next_float` ≡ `Main.rand.NextFloat()` and `next_max`
    /// ≡ `Main.rand.Next(int)` (unified_random.rs, Utils.cs:1225-1228).
    #[test]
    fn the_bad_luck_roll_replays_the_csharp_stream() {
        for seed in 0..64 {
            let mut a = UnifiedRandom::new(seed);
            let mut b = UnifiedRandom::new(seed);
            let got = roll_only_bad_luck_extreme(-0.5, 50, &mut a);
            // The C# order: one NextFloat, then Next(50/10) only on a hit.
            let f = b.next_float();
            let want = if f < 0.5 { b.next_max(5) } else { -1 };
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(a, b, "seed {seed}: the streams must stay aligned");
        }
    }

    /// `GameContent/Luck.cs:55` — the `&&` short-circuit: luck >= 0 draws NOTHING and
    /// returns −1 (so only the Cenx bypass can poop for a lucky player).
    #[test]
    fn non_negative_luck_draws_nothing() {
        for luck in [0.0f32, 0.3, 1.0] {
            let mut a = UnifiedRandom::new(123);
            let b = a.clone();
            assert_eq!(roll_only_bad_luck_extreme(luck, 50, &mut a), -1);
            assert_eq!(a, b, "no draw for luck {luck}");
        }
    }

    /// `Player.cs:4939-4960` — the first-active default (even dead), then
    /// the alive Manhattan scan with integer halves and first-slot ties.
    #[test]
    fn find_closest_defaults_then_scans_the_living() {
        let mut dead = cand(0.0, 0.0);
        dead.dead = true;
        // Only a dead player: the default keeps its slot.
        assert_eq!(find_closest_player(&[dead], 500.0, 500.0, 14, 14), 0);
        // A live farther slot wins over the dead near one.
        let live = cand(400.0, 400.0);
        assert_eq!(find_closest_player(&[dead, live], 500.0, 500.0, 14, 14), 1);
        // Ties keep the first slot (strict <): centres 610 and 404 are
        // both 103 px from the query centre 507.
        let a = cand(600.0, 500.0);
        let b = cand(394.0, 500.0);
        assert_eq!(find_closest_player(&[a, b], 500.0, 500.0, 14, 14), 0);
    }

    /// `NPC.cs:25488-25489` — the column gate: the bird's centre X must
    /// sit inside the player's [Left, Right] and the player's top must be
    /// strictly below the bird's bottom; a bird beside the player never
    /// poops even for Cenx.
    #[test]
    fn the_poop_needs_the_player_directly_below() {
        let w = air();
        let players = [player(1000.0, 1100.0, 0.0, true)];
        let c = ctx(&players, &[]);
        // Bird centre 1007 inside [1000, 1020], bottom 1014 < player top 1100.
        let mut n = bird(74, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        let out = ai_style_24(&mut n, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out.poop_shot, Some((1010.0, 1007.0)), "player Centre.X, bird Centre.Y");
        assert_eq!(n.local_ai[3], 1.0, "the one-shot latch (:25491)");
        // Beside the player: centre 1057 > Right 1020 — no poop.
        let mut n2 = bird(74, 1050.0, 1000.0);
        n2.ai[0] = 1.0;
        let out2 = ai_style_24(&mut n2, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out2.poop_shot, None);
        assert_eq!(n2.local_ai[3], 0.0);
    }

    /// `NPC.cs:25485`, `:25491` — the gate needs ai[0] == 1 and an unset
    /// localAI[3]; the latch blocks every later tick. The owls (611/689)
    /// are outside the poop set entirely.
    #[test]
    fn the_poop_latches_once_and_the_owls_never_poop() {
        let w = air();
        let players = [player(1000.0, 1100.0, 0.0, true)];
        let c = ctx(&players, &[]);
        let mut n = bird(74, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.local_ai[3] = 1.0; // already pooped
        let out = ai_style_24(&mut n, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out.poop_shot, None);
        // Perched (ai[0] == 0): no poop either.
        let mut n2 = bird(74, 1000.0, 1000.0);
        let out2 = ai_style_24(&mut n2, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out2.poop_shot, None);
        // The owl is not in BirdThatCanPoop.
        let mut n3 = bird(611, 1000.0, 1000.0);
        n3.ai[0] = 1.0;
        n3.local_ai[0] = 1.0; // skip the init TargetClosest write
        let out3 = ai_style_24(&mut n3, 611, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out3.poop_shot, None);
    }

    /// `NPC.cs:25550-25555` — the release/startle gate flips the facing
    /// and takes off; the `(double)vy > 0.3` widen means vy == 0.3f
    /// startles too (0.3f as f64 > the 0.3 double literal).
    #[test]
    fn the_perch_startles_on_release_or_motion() {
        let w = air();
        let players = [player(2000.0, 1000.0, 0.0, false)];
        let mut c = ctx(&players, &[]);
        c.release_owner = 3; // a released critter
        let mut n = bird(74, 1000.0, 1000.0);
        let out = ai_style_24(&mut n, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.facing, -1, "the direction flips");
        assert!(n.net_update);
        assert!(!out.no_gravity, "the perched arm clears noGravity (:25542)");
        // vy == 0.3f: the double-widened compare startles.
        let c2 = ctx(&players, &[]);
        let mut n2 = bird(74, 1000.0, 1000.0);
        n2.vy = 0.3;
        ai_style_24(&mut n2, 74, &w, &c2, &mut UnifiedRandom::new(1));
        assert_eq!(n2.ai[0], 1.0, "0.3f widens above the 0.3 double");
    }

    /// `NPC.cs:25556-25566` — the proximity flutter: the grown-100 rect
    /// intersect (or damage) launches with vy -= 6; the owls are exempt.
    #[test]
    fn the_perch_flutters_when_the_player_comes_close() {
        let w = air();
        // Player centre (1510, 1021) is ~503 px from the bird centre
        // (1007, 1007): outside the grown rect (bird rect x 900..1114,
        // width 14 + 200 = 214, from NPC.cs:25559).
        let far = [player(1500.0, 1000.0, 0.0, false)];
        let c = ctx(&far, &[]);
        let mut n = bird(74, 1000.0, 1000.0);
        ai_style_24(&mut n, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n.ai[0], 0.0, "the far player leaves the bird perched");
        // Inside the grown rect.
        let near = [player(1100.0, 1000.0, 0.0, false)];
        let c2 = ctx(&near, &[]);
        let mut n2 = bird(74, 1000.0, 1000.0);
        ai_style_24(&mut n2, 74, &w, &c2, &mut UnifiedRandom::new(1));
        assert_eq!(n2.ai[0], 1.0);
        assert_eq!(n2.vy, -6.0, "the flutter impulse (:25562)");
        // Damage alone launches even with the player far away.
        let mut n3 = bird(74, 1000.0, 1000.0);
        n3.hp = 4;
        ai_style_24(&mut n3, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n3.ai[0], 1.0);
        assert_eq!(n3.vy, -6.0);
    }

    /// `NPC.cs:25569-25582` — the descent: ×0.98 X damp, landing zeroes
    /// the state and X, +0.05 gravity capped at 2.
    #[test]
    fn the_descent_damps_and_lands() {
        let w = air();
        let players = [player(2000.0, 1000.0, 0.0, false)];
        let c = ctx(&players, &[]);
        let mut n = bird(611, 1000.0, 1000.0);
        n.ai[0] = 2.0;
        n.local_ai[0] = 1.0;
        n.vx = 1.0;
        n.vy = 0.0; // touching the ground this tick
        ai_style_24(&mut n, 611, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n.vx, 0.0, "the landing zeroes X");
        assert_eq!(n.vy, 0.05, "the gravity still adds after the landing check");
        // The state machine is an if/else chain: the descent branch ran
        // this tick, so the perch arm (and its daytime flush) waits for
        // the next tick — ai[0] stays 0 here.
        assert_eq!(n.ai[0], 0.0, "the landing returns to the perch");
        // Airborne: the damp and the cap.
        let mut n2 = bird(611, 1000.0, 1000.0);
        n2.ai[0] = 2.0;
        n2.local_ai[0] = 1.0;
        n2.vx = 1.0;
        n2.vy = 1.99;
        ai_style_24(&mut n2, 611, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n2.vx, 0.98);
        assert_eq!(n2.vy, 2.0, "the 2f cap");
    }

    /// `NPC.cs:25585-25614` — the bounce arms: the macaw family's 4f
    /// speed, the oldVelocity × −0.5 bounce and the small-velocity floors.
    #[test]
    fn the_flight_bounces_off_old_velocity() {
        let w = air();
        let players = [player(2000.0, 1000.0, 0.0, false)];
        let c = ctx(&players, &[]);
        let mut n = bird(671, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.collide_x = true;
        n.old_vx = 4.0; // flying right into a wall
        let out = ai_style_24(&mut n, 671, &w, &c, &mut UnifiedRandom::new(1));
        assert!(out.no_gravity);
        assert_eq!(n.facing, -1, "the X bounce flips the direction");
        // vx = -2, facing -1: the steering subtracts 0.1 (+0.05 while > 0
        // is skipped, vx < 0), floor -4 untouched.
        assert_eq!(n.vx, -2.1);
        // The small-X bounce floor (:25594-25601; :25594-25597 for the
        // facing -1 arm): facing -1 with a tiny positive bounce velocity
        // floors to top_speed - 1 = 2 BEFORE the
        // steering (2 > 0 adds the extra -0.05).
        let mut n3 = bird(74, 1000.0, 1000.0);
        n3.ai[0] = 1.0;
        n3.collide_x = true;
        n3.old_vx = -1.0; // → vx = 0.5, facing flips to -1
        ai_style_24(&mut n3, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n3.vx, 2.0 - 0.1 - 0.05, "floor 2 then -0.1 -0.05");
        // The Y bounce floor: old_vy 1 → -0.5 → floored to -1.
        let mut n2 = bird(74, 1000.0, 1000.0);
        n2.ai[0] = 1.0;
        n2.collide_y = true;
        n2.old_vy = 1.0;
        ai_style_24(&mut n2, 74, &w, &c, &mut UnifiedRandom::new(1));
        // vy = -1 after the floor; the probe finds no ground in the air
        // world (+0.05), so the tick ends at -0.95.
        assert_eq!(n2.vy, -0.95);
    }

    /// `NPC.cs:25647-25691` — the ground probe: solid or liquid within 15
    /// rows below the feet brakes (−0.1), within the first 5 rows brakes
    /// harder (−0.2 more); open air sinks (+0.05); the caps hold.
    #[test]
    fn the_flight_probes_the_column_below() {
        let mut w = air();
        // Bird 74 at (1000, 1000): centre col (1000+7)/16 = 62, +facing 1
        // → 63; feet row (1000+14)/16 = 63. Solid at row 65 (< 63+5).
        let i = w.index(63, 65);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let players = [player(2000.0, 1000.0, 0.0, false)];
        let c = ctx(&players, &[]);
        let mut n = bird(74, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        ai_style_24(&mut n, 74, &w, &c, &mut UnifiedRandom::new(1));
        // steering: facing 1, vx 0 → +0.1 then +0.05 (still < 0? no: 0.1
        // > 0 skips) → 0.1; probe: near ground → -0.1 - 0.2 = -0.3.
        assert_eq!(n.vy, -0.3, "the near-ground double brake");
        // Liquid counts as ground too (:25662).
        let mut w2 = air();
        let i2 = w2.index(63, 70); // row 70: >= 63+5, far ground
        w2.tiles[i2] = Tile { kind: 0, liquid: 1, ..Default::default() };
        let mut n2 = bird(74, 1000.0, 1000.0);
        n2.ai[0] = 1.0;
        ai_style_24(&mut n2, 74, &w2, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n2.vy, -0.1, "the far-ground single brake");
        // Open air sinks +0.05 (the far-ground fixture's neighbour column
        // is air): a fresh bird ends the tick at +0.05.
        let w3 = air();
        let mut n3 = bird(74, 1000.0, 1000.0);
        n3.ai[0] = 1.0;
        ai_style_24(&mut n3, 74, &w3, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n3.vy, 0.05, "open air sinks");
        // The -4 rise cap holds under the near-ground double brake.
        let mut n4 = bird(74, 1000.0, 1000.0);
        n4.ai[0] = 1.0;
        n4.vy = -3.99;
        ai_style_24(&mut n4, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n4.vy, -4.0, "the rise cap");
    }

    /// `NPC.cs:25693-25706` — the wet tail zeroes ai[1], damps a sinking
    /// vy ×0.95, floats −0.5 (cap −4) and re-picks the target.
    #[test]
    fn the_wet_tail_floats_and_retargets() {
        let w = air();
        let players = [player(2000.0, 1000.0, 0.0, false)];
        let c = ctx(&players, &[]);
        let mut n = bird(74, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.ai[1] = 5.0;
        n.wet = true;
        n.vy = 2.0;
        n.target = 255;
        ai_style_24(&mut n, 74, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n.ai[1], 0.0);
        // fly probe (open air): 2.0 + 0.05 = 2.05 → cap 2; wet: ×0.95 =
        // 1.9, −0.5 = 1.4 (float rounding: 2f*0.95f = 1.9f).
        assert!((n.vy - 1.4).abs() < 1e-6, "vy {}", n.vy);
        assert_eq!(n.target, 0, "the wet TargetClosest (:25705)");
        assert_eq!(n.target_set_frame, 7, "the ticker stamp");
    }

    /// `NPC.cs:25513-25538` — the owl's night scan: a hidden town NPC
    /// 32..320 px below sets ai[0] = 2; a same-type neighbour with
    /// ai[0] != 1f (not in flight) within 320 px keeps ai[0] = 1 and
    /// breaks; day/rain skip the scan.
    #[test]
    fn the_owl_scans_for_a_roost_at_night() {
        let mut w = air();
        // A solid column between the owl (col ~63) and the town NPC
        // below blocks CanHit.
        for r in 64..70 {
            let i = w.index(63, r);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let players = [player(2000.0, 1000.0, 0.0, false)];
        // Owl 611 at (1000, 1000), centre (1009, 1017). Town NPC centre
        // (1009, 1117): dx 0 < 96, dy 100 in (32, 320), hidden.
        let town = NeighborNpc {
            is_self: false, active: true, town_npc: true, ty: 22, ai0: 0.0,
            x: 1000.0, y: 1096.0, width: 18, height: 42,
        };
        let me = NeighborNpc { is_self: true, active: true, town_npc: false, ty: 611, ai0: 1.0, x: 1000.0, y: 1000.0, width: 18, height: 34 };
        let neighbors = [me, town];
        let c2 = Style24Ctx { neighbors: &neighbors, day_time: false, ..ctx(&players, &[]) };
        let mut n = bird(611, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.local_ai[0] = 1.0;
        n.vy = -1.0; // airborne — a grounded owl would land the same tick
        ai_style_24(&mut n, 611, &w, &c2, &mut UnifiedRandom::new(1));
        assert_eq!(n.ai[0], 2.0, "the hidden town NPC below pulls the roost");
        // A same-type neighbour with ai[0] != 1 (the C# `ai[0] != 1f`,
        // :25532) keeps ai[0] = 1 and BREAKS the scan. The break is the
        // arm's only observable effect, so a town NPC sits AFTER the
        // same-type slot: if the arm did not break, that town NPC would
        // pull the roost to 2.
        let other = NeighborNpc {
            is_self: false, active: true, town_npc: false, ty: 611, ai0: 0.0,
            x: 1200.0, y: 1000.0, width: 18, height: 34,
        };
        let neighbors2 = [me, other, town];
        let c3 = Style24Ctx { neighbors: &neighbors2, day_time: false, ..ctx(&players, &[]) };
        let mut n2 = bird(611, 1000.0, 1000.0);
        n2.ai[0] = 1.0;
        n2.local_ai[0] = 1.0;
        n2.vy = -1.0;
        ai_style_24(&mut n2, 611, &w, &c3, &mut UnifiedRandom::new(1));
        assert_eq!(n2.ai[0], 1.0, "the same-type arm stops the scan");
        // …and with the neighbour's ai[0] == 1 the arm does NOT fire, so the
        // scan reaches the town NPC behind it (`ai[0] != 1f` — NOT
        // "perched", the old fixture's read).
        let awake = NeighborNpc { ai0: 1.0, ..other };
        let neighbors3 = [me, awake, town];
        let c5 = Style24Ctx { neighbors: &neighbors3, day_time: false, ..ctx(&players, &[]) };
        let mut n4 = bird(611, 1000.0, 1000.0);
        n4.ai[0] = 1.0;
        n4.local_ai[0] = 1.0;
        n4.vy = -1.0;
        ai_style_24(&mut n4, 611, &w, &c5, &mut UnifiedRandom::new(1));
        assert_eq!(n4.ai[0], 2.0, "an ai[0] == 1 neighbour does not break");
        // Daytime: the scan is skipped even with the town NPC there (the
        // first arm proves the same fixture pulls to 2 at night).
        let c4 = Style24Ctx { neighbors: &neighbors, ..ctx(&players, &[]) };
        let mut n3 = bird(611, 1000.0, 1000.0);
        n3.ai[0] = 1.0;
        n3.local_ai[0] = 1.0;
        ai_style_24(&mut n3, 611, &w, &c4, &mut UnifiedRandom::new(1));
        assert_eq!(n3.ai[0], 1.0);
    }

    /// `NPC.cs:25498-25505` + `:82064-82090` — the mimic reveal: night,
    /// within 80 px, line of sight → Transform(317): the +2 reposition
    /// (34 down, 32 up), the ai/localAI reset, the 5→75 life rescale and
    /// the init branch re-running on the zeroed localAI[0].
    #[test]
    fn the_mimic_reveals_into_the_owl_eye() {
        let w = air();
        // Player centre (1010, 1021) vs owl centre (1009, 1017): ~4 px.
        let players = [player(1000.0, 1000.0, 0.0, false)];
        let mut c = ctx(&players, &[]);
        c.day_time = false;
        let mut n = bird(689, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.local_ai[0] = 1.0;
        n.hp = 3; // damaged: 3 * 75 / 5 = 45
        let out = ai_style_24(&mut n, 689, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out.transform, Some(317));
        assert_eq!(n.y, 1002.0, "the ±height reposition nets +2");
        assert_eq!(n.size(), (30.0, 32.0), "the DemonEyeOwl box (:13049-13050)");
        assert_eq!(n.max_hp, 75);
        assert_eq!(n.hp, 45, "the integer life rescale (:82086)");
        assert_eq!(n.ai[0], 1.0, "the init branch re-arms after the reset");
        assert_eq!(n.local_ai[0], 1.0);
        assert!(n.net_update);
        // Daytime: no reveal.
        let c2 = ctx(&players, &[]);
        let mut n2 = bird(689, 1000.0, 1000.0);
        n2.ai[0] = 1.0;
        n2.local_ai[0] = 1.0;
        let out2 = ai_style_24(&mut n2, 689, &w, &c2, &mut UnifiedRandom::new(1));
        assert_eq!(out2.transform, None);
    }

    /// W4-d127 FINAL item 4 — the owl-mimic Transform TARGET-KIND census:
    /// the 689 reveal targets **317 DemonEyeOwl** (aiStyle 2, the eye
    /// family), NOT 473 BigMimicCorruption. `NPCID.cs:11705` DemonEyeOwl
    /// = 317, `:12013` BigMimicCorruption = 473 — distinct kinds. The
    /// C#'s ONLY 689 Transform is `Transform(317)` (`NPC.cs:25503`); 473
    /// appears solely as a corrupt-biome SPAWN (`:3738`, the big-mimic
    /// ladder), never a transform target of the owl. The 317 row is in
    /// THIS tree's kind table (data.rs:755/:1871 cs_id both ways, ai_style
    /// 2 :6458, 30×32 :7888, 75 HP :10013, bestiary net_id 317) and its
    /// `2 => self.ai_002_eye_family` axis arm is live (the faithful
    /// npc_ai_eye re-port). This lane's completion drain
    /// (`world_sim/npcs.rs`, the 317 COMPLETION-ONLY kind swap) closes
    /// the chain.
    #[test]
    fn the_mimic_transform_target_is_317_not_473() {
        // The target-kind constants (NPCID.cs).
        let demon_eye_owl: i32 = 317; // :11705
        let big_mimic_corruption: i32 = 473; // :12013
        assert_ne!(demon_eye_owl, big_mimic_corruption, "distinct kinds");
        // The reveal's request is 317, the eye-family kind (aiStyle 2).
        let w = air();
        let players = [player(1000.0, 1000.0, 0.0, false)];
        let mut c = ctx(&players, &[]);
        c.day_time = false;
        let mut n = bird(689, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.local_ai[0] = 1.0;
        let out = ai_style_24(&mut n, 689, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out.transform, Some(demon_eye_owl), "the target is 317");
        assert_ne!(out.transform, Some(big_mimic_corruption), "NOT the 473 mimic");
        // The transform_core's observable row IS the 317 DemonEyeOwl
        // SetDefaults (NPC.cs:13047-13059): 30×32, aiStyle 2, 75 HP —
        // the eye family's stats, not a big mimic's (473 is 28×44,
        // aiStyle 87, 3500 HP, the chest-mimic machine, :14508-14520).
        assert_eq!(n.size(), (30.0, 32.0), "the 317 box, not a 473 box");
        assert_eq!(n.max_hp, 75, "the 317 lifeMax (:13054)");
        // Neither 689 nor 317 is catchable — the reveal is combat-only
        // (the 473 big mimic is a chest, also not npcCatchable, but it
        // is NOT this chain's target).
        assert!(!crate::bug_net::npc_catchable(317));
        assert!(!crate::bug_net::npc_catchable(689));
    }

    /// W4-d127 census — the family is EXACTLY the 11 `SetDefaults aiStyle = 24`
    /// types (9 assignment sites: 74/297/298 share `NPC.cs:9791`), and the
    /// poop set's four extra members are the aiStyle-68 WATERFOWL, not birds
    /// of this arm. Pins the doc-fix: Cardinal is 298 and BlueJay 297 (both
    /// style-24 members HERE, `NPCID.cs:10751-10752`), while 363/365/603/609
    /// are Duck2/DuckWhite2/Seagull2/Grebe2 (`NPCID.cs:11797`/`:11801`/
    /// `:12277`/`:12289`) — the old note's "Cardinal 363 / BlueJay 365" was a
    /// mislabel. The owls 611/689 are style-24 but outside `BirdThatCanPoop`.
    #[test]
    fn the_census_splits_the_eleven_birds_from_the_four_waterfowl() {
        let members: Vec<i32> = STYLE24_BIRDS.iter().map(|r| r.ty).collect();
        assert_eq!(
            members,
            vec![74, 297, 298, 442, 611, 671, 672, 673, 674, 675, 689],
            "the 11 aiStyle-24 SetDefaults members (NPC.cs:9791/14291/16892/\
             17544/17558/17572/17586/17600/17715)"
        );
        // The four waterfowl are in the poop set but NOT style-24 members.
        for ty in [363, 365, 603, 609] {
            assert!(bird_that_can_poop(ty), "waterfowl {ty} poops (NPCID.cs:4779)");
            assert!(!members.contains(&ty), "waterfowl {ty} is aiStyle-68, not 24");
        }
        // Cardinal 298 / BlueJay 297 ARE style-24 members (the doc-fix).
        assert!(members.contains(&298), "Cardinal 298 is a style-24 bird");
        assert!(members.contains(&297), "BlueJay 297 is a style-24 bird");
        // The owls are style-24 but never poop.
        assert!(members.contains(&611) && members.contains(&689));
        assert!(!bird_that_can_poop(611) && !bird_that_can_poop(689));
    }

    /// W4-d127 — the owl's day/night perch gate (`NPC.cs:25543-25546`): a
    /// perched owl (ai[0] == 0, already initialised) flushes to flight on
    /// DAY or RAIN, and stays perched on a clear NIGHT. The perched owl is
    /// exempt from the proximity *flutter* (`:25556`'s `type != 611 &&
    /// != 689`), so the day/rain term is the only AMBIENT take-off trigger at
    /// rest — the release/startle gate (`:25550`) sits BEFORE the flutter arm
    /// and has NO type filter, so a released or moving owl takes off too.
    #[test]
    fn the_perched_owl_flushes_by_day_or_rain_and_roosts_by_night() {
        let w = air();
        let players = [player(2000.0, 1000.0, 0.0, false)];
        // Clear night: the owl keeps its perch (ai[0] stays 0).
        let night = Style24Ctx { day_time: false, cloud_alpha: 0.0, ..ctx(&players, &[]) };
        let mut n = bird(611, 1000.0, 1000.0);
        n.ai[0] = 0.0;
        n.local_ai[0] = 1.0; // skip the init; sit on the perch arm
        ai_style_24(&mut n, 611, &w, &night, &mut UnifiedRandom::new(1));
        assert_eq!(n.ai[0], 0.0, "a clear night keeps the owl perched");
        // Day: the flush lifts it to flight.
        let day = Style24Ctx { day_time: true, ..ctx(&players, &[]) };
        let mut n2 = bird(611, 1000.0, 1000.0);
        n2.ai[0] = 0.0;
        n2.local_ai[0] = 1.0;
        ai_style_24(&mut n2, 611, &w, &day, &mut UnifiedRandom::new(1));
        assert_eq!(n2.ai[0], 1.0, "daytime flushes the owl (:25543-25546)");
        // Rain (cloudAlpha > 0) at night: the flush lifts it too.
        let rain = Style24Ctx { day_time: false, cloud_alpha: 0.5, ..ctx(&players, &[]) };
        let mut n3 = bird(611, 1000.0, 1000.0);
        n3.ai[0] = 0.0;
        n3.local_ai[0] = 1.0;
        ai_style_24(&mut n3, 611, &w, &rain, &mut UnifiedRandom::new(1));
        assert_eq!(n3.ai[0], 1.0, "rain flushes the owl (:25543's cloudAlpha arm)");
    }

    /// `NPC.cs:25506-25512` — the owl init: localAI[0] == 0 targets, sets
    /// ai[0] = 1, latches localAI[0] and arms netUpdate exactly once.
    #[test]
    fn the_owl_init_latches_once() {
        let w = air();
        let players = [player(2000.0, 1000.0, 0.0, false)];
        let c = ctx(&players, &[]);
        let mut n = bird(611, 1000.0, 1000.0);
        n.net_update = false;
        ai_style_24(&mut n, 611, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.local_ai[0], 1.0);
        assert!(n.net_update);
        assert_eq!(n.target, 0, "the init TargetClosest (:25508)");
    }

    /// W4-d127 chain-verify — the 317 completion contract: the module's
    /// `transform_core` applies the FULL observable Transform subset
    /// in-place (`NPC.cs:82072-82090`), so the sim's drain must be
    /// completion-ONLY (the kind swap via `kind_from_net_id(317)`, the
    /// override clear) — a second `transform_to_kind` would reposition
    /// and rescale twice. Pins the exact post-core state the drain
    /// receives: +2 net reposition, the 30x32 override, 75 lifeMax, the
    /// integer rescale floored at 1, the zeroed ai/localAI + re-armed
    /// owl init, the `timeLeft`/`releaseOwner`/value head resets,
    /// netUpdate true, target re-picked.
    #[test]
    fn the_transform_core_state_is_the_drains_whole_input() {
        let w = air();
        let players = [player(1000.0, 1000.0, 0.0, false)];
        let mut c = ctx(&players, &[]);
        c.day_time = false;
        let mut n = bird(689, 1000.0, 1000.0);
        n.ai[0] = 1.0;
        n.local_ai[0] = 1.0;
        n.hp = 1; // the floor: 1 * 75 / 5 = 15 (no floor needed)
        // Stale pre-transform visual/animation/wet state (SetDefaults head
        // resets it: :8552/:8563/:8565/:8566/:8569/:8576).
        n.rotation = 0.5;
        n.alpha = 120;
        n.color = [10, 20, 30, 40];
        n.frame_counter = 7.0;
        n.scale = 2.0;
        n.wet_count = 9;
        let out = ai_style_24(&mut n, 689, &w, &c, &mut UnifiedRandom::new(1));
        assert_eq!(out.transform, Some(317), "the drain request");
        // The drain's completion writes are exactly: kind swap +
        // override clear. Everything else is ALREADY C#-faithful:
        assert_eq!(n.y, 1002.0, "the ±height reposition ran ONCE (:82074/:82079)");
        assert_eq!(n.size_override, Some((30.0, 32.0)));
        assert_eq!(n.max_hp, 75, "the 317 row (:13054)");
        assert_eq!(n.hp, 15, "1 * 75 / 5 — integer (:82086)");
        assert_eq!(n.local_ai, [1.0, 0.0, 0.0, 0.0], "reset then owl init re-arm");
        assert_eq!(n.rotation, 0.0, "SetDefaults rotation reset (:8563)");
        assert_eq!(n.alpha, 0, "SetDefaults alpha reset (:8565)");
        assert_eq!(n.color, [0; 4], "SetDefaults color reset (:8566)");
        assert_eq!(n.frame_counter, 0.0, "SetDefaults frameCounter reset (:8569)");
        assert_eq!(n.scale, 1.0, "SetDefaults scale reset (:8576)");
        assert_eq!(n.wet_count, 0, "SetDefaults wetCount reset (:8552)");
        assert_eq!(n.despawn_timer, Npc::ACTIVE_TIME, "timeLeft = activeTime (:8582)");
        assert_eq!(n.release_owner, 255, "the releaseOwner reset (:8485)");
        assert_eq!(n.value_override, Some(0.0), "the flag restore (:82082-82085)");
        assert!(n.net_update);
        assert_eq!(n.target, 0, "the Transform TargetClosest (:82081)");
        // The life floor: hp 0 cannot occur (life > 0 gate), but the
        // rescale of a 1-hp 5-max slot into a 5-max target floors at 1
        // (`:82087-82089`) — the core's `.max(1)` mirrors it.
        let mut m = bird(689, 1000.0, 1000.0);
        m.ai[0] = 1.0;
        m.local_ai[0] = 1.0;
        m.hp = 1;
        m.max_hp = 500; // synthetic: 1 * 75 / 500 = 0 → floor 1
        transform_core(&mut m, &w, &cands_of(&players), 7);
        assert_eq!(m.hp, 1, "the rescale floors at 1 (:82087-82089)");
    }

    fn cands_of(players: &[Style24Player]) -> Vec<TargetCandidate> {
        players.iter().map(|p| p.candidate).collect()
    }

    /// W4-d127 chain-verify — the 317 row census (`NPC.cs:13047-13059`):
    /// DemonEyeOwl IS rowed in this tree — `npc/data.rs:755`
    /// (`DemonEyeOwl => 317`, the cs_id), `:1871` (`317 => DemonEyeOwl`,
    /// `kind_from_net_id`), `:6458` (ai_style 2), `:7888` (30×32) and
    /// `:10013` (lifeMax 75) — and routes to the eye machine through the
    /// live `2 => self.ai_002_eye_family` axis arm. Pins the ROW the
    /// transform targets so a drift breaks THIS lane's witness too.
    #[test]
    fn the_demon_eye_owl_row_matches_the_d38_census() {
        // NPC.cs:13047-13059 — 30x32, aiStyle 2, dmg 16, def 6, 75 HP,
        // kb 0.7, value 100, NPCHit1/NPCDeath1. The transform_core's
        // observable subset reads exactly these two stat rows:
        let (w, h) = (30.0f32, 32.0f32); // :13049-13050
        let life_max = 75; // :13054
        let mut n = bird(689, 0.0, 0.0);
        n.hp = 5;
        let players: [Style24Player; 0] = [];
        transform_core(&mut n, &air(), &cands_of(&players), 0);
        assert_eq!(n.size(), (w, h));
        assert_eq!(n.max_hp, life_max);
        // The mimic keeps NO catchItem (STYLE24_BIRDS row 689) — the
        // reveal is combat-only; 317 is not npcCatchable either
        // (`Main.cs:9612-9703` has no 317), so the friendly refresh
        // the c8 head added reads false on both sides.
        assert!(!crate::bug_net::npc_catchable(317));
        assert!(!crate::bug_net::npc_catchable(689));
    }

    /// W4-d127 chain item 2 — the AXIS claim source pin (the c8
    /// pattern): `update_rng_dust`'s style match carries EXACTLY ONE
    /// `24 =>` arm routing to `ai_024_bird_family`, and the family fn
    /// calls the faithful module with the sim-stamped cloud_alpha +
    /// neighbours, the slot's release_owner and the vanilla cs_id.
    /// Scanned from source like `s1_d_4c_every_kind_has_exactly_one_arm`
    /// — a duplicate arm is dead code (the FIRST wins), so the count
    /// pin keeps the claim single.
    #[test]
    fn the_axis_24_claim_is_single_and_routes_the_family() {
        let src = include_str!("npc.rs");
        // The aiStyle dispatch scrutinee carries the runtime override
        // (`NPC.cs:54025`: the Squirrel's `CritterThatCanTurnOnPlayers` arm
        // writes `aiStyle = 3`), so the axis is the override-aware match.
        let axis = src
            .find("match self.ai_style_override.unwrap_or_else(|| self.kind.ai_style())")
            .expect("the style axis");
        let rest = &src[axis..];
        // The W5 fallback is a block arm (`_ => { self.update_kind_ai(..) }`),
        // not the old expression form — delimit on the arm itself.
        let end = rest
            .find("\n            _ => {")
            .expect("the axis fallthrough");
        let body = &rest[..end];
        let arms: Vec<&str> = body
            .lines()
            .map(|l| l.trim_start())
            .filter(|l| l.starts_with("24 =>"))
            .collect();
        assert_eq!(arms.len(), 1, "one live axis-24 arm (S1-D-4c)");
        assert!(arms[0].contains("ai_024_bird_family"), "the arm routes the family fn");
        // The family fn feeds the module (the call site exists) and
        // queues BOTH out-requests (the poop shot + the transform).
        let fam = src.find("fn ai_024_bird_family").expect("the family fn");
        let frest = &src[fam..];
        let fend = frest.find("\n    }").expect("the fn's close");
        let fbody = &frest[..fend];
        assert!(fbody.contains("npc_ai_style24::ai_style_24(self, self.kind.cs_id()"));
        assert!(fbody.contains("cloud_alpha: self.cloud_alpha"));
        assert!(fbody.contains("neighbors: &neighbors"));
        assert!(fbody.contains("release_owner: self.release_owner as i32"));
        assert!(fbody.contains("wants_hostile_shot.push((1080"));
        assert!(fbody.contains("wants_transform = Some(ty)"));
        // The integration tail (Audit 4 c7676): gravity gated by the
        // outcome's noGravity through the pre-AI latch, then the shared full
        // UpdateCollision port (`integrate_town_collision`).
        assert!(fbody.contains("if !out.no_gravity"));
        assert!(fbody.contains("self.apply_depth_gravity(world)"));
        assert!(fbody.contains("self.integrate_town_collision(world, false, None)"));
    }

    /// W4-d127 FINAL item 5 — the d38 RETIRE-HUNK publication pin: the
    /// axis-24 arm carries the merger-facing retire contract naming the
    /// exact d38-tip hunks to delete (the two BirdBlue/BirdRed kind arms
    /// + the whole `fn update_bird`), and THIS lane's `ai_024_bird_family`
    /// is the superset that survives (live luck, the sim stamps, the 317
    /// drain, the gravity gate). The contract is a doc comment on the
    /// arm; this pin keeps it present so a merge that drops it breaks
    /// the witness.
    #[test]
    fn the_d38_retire_hunk_is_published_on_the_axis_arm() {
        let src = include_str!("npc.rs");
        // The retire contract sits on the axis-24 arm.
        let arm = src.find("24 => self.ai_024_bird_family").expect("the axis arm");
        // Walk back to the arm's comment block head (the else-if cite).
        let head = src[..arm].rfind("else if (this.aiStyle == 24)").expect("the arm's doc head");
        let block = &src[head..arm];
        assert!(block.contains("W4-d127 FINAL item 5"), "the retire-hunk header");
        assert!(block.contains("the d38 RETIRE-HUNK"), "the contract title");
        // Hunk (A): the two kind arms, named verbatim.
        assert!(block.contains("NpcKind::BirdBlue => self.update_bird"));
        assert!(block.contains("NpcKind::BirdRed => self.update_bird"));
        assert!(block.contains("6530-6533"), "the d38 kind-arm line span");
        // Hunk (B): the whole update_bird fn, named with its span.
        assert!(block.contains("fn update_bird"), "the fn retire");
        assert!(block.contains("12312-12376"), "the d38 fn line span");
        // The superset rationale: live luck vs d38's hardcoded 0.0, the
        // 317 drain d38 ignores, the gravity gate d38's tail lacks.
        assert!(block.contains("player.luck()"), "the live-luck superset");
        assert!(block.contains("out.transform"), "the 317 drain d38 ignores");
        assert!(block.contains("out.no_gravity"), "the gravity gate d38 lacks");
        // The merge order: kinds first, then retire (A)+(B) together.
        assert!(block.contains("MERGE ORDER"), "the merge-order note");
        assert!(block.contains("S1-D-4c"), "the one-live-arm rule");
        // The surviving fn is THIS lane's superset (the axis-claim pin
        // above already scans its body; here just confirm it exists).
        assert!(src.contains("fn ai_024_bird_family"), "the surviving family fn");
    }

    /// W4-d127 chain item 2 — the sim-stamp source pin: the pre-pass
    /// stamps `cloud_alpha` (Rain.visual_alpha) and the slot-order
    /// roost neighbours with the per-slot `is_self` flag for EVERY
    /// living ai_style-24 kind (all 11 — the owls' scan is not
    /// special-cased away), gated by the any-bird probe. WRITTEN NOT
    /// RUN.
    #[test]
    fn the_sim_stamps_reach_every_style24_kind() {
        let src = include_str!("world_sim/npcs.rs");
        let start = src.find("the aiStyle-24 birds' ambient pre-stamps").expect("the pre-pass");
        let rest = &src[start..];
        let end = rest.find("// The Twins' shared-despawn seam").expect("the next pre-pass");
        let body = &rest[..end];
        assert!(body.contains("app.rain.visual_alpha()"), "the live cloudAlpha");
        assert!(body.contains("n.kind.ai_style() == 24"), "the style gate covers ALL 11 kinds");
        assert!(body.contains("is_self: j == i"), "the whoAmI skip rides the slot index");
        assert!(body.contains("n.kind.is_town_resident()"), "the townNPC row (:25521)");
        assert!(body.contains("cloud_alpha = cloud"));
        assert!(body.contains("style24_neighbors = snap"));
        // The stamp fields exist on the Npc ctor; all 11 style-24 kinds
        // are rowed, so the pre-pass above actually runs for them.
        let npc_src = include_str!("npc.rs");
        assert!(npc_src.contains("cloud_alpha: 0.0,"), "the clear-sky stock");
        assert!(npc_src.contains("style24_neighbors: Vec::new(),"));
    }

    /// W4-d127 chain item 2 + Audit 4 c10763 — the perched-bird gravity
    /// tail on a carrier slot, driven through the REAL axis-24 family step
    /// (`Npc::update_rng` → `24 => self.ai_024_bird_family`: the module
    /// call, the `!out.no_gravity` gravity gate, `apply_depth_gravity`
    /// and `integrate_town_collision`), not a local copy of the gravity /
    /// snap. A perched Bird 74 resting on the floor row stays anchored,
    /// and a perched bird in open air sinks by the depth-scaled term.
    #[test]
    fn the_perched_bird_lands_under_the_depth_scaled_gravity() {
        let mut w = air();
        // A floor at row 70 (top y 1120).
        for c in 0..200 {
            let i = w.index(c, 70);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.world_surface = 60.0;
        let mut p = crate::player::Player::spawn(&w);
        let mut rng = UnifiedRandom::new(1);
        // Resting perched bird: y 1106 → feet (1106 + 14) sit exactly on
        // the floor top (1120).
        let mut n = Npc::new(NpcKind::Bird, 100.0, 1106.0, 1, 0.0);
        n.ai[0] = 0.0; // perched
        n.local_ai[0] = 1.0;
        n.update_rng(&w, &mut p, 1.0 / 60.0, &mut rng);
        // The perched arm keeps gravity ON (`:25542`); the tail adds the
        // depth-scaled term and the tile collision clips it on the floor:
        // y stays on the tile top, vy is zeroed, on_ground is set.
        assert_eq!(n.y, 1106.0, "the floor anchors the perched bird");
        assert_eq!(n.y + 14.0, 1120.0, "the feet sit on the floor top");
        assert_eq!(n.vy, 0.0, "the floor clips the gravity step");
        assert!(n.on_ground, "the tail lands the bird");
        assert_eq!(n.ai[0], 0.0, "the perched arm stays perched");
        // The gravity term the tail adds is the C# depth ramp
        // (`NPC.cs:92182-92193`): `0.3 * clamp((y/16 - (60 + 10*(width /
        // 4200)²)) / (worldSurface/6), 0.25, 1)`. A perched bird in open
        // air sinks by exactly that term: y 1000 → num2 = 0.2477, clamped
        // to 0.25 → g = 0.075.
        let mut n2 = Npc::new(NpcKind::Bird, 100.0, 1000.0, 1, 0.0);
        n2.ai[0] = 0.0;
        n2.local_ai[0] = 1.0;
        n2.update_rng(&w, &mut p, 1.0 / 60.0, &mut rng);
        assert!((n2.vy - 0.075).abs() < 1e-6, "depth-scaled gravity vy {}", n2.vy);
        assert!((n2.y - 1000.075).abs() < 1e-4, "the tail moved y {}", n2.y);
    }

    /// C0315 — the stack-buffered candidate list (and the >8-player Vec
    /// fallback) feed the same `TargetClosest` selection.
    #[test]
    fn a5_c0315_style24_candidate_stack_and_overflow_paths() {
        let w = air();
        let one = [player(1000.0, 1000.0, 0.0, false)];
        let mut n1 = bird(74, 1000.0, 1000.0);
        n1.ai[0] = 0.0;
        let mut rng = UnifiedRandom::new(0);
        ai_style_24(&mut n1, 74, &w, &ctx(&one, &[]), &mut rng);
        assert_eq!(n1.target, 0, "single-player stack path targets slot 0");

        // Nine players overflow the stack buffer: the pick is still the
        // nearest active player (slot 5).
        let mut many: Vec<Style24Player> = (0..9)
            .map(|i| player(1200.0 + i as f32 * 100.0, 1000.0, 0.0, false))
            .collect();
        many[5] = player(1000.0, 1000.0, 0.0, false);
        let mut n9 = bird(74, 1000.0, 1000.0);
        n9.ai[0] = 0.0;
        ai_style_24(&mut n9, 74, &w, &ctx(&many, &[]), &mut rng);
        assert_eq!(n9.target, 5, "overflow path keeps the nearest-slot pick");
    }
}
