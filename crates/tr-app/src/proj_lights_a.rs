//! The projectile `Lighting.AddLight` sources, FIRST wave (`S1-E-5`, W4-c19).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:157-163`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-54`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:208-235`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the `ProjLight` chain
//! (`proj_lights.rs::proj_light`), the second-wave AI-arm family
//! (`proj_ai_lights.rs`, W4-e6), the item family
//! (`entity_lights.rs::item_light`), the NPC family (`npc_lights.rs`) and the
//! Player family (`player_lights.rs`); the tile-anchor vocabulary is shared
//! from `entity_lights.rs` too.
//!
//! Ported here: the **first 67** of `Projectile.cs`'s 107 `Lighting.AddLight`
//! call sites (sites 1-67 in line order, `:16680`…`:55011`). Sites 68-107 are
//! W4-e6's landed second wave (`proj_ai_lights.rs`); 67 + 40 = 107 — this
//! slice CLOSES the `Projectile.cs` AddLight family. The site lines are frozen
//! verbatim in `crates/tr-app/tests/proj_addlight_census.rs` (W4-f7
//! `67110ccf`); a decomp refresh that moves any line fails that test before
//! this port can silently drift.
//!
//! Like the `ProjLight` chain and the e6 second wave, an arm whose kind has no
//! `proj_data` row is absent wholesale (no slot can carry it), and no ported
//! arm draws `Main.rand` — the feed is pure, so its placement cannot move any
//! stream. A light gated on a `Main.rand` draw is absent FROM THIS FEED (the
//! e6 RNG rule); round 3 arms the four rand-gated sites in the SIM instead
//! (the `item_lights` named-stream precedent): the 409 Typhoon (`:30815`,
//! `ai_typhoon`), the 590 TruffleSpore (`:34799`, `ai_truffle_spore`), the 849
//! ScytheWhip (`:48698`) and the 912 CoolWhip (`:48865`) — both
//! `whip_dust_lights` — take their gate draws on the `UpdateProjectiles`
//! stream and queue intents the world-sim pass drains (`drain_ai_lights`).
//!
//! **Round 2 (the 42-absent re-census):** the d-lane AI ports pushed since the
//! first wave rowed ~20 of the absent kinds (W4-d12/d13/d17/d19/d20/d21); their
//! light arms are activated here, each citing its source lane. The collector
//! matches `p.kind` directly, so an arm is live as soon as its lane's row lets
//! a slot carry the kind — the row itself stays the lane's to merge (the
//! keep-one-dedupe convention; this branch copies no rows). Two first-wave
//! misattributions are corrected: site 45 (`:42479`) is the 985 arm (not 973),
//! site 46 (`:42898`) the 1126 arm (not 972). The tiger/601 state-driven
//! deviations are unchanged (no lane ported their AI). See ANALYSIS.
//!
//! **Round 3 (lights-final, 2026-11-21):** the four rand-gated sites arm in
//! the sim (above); the d9/d10/d11 lanes rowed nine more of the absent kinds
//! (451/464/490/492 d9, 518/535 d10, 567/568/575 d11) — their ten sites
//! activate here (the 464 pair counts two). The 978 Volcano's d12 row is
//! aiStyle 189, NOT the `:35064` trio's aiStyle 117 — the third term stays
//! unreachable (a style mismatch, not a missing row).
//!
//! **Round 4 (the 7-absent re-probe, 2026-11-21):** three of the seven
//! round-3 absents are NOW ROWED on pushed lanes and activate here — the
//! 502 Meowmere (site 4, W4-d75 `b59e3a874`), the 1092 LibrarianSkeletonBook
//! (site 7, W4-g5 `96f074959`, row + `ai_librarian_book` wired) and the 466
//! CultistBossLightningOrbArc (site 16, W4-d53 `c0dc7d37f`, row only — its
//! AI branch stays unported there, the light is unconditional). The 502
//! disco light reads the draw-pass `disco` snapshot (the 79 ProjLight
//! precedent), a new feed parameter. Accounting: **61 ported sites (57 in
//! this feed + 4 rand-armed in the sim) / 67 light contributions, 2
//! audit-landed, 4 absent** (731; the phaseblade pair; 756; the 978 trio
//! term stays site 26's unreachable third kind, not a separate site).
//!
//! **Round 5 (the phaseblade pair, sites 35/36):** the 18 light-carrying
//! `IsAPhaseblade` kinds (1059-1076, 1101/1102) now emit their centre +
//! tile-above pair (`phase_blade_color`); the 1074 stays dark by the C#
//! `type != 1074` gate. Accounting (audit 4 c14211/c14212 adds the 731 and
//! 756 arms): **65 ported sites (60 in this feed + 1 draw-side 855 graft +
//! 4 rand-armed in the sim) / 67 light contributions, 2 audit-landed, 0
//! absent** (731 and 756 are ported but still unrowed). The 1101/1102
//! rainbow reads `miscCounterNormalized` off `proj_lights_a_ctx`'s
//! `misc_counter` (C# `Item.cs:41289`; audit 3 c1513); the plain
//! `proj_lights_a` keeps counter 0 until `draw.rs` threads it (cross-file).
//! The phase palette uses FNA `Color(float)` banker's rounding (audit 3
//! c1513), not truncation.
//!
//! **The site register (all 67, in line order):**
//!
//! * `:16680` — site 1, the 870 Jack 'O Lantern's `FloodFillTile` +
//!   `AddLight(Center, rgb)` pair (`ProjLight`'s 870 arm). AUDIT-LANDED: the
//!   centre `AddLight` rides the `ProjLight` common tail (`proj_lights.rs`,
//!   the 870 row's `light`); the `FloodFillTile` light-map spread has no port
//!   (the documented skip). No new code.
//! * `:16684` — site 2, the `ProjLight` common tail
//!   `(int)((position + width/2) / 16)`. AUDIT-LANDED: live in
//!   `proj_lights.rs::proj_light` for every lit row. No new code.
//! * `:17355` — site 3, `EmitEnchantmentVisualsAt`'s mount light (the
//!   Chillet mounts 62-65, `(0.6,0.3,0.1)`/`(0.5,0.1,0.6)` × 0.5 at the
//!   projectile centre). PORTED by [`chillet_mount_light`]: the gate's
//!   `hostile` / `noEnchantments` / `noEnchantmentVisuals` fields land as
//!   kind-derived `SetDefaults` census helpers (`data.rs` — the 179/4/21-kind
//!   lists; the only runtime `hostile` writes are the two classless
//!   bomb-death flips the `(melee || ranged)` gate already excludes). The
//!   aiStyle-190/191 swords emit the two rotated swing rects (`:17310-17316`).
//! * `:24525` — site 4, the 502 Meowmere's disco light
//!   (`(0.5 + DiscoX/255)/2` per channel at `Center`, aiStyle-8 tail).
//!   PORTED round 4 — rowed by W4-d75 (`b59e3a874`, `:5732-5742`); the
//!   disco cycle rides the draw-pass snapshot parameter.
//! * `:25111`/`:25115` — sites 5/6, the 346 OrnamentHostile's frame pair
//!   (aiStyle-14): `frame = (int)ai[1]`, then `frame == 0` →
//!   `AddLight(Center, 0.25, 0.2, 0)` else `AddLight(Center, 0.15, 0.15,
//!   0.15)`. PORTED.
//! * `:25653` — site 7, the 1092 LibrarianSkeletonBook's
//!   `AddLight(Center, 0.3, 0.25, 0.1)` (aiStyle-18 head). PORTED round 4 —
//!   rowed + wired by W4-g5 (`96f074959`, `ai_librarian_book`); the light
//!   precedes the ai[0] rand frame pick, unconditional.
//! * `:28257` — site 8, the 732 ThunderSpearShot's
//!   `AddLight(Center, 0.3, 0.6, 0.8)` (aiStyle-44 type-732 arm, after the
//!   rand dust — the light itself is unconditional). PORTED.
//! * `:30095`/`:30099` — sites 9/10, the 533 DeadlySphere's pair
//!   (aiStyle-66): `(int)ai[0] % 3 != 2` → `AddLight(Center, 0.8, 0.3, 0.1)`
//!   else `AddLight(Center, 0.3, 0.5, 0.7)`. PORTED.
//! * `:30815` — site 11, the 409 Typhoon's
//!   `AddLight((int)Center/16, 0.1, 0.4, 0.6)`, INSIDE
//!   `localAI[1] > 10 && Main.rand.Next(3) == 0`. ARMED round 3 — NOT in
//!   this pure feed: the sim's `ai_typhoon` takes the gate draw on the
//!   `UpdateProjectiles` stream and queues the intent (`drain_ai_lights`,
//!   the `item_lights` named-stream precedent); the unconditional-fade
//!   deviation is retired.
//! * `:31703` — site 12, the 451 InfluxWaver's alpha-scaled
//!   `AddLight((int)Center/16, 0.3·a, 0.4·a, 1·a)` (aiStyle-81 tail).
//!   PORTED round 3 — rowed by W4-d9; the AI arm is unported, so the light
//!   reads the spawn alpha (the tiger/601 state-driven precedent).
//! * `:32374`/`:32405` — sites 13/14, the 464 CultistBossIceMist's
//!   `AddLight(Center, 0.3, 0.75, 0.9)` (aiStyle-86, the `ai[1]==1` spin and
//!   the 6-point ring). PORTED round 3 — rowed by W4-d9; the spawn
//!   `ai[1] == 0` reads the ring arm (the state-driven precedent).
//! * `:32512` — site 15, the 465 CultistBossLightningOrb's
//!   `AddLight(Center, 0.4, 0.85, 0.9)` (aiStyle-88, unconditional before
//!   the `alpha >= 150` wake gate). PORTED — the row landed (F8-1,
//!   `data.rs:4700`) and its AI is wired (`ai_cultist_lightning_orb`).
//! * `:32563` — site 16, the 466 CultistBossLightningOrbArc's
//!   `AddLight(Center, 0.3, 0.45, 0.5)` (aiStyle-88). PORTED round 4 —
//!   rowed by W4-d53 (`c0dc7d37f`, `:5392-5403`, the 580 shape + alpha
//!   255); the 466 AI branch stays unported there, the light reads none
//!   of it (unconditional after `frameCounter++`).
//! * `:32672` — site 17, the 580 VortexLightning's
//!   `AddLight(Center, 0.3, 0.45, 0.5)` (aiStyle-88's `type == 580` else
//!   arm, after `frameCounter++`). PORTED.
//! * `:32907` — site 18, the 490 CultistRitual's
//!   `AddLight(Center, 1.1, 0.9, 0.4)` (aiStyle-89 tail, 1.4.6.2
//!   `Projectile.cs:32885-32908`). PORTED round 3 — rowed by W4-d9; the
//!   `flag43` active-NPC/type gate (439/454/521) is exact on
//!   `proj_lights_a_ctx`'s `cultist_npc` (audit 3 c1511); the plain
//!   `proj_lights_a` keeps the `ai[1] >= 0` slot-state fold until `draw.rs`
//!   passes the NPC slice (cross-file).
//! * `:32933` — site 19, the 492 MagicLantern's
//!   `AddLight(base.position, 0.35, 0.35, 0.1)` (aiStyle-90). PORTED round
//!   3 — rowed by W4-d9; the top-left anchor.
//! * `:33512` — site 20, the 518 CoinPortal's
//!   `AddLight(Center, 0.8·0.3, 181/255·0.3, 72/255·0.3)` (aiStyle-94 tail).
//!   PORTED round 3 — rowed by W4-d10.
//! * `:34142` — site 21, the 575 NebulaSphere's
//!   `AddLight(Center, 0.5, 0.1, 0.3)` (aiStyle-107). PORTED round 3 —
//!   rowed by W4-d11.
//! * `:34799` — site 22, the 590 TruffleSpore's rand-flicker
//!   `AddLight(Center, …)` (aiStyle-112, `alpha == 0` + `Next(28,42)`).
//!   ARMED round 3 — NOT in this pure feed: the sim's `ai_truffle_spore`
//!   takes the flicker draw on the `UpdateProjectiles` stream and queues
//!   the intent (`drain_ai_lights`). The 590 row is W4-d12's to merge.
//! * `:34838` — site 23, the 644 RainbowCrystalExplosion's
//!   `AddLight(Center, hslToRgb(ai[0],1,0.5).ToVector3()·0.5)` (aiStyle-112,
//!   `alpha == 0`). PORTED.
//! * `:34977` — site 24, the 602 PortalGunGate's
//!   `AddLight(Center + velocity·3, portalColor·0.5)` (aiStyle-114,
//!   `alpha == 0`). PORTED — rowed by W4-d12; the gate reads
//!   `GetPortalColor(owner, ai[1])` (ai[1], the portal index, not ai[0]).
//! * `:34991` — site 25, the 604 TerrarianBeam's
//!   `AddLight(Center, 0.075, 0.3, 0.15)` (aiStyle-115 head, unconditional).
//!   PORTED (604 is the style's only rowed kind).
//! * `:35064` — site 26, the aiStyle-117 `flag58` trio 612/953/978's
//!   `AddLight(Center, 0.9, 0.8, 0.6)`. PORTED for the 612/953 (rowed by
//!   W4-d12); the 978 Volcano keeps no row (aiStyle 189, d19's decade), so
//!   its term stays unreachable.
//! * `:35389` — site 27, the 617 NebulaArcanum's
//!   `AddLight(Center, 0.7, 0.2, 0.6)` (aiStyle-118 tail, `alpha < 150`).
//!   PORTED.
//! * `:36755` — site 28, the 658 SandnadoHostileMark's
//!   `AddLight(Center, white·0.5)` (aiStyle-128, `alpha == 0`). PORTED —
//!   rowed by W4-d13.
//! * `:37638` — site 29, the 1115 GlacierFangShot's
//!   `AddLight(Center, (0.2,0.5,0.8)·Remap(ai[0],0,60,0.5,1))`
//!   (AI_208 tail). PORTED — rowed by W4-d21.
//! * `:37686` — site 30, the 641 MoonlordTurret's
//!   `AddLight(Center, (0.3,0.9,0.7)·Opacity)` (AI_123, the 641 arm).
//!   PORTED.
//! * `:38449` — site 31, the 731 ThunderStaffShot's
//!   `AddLight(Center, 0.2, 0.5, 0.7)` (AI_029's 731 arm). PORTED (audit 4
//!   c14211): the arm below emits it unconditionally after the rand dust;
//!   731 has no `proj_data` row on any pushed lane yet (round-4 re-probe),
//!   so the slot gate keeps it dormant until a d-lane row lands. Task seed:
//!   the row is `:7694-7704` (10x10 aiStyle 29, alpha 255, magic/friendly,
//!   extraUpdates 1, timeLeft 90); a d-lane row activates this ported arm.
//! * `:38638` — site 32, the gem bolts' per-kind
//!   `AddLight(Center, num25, num26, num27)` (AI_029_GemStaffs_ActuallyGemStaffs
//!   tail, `num24 = (type-121+86) - 85`): 121 (0.9,0,0.9), 122 (0.9,0.9,0),
//!   123 (0,0.1,1.3), 124 (0,1,0.1), 125 (1,0.1,0.1), 126 (1.3,1.3,1.3),
//!   597 amber (0.9,0.6,0.2). PORTED (the 7 rowed gems + the 1120
//!   ForbiddenMinionShot's untinted (1,1,1) default, rowed at
//!   `data.rs:6275`).
//! * `:39112` — site 33, the 1105 RemoteControlCar's
//!   `AddLight(Center, One·0.3)` (AI_205 tail). PORTED — rowed by W4-d21.
//! * `:39361` — site 34, the 1098 PalworldDigtoise's (and the 1123 Trusty
//!   twin's) `AddLight(Center, 0.3, 0.3, 0.1)` (AI_204, the `ai[0] in {1,2,3}`
//!   mining states). PORTED — rowed by W4-d21.
//! * `:39675`/`:39676` — sites 35/36, the phaseblade/phaser pair
//!   `AddLight((int)(Center/16), r,g,b)` + the tile above (AI_003's
//!   `IsAPhaseblade` block, `Item.GetPhaseColor·0.5`). PORTED round 5 —
//!   the rows are `data.rs:3678`/`:3691` (three arms: 38x38 / 46x46 /
//!   the 1074 46x46, aiStyle 3, melee, penetrate −1, local immunity 10);
//!   the colour is `Item.GetPhaseColor` (`Item.cs:41243-41300`; the
//!   eight direct hues with FNA `Color(float)` rounding, the 1101/1102
//!   `MultiLerp(miscCounterNormalized)` cycle read off
//!   `proj_lights_a_ctx`'s `misc_counter` — audit 3 c1513) and the 1074
//!   lights NOTHING (`type != 1074` gate, `:39673`).
//! * `:40451` — site 37, the storm-lightning's
//!   `AddLight(Center, GetLightningColor·num9)` (AI_203, types
//!   1091/1117/1122). PORTED — 1091/1117 rowed by W4-d21, 1122 by
//!   `ARC_SURGE` (`data.rs:5511`, the red (255,60,60), `num = 240`); the
//!   1091's `moreLightningSeed && noLightningSeed` green (80,220,80,
//!   `Projectile.cs:40539-40544` in 1.4.6.2) reads the two flags on
//!   `proj_lights_a_seeded`; the plain `proj_lights_a` keeps the classic
//!   teal default until the draw-side caller threads `world.micro_seeds`
//!   (cross-file, audit 3 c1514).
//! * `:40712` — site 38, the 1078 MeteorOre's `AddLight(Center, 1,0,0)`
//!   (AI_199). PORTED — rowed by W4-d20.
//! * `:40721` — site 39, the 567/568 SporeTrap's
//!   `AddLight(Center, 0.2·n, 0.275·n, 0.075·n)` (AI_105 head). PORTED
//!   round 3 — rowed by W4-d11; the head reads `(1-alpha/255)·scale`
//!   BEFORE the tick's fade/breathing writes, so the feed reads the
//!   pre-step `prev_alpha`/`prev_scale` (audit 4 A04-0098); dark at the
//!   alpha-255 spawn tick.
//! * `:41183` — site 40, the AI_196_Petal early-return
//!   `AddLight(Center, vector)` (`ai[0] < 20 && ai[0] >= 10`). The reaching
//!   kinds are 1038/1116 (aiStyle 196); the rowed 248 FlowerPowPetal is
//!   aiStyle 1 and never reaches AI_196. PORTED — 1038/1116 rowed by W4-d20.
//! * `:41189` — site 41, the 1116 PetalstormShot's
//!   `AddLight(Center, vector·Remap(timeLeft,120,0,1,0))` (AI_196, the
//!   `ai[0] >= 20` half). PORTED — rowed by W4-d20.
//! * `:41570` — site 42, the 614 StardustCellMinionShot's
//!   `AddLight(Center, 0.2, 0.6, 0.7)` (AI_113 tail). PORTED — rowed by
//!   W4-d12 F1.
//! * `:41574` — site 43, the 636 Daybreak's
//!   `AddLight(Center, 0.8, 0.7, 0.4)` (AI_113 tail). PORTED — rowed by
//!   W4-d12 F1.
//! * `:41717` — site 44, the 1020 JimsDrone's `AddLight(Center, One·0.3)`
//!   (AI_195 tail). PORTED — rowed by W4-d20.
//! * `:42479` — site 45, the 985 TerraBlade2Shot's lead-anchor
//!   `AddLight(Center + rot·85·scale, (64,220,96))` (AI_191's `type == 985`
//!   arm, AFTER the `type != 985` return `:42428`). PORTED — rowed by
//!   W4-d20. (The wave-1 register misattributed this to the 973, which
//!   returns before the light and has none.)
//! * `:42898` — site 46, the 1126 ChlorophyteClaymoreBlade's
//!   `AddLight(Center, (0,96,0) [lerp toward (34,128,0) when localAI[2]==1])`
//!   (AI_190's `type == 1126` arm). PORTED — rowed by W4-d19. (The wave-1
//!   register misattributed this to the 972, which has no light arm.)
//! * `:42923` — site 47, the 984 TerraBlade2's
//!   `AddLight(Center, (15,84,125))` (AI_190's 984 arm). PORTED — rowed by
//!   W4-d19.
//! * `:43943`/`:43944` — sites 48/49, the 933/1100 FinalFractal's
//!   trail + mounted-centre pair (AI_182, the profile `trailColor`, the
//!   Opacity window). PORTED — rowed by W4-d19.
//! * `:45408` — site 50, the 535 MedusaHead's
//!   `AddLight(Center, 0.9, 0.75, 0.1)` (AI_100). PORTED round 3 — rowed by
//!   W4-d10; the local-owner channel-Kill gate folds live (the feed carries
//!   no channel state).
//! * `:45458` — site 51, the 623 StardustGuardian's
//!   `AddLight(Center, 0.9, 0.9, 0.7)` (AI_120's 623 arm). PORTED.
//! * `:46860` — site 52, the 342 NorthPole's
//!   `AddLight(Center, 0.65, 0.9, 1)` (AI_019_Spears' 342 arm). PORTED.
//! * `:47422` — site 53, the 856 SparkleGuitar's
//!   `AddLight(Center, HotPink.ToVector3()·0.3)` (AI_167's 856 arm). PORTED.
//! * `:48417` — site 54, the 855 ReleaseLantern's
//!   `AddLight(Center, (1,0.6,0.1)·(1-alpha/255))` (AI_166,
//!   `Projectile.cs:48413-48417` in 1.4.6.2). PORTED — rowed by W4-d17;
//!   the single source is the draw-side W4-c39 graft
//!   (`app/frame/draw.rs:2121-2130`). This feed's duplicate arm was removed
//!   (audit 3 c1512: C# has one `Lighting.AddLight`).
//! * `:48498` — site 55, the 1127 ChlorophyteSaberStab's
//!   `AddLight(Center, (32,108,0))` (AI_161). PORTED — rowed by W4-d17.
//! * `:48698` — site 56, the 849 ScytheWhip's
//!   `AddLight(r2.Center, 0.2, 0, 0.4)` (AI_165's 849 arm), INSIDE the
//!   `Next(9) != 0` rand gate. ARMED round 3 — NOT in this pure feed: the
//!   sim's `whip_dust_lights` takes the gate draws on the
//!   `UpdateProjectiles` stream and queues the intent (`drain_ai_lights`).
//! * `:48865` — site 57, the 912 CoolWhip's
//!   `AddLight(r16.Center, 0.1, 0.1, 0.2)` (AI_165's 912 arm), INSIDE the
//!   `NextFloat() < num28/2` rand gate. ARMED round 3 — the same
//!   `whip_dust_lights` drain seam.
//! * `:50159`/`:50163`/`:50167` — sites 58/59/60, the Storm Tigers'
//!   `AddLight(Center, …)` (AI_067's `flag3`, `ai[0] != 4`): 833 One·0.5,
//!   834 One·0.8, 835 `Lerp(OurFavoriteColor, White, 0.8)·1`. PORTED — the
//!   tiger AI arm is deferred (the dispatch gates 833-835 out of
//!   `ai_freaking_pirates`), so the slot keeps its spawn `ai[0]` and the
//!   light reads it; the colour/gate are faithful to the slot state (the
//!   e6 LaserDrill ported-but-dark precedent, here ported-and-live at the
//!   spawn state). ANALYSIS records the deviation.
//! * `:50340` — site 61, the 500 CrimsonHeart's
//!   `AddLight(Center, 0.9, 0.1, 0.3)` (AI_067's `type == 500` arm). PORTED.
//! * `:52384` — site 62, the 756 SharpTears'
//!   `AddLight(Center, (0.5,0.1,0.1)·scale)` (AI_157's `type == 756` arm).
//!   PORTED (audit 4 c14212): the arm below emits the scale-scaled light;
//!   756 has no `proj_data` row on any pushed lane yet (round-4 re-probe;
//!   the rowed 961 DeerclopsIceSpike rides the same style but the light
//!   gates on 756 specifically), so the slot gate keeps it dormant. Task
//!   seed: the row is `:7793-7806` (32x32 aiStyle 157, friendly/magic,
//!   alpha 255, penetrate 4, local immunity 25); the light is unconditional
//!   at the arm tail.
//! * `:53508` — site 63, the 446 AntiGravityHook's
//!   `AddLight(mountedCenter, 0, 0.4, 0.3)` (AI_007's 446 arm; the
//!   `PlotTileLine` rope spread is the light-map write with no port —
//!   skipped). PORTED.
//! * `:53543`/`:53544` — sites 64/65, the lunar hooks 646-649's
//!   `AddLight(mountedCenter, vector2)` + `AddLight(Center, vector2)` pair
//!   (AI_007's 646-649 arm): 646 (0.7,0.5,0.1), 647 (0,0.6,0.7),
//!   648 (0.6,0.2,0.6), 649 (0.6,0.6,0.9); the `PlotTileLine` rope spread
//!   skipped. PORTED.
//! * `:53802` — site 66, the Celebration Mk2 rockets 715-718's
//!   `AddLight(Center, GetCeleb2Color().ToVector3()·0.5)` (AI_147 head,
//!   the `(int)ai[0]` palette). PORTED.
//! * `:55011` — site 67, the 601 PortalGunBolt's
//!   `AddLight(Center + velocity·3, GetPortalColor(owner, ai[0])·0.5)`
//!   (AI_001's 601 arm). PORTED — the portal teleport AI is unported, so
//!   `ai[0]` keeps its spawn value and the colour reads it (the e6
//!   ported-but-dark precedent); the single-player `netMode == 0` fold
//!   picks the orange/blue portal hue by `ai[0] != 0`. ANALYSIS records it.
//!
//! The anchor forms: the `AddLight(Vector2, …)` overload
//! (`Lighting.cs:140-143`) truncates the QUOTIENT (`(int)(v / 16f)`,
//! [`XAnchor::Center`]); the raw-vector anchors (the hooks' `mountedCenter`,
//! the 601/602 `Center + velocity·3` lead) use the same quotient truncation
//! on the computed vector. The `(int)Center/16` form (the absent 409/451
//! arms) truncates first — kept distinct in the register, but the two agree
//! for every real coordinate (the e6 anchor-agreement invariant).

use glam::Vec2;

use crate::entity_lights::{tile_x, tile_y, XAnchor};
use crate::projectile::{
    proj_data, set_defaults_hostile, set_defaults_no_enchantment_visuals,
    set_defaults_no_enchantments, Projectile, ANTI_GRAVITY_HOOK, CANNON_EXPLOSIVE,
    CRIMSON_HEART, CULTIST_BOSS_LIGHTNING_ORB, DEADLY_SPHERE, GEM_BOLT_AMBER,
    GEM_BOLT_AMETHYST, GEM_BOLT_DIAMOND, GEM_BOLT_EMERALD, GEM_BOLT_RUBY,
    GEM_BOLT_SAPPHIRE, GEM_BOLT_TOPAZ, LUNAR_HOOK_NEBULA, LUNAR_HOOK_SOLAR,
    LUNAR_HOOK_STARDUST, LUNAR_HOOK_VORTEX, MOONLORD_TURRET, NEBULA_ARCANUM, NORTH_POLE,
    ORNAMENT_HOSTILE, RAINBOW_CRYSTAL_EXPLOSION, SPARKLE_GUITAR, STARDUST_GUARDIAN,
    STORM_TIGER_1, STORM_TIGER_2, STORM_TIGER_3, TERRARIAN_BEAM, THUNDER_SPEAR_BOLT,
    VORTEX_RITUAL_BOLT,
};

/// The centre tile of a slot's post-step box, quotient-truncated (the
/// `AddLight(Vector2, …)` overload, `Lighting.cs:140-143`).
fn centre_tile(p: &Projectile) -> (i32, i32) {
    (
        tile_x(p.pos, p.w, XAnchor::Center),
        tile_y(p.pos, p.h, XAnchor::Center),
    )
}

/// `Utils.Remap(fromValue, fromMin, fromMax, toMin, toMax)` (`Utils.cs:345-348`)
/// in the clamped default — `Lerp(toMin, toMax, GetLerpValue(fromMin, fromMax,
/// fromValue, clamped: true))`. The glacier fang's charge scale (`:37638`)
/// and the petalstorm's life fade (`:41189`) read it.
fn remap(from_value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    to_min + (to_max - to_min) * crate::projectile::get_lerp_value(from_min, from_max, from_value)
}

/// A05 C0357 — the feed runs BEFORE the slot's AI arm (projectile.rs captures
/// it at the pre-AI/pre-move point), while the C# `AddLight` calls sit inside
/// the AI AFTER its alpha/ai/localAI/Center writes. The arms below re-apply
/// those deterministic writes to the pre-AI state so they sample the same
/// tick the C# does. `aiStyle 118` (617): `alpha -= 15` (floor 0, `:35233`).
fn post_ai_alpha_step15(p: &Projectile) -> i32 {
    (p.alpha - 15).max(0)
}

/// `aiStyle 112` (644): `if (alpha > 0) alpha -= 8; if (alpha < 0) alpha = 0`
/// (`:34828-34835`).
fn post_ai_alpha_fade8(p: &Projectile) -> i32 {
    let mut a = p.alpha;
    if a > 0 {
        a -= 8;
    }
    if a < 0 {
        a = 0;
    }
    a
}

/// `aiStyle 114` (602): `alpha -= 25; if (alpha < 0) alpha = 0`
/// (`:34970-34974`).
fn post_ai_alpha_sub25(p: &Projectile) -> i32 {
    (p.alpha - 25).max(0)
}

/// `aiStyle 123` (641): `alpha -= 5; if (alpha < 0) alpha = 0` (`:37675-37679`).
fn post_ai_alpha_sub5(p: &Projectile) -> i32 {
    (p.alpha - 5).max(0)
}

/// `aiStyle 81` (451): the alpha writes of `AI_081` (`:31482-31703`) run
/// BEFORE the `alpha / 255f` light, so the pre-AI feed has to advance the
/// same alpha ledger. Mirrors `projectile_ai_style81::ai_influx_waver`'s
/// alpha/ai[1]/localAI branches (no RNG; position is not needed here).
/// `None` = the homing-leg `Kill(); return;` (`:31605-31609`) that exits AI
/// before the light.
fn post_ai_alpha_influx_waver(p: &Projectile) -> Option<i32> {
    let num618 = p.penetrate;
    let num619 = (p.vel.length() / 11.0).max(1.0);
    let mut alpha = p.alpha;
    if p.ai[0] == -1.0 {
        // `:31490-31522` — launch fade (`localAI[0]++`, clamp 75).
        let local0 = p.local_ai[0] + 1.0;
        let num627 = ((7.0 / num619) as i32).min(7);
        if local0 > num627 as f32 && p.local_ai[1] == 0.0 {
            alpha += (5.0 * num619) as i32;
            if alpha > 75 {
                alpha = 75;
            }
        }
    } else if p.ai[0] == 0.0 {
        // `:31528-31573` — pulse oscillation ±5 around [0, 75].
        let local0 = p.local_ai[0] + 1.0;
        let num636 = ((7.0 * num619) as i32).min(7);
        if local0 > num636 as f32 {
            if p.local_ai[1] == 0.0 {
                alpha += 5;
                if alpha > 75 {
                    alpha = 75;
                }
            } else if p.local_ai[1] == 1.0 {
                alpha -= 5;
                if alpha <= 0 {
                    alpha = 0;
                }
            }
        }
    } else if p.ai[0] >= 1.0 && p.ai[0] < (1 + num618) as f32 {
        // `:31579-31622` — homing ramp (`(int)(15f * num646)`, cap 255);
        // `ai[0] == 1` at the cap kills and returns before the light.
        alpha += (15.0 * num619) as i32;
        if alpha >= 255 {
            if p.ai[0] == 1.0 {
                return None;
            }
            alpha = 255;
        }
    } else if p.ai[0] >= (1 + num618) as f32 && p.ai[0] < (1 + num618 * 2) as f32 {
        // `:31648-31666` — strike decay; `ai[1]++` is tested after the
        // increment (`if (ai[1] >= 15) alpha += 51 else alpha -= 125`).
        let ai1 = p.ai[1] + 1.0;
        if ai1 >= 15.0 {
            alpha += 51;
        } else {
            alpha -= 125;
            if alpha < 0 {
                alpha = 0;
            }
        }
    }
    Some(alpha)
}

/// `aiStyle 182` (933/1100): the post-AI `localAI[0]` and `Center` of
/// `AI_182_FinalFractal` (`:43891-43918`) — the light at `:43943-43944` reads
/// `Center` after the orbit write and the `localAI[0] / 60f < 1` window after
/// the rate increment. `None` = the `localAI[0] >= 120` kill return.
fn post_ai_final_fractal(p: &Projectile, mounted_center: Option<Vec2>) -> Option<(f32, Vec2)> {
    let center0 = slot_center(p);
    let mc = mounted_center.unwrap_or(center0);
    let lerp_value = crate::projectile::get_lerp_value(900.0, 0.0, p.vel.length() * 2.0);
    let num = 0.7 + (2.0 - 0.7) * lerp_value;
    let local0 = p.local_ai[0] + num;
    if local0 >= 120.0 {
        return None;
    }
    let lerp_value2 = crate::projectile::get_lerp_value(0.0, 1.0, local0 / 60.0);
    let num3 = p.ai[0];
    let num4 = (p.vel.y as f64).atan2(p.vel.x as f64) as f32;
    let num6 = if p.vel.x > 0.0 { 1.0f32 } else { -1.0 };
    let num7 = std::f32::consts::PI
        + num6 * lerp_value2 * (std::f32::consts::PI * 2.0);
    let mut num8 = p.vel.length()
        + crate::projectile::get_lerp_value(0.5, 1.0, lerp_value2) * 40.0;
    if num8 < 60.0 {
        num8 = 60.0;
    }
    let ellipse = Vec2::new(num8, num3 * (2.0 + (1.0 - 2.0) * lerp_value));
    let vector = mc
        + p.vel
        + crate::bow_launch::rotated_by(
            crate::bow_launch::rotated_by(Vec2::new(1.0, 0.0), num7 as f64) * ellipse,
            num4 as f64,
        );
    let vector2 = (1.0 - crate::projectile::get_lerp_value(0.0, 0.5, lerp_value2))
        * Vec2::new(num6 * (0.0 - num8) * 0.1, (0.0 - num3) * 0.3);
    Some((local0, vector + vector2))
}

/// `Entity.Center` of the pre-AI slot box.
fn slot_center(p: &Projectile) -> Vec2 {
    Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5)
}

/// Site 3 (`:17355`) — `EmitEnchantmentVisualsAt`'s Chillet-mount light, the
/// one first-wave site OUTSIDE the AI arms (`Update` calls
/// `UpdateEnchantmentVisuals` at `:16735`, before the AI). Collected FIRST,
/// ahead of [`proj_lights_a`]'s AI-arm lights, in the C# call order.
///
/// The gate chain, faithful to the slot state:
/// * the outer `Update` gate `!noEnchantmentVisuals` (`:16733`) and the
///   `npcProj` early-return (`:17303`) — `npcProj` rides the slot's
///   `npc_proj` flag (set on the town-NPC shots, `world_sim/npcs.rs`), so
///   friendly town shots are excluded here (audit 4 c14213);
/// * the arm gate (`:17352`): `mount.Active && mount.Type in 62..=65 &&
///   (melee || ranged) && friendly && !hostile && !noEnchantments`.
///
/// `hostile` / `noEnchantments` / `noEnchantmentVisuals` are `SetDefaults`
/// facts derived from the kind (the `data.rs` census helpers): the only
/// runtime `hostile` writes are the two classless bomb-death flips
/// (`:28587` / `:77399`), which the `(melee || ranged)` gate already excludes,
/// so the kind-derived flags are exact for this consumer. `melee` / `ranged` /
/// `friendly` ride the slot's live flags.
///
/// `owner_mount` is the owner's `Mount.Type` when `Mount.Active` (the feed
/// resolves `owner == 0` to the local player, the e6 single-player fold);
/// `None` = no active mount / no owner, so the arm skips. Pure — no RNG.
pub(crate) fn chillet_mount_light(
    p: &Projectile,
    owner_mount: Option<i32>,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    let Some(mount_type) = owner_mount else {
        return out;
    };
    // `:17352` — the Chillet mounts 62-65, the class + friendly gates, and
    // the three kind-derived enchantment flags.
    if !matches!(mount_type, 62 | 63 | 64 | 65)
        || !(p.melee || p.ranged)
        || !p.friendly
        || p.npc_proj
        || set_defaults_hostile(p.kind)
        || set_defaults_no_enchantments(p.kind)
        || set_defaults_no_enchantment_visuals(p.kind)
    {
        return out;
    }
    // `:17354-17355` — `(type == 63 || type == 65) ? (0.6,0.3,0.1) : (0.5,0.1,0.6)`,
    // then `* 0.5f`.
    let rgb = if mount_type == 63 || mount_type == 65 {
        [0.6 * 0.5, 0.3 * 0.5, 0.1 * 0.5]
    } else {
        [0.5 * 0.5, 0.1 * 0.5, 0.6 * 0.5]
    };
    let (cx, cy) = centre_tile(p);
    let style = proj_data(p.kind).map_or(0, |d| d.ai_style);
    if style == 190 || style == 191 {
        // `Projectile.cs:17310-17316` — the big-sword swings emit at TWO
        // rotated rects (`num = -π/4` then `+π/4`):
        // `r = Utils.CenteredRectangle(Center + (rotation + num).ToRotationVector2()
        // * 70f * scale, new Vector2(60f * scale, 60f * scale))`, then
        // `EmitEnchantmentVisualsAt(r.TopLeft(), r.Width, r.Height)`. The
        // mount light (`:17355`) anchors at `boxPosition + (boxWidth/2f,
        // boxHeight/2f)` — the INTEGER Rectangle's centre, not the float
        // ellipse centre:
        //   `CenteredRectangle` (`Utils.cs:961-964`) =
        //   `new Rectangle((int)(center.X - size.X/2f), (int)(center.Y -
        //   size.Y/2f), (int)size.X, (int)size.Y)`;
        //   `TopLeft()` (`Utils.cs:1494-1497`) = `new Vector2(r.X, r.Y)`;
        //   `AddLight(Vector2, Vector3)` (`Lighting.cs:139-142`) =
        //   `AddLight((int)(position.X / 16f), (int)(position.Y / 16f), ...)`.
        // The slot's `rot`/`scale` are the spawn state until the sword AI
        // arms land (the state-driven deviation, ANALYSIS).
        let centre = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let size = 60.0 * p.scale;
        for num in [-std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4] {
            let (s, c) = (p.rot + num).sin_cos();
            let raw = centre + Vec2::new(c, s) * 70.0 * p.scale;
            let rx = (raw.x - size * 0.5) as i32;
            let ry = (raw.y - size * 0.5) as i32;
            let rw = size as i32;
            let rh = size as i32;
            let ax = rx as f32 + rw as f32 / 2.0;
            let ay = ry as f32 + rh as f32 / 2.0;
            out.push(((ax / 16.0) as i32, (ay / 16.0) as i32, rgb));
        }
    } else {
        // `:17327` — the general box: `boxPosition + (boxWidth/2, boxHeight/2)`
        // = `position + (w/2, h/2)` = the centre. (The whip branch `:17318`
        // never reaches here — `DefaultToWhip` sets no melee/ranged flag.)
        out.push((cx, cy, rgb));
    }
    out
}

/// The first-wave AI-arm `AddLight` sources this projectile contributes for
/// one frame, in C# call order (the lunar-hook arms append two), or an empty
/// list.
///
/// `p` is the slot's PRE-AI state (the caller samples at the pre-AI/pre-move
/// point, before the fused AI arms move/rewrite the slot); A05 C0357: for the
/// arms whose C# `AddLight` runs after the AI's own deterministic writes
/// (617/644/602/658/641/451/933/1100/1091/1117/1122/1038/1116/1098/1123) this
/// function re-applies those alpha/ai/localAI/Center updates first. The
/// 1091/1117/1122 Center `MoveTowards` target and 1115's channel flag are not
/// in this context — those anchors keep the pre-AI centre / ai[0]; `mounted_center` is the owner's
/// `MountedCenter` (the hooks' anchor, `Player.cs:3324`), resolved by the
/// feed for `owner == 0` to the local player (the e6 single-player fold) and
/// `None` otherwise; `disco` is the `Main.DiscoR/G/B` draw-pass snapshot the
/// 502 Meowmere tail reads (round 4, the 79 ProjLight `LightParams::disco`
/// precedent). Pure — no arm draws RNG and none mutates the slot, so
/// the feed's placement cannot move any stream.
pub(crate) fn proj_lights_a(
    p: &Projectile,
    mounted_center: Option<Vec2>,
    disco: [u8; 3],
) -> Vec<(i32, i32, [f32; 3])> {
    proj_lights_a_seeded(p, mounted_center, disco, false, false)
}

/// [`proj_lights_a`] with the two storm-lightning micro-seed flags
/// (`Main.moreLightningSeed` / `Main.noLightningSeed`, the
/// `world.micro_seeds` `MORE_LIGHTNING` / `NO_LIGHTNING` bits): the 1091
/// StormLightning trap's `GetLightningColor` green arm reads
/// `moreLightningSeed && noLightningSeed` (`Projectile.cs:40539-40544` in
/// 1.4.6.2). `proj_lights_a` passes `(false, false)` (the teal default,
/// faithful for every classic world) until the draw-side caller
/// (`app/frame/draw.rs:2108`, cross-file) threads the flags — audit 3 c1514.
/// The 490 NPC slice and the phaseblade `miscCounter` (audit 3 c1511/c1513)
/// likewise stay at their cross-file defaults here — use
/// [`proj_lights_a_ctx`] once the draw-side caller supplies them.
pub(crate) fn proj_lights_a_seeded(
    p: &Projectile,
    mounted_center: Option<Vec2>,
    disco: [u8; 3],
    more_lightning: bool,
    no_lightning: bool,
) -> Vec<(i32, i32, [f32; 3])> {
    proj_lights_a_ctx(
        p,
        ProjLightCtx {
            mounted_center,
            disco,
            more_lightning,
            no_lightning,
            cultist_npc: None,
            misc_counter: 0,
        },
    )
}

/// The draw-side context beyond the projectile slot that the light feed
/// reads: the owner's `MountedCenter` (lunar hooks), the `Main.DiscoR/G/B`
/// draw snapshot (502 Meowmere), the storm micro-seed flags (1091), the
/// `Main.npc[(int)ai[1]]` `(active, type)` pair of the 490 CultistRitual
/// `flag43` gate (`Projectile.cs:32895-32907`, audit 3 c1511), and
/// `Main.LocalPlayer.miscCounter` for the 1101/1102 rainbow phaseblades
/// (`Item.cs:41289`, audit 3 c1513).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjLightCtx {
    pub mounted_center: Option<Vec2>,
    pub disco: [u8; 3],
    pub more_lightning: bool,
    pub no_lightning: bool,
    /// `Some((active, type))` = the NPC at `ai[1]` resolved from `Main.npc`;
    /// `None` = the draw-side feed does not carry the NPC slice yet (the
    /// 490 arm keeps the slot-state fold).
    pub cultist_npc: Option<(bool, u16)>,
    /// `Main.LocalPlayer.miscCounter` (`Player.cs:3376`, 0..299).
    pub misc_counter: u32,
}

/// [`proj_lights_a`] with the full draw-side context (see [`ProjLightCtx`]).
pub(crate) fn proj_lights_a_ctx(
    p: &Projectile,
    ctx: ProjLightCtx,
) -> Vec<(i32, i32, [f32; 3])> {
    let ProjLightCtx {
        mounted_center,
        disco,
        more_lightning,
        no_lightning,
        cultist_npc,
        misc_counter,
    } = ctx;
    let mut out = Vec::new();
    let (cx, cy) = centre_tile(p);
    // The per-type arms, in source order. An arm whose kind has no
    // `proj_data` row is absent wholesale (the register above).
    if p.kind == 502 {
        // `:24517-24525` — AI_008's 502 Meowmere tail: `num73/74/75 =
        // Main.DiscoR/G/B / 255f`, then `AddLight(Center, (0.5+n)/2)` per
        // channel, unconditional. Round-4 activation — the row is W4-d75's
        // (`b59e3a874`, `:5732-5742`, keep-one); the disco cycle rides the
        // draw-pass snapshot (`App::disco`, the 79 ProjLight precedent).
        out.push((
            cx,
            cy,
            [
                (0.5 + disco[0] as f32 / 255.0) / 2.0,
                (0.5 + disco[1] as f32 / 255.0) / 2.0,
                (0.5 + disco[2] as f32 / 255.0) / 2.0,
            ],
        ));
    } else if p.kind == ORNAMENT_HOSTILE {
        // `:25108-25116` — `frame = (int)ai[1]` runs in the type-346 AI hook
        // BEFORE the frame-0 / else light pair at the centre. C0873: the
        // pre-AI feed reads the PRE-step slot, where `frame` still holds the
        // previous sub-step's value (stale on the first tick after spawn);
        // `ai[1]` is the value the C# assignment reads, so test `(int)ai[1]`.
        let rgb = if p.ai[1] as i32 == 0 {
            [0.25, 0.2, 0.0]
        } else {
            [0.15, 0.15, 0.15]
        };
        out.push((cx, cy, rgb));
    } else if p.kind == 1092 {
        // `:25651-25653` — AI_018's 1092 LibrarianSkeletonBook head:
        // `AddLight(Center, 0.3, 0.25, 0.1)` BEFORE the ai[0] state machine
        // (the rand frame pick at ai[0]==0 comes after — the light itself
        // is unconditional and RNG-free). Round-4 activation — the row +
        // the flight arm are W4-g5's (`96f074959`, `:10186-10194` +
        // `ai_librarian_book`, keep-one).
        out.push((cx, cy, [0.3, 0.25, 0.1]));
    } else if p.kind == THUNDER_SPEAR_BOLT {
        // `:28257` — the aiStyle-44 type-732 arm's unconditional centre
        // light (after the rand dust, which the feed does not take).
        out.push((cx, cy, [0.3, 0.6, 0.8]));
    } else if p.kind == DEADLY_SPHERE {
        // `:30090-30100` — `(int)ai[0] % 3 != 2` picks the warm/cool pair.
        let rgb = if (p.ai[0] as i32) % 3 != 2 {
            [0.8, 0.3, 0.1]
        } else {
            [0.3, 0.5, 0.7]
        };
        out.push((cx, cy, rgb));
    } else if p.kind == 466 {
        // `:32560-32563` — aiStyle-88's 466 CultistBossLightningOrbArc arm:
        // `frameCounter++` then the unconditional centre light (0.3, 0.45,
        // 0.5) — the same colour as the 580 else arm below. Round-4
        // activation — the row is W4-d53's (`c0dc7d37f`, `:5392-5403`:
        // the 580 shape + alpha 255, keep-one); the 466 AI branch stays
        // unported there (the dispatch runs the 580 machine), so the slot
        // keeps its spawn state — the light reads none of it (unconditional).
        out.push((cx, cy, [0.3, 0.45, 0.5]));
    } else if p.kind == VORTEX_RITUAL_BOLT {
        // `:32662-32672` — aiStyle-88's `else` arm: `type != 580` returns,
        // then `frameCounter++` and the unconditional centre light (the
        // sim's `ai_vortex_bolt` runs the wrap latch / wand around it).
        out.push((cx, cy, [0.3, 0.45, 0.5]));
    } else if p.kind == 451 {
        // `:31702-31703` — aiStyle-81's tail: `num655 = alpha / 255f`, then
        // `AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.3·n, 0.4·n,
        // 1·n)` — the truncate-FIRST anchor form. Rowed by W4-d9 (aiStyle 81,
        // alpha 255). A05 C0357: `AI_081` rewrites alpha in its state machine
        // (`:31487-31701`) BEFORE the light, so the pre-AI feed advances the
        // same alpha ledger (homing/strike ramps, pulse oscillation).
        if let Some(alpha) = post_ai_alpha_influx_waver(p) {
            let n = alpha as f32 / 255.0;
            out.push((
                (p.pos.x + p.w * 0.5) as i32 / 16,
                (p.pos.y + p.h * 0.5) as i32 / 16,
                [0.3 * n, 0.4 * n, 1.0 * n],
            ));
        }
    } else if p.kind == 464 {
        // `:32337-32412` — aiStyle-86's CultistBossIceMist pair. Rowed by
        // W4-d9 (aiStyle 86, alpha 255); the AI arm is unported, so the slot
        // keeps its spawn state (`ai[1] == 0` → the ring arm; the spin arm's
        // `:32374` light needs the `ai[1] == 1` spawn).
        if p.ai[1] == 1.0 {
            // `:32374` — the spin arm's centre light, before the `return`.
            out.push((cx, cy, [0.3, 0.75, 0.9]));
        } else {
            // `:32399-32405` — the 6-point ring: `spinningpoint2 =
            // (0, -720).RotatedBy(velocity.ToRotation()) * (ai[0] % 45 / 45)`,
            // each point `Center + spinningpoint2.RotatedBy(i · 2π/6)`. The
            // C# `RotatedBy` computes in double (`Utils.cs:1188-1196`); the
            // per-point dust draws after each light are the sim's skip.
            let centre = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            let rot = p.vel.to_angle() as f64;
            let (s, c) = rot.sin_cos();
            let base = Vec2::new((720.0 * s) as f32, (-720.0 * c) as f32)
                * (p.ai[0] % 45.0 / 45.0);
            for i in 0..6 {
                let a = (i as f64) * (std::f64::consts::PI * 2.0) / 6.0;
                let (s, c) = a.sin_cos();
                let pt = centre
                    + Vec2::new(
                        (base.x as f64 * c - base.y as f64 * s) as f32,
                        (base.x as f64 * s + base.y as f64 * c) as f32,
                    );
                out.push(((pt.x / 16.0) as i32, (pt.y / 16.0) as i32, [0.3, 0.75, 0.9]));
            }
        }
    } else if p.kind == CULTIST_BOSS_LIGHTNING_ORB {
        // `:32512` — aiStyle-88's 465 CultistBossLightningOrb: the
        // unconditional `(0.4, 0.85, 0.9)` centre light, emitted before the
        // `alpha >= 150` wake gate and the frame counter. Rowed (F8-1,
        // `data.rs:4700`) with its AI wired (`ai_cultist_lightning_orb`).
        out.push((cx, cy, [0.4, 0.85, 0.9]));
    } else if p.kind == 490 {
        // `Projectile.cs:32885-32908` (1.4.6.2) — aiStyle-89's CultistRitual
        // tail: `flag43` gates the light (and `Kill()`s when true).
        // * `ai[1] == -1`: `flag43` stays false unless `alpha == 255`
        //   (`:32886-32892`);
        // * otherwise: `flag43 = !(ai[1] >= 0f) || !Main.npc[(int)ai[1]].active`
        //   and then `flag43 = true` unless that NPC's `type` is 439, 454
        //   or 521 (`:32895-32899`) — so the light fires only for an ACTIVE
        //   trio NPC (`:32907`);
        // * the light colour is `AddLight(Center, 1.1, 0.9, 0.4)` (`:32907`).
        // With `cultist_npc: None` (the draw-side feed carries no NPC slice
        // yet, cross-file) the `ai[1] >= 0` arm keeps the old slot-state
        // fold; `Some((active, kind))` applies the C# gate (audit 3 c1511).
        let lit = if p.ai[1] == -1.0 {
            p.alpha != 255
        } else if p.ai[1] >= 0.0 {
            match cultist_npc {
                Some((active, kind)) => active && matches!(kind, 439 | 454 | 521),
                None => true,
            }
        } else {
            false
        };
        if lit {
            out.push((cx, cy, [1.1, 0.9, 0.4]));
        }
    } else if p.kind == 492 {
        // `:32933` — aiStyle-90's MagicLantern: `AddLight(base.position,
        // 0.35, 0.35, 0.1)` — the TOP-LEFT anchor (the quotient truncation on
        // the raw position), unconditional after the direction copy (the
        // only early exit is the owner-dead `Kill()` without a return — the
        // C# keeps running the arm). Rowed by W4-d9 (aiStyle 90).
        out.push((
            (p.pos.x / 16.0) as i32,
            (p.pos.y / 16.0) as i32,
            [0.35, 0.35, 0.1],
        ));
    } else if p.kind == 518 {
        // `:33512` — aiStyle-94's CoinPortal tail: `(0.8·0.3, 181/255·0.3,
        // 72/255·0.3)` at the centre, unconditional (the `ai[0] == 240`
        // Kill has no return; the surrounding rand dust / coin spawns are
        // the sim's skips). Rowed by W4-d10 (aiStyle 94, alpha 255).
        out.push((cx, cy, [0.8 * 0.3, 181.0 / 255.0 * 0.3, 72.0 / 255.0 * 0.3]));
    } else if p.kind == 575 {
        // `:34142` — aiStyle-107's 575 NebulaSphere arm: (0.5, 0.1, 0.3) at
        // the centre, unconditional inside the type block (the rand dust
        // loop after it can `return`, but the light precedes it). Rowed by
        // W4-d11 (aiStyle 107, alpha 255).
        out.push((cx, cy, [0.5, 0.1, 0.3]));
    } else if p.kind == RAINBOW_CRYSTAL_EXPLOSION {
        // `:34812` + `:34836-34838` — `newColor3 =
        // Main.hslToRgb(ai[0], 1f, 0.5f)` computed at the arm head; the
        // light fires at `alpha == 0` after the `alpha -= 8` fade
        // (`:34828-34835`, the sim's `ai_rainbow_crystal_shard` runs it).
        // A05 C0357: feed is pre-AI, so apply the tick's fade first.
        // `ToVector3()` divides the bytes by 255, then × 0.5.
        if post_ai_alpha_fade8(p) == 0 {
            let c = crate::ui::color::hsl_to_rgb(p.ai[0] as f64, 1.0, 0.5, 255);
            out.push((
                cx,
                cy,
                [
                    c[0] as f32 / 255.0 * 0.5,
                    c[1] as f32 / 255.0 * 0.5,
                    c[2] as f32 / 255.0 * 0.5,
                ],
            ));
        }
    } else if p.kind == 602 {
        // `:34943-34977` — aiStyle-114's gate (602 PortalGunGate): the GATE
        // reads `GetPortalColor(owner, (int)ai[1])` (ai[1], not ai[0]), the
        // −25 fade, then the light at `alpha == 0` anchored
        // `Center + velocity*3`. Rowed by W4-d12 (`:6511-6520`); its
        // `ai_portal_gate` runs the fade. A05 C0357: the C# light tests the
        // alpha AFTER `alpha -= 25` (`:34970-34977`), so the pre-AI feed
        // applies the same decrement (floor 0). The colour is the same
        // single-player portal hue the 601 bolt reads.
        if post_ai_alpha_sub25(p) == 0 {
            let centre = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            let lead = centre + p.vel * 3.0;
            let c = portal_color(p.ai[1] as i32);
            out.push((
                (lead.x / 16.0) as i32,
                (lead.y / 16.0) as i32,
                [
                    c[0] as f32 / 255.0 * 0.5,
                    c[1] as f32 / 255.0 * 0.5,
                    c[2] as f32 / 255.0 * 0.5,
                ],
            ));
        }
    } else if p.kind == TERRARIAN_BEAM {
        // `:34991` — aiStyle-115's head light, unconditional (the style's
        // only rowed kind is the 604).
        out.push((cx, cy, [0.075, 0.3, 0.15]));
    } else if p.kind == 612 || p.kind == 953 {
        // `:35038` + `:35062-35064` — aiStyle-117's `flag58` trio
        // (612/953/978): (0.9, 0.8, 0.6) at the centre, unconditional inside
        // the flag. The 612 SolarWhipSwordExplosion / 953 DaybreakExplosion
        // are rowed by W4-d12; the 978 Volcano keeps no row (its aiStyle-189
        // arm is d19's decade, still unported), so the third term stays
        // unreachable. The d12 explosion arm runs the −63 fade; the light
        // itself is ungated.
        out.push((cx, cy, [0.9, 0.8, 0.6]));
    } else if p.kind == NEBULA_ARCANUM {
        // `:35387-35389` — aiStyle-118's tail: `alpha < 150` gates the
        // centre light (the sim's `ai_nebula_arcanum` runs the −15 fade).
        // A05 C0357: the C# test reads alpha AFTER `alpha -= 15` (`:35233`),
        // so the pre-AI feed applies the same decrement (floor 0).
        if post_ai_alpha_step15(p) < 150 {
            out.push((cx, cy, [0.7, 0.2, 0.6]));
        }
    } else if p.kind == 658 {
        // `:36693` + `:36753-36755` — aiStyle-128's SandnadoHostileMark:
        // `newColor4 = new Color(255,255,255)` at the head, the light at
        // `alpha == 0` = `white.ToVector3() * 0.5f`. Rowed by W4-d13
        // (`:7071-7082`); its `ai_sandnado_mark` runs the −8/+16 fade.
        // A05 C0357: the pre-AI feed replays the AI's deterministic writes
        // before the light — the first-tick tile-grid Center snap
        // (`:36723-36729`, localAI[0] == 0) and the localAI[1] < 33 fade-in /
        // > 103 fade-out (`:36731-36752`).
        let mut centre = slot_center(p);
        if p.local_ai[0] == 0.0 {
            let tx = (centre.x as i32) >> 4;
            let ty = (centre.y as i32) >> 4;
            centre = Vec2::new(tx as f32 * 16.0 + 8.0, ty as f32 * 16.0 + 8.0);
        }
        let mut a = p.alpha;
        if p.local_ai[1] < 33.0 {
            if a > 0 {
                a -= 8;
            }
            if a < 0 {
                a = 0;
            }
        }
        if p.local_ai[1] > 103.0 {
            if a < 255 {
                a += 16;
            }
            if a > 255 {
                a = 255;
            }
        }
        if a == 0 {
            out.push(((centre.x / 16.0) as i32, (centre.y / 16.0) as i32, [0.5, 0.5, 0.5]));
        }
    } else if p.kind == MOONLORD_TURRET {
        // `:37686` — AI_123's 641 arm: `(0.3, 0.9, 0.7) * this.Opacity`.
        // `Opacity` is the `1 - alpha/255` view (`Projectile.cs:543-553`);
        // the sim's `ai_floating_turrets` runs the −5 fade and the scale
        // pin before this read. A05 C0357: the light reads Opacity AFTER
        // `alpha -= 5` (`:37675-37686`), so the pre-AI feed applies it.
        let post_alpha = post_ai_alpha_sub5(p);
        let opacity = 1.0 - post_alpha as f32 / 255.0;
        out.push((cx, cy, [0.3 * opacity, 0.9 * opacity, 0.7 * opacity]));
    } else if p.kind == 1115 {
        // `:37638` — AI_208_GlacierFangShot's tail:
        // `(0.2,0.5,0.8) * Utils.Remap(ai[0], 0, 60, 0.5, 1)`, unconditional.
        // Rowed by W4-d21 (`:10401-10411`); its `ai_glacier_fang_shot` runs
        // the channel charge that advances ai[0].
        let n = remap(p.ai[0], 0.0, 60.0, 0.5, 1.0);
        out.push((cx, cy, [0.2 * n, 0.5 * n, 0.8 * n]));
    } else if p.kind == 731 {
        // `:38449` — AI_029's 731 ThunderStaffShot arm (after the rand
        // dust): `AddLight(Center, 0.2, 0.5, 0.7)`, unconditional (audit 4
        // c14211). No `proj_data` row yet; the slot gate keeps it dormant.
        out.push((cx, cy, [0.2, 0.5, 0.7]));
    } else if let Some(rgb) = gem_bolt_light(p.kind) {
        // `:38592-38638` — AI_029_GemStaffs_ActuallyGemStaffs' tail:
        // `num23 = 1f`, the per-gem switch on `num24 = (type - 121 + 86)
        // - 85` (the 597 amber remaps `num = 262` first, `:38459-38463`),
        // then `AddLight(Center, num23·num25, num23·num26, num23·num27)`.
        // The 1120 ForbiddenMinionShot's untinted default is (1,1,1) — its
        // row is aiStyle 29 (`data.rs:6275`), so it reaches this tail.
        out.push((cx, cy, rgb));
    } else if p.kind == 1105 {
        // `:39112` — AI_205_RemoteControlCar's tail: `Vector3.One * 0.3f`
        // at the centre, unconditional (after the speed clamp). Rowed by
        // W4-d21 (`:10294-10301`); its `ai_remote_control_car` runs the
        // input-bit drive. The light is RNG-free.
        out.push((cx, cy, [0.3, 0.3, 0.3]));
    } else if p.kind == 1098 || p.kind == 1123 {
        // `:39239-39244` + `:39310` + `:39361` — AI_204_Digtoise: the light
        // lives in the `flag8 = ai[0] in {1,2,3}` block (the mining states)
        // AND behind `ai[1] > num4` (`num4 = 40`), tested BEFORE the tick's
        // increments: the first ~41 frames of a mining phase increment ai[1]
        // and return before the light (`:39379-39388`), so they are dark in
        // C#. The appear (0) / despawn (4) / petting (5) states return before
        // it too. (0.3, 0.3, 0.1) at the centre. Rowed by W4-d21
        // (`:10241-10250` / `:10504-10513`); its `ai_digtoise` drives the
        // ai[0] state machine. A05 C0357: the C# light gate at `:39310` reads
        // the PRE-increment `ai[1] > 40` (`num4 = 40`, `:39263`; the
        // `ai[1]++` at `:39379-39381`/`:39388` runs AFTER the light block), so
        // the pre-AI feed tests `> 40`, not `> 42`.
        if matches!(p.ai[0] as i32, 1 | 2 | 3) && p.ai[1] > 40.0 {
            out.push((cx, cy, [0.3, 0.3, 0.1]));
        }
    } else if p.kind == 1091 || p.kind == 1117 || p.kind == 1122 {
        // `:40448-40451` — AI_203_StormLightning's tail:
        // `GetLightningColor(type).ToVector3() * num9`, where
        // `num9 = sqrt(1 - (Remap(ai[1]/num, 0, 0.5, 0, 1) - 1)^2) * 0.3`
        // and `num = 240` (1091 trap / 1122 ArcSurge) or `30` (1117 weapon,
        // the only override). Rowed by W4-d21 for 1091/1117
        // (`:10175-10185` / `:10427-10436`) and by `ARC_SURGE`
        // (`data.rs:5511`, red (255,60,60), timeLeft 1); its
        // `ai_storm_lightning` runs the ai[1] age counter. The 1091's
        // `moreLightningSeed && noLightningSeed` green (`Projectile.cs:40539-40544`)
        // rides the two flags of `proj_lights_a_seeded` (both required; the
        // plain `proj_lights_a` passes false/false → teal default).
        // A05 C0357: the C# does `ai[1]++` (`:40442`) BEFORE `num7 = ai[1] /
        // num` (`:40447`), so the pre-AI feed samples `ai[1] + 1`.
        // (Center's MoveTowards target is not in this feed's ctx — the
        // anchor stays the pre-AI centre; recorded in the A05 C0357 report.)
        let num = if p.kind == 1117 { 30.0 } else { 240.0 };
        let num7 = (p.ai[1] + 1.0) / num;
        let num8 = remap(num7, 0.0, 0.5, 0.0, 1.0);
        let num9 = (1.0 - (num8 - 1.0) * (num8 - 1.0)).sqrt() * 0.3;
        let c = lightning_color(p.kind, more_lightning, no_lightning);
        out.push((
            cx,
            cy,
            [
                c[0] as f32 / 255.0 * num9,
                c[1] as f32 / 255.0 * num9,
                c[2] as f32 / 255.0 * num9,
            ],
        ));
    } else if p.kind == 1078 {
        // `:40712` — AI_199_MeteorOre's light: (1, 0, 0) at the centre,
        // unconditional (the surrounding dust draws rand, the light does
        // not). Rowed by W4-d20 (`:10067-10077`); its `ai_meteor_ore` runs
        // the spin. The hostile+friendly trap keeps both flags.
        out.push((cx, cy, [1.0, 0.0, 0.0]));
    } else if p.kind == 567 || p.kind == 568 {
        // `:40719-40721` — AI_105_SporeSac's HEAD: `num = (1 - alpha/255) *
        // scale`, then `(0.2·n, 0.275·n, 0.075·n)` at the centre — BEFORE the
        // same tick's breathing scale write (`:40730`/`:40734`) and the
        // alpha fade (`:40831`/`:40782`), so the feed reads the sub-step's
        // PRE values (`prev_alpha`/`prev_scale`, audit 4 A04-0098). Rowed
        // by W4-d11 (aiStyle 105, alpha 255 → dark at the spawn tick until
        // the AI arm's fade runs).
        let n = (1.0 - p.prev_alpha as f32 / 255.0) * p.prev_scale;
        out.push((cx, cy, [0.2 * n, 0.275 * n, 0.075 * n]));
    } else if p.kind == 1038 || p.kind == 1116 {
        // `:41141-41189` — AI_196_Petal. `vector` = (0.5, 0, 0.2) for the
        // 1038 FlowerWhipPetal, (0, 0.6, 0.6) for the 1116 PetalstormShot.
        // The C# captures `flag = ai[0] < 20` at the head (`:41144`) BEFORE
        // the `ai[0]++` (`:41177`), so the post-step slot reads the boundary
        // shifted by one: site 40 (`:41183`) fires for `10 <= ai[0] <= 20`
        // (the pre-increment `ai[0] >= 10` gate), full `vector`; site 41
        // (`:41189`) is the 1116's `ai[0] > 20` half, scaled by
        // `Remap(timeLeft, 120, 0, 1, 0)`. Rowed by W4-d20 (`:9793-9806` /
        // `:10413-10425`); its `ai_petal` runs the age counter. The 248
        // FlowerPowPetal is aiStyle 1 and never reaches this style.
        // A05 C0357: the feed is pre-AI, so `ai[0]` is the PRE-increment
        // value; C# checks `flag = ai[0] < 20` BEFORE `ai[0]++` (`:41144`,
        // `:41177`), then `ai[0] >= 10` AFTER it — so the drift half lights
        // for pre-ai[0] in [9, 20) and the 1116 fade half starts at 20.
        let vector = if p.kind == 1116 {
            [0.0, 0.6, 0.6]
        } else {
            [0.5, 0.0, 0.2]
        };
        if p.ai[0] < 20.0 {
            if p.ai[0] + 1.0 >= 10.0 {
                out.push((cx, cy, vector));
            }
        } else if p.kind == 1116 {
            let n = remap(p.time_left as f32, 120.0, 0.0, 1.0, 0.0);
            out.push((cx, cy, [vector[0] * n, vector[1] * n, vector[2] * n]));
        }
    } else if p.kind == 614 {
        // `:41568-41570` — AI_113_TargetSticker's tail: (0.2, 0.6, 0.7) at
        // the centre, unconditional (after the state machine). Rowed by
        // W4-d12 F1 (`:6611-6619`).
        out.push((cx, cy, [0.2, 0.6, 0.7]));
    } else if p.kind == 636 {
        // `:41572-41574` — AI_113's 636 Daybreak arm: (0.8, 0.7, 0.4) at
        // the centre, unconditional. Rowed by W4-d12 F1 (`:6838-6849`).
        out.push((cx, cy, [0.8, 0.7, 0.4]));
    } else if p.kind == 756 {
        // `:52382-52384` — AI_157's `type == 756` SharpTears tail:
        // `AddLight(Center, (0.5, 0.1, 0.1) * scale)`, unconditional (audit
        // 4 c14212). No `proj_data` row yet; the slot gate keeps it dormant.
        out.push((cx, cy, [0.5 * p.scale, 0.1 * p.scale, 0.1 * p.scale]));
    } else if p.kind == 1020 {
        // `:41717` — AI_195_JimsDrone's tail: `Vector3.One * 0.3f` at the
        // centre, unconditional (after the speed clamp). Rowed by W4-d20
        // (`:9659-9665`); its `ai_jims_drone` runs the input-bit flight.
        out.push((cx, cy, [0.3, 0.3, 0.3]));
    } else if p.kind == 985 {
        // `:42477-42479` — AI_191_TrueNightsEdge's 985 TerraBlade2Shot arm
        // (AFTER the `type != 985` return at `:42428`): the lead anchor
        // `Center + rotation.ToRotationVector2() * 85 * scale`, colour
        // `new Color(64, 220, 96)`. Rowed by W4-d20 (`:9405-9421`); its
        // `ai_true_nights_edge` runs the rot/scale choreography. The 973
        // TrueNightsEdge returns before this light (it has none).
        let centre = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let (s, c) = p.rot.sin_cos();
        let lead = centre + Vec2::new(c, s) * 85.0 * p.scale;
        out.push((
            (lead.x / 16.0) as i32,
            (lead.y / 16.0) as i32,
            [64.0 / 255.0, 220.0 / 255.0, 96.0 / 255.0],
        ));
    } else if p.kind == 1126 {
        // `:42893-42898` — AI_190_NightsEdge's 1126 ChlorophyteClaymoreBlade
        // arm: `new Color(0, 96, 0)`, lerped toward (34, 128, 0) by
        // `num = localAI[0] / ai[1]` when `localAI[2] == 1` (the ground-bloom
        // latch the first-tick block sets at `vel.y == 0`). Rowed by W4-d19
        // (`:10543-10558`); its `ai_nights_edge` runs the latch + age. The 972
        // NightsEdge has no light arm (the wave-1 register misattributed it).
        let mut rgb = [0.0, 96.0 / 255.0, 0.0];
        if p.local_ai[2] == 1.0 {
            let num = if p.ai[1] != 0.0 { p.local_ai[0] / p.ai[1] } else { 0.0 };
            // XNA's Color.Lerp truncates each byte (`(byte)MathHelper.Lerp`,
            // the 835 tiger precedent): R = (byte)(34·num), G = (byte)(96+32·num).
            rgb = [
                (34.0 * num) as u8 as f32 / 255.0,
                (96.0 + (128.0 - 96.0) * num) as u8 as f32 / 255.0,
                0.0,
            ];
        }
        out.push((cx, cy, rgb));
    } else if p.kind == 984 {
        // `:42921-42923` — AI_190's 984 TerraBlade2 arm: `new Color(15, 84,
        // 125)` at the centre, unconditional. Rowed by W4-d19 (`:9388-9404`).
        out.push((cx, cy, [15.0 / 255.0, 84.0 / 255.0, 125.0 / 255.0]));
    } else if p.kind == 933 || p.kind == 1100 {
        // `:43941-43944` — AI_182_FinalFractal's first-second trail: the
        // profile colour `trailColor` (the `(int)ai[1]` sword-id lookup),
        // `vector4 * 0.5 * Opacity` at the centre + `Lerp(One, vector4, 0.7)
        // * Opacity * 0.15` at the owner's MountedCenter. Rowed by W4-d19
        // (`:8857-8873` / `:10265-10281`); its `ai_final_fractal` runs the
        // orbit + the opacity window. The light reads the slot's PRE-STEP
        // Opacity (`1 - prev_alpha/255`, the alpha before this sub-step's
        // `set_opacity`); the mounted half needs the owner anchor. The C#
        // writes `this.Opacity` only after both lights (`:43946`), which
        // `prev_alpha` now mirrors (audit 4 c14224).
        // A05 C0357: the C# light sits after the AI's `localAI[0] += num`
        // (`:43893`, kill at >= 120 returns first) and after `Center = ...`
        // (`:43918`), and the trail window is `localAI[0] / 60 < 1`
        // (`:43926`, `:43900`). The pre-AI feed replays that deterministic
        // orbit update in `post_ai_final_fractal` and anchors the centre
        // light at the post-AI Center.
        if let Some((local0, center_post)) = post_ai_final_fractal(p, mounted_center) {
            if local0 / 60.0 < 1.0 {
                let opacity = 1.0 - p.prev_alpha as f32 / 255.0;
                let tc = final_fractal_trail_color(p.ai[1] as i32);
                let v4 = [
                    tc[0] as f32 / 255.0,
                    tc[1] as f32 / 255.0,
                    tc[2] as f32 / 255.0,
                ];
                out.push((
                    (center_post.x / 16.0) as i32,
                    (center_post.y / 16.0) as i32,
                    [v4[0] * 0.5 * opacity, v4[1] * 0.5 * opacity, v4[2] * 0.5 * opacity],
                ));
                if let Some(mc) = mounted_center {
                    let v5 = [
                        1.0 + (v4[0] - 1.0) * 0.7,
                        1.0 + (v4[1] - 1.0) * 0.7,
                        1.0 + (v4[2] - 1.0) * 0.7,
                    ];
                    out.push((
                        (mc.x / 16.0) as i32,
                        (mc.y / 16.0) as i32,
                        [v5[0] * opacity * 0.15, v5[1] * opacity * 0.15, v5[2] * opacity * 0.15],
                    ));
                }
            }
        }
    } else if p.kind == 535 {
        // `:44612` — AI_100_Medusa's 535 MedusaHead tail: (0.9, 0.75, 0.1)
        // at the centre, unconditional inside the type block (the only
        // early return is the local-owner `!player.channel` Kill — the
        // feed carries no channel state, so the light reads every live
        // slot; the channel gate lands with the AI arm, ANALYSIS round 3).
        // Rowed by W4-d10 (aiStyle 100).
        out.push((cx, cy, [0.9, 0.75, 0.1]));
    } else if p.kind == STARDUST_GUARDIAN {
        // `:44662` — AI_120's 623 arm: (0.9, 0.9, 0.7) at the centre,
        // unconditional inside the `flag` (623) block.
        out.push((cx, cy, [0.9, 0.9, 0.7]));
    } else if p.kind == NORTH_POLE {
        // `:46037` — AI_019_Spears' 342 arm: (0.65, 0.9, 1) at the centre,
        // unconditional (the trailing dust is the documented skip).
        out.push((cx, cy, [0.65, 0.9, 1.0]));
    } else if p.kind == SPARKLE_GUITAR {
        // `:46588` — AI_167's 856 arm: `Color.HotPink.ToVector3() * 0.3f`.
        // XNA's HotPink is (255, 105, 180); ToVector3 divides by 255.
        out.push((
            cx,
            cy,
            [
                255.0 / 255.0 * 0.3,
                105.0 / 255.0 * 0.3,
                180.0 / 255.0 * 0.3,
            ],
        ));
    } else if p.kind == 855 {
        // `Projectile.cs:48413-48417` — the 855 ReleaseLantern's single
        // `Lighting.AddLight(Center, (1, 0.6, 0.1) * (1 - alpha/255))` is
        // emitted by the draw-side W4-c39 graft (`app/frame/draw.rs:2121-2130`),
        // not this feed: the duplicate feed arm was removed (audit 3 c1512).
    } else if p.kind == 1127 {
        // `:47646-47649` — AI_161_RapierStabs' 1127 ChlorophyteSaberStab
        // arm: `new Color(32, 108, 0, 0)` at the centre (the A=0 does not
        // touch ToVector3's RGB). Rowed by W4-d17 (`:10559-10564`,
        // DefaultToShortsword); its `ai_rapier_stabs` runs the thrust.
        out.push((cx, cy, [32.0 / 255.0, 108.0 / 255.0, 0.0]));
    } else if p.kind == STORM_TIGER_1 || p.kind == STORM_TIGER_2 || p.kind == STORM_TIGER_3 {
        // `:49271-49292` — AI_067's `flag3` block, gated on `ai[0] != 4f`
        // (the special-attack state). The tiger AI arm is deferred (the
        // dispatch gates 833-835 out of `ai_freaking_pirates`), so `ai[0]`
        // keeps its spawn value; a default spawn reads 0 (≠ 4) and the light
        // is live, a spawn into the attack state reads 4 and stays dark. The
        // colour/gate are faithful to the slot state (the e6 LaserDrill
        // ported-but-dark precedent, here state-driven; ANALYSIS records it).
        if p.ai[0] != 4.0 {
            let rgb = match p.kind {
                // `:49283` — 833: `Vector3.One * 0.5f`.
                STORM_TIGER_1 => [0.5, 0.5, 0.5],
                // `:49287` — 834: `Vector3.One * 0.8f`.
                STORM_TIGER_2 => [0.8, 0.8, 0.8],
                // `:49291` — 835: `Color.Lerp(Main.OurFavoriteColor,
                // Color.White, 0.8f).ToVector3() * 1f`. OurFavoriteColor is
                // (255, 231, 69) (`Main.cs:66748`); XNA's Color.Lerp truncates
                // each byte (`(byte)MathHelper.Lerp`), giving (255, 250, 217).
                _ => [
                    255.0 / 255.0,
                    250.0 / 255.0,
                    217.0 / 255.0,
                ],
            };
            out.push((cx, cy, rgb));
        }
    } else if p.kind == CRIMSON_HEART {
        // `:50338-50340` — AI_067's `type == 500` arm: (0.9, 0.1, 0.3) at
        // the centre, unconditional.
        out.push((cx, cy, [0.9, 0.1, 0.3]));
    } else if p.kind == ANTI_GRAVITY_HOOK {
        // `:53506-53508` — AI_007's 446 arm: `AddLight(mountedCenter, 0,
        // 0.4, 0.3)`. The `PlotTileLine` rope spread (`:53515`) is the
        // light-map write with no port — skipped (the 870 FloodFillTile
        // precedent). The anchor is the owner's MountedCenter, not the
        // hook's centre.
        if let Some(mc) = mounted_center {
            out.push(((mc.x / 16.0) as i32, (mc.y / 16.0) as i32, [0.0, 0.4, 0.3]));
        }
    } else if p.kind == LUNAR_HOOK_SOLAR
        || p.kind == LUNAR_HOOK_VORTEX
        || p.kind == LUNAR_HOOK_NEBULA
        || p.kind == LUNAR_HOOK_STARDUST
    {
        // `:53525-53547` — AI_007's 646-649 arm: the per-kind colour, then
        // `AddLight(mountedCenter, vector2)` + `AddLight(Center, vector2)`
        // (the pair, in that order). The `PlotTileLine` rope spread
        // (`:53546`) skipped.
        let rgb = match p.kind {
            LUNAR_HOOK_SOLAR => [0.7, 0.5, 0.1],   // `:53530-53532`
            LUNAR_HOOK_VORTEX => [0.0, 0.6, 0.7],  // `:53533-53535`
            LUNAR_HOOK_NEBULA => [0.6, 0.2, 0.6],  // `:53536-53538`
            _ => [0.6, 0.6, 0.9],                  // `:53539-53541` (649)
        };
        if let Some(mc) = mounted_center {
            out.push(((mc.x / 16.0) as i32, (mc.y / 16.0) as i32, rgb));
        }
        out.push((cx, cy, rgb));
    } else if (715..=718).contains(&p.kind) {
        // A07-0186 / `:53802` — AI_147_Celeb2Rocket's head:
        // `AddLight(Center, GetCeleb2Color().ToVector3() * 0.5f)`. The
        // palette is the `(int)ai[0]` switch (`:53451-53464`); the FNA
        // `Color.Transparent` default is `new Color(0)` = (0,0,0,0), so
        // ToVector3() is (0,0,0) → zero light (still appended).
        let c = celeb2_color(p.ai[0] as i32);
        out.push((
            cx,
            cy,
            [
                c[0] as f32 / 255.0 * 0.5,
                c[1] as f32 / 255.0 * 0.5,
                c[2] as f32 / 255.0 * 0.5,
            ],
        ));
    } else if p.kind == CANNON_EXPLOSIVE {
        // `:55006-55011` — AI_001's 601 arm:
        // `AddLight(Center + velocity*3, GetPortalColor(owner, ai[0]) * 0.5)`.
        // The portal teleport AI is unported, so `ai[0]` keeps its spawn
        // value (the e6 ported-but-dark precedent); the single-player
        // `netMode == 0` fold (`PortalHelper.cs:381-384`) picks the orange
        // hue at portal 0 and the blue at portal != 0. The lead anchor is
        // `Center + velocity*3`, quotient-truncated.
        let centre = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let lead = centre + p.vel * 3.0;
        let c = portal_color(p.ai[0] as i32);
        out.push((
            (lead.x / 16.0) as i32,
            (lead.y / 16.0) as i32,
            [
                c[0] as f32 / 255.0 * 0.5,
                c[1] as f32 / 255.0 * 0.5,
                c[2] as f32 / 255.0 * 0.5,
            ],
        ));
    } else if matches!(
        p.kind,
        1059..=1064 | 1065..=1070 | 1071 | 1072 | 1075 | 1076 | 1101 | 1102
    ) {
        // `:39669-39676` — AI_003's phaseblade/phaser pair, inside the
        // `Sets.IsAPhaseblade` block (`ProjectileID.cs:33`, the 19-kind set):
        // `color = Item.GetPhaseColor(type) * 0.5f` (the truncating byte
        // `Color * 0.5f`), then `AddLight((int)(Center.X / 16f),
        // (int)(Center.Y / 16f), r, g, b)` and the SAME colour at
        // `(int)(Center.Y / 16f) - 1`. The `type != 1074` gate (`:39673`)
        // excludes the 1074 (it has a row but lights nothing). The
        // 1101/1102 rainbow sabers read
        // `Main.LocalPlayer.miscCounterNormalized` (`Item.cs:41289`) through
        // `ctx.misc_counter` (audit 3 c1513).
        let c = phase_blade_color(p.kind, misc_counter);
        let rgb = [
            (c[0] as f32 * 0.5) as u8 as f32 / 255.0,
            (c[1] as f32 * 0.5) as u8 as f32 / 255.0,
            (c[2] as f32 * 0.5) as u8 as f32 / 255.0,
        ];
        out.push((cx, cy, rgb));
        out.push((cx, cy - 1, rgb));
    }
    out
}

/// `Item.GetPhaseColor(type)` (`Item.cs:41243-41300`): the nine-entry
/// `_phaseColors` ramp (1059-1064, 1071, 1075, 1059 again — the phasers
/// 1065-1070/1072/1076 share their blade's hue). The bytes are the FNA
/// `Color(float, float, float)` constructor: `Math.Round(MathHelper.Clamp(v,
/// 0f, 1f) * 255f)` with .NET banker's rounding — NOT a truncation
/// (0.1 → 25.5 → 26, 0.5 → 127.5 → 128, 0.9 → 229.5 → 230; `:41358`).
/// The 1101/1102 rainbow pair is `Utils.MultiLerp(miscCounterNormalized,
/// _phaseColors)` (`:41289`) with `miscCounterNormalized = miscCounter /
/// 300f` (`Player.cs:3376`), so it walks the same rounded palette.
/// `ui/slot.rs::PHASE_COLORS` carries the same rounded bytes for the item-glow
/// path; the light keeps its own exact table here so the projectile colour
/// matches C# 1.4.6.2.
pub(crate) fn phase_blade_color(kind: u16, misc_counter: u32) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 9] = [
        [26, 128, 255],  // 1059: (0.1, 0.5, 1.2)
        [255, 51, 26],   // 1060: (1, 0.2, 0.1)
        [26, 255, 51],   // 1061: (0.1, 1, 0.2)
        [204, 26, 255],  // 1062: (0.8, 0.1, 1)
        [204, 230, 255], // 1063: (0.8, 0.9, 1)
        [204, 204, 0],   // 1064: (0.8, 0.8, 0)
        [230, 128, 0],   // 1071: (0.9, 0.5, 0)
        [255, 26, 102],  // 1075: (1.05, 0.1, 0.4)
        [26, 128, 255],  // 1059 again
    ];
    match kind {
        1059 | 1065 => PALETTE[0],
        1060 | 1066 => PALETTE[1],
        1061 | 1067 => PALETTE[2],
        1062 | 1068 => PALETTE[3],
        1063 | 1069 => PALETTE[4],
        1064 | 1070 => PALETTE[5],
        1071 | 1072 => PALETTE[6],
        1075 | 1076 => PALETTE[7],
        1101 | 1102 => {
            // `Player.UpdateMiscCounter` (`:29538-29545`) wraps at 300;
            // `miscCounterNormalized = miscCounter / 300f` (`:3376`).
            let percent = (misc_counter % 300) as f32 / 300.0;
            phase_multi_lerp(percent, &PALETTE)
        }
        _ => [255, 255, 255], // Color.White
    }
}

/// `Utils.MultiLerp(float percent, params Color[] colors)` (`Utils.cs:292-303`)
/// over the rounded phase palette: the 1/(n-1) band walk, then `Color.Lerp`
/// (`(byte)(a + (b - a) * amount)`, truncating).
fn phase_multi_lerp(percent: f32, palette: &[[u8; 3]]) -> [u8; 3] {
    let num = 1.0f32 / (palette.len() as f32 - 1.0);
    let mut num2 = num;
    let mut num3 = 0usize;
    while percent / num2 > 1.0 && num3 < palette.len() - 2 {
        num2 += num;
        num3 += 1;
    }
    let amount = (percent - num * num3 as f32) / num;
    let (a, b) = (palette[num3], palette[num3 + 1]);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount) as i32 as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2])]
}

/// A07-0186 / `Projectile.GetCeleb2Color` (`Projectile.cs:53451-53464`): the
/// `(int)ai[0]` palette — FNA's named colours as bytes. The default is
/// `Color.Transparent` = `new Color(0)` = (0,0,0,0) (FNA `Color.cs`), so
/// `Color.ToVector3()` is (0,0,0) and the default light is black, not white.
fn celeb2_color(state: i32) -> [u8; 3] {
    match state {
        0 => [255, 0, 0],       // Color.Red
        1 => [255, 140, 0],     // Color.DarkOrange
        2 => [255, 215, 0],     // Color.Gold
        3 => [50, 205, 50],     // Color.LimeGreen
        4 => [65, 105, 225],    // Color.RoyalBlue
        5 => [80, 20, 180],     // `new Color(80, 20, 180)`
        6 => [255, 105, 180],   // Color.HotPink
        _ => [0, 0, 0],         // Color.Transparent = FNA `new Color(0)` (0,0,0,0)
    }
}

/// `PortalHelper.GetPortalColor(player, portal)` (`PortalHelper.cs:378-392`)
/// in the single-player `netMode == 0` fold: portal 0 is
/// `hslToRgb(0.12, 1, 0.5)` (orange), any other portal is
/// `hslToRgb(0.52, 1, 0.6)` (blue). The `A = 66` write does not touch RGB.
fn portal_color(portal: i32) -> [u8; 3] {
    let c = if portal != 0 {
        crate::ui::color::hsl_to_rgb(0.52, 1.0, 0.6, 255)
    } else {
        crate::ui::color::hsl_to_rgb(0.12, 1.0, 0.5, 255)
    };
    [c[0], c[1], c[2]]
}

/// `Projectile.GetLightningColor(type)` (`Projectile.cs:40531-40547`): the
/// 1117 LightningStrikeShot is (60, 120, 255), the 1122 ArcSurge (255, 60, 60),
/// the 1091 StormLightning trap (80, 220, 80) ONLY under
/// `Main.moreLightningSeed && Main.noLightningSeed` (`:40539-40544`), else the
/// (80, 220, 220) teal default.
fn lightning_color(kind: u16, more_lightning: bool, no_lightning: bool) -> [u8; 3] {
    match kind {
        1117 => [60, 120, 255],
        1122 => [255, 60, 60],
        1091 if more_lightning && no_lightning => [80, 220, 80],
        _ => [80, 220, 220],
    }
}

/// `FinalFractalHelper.GetFinalFractalProfile(usedSwordId).trailColor`
/// (`Graphics/FinalFractalHelper.cs:194-201` + the static table `:74-160`):
/// the per-sword trail colour the Zenith illusion's light reads (`:43941`).
/// The 1123 key is `Main.OurFavoriteColor` (255, 231, 69, `Main.cs:892`);
/// unlisted ids return the default profile's `Color.White` (`:162`).
fn final_fractal_trail_color(sword_id: i32) -> [u8; 3] {
    match sword_id {
        65 => [236, 62, 192],
        1123 => [255, 231, 69], // Main.OurFavoriteColor
        46 => [122, 66, 191],
        121 => [254, 158, 35],
        190 => [107, 203, 0],
        368 | 674 => [236, 200, 19],
        273 | 675 => [179, 54, 201],
        2880 => [84, 234, 245],
        989 => [91, 158, 232],
        1826 => [252, 95, 4],
        3063 => [254, 194, 250],
        3065 => [237, 63, 133],
        757 => [80, 222, 122],
        155 => [56, 78, 210],
        795 => [237, 28, 36],
        3018 => [143, 215, 29],
        4144 | 4956 => [178, 255, 180],
        3507 => [235, 166, 135],
        _ => [255, 255, 255], // _defaultProfile, Color.White
    }
}

/// The gem bolts' per-kind light tint (`Projectile.cs:38592-38638`): the
/// switch arms on `num25 = num - 85` where `num = type - 121 + 86` (the 597
/// amber is `num = 262`, `:38459-38467`), `num24 = 1f`. `None` for every
/// non-gem kind; the 1120 ForbiddenMinionShot is the untinted default
/// (`num != 262` → num26/27/28 stay 1) and lights (1,1,1).
fn gem_bolt_light(kind: u16) -> Option<[f32; 3]> {
    match kind {
        // case 1 (`:38614-38618`): num26 *= 0.9, num27 *= 0, num28 *= 0.9.
        GEM_BOLT_AMETHYST => Some([0.9, 0.0, 0.9]),
        // case 2 (`:38624-38628`): 0.9 / 0.9 / 0.
        GEM_BOLT_TOPAZ => Some([0.9, 0.9, 0.0]),
        // case 3 (`:38599-38603`): 0 / 0.1 / 1.3.
        GEM_BOLT_SAPPHIRE => Some([0.0, 0.1, 1.3]),
        // case 4 (`:38609-38613`): 0 / 1 / 0.1.
        GEM_BOLT_EMERALD => Some([0.0, 1.0, 0.1]),
        // case 5 (`:38604-38608`): 1 / 0.1 / 0.1.
        GEM_BOLT_RUBY => Some([1.0, 0.1, 0.1]),
        // case 6 (`:38619-38623`): 1.3 on all three.
        GEM_BOLT_DIAMOND => Some([1.3, 1.3, 1.3]),
        // default with num == 262 (`:38629-38635`): 0.9 / 0.6 / 0.2.
        GEM_BOLT_AMBER => Some([0.9, 0.6, 0.2]),
        // default with num != 262 (`:38629-38636`): the 1120
        // ForbiddenMinionShot keeps num26/27/28 = 1 → (1,1,1). Its row is
        // aiStyle 29 (`data.rs:6275`), so it runs the same tail.
        1120 => Some([1.0, 1.0, 1.0]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, Projectile};

    /// The steady disco snapshot for every non-502 witness (the arms never
    /// read it); the 502 witness passes its own fixtures.
    const DISCO: [u8; 3] = [0, 0, 0];

    fn slot(kind: u16) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.pos = Vec2::new(160.0, 176.0);
        p.w = 16.0;
        p.h = 16.0;
        p
    }

    #[test]
    fn the_ornament_frame_pair_picks_by_frame() {
        // `:25108-25116` — `frame = (int)ai[1]` precedes the light pair:
        // frame 0 → (0.25, 0.2, 0); else (0.15, 0.15, 0.15). C0873: the pre-AI
        // feed reads the post-AI `ai[1]` (a stale `frame` is ignored). The
        // 16x16 box at (160, 176) centres on (168, 184) → (10, 11).
        let mut p = slot(ORNAMENT_HOSTILE);
        p.ai[1] = 0.0;
        p.frame = 1; // stale pre-AI frame must not win
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.25, 0.2, 0.0])]);
        p.ai[1] = 1.0;
        p.frame = 0;
        assert_eq!(
            proj_lights_a(&p, None, DISCO),
            vec![(10, 11, [0.15, 0.15, 0.15])]
        );
    }

    #[test]
    fn the_thunder_spear_bolt_lights_a_fixed_blue() {
        // `:28257` — (0.3, 0.6, 0.8) at the centre, unconditional.
        let p = slot(THUNDER_SPEAR_BOLT);
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.6, 0.8])]);
    }

    #[test]
    fn the_deadly_sphere_picks_by_ai0_mod_3() {
        // `:30095`/`:30099` — `(int)ai[0] % 3 != 2` → warm, else cool.
        let mut p = slot(DEADLY_SPHERE);
        p.ai[0] = 0.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.8, 0.3, 0.1]);
        p.ai[0] = 1.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.8, 0.3, 0.1]);
        p.ai[0] = 2.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.5, 0.7]);
        p.ai[0] = 5.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.5, 0.7]);
    }

    #[test]
    fn the_vortex_ritual_bolt_lights_a_fixed_teal() {
        // `:32672` — (0.3, 0.45, 0.5) at the centre, unconditional inside
        // the aiStyle-88 `type == 580` else arm.
        let p = slot(VORTEX_RITUAL_BOLT);
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.45, 0.5])]);
    }

    #[test]
    fn the_rainbow_crystal_shard_lights_its_hsl_hue_at_alpha_zero() {
        // `:34838` — hslToRgb(ai[0], 1, 0.5) · 0.5, gated on alpha == 0.
        // Hue 0 → (255, 0, 0) → (0.5, 0, 0).
        let mut p = slot(RAINBOW_CRYSTAL_EXPLOSION);
        p.alpha = 0;
        p.ai[0] = 0.0;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.5, 0.0, 0.0])]);
        // A05 C0357: the fade `alpha -= 8` (`:34828-34835`) runs before the
        // light, so pre-AI alpha 8 reaches 0 and lights; 9 reaches 1 → dark.
        p.alpha = 8;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.5, 0.0, 0.0])]);
        p.alpha = 9;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
    }

    #[test]
    fn the_terrarian_beam_lights_a_fixed_green() {
        // `:34991` — (0.075, 0.3, 0.15), unconditional.
        let p = slot(TERRARIAN_BEAM);
        assert_eq!(
            proj_lights_a(&p, None, DISCO),
            vec![(10, 11, [0.075, 0.3, 0.15])]
        );
    }

    #[test]
    fn the_nebula_arcanum_gates_on_alpha_under_150() {
        // `:35233` + `:35387-35390` — A05 C0357: the C# decrements alpha by
        // 15 first, then lights while alpha < 150 → pre-AI alpha < 165.
        let mut p = slot(NEBULA_ARCANUM);
        p.alpha = 164;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.7, 0.2, 0.6]);
        p.alpha = 165;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
    }

    #[test]
    fn the_moonlord_turret_scales_by_opacity() {
        // `:37675-37686` — (0.3, 0.9, 0.7) · (1 − post-alpha/255), where the
        // −5 fade runs before the light (A05 C0357). pre 0 → post 0 → full.
        let mut p = slot(MOONLORD_TURRET);
        p.alpha = 0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.9, 0.7]);
        // pre 255 → post 250 → Opacity 5/255 (still appended).
        p.alpha = 255;
        let op = 1.0f32 - 250.0f32 / 255.0f32;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3 * op, 0.9 * op, 0.7 * op]);
        // pre 4 → post 0 → full again.
        p.alpha = 4;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.9, 0.7]);
    }

    #[test]
    fn the_gem_bolts_take_their_per_kind_tints() {
        // `:38638` — the switch on `num25 = num - 85` (`num = type - 121 + 86`,
        // so `type - 120`; the 597 amber remaps num to 262 → the default arm).
        // Each tint at the centre.
        let cases = [
            (GEM_BOLT_AMETHYST, [0.9, 0.0, 0.9]),
            (GEM_BOLT_TOPAZ, [0.9, 0.9, 0.0]),
            (GEM_BOLT_SAPPHIRE, [0.0, 0.1, 1.3]),
            (GEM_BOLT_EMERALD, [0.0, 1.0, 0.1]),
            (GEM_BOLT_RUBY, [1.0, 0.1, 0.1]),
            (GEM_BOLT_DIAMOND, [1.3, 1.3, 1.3]),
            (GEM_BOLT_AMBER, [0.9, 0.6, 0.2]),
        ];
        for (kind, rgb) in cases {
            let p = slot(kind);
            assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, rgb)], "kind {kind}");
        }
    }

    #[test]
    fn the_guardian_north_pole_and_guitar_light_fixed_colours() {
        // `:45458` — 623 (0.9, 0.9, 0.7); `:46860` — 342 (0.65, 0.9, 1);
        // `:47422` — 856 HotPink(255,105,180)/255 · 0.3.
        assert_eq!(
            proj_lights_a(&slot(STARDUST_GUARDIAN), None, DISCO)[0].2,
            [0.9, 0.9, 0.7]
        );
        assert_eq!(
            proj_lights_a(&slot(NORTH_POLE), None, DISCO)[0].2,
            [0.65, 0.9, 1.0]
        );
        assert_eq!(
            proj_lights_a(&slot(SPARKLE_GUITAR), None, DISCO)[0].2,
            [255.0 / 255.0 * 0.3, 105.0 / 255.0 * 0.3, 180.0 / 255.0 * 0.3]
        );
    }

    #[test]
    fn the_storm_tigers_light_by_tier_and_gate_on_ai0() {
        // `:50159`/`:50163`/`:50167` — 833 One·0.5, 834 One·0.8, 835
        // Lerp(OurFavoriteColor(255,231,69), White, 0.8) = (255,250,217)/255.
        let mut p = slot(STORM_TIGER_1);
        p.ai[0] = 0.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.5, 0.5]);
        p.kind = STORM_TIGER_2;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.8, 0.8, 0.8]);
        p.kind = STORM_TIGER_3;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [255.0 / 255.0, 250.0 / 255.0, 217.0 / 255.0]
        );
        // The `ai[0] != 4` gate: the attack state stays dark.
        p.ai[0] = 4.0;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
    }

    #[test]
    fn the_crimson_heart_lights_a_fixed_red() {
        // `:50340` — (0.9, 0.1, 0.3), unconditional.
        assert_eq!(
            proj_lights_a(&slot(CRIMSON_HEART), None, DISCO)[0].2,
            [0.9, 0.1, 0.3]
        );
    }

    #[test]
    fn the_antigravity_hook_lights_the_mounted_centre_only() {
        // `:53508` — (0, 0.4, 0.3) at mountedCenter, NOT the hook centre.
        let p = slot(ANTI_GRAVITY_HOOK);
        // No owner anchor → no light (the feed's None fold).
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        // mountedCenter (320, 480) → tile (20, 30); the hook's own centre
        // (168, 184) → (10, 11) must NOT appear.
        let got = proj_lights_a(&p, Some(Vec2::new(320.0, 480.0)), DISCO);
        assert_eq!(got, vec![(20, 30, [0.0, 0.4, 0.3])]);
    }

    #[test]
    fn the_lunar_hooks_light_the_mounted_centre_then_the_centre() {
        // `:53543`/`:53544` — the pair, mounted first then centre, same
        // per-kind colour. 646 (0.7,0.5,0.1), 647 (0,0.6,0.7),
        // 648 (0.6,0.2,0.6), 649 (0.6,0.6,0.9).
        let cases = [
            (LUNAR_HOOK_SOLAR, [0.7, 0.5, 0.1]),
            (LUNAR_HOOK_VORTEX, [0.0, 0.6, 0.7]),
            (LUNAR_HOOK_NEBULA, [0.6, 0.2, 0.6]),
            (LUNAR_HOOK_STARDUST, [0.6, 0.6, 0.9]),
        ];
        for (kind, rgb) in cases {
            let p = slot(kind);
            let got = proj_lights_a(&p, Some(Vec2::new(320.0, 480.0)), DISCO);
            assert_eq!(got, vec![(20, 30, rgb), (10, 11, rgb)], "kind {kind}");
            // Without the owner anchor only the centre half lands.
            assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, rgb)]);
        }
    }

    #[test]
    fn a07_0186_the_celeb2_rockets_take_the_ai0_palette() {
        // A07-0186 / `:53802` — GetCeleb2Color()/255 · 0.5. State 0 Red →
        // (0.5, 0, 0); state 6 HotPink; out-of-range ai[0] takes FNA's
        // Color.Transparent = new Color(0) = (0,0,0,0) → ToVector3() =
        // (0,0,0) → zero light, not white.
        let mut p = slot(715);
        p.ai[0] = 0.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.0, 0.0]);
        p.ai[0] = 6.0;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [255.0 / 255.0 * 0.5, 105.0 / 255.0 * 0.5, 180.0 / 255.0 * 0.5]
        );
        p.ai[0] = 9.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_portal_bolt_lights_the_lead_anchor_in_the_portal_hue() {
        // `:55011` — Center + velocity*3, GetPortalColor(owner, ai[0])·0.5.
        // The 16x16 box at (160,176) centres (168,184); velocity (2,0) →
        // lead (174,184) → tile (10,11). ai[0]=0 → orange hsl(0.12,1,0.5)
        // = (255,184,0); ai[0]=1 → blue hsl(0.52,1,0.6) = (51,231,255).
        let mut p = slot(CANNON_EXPLOSIVE);
        p.vel = Vec2::new(2.0, 0.0);
        p.ai[0] = 0.0;
        let got = proj_lights_a(&p, None, DISCO);
        assert_eq!(got[0].0, 10);
        assert_eq!(got[0].1, 11);
        assert_eq!(
            got[0].2,
            [255.0 / 255.0 * 0.5, 184.0 / 255.0 * 0.5, 0.0]
        );
        p.ai[0] = 1.0;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [51.0 / 255.0 * 0.5, 231.0 / 255.0 * 0.5, 255.0 / 255.0 * 0.5]
        );
    }

    #[test]
    fn the_chillet_mount_light_gates_and_pairs() {
        // `:17352-17355` — mount 62/64 → (0.5,0.1,0.6)·0.5; 63/65 →
        // (0.6,0.3,0.1)·0.5, at the centre for a general-box melee shot.
        let mut p = slot(TERRARIAN_BEAM); // 604, aiStyle 115, melee, friendly
        p.melee = true;
        assert!(chillet_mount_light(&p, None).is_empty(), "no mount → dark");
        assert!(chillet_mount_light(&p, Some(61)).is_empty(), "not a Chillet");
        assert_eq!(
            chillet_mount_light(&p, Some(62)),
            vec![(10, 11, [0.25, 0.05, 0.3])]
        );
        assert_eq!(
            chillet_mount_light(&p, Some(63))[0].2,
            [0.3, 0.15, 0.05]
        );
        assert_eq!(
            chillet_mount_light(&p, Some(65))[0].2,
            [0.3, 0.15, 0.05]
        );
        // The friendly gate: a hostile-lane slot stays dark.
        p.friendly = false;
        assert!(chillet_mount_light(&p, Some(62)).is_empty());
        p.friendly = true;
        // c14213 — the `npcProj` early-return (`:17303`): a friendly
        // town-NPC shot (kind 14/24) stays dark even with a Chillet mount.
        p.npc_proj = true;
        assert!(
            chillet_mount_light(&p, Some(62)).is_empty(),
            "npcProj town shot"
        );
        p.npc_proj = false;
        // The class gate: no melee/ranged → dark (the whip precedent).
        p.melee = false;
        assert!(chillet_mount_light(&p, Some(62)).is_empty());
    }

    #[test]
    fn the_chillet_mount_light_respects_the_enchantment_census() {
        // The kind-derived flags: a hostile SetDefaults kind (346 ornament,
        // `:4395`) stays dark even with melee forced; a noEnchantmentVisuals
        // kind (732 thunder spear, `:7749`) too.
        let mut p = slot(ORNAMENT_HOSTILE);
        p.melee = true;
        assert!(chillet_mount_light(&p, Some(62)).is_empty(), "hostile census");
        let mut p = slot(THUNDER_SPEAR_BOLT);
        p.melee = true;
        assert!(
            chillet_mount_light(&p, Some(62)).is_empty(),
            "noEnchantmentVisuals census"
        );
        // The census helpers themselves: the four noEnchantments kinds, the
        // 21 noEnchantmentVisuals kinds, and a sample of the hostile list.
        for k in [480u16, 1121, 1131, 1132] {
            assert!(set_defaults_no_enchantments(k), "kind {k}");
        }
        assert!(!set_defaults_no_enchantments(604));
        for k in [181u16, 732, 933, 1100, 1128, 1129] {
            assert!(set_defaults_no_enchantment_visuals(k), "kind {k}");
        }
        assert!(!set_defaults_no_enchantment_visuals(604));
        for k in [346u16, 658, 1078, 1091, 1092] {
            assert!(set_defaults_hostile(k), "kind {k}");
        }
        // F455 c1855: kind 12 is hostile only under `Main.remixWorld`
        // (`Projectile.cs:944-947`), so the kind-only predicate is false.
        assert!(!set_defaults_hostile(12));
        assert!(!set_defaults_hostile(604));
        assert!(!set_defaults_hostile(342));
    }

    #[test]
    fn the_chillet_sword_swings_emit_two_rotated_rects() {
        // `Projectile.cs:17310-17316` — aiStyle 190/191 emit at num = −π/4 then
        // +π/4; each rect centre is Center + (rot + num).ToRotationVector2()·70·scale
        // and the light anchors at the truncated `CenteredRectangle`'s centre
        // (`rx = (int)(cx - 30·scale)`, `rw = (int)(60·scale)`, `rx + rw/2`).
        // The 984 TerraBlade2 (aiStyle 190) at (160,176) 16x16, rot 0,
        // scale 1: centre (168,184), size 60; the −π/4 rect centre
        // (217.497, 134.503) → rx 187 → anchor x 217 → tile (13,8); the +π/4
        // one (217.497, 233.497) → ry 203 → anchor y 233 → tile (13,14).
        // The sword branch reads the row's ai_style, so it is live only once
        // d19's 984 row merges (the conditional d12 precedent); until then the
        // kind resolves no row and the general-box half is the no-op below.
        let mut p = slot(984);
        p.melee = true;
        p.rot = 0.0;
        p.scale = 1.0;
        if proj_data(984).is_some_and(|d| d.ai_style == 190) {
            let got = chillet_mount_light(&p, Some(62));
            assert_eq!(got.len(), 2);
            assert_eq!((got[0].0, got[0].1), (13, 8));
            assert_eq!((got[1].0, got[1].1), (13, 14));
            assert_eq!(got[0].2, [0.25, 0.05, 0.3]);
            assert_eq!(got[1].2, got[0].2);
        } else {
            // No row yet → the general-box centre half (the kind is unrowed,
            // so no slot carries it in production; the geometry pins above
            // arm when the row lands).
            assert_eq!(chillet_mount_light(&p, Some(62)), vec![(10, 11, [0.25, 0.05, 0.3])]);
        }
    }

    #[test]
    fn the_chillet_sword_anchor_uses_the_truncated_centered_rectangle() {
        // `Projectile.cs:17310-17316` + `:17355` — each swing light anchors at
        // the INTEGER `Utils.CenteredRectangle` centre (`Utils.cs:961-964`):
        // rx = (int)(cx - 30*scale), rw = (int)(60*scale), anchor =
        // (rx + rw/2, ry + rh/2), then `Lighting.cs:139-142` divides by 16.
        // The 984 (aiStyle 190) at (147,176) 16x16 (centre (155,184)), rot 0,
        // scale 0.75: size = 45, half = 22.5. The -π/4 float centre is
        // (192.123, 146.877) → rx = (int)(169.623) = 169, rw/2 = 22.5 → anchor
        // (191.5, 146.5) → tile (11, 9) (the old float-centre quotient gave
        // 192.123/16 = 12); the +π/4 twin is (192.123, 221.123) → ry = 198 →
        // anchor (191.5, 220.5) → tile (11, 13).
        let mut p = slot(984);
        p.melee = true;
        p.pos = Vec2::new(147.0, 176.0);
        p.rot = 0.0;
        p.scale = 0.75;
        assert_eq!(
            chillet_mount_light(&p, Some(62)),
            vec![(11, 9, [0.25, 0.05, 0.3]), (11, 13, [0.25, 0.05, 0.3])]
        );
    }

    #[test]
    fn every_ported_kind_has_a_proj_data_row() {
        // The absent-wholesale rule's invariant: every kind this feed serves
        // resolves a `proj_data` row (the spawn gate).
        for kind in [
            ORNAMENT_HOSTILE,
            THUNDER_SPEAR_BOLT,
            DEADLY_SPHERE,
            VORTEX_RITUAL_BOLT,
            RAINBOW_CRYSTAL_EXPLOSION,
            TERRARIAN_BEAM,
            NEBULA_ARCANUM,
            MOONLORD_TURRET,
            GEM_BOLT_AMETHYST,
            GEM_BOLT_TOPAZ,
            GEM_BOLT_SAPPHIRE,
            GEM_BOLT_EMERALD,
            GEM_BOLT_RUBY,
            GEM_BOLT_DIAMOND,
            GEM_BOLT_AMBER,
            STARDUST_GUARDIAN,
            NORTH_POLE,
            SPARKLE_GUITAR,
            STORM_TIGER_1,
            STORM_TIGER_2,
            STORM_TIGER_3,
            CRIMSON_HEART,
            ANTI_GRAVITY_HOOK,
            LUNAR_HOOK_SOLAR,
            LUNAR_HOOK_VORTEX,
            LUNAR_HOOK_NEBULA,
            LUNAR_HOOK_STARDUST,
            715,
            716,
            717,
            718,
            CANNON_EXPLOSIVE,
        ] {
            assert!(
                proj_data(kind).is_some(),
                "kind {kind} must have a row"
            );
        }
    }

    #[test]
    fn an_unrowed_kind_contributes_nothing() {
        // Round 4: the 7-absent re-probe activated three more sites — the
        // 502 Meowmere (site 4, rowed by d75 `b59e3a874`), the 1092 book
        // (site 7, rowed + wired by g5 `96f074959`) and the 466 orb-arc
        // (site 16, rowed by d53 `c0dc7d37f`); their activation witnesses
        // are below. The 465 cultist orb was rows-only owed at round 4 but
        // F8-1 rowed it (`data.rs:4700`) and wired its AI arm, so it now
        // lights (its witness is with the 466/580 arm above). What stays
        // absent: the 978 Volcano's d12 row is aiStyle 189, not the trio's
        // 117 (the third term unreachable); and the 248
        // FlowerPowPetal (aiStyle 1, never reaches AI_196) plus the 973/972
        // sword beams (rowed by d19/d20 but with NO light arm — the wave-1
        // register misattributed sites 45/46 to them). The phaseblades
        // (sites 35/36) now LIGHT — their witness is the pair test below;
        // only the 1074 stays dark, by the C# `type != 1074` gate. The 731
        // (site 31) and 756 (site 62) arms are PORTED (audit 4 c14211/
        // c14212, witness below) though their data rows are still unrowed.
        // A slot carrying any of the kinds here feeds no light.
        for kind in [
            978u16, 1074, 248, 973, 972,
            // The rand-gated four: armed in the sim, dark in this feed.
            409, 590, 849, 912,
        ] {
            let p = slot(kind);
            assert!(proj_lights_a(&p, None, DISCO).is_empty(), "kind {kind}");
        }
    }

    #[test]
    fn the_731_and_756_unrowed_arms_light_their_colours() {
        // Audit 4 c14211/c14212 — sites 31/62 (`:38449` / `:52382-52384`):
        // the arms are ported ahead of the data rows; 731 is unconditional
        // and 756 scales `(0.5, 0.1, 0.1)` by `scale`.
        assert_eq!(
            proj_lights_a(&slot(731), None, DISCO),
            vec![(10, 11, [0.2, 0.5, 0.7])]
        );
        let mut p = slot(756);
        p.scale = 0.5;
        assert_eq!(
            proj_lights_a(&p, None, DISCO),
            vec![(10, 11, [0.25, 0.05, 0.05])]
        );
    }

    #[test]
    fn the_phaseblade_pair_lights_the_centre_and_the_tile_above() {
        // Sites 35/36 (`Projectile.cs:39669-39676` in 1.4.6.2, the
        // `Sets.IsAPhaseblade` block): `Item.GetPhaseColor(type) * 0.5f` at
        // the centre and at `Center.Y - 1`. FNA `Color(float, float, float)`
        // rounds `Math.Round(MathHelper.Clamp(v, 0f, 1f) * 255f)` with
        // banker's rounding (`Item.cs:41358`), so the 1059 blue (0.1, 0.5,
        // 1.2) → (26, 128, 255), and the truncating `Color * 0.5f` gives
        // (13, 64, 127) (audit 3 c1513; the old truncation gave (25, 127,
        // 255) → (12, 63, 127)). The 16x16 box at (160, 176) centres on
        // tile (10, 11); the tile above is (10, 10).
        let rgb = [13.0 / 255.0, 64.0 / 255.0, 127.0 / 255.0];
        assert_eq!(
            proj_lights_a(&slot(1059), None, DISCO),
            vec![(10, 11, rgb), (10, 10, rgb)]
        );
        // All 18 light-carrying kinds (the 19-kind `IsAPhaseblade` set minus
        // the 1074): the pair, same colour at both anchors. The phasers
        // 1065-1070/1072/1076 share their blade's hue.
        for kind in [
            1059u16, 1060, 1061, 1062, 1063, 1064, 1065, 1066, 1067, 1068, 1069, 1070, 1071,
            1072, 1075, 1076, 1101, 1102,
        ] {
            let got = proj_lights_a(&slot(kind), None, DISCO);
            assert_eq!(got.len(), 2, "kind {kind}");
            assert_eq!((got[0].0, got[0].1), (10, 11), "kind {kind}");
            assert_eq!((got[1].0, got[1].1), (10, 10), "kind {kind}");
            assert_eq!(got[0].2, got[1].2, "kind {kind}");
        }
        // The rainbow sabers at miscCounter 0 sit on the palette head (1059
        // blue) — the counter-less default fold.
        assert_eq!(proj_lights_a(&slot(1101), None, DISCO)[0].2, rgb);
        assert_eq!(proj_lights_a(&slot(1102), None, DISCO)[0].2, rgb);
        // The phaser 1065 is the same blue as its blade.
        assert_eq!(proj_lights_a(&slot(1065), None, DISCO)[0].2, rgb);
        // The `type != 1074` gate (`:39673`): the 1074 lights NOTHING.
        assert!(proj_lights_a(&slot(1074), None, DISCO).is_empty());
    }

    /// c1513 — the rounded `Item.GetPhaseColorDirect` palette (`Item.cs:41302-
    /// 41359`) × the truncating `Color * 0.5f` (`Projectile.cs:39669`) for
    /// every direct hue, and the 1101/1102 `Utils.MultiLerp(
    /// miscCounterNormalized, _phaseColors)` (`Item.cs:41289`) walking the
    /// same rounded bytes as `ctx.misc_counter` advances (`Player.cs:3376`:
    /// `miscCounter / 300f`).
    #[test]
    fn the_phaseblade_palette_rounds_like_fna_and_the_rainbow_walks_misc_counter() {
        let half = |got: Vec<(i32, i32, [f32; 3])>| -> [u8; 3] {
            [
                (got[0].2[0] * 255.0).round() as u8,
                (got[0].2[1] * 255.0).round() as u8,
                (got[0].2[2] * 255.0).round() as u8,
            ]
        };
        // (FNA Color(float) rounded → ×0.5 truncating)
        let rows: [(u16, [u8; 3]); 8] = [
            (1059, [13, 64, 127]),   // (26,128,255)
            (1060, [127, 25, 13]),   // (255,51,26)
            (1061, [13, 127, 25]),   // (26,255,51)
            (1062, [102, 13, 127]),  // (204,26,255)
            (1063, [102, 115, 127]), // (204,230,255)
            (1064, [102, 102, 0]),   // (204,204,0)
            (1071, [115, 64, 0]),    // (230,128,0)
            (1075, [127, 13, 51]),   // (255,26,102)
        ];
        for (kind, want) in rows {
            assert_eq!(half(proj_lights_a(&slot(kind), None, DISCO)), want, "kind {kind}");
        }
        let with_misc = |kind: u16, misc: u32| -> [u8; 3] {
            let ctx = ProjLightCtx {
                mounted_center: None,
                disco: DISCO,
                more_lightning: false,
                no_lightning: false,
                cultist_npc: None,
                misc_counter: misc,
            };
            half(proj_lights_a_ctx(&slot(kind), ctx))
        };
        // MultiLerp percent = misc / 300 (miscCounter wraps at 300):
        // 0 → head, 75 → index 2, 150 → index 4, 225 → index 6, 300 → head.
        assert_eq!(with_misc(1101, 0), [13, 64, 127], "phase 0");
        assert_eq!(with_misc(1101, 75), [13, 127, 25], "index 2");
        assert_eq!(with_misc(1101, 150), [102, 115, 127], "index 4");
        assert_eq!(with_misc(1101, 225), [115, 64, 0], "index 6");
        assert_eq!(with_misc(1101, 300), with_misc(1101, 0), "wraps at 300");
        assert_eq!(with_misc(1102, 150), [102, 115, 127], "1102 shares the ramp");
        // A fractional step between indices 0 and 1: percent = 37/300,
        // amount = (percent - 0)/0.125 = 0.98666; Color.Lerp truncates:
        // R 26 + 229*0.98666 = 251.9 → 251, G 128 + (51-128)*0.98666 = 52.0
        // → 52, B 255 + (26-255)*0.98666 = 29.05 → 29; then ×0.5f truncates
        // → (125, 26, 14).
        assert_eq!(with_misc(1101, 37), [125, 26, 14]);
    }

    #[test]
    fn the_d9_activated_arms_light_their_colours() {
        // Site 12 (`:31703`) — the 451 InfluxWaver: alpha/255 scales
        // (0.3, 0.4, 1), the truncate-FIRST centre anchor.
        let mut p = slot(451);
        p.alpha = 255;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.4, 1.0])]);
        p.alpha = 0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.0, 0.0]);
        // Sites 13/14 (`:32374`/`:32405`) — the 464 ice mist: the spawn
        // ai[1] == 0 reads the 6-point ring; at ai[0] = 0 the ring collapses
        // to six copies of the centre light. The ai[1] == 1 spawn reads the
        // single spin-arm light.
        let mut p = slot(464);
        p.ai[0] = 0.0;
        let ring = proj_lights_a(&p, None, DISCO);
        assert_eq!(ring.len(), 6, "the 6-point ring");
        for l in &ring {
            assert_eq!(*l, (10, 11, [0.3, 0.75, 0.9]));
        }
        p.ai[1] = 1.0;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.75, 0.9])]);
        // Site 18 (`Projectile.cs:32907`) — the 490 ritual's flag43 gate
        // (audit 3 c1511): `ai[1] >= 0` lights ONLY when `Main.npc[(int)
        // ai[1]]` is active with type 439/454/521; `Some((active, kind))`
        // carries the resolved NPC, `None` keeps the old slot-state fold.
        let npc_ctx = |npc: Option<(bool, u16)>| ProjLightCtx {
            mounted_center: None,
            disco: DISCO,
            more_lightning: false,
            no_lightning: false,
            cultist_npc: npc,
            misc_counter: 0,
        };
        let light = vec![(10, 11, [1.1, 0.9, 0.4])];
        for kind in [439u16, 454, 521] {
            let mut p = slot(490);
            p.ai[1] = 0.0;
            assert_eq!(
                proj_lights_a_ctx(&p, npc_ctx(Some((true, kind)))),
                light,
                "active trio kind {kind}"
            );
        }
        // Inactive, or an unrelated type: flag43 → Kill, no light.
        let mut p = slot(490);
        p.ai[1] = 0.0;
        assert!(
            proj_lights_a_ctx(&p, npc_ctx(Some((false, 439)))).is_empty(),
            "inactive NPC"
        );
        assert!(
            proj_lights_a_ctx(&p, npc_ctx(Some((true, 440)))).is_empty(),
            "wrong type"
        );
        // The ai[1] == -1 arm lights when alpha != 255 (alpha 255 kills).
        let mut p = slot(490);
        p.ai[1] = -1.0;
        p.alpha = 255;
        assert!(
            proj_lights_a_ctx(&p, npc_ctx(None)).is_empty(),
            "the -1/255 kill arm"
        );
        p.alpha = 254;
        assert_eq!(proj_lights_a_ctx(&p, npc_ctx(None)), light, "-1/254 lights");
        // ai[1] < -1 kills without a light.
        let mut p = slot(490);
        p.ai[1] = -2.0;
        assert!(proj_lights_a_ctx(&p, npc_ctx(Some((true, 439)))).is_empty());
        // Legacy fold: with no NPC slice the ai[1] >= 0 slot-state arm lights
        // (cross-file draw.rs wiring pending); proj_lights_a uses that fold.
        let mut p = slot(490);
        p.ai[1] = 0.0;
        assert_eq!(proj_lights_a(&p, None, DISCO), light, "the un-wired fold");
        // Site 19 (`:32933`) — the 492 lantern: the TOP-LEFT anchor.
        let p = slot(492);
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.35, 0.35, 0.1])]);
    }

    #[test]
    fn the_d10_d11_activated_arms_light_their_colours() {
        // Site 20 (`:33512`) — the 518 coin portal: the fixed gold.
        assert_eq!(
            proj_lights_a(&slot(518), None, DISCO),
            vec![(10, 11, [0.8 * 0.3, 181.0 / 255.0 * 0.3, 72.0 / 255.0 * 0.3])]
        );
        // Site 50 (`:45408`) — the 535 medusa head.
        assert_eq!(proj_lights_a(&slot(535), None, DISCO), vec![(10, 11, [0.9, 0.75, 0.1])]);
        // Site 39 (`:40721`) — the 567/568 spore traps: (1-prev_alpha/255)·
        // prev_scale scales (0.2, 0.275, 0.075); the light sits at the AI
        // head, so the alpha-255 spawn tick stays dark even after the
        // post-step fade (audit 4 A04-0098).
        for kind in [567u16, 568] {
            let mut p = slot(kind);
            p.prev_alpha = 255;
            p.prev_scale = 1.0;
            p.alpha = 245;
            p.scale = 1.003;
            assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.0, 0.0]);
            p.prev_alpha = 0;
            p.alpha = 0;
            p.scale = 1.0;
            assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.2, 0.275, 0.075])]);
        }
        // Site 21 (`:34142`) — the 575 nebula sphere.
        assert_eq!(proj_lights_a(&slot(575), None, DISCO), vec![(10, 11, [0.5, 0.1, 0.3])]);
    }

    #[test]
    fn a04_0098_spore_sac_light_reads_pre_step_alpha_and_scale() {
        // `Projectile.cs:40719-40721` — AI_105_SporeSac computes
        // `num = (1 - alpha/255) * scale` at the AI head, BEFORE the same
        // tick's breathing write (`scale ±= 0.003`, `:40730`/`:40734`) and
        // the fade (`alpha -= 10`, `:40831`; `alpha += 5`, `:40782`). The
        // draw-side feed must read the sub-step's PRE values
        // (`prev_alpha`/`prev_scale`), not the post-step slot state.
        for kind in [567u16, 568] {
            let mut p = slot(kind);
            // Tick 1 (spawn): pre alpha 255 -> dark; the post-step slot is
            // already alpha 245 / scale 1.003, which the old post read lit.
            p.prev_alpha = 255;
            p.prev_scale = 1.0;
            p.alpha = 245;
            p.scale = 1.003;
            assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.0, 0.0], "kind {kind}");
            // Tick 2: pre alpha 245, pre scale 1.003 -> tiny glow from the
            // PRE values, not from the post-step alpha 235 / scale 1.006.
            p.prev_alpha = 245;
            p.prev_scale = 1.003;
            p.alpha = 235;
            p.scale = 1.006;
            let n = (1.0 - 245.0f32 / 255.0) * 1.003;
            let want = [0.2 * n, 0.275 * n, 0.075 * n];
            let got = proj_lights_a(&p, None, DISCO);
            assert_eq!(got.len(), 1, "kind {kind}");
            assert_eq!((got[0].0, got[0].1), (10, 11), "kind {kind}");
            for ch in 0..3 {
                assert!(
                    (got[0].2[ch] - want[ch]).abs() < 1e-6,
                    "kind {kind} ch {ch}: {:?} vs {:?}",
                    got[0].2,
                    want
                );
            }
            // The old post-step read would have been (1 - 235/255) * 1.006.
            let post_n = (1.0 - 235.0f32 / 255.0) * 1.006;
            assert!((got[0].2[0] - 0.2 * post_n).abs() > 1e-3, "kind {kind}: not the post-step read");
        }
    }

    #[test]
    fn the_d12_activated_arms_light_their_colours() {
        // Site 24 (`:34977`) — the 602 gate: alpha==0, the ai[1] portal hue,
        // the Center+vel*3 lead. Site 26 (`:35064`) — the 612/953 flag58 pair.
        // Sites 42/43 (`:41570`/`:41574`) — the 614/636 AI_113 tail.
        let mut p = slot(602);
        p.alpha = 0;
        p.ai[1] = 0.0; // portal 0 → orange hsl(0.12,1,0.5) = (255,184,0)
        p.vel = Vec2::new(2.0, 0.0);
        let got = proj_lights_a(&p, None, DISCO);
        assert_eq!(got[0].0, 10); // lead (174,184) → tile 10
        assert_eq!(got[0].1, 11);
        assert_eq!(got[0].2, [255.0 / 255.0 * 0.5, 184.0 / 255.0 * 0.5, 0.0]);
        p.alpha = 26; // post-alpha 1 → the fade gate dark
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        for k in [612u16, 953] {
            assert_eq!(proj_lights_a(&slot(k), None, DISCO), vec![(10, 11, [0.9, 0.8, 0.6])]);
        }
        assert_eq!(proj_lights_a(&slot(614), None, DISCO), vec![(10, 11, [0.2, 0.6, 0.7])]);
        assert_eq!(proj_lights_a(&slot(636), None, DISCO), vec![(10, 11, [0.8, 0.7, 0.4])]);
    }

    #[test]
    fn the_d13_d17_activated_arms_light_their_colours() {
        // Site 28 (`:36755`) — the 658 mark: alpha==0 → white·0.5. A05 C0357:
        // the −8 fade-in (`:36731-36741`) runs before the light, so pre-AI
        // alpha 8 reaches 0 and lights; 9 reaches 1 → dark.
        let mut p = slot(658);
        p.alpha = 0;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.5, 0.5, 0.5])]);
        p.alpha = 8;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.5, 0.5, 0.5])]);
        p.alpha = 9;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        // Site 54 (`Projectile.cs:48413-48417`) — the 855 lantern's
        // (1,0.6,0.1)·(1-alpha/255) has ONE C# `Lighting.AddLight` and is
        // emitted by the draw-side W4-c39 graft (`app/frame/draw.rs:2121-2130`),
        // not this feed: the duplicate feed arm was removed (audit 3 c1512).
        let mut p = slot(855);
        p.alpha = 0;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.alpha = 255;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        // Site 55 (`:48498`) — the 1127 saber: (32,108,0)/255.
        assert_eq!(
            proj_lights_a(&slot(1127), None, DISCO)[0].2,
            [32.0 / 255.0, 108.0 / 255.0, 0.0]
        );
    }

    #[test]
    fn the_d19_sword_arms_light_their_colours() {
        // Site 47 (`:42921-42923`) — the 984 TerraBlade2: (15,84,125)/255.
        assert_eq!(
            proj_lights_a(&slot(984), None, DISCO)[0].2,
            [15.0 / 255.0, 84.0 / 255.0, 125.0 / 255.0]
        );
        // Site 46 (`:42898`) — the 1126 Claymore: (0,96,0)/255 base; the
        // localAI[2]==1 ground-bloom lerps toward (34,128,0) by localAI[0]/ai[1].
        let mut p = slot(1126);
        p.local_ai[2] = 0.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 96.0 / 255.0, 0.0]);
        p.local_ai[2] = 1.0;
        p.local_ai[0] = 5.0;
        p.ai[1] = 10.0; // num = 0.5 → R = (byte)17 = 17, G = (byte)112 = 112
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [17.0 / 255.0, 112.0 / 255.0, 0.0]
        );
    }

    #[test]
    fn the_d19_fractal_pair_lights_the_profile_colour() {
        // Sites 48/49 (`:43943`/`:43944`) — the 933/1100 fractal: the profile
        // trailColor·0.5·Opacity at the centre + Lerp(One,trail,0.7)·Opacity·0.15
        // at the mounted centre. ai[1]=65 → (236,62,192); alpha 0 → Opacity 1.
        let mut p = slot(933);
        p.local_ai[0] = 10.0; // < 60 → the first-second window
        p.alpha = 0;
        p.ai[1] = 65.0;
        let got = proj_lights_a(&p, Some(Vec2::new(320.0, 480.0)), DISCO);
        assert_eq!(got.len(), 2);
        // A05 C0357: vel 0 → rate 2, post localAI[0] = 12. The component-wise
        // `RotatedBy(num7) * (num8, ai[0]*...)` product keeps y = sin*0 = 0
        // (ai[0] = 0), so the orbit centre sits at mounted + (-18.541, 0) +
        // (3.6, 0) = (305.059, 480) → tile (19, 30).
        assert_eq!((got[0].0, got[0].1), (19, 30));
        assert_eq!(
            got[0].2,
            [236.0 / 255.0 * 0.5, 62.0 / 255.0 * 0.5, 192.0 / 255.0 * 0.5]
        );
        assert_eq!(got[1].0, 20); // mounted (320,480) → tile (20,30)
        assert_eq!(got[1].1, 30);
        // The mounted half without an owner anchor: only the centre lands.
        assert_eq!(proj_lights_a(&p, None, DISCO).len(), 1);
        // c14224 — the light reads the PRE-step Opacity (`prev_alpha`), the
        // value before this tick's `set_opacity` (`:43946`): a fresh alpha
        // of 0 with prev_alpha 255 stays dark (a zeroed light is pushed).
        p.prev_alpha = 255;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [0.0, 0.0, 0.0]
        );
        p.prev_alpha = 0;
        p.alpha = 255;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [236.0 / 255.0 * 0.5, 62.0 / 255.0 * 0.5, 192.0 / 255.0 * 0.5]
        );
        p.alpha = 0;
        // Past the first second (localAI[0] >= 60) → dark.
        p.local_ai[0] = 60.0;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        // The unlisted sword id → the White default profile.
        p.local_ai[0] = 10.0;
        p.ai[1] = 99999.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.5, 0.5]);
    }

    #[test]
    fn the_d20_activated_arms_light_their_colours() {
        // Site 38 (`:40712`) — the 1078 meteor ore: (1,0,0).
        assert_eq!(proj_lights_a(&slot(1078), None, DISCO), vec![(10, 11, [1.0, 0.0, 0.0])]);
        // Site 44 (`:41717`) — the 1020 drone: One·0.3.
        assert_eq!(proj_lights_a(&slot(1020), None, DISCO), vec![(10, 11, [0.3, 0.3, 0.3])]);
        // Site 45 (`:42479`) — the 985 TerraBlade2Shot: the rot·85·scale lead,
        // (64,220,96)/255. rot 0, scale 1 → lead (168+85,184) = (253,184) → (15,11).
        let mut p = slot(985);
        p.rot = 0.0;
        p.scale = 1.0;
        let got = proj_lights_a(&p, None, DISCO);
        assert_eq!(got[0].0, 15);
        assert_eq!(got[0].1, 11);
        assert_eq!(got[0].2, [64.0 / 255.0, 220.0 / 255.0, 96.0 / 255.0]);
    }

    #[test]
    fn the_d20_petal_arms_gate_on_the_age_counter() {
        // Site 40 (`:41183`) — A05 C0357: C# captures flag = ai[0] < 20,
        // increments ai[0], then lights when ai[0] >= 10 → pre-AI ai[0] in
        // [9, 20) for the drift half, ≥ 20 for the 1116 fade half.
        let mut p = slot(1038);
        p.ai[0] = 8.0;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.ai[0] = 9.0; // pre 9 < 20, post 10 >= 10 → lit
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.0, 0.2]);
        p.ai[0] = 10.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.0, 0.2]);
        p.ai[0] = 19.0; // last early-return tick
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.0, 0.2]);
        p.ai[0] = 20.0; // pre >= 20: the 1038 has no >20 light
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        // Site 41 (`:41189`) — the 1116 petalstorm: pre >= 20 scales
        // (0,0.6,0.6) by Remap(timeLeft,120,0,1,0). timeLeft 60 → 0.5.
        let mut p = slot(1116);
        p.ai[0] = 25.0;
        p.time_left = 60;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.3, 0.3]);
        p.ai[0] = 19.0; // early-return half uses the 1116 colour
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.6, 0.6]);
        p.ai[0] = 20.0; // boundary: flag false → the scaled fade half
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.3, 0.3]);
    }

    #[test]
    fn the_d21_activated_arms_light_their_colours() {
        // Site 33 (`:39112`) — the 1105 RC car: One·0.3.
        assert_eq!(proj_lights_a(&slot(1105), None, DISCO), vec![(10, 11, [0.3, 0.3, 0.3])]);
        // Site 34 (`:39361`) — the 1098/1123 digtoise: the light sits inside
        // `flag8` (ai[0] in {1,2,3}) AND `ai[1] > num4` (num4 = 40) tested
        // BEFORE the tick increments (`:39310` precedes `:39379-39388`) —
        // A05 C0357: the pre-AI feed tests > 40, so ai[1] == 42 lights.
        for k in [1098u16, 1123] {
            let mut p = slot(k);
            p.ai[0] = 2.0;
            p.ai[1] = 40.0; // not > 40 → dark
            assert!(proj_lights_a(&p, None, DISCO).is_empty(), "ai[1] == 40");
            p.ai[1] = 42.0; // the pre-40 tick lands on 42; C# lights here
            assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.3, 0.1]);
            p.ai[1] = 43.0;
            assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.3, 0.1]);
            p.ai[0] = 0.0; // the appear state → dark
            assert!(proj_lights_a(&p, None, DISCO).is_empty());
            p.ai[0] = 4.0; // the despawn state → dark
            assert!(proj_lights_a(&p, None, DISCO).is_empty());
        }
        // Site 29 (`:37638`) — the 1115 glacier fang: (0.2,0.5,0.8)·Remap(ai0,0,60,0.5,1).
        let mut p = slot(1115);
        p.ai[0] = 0.0; // Remap → 0.5
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.1, 0.25, 0.4]);
        p.ai[0] = 60.0; // Remap → 1
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.2, 0.5, 0.8]);
    }

    #[test]
    fn the_d21_storm_lightning_scales_by_the_age_envelope() {
        // Site 37 (`:40451`) — the 1091/1117: GetLightningColor·num9, where
        // num9 = sqrt(1-(Remap(ai1/num,0,0.5,0,1)-1)^2)·0.3. A05 C0357: the
        // C# does `ai[1]++` (`:40442`) before `num7 = ai[1] / num`, so the
        // pre-AI feed uses post = pre + 1 (pre -1 → 0, pre 6.5 → 7.5,
        // pre 59 → 60).
        let mut p = slot(1117); // num = 30, colour (60,120,255)
        p.ai[1] = -1.0; // post 0 → num9 = 0 (a zeroed light is still appended)
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.0, 0.0, 0.0]);
        p.ai[1] = 6.5; // post 7.5 → num7 = 0.25 → num8 = 0.5
        let n9 = (0.75f32).sqrt() * 0.3;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [60.0 / 255.0 * n9, 120.0 / 255.0 * n9, 255.0 / 255.0 * n9]
        );
        // The 1091 trap: num = 240, the teal default (80,220,220) through the
        // folded `proj_lights_a` flags; the seeded green is pinned below.
        let mut p = slot(1091);
        p.ai[1] = 59.0; // post 60 → num7 = 0.25 → num8 = 0.5
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [80.0 / 255.0 * n9, 220.0 / 255.0 * n9, 220.0 / 255.0 * n9]
        );
    }

    #[test]
    fn the_1091_storm_lightning_green_reads_both_micro_seed_flags() {
        // `Projectile.cs:40539-40546` — `Projectile.GetLightningColor(1091)`
        // returns (80,220,80) ONLY under `Main.moreLightningSeed &&
        // Main.noLightningSeed`, else the (80,220,220) default. pre 59 →
        // post 60 (`:40442`) → num7 = 0.25 → num8 = 0.5 → num9 = sqrt(0.75)·0.3.
        let mut p = slot(1091);
        p.ai[1] = 59.0;
        let n9 = (0.75f32).sqrt() * 0.3;
        let green = [80.0 / 255.0 * n9, 220.0 / 255.0 * n9, 80.0 / 255.0 * n9];
        let teal = [80.0 / 255.0 * n9, 220.0 / 255.0 * n9, 220.0 / 255.0 * n9];
        assert_eq!(proj_lights_a_seeded(&p, None, DISCO, true, true)[0].2, green);
        assert_eq!(proj_lights_a_seeded(&p, None, DISCO, true, false)[0].2, teal);
        assert_eq!(proj_lights_a_seeded(&p, None, DISCO, false, true)[0].2, teal);
        assert_eq!(proj_lights_a_seeded(&p, None, DISCO, false, false)[0].2, teal);
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, teal);
        // The 1117 arm ignores the flags: 1117 stays (60,120,255)·num9.
        let mut p = slot(1117);
        p.ai[1] = 6.5; // post 7.5 → num7 = 0.25
        assert_eq!(
            proj_lights_a_seeded(&p, None, DISCO, true, true)[0].2,
            [60.0 / 255.0 * n9, 120.0 / 255.0 * n9, 255.0 / 255.0 * n9]
        );
    }

    #[test]
    fn the_d_lane_activated_kinds_resolve_rows_when_their_lanes_land() {
        // The collector matches `p.kind` directly, so the arms above are live
        // regardless; this pins the spawn-gate invariant conditionally (the
        // W4-d12 `if let Some(d) = proj_data(978)` precedent): once a d-lane's
        // row merges, the kind MUST resolve. On this branch the rows are the
        // lanes' to merge, so the check is a no-op until then. Round 4 adds
        // the re-probe's three activations: 502 (d75), 1092 (g5), 466 (d53).
        for kind in [
            602u16, 612, 953, 614, 636, 658, 855, 1127, 984, 1126, 933, 1100,
            1078, 1038, 1116, 1020, 985, 1115, 1105, 1098, 1123, 1091, 1117,
            502, 1092, 466,
        ] {
            if let Some(d) = proj_data(kind) {
                assert!(d.ai_style > 0, "kind {kind} rowed with a style");
            }
        }
    }

    #[test]
    fn the_meowmere_disco_light_rides_the_snapshot() {
        // Site 4 (`:24525`) — round 4, rowed by W4-d75 (`b59e3a874`,
        // `:5732-5742`): `AddLight(Center, (0.5 + Disco/255)/2)` per channel,
        // unconditional inside the AI_008 type-502 arm. The disco cycle is
        // the draw-pass snapshot (the 79 ProjLight precedent).
        let p = slot(502);
        // Main.Initialize's steady start: DiscoR = 255, G = B = 0.
        assert_eq!(
            proj_lights_a(&p, None, [255, 0, 0]),
            vec![(10, 11, [0.75, 0.25, 0.25])]
        );
        // Full-white disco → (0.5 + 255/255)/2 = 0.75 (f32); all-zero → the
        // 0.25 floor (`Projectile.cs:24517-24525`).
        assert_eq!(proj_lights_a(&p, None, [255, 255, 255])[0].2, [0.75, 0.75, 0.75]);
        assert_eq!(proj_lights_a(&p, None, [0, 0, 0])[0].2, [0.25, 0.25, 0.25]);
        // A mid-cycle byte: G = 128 → (0.5 + 128/255)/2, no byte rounding
        // (the C# divides the byte by 255f as floats).
        assert_eq!(
            proj_lights_a(&p, None, [0, 128, 0])[0].2,
            [0.25, (0.5 + 128.0 / 255.0) / 2.0, 0.25]
        );
    }

    #[test]
    fn the_librarian_book_lights_a_fixed_warm_head() {
        // Site 7 (`:25653`) — round 4, rowed + wired by W4-g5 (`96f074959`,
        // `:10186-10194` + `ai_librarian_book`): the unconditional
        // (0.3, 0.25, 0.1) at the centre, BEFORE the ai[0] machine (the
        // rand frame pick at ai[0]==0 comes after the light).
        let mut p = slot(1092);
        for state in [0.0f32, 1.0, 2.0] {
            p.ai[0] = state;
            assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.25, 0.1])]);
        }
    }

    #[test]
    fn the_cultist_orb_arc_lights_the_580_teal() {
        // Site 16 (`:32563`) — round 4, rowed by W4-d53 (`c0dc7d37f`,
        // `:5392-5403` — the 580 shape + alpha 255): `frameCounter++` then
        // the unconditional (0.3, 0.45, 0.5), the same colour the 580 else
        // arm lights. The alpha-255 spawn does NOT gate it (unlike the
        // alpha-gated 644/658 arms).
        let mut p = slot(466);
        p.alpha = 255;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.45, 0.5])]);
        p.alpha = 0;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.3, 0.45, 0.5])]);
    }

    /// A05 C0357 — the pre-AI feed re-applies the AI's deterministic
    /// alpha/ai/localAI/Center writes so the gated lights sample the same
    /// tick the C# `AddLight` does.
    #[test]
    fn a5_c0357_post_ai_state_samples_match_csharp() {
        // 644 RainbowCrystalExplosion (`:34828-34838`): alpha -= 8 then == 0.
        let mut p = slot(RAINBOW_CRYSTAL_EXPLOSION);
        p.alpha = 8;
        assert!(!proj_lights_a(&p, None, DISCO).is_empty());
        p.alpha = 9;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());

        // 602 PortalGunGate (`:34970-34977`): alpha -= 25 then == 0;
        // lead anchor Center + vel*3.
        let mut p = slot(602);
        p.alpha = 26;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.alpha = 25;
        let got = proj_lights_a(&p, None, DISCO);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].0, got[0].1), (10, 11));

        // 658 SandnadoHostileMark (`:36731-36755`): -8 fade-in (<33), +16
        // fade-out (>103), light at alpha == 0.
        let mut p = slot(658);
        p.alpha = 8;
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.5, 0.5, 0.5])]);
        p.alpha = 9;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.alpha = 8;
        p.local_ai[1] = 33.0; // neither fade arm
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.local_ai[1] = 104.0; // fade-out raises alpha
        assert!(proj_lights_a(&p, None, DISCO).is_empty());

        // 641 MoonlordTurret (`:37675-37686`): alpha -= 5 before Opacity.
        let mut p = slot(MOONLORD_TURRET);
        p.alpha = 4;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.9, 0.7]);

        // 451 InfluxWaver (`:31482-31703`): the homing leg ramps alpha by
        // (int)(15 * max(1, |v|/11)) before the alpha/255 light.
        let mut p = slot(451);
        p.ai[0] = 1.0; // homing leg
        p.penetrate = 3;
        p.vel = Vec2::new(11.0, 0.0); // num646 = 1
        p.alpha = 100;
        let n = 115.0f32 / 255.0;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [0.3 * n, 0.4 * n, 1.0 * n]
        );

        // 933/1100 FinalFractal (`:43893-43944`): +2 rate at vel 0, light
        // window localAI[0] < 60 after the increment, Center after orbit.
        let mut p = slot(933);
        p.vel = Vec2::ZERO;
        p.alpha = 0;
        p.prev_alpha = 0;
        p.local_ai[0] = 58.0; // post 60 => at the window edge, dark
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.local_ai[0] = 57.0; // post 59 < 60 => lit
        assert!(!proj_lights_a(&p, None, DISCO).is_empty());
        p.local_ai[0] = 118.0; // post 120 => kill return, dark
        assert!(proj_lights_a(&p, None, DISCO).is_empty());

        // 1091/1117 StormLightning (`:40442-40451`): ai[1]++ before num7.
        let mut p = slot(1091);
        p.ai[1] = 59.0; // post 60 of 240 => num7 0.25
        let n9 = (0.75f32).sqrt() * 0.3;
        assert_eq!(
            proj_lights_a(&p, None, DISCO)[0].2,
            [80.0 / 255.0 * n9, 220.0 / 255.0 * n9, 220.0 / 255.0 * n9]
        );

        // 1038/1116 Petal (`:41144-41189`): pre-ai[0] in [9, 20) drift half.
        let mut p = slot(1038);
        p.ai[0] = 8.0;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());
        p.ai[0] = 9.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.0, 0.2]);
        p.ai[0] = 19.0;
        assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.5, 0.0, 0.2]);
        p.ai[0] = 20.0;
        assert!(proj_lights_a(&p, None, DISCO).is_empty());

        // 1098/1123 Digtoise (`:39310`): pre-AI ai[1] > 40.
        for k in [1098u16, 1123] {
            let mut p = slot(k);
            p.ai[0] = 2.0;
            p.ai[1] = 40.0;
            assert!(proj_lights_a(&p, None, DISCO).is_empty());
            p.ai[1] = 42.0;
            assert_eq!(proj_lights_a(&p, None, DISCO)[0].2, [0.3, 0.3, 0.1]);
        }
    }

    /// C0873 / `Projectile.cs:25108-25116` — the 346 OrnamentHostile AI hook
    /// assigns `frame = (int)ai[1]` immediately before its light pair, so the
    /// pre-AI feed must pick the frame arm off `ai[1]`, not the previous
    /// sub-step's `frame` slot (stale after spawn).
    #[test]
    fn a5_c0873_ornament_light_samples_post_ai_ai1_frame() {
        let mut p = slot(ORNAMENT_HOSTILE);
        p.frame = 5; // arbitrary stale pre-AI value
        p.ai[1] = 0.0; // (int)0 == 0 → warm
        assert_eq!(proj_lights_a(&p, None, DISCO), vec![(10, 11, [0.25, 0.2, 0.0])]);
        p.ai[1] = 2.0; // (int)2 != 0 → cool, regardless of stale frame
        assert_eq!(
            proj_lights_a(&p, None, DISCO),
            vec![(10, 11, [0.15, 0.15, 0.15])]
        );
        p.ai[1] = 1.0;
        p.frame = 0;
        assert_eq!(
            proj_lights_a(&p, None, DISCO),
            vec![(10, 11, [0.15, 0.15, 0.15])]
        );
    }
}
