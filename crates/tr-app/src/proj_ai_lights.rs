//! The projectile AI-arm `Lighting.AddLight` sources, second wave (`S1-E-5`,
//! W4-e6).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:157-163`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-54`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:208-235`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the `ProjLight` chain
//! (`proj_lights.rs::proj_light`), the item family
//! (`entity_lights.rs::item_light`), the NPC family (`npc_lights.rs`) and the
//! Player family (`player_lights.rs`); the tile-anchor vocabulary is shared
//! from `entity_lights.rs` too.
//!
//! Ported here: the **second 40** of `Projectile.cs`'s 107 `Lighting.AddLight`
//! call sites (sites 68-107 in line order, `:55113`…`:80306`) — the AI-arm
//! lights OUTSIDE `ProjLight` (`:16153-16661`, the first wave's chain tail).
//! The first 67 sites are W4-c19's slice. Like the `ProjLight` chain, an arm
//! whose kind has no `proj_data` row is absent wholesale (no slot can carry
//! it), and no ported arm draws `Main.rand` — the feed is pure, so its
//! placement cannot move any stream.
//!
//! **Seal round (2026-11-21, the g18 research/366 §2 row-absence re-probe):**
//! the re-probe over every pushed lane tip found SIX of the 19 unrowed
//! kinds NOW ROWED — 435 MartianTurretBolt (W4-c11 `data.rs:1924`,
//! `Projectile.cs:5056-5063`), 576 NebulaLaser (W4-d11 `data.rs:2517`,
//! `:6258-6269`), 606 ScutlixLaser (W4-d8 `data.rs:1772` / W4-c14 `:1987`,
//! `:6530-6541`), 707 MonkStaffT3 (W4-d14 `data.rs:2664` / W4-d15 `:4066`,
//! `:7474-7490`), 708 MonkStaffT3_Alt (W4-d15 `:4072`, `:7491-7507`),
//! 709 MonkStaffT3_AltShot (W4-d15 `:4081`, `:7508-7520`). FOUR activate
//! here as new sub-ifs (435/576/606/709 — the d8-606 research/226 §5
//! contract template; e6's if-chain does not auto-activate like c19's
//! collector): each light is an unconditional self-centre `AddLight`,
//! RNG-free, so the feed stays pure and its signature unchanged. The
//! 707/708 lights ride the OWNER's centre (`player.Center`, AI_140
//! `:70577` / AI_142 `:70958` behind `!player.frozen`) — NOT the
//! projectile's — so they do not ride this pure feed: 707 is queued by
//! the AI_140 arm (`projectile.rs::ai_monk_staff` via `wants_ai_light`)
//! and 708 by `projectile_ai_dd2.rs::swing_t3_alt` (the rows are cited;
//! the feed carries no player slice). The rows stay
//! the lanes' to merge (keep-one — this branch copies NO rows); the arms
//! match `kind` directly, live the moment a slot can carry the kind.
//!
//! **Audit v2 (the row-absence correction):** THREE further kinds this
//! register had marked "no row" are rowed and now activate as new sub-ifs —
//! 467/468 CultistBossFireBall(+Clone) (`data.rs:4789`, the 40x40 aiStyle-1
//! rows) and 312 JackOLantern (`data.rs:7886`); each is an unconditional
//! self-centre `AddLight`, RNG-free, so the feed stays pure. The seal
//! round's 19-unrowed census therefore reads 19 − 9 = 10 still unrowed.
//!
//! Accounting: **37 ported sites / 40 light contributions, 3 absent**
//! (the 2 owner-centre seeds + the `:80306` rand gate; the 9 kinds
//! this register had marked unrowed were activated by A05 C0355 —
//! rows at `data.rs:8539/8538/8548/8549/8534/8532/8447/7977/7987`). Family headline: c19's sealed 63 covered / 4 absent (its
//! kind-group register; the phaseblade pair counts once there, twice in
//! the line census) + e6's 27 covered / 13 absent → the g18 bible §2
//! **89 covered / 18 absent of 107** merge-state census (63 + 20 + the
//! 9 now-rowed kinds; the site-granularity reconciliation — the 978
//! trio's unreachable third term and the 707/708 owner-centre seeds —
//! is recorded in ANALYSIS "The projectile AI-arm lights, second wave
//! — SEAL", the e6-side authority the g18 bible §5 names).
//!
//! **The site register (all 40, in line order):**
//!
//! * `:55113` — 436 BrainScramblerBolt (`AI_001`): `(int)Center/16`,
//!   (0.3, 1.1, 0.5). PORTED.
//! * `:55203` — 467 CultistBossFireBall (`AI_001`): `AddLight(Center, 1.1f,
//!   0.9f, 0.4f)`, unconditional at the type block's tail after
//!   the ai[1]/alpha/frame machine (the `Main.rand.Next(4)` dust below it is
//!   the dust lane's). The Vector2 overload truncates the quotient. PORTED
//!   (`data.rs:4789` rows 467/468 — the old "no row" claim was stale).
//! * `:55350` — 468 CultistBossFireBallClone (`AI_001`): `AddLight(Center,
//!   0.2f, 0.1f, 0.6f)`, same anchor and the same unconditional
//!   tail. PORTED (`data.rs:4789`).
//! * `:55517` — 634/635 NebulaBlaze1/2 (`AI_001`): `AddLight(Center, rgb2)`,
//!   rgb2 = (0.7, 0.1, 0.5) for 634 (`:55416`), (0.4, 0.6, 0.9) for 635
//!   (`:55427`). PORTED.
//! * `:55620` — 459 ChargedBlasterOrb (`AI_001`): `(int)Center/16`,
//!   (0.4, 0.85, 0.9). The `:55616-55619` box rewrite (`position = Center`,
//!   `width = height = (int)(22*scale)`, `Center = position`) keeps the
//!   centre invariant, so the slot's centre is the exact anchor. PORTED.
//! * `:55660` — 709 MonkStaffT3_AltShot: PORTED (seal round) — rowed by
//!   W4-d15 (`data.rs:4081`, `Projectile.cs:7508-7520`). `(int)Center/16`,
//!   (0.4, 0.85, 0.9), unconditional after the fade/frame machine (the
//!   459 twin colour).
//! * `:55701` — 442 ElectrosphereMissile (`AI_001`): `(int)Center/16`,
//!   (0.3, 0.45, 0.8), inside `if (alpha == 0)` AFTER the `localAI[1] >= 120`
//!   kill (`:55696`) — the port's `ai_electrosphere_missile` runs that
//!   kill in the sim, so the feed gates on `alpha == 0` only. PORTED.
//! * `:55732` — 440 LaserMachinegunLaser (`AI_001`'s 440/449/606 shared
//!   arm): `(int)Center/16`, (0.25, 0.4, 0.7) (A04-0039 — rowed at
//!   `data.rs:7971`). PORTED.
//! * `:55736` — 449 SaucerLaser (`AI_001`'s 440/449/606 shared arm):
//!   `(int)Center/16`, (0.7, 0.65, 0.3). PORTED.
//! * `:55740` — 606 ScutlixLaser: PORTED (seal round) — rowed by W4-d8
//!   (`data.rs:1772`) / W4-c14 (`:1987`), `Projectile.cs:6530-6541`. The
//!   shared arm's 606 sub-if: `AddLight(Center, 0.7, 0.3, 0.3)` — the
//!   Vector2 overload truncates the QUOTIENT (`XAnchor::Center`), NOT the
//!   coordinate-first form the 440/449 sub-ifs use (the d8 research/226
//!   §5 activation contract).
//! * `:55779` — 438 RayGunnerLaser (`AI_001`): `(int)Center/16`,
//!   (0.4, 0.1, 0.2). PORTED.
//! * `:55783` — 593 AncientDoomProjectile: `(int)Center/16`,
//!   (0.4, 0.1, 0.3). PORTED (A05 C0355 — the row exists at
//!   `data.rs:8539`; the old "no row" claim was stale).
//! * `:55806` — 592 MartianWalkerLaser: `(int)Center/16`,
//!   (0.15, 0.15, 0.4). PORTED (A05 C0355 — row at `data.rs:8538`).
//! * `:55880` — 435 MartianTurretBolt: PORTED (seal round) — rowed by
//!   W4-c11 (`data.rs:1924`, `Projectile.cs:5056-5063`; the c11
//!   research/284 §2 four-owner compose table names this site the ONE
//!   lights-family gap). `(int)Center/16`, (0.3, 0.8, 1.1),
//!   unconditional after the ai[1] Item12 latch / fade-40 / 3-tick
//!   4-frame machine (the f20 slice-E overlay owns those sim writes).
//! * `:55916` — 682 DD2LightningBugZap: `(int)Center/16`,
//!   (0.5, 0.2, 1.1). PORTED (A05 C0355 — row at `data.rs:8548`).
//! * `:55941` — 684 DD2SquireSonicBoom: `AddLight(Center, 1.1, 0.3, 0.4)`.
//!   PORTED (A05 C0355 — row at `data.rs:8549`).
//! * `:56086` — 350 Missile (`AI_001`): `(int)Center/16`, (0.9, 0.6, 0.2).
//!   PORTED.
//! * `:56120` — 325 FlamingWood (`AI_001`): `(int)Center/16`,
//!   (0.9, 0.6, 0.2). PORTED.
//! * `:57089` — 585 ClothiersCurse: `AddLight(Center, MagicAuraColor[54])`
//!   = (100, 4, 227)/255 (`NPCID.cs:4859`), quotient truncation. PORTED
//!   (A05 C0355 — row at `data.rs:8534`).
//! * `:57257` — 577 VortexLaser: `AddLight(Center, 0.1, 0.3, 0.4)`.
//!   PORTED (A05 C0355 — row at `data.rs:8532`).
//! * `:57261` — 576 NebulaLaser: PORTED (seal round) — rowed by W4-d11
//!   (`data.rs:2517`, `Projectile.cs:6258-6269`). `AddLight(Center,
//!   0.4, 0.2, 0.4)` — quotient truncation; the 5-dust trail that
//!   follows in the C# block is the dust lane's, skipped.
//! * `:57384` — 819 BloodArrow (`AI_001`'s else-if chain): `Center`,
//!   (0.3, 0.05, 0.05). PORTED.
//! * `:58149` — 312 JackOLantern (`AI_001`): `AddLight(Center, 0.6f, 0.4f,
//!   0.3f)`, quotient truncation, unconditional (the ai[0]/alpha writes
//!   above it are the AI's). PORTED
//!   (`data.rs:7886` rows 312 — the old "no row" claim was stale).
//! * `:59188` — 1094 PalworldMinionFoxsparks (`AI_026`): `Center`,
//!   (0.5, 0.3, 0.1). PORTED.
//! * `:59201` — 1113 PalworldMinionTrustyFoxsparks (`AI_026`): `Center`,
//!   (0.5, 0.3, 0.1). PORTED.
//! * `:62232` — 324 CursedSapling (`AI_026`'s frame chain):
//!   `(int)Center/16`, (0.9, 0.6, 0.2). PORTED (A05 C0355 — row at
//!   `data.rs:8447`).
//! * `:66141` — 613 StardustCellMinion (`AI_062`): `Center`,
//!   (0.2, 0.6, 0.7). PORTED.
//! * `:67306` — 445 LaserDrill (`AI_075`): `(int)Center/16`, the
//!   `localAI[0]/60` triangle-wave `Vector3.Lerp((0,1,0.7),(0,0.7,1),
//!   1-num12*2) * 0.5` colour, gated on `Distance(hand, Center) >= 5f`
//!   (`:67288`, block `:67276-67393`). PORTED and LIVE: the kind runs
//!   `projectile.rs::ai_laser_drill`, which advances the `localAI[0]++` /
//!   wrap-60 cycle (`:67283-67287`) and integrates `pos += vel` with no
//!   hand pin, so the gate reads a real hand distance and the colour reads
//!   the live cycle (the old `ai_drill` stand-in / dark-arm note is
//!   obsolete). The C# pins the drill to the hand at `AI_075`'s TAIL
//!   (`:68372`), AFTER this light and before `UpdatePosition`; the port
//!   omits that tail pin (a recorded live deviation, ANALYSIS — the light
//!   itself is live in both).
//! * `:67721` — 595 Arkhalis (`AI_075`): `AddLight(Center + velocity*3,
//!   0.8, 0.8, 0.8)` (quotient truncation of the lead point). PORTED
//!   (A05 C0355 — row at `data.rs:7977`; the lead needs `vel`, see
//!   [`proj_ai_lights_vel`]).
//! * `:67774` — 735 Terragrim (`AI_075`): the same lead anchor and
//!   (0.8, 0.8, 0.8). PORTED (A05 C0355 — row at `data.rs:7987`).
//! * `:69172`/`:69173` — 663 DD2FlameBurstTowerT1 (`AI_130`): the
//!   `Center` + `Bottom + (0,-10)` pair at (0.4, 0.2, 0.1). PORTED.
//! * `:69220`/`:69221` — 665 T2: the same pair `* 1.2f`. PORTED.
//! * `:69272`/`:69273` — 667 T3: the same pair `* 1.5f`. PORTED.
//! * `:70398` — 691/692/693 DD2ExplosiveTrapT1-3 (`AI_138`'s shared tail,
//!   after the sentry-backpack reposition): `Center`, (0.6, 0.5, 0.3).
//!   PORTED.
//! * `:70577` — 707 MonkStaffT3 (`AI_140`): rowed by W4-d14
//!   (`data.rs:2664`) / W4-d15 (`:4066`), but the anchor is the OWNER's
//!   centre (`player.Center`, `Main.player[this.owner]`), NOT the
//!   projectile's — so it does not ride this pure feed: the AI_140 arm
//!   queues it through `Projectile::wants_ai_light`
//!   (`projectile.rs::ai_monk_staff`, `[0.75, 0.9, 1.15]` at the truncated
//!   `player.Center` tile, unconditional after the dead-owner kill).
//! * `:70958` — 708 MonkStaffT3_Alt (`AI_142`): rowed by W4-d15
//!   (`:4072`); same owner-centre anchor, behind `!player.frozen`
//!   (`:70901`) — emitted by `projectile_ai_dd2.rs::swing_t3_alt` (the
//!   same `wants_ai_light` queue at `o.center` = `player.Center`).
//! * `:80306` — the lightning-liquid electrification scan
//!   (`SpawnLightningLiquidElectrificationParticles(int, int)`): the
//!   `Main.rand.Next(4) == 0` gate (`:80299`) draws on the projectile
//!   stream; the particle request has no port, the `AddLight(x, y, 1, 1, 1)`
//!   body is queued from the scan's `Next(4) == 0` branch
//!   (`projectile_ai_201_210.rs::spawn_lightning_liquid_electrification_draws`).
//!
//! The anchor forms are kept as distinct vocabulary because they are
//! distinct C# expressions: `(int)Center.X / 16` truncates the centre
//! coordinate BEFORE the divide ([`XAnchor::CenterTruncated`]); the
//! `AddLight(Vector2, …)` overload (`Lighting.cs:140-143`) truncates the
//! QUOTIENT (`(int)(v / 16f)`, [`XAnchor::Center`]). Truncation commutes
//! with division by a positive integer, so the two agree for every real
//! coordinate — `the_two_anchor_forms_agree_for_every_position` pins that
//! across a sweep (the same invariant the `ProjLight` chain's even-side
//! test relies on).

use glam::Vec2;

use crate::entity_lights::{tile_x, tile_y, XAnchor};
use crate::projectile::{
    BRAIN_SCRAMBLER, CHARGED_BLASTER_ORB, CULTIST_BOSS_FIRE_BALL, CULTIST_BOSS_FIRE_BALL_CLONE,
    ELECTROSPHERE_MISSILE, EXPLOSIVE_TRAP_1, EXPLOSIVE_TRAP_2, EXPLOSIVE_TRAP_3,
    FLAME_BURST_TOWER_1, FLAME_BURST_TOWER_2, FLAME_BURST_TOWER_3, FLAMING_WOOD, LASER_DRILL,
    MISSILE, NEBULA_BLAZE_1, NEBULA_BLAZE_2, RAY_GUNNER, SAUCER_LASER, STARDUST_CELL,
};

/// The AI-arm `AddLight` sources this projectile contributes for one frame,
/// in C# call order (the tower arms append two), or an empty list.
///
/// `pos`/`w`/`h` are the slot's pre-integration box (`old_position` — the
/// box the C# `AI()` sees before `UpdatePosition`'s `position += velocity`,
/// `Projectile.cs:16785`/`:20466`); `alpha` is `Projectile.alpha`
/// (the 442 gate); `local_ai0` is `localAI[0]` (the 445 colour cycle);
/// `hand` is the owner's `RotatedRelativePoint(MountedCenter)` — the 445
/// distance gate's anchor (`AI_075`'s `vector`, `Projectile.cs:67165`),
/// `None` when no owner player resolves (the C# reads `Main.player[owner]`
/// unconditionally; the port skips the arm, the `ai_drill` no-owner kill
/// precedent). Pure — no arm draws RNG and none mutates the slot, so the
/// feed's placement cannot move any stream.
pub(crate) fn proj_ai_lights(
    kind: u16,
    pos: Vec2,
    w: f32,
    h: f32,
    alpha: i32,
    local_ai0: f32,
    hand: Option<Vec2>,
) -> Vec<(i32, i32, [f32; 3])> {
    // Backward-compatible wrapper (no velocity): the 595/735 lead point
    // collapses to the centre. Callers pass the slot's velocity through
    // [`proj_ai_lights_vel`].
    proj_ai_lights_vel(kind, pos, Vec2::ZERO, w, h, alpha, local_ai0, hand)
}

/// [`proj_ai_lights`] with the slot's velocity: the 595/735 Arkhalis /
/// Terragrim arms anchor at `Center + velocity * 3f` (`:67720`/`:67773`).
pub(crate) fn proj_ai_lights_vel(
    kind: u16,
    pos: Vec2,
    vel: Vec2,
    w: f32,
    h: f32,
    alpha: i32,
    local_ai0: f32,
    hand: Option<Vec2>,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    let center = Vec2::new(pos.x + w * 0.5, pos.y + h * 0.5);
    // `AI_001`'s per-type arms, in source order.
    if kind == BRAIN_SCRAMBLER {
        // `:55113` — `AddLight((int)Center.X / 16, (int)Center.Y / 16,
        // 0.3f, 1.1f, 0.5f)`.
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.3, 1.1, 0.5],
        ));
    } else if kind == CULTIST_BOSS_FIRE_BALL || kind == CULTIST_BOSS_FIRE_BALL_CLONE {
        // `:55203` (467) — `AddLight(base.Center, 1.1f, 0.9f, 0.4f)`;
        // `:55350` (468) — `AddLight(base.Center, 0.2f, 0.1f, 0.6f)`. Both sit
        // at the type block's tail, unconditional after the ai[1]/alpha/frame
        // machine (the `Main.rand.Next(4)` dust that follows is the dust
        // lane's). The Vector2 overload truncates the QUOTIENT.
        let rgb = if kind == CULTIST_BOSS_FIRE_BALL {
            [1.1, 0.9, 0.4]
        } else {
            [0.2, 0.1, 0.6]
        };
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            rgb,
        ));
    } else if kind == NEBULA_BLAZE_1 || kind == NEBULA_BLAZE_2 {
        // `:55517` — `AddLight(base.Center, rgb2)`; rgb2 is the per-kind
        // head value (`:55416` / `:55427`), untouched by the arm's later
        // writes. The Vector2 overload truncates the quotient.
        let rgb = if kind == NEBULA_BLAZE_1 {
            [0.7, 0.1, 0.5]
        } else {
            [0.4, 0.6, 0.9]
        };
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            rgb,
        ));
    } else if kind == CHARGED_BLASTER_ORB || kind == 709 {
        // `:55620` — `(int)Center/16`, (0.4, 0.85, 0.9). The `:55616-55619`
        // box rewrite keeps the centre invariant (module docs).
        // `:55660` — the 709 MonkStaffT3_AltShot twin (seal round, rowed
        // by W4-d15 `data.rs:4081`): the same colour/anchor form,
        // unconditional after its fade/frame machine (`:55640-55659`).
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.4, 0.85, 0.9],
        ));
    } else if kind == ELECTROSPHERE_MISSILE {
        // `:55693-55701` — inside `if (alpha == 0)`, after the
        // `localAI[1] >= 120` kill (`:55696`; the sim's
        // `ai_electrosphere_missile` runs it): `(int)Center/16`,
        // (0.3, 0.45, 0.8).
        if alpha == 0 {
            out.push((
                tile_x(pos, w, XAnchor::CenterTruncated),
                tile_y(pos, h, XAnchor::CenterTruncated),
                [0.3, 0.45, 0.8],
            ));
        }
    } else if kind == 440 {
        // `:55730-55733` — the 440/449/606 shared arm's 440 sub-if:
        // `(int)Center/16`, (0.25, 0.4, 0.7). A04-0039: 440 is rowed at
        // `data.rs:7971` (LaserMachinegunLaser).
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.25, 0.4, 0.7],
        ));
    } else if kind == SAUCER_LASER {
        // `:55734-55737` — the 440/449/606 shared arm's 449 sub-if:
        // `(int)Center/16`, (0.7, 0.65, 0.3).
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.7, 0.65, 0.3],
        ));
    } else if kind == 606 {
        // `:55738-55741` — the same shared arm's 606 sub-if (seal round,
        // rowed by W4-d8 `data.rs:1772` / W4-c14 `:1987`, the research/226
        // §5 activation contract): `AddLight(base.Center, 0.7, 0.3, 0.3)`
        // — the Vector2 overload truncates the QUOTIENT, unlike the
        // 440/449 sub-ifs' coordinate-first form above.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.7, 0.3, 0.3],
        ));
    } else if kind == RAY_GUNNER {
        // `:55777-55780` — `(int)Center/16`, (0.4, 0.1, 0.2).
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.4, 0.1, 0.2],
        ));
    } else if kind == 593 {
        // `:55783` — 593 AncientDoomProjectile (A05 C0355): `(int)Center/16`,
        // (0.4, 0.1, 0.3), unconditional at the type block's head.
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.4, 0.1, 0.3],
        ));
    } else if kind == 592 {
        // `:55806` — 592 MartianWalkerLaser (A05 C0355): `(int)Center/16`,
        // (0.15, 0.15, 0.4), unconditional.
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.15, 0.15, 0.4],
        ));
    } else if kind == 435 {
        // `:55856-55880` — the 435 MartianTurretBolt block (seal round,
        // rowed by W4-c11 `data.rs:1924`, the research/284 §2 compose
        // table): `(int)Center/16`, (0.3, 0.8, 1.1), unconditional after
        // the ai[1] Item12 latch / fade-40 / 3-tick 4-frame machine (the
        // f20 slice-E overlay owns those sim writes; the light reads none
        // of them).
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.3, 0.8, 1.1],
        ));
    } else if kind == 682 {
        // `:55916` — 682 DD2LightningBugZap (A05 C0355): `(int)Center/16`,
        // (0.5, 0.2, 1.1), at the type block's tail.
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.5, 0.2, 1.1],
        ));
    } else if kind == 684 {
        // `:55941` — 684 DD2SquireSonicBoom (A05 C0355): `AddLight(Center,
        // 1.1, 0.3, 0.4)` — the Vector2 overload truncates the quotient.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [1.1, 0.3, 0.4],
        ));
    } else if kind == MISSILE || kind == FLAMING_WOOD {
        // `:56079-56086` (350) / `:56113-56120` (325) — the twin arms:
        // `(int)Center/16`, (0.9, 0.6, 0.2). The `alpha == 0` dust halves
        // (`:56087-56106` / `:56121-…`) draw `Main.rand` and are skipped;
        // the light itself is unconditional.
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.9, 0.6, 0.2],
        ));
    } else if kind == 585 {
        // `:57089` — 585 ClothiersCurse (A05 C0355): `AddLight(Center,
        // MagicAuraColor[54])`; `NPCID.Sets.MagicAuraColor[54]` =
        // `new Color(100, 4, 227, 127)` (`NPCID.cs:4859`), `.ToVector3()`
        // divides RGB by 255. Vector2 overload → quotient truncation.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [100.0 / 255.0, 4.0 / 255.0, 227.0 / 255.0],
        ));
    } else if kind == crate::projectile::BLOOD_ARROW {
        // `:57351-57384` — the 819 arm's tail: `AddLight(base.Center,
        // 0.3f, 0.05f, 0.05f)`. The dust arms above it are skipped.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.3, 0.05, 0.05],
        ));
    } else if kind == 577 {
        // `:57257` — 577 VortexLaser (A05 C0355): `AddLight(Center,
        // 0.1, 0.3, 0.4)` — quotient truncation, unconditional.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.1, 0.3, 0.4],
        ));
    } else if kind == 576 {
        // `:57261` — the 577/576 else-if pair's 576 arm (seal round,
        // rowed by W4-d11 `data.rs:2517`): `AddLight(base.Center,
        // 0.4, 0.2, 0.4)` — quotient truncation. The 5-dust trail below
        // it in the C# block is the dust lane's, skipped.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.4, 0.2, 0.4],
        ));
    } else if kind == 312 {
        // `:58149` — the 312 JackOLantern arm's tail: `AddLight(Center,
        // 0.6f, 0.4f, 0.3f)`, unconditional (the ai[0]/alpha
        // writes above it are the AI's), quotient truncation.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.6, 0.4, 0.3],
        ));
    } else if kind == 324 {
        // `:62232` — 324 CursedSapling (`AI_026`'s frame chain, A05 C0355):
        // `(int)Center/16`, (0.9, 0.6, 0.2), unconditional in its arm.
        out.push((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.9, 0.6, 0.2],
        ));
    }
    // `AI_026`'s foxsparks pair (`:59178-59201`): the light is
    // unconditional inside each type block (the dead-player flag clear
    // and the `timeLeft = 2` refresh are sim writes; `DoPalAppearEffect`
    // is the dust/visual arm, skipped).
    if kind == 1094 || kind == 1113 {
        // `:59188` (1094) / `:59201` (1113) — `AddLight(base.Center,
        // 0.5f, 0.3f, 0.1f)`.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.5, 0.3, 0.1],
        ));
    }
    if kind == STARDUST_CELL {
        // `AI_062`'s 613 arm (`:66131-66141`): `AddLight(base.Center,
        // 0.2f, 0.6f, 0.7f)` (`:66141`), unconditional inside the block.
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.2, 0.6, 0.7],
        ));
    }
    if kind == LASER_DRILL {
        // `AI_075`'s 445 arm (`:67276-67393`): the light sits inside
        // `if (Vector2.Distance(vector, base.Center) >= 5f)` (`:67288`),
        // `vector` = the owner's `RotatedRelativePoint(MountedCenter)`
        // (`:67165`). The colour is the `localAI[0]/60` triangle wave:
        // `num12 = localAI[0] / 60f; if (num12 > 0.5f) num12 = 1f - num12;`
        // (`:67290-67294`), then `Vector3.Lerp((0,1,0.7), (0,0.7,1),
        // 1f - num12 * 2f) * 0.5f` (`:67295-67297`). `Vector3.Lerp` is UNCLAMPED
        // (`value1 + (value2 - value1) * amount`); the `localAI[0]++` /
        // wrap-60 cycle (`:67283-67287`) runs in `projectile.rs::ai_laser_drill`,
        // so the slot carries the live cycle. The C# hand pin (`:68372`) runs
        // after the light (the port omits it — ANALYSIS). The
        // `>= 30f` `PlotTileLine` flood half (`:67298-67305`) is fed
        // draw-side (`draw.rs::laser_drill_light_cast`, c16145); the centre
        // `AddLight` above is the 870 precedent.
        if let Some(hand) = hand {
            if hand.distance(center) >= 5.0 {
                let mut num12 = local_ai0 / 60.0;
                if num12 > 0.5 {
                    num12 = 1.0 - num12;
                }
                let t = 1.0 - num12 * 2.0;
                let lerp = |a: f32, b: f32| a + (b - a) * t;
                out.push((
                    tile_x(pos, w, XAnchor::CenterTruncated),
                    tile_y(pos, h, XAnchor::CenterTruncated),
                    [
                        lerp(0.0, 0.0) * 0.5,
                        lerp(1.0, 0.7) * 0.5,
                        lerp(0.7, 1.0) * 0.5,
                    ],
                ));
            }
        }
    }
    // `AI_075`'s 595 Arkhalis / 735 Terragrim (`:67721`/`:67774`, A05 C0355):
    // `Vector2 vector20 = Center + velocity * 3f;
    // Lighting.AddLight(vector20, 0.8f, 0.8f, 0.8f);` — the Vector2 overload
    // truncates the quotient of the lead point.
    if kind == 595 || kind == 735 {
        let lead = center + vel * 3.0;
        out.push((
            (lead.x / 16.0) as i32,
            (lead.y / 16.0) as i32,
            [0.8, 0.8, 0.8],
        ));
    }
    // `AI_130_FlameBurstTower`'s per-tier pair (`:69120-69273`): each tier
    // appends TWO lights — `AddLight(base.Center, c)` then
    // `AddLight(base.Bottom + (0,-10), c)` — `c = (0.4,0.2,0.1)` scaled by
    // the tier (T1 ×1 `:69172-69173`, T2 ×1.2 `:69220-69221`, T3 ×1.5
    // `:69272-69273`). `base.Bottom` = `(position.X + width/2f,
    // position.Y + height)` (`Entity.cs`), the Vector2 overload truncates
    // the quotient per axis (`Lighting.cs:140-143`).
    if kind == FLAME_BURST_TOWER_1 || kind == FLAME_BURST_TOWER_2 || kind == FLAME_BURST_TOWER_3 {
        let mult = if kind == FLAME_BURST_TOWER_1 {
            1.0
        } else if kind == FLAME_BURST_TOWER_2 {
            1.2
        } else {
            1.5
        };
        let rgb = [0.4 * mult, 0.2 * mult, 0.1 * mult];
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            rgb,
        ));
        let bottom = Vec2::new(pos.x + w * 0.5, pos.y + h) + Vec2::new(0.0, -10.0);
        out.push(((bottom.x / 16.0) as i32, (bottom.y / 16.0) as i32, rgb));
    }
    // `AI_138_ExplosiveTrap`'s shared tail (`:70398`): after the
    // sentry-backpack reposition, `AddLight(base.Center, 0.6, 0.5, 0.3)`
    // for all three tiers (691/692/693).
    if kind == EXPLOSIVE_TRAP_1 || kind == EXPLOSIVE_TRAP_2 || kind == EXPLOSIVE_TRAP_3 {
        out.push((
            tile_x(pos, w, XAnchor::Center),
            tile_y(pos, h, XAnchor::Center),
            [0.6, 0.5, 0.3],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(kind: u16) -> Vec<(i32, i32, [f32; 3])> {
        proj_ai_lights(kind, Vec2::new(160.0, 176.0), 16.0, 16.0, 0, 0.0, None)
    }

    #[test]
    fn the_scrambler_bolt_truncates_the_centre_before_dividing() {
        // `:55113` — (0.3, 1.1, 0.5) at `(int)Center/16`. The 16x16 box at
        // (160, 176) centres on (168, 184) → (10, 11).
        let got = at(BRAIN_SCRAMBLER);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0], (10, 11, [0.3, 1.1, 0.5]));
    }

    #[test]
    fn the_nebula_blazes_take_their_head_colours() {
        // `:55416`/`:55427`/`:55517` — 634 (0.7, 0.1, 0.5), 635
        // (0.4, 0.6, 0.9), both at the quotient-truncated centre.
        assert_eq!(at(NEBULA_BLAZE_1)[0].2, [0.7, 0.1, 0.5]);
        assert_eq!(at(NEBULA_BLAZE_2)[0].2, [0.4, 0.6, 0.9]);
        assert_eq!(at(NEBULA_BLAZE_1)[0].0, 10);
    }

    #[test]
    fn the_charged_blaster_orb_lights_its_invariant_centre() {
        // `:55620` — (0.4, 0.85, 0.9); the box rewrite keeps the centre.
        assert_eq!(at(CHARGED_BLASTER_ORB)[0], (10, 11, [0.4, 0.85, 0.9]));
    }

    #[test]
    fn the_electrosphere_missile_gates_on_alpha_zero() {
        // `:55693-55701` — the light sits inside `if (alpha == 0)`.
        assert!(proj_ai_lights(
            ELECTROSPHERE_MISSILE,
            Vec2::new(160.0, 176.0),
            14.0,
            14.0,
            255,
            0.0,
            None,
        )
        .is_empty());
        let got = at(ELECTROSPHERE_MISSILE);
        assert_eq!(got[0].2, [0.3, 0.45, 0.8]);
    }

    #[test]
    fn the_saucer_laser_and_ray_gunner_keep_their_colours() {
        // `:55736` — 449 (0.7, 0.65, 0.3); `:55779` — 438 (0.4, 0.1, 0.2).
        assert_eq!(at(SAUCER_LASER)[0].2, [0.7, 0.65, 0.3]);
        assert_eq!(at(RAY_GUNNER)[0].2, [0.4, 0.1, 0.2]);
    }

    #[test]
    fn the_two_anchor_forms_agree_for_every_position() {
        // `(int)Center.X / 16` (the 436/459/442/449/438 arms) truncates the
        // centre coordinate BEFORE the divide; the `AddLight(Vector2, …)`
        // overload (the 634/635 arms) truncates the QUOTIENT
        // (`Lighting.cs:140-143`). The two are kept as distinct vocabulary
        // (they are distinct C# expressions), but truncation commutes with
        // division by a positive integer, so they agree for every real
        // coordinate — including negatives. Pin the agreement across a
        // sweep so a future anchor change cannot silently diverge them.
        for i in -40..40 {
            let px = i as f32 * 3.7 - 60.0;
            let py = i as f32 * 2.3 - 45.0;
            let pos = Vec2::new(px, py);
            let trunc = proj_ai_lights(BRAIN_SCRAMBLER, pos, 16.0, 16.0, 0, 0.0, None);
            let quot = proj_ai_lights(NEBULA_BLAZE_1, pos, 16.0, 16.0, 0, 0.0, None);
            let cx = px + 8.0;
            let cy = py + 8.0;
            assert_eq!((trunc[0].0, trunc[0].1), (cx as i32 / 16, cy as i32 / 16));
            assert_eq!(
                (quot[0].0, quot[0].1),
                ((cx / 16.0) as i32, (cy / 16.0) as i32)
            );
            assert_eq!((trunc[0].0, trunc[0].1), (quot[0].0, quot[0].1));
        }
    }

    #[test]
    fn the_missile_and_flaming_wood_share_the_orange_arm() {
        // `:56086` (350) / `:56120` (325) — (0.9, 0.6, 0.2) at
        // `(int)Center/16`, unconditional (the dust halves are skipped).
        assert_eq!(at(MISSILE)[0], (10, 11, [0.9, 0.6, 0.2]));
        assert_eq!(at(FLAMING_WOOD)[0], (10, 11, [0.9, 0.6, 0.2]));
    }

    #[test]
    fn the_blood_arrow_lights_its_centre_red() {
        // `:57384` — 819 `AddLight(Center, 0.3, 0.05, 0.05)`.
        assert_eq!(
            at(crate::projectile::BLOOD_ARROW)[0],
            (10, 11, [0.3, 0.05, 0.05])
        );
    }

    #[test]
    fn the_foxsparks_pair_lights_the_same_warm_colour() {
        // `:59188` (1094) / `:59201` (1113) — `AddLight(Center,
        // 0.5, 0.3, 0.1)`, unconditional inside each type block.
        assert_eq!(at(1094)[0], (10, 11, [0.5, 0.3, 0.1]));
        assert_eq!(at(1113)[0], (10, 11, [0.5, 0.3, 0.1]));
    }

    #[test]
    fn the_stardust_cell_lights_cyan() {
        // `:66141` — 613 `AddLight(Center, 0.2, 0.6, 0.7)`.
        assert_eq!(at(STARDUST_CELL)[0], (10, 11, [0.2, 0.6, 0.7]));
    }

    #[test]
    fn the_laser_drill_gates_on_the_hand_distance() {
        // `:67288` — the light needs `Distance(hand, Center) >= 5f`. The
        // 16x16 box centres on (168, 184).
        let pos = Vec2::new(160.0, 176.0);
        // No owner resolves → no light (the C# reads `Main.player[owner]`
        // unconditionally).
        assert!(proj_ai_lights(LASER_DRILL, pos, 16.0, 16.0, 0, 0.0, None).is_empty());
        // The hand on the centre → distance 0, the gate fails (pure gate
        // witness; the live 445 arm advances `localAI[0]` in
        // `projectile.rs::ai_laser_drill` and has no hand pin, so the live
        // centre is not pinned to the hand).
        let on_centre = Vec2::new(168.0, 184.0);
        assert!(
            proj_ai_lights(LASER_DRILL, pos, 16.0, 16.0, 0, 0.0, Some(on_centre)).is_empty()
        );
        // A hand 5+ px away passes the gate.
        let far = Vec2::new(168.0, 178.0); // distance 6
        let got = proj_ai_lights(LASER_DRILL, pos, 16.0, 16.0, 0, 0.0, Some(far));
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].0, got[0].1), (10, 11));
    }

    #[test]
    fn the_laser_drill_colour_is_the_local_ai0_triangle_wave() {
        // `:67290-67297` — num12 = localAI[0]/60, folded above 0.5, then
        // Lerp((0,1,0.7),(0,0.7,1), 1-num12*2) * 0.5. At localAI[0] == 0:
        // num12 = 0, t = 1 → the (0, 0.7, 1) end * 0.5 = (0, 0.35, 0.5).
        let pos = Vec2::new(160.0, 176.0);
        let far = Vec2::new(168.0, 178.0);
        let zero = proj_ai_lights(LASER_DRILL, pos, 16.0, 16.0, 0, 0.0, Some(far));
        assert_eq!(zero[0].2, [0.0, 0.35, 0.5]);
        // At localAI[0] == 30: num12 = 0.5, t = 0 → the (0, 1, 0.7) start
        // * 0.5 = (0, 0.5, 0.35).
        let mid = proj_ai_lights(LASER_DRILL, pos, 16.0, 16.0, 0, 30.0, Some(far));
        assert_eq!(mid[0].2, [0.0, 0.5, 0.35]);
        // At localAI[0] == 60 the C# wraps to 0 before the next tick; the
        // feed reads the slot verbatim (num12 = 1 → folded to 0 → t = 1),
        // the same colour as 0 — the triangle wave's symmetry.
        let end = proj_ai_lights(LASER_DRILL, pos, 16.0, 16.0, 0, 60.0, Some(far));
        assert_eq!(end[0].2, [0.0, 0.35, 0.5]);
    }

    #[test]
    fn the_flame_burst_towers_append_the_centre_bottom_pair() {
        // `:69172-69173` (T1 ×1), `:69220-69221` (T2 ×1.2),
        // `:69272-69273` (T3 ×1.5) — each tier appends the Centre light
        // then the Bottom+(0,-10) light, same colour. The 30x54 T1 box at
        // (160, 176): centre (175, 203) → (10, 12); Bottom = (175, 230),
        // +(0,-10) = (175, 220) → (10, 13).
        let pos = Vec2::new(160.0, 176.0);
        let t1 = proj_ai_lights(FLAME_BURST_TOWER_1, pos, 30.0, 54.0, 0, 0.0, None);
        assert_eq!(t1.len(), 2);
        assert_eq!(t1[0], (10, 12, [0.4, 0.2, 0.1]));
        assert_eq!(t1[1], (10, 13, [0.4, 0.2, 0.1]));
        // T2 ×1.2 — the f32 PRODUCTS, not rounded literals.
        let t2 = proj_ai_lights(FLAME_BURST_TOWER_2, pos, 28.0, 58.0, 0, 0.0, None);
        assert_eq!(t2[0].2, [0.4 * 1.2, 0.2 * 1.2, 0.1 * 1.2]);
        assert_eq!(t2[1].2, t2[0].2);
        // T3 ×1.5.
        let t3 = proj_ai_lights(FLAME_BURST_TOWER_3, pos, 28.0, 60.0, 0, 0.0, None);
        assert_eq!(t3[0].2, [0.4 * 1.5, 0.2 * 1.5, 0.1 * 1.5]);
        assert_eq!(t3[1].2, t3[0].2);
    }

    #[test]
    fn the_explosive_traps_share_the_warm_tail() {
        // `:70398` — all three tiers (691/692/693) light Centre with
        // (0.6, 0.5, 0.3). The 16x16 box centres on (168, 184) → (10, 11).
        for kind in [EXPLOSIVE_TRAP_1, EXPLOSIVE_TRAP_2, EXPLOSIVE_TRAP_3] {
            let got = at(kind);
            assert_eq!(got.len(), 1, "kind {kind}");
            assert_eq!(got[0], (10, 11, [0.6, 0.5, 0.3]), "kind {kind}");
        }
    }

    #[test]
    fn every_ported_kind_has_a_proj_data_row() {
        // The absent-wholesale rule's invariant: every kind this feed
        // serves resolves a `proj_data` row (the spawn gate).
        for kind in [
            BRAIN_SCRAMBLER,
            CULTIST_BOSS_FIRE_BALL,
            CULTIST_BOSS_FIRE_BALL_CLONE,
            312,
            324,
            435,
            440,
            576,
            577,
            585,
            592,
            593,
            595,
            606,
            682,
            684,
            709,
            735,
            NEBULA_BLAZE_1,
            NEBULA_BLAZE_2,
            CHARGED_BLASTER_ORB,
            ELECTROSPHERE_MISSILE,
            SAUCER_LASER,
            RAY_GUNNER,
            MISSILE,
            FLAMING_WOOD,
            crate::projectile::BLOOD_ARROW,
            1094,
            1113,
            STARDUST_CELL,
            LASER_DRILL,
            FLAME_BURST_TOWER_1,
            FLAME_BURST_TOWER_2,
            FLAME_BURST_TOWER_3,
            EXPLOSIVE_TRAP_1,
            EXPLOSIVE_TRAP_2,
            EXPLOSIVE_TRAP_3,
        ] {
            assert!(
                crate::projectile::proj_data(kind).is_some(),
                "kind {kind} must have a row"
            );
        }
    }

    #[test]
    fn the_seal_round_435_bolt_lights_blue_at_the_truncated_centre() {
        // `:55880` — the 435 MartianTurretBolt (seal round, rowed by
        // W4-c11 `data.rs:1924`): `(int)Center/16`, (0.3, 0.8, 1.1),
        // unconditional (the latch/fade/frame writes above it are the
        // f20 overlay's sim state; the light reads none of them). The
        // 16x16 box at (160, 176) centres on (168, 184) → (10, 11).
        assert_eq!(at(435), vec![(10, 11, [0.3, 0.8, 1.1])]);
    }

    #[test]
    fn the_seal_round_576_nebula_laser_lights_violet_at_the_quotient_centre() {
        // `:57261` — the 576 NebulaLaser (seal round, rowed by W4-d11
        // `data.rs:2517`): `AddLight(Center, 0.4, 0.2, 0.4)`, the Vector2
        // quotient-truncation anchor. The 577 twin (`:57257`, A05 C0355)
        // lights (0.1, 0.3, 0.4) at the same anchor.
        assert_eq!(at(576), vec![(10, 11, [0.4, 0.2, 0.4])]);
        assert_eq!(at(577), vec![(10, 11, [0.1, 0.3, 0.4])]);
    }

    /// A05 C0355 — the nine rowed AI_001 kinds that the register wrongly
    /// marked "no row" now contribute their C# lights.
    #[test]
    fn a5_c0355_rowed_ai001_kinds_contribute_their_lights() {
        // `:55783` (593), `:55806` (592), `:55916` (682): (int)Center/16.
        assert_eq!(at(593), vec![(10, 11, [0.4, 0.1, 0.3])]);
        assert_eq!(at(592), vec![(10, 11, [0.15, 0.15, 0.4])]);
        assert_eq!(at(682), vec![(10, 11, [0.5, 0.2, 1.1])]);
        // `:55941` (684), `:57089` (585), `:57257` (577): AddLight(Center).
        assert_eq!(at(684), vec![(10, 11, [1.1, 0.3, 0.4])]);
        assert_eq!(
            at(585),
            vec![(10, 11, [100.0 / 255.0, 4.0 / 255.0, 227.0 / 255.0])]
        );
        assert_eq!(at(577), vec![(10, 11, [0.1, 0.3, 0.4])]);
        // `:62232` (324): (int)Center/16.
        assert_eq!(at(324), vec![(10, 11, [0.9, 0.6, 0.2])]);
        // `:67721`/`:67774` (595/735): Center + velocity*3, quotient.
        // Center (168, 184) + (40, 0)*3 = (288, 184) -> (18, 11).
        let pos = Vec2::new(160.0, 176.0);
        for kind in [595u16, 735] {
            assert_eq!(
                proj_ai_lights_vel(kind, pos, Vec2::new(40.0, 0.0), 16.0, 16.0, 0, 0.0, None),
                vec![(18, 11, [0.8, 0.8, 0.8])],
                "kind {kind}"
            );
            // Wrapper (vel ZERO) falls back to the centre anchor.
            assert_eq!(at(kind), vec![(10, 11, [0.8, 0.8, 0.8])], "kind {kind}");
        }
    }

    #[test]
    fn the_cultist_fireballs_and_the_jack_o_lantern_light_quotient_centres() {
        // `:55203` (467) / `:55350` (468) / `:58149` (312) — all three are
        // `AddLight(Center, …)` (quotient truncation) at the type block's
        // tail, unconditional. The 16x16 box at (160, 176) centres on
        // (168, 184) → (10, 11).
        assert_eq!(at(CULTIST_BOSS_FIRE_BALL), vec![(10, 11, [1.1, 0.9, 0.4])]);
        assert_eq!(
            at(CULTIST_BOSS_FIRE_BALL_CLONE),
            vec![(10, 11, [0.2, 0.1, 0.6])]
        );
        assert_eq!(at(312), vec![(10, 11, [0.6, 0.4, 0.3])]);
    }

    #[test]
    fn the_seal_round_606_scutlix_laser_lights_red_at_the_quotient_centre() {
        // `:55740` — the 606 ScutlixLaser (seal round, rowed by W4-d8
        // `data.rs:1772` / W4-c14 `:1987`, the research/226 §5 contract):
        // `AddLight(Center, 0.7, 0.3, 0.3)` — QUOTIENT truncation, unlike
        // the shared arm's 449 sub-if (`(int)Center/16`, orange). The 440
        // is covered by its own test (A04-0039). The anchor forms agree for
        // real coords (the sweep above), but the colour split is the arm's
        // identity.
        assert_eq!(at(606), vec![(10, 11, [0.7, 0.3, 0.3])]);
        assert_eq!(at(SAUCER_LASER)[0].2, [0.7, 0.65, 0.3]);
    }

    #[test]
    fn a04_0039_laser_machinegun_laser_lights_blue_at_truncated_centre() {
        // `:55730-55733` — the 440 sub-if of the shared arm:
        // `Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16,
        // 0.25f, 0.4f, 0.7f)`, unconditional. A04-0039: the row exists at
        // `data.rs:7971` (kind 440, aiStyle 1).
        assert_eq!(at(440), vec![(10, 11, [0.25, 0.4, 0.7])]);
        let d = crate::projectile::proj_data(440).expect("the 440 row");
        assert_eq!(d.ai_style, 1);
        // Negative centre: `(int)-1 / 16 == 0` (truncation toward zero).
        let neg = proj_ai_lights(440, Vec2::new(-9.0, -9.0), 16.0, 16.0, 0, 0.0, None);
        assert_eq!(neg, vec![(0, 0, [0.25, 0.4, 0.7])]);
    }

    #[test]
    fn the_seal_round_709_alt_shot_shares_the_459_teal() {
        // `:55660` — the 709 MonkStaffT3_AltShot (seal round, rowed by
        // W4-d15 `data.rs:4081`): `(int)Center/16`, (0.4, 0.85, 0.9) —
        // the 459 twin colour/anchor, unconditional after the fade/frame
        // machine.
        assert_eq!(at(709), vec![(10, 11, [0.4, 0.85, 0.9])]);
        assert_eq!(at(709), at(CHARGED_BLASTER_ORB));
    }

    #[test]
    fn the_seal_round_owner_centre_lights_ride_the_ai_arm_queue() {
        // `:69507` (707) / `:69885` (708) — rowed by W4-d14/W4-d15; the
        // light rides `player.Center` (the OWNER, AI_140/AI_142's
        // `Main.player[this.owner]`, `:70577`/`:70958`), NOT the projectile
        // centre, so this projectile-centre feed carries no arm for either
        // kind. The owner-centre lights are emitted by the AI arms through
        // `Projectile::wants_ai_light` (`ai_monk_staff` 707 in
        // `projectile.rs`; `swing_t3_alt` 708 in `projectile_ai_dd2.rs`).
        assert!(at(707).is_empty());
        assert!(at(708).is_empty());
    }

    #[test]
    fn the_seal_round_activated_kinds_resolve_rows_when_their_lanes_land() {
        // The keep-one activation contract (the c19 round-2 precedent):
        // the rows stay W4-c11/d11/d8/c14/d15's to merge — this branch
        // copies NONE. Until then `proj_data` reads None here and the
        // arms are inert by the spawn gate (no slot can carry the kind);
        // once a lane's row lands the arm is live with no further edit.
        for kind in [435u16, 576, 606, 709] {
            let d = crate::projectile::proj_data(kind).expect("row");
            assert!(d.ai_style > 0, "kind {kind} rowed with a style");
        }
    }
}
