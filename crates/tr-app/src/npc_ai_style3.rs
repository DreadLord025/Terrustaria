//! W4-d22 (NPC aiStyle 3) — the shared `AI_003_Fighters` core
//! (`NPC.cs:56496-60993`), the phases the per-family walkers deferred:
//!
//! - the head `directionY` level-edge flip (`:56498-56501`);
//! - the chase/despawn arms (`:58014-58080`): the shared TargetClosest at
//!   `:58047`, the `:58048-58051` directionY refresh, and the discouraged
//!   arm's EncourageDespawn(10) + wander-flip + zero-direction snap;
//! - the `num107`/per-type velocity ladder (`npc_ai3_speeds`, the C#'s
//!   `:58284-59050` branch order) with the hop flag carried through;
//! - the obstacle scan tail (`npc_ai_fighter_scan`, `:60525-60990`): the
//!   ground probe, the step-up, the door bash and the jump ladder;
//! - the movement integration routed through the full `UpdateCollision`
//!   port (`npc.rs::integrate_town_collision`, `NPC.cs:93805-93863`: depth
//!   gravity, walk-down-slopes, wet probe + wet/dry move,
//!   DecideFallThroughPlatforms, TileCollision contact clamp, slopes/stair
//!   fall) — the scan's `:60796-60831` wall ladder still owns the hops and
//!   its `:60835-60839` refusal jumps nothing.
//!
//! The idle counter (`:57797-57827`) is NOT re-ticked here: the world sim
//! runs `ambient_sound::fighter_idle_counter` pre-AI for every
//! `fighter_walker_kind` (S1-E-21e — `old_x` holds the prior-tick stamp
//! there; `update_preamble` overwrites it before this core runs). The
//! ambient moans (`:58016-58046`) ride the sim's PRE-SLOT head emitter on
//! the `UpdateNPCs` stream (the W4-d22 retire fold — the C# rolls them at
//! the AI head BEFORE the machine's draws; the old sim-tail position is
//! retired). RNG census (corrected W2 c0085 F2 — the W4-d22/g4 text was
//! false for the kinds this core USED to claim): for the narrowed claimed
//! set the core itself draws ZERO rand OUTSIDE a graveyard — the ladder
//! and the scan tail are draw-free. The ambient moans
//! (`NPC.cs:58016-58046`) DO name some claimed ids (type 21 etc.), but
//! they are emitted PRE-AI by `ambient_sound::fighter_ambient_moans`, so
//! their `Next(1000)` rolls are not core draws. The ONE draw the core
//! itself makes is the bash's graveyard gate `Next(60)`
//! (`NPC.cs:60691`, W4-g4 lane 15): the sim pre-stamps
//! `Npc::target_zone_graveyard` and the core threads the caller's
//! `UpdateNPCs` stream into the scan (the signature union). The
//! draw-bearing per-type arms — Nailhead's `Next(3)` (`NPC.cs:57834`) and
//! the shooter aim jitter `Next(-40, 41)` (`NPC.cs:59616-59617`) — belong
//! to kinds that are NO LONGER claimed (their arms are unported; see the
//! deferred list), so the census above holds for this set.
//!
//! Deferred per-type HEAD machines (documented, they sit BEFORE the core
//! in the C# and are out of this lane's scope): the GigaZapper 389's
//! `:59736-59756` zap cycle (`Next(3)` at the fire tick), the
//! MartianEngineer 386's `:59674-59733` turret-spawn search (the two
//! `Next` draws per probe), the officer 383's bubble block (the sim's
//! `martian_officer_bubble` seam owns it), the shooter families
//! (381/382/520/214/215/216/409/411/424/426/350/111 — their machines own
//! `ai[1]`/`ai[2]`), the Selenian 419's `:57365-57429` roll and the
//! Drakomire 415's `:57432-57498` rider-spawn cycle (`Next(10)` +
//! the 20-dust `NextFloat` rolls). Their kinds are NOT claimed here.
//!
//! W2 c0085 F1 — `claims()` was narrowed to the truly-generic walkers.
//! These kinds were REMOVED because their per-type arms inside
//! `AI_003_Fighters` are NOT ported, so claiming them ran a plain walker
//! in place of the real machine. Until those arms land they ride the
//! kind match's `_ => {}` (inert), NOT this core:
//!
//! - head / early-body: Psycho 466 `:56541-56575` (statue alpha +
//!   return), Creature from the Deep 461 `:56612-56693` (wet swim),
//!   Granite Golem 482 `:56897-56933` (i-frame wind-up), Medusa 480
//!   `:57002-57134` (petrify), Nailhead 463 `:57828-57894` (`Next(3)`
//!   + the 498 volley), Butcher 460 `:57897-57905` (per-tick
//!   knockBackResist), The Possessed 469 `:57908-57957` (wall-dash),
//!   Fritz 462 `:57960-57990`, Gnome 624 `:56503-56538` (turn to stone),
//!   Zombie Merman 586 `:56696-56823`, Chaos Elemental 120 `:57712-57742`
//!   (`num57 = 180` + the `ai[3] == -120` warp).
//! - mid-body: Ice Golem 243 `:59592-59630` (`Next(3)` + 257 shots),
//!   Eyezor 251 `:59631-59673` (aim jitter + shots), the five spider
//!   walk forms 163/164/236/239/530 `:59560-59589` (walk→wall
//!   Transform).
//! - the `:59759-60493` shooter block: Skeleton Archer 110, Paladin 290,
//!   Skeleton Sniper 291, Tactical Skeleton 292, the Bone Throwing
//!   Skeletons 449-452, Dr. Man Fly 468, Greek Skeleton 481.
//! - per-type arms around the ladder / scan tail (audit 4 p00361): Clown
//!   109 `:60494-60524` (`ai[2]` grenade `Next(5)`/`Next(3,8)`/`Next(-8,-5)`
//!   + NPC 378 spawn), MushiLadybug 258 `:59118-59146` (airborne
//!   `TargetClosest` + 0.95/±0.1 steer cap ±5; grounded CanHit hop -7),
//!   BoneLee 287 `:60957-60967` (150x50 dash 8*direction/-4 + rising
//!   x1.2/x1.1 boost).
//!
//! The remaining claimed kinds have NO per-type arm beyond the shared
//! ladder (`npc_ai3_speeds`) and the scan (`npc_ai_fighter_scan`).
//!
//! Co-lane note: the g4 lane owns the full per-type fighter census and
//! the g8 lane the kind wiring; this core is the shared seam both read —
//! the claimed set below is the kinds whose C# path is ONLY the shared
//! phases (no per-type machine arm, no `ai[1]`/`ai[2]`-owning head arm).

use crate::npc::{Npc, NpcKind};
use tr_core::{World, TILE_PX};

/// The plain-walker set the shared core claims on the aiStyle-3 axis:
/// every kind whose C# path in `AI_003_Fighters` is ONLY the shared head
/// flip, the chase/despawn arms, the `num107` ladder and the scan tail —
/// i.e. no per-type machine arm. The zombie family keeps its own
/// `update_zombie` fold (byte-identical phases, S1-D-3z); the frost
/// siblings 338-352 keep `npc_ai_frost_mob`'s machines (the ladder
/// declines them); the martian head-arm kinds (383/386/389) are not
/// claimed (their machines are the deferred head arms above). The kinds
/// with an unported per-type arm
/// (Medusa, Granite Golem, Psycho, The Possessed, Nailhead, Fritz,
/// Butcher, Dr. Man Fly, Greek Skeleton, the shooters, the spiders, …)
/// are EXCLUDED until those arms land — see the module header's W2 c0085
/// F1 list (the correctness fix for the old over-wide claim).
pub(crate) fn claims(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::Skeleton
            | NpcKind::UndeadMiner
            | NpcKind::GoblinThief
            | NpcKind::GoblinWarrior
            | NpcKind::GoblinPeon
            | NpcKind::PirateDeckhand
            | NpcKind::PirateCaptainsMate
            | NpcKind::GrayGrunt
            | NpcKind::Scutlix
            | NpcKind::VortexSoldier
            | NpcKind::SolarSpearman
            | NpcKind::Scarecrow1
            | NpcKind::Scarecrow2
            | NpcKind::Scarecrow3
            | NpcKind::Scarecrow4
            | NpcKind::Scarecrow5
            | NpcKind::Scarecrow6
            | NpcKind::Scarecrow7
            | NpcKind::Scarecrow8
            | NpcKind::Scarecrow9
            | NpcKind::Scarecrow10
            | NpcKind::Splinterling
            // W2 c0085 F1 — the remaining roster, narrowed to kinds whose
            // C# path is only the generic fighter. The per-type-arm kinds
            // (the spiders 163/164/236/239/530, the shooters, Medusa, the
            // Golem, Psycho, Possessed, Nailhead, Fritz, DrManFly,
            // GreekSkeleton, IceGolem, Eyezor, Gnome, ZombieMerman,
            // ChaosElemental, CreatureFromTheDeep, the Bone Throwers) are
            // NO LONGER claimed — see the module header's F1 list. (This
            // includes NpcKind::DesertScorpionWalk and the other style-40
            // walk forms named by the anchors canary; their per-type arms
            // are unported.)
            | NpcKind::PossessedArmor
            | NpcKind::AngryBones
            | NpcKind::Werewolf
            | NpcKind::GoblinScout
            | NpcKind::ArmoredSkeleton
            | NpcKind::CrimsonBunny
            | NpcKind::SeaSnail
            | NpcKind::CochinealBeetle
            | NpcKind::BlueArmoredBones
            | NpcKind::BlueArmoredBonesMace
            | NpcKind::BlueArmoredBonesNoPants
            | NpcKind::BlueArmoredBonesSword
            | NpcKind::HellArmoredBones
            | NpcKind::HellArmoredBonesMace
            | NpcKind::HellArmoredBonesSpikeShield
            | NpcKind::HellArmoredBonesSword
            | NpcKind::RustyArmoredBonesAxe
            | NpcKind::RustyArmoredBonesFlail
            | NpcKind::RustyArmoredBonesSword
            | NpcKind::RustyArmoredBonesSwordNoArmor
            | NpcKind::ZombieMushroom
            | NpcKind::ZombieMushroomHat
            | NpcKind::CrimsonPenguin
    )
}

/// A02-0004 — the aiStyle-3 kinds that have NO ported per-type arm of
/// `AI_003_Fighters` (`NPC.cs:56496-61035`) and are not in `claims()`:
/// they used to fall through the style axis into the kind match's
/// `_ => {}` tail (frozen statues — no walk, chase, attack or turn).
/// Until their per-type arms land they ride the shared fighter core (the
/// generic walker: chase/despawn, the velocity ladder — `npc_ai3_speeds`
/// already carries their cap rows — the obstacle scan and the collision
/// integration); the kind match's `_ if self.kind.ai_style() == 3` tail
/// arm below keeps every aiStyle-3 kind out of the no-op.
///
/// The roster is `{ ai_style() == 3 } - claims() - the explicit style-axis
/// guards` (Paladin 290, SkeletonSniper 291, TacticalSkeleton 292,
/// SkeletonCommando 293, the five spider walk forms 163/164/236/239/530,
/// Lihzahrd 198 / LihzahrdCrawler 199) `- the kinds with their own arm in
/// update_kind_ai` (zombie family, frost, martians, shooters, ...).
/// A02-0005 (audit 5 c0316) — the per-type arms of `AI_003_Fighters` now
/// ported into `fighter_core_step` in C# order:
/// - `fighter_pre_chase_arms` (`:56541-58013`, before the chase gate):
///   Psycho 466 statue alpha, Granite Golem 482 i-frame wind-up,
///   Nailhead 463 498 volley, Butcher 460 per-tick knockBackResist,
///   The Possessed 469 wall dash, Fritz 462 counter-drift kick;
/// - `fighter_post_ladder_arms` (`:59118-59673`, after the ladder):
///   Mushi Ladybug 258 steer/hop, Ice Golem 243 257 shots, Eyezor 251
///   83 shots;
/// - BoneLee 287's 150x50 dash + rising boost live in
///   `npc_ai_fighter_scan` (`:60957-60967`, already ported).
///
/// STILL on the generic walker (unported per-type arms): Clown 109
/// grenade (needs the NPC pool for `AnyNPCs(378)`), Medusa 480 petrify
/// (needs a player-buff request channel), the `:59759-60493` shooter
/// block (110/449-452/468/481/498-506), Gnome 624 turn-to-stone,
/// Creature from the Deep 461, Zombie Merman 586, Chaos Elemental 120
/// warp/dust.
pub(crate) fn fallback_fighter(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::AngryBonesBig
            | NpcKind::AngryBonesBigHelmet
            | NpcKind::AngryBonesBigMuscle
            | NpcKind::AnomuraFungus
            | NpcKind::ArmedTorchZombie
            | NpcKind::ArmoredViking
            | NpcKind::BoneLee
            | NpcKind::BoneThrowingSkeleton
            | NpcKind::BoneThrowingSkeleton2
            | NpcKind::BoneThrowingSkeleton3
            | NpcKind::BoneThrowingSkeleton4
            | NpcKind::Butcher
            | NpcKind::ChaosElemental
            | NpcKind::Clown
            | NpcKind::CorruptBunny
            | NpcKind::CorruptPenguin
            | NpcKind::Crab
            | NpcKind::Crawdad
            | NpcKind::Crawdad2
            | NpcKind::CreatureFromTheDeep
            | NpcKind::CyanBeetle
            | NpcKind::DemonTaxCollector
            | NpcKind::DesertBeast
            | NpcKind::DesertGhoul
            | NpcKind::DesertGhoulCorruption
            | NpcKind::DesertGhoulCrimson
            | NpcKind::DesertGhoulHallow
            | NpcKind::DesertLamiaDark
            | NpcKind::DesertLamiaLight
            | NpcKind::DrManFly
            | NpcKind::Eyezor
            | NpcKind::FaceMonster
            | NpcKind::Frankenstein
            | NpcKind::Fritz
            | NpcKind::GiantWalkingAntlion
            | NpcKind::Gnome
            | NpcKind::GraniteGolem
            | NpcKind::GreekSkeleton
            | NpcKind::HeadacheSkeleton
            | NpcKind::IceGolem
            | NpcKind::LacBeetle
            | NpcKind::LarvaeAntlion
            | NpcKind::MaggotZombie
            | NpcKind::Medusa
            | NpcKind::MisassembledSkeleton
            | NpcKind::MossZombie
            | NpcKind::MushiLadybug
            | NpcKind::Nailhead
            | NpcKind::Nymph
            | NpcKind::PantlessSkeleton
            | NpcKind::Psycho
            | NpcKind::RockGolem
            | NpcKind::Salamander
            | NpcKind::Salamander2
            | NpcKind::Salamander3
            | NpcKind::Salamander4
            | NpcKind::Salamander5
            | NpcKind::Salamander6
            | NpcKind::Salamander7
            | NpcKind::Salamander8
            | NpcKind::Salamander9
            | NpcKind::SkeletonAlien
            | NpcKind::SkeletonArcher
            | NpcKind::SkeletonAstonaut
            | NpcKind::SkeletonTopHat
            | NpcKind::SnowFlinx
            | NpcKind::SporeSkeleton
            | NpcKind::SwampThing
            | NpcKind::TheBride
            | NpcKind::ThePossessed
            | NpcKind::TorchZombie
            | NpcKind::UndeadViking
            | NpcKind::ZombieMerman
    )
}

/// One `AI_003_Fighters` tick for a claimed plain walker: the phases in
/// the C#'s order, then the port's gravity + collision integration.
/// `rng` is the caller's `UpdateNPCs` stream (the W4-g4 lane-15 union):
/// the only possible draw is the graveyard bash gate's `Next(60)`
/// (`NPC.cs:60691`); outside a graveyard the core is draw-free for the
/// narrowed claimed set (the module header's census).
pub(crate) fn fighter_core_step(
    npc: &mut Npc,
    world: &World,
    player: &crate::player::Player,
    rng: &mut tr_core::UnifiedRandom,
) {
    // `:56498-56501` — the head: the player's bottom edge exactly level
    // with the NPC's flips directionY up.
    crate::npc_ai_fighter_scan::fighter_head_direction_y(npc, player.y + player.height);
    // `:57693-57702` — flag5/flag6 init. flag6 (`vx == 0 && !justHit`) is
    // sampled HERE at the AI head, BEFORE the ladder/scan write vx.
    let flag6 = npc.vx == 0.0 && !npc.just_hit;
    // `:57703-57706` — the Lihzahrd 198 → LihzahrdCrawler 199 in-place
    // Transform (no return; `Main.netMode != 1` is the host path): the
    // rest of THIS tick runs as type 199 — flag8=false (`:57749`), the 199
    // ladder row (cap 4 / accel 0.1, `:58164-58197`) and the widened
    // obstacle probe (`:60647`). `transform_to_kind` is the port's
    // `Transform(199)` (SetDefaults subset, ai reset, bottom-anchored box
    // swap, TargetClosest, integer life share).
    if npc.kind == NpcKind::Lihzahrd
        && npc.buffs.net_mode != 1
        && (npc.hp as f64) <= (npc.max_hp as f64) * 0.55
    {
        npc.transform_to_kind(world, player, NpcKind::LihzahrdCrawler);
    }
    // `:57707-57710` — the Nutcracker 348 → 349 transform: 348 has no
    // claim here (the frost sibling owns it).
    let t = npc.kind.cs_id();
    let (w, h) = npc.size();
    // `:57711-57742` — num57: 60. The type-120 row (`num57 = 180` plus the
    // `ai[3] == -120` warp/dust block, `NPC.cs:57712-57742`) is NOT ported:
    // ChaosElemental (120) is no longer claimed here (the F1 narrowing
    // above), so the C# `if (this.type == 120) { num57 = 180; ... }` arm is
    // unreachable from this core — it rides the kind match's `_ => {}`.
    let num57 = 60.0f32;
    // `:57743-57752` — flag8 from the type gate (the scarecrows 305-309
    // and the Scutlix 391 fold false).
    let flag8 = crate::npc_ai_fighter_scan::fighter_flag8(t);
    // `:57797-57827` — the idle counter: the sim's pre-pass ticked it
    // (S1-E-21e); no re-tick here (the module header).
    // A02-0005 (audit 5 c0316) — the per-type arms that sit between the
    // head/flag8 and the chase gate in C# (`:56541-58013`). `Some(gravity_on)`
    // = the arm `return`ed from `AI()`: skip chase/ladder/scan and run the
    // post-AI integration only (the C# early-return shape).
    if let Some(gravity_on) = fighter_pre_chase_arms(npc, world, player, rng) {
        integrate_with_gravity(npc, world, gravity_on);
        return;
    }
    // `:58014` — the chase gate; `:58016-58046` the moan arms ride the
    // sim's PRE-SLOT head emitter (no draw HERE; its lists do name
    // claimed kinds — the module header's census).
    if npc.ai[3] < num57 && crate::npc_ai::fighters_not_discouraged(npc, world) {
        // `:58047` — the shared selection (the S1-D-3p candidate seam).
        let cand = crate::npc_target::session_candidate_for(player, npc.kind);
        crate::npc_target::target_closest(npc, world, &[cand], true, 3, 0);
        // `:58047` — no `spriteDirection` write on the chase tick:
        // `SetTargetTrackingValues` (`:77744-77780`) touches only
        // direction/directionY/targetRect/netUpdate; the display flip rides
        // FindFrame's own grounded write (`:68649-68656`).
        // `:58048-58051` — the directionY refresh.
        if npc.direction_y > 0 && player.center().1 <= npc.y + h {
            npc.direction_y = -1;
        }
    } else if !(npc.ai[2] > 0.0) || !can_be_busy_with_action(t) {
        // `:58053-58080` — the discouraged arm.
        // `:58055-58058` — the daytime flee-despawn (624/631 exempt;
        // neither is claimed).
        // `Main.IsItDay()` (`Main.cs:64539-64546`) is `dayTime` gated by
        // `if (remixWorld) return false;` — so a remix world never arms
        // the flee-despawn, even at midday above the surface.
        // The C# divides in f32 then widens (`(double)(position.Y / 16f)`,
        // `NPC.cs:58055`) — keep the f32 divide before the f64 compare.
        if world.day_time
            && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
            && ((npc.y / 16.0) as f64) < world.world_surface
            && t != 624
            && t != 631
        {
            npc.encourage_despawn(10);
        }
        // `:58059-58075` — the wander-flip: grounded and stopped, ai[0]
        // advances and flips the direction every 2 ticks; motion resets.
        if npc.vx == 0.0 {
            if npc.vy == 0.0 {
                npc.ai[0] += 1.0;
                if npc.ai[0] >= 2.0 {
                    npc.facing = -npc.facing;
                    npc.sprite_dir = npc.facing;
                    npc.ai[0] = 0.0;
                }
            }
        } else {
            npc.ai[0] = 0.0;
        }
        // `:58076-58079` — a zero direction snaps to +1.
        if npc.facing == 0 {
            npc.facing = 1;
        }
    }
    // `:58284-59050` — the velocity ladder runs EVERY tick in the C#
    // (outside the chase/despawn if-chain): a discouraged fighter still
    // walks at its row's cap in the wander direction. The claimed set is
    // all ladder-named types; a declined id (none today) keeps its
    // current velocity — the C# has no fallback write.
    let (pcx, pcy) = player.center();
    // A02-0004 — `:58322-58401`: the fallback roster's shooter-block ids
    // the ladder declines (110/449-452/468/481, no ported shooter machine)
    // keep walking at their `ai3_walk_speed` row (the shooters' default
    // 1f) instead of standing still — the `update_zombie` stand-in shape.
    // The claimed set is all ladder-named types and stays untouched.
    let mut hop_flag = match run_ladder(npc, world, pcx, pcy, player.dead) {
        Some(h) => h,
        None if fallback_fighter(npc.kind) => {
            npc.vx = npc.facing as f32 * npc.kind.ai3_walk_speed().unwrap_or(1.0);
            false
        }
        None => false,
    };
    // A02-0005 (audit 5 c0316) — the per-type arms after the velocity
    // ladder and before the obstacle scan (`:59118-59673`).
    fighter_post_ladder_arms(npc, world, player, rng, &mut hop_flag);
    // `:60525-60990` — the obstacle scan tail (the ground probe, the
    // step-up, the door bash, the jump ladder), at the C#'s position:
    // after the chase/ladder arms, BEFORE the integration.
    crate::npc_ai_fighter_scan::fighter_obstacle_scan_g(
        npc,
        world,
        rng,
        flag8,
        hop_flag,
        flag6,
        num57,
        player.center(),
    );
    integrate(npc, world, w, h);
}

/// `NPC.DespawnEncouragement_AIStyle3_Fighters_CanBeBusyWithAction`
/// (`NPC.cs:61027-61034`), verbatim: the listed types (and 520) return
/// true; every other type false. Among the claimed set the GrayGrunt 385
/// and the Scutlix 391 ARE listed — but their `ai[2]` action machines are
/// deferred (the module header), so `ai[2]` stays 0 and the discouraged
/// arm's `!(ai[2] > 0)` term still opens. The gate stays whole for the
/// census / the future per-type ports.
pub(crate) fn can_be_busy_with_action(t: u16) -> bool {
    matches!(
        t,
        110 | 111
            | 206
            | 216
            | 214
            | 215
            | 291
            | 292
            | 293
            | 350
            | 381
            | 382
            | 383
            | 385
            | 386
            | 389
            | 391
            | 469
            | 166
            | 466
            | 471
            | 411
            | 409
            | 424
            | 425
            | 426
            | 415
            | 419
            | 520
    )
}

/// The ladder run with the hop flag carried out (the `run_ai3_ladder`
/// shape, `npc_ai.rs:197`, plus `fx.hop_flag` — the scarecrow 305-309
/// arm's `flag` write, `NPC.cs:58525`, feeding the scan's ground-probe
/// gate `:60525`). Returns `None` when the ladder declines the type.
fn run_ladder(
    npc: &mut Npc,
    world: &World,
    target_x: f32,
    target_y: f32,
    target_dead: bool,
) -> Option<bool> {
    let (w, h) = npc.size();
    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
    let mut ctx = crate::npc_ai3_speeds::LadderCtx {
        npc_type: npc.kind.cs_id(),
        vx: npc.vx,
        vy: npc.vy,
        direction: npc.facing,
        sprite_direction: npc.sprite_dir,
        scale: npc.scale,
        life: npc.hp,
        life_max: npc.max_hp,
        ai2: npc.ai[2],
        ai3: npc.ai[3],
        center_x: cx,
        center_y: cy,
        gravity: npc.depth_gravity(world),
        target_center_x: target_x,
        target_center_y: target_y,
        target_dead,
        day_time: world.day_time,
        below_surface: (npc.y as f64) > world.world_surface * 16.0,
        // `:58995` — the charge-state reset reads strict `<`
        // (`position.Y < Main.worldSurface * 16.0`), not `!below_surface`.
        above_surface: (npc.y as f64) < world.world_surface * 16.0,
        can_hit_target: crate::projectile::can_hit(
            world, cx, cy, 1.0, 1.0, target_x, target_y, 1.0, 1.0,
        ),
        // A02-0010 / `NPC.cs:18209,18222,58266,58310` — the charge family
        // writes `damage = defDamage` (the POST-ScaleStats live damage),
        // not the Classic SetDefaults row.
        def_damage: npc
            .difficulty_damage
            .unwrap_or_else(|| npc.kind.contact_damage()),
        // `Main.expertMode` (`Main.cs:2899`): `Difficulty >= Expert`; the
        // `Main.Difficulty` `if (getGoodWorld) num++` bump (`:2905-2924`)
        // makes a Classic For-the-Worthy world Expert. Plus `Main.remixWorld`
        // (`World.seeds`' `SeedFlags::REMIX` bit) — the two world flags the
        // 181/489 ladder rows read (`NPC.cs:58287`, `:59044-59052`).
        expert: matches!(world.game_mode, 1 | 2)
            || world
                .seeds
                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        remix: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
    };
    let ((vx, vy), fx) = crate::npc_ai3_speeds::apply_ladder(&mut ctx)?;
    npc.vx = vx;
    npc.vy = vy;
    if let Some(v) = fx.ai2 {
        npc.ai[2] = v;
    }
    if let Some(v) = fx.ai3 {
        npc.ai[3] = v;
    }
    if let Some(v) = fx.damage {
        npc.damage_override = Some(v);
    }
    Some(fx.hop_flag)
}

/// The `UpdateNPC` tail (`NPC.cs:91704-91732`): gravity + the ±0.005 X
/// deadband, then `UpdateCollision` (`NPC.cs:93805-93863`) — the ported
/// `integrate_town_collision` (walk-down-slopes, lava/water probe,
/// `DecideFallThroughPlatforms` incl. the aiStyle-3 `directionY == 1` arm,
/// `TileCollision` contact clamp, MoveWhileWet/Dry, MoveSlopesAndStairFall).
fn integrate(npc: &mut Npc, world: &World, _w: f32, _h: f32) {
    // I2-5 / A04: depth gravity + the full UpdateCollision port.
    integrate_with_gravity(npc, world, true);
}

/// The same tail with `gravity_on` — `false` mirrors the C# `noGravity`
/// arm (The Possessed 469 dash, `NPC.cs:57953`/`:57955`).
fn integrate_with_gravity(npc: &mut Npc, world: &World, gravity_on: bool) {
    npc.integrate_town_collision(world, gravity_on, None);
    // The world-bottom cull (the update_zombie convention).
    if npc.y > world.height as f32 * TILE_PX + 200.0 {
        npc.hp = 0;
    }
}

/// XNA `Vector2.Length()`: the f32 sum widened to f64 for the root.
fn vec_len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// XNA `Vector2.Normalize()` — UNGUARDED: a zero vector gives NaN (the
/// style87 `normalize_xna` precedent).
fn normalize_xna(x: f32, y: f32) -> (f32, f32) {
    let num = 1.0f32 / vec_len(x, y);
    (x * num, y * num)
}

/// The shared `TargetClosest()` (`NPC.cs:58047`) over the one session
/// player candidate.
fn target_closest_session(npc: &mut Npc, world: &World, player: &crate::player::Player) {
    let cand = crate::npc_target::session_candidate_for(player, npc.kind);
    crate::npc_target::target_closest(npc, world, &[cand], true, 3, 0);
}

/// `AI_003_Fighters` per-type arms between the head/flag8 and the chase
/// gate (`NPC.cs:56541-58013`), in C# order, for the fallback roster
/// whose branch is ported (A02-0005 / audit 5 c0316):
/// - Psycho 466 statue alpha (`:56541-56576`);
/// - Granite Golem 482 i-frame wind-up (`:56897-56935`);
/// - Nailhead 463 hit-triggered 498 volley (`:57828-57895`, host only);
/// - Butcher 460 per-tick `knockBackResist` (`:57897-57906`);
/// - The Possessed 469 wall-adjacent dash (`:57908-57958`);
/// - Fritz 462 grounded counter-drift kick (`:57960-57991`).
///
/// Returns `Some(gravity_on)` when the C# arm `return`s from `AI()` (skip
/// the chase/ladder/scan; the post-AI integration still runs — The
/// Possessed's dash sets `noGravity = true`, so its gravity is off).
///
/// NOT ported here (still on the generic walker, documented in the module
/// header): Gnome 624, Creature from the Deep 461, Zombie Merman 586,
/// Chaos Elemental 120 warp, Medusa 480 (needs a player-buff request
/// channel), Clown 109 (needs the NPC pool for `AnyNPCs(378)`) and the
/// `:59759-60493` shooter block.
fn fighter_pre_chase_arms(
    npc: &mut Npc,
    world: &World,
    player: &crate::player::Player,
    rng: &mut tr_core::UnifiedRandom,
) -> Option<bool> {
    let t = npc.kind.cs_id();
    let host = npc.buffs.net_mode != 1;
    // `:56541-56576` — Psycho 466 (statue alpha wind-down).
    if t == 466 {
        let num5: i32 = 200;
        if npc.ai[2] == 0.0 {
            npc.alpha = num5 as u8;
            target_closest_session(npc, world, player);
            let (cx, cy) = npc.center();
            let (pcx, pcy) = player.center();
            if !player.dead && vec_len(pcx - cx, pcy - cy) < 170.0 {
                npc.ai[2] = -16.0;
            }
            if npc.vx != 0.0 || npc.vy < 0.0 || npc.vy > 2.0 || npc.just_hit {
                npc.ai[2] = -16.0;
            }
            return Some(true);
        }
        if npc.ai[2] < 0.0 {
            if npc.alpha > 0 {
                // `alpha -= num5 / 16` — INTEGER division (200 / 16 = 12).
                let a = npc.alpha as i32 - num5 / 16;
                npc.alpha = if a < 0 { 0 } else { a as u8 };
            }
            npc.ai[2] += 1.0;
            if npc.ai[2] == 0.0 {
                npc.ai[2] = 1.0;
                npc.vx = (npc.facing * 2) as f32;
            }
            return Some(true);
        }
        npc.alpha = 0;
    }
    // `:56897-56935` — Granite Golem 482 (i-frame wind-up).
    if t == 482 {
        let num15 = 300.0f32;
        let num16 = 120.0f32;
        npc.dont_take_damage = false;
        if npc.ai[2] < 0.0 {
            npc.dont_take_damage = true;
            npc.ai[2] += 1.0;
            npc.vx *= 0.9;
            if (npc.vx.abs() as f64) < 0.001 {
                npc.vx = 0.001 * npc.facing as f32;
            }
            if npc.vy.abs() > 1.0 {
                npc.ai[2] += 10.0;
            }
            if npc.ai[2] >= 0.0 {
                npc.net_update = true;
                npc.vx += npc.facing as f32 * 0.3;
            }
            return Some(true);
        }
        if npc.ai[2] < num15 {
            if npc.just_hit {
                npc.ai[2] += 15.0;
            }
            npc.ai[2] += 1.0;
        } else if npc.vy == 0.0 {
            npc.ai[2] = -num16;
            npc.net_update = true;
        }
    }
    // `:57828-57895` — Nailhead 463 (`Main.netMode != 1`): the hit-triggered
    // 498 volley. The C# gathers the live players that `CanHitLine` sees
    // (up to `num67`, shuffled when more than one); the port's core carries
    // the one session player (the `session_candidate_for` stand-in), so the
    // array holds it when its box is in line of sight and the shuffle is a
    // no-op.
    if t == 463 && host {
        if npc.local_ai[3] > 0.0 {
            npc.local_ai[3] -= 1.0;
        }
        if npc.just_hit && npc.local_ai[3] <= 0.0 && rng.next_max(3) == 0 {
            npc.local_ai[3] = 30.0;
            let num67 = rng.next_range(3, 6);
            let (w, h) = npc.size();
            let mut num68: i32 = 0;
            if !player.dead
                && crate::projectile::can_hit_line(
                    world,
                    npc.x,
                    npc.y,
                    w,
                    h,
                    player.x,
                    player.y,
                    player.width,
                    player.height,
                )
            {
                num68 = 1;
            }
            let (cx, cy) = npc.center();
            let (pcx, pcy) = player.center();
            let mut v20 = (-1.0f32, -1.0f32);
            if num68 > 0 {
                let (nx, ny) = normalize_xna(pcx - cx, pcy - cy);
                v20 = (v20.0 + nx, v20.1 + ny);
            }
            let v20 = normalize_xna(v20.0, v20.1);
            let dmg =
                crate::npc_ai_style37::attack_damage_for_projectiles(npc.difficulty, 15.0, 25.0);
            let shoot_y = npc.y + (w as i32 / 4) as f32;
            for _ in 0..num67 {
                let num76 = rng.next_range(8, 13) as f32;
                let mut v22 = normalize_xna(
                    rng.next_range(-100, 101) as f32,
                    rng.next_range(-100, 101) as f32,
                );
                if num68 > 0 {
                    v22 = normalize_xna(v22.0 + v20.0, v22.1 + v20.1);
                }
                v22 = (v22.0 * num76, v22.1 * num76);
                if num68 > 0 {
                    num68 -= 1;
                    let (tx, ty) = normalize_xna(pcx - cx, pcy - cy);
                    v22 = (tx * num76, ty * num76);
                }
                npc.wants_hostile_shot
                    .push((498u16, cx, shoot_y, v22.0, v22.1, dmg));
            }
        }
    }
    // `:57897-57906` — Butcher 460: air/ground per-tick knockBackResist.
    if t == 460 {
        let gravity = npc.depth_gravity(world);
        npc.kb_resist_override = Some(if npc.vy < -gravity || npc.vy > gravity {
            0.0
        } else {
            crate::npc_scaling::knockback_scaled(0.25, npc.difficulty)
        });
    }
    // `:57908-57958` — The Possessed 469: the wall-adjacent dash. `flag11`
    // = a wall in the 3x3 tile window around Center (`wall > 0`).
    if t == 469 {
        npc.kb_resist_override = Some(if npc.ai[2] == 1.0 {
            0.0
        } else {
            crate::npc_scaling::knockback_scaled(0.45, npc.difficulty)
        });
        let (cx, cy) = npc.center();
        let (num77, num78) = ((cx as i32) / 16, (cy as i32) / 16);
        let mut flag11 = false;
        'tiles: for tx in (num77 - 1)..=(num77 + 1) {
            for ty in (num78 - 1)..=(num78 + 1) {
                if world.tile(tx, ty).is_some_and(|tile| tile.wall > 0) {
                    flag11 = true;
                    break 'tiles;
                }
            }
        }
        if npc.ai[2] == 0.0 && flag11 {
            if npc.vy == 0.0 {
                npc.vy = -4.6;
                npc.vx *= 1.3;
            } else if npc.vy > 0.0 && !player.dead {
                npc.ai[2] = 1.0;
            }
        }
        let (pcx, pcy) = player.center();
        if flag11
            && npc.ai[2] == 1.0
            && !player.dead
            && crate::projectile::can_hit(world, cx, cy, 1.0, 1.0, pcx, pcy, 1.0, 1.0)
        {
            let num81 = vec_len(pcx - cx, pcy - cy);
            let (nx, ny) = normalize_xna(pcx - cx, pcy - cy);
            let dx = nx * (4.5 + num81 / 300.0);
            let dy = ny * (4.5 + num81 / 300.0);
            npc.vx = (npc.vx * 29.0 + dx) / 30.0;
            npc.vy = (npc.vy * 29.0 + dy) / 30.0;
            npc.ai[2] = 1.0;
            // `noGravity = true; return;`
            return Some(false);
        }
        npc.ai[2] = 0.0;
    }
    // `:57960-57991` — Fritz 462: the 150x50 grounded counter-drift kick.
    if t == 462 && npc.vy == 0.0 {
        let (cx, cy) = npc.center();
        let (pcx, pcy) = player.center();
        if vec_len(pcx - cx, pcy - cy) < 150.0
            && npc.vx.abs() > 3.0
            && ((npc.vx < 0.0 && cx > pcx) || (npc.vx > 0.0 && cx < pcx))
        {
            npc.vx *= 1.75;
            npc.vy -= 4.5;
            if cy - pcy > 20.0 {
                npc.vy -= 0.5;
            }
            if cy - pcy > 40.0 {
                npc.vy -= 1.0;
            }
            if cy - pcy > 80.0 {
                npc.vy -= 1.5;
            }
            if cy - pcy > 100.0 {
                npc.vy -= 1.5;
            }
            if npc.vx.abs() > 7.0 {
                npc.vx = if npc.vx < 0.0 { -7.0 } else { 7.0 };
            }
        }
    }
    None
}

/// `AI_003_Fighters` per-type arms after the velocity ladder and before
/// the obstacle scan (`NPC.cs:59118-59673`), for the fallback roster
/// (A02-0005 / audit 5 c0316):
/// - Mushi Ladybug 258 airborne steer / grounded hop (`:59118-59146`);
/// - Ice Golem 243 `ai[2]` fire timer + aimed 257 (`:59592-59630`);
/// - Eyezor 251 `ai[2]` fire timer + aimed 83 (`:59631-59673`).
fn fighter_post_ladder_arms(
    npc: &mut Npc,
    world: &World,
    player: &crate::player::Player,
    rng: &mut tr_core::UnifiedRandom,
    hop_flag: &mut bool,
) {
    let t = npc.kind.cs_id();
    let host = npc.buffs.net_mode != 1;
    let (w, h) = npc.size();
    let (pcx, pcy) = player.center();
    // `:59118-59146` — Mushi Ladybug 258: the airborne steer / grounded hop.
    if t == 258 {
        if npc.vy != 0.0 {
            target_closest_session(npc, world, player);
            npc.sprite_dir = npc.facing;
            if pcx < npc.x && npc.vx > 0.0 {
                npc.vx *= 0.95;
            } else if pcx > npc.x + w && npc.vx < 0.0 {
                npc.vx *= 0.95;
            }
            if pcx < npc.x && npc.vx > -5.0 {
                npc.vx -= 0.1;
            } else if pcx > npc.x + w && npc.vx < 5.0 {
                npc.vx += 0.1;
            }
        } else if pcy + 50.0 < npc.y
            && crate::projectile::can_hit(
                world,
                npc.x,
                npc.y,
                w,
                h,
                player.x,
                player.y,
                player.width,
                player.height,
            )
        {
            *hop_flag = true;
            npc.vy = -7.0;
        }
    }
    // `:59592-59630` — Ice Golem 243: the `ai[2]` fire timer + aimed 257.
    if t == 243 {
        if npc.just_hit && rng.next_max(3) == 0 {
            npc.ai[2] -= rng.next_max(30) as f32;
        }
        if npc.ai[2] < 0.0 {
            npc.ai[2] = 0.0;
        }
        if npc.confused {
            npc.ai[2] = 0.0;
        }
        npc.ai[2] += 1.0;
        let mut num137 = rng.next_range(30, 900) as f32;
        num137 *= npc.hp as f32 / npc.max_hp as f32;
        num137 += 30.0;
        let (cx, cy) = npc.center();
        let aimed = (npc.facing > 0 && cx < pcx) || (npc.facing < 0 && cx > pcx);
        if host
            && npc.ai[2] >= num137
            && npc.vy == 0.0
            && !player.dead
            && !player.frozen
            && aimed
            && crate::projectile::can_hit(
                world,
                npc.x,
                npc.y,
                w,
                h,
                player.x,
                player.y,
                player.width,
                player.height,
            )
        {
            let mut sx = npc.x + w * 0.5 + 10.0 * npc.facing as f32;
            let sy = npc.y + 20.0;
            let mut ax = pcx - sx + rng.next_range(-40, 41) as f32;
            let mut ay = pcy - sy + rng.next_range(-40, 41) as f32;
            let num140 = vec_len(ax, ay);
            npc.net_update = true;
            ax *= 15.0 / num140;
            ay *= 15.0 / num140;
            sx += ax * 3.0;
            let sy2 = sy + ay * 3.0;
            npc.wants_hostile_shot.push((257u16, sx, sy2, ax, ay, 32));
            npc.ai[2] = 0.0;
        }
    }
    // `:59631-59673` — Eyezor 251: the `ai[2]` fire timer + aimed 83.
    if t == 251 {
        if npc.just_hit {
            npc.ai[2] -= rng.next_max(30) as f32;
        }
        if npc.ai[2] < 0.0 {
            npc.ai[2] = 0.0;
        }
        if npc.confused {
            npc.ai[2] = 0.0;
        }
        npc.ai[2] += 1.0;
        let mut num143 = rng.next_range(60, 1800) as f32;
        num143 *= npc.hp as f32 / npc.max_hp as f32;
        num143 += 15.0;
        let (cx, cy) = npc.center();
        let flag14 = crate::npc_ai_bat::global_firing_distance_check((cx, cy), (pcx, pcy));
        if host && npc.ai[2] >= num143 && npc.vy == 0.0 && !player.dead && !player.frozen {
            let aimed = (npc.facing > 0 && cx < pcx) || (npc.facing < 0 && cx > pcx);
            if aimed
                && flag14
                && crate::projectile::can_hit(
                    world,
                    npc.x,
                    npc.y,
                    w,
                    h,
                    player.x,
                    player.y,
                    player.width,
                    player.height,
                )
            {
                let mut sx = npc.x + w * 0.5 + 6.0 * npc.facing as f32;
                let mut sy = npc.y + 12.0;
                let mut ax = pcx - sx + rng.next_range(-40, 41) as f32;
                let mut ay = pcy - sy + rng.next_range(-30, 0) as f32;
                let num146 = vec_len(ax, ay);
                ax *= 15.0 / num146;
                ay *= 15.0 / num146;
                sx += ax * 3.0;
                sy += ay * 3.0;
                npc.wants_hostile_shot.push((83u16, sx, sy, ax, ay, 30));
            }
            npc.ai[2] = 0.0;
            npc.net_update = true;
        }
    }
}

/// The `AI_003_Fighters` per-type tail for the five spider walk forms
/// (`NPC.cs:59560-59590`): grounded (`velocity.Y == 0`) and not confused,
/// a walk form whose `localAI[1]` latch is 0 and whose wall-form hitbox
/// passes `NPCCanStickToWalls(num136)` + `TryMoveToTransformableSpaceInto`
/// queues `Transform(num136, 0, 0, 0, 0, withReposition: false)` and
/// re-stamps `localAI[1] = 12`; otherwise the walk types' own latch
/// decrements (`:59587-59590`). The move itself is the sim Transform
/// drain's bottom-centre resize (audit 4 c26178).
pub(crate) fn walk_crawler_tail(npc: &mut Npc, world: &World) {
    let target = match npc.kind {
        NpcKind::WallCreeper => NpcKind::WallCreeperWall,
        NpcKind::JungleCreeper => NpcKind::JungleCreeperWall,
        NpcKind::BlackRecluse => NpcKind::BlackRecluseWall,
        NpcKind::BloodCrawler => NpcKind::BloodCrawlerWall,
        NpcKind::DesertScorpionWalk => NpcKind::DesertScorpionWall,
        _ => return,
    };
    let mut transformed = false;
    if !npc.confused
        && npc.vy == 0.0
        && npc.local_ai[1] == 0.0
        && crate::npc_ai_style40::walk_can_stick_to_wall(npc, world, target)
    {
        npc.wants_transform = Some(target.cs_id() as i32);
        npc.local_ai[1] = 12.0;
        transformed = true;
    }
    if !transformed {
        npc.local_ai[1] = (npc.local_ai[1] - 1.0).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    //! W4-d22 — tests-as-code, WRITTEN NOT RUN (code-only mode). Each
    //! assertion pins a phase to its C# literal (`NPC.cs:56496-60993`).
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// A 64x64 world, dirt ground at row 30 (the fighter_scan tests' shape).
    fn ground() -> World {
        let mut w = World::new("t".into(), 64, 64);
        for x in 0..64 {
            for y in 30..64 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn skeleton_at(w: &World, tx: i32) -> Npc {
        let mut n = Npc::new(NpcKind::Skeleton, tx as f32 * TILE_PX, 440.0, 1, 0.0);
        n.facing = 1;
        n.sprite_dir = 1;
        n.on_ground = true;
        n
    }

    /// The claimed set: the plain walkers only — no shooter, no frost
    /// sibling, no zombie (its own fold), no martian head-arm kind.
    #[test]
    fn the_claim_set_is_the_plain_walker_family() {
        for k in [
            NpcKind::Skeleton,
            NpcKind::UndeadMiner,
            NpcKind::GoblinPeon,
            NpcKind::PirateDeckhand,
            NpcKind::GrayGrunt,
            NpcKind::Scutlix,
            NpcKind::VortexSoldier,
            NpcKind::SolarSpearman,
            NpcKind::Scarecrow1,
            NpcKind::Scarecrow10,
            NpcKind::Splinterling,
        ] {
            assert!(claims(k), "{k:?} is a plain walker");
        }
        for k in [
            NpcKind::Zombie,
            NpcKind::BloodZombie,
            NpcKind::GigaZapper,
            NpcKind::MartianEngineer,
            NpcKind::MartianOfficer,
            NpcKind::MartianWalker,
            NpcKind::BrainScrambler,
            NpcKind::RayGunner,
            NpcKind::PirateArcher,
            NpcKind::PirateCaptain,
            NpcKind::GoblinArcher,
            NpcKind::GoblinSummoner,
            NpcKind::VortexRifleman,
            NpcKind::StardustSoldier,
            NpcKind::StardustSpiderBig,
            NpcKind::SolarDrakomire,
            NpcKind::SolarSelenian,
            NpcKind::Predictor,
            NpcKind::Nutcracker,
            NpcKind::Krampus,
            NpcKind::Yeti,
            NpcKind::GingerbreadMan,
            NpcKind::ElfArcher,
            // audit 4 p00361: unported per-type arms (Clown 109 grenade,
            // MushiLadybug 258 steer/hop, BoneLee 287 dash) — not claimed.
            NpcKind::BoneLee,
            NpcKind::Clown,
            NpcKind::MushiLadybug,
        ] {
            assert!(!claims(k), "{k:?} keeps its own machine");
        }
    }

    /// A02-0004 — the generic-walker fallback roster: every roster kind
    /// has aiStyle 3 and is NOT claimed (disjoint from `claims()`); the
    /// roster covers 73 kinds of the 191-kind aiStyle-3 spine, so the
    /// kind dispatch's tail arm (`_ if ai_style() == 3`) is no longer a
    /// frozen `_ => {}` for any of them.
    #[test]
    fn a02_0004_fallback_roster_is_disjoint_from_claims() {
        let mut style3 = 0usize;
        let mut roster = 0usize;
        for v in 0..=u16::MAX {
            let Some(kind) = NpcKind::from_u16(v) else {
                continue;
            };
            if kind.ai_style() != 3 {
                assert!(!fallback_fighter(kind), "{kind:?} is not aiStyle 3");
                continue;
            }
            style3 += 1;
            if fallback_fighter(kind) {
                roster += 1;
                assert!(!claims(kind), "{kind:?}: claimed and fallback");
            }
        }
        assert_eq!(style3, 191, "the aiStyle-3 roster");
        assert_eq!(roster, 73, "the unclaimed aiStyle-3 fallback roster");
        for k in [
            NpcKind::Clown,
            NpcKind::Nymph,
            NpcKind::Medusa,
            NpcKind::Butcher,
            NpcKind::Psycho,
            NpcKind::Nailhead,
            NpcKind::SkeletonArcher,
            NpcKind::BoneLee,
            NpcKind::SnowFlinx,
            NpcKind::Salamander,
            NpcKind::Crawdad,
            NpcKind::ZombieMerman,
        ] {
            assert!(fallback_fighter(k), "{k:?} rides the shared fighter core");
        }
    }

    /// The chase arm (`NPC.cs:58014-58051` + the num83 ladder
    /// `:58284-58373`): a night-time skeleton accelerates toward the
    /// player at 0.07/tick toward the 1.5 cap (the scale row `:58373`
    /// multiplies by 1+(1-scale); scale 1 keeps 1.5).
    #[test]
    fn the_chase_arm_accelerates_on_the_num83_row() {
        let mut w = ground();
        w.day_time = false;
        let mut n = skeleton_at(&w, 20);
        let mut p = crate::player::Player::spawn(&w);
        p.x = 30.0 * TILE_PX;
        p.y = 440.0 - crate::player::HEIGHT;
        p.dead = false;
        fighter_core_step(&mut n, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(n.facing, 1, "the player is to the right");
        assert!((n.vx - 0.07).abs() < 1e-6, "one 0.07 accel step: {}", n.vx);
        for _ in 0..100 {
            fighter_core_step(&mut n, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        }
        assert!(n.vx <= 1.5 + 1e-6, "the num83 cap: {}", n.vx);
    }

    /// The discouraged arm (`NPC.cs:58053-58080`): a day-above-surface
    /// skeleton takes EncourageDespawn(10) and the wander-flip counter
    /// advances while the body is parked (vx 0, grounded). The ladder
    /// accelerates it away on the next tick (the C# runs the ladder
    /// outside the chase chain) — the flip itself fires on the 2-tick
    /// boundary, pinned here on the counter arithmetic the arm writes.
    #[test]
    fn the_discouraged_arm_wanders_and_encourages_despawn() {
        let mut w = ground();
        w.day_time = true;
        w.world_surface = 40.0; // the skeleton at y 440 (row 27) is above
        let mut n = skeleton_at(&w, 20);
        n.vx = 0.0;
        n.vy = 0.0;
        let mut p = crate::player::Player::spawn(&w);
        p.x = 30.0 * TILE_PX;
        p.y = 440.0 - crate::player::HEIGHT;
        fighter_core_step(&mut n, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert!(n.despawn_timer >= 0, "EncourageDespawn(10) armed");
        assert_eq!(n.ai[0], 1.0, "the idle counter advances (parked)");
        assert_eq!(n.facing, 1, "no flip yet");
        // The 2-tick boundary: re-park the body (the ladder walked it)
        // and step again — ai[0] reaches 2, the direction flips + resets.
        n.vx = 0.0;
        n.vy = 0.0;
        fighter_core_step(&mut n, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(n.facing, -1, "the 2-tick flip");
        assert_eq!(n.ai[0], 0.0, "the counter resets");
    }

    /// `NPC.cs:58055` + `Main.cs:64539-64546` — the flee-despawn gates on
    /// `Main.IsItDay()`, which is `false` whenever `remixWorld` is set
    /// (`if (remixWorld) return false; return dayTime;`): a midday remix
    /// world above the surface must NOT call EncourageDespawn, while the
    /// non-remix control arms the 10-tick timer.
    #[test]
    fn the_remix_world_is_not_day_for_the_flee_despawn() {
        let mut w = ground();
        w.day_time = true;
        w.world_surface = 40.0; // the skeleton at y 440 (row 27) is above
        w.seeds |= tr_core::seeds::SeedFlags::REMIX;
        let mut n = skeleton_at(&w, 20);
        n.vx = 0.0;
        n.vy = 0.0;
        let mut p = crate::player::Player::spawn(&w);
        p.x = 30.0 * TILE_PX;
        p.y = 440.0 - crate::player::HEIGHT;
        fighter_core_step(&mut n, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert!(
            n.despawn_timer < 0,
            "remix world: IsItDay() is false, EncourageDespawn must not run"
        );
        // The non-remix control: the same midday-above-surface fixture
        // arms the 10-tick flee timer (`:58055-58058`).
        let mut w2 = ground();
        w2.day_time = true;
        w2.world_surface = 40.0;
        let mut n2 = skeleton_at(&w2, 20);
        n2.vx = 0.0;
        n2.vy = 0.0;
        let mut p2 = crate::player::Player::spawn(&w2);
        p2.x = 30.0 * TILE_PX;
        p2.y = 440.0 - crate::player::HEIGHT;
        fighter_core_step(&mut n2, &w2, &p2, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(n2.despawn_timer, 10, "the day control arms EncourageDespawn(10)");
    }

    /// The core draws ZERO rand for the claimed set OUTSIDE a graveyard:
    /// the moan lists name none of the ids, the bash's Next(60)
    /// short-circuits on the false pre-stamp (the W4-g4 lane-15 wiring),
    /// the ladder/scan are draw-free. The stream-clone pin replays the
    /// untouched-stream contract through the union signature.
    #[test]
    fn the_core_is_draw_free_for_the_claimed_set() {
        let mut w = ground();
        w.day_time = false;
        let mut n = skeleton_at(&w, 20);
        let mut p = crate::player::Player::spawn(&w);
        p.x = 30.0 * TILE_PX;
        p.y = 440.0 - crate::player::HEIGHT;
        let before = (n.x, n.y, n.vx, n.vy, n.ai);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let pristine = rng.clone();
        fighter_core_step(&mut n, &w, &p, &mut rng);
        assert_ne!((n.x, n.vx), (before.0, before.2), "the machine moved");
        assert_eq!(rng, pristine, "outside a graveyard: zero draws (the census)");
    }

    /// W4-d22 reconcile — the graveyard gate rides the axis core too: a
    /// Skeleton (21, in flag24) bashing a door INSIDE the zone spends
    /// exactly one Next(60) on the caller stream (the W4-g4 lane-15
    /// contract through `fighter_core_step`). The fixture parks the
    /// skeleton at the door probe cell with the bash counter at 59.
    #[test]
    fn w4_d22_the_core_threads_the_graveyard_bash_draw() {
        let mut w = ground();
        w.day_time = false;
        // The door at the skeleton's ahead-probe cell: the skeleton is
        // 18x40 (kind.size), x = 319 → centre 328 + 15 = 343 → col 21;
        // the probe row (440 + 40 - 15)/16 = 29, the door at 28.
        let i = w.index(21, 28);
        w.tiles[i] = tr_core::tile::Tile { kind: 10, frame_x: 0, frame_y: 0, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.blood_moon = true;
        let mut n = skeleton_at(&w, 20);
        n.x = 319.0;
        n.vx = 1.0;
        n.ai[2] = 59.0;
        n.target_zone_graveyard = true;
        let mut p = crate::player::Player::spawn(&w);
        p.x = 30.0 * TILE_PX;
        p.y = 440.0 - crate::player::HEIGHT;
        // The live target: TargetClosest faces +1 (the player is right),
        // the num83 ladder accelerates vx 1.0 → 1.07 (under the 1.5 cap),
        // so the ahead probe stays on the door column and the bash fires.
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        let _ = mirror.next_max(60); // the ONE cited draw (:60691)
        fighter_core_step(&mut n, &w, &p, &mut rng);
        assert!(n.wants_door_bash.is_some(), "the bash fired");
        assert_eq!(rng, mirror, "exactly one Next(60) through the core");
    }

    /// `UpdateCollision` wall contact clamp (`NPC.cs:93805-93827` +
    /// `ApplyTileCollision`/`TileCollision` `Collision.cs:2406-2419` +
    /// `Collision_MoveWhileDry` `NPC.cs:93874-93891`): a fighter pushed
    /// into a solid wall stops flush at the tile edge (x = 22*16 - 18 =
    /// 334), not up to |vx| short of it; `TileCollision` returns the
    /// trimmed contact delta as the velocity (result.X = tile edge -
    /// (x + width) = 14), which the dry move integrates, and the
    /// `oldVelocity.X != velocity.X` test raises `collide_x`.
    #[test]
    fn the_integrate_tail_clamps_flush_to_the_wall() {
        let mut w = ground();
        for row in 27..=29 {
            let i = w.index(22, row);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut n = skeleton_at(&w, 20);
        n.vx = 20.0;
        let (width, height) = n.size();
        integrate(&mut n, &w, width, height);
        assert!((n.x - 334.0).abs() < 0.01, "flush at the wall: {}", n.x);
        assert_eq!(n.vx, 334.0 - 320.0, "the wall trims vx to the contact delta");
        assert!(n.collide_x, "the trimmed vx raises collide_x");
    }

    /// `CanBeBusyWithAction` (`NPC.cs:61027-61034`): the listed types
    /// true, the plain walkers false.
    #[test]
    fn the_busy_gate_pins_the_c_list() {
        for t in [110u16, 111, 216, 350, 381, 385, 391, 411, 425, 520] {
            assert!(can_be_busy_with_action(t), "type {t} is listed");
        }
        for t in [3u16, 21, 26, 27, 28, 44, 212, 305, 326, 429, 518] {
            assert!(!can_be_busy_with_action(t), "type {t} is not listed");
        }
    }

    fn fighter_of(kind: NpcKind, tx: i32) -> Npc {
        let mut n = Npc::new(kind, tx as f32 * TILE_PX, 440.0, 1, 0.0);
        n.facing = 1;
        n.sprite_dir = 1;
        n.on_ground = true;
        n
    }

    /// Audit 5 c0316 — the ported `AI_003_Fighters` per-type arms
    /// (`fighter_pre_chase_arms` / `fighter_post_ladder_arms`) for the
    /// fallback roster: each pins its C# side effect.
    #[test]
    fn a5_c0316_fighter_per_type_arms() {
        let mut w = ground();
        w.day_time = false;
        let mut p = crate::player::Player::spawn(&w);
        p.x = 30.0 * TILE_PX;
        p.y = 440.0 - crate::player::HEIGHT;
        p.dead = false;

        // Butcher 460 (`NPC.cs:57897-57906`): in the gravity band the scaled
        // 0.25 kb; outside it 0.
        let mut b = fighter_of(NpcKind::Butcher, 20);
        b.difficulty = 1.0;
        fighter_core_step(&mut b, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(b.kb_resist_override, Some(0.25), "grounded Butcher kb 0.25");
        let mut b2 = fighter_of(NpcKind::Butcher, 20);
        b2.difficulty = 1.0;
        b2.vy = 5.0;
        fighter_core_step(&mut b2, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(b2.kb_resist_override, Some(0.0), "airborne Butcher kb 0");

        // Fritz 462 (`:57960-57991`): the grounded close-range reverse kick.
        // NPC at tx 21 (centre ~345), player centre ~490 → dist < 150,
        // vx > 0 and cx < pcx.
        let mut f = fighter_of(NpcKind::Fritz, 21);
        f.vx = 4.0;
        f.vy = 0.0;
        fighter_core_step(&mut f, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert!((f.vx - 7.0).abs() < 1e-5, "Fritz 4.0 * 1.75 = 7.0 (cap): {}", f.vx);
        assert!(
            (f.vy - (-4.925)).abs() < 1e-4,
            "Fritz vertical kick -4.5 - 0.5 (33 > 20) + gravity 0.075: {}",
            f.vy
        );

        // Psycho 466 (`:56541-56576`): the statue alpha wind-down.
        let mut ps = fighter_of(NpcKind::Psycho, 20);
        ps.ai[2] = -2.0;
        ps.alpha = 5;
        ps.facing = 1;
        fighter_core_step(&mut ps, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(ps.alpha, 0, "alpha floors at 0 (5 - 200/16)");
        assert_eq!(ps.ai[2], -1.0, "ai[2] ticks toward 0");
        fighter_core_step(&mut ps, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(ps.ai[2], 1.0, "-1 + 1 == 0 latches 1");
        assert_eq!(ps.vx, 2.0, "vx = direction * 2");

        // Granite Golem 482 (`:56897-56935`): wind-up transition + i-frames.
        let mut g = fighter_of(NpcKind::GraniteGolem, 20);
        g.ai[2] = -1.0;
        g.dont_take_damage = false;
        g.vx = 0.0;
        g.vy = 0.0;
        g.just_hit = false;
        fighter_core_step(&mut g, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert!(g.dont_take_damage, "ai[2] < 0 is invulnerable");
        assert!(g.net_update, "reaching 0 flags netUpdate");
        assert!(
            (g.vx - 0.301).abs() < 1e-6,
            "vx = 0.001 floor then += direction * 0.3: {}",
            g.vx
        );
        let mut g2 = fighter_of(NpcKind::GraniteGolem, 20);
        g2.ai[2] = 0.0;
        g2.dont_take_damage = true;
        g2.just_hit = true;
        fighter_core_step(&mut g2, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert!(!g2.dont_take_damage, "dontTakeDamage = false in the wind-up branch");
        assert_eq!(g2.ai[2], 16.0, "justHit +15 then ++");

        // The Possessed 469 (`:57908-57958`): the wall-adjacent dash.
        let mut ww = ground();
        ww.day_time = false;
        // Center (329, 460) → tile window cols 19..21 rows 27..29; put a wall
        // at (20, 27).
        let wi = ww.index(20, 27);
        ww.tiles[wi].wall = 1;
        let mut t469 = fighter_of(NpcKind::ThePossessed, 20);
        t469.ai[2] = 1.0;
        t469.vy = 0.5;
        t469.vx = 0.0;
        fighter_core_step(&mut t469, &ww, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(t469.ai[2], 1.0, "the dash holds ai[2] = 1");
        assert_eq!(t469.kb_resist_override, Some(0.0), "dashing kb 0");
        assert!(t469.vx > 0.0, "steered toward the player: {}", t469.vx);
        // No wall in the window: the dash does not latch (ai[2] = 0).
        let mut t469b = fighter_of(NpcKind::ThePossessed, 25);
        t469b.ai[2] = 1.0;
        t469b.vy = 0.5;
        fighter_core_step(&mut t469b, &ww, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(t469b.ai[2], 0.0, "no wall → noGravity = false; ai[2] = 0");

        // Nailhead 463 (`:57828-57895`): the hit-triggered 498 volley.
        let mut seed = 0;
        while tr_core::UnifiedRandom::new(seed).next_max(3) != 0 {
            seed += 1;
        }
        let mut nl = fighter_of(NpcKind::Nailhead, 20);
        nl.just_hit = true;
        nl.local_ai[3] = 0.0;
        let mut rng = tr_core::UnifiedRandom::new(seed);
        fighter_core_step(&mut nl, &w, &p, &mut rng);
        assert_eq!(nl.local_ai[3], 30.0, "the 30-tick volley cooldown");
        let shots = nl.wants_hostile_shot.len();
        assert!((3..=5).contains(&shots), "Next(3,6) = 3..5 volleys: {shots}");
        let dmg = crate::npc_ai_style37::attack_damage_for_projectiles(nl.difficulty, 15.0, 25.0);
        for (kind, _, _, _, _, d) in &nl.wants_hostile_shot {
            assert_eq!(*kind, 498);
            assert_eq!(*d, dmg);
        }
        // Client (`Main.netMode != 1` gate): no latch, no volley, no draws.
        let mut nl_c = fighter_of(NpcKind::Nailhead, 20);
        nl_c.just_hit = true;
        nl_c.buffs.net_mode = 1;
        let mut rng_c = tr_core::UnifiedRandom::new(seed);
        let pristine = rng_c.clone();
        fighter_core_step(&mut nl_c, &w, &p, &mut rng_c);
        assert_eq!(nl_c.local_ai[3], 0.0, "client: no cooldown latch");
        assert!(nl_c.wants_hostile_shot.is_empty(), "client: no volley");
        assert_eq!(rng_c, pristine, "client: no draws");

        // Mushi Ladybug 258 (`:59118-59146`): the grounded hop when the
        // player centre is 50+ px above with clear LOS.
        let mut p_above = crate::player::Player::spawn(&w);
        p_above.x = 480.0;
        p_above.y = 100.0;
        p_above.dead = false;
        let mut mu = fighter_of(NpcKind::MushiLadybug, 20);
        let (_, mh) = mu.size();
        mu.y = 480.0 - mh; // bottom on the row-30 floor top
        mu.vx = 0.0;
        mu.vy = 0.0;
        fighter_core_step(&mut mu, &w, &p_above, &mut tr_core::UnifiedRandom::new(0));
        assert!(mu.vy < -6.0 && (mu.vy + 7.0).abs() < 1.0, "the -7 hop (+ gravity): {}", mu.vy);

        // Ice Golem 243 (`:59592-59630`): the ai[2] fire timer → aimed 257.
        let mut ig = fighter_of(NpcKind::IceGolem, 20);
        ig.ai[2] = 100000.0;
        ig.vy = 0.0;
        ig.facing = 1;
        fighter_core_step(&mut ig, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(ig.wants_hostile_shot.len(), 1, "one 257 shot");
        let (kind, _, _, _, _, dmg) = ig.wants_hostile_shot[0];
        assert_eq!(kind, 257);
        assert_eq!(dmg, 32);
        assert_eq!(ig.ai[2], 0.0, "the fire timer resets");
        let mut ig_c = fighter_of(NpcKind::IceGolem, 20);
        ig_c.ai[2] = 100000.0;
        ig_c.vy = 0.0;
        ig_c.facing = 1;
        ig_c.buffs.net_mode = 1;
        fighter_core_step(&mut ig_c, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert!(ig_c.wants_hostile_shot.is_empty(), "client: no 257 shot");

        // Eyezor 251 (`:59631-59673`): the ai[2] fire timer → aimed 83.
        let mut ez = fighter_of(NpcKind::Eyezor, 20);
        ez.ai[2] = 100000.0;
        ez.vy = 0.0;
        ez.facing = 1;
        fighter_core_step(&mut ez, &w, &p, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(ez.wants_hostile_shot.len(), 1, "one 83 shot");
        let (kind, _, _, _, _, dmg) = ez.wants_hostile_shot[0];
        assert_eq!(kind, 83);
        assert_eq!(dmg, 30);
        assert_eq!(ez.ai[2], 0.0, "the fire timer resets");
    }
}

