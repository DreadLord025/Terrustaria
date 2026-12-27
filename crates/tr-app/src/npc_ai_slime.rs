//! S1-D-3 (aiStyle-1) — the slime family, `NPC.AI_001_Slimes`
//! (`NPC.cs:61036-62442`), re-ported 1:1 as a PURE velocity machine
//! (code-only mode: no compiler/tests were run on this branch; the witness
//! tests below are written, not executed). The A-1 audit
//! (`docs/research/54-audit-slime-eye.md` §1, branch `docs/audit-slime-eye`)
//! found the (since retired) `npc.rs::update_slime` stand-in was a **sin-timer
//! hop machine**: an invented `hop_timer` cadence (1.0 + 0.5·|sin(anim·7)|),
//! invented 1.4 / -4.2 hop constants, an invented 60-tile aggro gate, an
//! invented 0.4/8 gravity pair, an invented `vx = -vx*0.4` wall bounce and
//! `vx *= 0.6` landing brake. NONE of that exists in the C# arm.
//!
//! ## The real machine (audit §1a — ZERO-RNG cadence)
//! The hop cadence is the `ai[0]` tick counter (`:62267-62381`): init
//! `ai[0] = -100` + `TargetClosest` when `ai[2] == 0` (`:62228-62234`),
//! grounded `ai[0]++` (doubled by `flag3`, `:62267-62271`), per-type bonuses
//! (`:62272-62319`), the three tiers `num51` (`:62320-62341`), hop
//! `vy = -6/-8`, `vx += 2/3·direction`, resets `ai[0] = -120 + num50` /
//! `-120 + 2·num50` / `-200` (`:62349-62381`). The cadence draws **zero**
//! `Main.rand` values — the audit confirmed the census's "jump rolls" worry
//! is unfounded for the cadence itself. There is NO distance gate: slimes
//! hop toward `base.direction` from `TargetClosest` regardless of range.
//!
//! ## Family census (`SetDefaults` `aiStyle = 1` rows, whole-tree grep)
//! 27 rows / 28 types: 1 (`:8612`, + the negative net ids -1..-10 via
//! `SetDefaultsFromNetId` `:7688-7790`), 16 (`:9003`), 59 (`:9556`),
//! 71 (`:9737`), 81 (`:9878`), 138 (`:10788`), 141 (`:10816`),
//! 147 (`:10887`), 183 (`:11372`), 184 (`:11386`), 204 (`:11651`),
//! 225 (`:11938`), 244 (`:12188`), 302 (`:12942`), 304 (`:12954`),
//! 333/334/335/336 (`:13270-13308`), 377 (`:13851`), 446 (`:14343`),
//! 535 (`:15869`), 537 (`:15897`), 658+659 (`:17370`, one row),
//! 667 (`:17478`), 676 (`:17610`), 685 (`:17653`).
//! ## Roster note (the routed set)
//! The aiStyle-1 dispatch (`1 if !matches!(kind, Grasshopper |
//! GoldGrasshopper) => update_slime_family`, `npc.rs:8023-8025`) routes
//! EVERY aiStyle-1 kind in the roster here — not only the original ten
//! (Slime 1, MotherSlime 16, LavaSlime 59, DungeonSlime 71, CorruptSlime
//! 81, IlluminantSlime 138, IceSlime 147, Crimslime 183, SpikedIceSlime
//! 184, UmbrellaSlime 225): SpikedJungleSlime 204, ToxicSludge 141,
//! RainbowSlime 244, HoppinJack 304, SlimeSpiked 535, SandSlime 537,
//! QueenSlimeMinionBlue/Pink 658/659, ShimmerSlime 676 and the 685
//! ribbon/mask rows carry the style too (the grasshoppers 377/446 reach
//! the same arm through their own wrappers). The machine below carries
//! EVERY per-type row; the per-type SHOOTER/light bodies that need the
//! crossfile seams are the documented skips — they are not "constant
//! rows that cost nothing".
//!
//! ## Scope this round (the brief: core + gravity + 2 merges fully)
//! PORTED: the direction-0 latch (`:61739-61743`), the `ai[0] == -999`
//! balloon freeze (`:61744-61750`), `flag3` (`:61762-61802` + the 184/535/
//! 658/659/204 rows), the 81/147/184 dust GATE draws (dust bodies skipped —
//! the `DustRng` seam, S1-E-1, the caster precedent), the 667 speed-gated
//! dust draw, the WHOLE SpikedIceSlime 184 spike-shooter (`:61853-61915`,
//! shots ride [`SlimeEffects`]), the `ai[2]` countdown (`:62176-62179`),
//! the wet tail incl. the LavaSlime rows (`:62180-62227`), the init latch,
//! the grounded machine with the stuck-flip, the conveyor row, the f64
//! ±0.1 landing deadband and every cadence/tier/hop row
//! (`:62235-62422`), the air steer with the collideX 1.4-px nudge
//! (`:62423-62441`). Plus [`slime_gravity`] =
//! `UpdateNPC_UpdateGravity` (`:92134-92212`) for the slime kinds: the
//! 0.3 depth-scaled gravity / 10 cap with the **honey 0.1/4 and shimmer
//! 0.15/5.5 merges** the live arm lacks (audit §1b), and
//! [`wet_collision`] = `Collision.WetCollision` (`Collision.cs:1575-1655`)
//! which produces the `wet`/`honeyWet`/`shimmerWet` flags the C# carries
//! on the Entity (`NPC.cs:94346-94358`, reset `:93810-93815`).
//!
//! PORTED (tier1-crithigh-02): the `ai[1] > 0` content STAT/EFFECT rows
//! (`NPC.cs:61389-61738`, 1.4.6.2 numbering: the ore-slime stat block +
//! hover `flag2`, the dirt/wood/stone/cloud/web/torch/spike/granite/marble/
//! poo/hive/herb/balloon/confetti/slush/snow/fossil/heart/conveyor/hell
//! arms and their `Main.rand` gates) — the direction-0 latch now carries its
//! `!flag2` term.
//! PORTED (drain a04-s043-1): the type-1 paint tint (`NPC.cs:61272-61388`) —
//! the solid-tile-under-`Bottom+1` scan + the 24 content-slime arms lerp the
//! live `Npc::color` (the draw's `GetColor` overlay). PORTED (A02-0117): the
//! `_givenName` rows (`NPC.cs:61459-61704`) write `Npc::given_name` through
//! `lang::text("SpecialNPCName.*")`. STILL DEFERRED (crossfile seams): the
//! dust/gore/minion BODIES (`DustRng`/`NewNPC`) and the web/herb world edits.
//!
//! PORTED (tier1-crithigh-02): the four spike shooters 535/658/659/204
//! (`NPC.cs:61916-62156`) — 605/920/921/176 with their cooldowns, the expert
//! fans and the classic lobs. The 658 `CountNPCS(658)` gate reads the live
//! count snapshot `SlimeCtx::count_npcs_658` (the sim pre-pass).
//!
//! PORTED (W4-04, the B2/F3 slice): the 75-lantern glow (`:61038-61050`,
//! type 1 `ai[1] == 75`) — the `Next(12)` gate and the 3 `NextFloat` dust
//! rolls run in-arm before the item init (source order); the light rides
//! `Npc::wants_ai_light`, the dust request [`SlimeLanternDust`] rides
//! [`SlimeEffects::lantern_dust`] and is spawned by
//! `npc.rs::update_slime_family` (dust 228, the `fx.shots` consumer seam).
//! The remix init can latch `ai[1] = 75` (`:61260-61263`).
//!
//! PORTED (I6-2): the item-content init (`:61051-61271`) +
//! `GenerateItemInsideBody` (`:62453-62567`) — see [`init_slime_item`]. The
//! `ai[1] = -1` latch, the per-type attempt chain and the full draw census
//! below are live; the death loot already reads `ai[1]`
//! (`SlimeBodyItemDropRule`, `tr-core/loot.rs`).
//!
//! STILL DEFERRED (the A1-5 slice + content waves):
//! * The 244 rainbow colour write (`color = DiscoRGB(,100)`,
//!   `AI_001_SetRainbowSlimeColor` `:62444-62451`, called `:61751-61761`) IS
//!   ported in-arm: `SlimeCtx::disco` carries the `Main.DiscoR/G/B` snapshot
//!   (`App::disco`, stamped onto `Npc::disco` at the sim slot head) and the
//!   `t == 244` arm writes `npc.color = (DiscoR, DiscoG, DiscoB, 100)` +
//!   `alpha = 175` every tick; its light is the draw-side
//!   `npc_lights_b::slime_lights` feed (`:61751-61761`). The 377/446 friendly latch
//!   (`:62157-62167`) IS ported (377 in-arm, 446 in its wrapper); the
//!   59/667 lights (`:62168-62175`, `:61811-61814` — the
//!   `npc_lights.rs` seam) and every `Dust.NewDust` INTERNAL draw (the
//!   `DustRng` seam) stay the documented skips. The 676 light/dust arm
//!   (`:61830-61852`) is PORTED
//!   (W4-f47 keep-one 144): the gate + the 4-NextFloat body roll in-arm,
//!   the `NewDustPerfect(306)` spawn rides `wants_shimmer_slime_dust` to
//!   the sim drain; the torch-23 light is the draw-side
//!   `npc_lights::shimmer_slime_light` feed.
//! * The generic `UpdateNPC` tail stays the caller's: gravity application
//!   `vy += NPC.gravity` + cap (`:91704-91711`), the ±0.005 vx snap
//!   (`:91712-91715`), `UpdateCollision`/integration (`:91729-91732`).
//!   The C# reads LAST tick's `base.wet` flags at AI time (the Entity
//!   flags are written by `UpdateCollision` → `Collision_WaterCollision`,
//!   `NPC.cs:94335`/`:94346-94358`); the pure module takes them as
//!   [`SlimeCtx`] inputs — the wiring step feeds them from the carried
//!   Entity flags (or [`wet_collision`] at the same site).
//!
//! ## RNG by construction — the item-content init census (I6-2, PORTED)
//! Gate (`:61051`): `SlimeCanContainItems[type]` (the set {1, 59, 147, 184,
//! 537}, `NPCID.cs:4795`) && `ai[1] == 0` && `netMode != 1` && `value > 0`.
//! The `ai[1] = -1` latch draws nothing. Attempts `num2`: 1 base; skyblock
//! `lowTiles` → `maxValue2 = 20`, `maxValue = 15`, +4 (netID -6: +5 more);
//! else netID -6 (Black Slime) → +4; `Main.slimeRain` → +2 (`:61057-61074`).
//! Per attempt (breaks once `ai[1] != -1`), in source order:
//! * **59** (`:61081-61092`): `remixWorld && Next(maxValue) == 0` →
//!   `GenerateItemInsideBody(ai[0] == -999)`; ELSE-IF
//!   `Skyblock.noHellstone && downedBoss3 && Next(15) == 0` → 174. The
//!   `&&` short-circuits: a non-remix world draws NOTHING for the first
//!   roll; the `Next(15)` is drawn only when the first branch failed.
//! * **147/184 below surface** (`:61093-61120`): `Next(maxValue2) == 0` →
//!   `Next(2)` → 1103 (slush) / 593 (snow). 1 draw on a failed gate, 2 on
//!   a hit. Above surface: the chain falls to the type-1 else and
//!   `continue`s — ZERO draws.
//! * **537** (`:61121-61127`): `Skyblock.noFossils && Next(5) == 0` → 3347.
//! * **1, netID ∉ {-5, -4}** (`:61130-61267`; -5 Baby / -4 Pinky
//!   `continue` — zero draws): `num4` = 500 (noTraps 20 / getGood 100 /
//!   above surface -1, `:61134-61146`). The else-if chain, each roll drawn
//!   only when every earlier gate failed:
//!   1. rock-layer && (noLifeCrystals || lowTiles) && !AnyLifeCrystalSlimes
//!      → `Next(200)` → 29 (`:61147`).
//!   2. lowTiles && below surface → `Next(1000)` → `GetRandomVoiceItem`
//!      (`Item.cs` — **`WorldGen.genRand.Next(14)`**, and `genRand` is a
//!      property alias of `Main.rand` (`WorldGen.cs:4349`), so it is the
//!      SAME stream; `:61151-61154`).
//!   3. GenuineParty && above surface → `Next(2)`; 0 → `Next(3736, 3739)`
//!      (balloon), else 1345 (`:61155-61165`).
//!   4. netID -10 (Jungle) → `Next(20)`; hit → `Next(3)` (`Next(4)` on
//!      notTheBees) → 1124/1125/314/5395 (`:61166-61176`).
//!   5. `Next(maxValue)` → `GenerateItemInsideBody` (`:61177-61181`).
//!   6. `Next(maxValue2)` (`:61182-61251`): surface → lowTiles &&
//!      (moonPhase == 0 || `Next(2)`) → `Next(2)` → (`Next(50)` → 194 /
//!      `Next(10)` → 195 / 62) or 27; non-lowTiles → 751 (no draw).
//!      Underground-not-rock → `Next(3)` → 2/3/9. Rock → `Next(10)` →
//!      3609; else lowTiles && hardMode && `Next(2)` → `Next(6)` (ore);
//!      else `Next(4)` → 3/150/3086/3081.
//!   7. `num4 > 0` → `Next(num4)` → 539 (`:61252`).
//!   8. getGood && below surface → `Next(num4)` → 147 (`:61256`).
//!   9. `i == 0` && remix && `ai[0] != -999` → `Next(3)` → 75 (`:61260`).
//!   10. vampireSeed && !remix → `Next(13)` **drawn BEFORE the depth
//!       check** → 9 (`:61264` — the audit's draw-before-gate class).
//!   Then `netUpdate = true` (`:61270`).
//! `GenerateItemInsideBody` (`:62453-62567`): `Next(4)` ALWAYS; lowTiles →
//! `Next(3) != 0` → `Next(1, 3)` re-roll, then `Next(3) != 0` → unballoon.
//! Ballooned → `Next(13)` (the balloon table). Else by the first roll:
//! 0 → `Next(7)` (potions; default arm: `netMode != 0 && Next(2)` → 2997
//! else 2350); 1 → `Next(4)` (torch/rope/bomb/heart; lowTiles: moonPhase 0
//! → `Next(2)` re-roll, then roll == 2 → `Next(4)` again); 2 → rock &&
//! lowTiles && hardMode && `Next(2)` → `Next(6)` (ore), else `Next(2)` →
//! `Next(11, 15)` (bars) / `Next(699, 703)` (gems); 3 → `Next(3)`
//! (coins; lowTiles && `Next(5) != 0` → copper).
//!
//! ## RNG by construction — the PORTED arm's draws (per tick, in order)
//! (The 75-lantern at `:61042` draws FIRST, before item 1 below, and only
//! on a type-1 slime with `ai[1] == 75`: `Next(12)`, then on a hit 3
//! `NextFloat` = edge angle + radius + velocity.)
//! 1. **81** (`:61774`): `Next(30)` EVERY tick (the dust body is the
//!    DustRng skip; the gate draw is the arm's).
//! 2. **147** (`:61803`): `Next(10)` EVERY tick (same skip).
//! 3. **667** (`:61815`): `velocity.Length() > 1 || Next(4) != 0` — the
//!    `||` short-circuits: speed > 1 draws NOTHING, else one `Next(4)`.
//! 4. **184** (`:61855`): `Next(8)` EVERY tick; the shooter
//!    (`:61863-61915`, `netMode != 1 && localAI[0] == 0` only): expert
//!    5-spike fan = 3 draws per spike (`Next(-50,51)` X-jitter,
//!    `Next(-50,51)` Y-jitter, `Next(-50,51)` speed) = **15 draws**;
//!    classic lob = **1 draw** (`Next(0, 200)` Y-jitter, `:61905`).
//! 5. **685** hop (`:62391`): `Next(2)` per hop (direction flip).
//! 6. **676** (`:61830-61852`, W4-f47 keep-one 144 — PORTED):
//!    `(speed > 1 && Next(3) == 0) || Next(5) == 0` — speed <= 1 draws
//!    ONLY the `Next(5)`; speed > 1 draws `Next(3)` first and the `||`
//!    short-circuits on its hit. On a gate hit:
//!    `NextVector2FromRectangle` (2 NextFloat over the integer-truncated
//!    Hitbox) + `NextFloat` hue jitter + `NextFloat` scale = 4 draws; the
//!    allocator's own 6 ride the sim drain (the gallop-dust seam).
//! Everything else — the cadence, tiers, wet tail, gravity, stuck-flips,
//! air steer, `TargetClosest` (`NPC.cs:78605-78736`) - draws NOTHING.
//! The `ai[1] > 0` content block (`:61389-61738`) draws BEFORE all of the
//! above: 539 `Next(num11)` (300/180/60); 150 `Next(120)`; 5395 `Next(30)`;
//! 1124 `Next(60)` (netMode != 1 only); 314 `Next(60)` + `Next(180)` (the
//! `vy == 0 && localAI[3] < 5` gate); 1345 `Next(30)` + `Next(60)`;
//! 1103/593 `Next(3)` and, on a hit, `Next(4)`. The 535/658/659/204
//! shooters (`:61916-62156`, after the 184 block) mirror its shape with
//! their own jitter ranges (`:61941-61944` etc.): a 5- or 3-spike fan is
//! 3 draws per spike (`Next(-50,51)` ×3), a classic lob is one
//! `Next(0, 200)` (204's is `Next(-30,20)` + `Next(-20,20)`).
//! The 75-lantern (`:61038-61050`, PORTED W4-04): `Next(12)` gate, on a hit
//! `NextVector2CircularEdge` (1 NextFloat via `NextVector2Unit`,
//! `Utils.cs:1288-1301`) + `NextFloat` radius + `NextFloat` velocity.
//! All draws ride the caller's `UnifiedRandom` (the `Main.rand` analogue);
//! the witnesses mirror the cited draws on a cloned stream and compare
//! the full state (`UnifiedRandom: PartialEq`).

#![allow(dead_code)] // W4-b1 wired the family arm; the deferred slices' helpers stay

use crate::npc::{Npc, NpcKind, ShimmerSlimeDust};
use crate::npc_target::{target_closest, TargetCandidate};
use tr_core::tile::LiquidKind;
use tr_core::{UnifiedRandom, World};

/// The per-tick context the arm reads besides the NPC and the world.
pub struct SlimeCtx<'a> {
    /// The `Main.player` slots as `TargetClosest` sees them (the
    /// `npc_target.rs` seam, S1-D-3p).
    pub players: &'a [TargetCandidate],
    /// `Main.expertMode` (`:61874` — the 184 five-spike fan).
    pub expert_mode: bool,
    /// `Main.netMode` — 1 (client) skips the 184 shot (`:61881`/`:61903`);
    /// the port is single-player (0).
    pub net_mode: i32,
    /// `Main.EverLastingTicker` for the `targetSetFrame` stamp
    /// (`NPC.cs:78736`).
    pub ticker: u64,
    /// `base.wet` (`:62180`, `:61868`) — the Entity flag the C# carries
    /// from `UpdateCollision`'s `WetCollision` (`NPC.cs:94346-94358`, reset
    /// `:93810-93815`); the
    /// wiring feeds the carried flag (or [`wet_collision`] at the site).
    pub wet: bool,
    /// `base.honeyWet` (`NPC.cs:94346-94358`) — [`slime_gravity`]'s 0.1/4 merge.
    pub honey_wet: bool,
    /// `base.shimmerWet` (`NPC.cs:94346-94358`) — the 0.15/5.5 merge.
    pub shimmer_wet: bool,
    /// `WorldGen.Skyblock.noHellstone` (`WorldGen.cs:3024`) —
    /// the runtime `World::skyblock_no_hellstone` ledger; the type-59 init
    /// branch (`NPC.cs:61088`).
    pub no_hellstone: bool,
    /// `WorldGen.Skyblock.noFossils` (`:3026`) — the type-537
    /// init branch (`NPC.cs:61123`).
    pub no_fossils: bool,
    /// `WorldGen.Skyblock.noLifeCrystals` (`:3028`) — the
    /// base-slime rock-layer branch (`NPC.cs:61147`).
    pub no_life_crystals: bool,
    /// `NPC.AnyLifeCrystalSlimes()` (`NPC.cs:91121-91131`) — the live
    /// `Main.npc` scan snapshot `World::any_life_crystal_slimes`; the
    /// base-slime rock-layer branch (`NPC.cs:61147`).
    pub any_life_crystal_slimes: bool,
    /// `NPC.CountNPCS(658)` (`NPC.cs:61985`) — the live count of active
    /// type-658 (Queen Slime blue minion) NPCs, the caller included (the C#
    /// scan counts every active `Main.npc` of that type). The sim pre-pass /
    /// the 658 slot-turn refresh stamps `World::count_npcs_658`; the 658 arm
    /// reads it as `num43` for the expert 3-spike fan gate (`num43 < 5`) and
    /// the loop break (`num43 > 4`). Zero outside the sim (a lone 658 is 1
    /// in the C#, which passes the same `< 5` gate).
    pub count_npcs_658: i32,
    /// `Main.DiscoR/G/B` (`Main.cs:17421`, `DoUpdate_AnimateDiscoRGB`): the
    /// live disco snapshot the 244 RainbowSlime colour write reads
    /// (`AI_001_SetRainbowSlimeColor`, `NPC.cs:62444-62451`). The sim stamps
    /// `App::disco` onto `Npc::disco` at the slot head and passes it here;
    /// `ai_001_slimes` writes `npc.color = [disco[0], disco[1], disco[2], 100]`
    /// for `t == 244` every tick (zero RNG draws).
    pub disco: [u8; 3],
}

/// One `Projectile.NewProjectile` request from the 184 spike-shooter
/// (`:61891`/`:61911`). The damage is `GetAttackDamage_ForProjectiles(9f,
/// 9f)` (`NPC.cs:7086-7088`) — classic and expert both 9, so the remap is
/// the constant 9; knockback 0f.
#[derive(Debug, PartialEq)]
pub struct SlimeShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// `ProjectileID.IceSpike` 174 (`:61891`/`:61911`).
    pub kind: i32,
    pub damage: i32,
    pub knockback: f32,
}

/// One `Dust.NewDustPerfect(…, 228, …)` request from the type-1 75-lantern
/// (`NPC.cs:61044`). The `Next(12)` gate and the 3 `NextFloat` rolls
/// (`NextVector2CircularEdge` angle + radius factor + velocity) are consumed
/// IN-ARM by [`ai_001_slimes`]; this carries the fully-rolled position and
/// velocity to the wrapper drain. The drain spawns dust 228 with
/// `scale = 0.5`, `fadeIn = 1.1`, `noGravity = true`, `noLight = true` and the
/// `:127` alpha (`:61044-61049`). The drain is `npc.rs::update_slime_family`
/// (the `fx.shots` consumer seam): the request is spawned on the same
/// `UpdateNPCs` stream right after [`ai_001_slimes`], with the pool-allocator
/// draws landing after the AI's own draws (the gallop/shimmer dust
/// convention). The glow itself still rides `Npc::wants_ai_light` directly
/// from [`ai_001_slimes`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlimeLanternDust {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// One `Dust.NewDust` body queued by the arm (`NPC.cs:61774-61780`,
/// `:61803-61810`, `:61853-61862`, `:62168-62175`). The gate roll has
/// already ridden the caller's stream in-step; the pool spawn and its own
/// `new_dust` internals replay on the SAME stream at the sim drain (the
/// gallop-dust / shimmer-slime convention).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlimeDustSpawn {
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    pub dust_type: i32,
    pub speed_x: f32,
    pub speed_y: f32,
    pub alpha: i32,
    pub color: [u8; 4],
    pub scale: f32,
    /// The post-spawn `Main.dust[idx].velocity *= k` multiplier.
    pub velocity_scale: f32,
    /// The post-spawn `Main.dust[idx].noGravity = true`.
    pub no_gravity: bool,
}

/// The side effects the pure arm cannot apply itself.
#[derive(Default, Debug, PartialEq)]
pub struct SlimeEffects {
    /// The 184 spike volleys, in fire order.
    pub shots: Vec<SlimeShot>,
    /// The type-1 75-lantern dust (`:61044`, W4-04 B2/F3): the fully-rolled
    /// `NewDustPerfect(pos, 228, (0, vy), 127)` request, at most one per tick.
    pub lantern_dust: Vec<SlimeLanternDust>,
    /// The 81/147/184/59 `Dust.NewDust` bodies (a04-s044-1).
    pub dust: Vec<SlimeDustSpawn>,
    /// The `ai[0] == -999` freeze writes `frameCounter = 0` (`:61049`);
    /// the port's `Npc::frame_counter` is private to `npc.rs` — the
    /// wiring step resets it there (the `npc_ai_style42.rs` precedent).
    /// `frame.Y = 0` and `rotation = 0` land on the NPC directly.
    pub reset_frame_counter: bool,
}

/// The C# `this.type` for the port's kinds: every `SlimeVariant` is type 1
/// (the negative net ids share the base type, `NPC.cs:7688-7790`); the
/// other nine kinds ride their bestiary-verified `NPCID` (`cs_id`).
fn cs_type(npc: &Npc) -> i32 {
    if npc.kind == NpcKind::Slime {
        1
    } else {
        npc.kind.cs_id() as i32
    }
}

/// The C# `this.netID` (`NPC.cs`: the negative id of a vanilla slime variant,
/// the type id otherwise). `NPCID.FromNetId` (`NPCID.cs:12478-12485`) maps the
/// negative ids back to `this.type` 1 (Blue/Green/Pinky/Baby/Black/Purple/
/// Red/Yellow) — so `cs_type` stays 1 while this stays negative.
fn cs_net_id(npc: &Npc) -> i32 {
    if npc.kind == NpcKind::Slime {
        npc.slime.net_id()
    } else {
        npc.kind.cs_id() as i32
    }
}

/// `NPCID.Sets.SlimeCanContainItems` (`NPCID.cs:4795`,
/// `CreateBoolSet(1, 59, 147, 184, 537)`): the only types whose body can
/// carry an item (`NPC.cs:61051`).
fn slime_can_contain_items(t: i32) -> bool {
    matches!(t, 1 | 59 | 147 | 184 | 537)
}

/// `WorldGen.isThisInTheRockLayer(int y)` (`WorldGen.cs:27047-27061`): remix
/// swaps the band (worldSurface < y <= rockLayer), classic uses y > rockLayer.
fn is_this_in_the_rock_layer(world: &World, y: i32) -> bool {
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        (y as f64) > world.world_surface && (y as f64) <= world.rock_layer
    } else {
        (y as f64) > world.rock_layer
    }
}

/// `Item.GetRandomVoiceItem` (`Item.cs:41618-41637`): `WorldGen.genRand
/// .Next(14)` — `genRand` is a property alias of `Main.rand` (`WorldGen.cs:
/// 4349`), so the pick rides the caller's stream.
fn get_random_voice_item(rng: &mut UnifiedRandom) -> i32 {
    match rng.next_max(14) {
        1 => 5500,
        2 => 5501,
        3 => 5502,
        4 => 5503,
        5 => 5504,
        6 => 5505,
        7 => 5506,
        8 => 5507,
        9 => 5508,
        10 => 5509,
        11 => 5484,
        12 => 5485,
        13 => 5534,
        _ => 5499,
    }
}

/// `NPC.AI_001_Slimes_GenerateItemInsideBody(bool isBallooned)`
/// (`NPC.cs:62453-62567`) - the in-body item picker. `rock_layer` is the C#
/// `WorldGen.isThisInTheRockLayer((int)(base.Center.Y / 16f))` (`:62537`).
/// Every draw rides the caller's `UnifiedRandom` (`Main.rand`).
fn generate_item_inside_body(
    is_ballooned: bool,
    low_tiles: bool,
    moon_phase: i32,
    hard_mode: bool,
    rock_layer: bool,
    net_mode: i32,
    rng: &mut UnifiedRandom,
) -> i32 {
    // :62455 - the first roll ALWAYS.
    let mut num = rng.next_max(4);
    let mut flag = is_ballooned;
    // :62457-62466 - the lowTiles re-rolls (`Next(3)` each).
    if low_tiles {
        if rng.next_max(3) != 0 {
            num = rng.next_range(1, 3);
        }
        if rng.next_max(3) != 0 {
            flag = false;
        }
    }
    // :62467-62495 - the balloon table.
    if flag {
        return match rng.next_max(13) {
            1 => 4368,
            2 => 4369,
            3 => 4370,
            4 => 4371,
            5 => 4612,
            6 => 4674,
            7 | 8 | 9 => 4343,
            10 | 11 | 12 => 4344,
            _ => 4367,
        };
    }
    // :62496-62566 - the four first-roll families.
    match num {
        0 => match rng.next_max(7) {
            0 => 290,
            1 => 292,
            2 => 296,
            3 => 2322,
            _ => {
                // :62509-62514 - the `netMode != 0` potion re-roll.
                if net_mode != 0 && rng.next_max(2) == 0 {
                    2997
                } else {
                    2350
                }
            }
        },
        1 => {
            // :62517-62535 - the torch/rope/bomb/heart family.
            let mut n = rng.next_max(4);
            if low_tiles {
                if moon_phase == 0 {
                    n = rng.next_max(2);
                }
                if n == 2 {
                    n = rng.next_max(4);
                }
            }
            match n {
                0 => 8,
                1 => 965,
                2 => 166,
                _ => 58,
            }
        }
        2 => {
            // :62539-62547 - the hardmode ore row.
            if rock_layer && low_tiles && hard_mode && rng.next_max(2) == 0 {
                return match rng.next_max(6) {
                    1 => 1104,
                    2 => 365,
                    3 => 1105,
                    4 => 366,
                    5 => 1106,
                    _ => 364,
                };
            }
            // :62549-62555 - bars vs gems.
            if rng.next_max(2) == 0 {
                return rng.next_range(11, 15);
            }
            rng.next_range(699, 703)
        }
        _ => {
            // :62554-62565 - the coin family.
            let mut n = rng.next_max(3);
            if low_tiles && rng.next_max(5) != 0 {
                n = 0;
            }
            match n {
                0 => 71,
                1 => 72,
                _ => 73,
            }
        }
    }
}

/// `AI_001_Slimes`' item-content init (`NPC.cs:61051-61271`): the once-at-spawn
/// latch that seeds `ai[1]` with an in-body item id (positive), or -1 when
/// every attempt missed. Called from [`ai_001_slimes`] BEFORE the direction
/// latch and the `ai[0] == -999` freeze, exactly as the C# runs it.
pub(crate) fn init_slime_item(
    npc: &mut Npc,
    world: &World,
    ctx: &SlimeCtx,
    rng: &mut UnifiedRandom,
) {
    let t = cs_type(npc);
    // :61051 — the gate: `SlimeCanContainItems[type] && ai[1] == 0 &&
    // netMode != 1 && value > 0`.
    if !slime_can_contain_items(t) || npc.ai[1] != 0.0 || ctx.net_mode == 1 || npc.value() <= 0.0
    {
        return;
    }
    // :61053 - the "checked" latch (draws nothing).
    npc.ai[1] = -1.0;
    let net_id = cs_net_id(npc);
    let low_tiles = world.skyblock_low_tiles;
    // :61054-61074 - the attempt budget (`maxValue`/`maxValue2`/`num2`).
    let mut max_value = 20;
    let mut max_value2 = 40;
    let mut num2 = 1;
    if low_tiles {
        max_value2 = 20;
        num2 += 4;
        max_value = 15;
        if net_id == -6 {
            num2 += 5;
        }
    } else if net_id == -6 {
        num2 += 4;
    }
    if world.slime_rain {
        num2 += 2;
    }
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let no_traps = world.seeds.contains(tr_core::seeds::SeedFlags::NO_TRAPS);
    let get_good = world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let not_the_bees = world.seeds.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES);
    let vampire = world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
    let rock = is_this_in_the_rock_layer(world, (npc.y / 16.0) as i32);
    // :61075-61269 - the per-attempt chain (breaks once ai[1] != -1).
    for i in 0..num2 {
        if npc.ai[1] != -1.0 {
            break;
        }
        if t == 59 {
            // :61081-61092 - LavaSlime.
            if remix && rng.next_max(max_value) == 0 {
                let ballooned = npc.ai[0] == -999.0;
                let rock_c = is_this_in_the_rock_layer(world, (npc.center().1 / 16.0) as i32);
                let item = generate_item_inside_body(
                    ballooned,
                    low_tiles,
                    world.moon_phase,
                    world.hard_mode,
                    rock_c,
                    ctx.net_mode,
                    rng,
                );
                npc.ai[1] = item as f32;
            } else if ctx.no_hellstone && world.downed_skeletron && rng.next_max(15) == 0 {
                npc.ai[1] = 174.0;
            }
        } else if ((npc.y / 16.0) as f64) > world.world_surface && (t == 147 || t == 184) {
            // :61093-61120 - IceSlime / SpikedIceSlime below the surface.
            if low_tiles {
                if rng.next_max(max_value2) == 0 {
                    if rng.next_max(2) == 0 {
                        npc.ai[1] = 1103.0;
                    } else {
                        npc.ai[1] = 593.0;
                    }
                }
            } else if rng.next_max(max_value2) == 0 {
                if rng.next_max(2) == 0 {
                    npc.ai[1] = 1103.0;
                } else {
                    npc.ai[1] = 593.0;
                }
            }
        } else if t == 537 {
            // :61121-61127 - SandSlime.
            if ctx.no_fossils && rng.next_max(5) == 0 {
                npc.ai[1] = 3347.0;
            }
        } else {
            // :61128-61133 - only the base slime reaches the chain; the
            // Baby (-5) / Pinky (-4) net ids draw nothing.
            if t != 1 || net_id == -5 || net_id == -4 {
                continue;
            }
            // :61134-61146 - `num4`.
            let mut num4 = 500;
            if no_traps {
                num4 = 20;
            } else if get_good {
                num4 = 100;
            } else if (npc.center().1 as f64) < world.world_surface * 16.0 {
                num4 = -1;
            }
            // :61147-61267 - the else-if ladder, each roll only when every
            // earlier gate failed.
            if rock
                && (ctx.no_life_crystals || low_tiles)
                && !ctx.any_life_crystal_slimes
                && rng.next_max(200) == 0
            {
                npc.ai[1] = 29.0;
            } else if low_tiles
                && ((npc.y / 16.0) as f64) > world.world_surface
                && rng.next_max(1000) == 0
            {
                npc.ai[1] = get_random_voice_item(rng) as f32;
            } else if world.party_genuine
                && (npc.center().1 as f64) < world.world_surface * 16.0
            {
                // :61155-61165 - the genuine-party balloons.
                if rng.next_max(2) == 0 {
                    npc.ai[1] = rng.next_range(3736, 3739) as f32;
                } else {
                    npc.ai[1] = 1345.0;
                }
            } else if net_id == -10 && rng.next_max(20) == 0 {
                // :61166-61176 - the unported Jungle Slime (-10).
                let num5 = if !not_the_bees {
                    rng.next_max(3)
                } else {
                    rng.next_max(4)
                };
                npc.ai[1] = match num5 {
                    1 => 1125.0,
                    2 => 314.0,
                    3 => 5395.0,
                    _ => 1124.0,
                };
            } else if rng.next_max(max_value) == 0 {
                // :61177-61181.
                let ballooned = npc.ai[0] == -999.0;
                let rock_c = is_this_in_the_rock_layer(world, (npc.center().1 / 16.0) as i32);
                let item = generate_item_inside_body(
                    ballooned,
                    low_tiles,
                    world.moon_phase,
                    world.hard_mode,
                    rock_c,
                    ctx.net_mode,
                    rng,
                );
                npc.ai[1] = item as f32;
            } else if rng.next_max(max_value2) == 0 {
                // :61182-61251 - the second-roll family ladder.
                if ((npc.y / 16.0) as f64) <= world.world_surface {
                    if low_tiles && (world.moon_phase == 0 || rng.next_max(2) == 0) {
                        if rng.next_max(2) == 0 {
                            if rng.next_max(50) == 0 {
                                npc.ai[1] = 194.0;
                            } else if rng.next_max(10) == 0 {
                                npc.ai[1] = 195.0;
                            } else {
                                npc.ai[1] = 62.0;
                            }
                        } else {
                            npc.ai[1] = 27.0;
                        }
                    } else {
                        npc.ai[1] = 751.0;
                    }
                } else if !is_this_in_the_rock_layer(world, (npc.y / 16.0) as i32) {
                    npc.ai[1] = match rng.next_max(3) {
                        1 => 3.0,
                        2 => 9.0,
                        _ => 2.0,
                    };
                } else if rng.next_max(10) == 0 {
                    npc.ai[1] = 3609.0;
                } else if low_tiles && world.hard_mode && rng.next_max(2) == 0 {
                    npc.ai[1] = match rng.next_max(6) {
                        1 => 1104.0,
                        2 => 365.0,
                        3 => 1105.0,
                        4 => 366.0,
                        5 => 1106.0,
                        _ => 364.0,
                    };
                } else {
                    npc.ai[1] = match rng.next_max(4) {
                        1 => 150.0,
                        2 => 3086.0,
                        3 => 3081.0,
                        _ => 3.0,
                    };
                }
            } else if num4 > 0 && rng.next_max(num4) == 0 {
                // :61252-61255 - the dart trap.
                npc.ai[1] = 539.0;
            } else if get_good
                && ((npc.y / 16.0) as f64) > world.world_surface
                && rng.next_max(num4) == 0
            {
                // :61256-61259 - the For-The-Worthy lava slime.
                npc.ai[1] = 147.0;
            } else if i == 0 && remix && npc.ai[0] != -999.0 && rng.next_max(3) == 0 {
                // :61260-61263 — the remix lantern.
                npc.ai[1] = 75.0;
            } else if vampire
                && !remix
                && rng.next_max(13) == 0
                && ((npc.y / 16.0) as f64) > world.world_surface
            {
                // :61264-61267 — the draw is BEFORE the depth gate.
                npc.ai[1] = 9.0;
            }
        }
    }
    // :61270.
    npc.net_update = true;
}

/// The target slot's candidate — `Main.player[this.target]`. The C# array
/// always has 256 slots (an unset 255 reads the inactive placeholder), so an
/// invalid/stale slot here maps to `None` rather than falling back to the
/// live session player (`NPC.cs:61868`).
fn target_of<'a>(npc: &Npc, players: &'a [TargetCandidate]) -> Option<&'a TargetCandidate> {
    if npc.target < 0 {
        return None;
    }
    players.get(npc.target as usize)
}

/// `this.TargetClosest()` — `faceTarget = true` default (`NPC.cs:78605`),
/// aiStyle 1. The empty-slice guard is the style24 precedent (the C#
/// always has 255 slots).
fn aim(npc: &mut Npc, world: &World, ctx: &SlimeCtx) {
    if !ctx.players.is_empty() {
        target_closest(npc, world, ctx.players, true, 1, ctx.ticker);
    }
}

/// `(float)Math.Sqrt(x*x + y*y)` — f32 mul/add, f64 root, f32 cast
/// (`:61873`, `Vector2.Distance`/`Length`).
fn sqrt_f32(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `GetAttackDamage_ForProjectiles_MultiLerp(15f, 17f, 20f)`
/// (`NPC.cs:7091-7094`): `(int)Utils.MultiLerp(GetLerpValue(Classic,
/// Master, difficulty, clamped: true), 15, 17, 20)` — classic 15,
/// expert 17, master 20 (Master implies Expert, so `master` wins).
fn attack_damage_multi_lerp(expert: bool, master: bool) -> i32 {
    if master {
        20
    } else if expert {
        17
    } else {
        15
    }
}

/// `Collision.CanHit(this, Main.player[target])` for the content rows
/// (`NPC.cs:61403`): the NPC's own box against the candidate's.
fn slime_can_hit(world: &World, x: f32, y: f32, w: f32, h: f32, p: &TargetCandidate) -> bool {
    crate::projectile::can_hit(world, x, y, w, h, p.x, p.y, p.width as f32, p.height as f32)
}

/// `DelegateMethods.NotSolidOrPlatforms(x, y)` (`DelegateMethods.cs:840-856`)
/// — the delegate `Collision.CanHitWithCheck` runs on every walked cell for
/// the ore slimes' under-player hover (`NPC.cs:61433`). A missing tile is
/// handled by the caller (`false`); an inactive tile passes; an active tile
/// passes only when it is neither `tileSolid` nor a
/// `TileID.Sets.Platforms` platform.
fn not_solid_or_platforms(t: &tr_core::tile::Tile) -> bool {
    if !t.active() {
        return true;
    }
    if tr_core::tiledata::TILE_SOLID.has(t.kind)
        || tr_core::tiledata::SET_PLATFORMS.has(t.kind)
    {
        return false;
    }
    true
}

/// `Collision.CanHitWithCheck(this, Main.player[target],
/// DelegateMethods.NotSolidOrPlatforms)` (`Collision.cs:492-588`,
/// `NPC.cs:61433`) — the ore slimes' under-player hover gate. The walk
/// mirrors [`slime_can_hit`]'s `Collision.CanHit` (`Collision.cs:388-480`:
/// the float anchor formula, the same clamps, the same two-tile flank test
/// `:551`/`:567`) but ends each cell with the delegate (`:581`) instead of
/// `CanHit`'s `tileSolidTop`-allowing `while` exit (`:473`): an active
/// non-actuated full-solid non-top cell stops at `:576`, and the delegate
/// rejects any remaining active `tileSolid`/platform cell.
fn slime_can_hit_with_check(
    world: &World,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    p: &TargetCandidate,
) -> bool {
    // `:494-497` — `(int)((pos + Width / 2) / 16f)`: the INTEGER half-width
    // widened to float, then the f32 divide truncated toward zero.
    let mut ax = ((x + (w as i32 / 2) as f32) / 16.0) as i32;
    let mut ay = ((y + (h as i32 / 2) as f32) / 16.0) as i32;
    let mut bx = ((p.x + (p.width / 2) as f32) / 16.0) as i32;
    let mut by = ((p.y + (p.height / 2) as f32) / 16.0) as i32;
    // `:498-529` — the clamps (`maxTilesY - 40` underworld cap; `.max(1)`
    // keeps tiny test worlds panic-free like the shared `can_hit`).
    let right = (world.width - 1).max(1);
    let bottom = (world.height - 40).max(1);
    ax = ax.clamp(1, right);
    bx = bx.clamp(1, right);
    ay = ay.clamp(1, bottom);
    by = by.clamp(1, bottom);
    // `:551`/`:567` — the flank test's full solid (the
    // `projectile::full_solid` conjunction: active, not actuated,
    // `tileSolid`, not `tileSolidTop`, no slope, no half-brick).
    let full_solid = |t: &tr_core::tile::Tile| {
        !t.inactive()
            && t.active()
            && tr_core::tiledata::TILE_SOLID.has(t.kind)
            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
            && t.slope() == 0
            && !t.half_brick()
    };
    loop {
        if ax == bx && ay == by {
            return true;
        }
        if (ax - bx).abs() > (ay - by).abs() {
            ax += if ax >= bx { -1 } else { 1 };
            let (a, b) = (world.tile(ax, ay - 1), world.tile(ax, ay + 1));
            let (Some(a), Some(b)) = (a, b) else {
                return false;
            };
            if full_solid(a) && full_solid(b) {
                return false;
            }
        } else {
            ay += if ay >= by { -1 } else { 1 };
            let (a, b) = (world.tile(ax - 1, ay), world.tile(ax + 1, ay));
            let (Some(a), Some(b)) = (a, b) else {
                return false;
            };
            if full_solid(a) && full_solid(b) {
                return false;
            }
        }
        // `:572-579` — a null cell or an active non-actuated full-solid
        // non-top cell stops the walk.
        let Some(step) = world.tile(ax, ay) else {
            return false;
        };
        if !step.inactive()
            && step.active()
            && tr_core::tiledata::TILE_SOLID.has(step.kind)
            && !tr_core::tiledata::TILE_SOLID_TOP.has(step.kind)
        {
            return false;
        }
        // `:581` — `while (check(num, num2))`; a false delegate result
        // falls through to the `return false` at `:582`.
        if !not_solid_or_platforms(step) {
            return false;
        }
    }
}

/// XNA/FNA `Vector2.Normalize()` — `num = 1f / (float)Math.Sqrt(X*X+Y*Y);
/// X *= num; Y *= num`. UNGUARDED, exactly like the C# at `:61888` (the
/// 184 fan); the style55 precedent.
fn normalize_xna(x: f32, y: f32) -> (f32, f32) {
    let num = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * num, y * num)
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) — the
/// `npc_ai_pumpkin_boss.rs` shape: active, solid, not top-only, no
/// half-brick, no slope, not framed off; out-of-bounds → false.
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && tr_core::tiledata::TILE_SOLID.has(t.kind)
            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
    })
}

/// The `maxTilesY - 40` bottom guard of `Collision.SolidCollision`
/// (`Collision.cs:2713-2746`). Real worlds are >= 1200 rows, so the bound is
/// well inside the map; the tiny unit-test worlds (32 rows) would otherwise
/// produce `max < min` and panic in `clamp`, or an empty scan that misses the
/// ground row. Fall back to the last row there.
fn scan_bottom(height: i32) -> i32 {
    if height >= 41 {
        height - 40
    } else {
        (height - 1).max(0)
    }
}

/// `Collision.SolidCollision(position, width, height)`
/// (`Collision.cs:2713-2746`): the padded ±1/+2 tile scan (clamped to the
/// world, Y to `maxTilesY - 40`), solid-not-top tiles with the half-brick
/// 8-px lift, strict overlap. NOTE: unlike `WorldGen.SolidTile` this does
/// NOT exclude slopes — port verbatim.
fn solid_collision(world: &World, x: f32, y: f32, w: i32, h: i32) -> bool {
    let x0 = ((x / 16.0) as i32 - 1).clamp(0, world.width - 1);
    let x1 = (((x + w as f32) / 16.0) as i32 + 2).clamp(0, world.width - 1);
    let y0 = ((y / 16.0) as i32 - 1).clamp(0, scan_bottom(world.height));
    let y1 = (((y + h as f32) / 16.0) as i32 + 2).clamp(0, scan_bottom(world.height));
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if !t.inactive()
                && t.active()
                && tr_core::tiledata::TILE_SOLID.has(t.kind)
                && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
            {
                let tx = (i * 16) as f32;
                let mut ty = (j * 16) as f32;
                let mut th = 16;
                if t.half_brick() {
                    ty += 8.0;
                    th -= 8;
                }
                if x + w as f32 > tx && x < tx + 16.0 && y + h as f32 > ty && y < ty + th as f32 {
                    return true;
                }
            }
        }
    }
    false
}

/// `Collision.WetCollision(Position, Width, Height)`
/// (`Collision.cs:1575-1655`) — returns `(wet, honey, shimmer)`, the
/// Entity flags `NPC.cs:94346-94358` copies. The probe box is the centre
/// shrunk to `min(10, width) × min(height/2, height)` (INTEGER halves);
/// the scan is the padded ±1/+2 range clamped to `maxTilesY - 40`; the
/// FIRST overlapping liquid cell wins (early return) and sets the kind
/// flags from that cell (`tile.honey()`/`tile.shimmer()`,
/// `Tile.cs` — the port's `liquid_kind`); a liquid-less SLOPED tile under
/// liquid counts via the tile above (the `:1630-1651` else arm, honey
/// ELSE-IF shimmer there). The liquid surface drops by
/// `(256 - liquid)/32 * 2` px (`:1613-1616`).
pub fn wet_collision(world: &World, x: f32, y: f32, w: i32, h: i32) -> (bool, bool, bool) {
    let mut honey = false;
    let mut shimmer = false;
    let mut num = 10;
    let mut num2 = h / 2;
    if num > w {
        num = w;
    }
    if num2 > h {
        num2 = h;
    }
    let px = x + (w / 2) as f32 - (num / 2) as f32;
    let py = y + (h / 2) as f32 - (num2 / 2) as f32;
    let x0 = ((x / 16.0) as i32 - 1).clamp(0, world.width - 1);
    let x1 = (((x + w as f32) / 16.0) as i32 + 2).clamp(0, world.width - 1);
    // `Collision.cs:1597-1598`: both bounds clamp to `0..maxTilesY - 40`, so a
    // world of 40 rows or fewer scans zero rows and reads dry (no height-1
    // fallback like `solid_collision`'s scan_bottom).
    let bottom = (world.height - 40).max(0);
    let y0 = ((y / 16.0) as i32 - 1).clamp(0, bottom);
    let y1 = (((y + h as f32) / 16.0) as i32 + 2).clamp(0, bottom);
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if t.liquid > 0 {
                let tx = (i * 16) as f32;
                let mut ty = (j * 16) as f32;
                let mut th = 16;
                let num5 = (256 - t.liquid as i32) as f32 / 32.0;
                ty += num5 * 2.0;
                th -= (num5 * 2.0) as i32;
                if px + num as f32 > tx
                    && px < tx + 16.0
                    && py + num2 as f32 > ty
                    && py < ty + th as f32
                {
                    if t.liquid_kind() == LiquidKind::Honey {
                        honey = true;
                    }
                    if t.liquid_kind() == LiquidKind::Shimmer {
                        shimmer = true;
                    }
                    return (true, honey, shimmer);
                }
            } else {
                if !t.active() || t.slope() == 0 || j <= 0 {
                    continue;
                }
                let Some(above) = world.tile(i, j - 1) else {
                    continue;
                };
                if above.liquid <= 0 {
                    continue;
                }
                let tx = (i * 16) as f32;
                let ty = (j * 16) as f32;
                if px + num as f32 > tx
                    && px < tx + 16.0
                    && py + num2 as f32 > ty
                    && py < ty + 16.0
                {
                    if above.liquid_kind() == LiquidKind::Honey {
                        honey = true;
                    } else if above.liquid_kind() == LiquidKind::Shimmer {
                        shimmer = true;
                    }
                    return (true, honey, shimmer);
                }
            }
        }
    }
    (false, honey, shimmer)
}

/// `NPC.UpdateNPC_UpdateGravity(out maxFallSpeed)` (`NPC.cs:92134-92212`)
/// for the aiStyle-1 kinds: base `NPC.gravity = 0.3`, `maxFallSpeed = 10`
/// (`:92136-92137`); NONE of the per-type rows (`:92138-92181`: 258/425/
/// 576/577/427/426/541/aiStyle-7) matches a slime kind. The depth factor
/// `num2 = (y/16 - (60 + 10·(maxTilesX/4200)²)) / (worldSurface/6)` clamped
/// [0.25, 1] (`:92182-92192`, the `npc_ai_golem.rs::body_gravity` shape —
/// f32 numerator, f64 divide), then the wet merges: **shimmer 0.15/5.5**
/// (`:92196-92200`), **honey 0.1/4** (`:92201-92205`), water 0.2/7
/// (`:92206-92210`). The live stand-in's dry 0.4/8 pair is invented
/// (audit §1b). The caller applies `vy += gravity` + the cap AFTER the AI
/// (`NPC.cs:91704-91711`).
pub fn slime_gravity(
    y: f32,
    max_tiles_x: i32,
    world_surface: f64,
    wet: bool,
    honey_wet: bool,
    shimmer_wet: bool,
) -> (f32, f32) {
    let mut max_fall = 10.0f32;
    let mut gravity = 0.3f32;
    let num = max_tiles_x as f32 / 4200.0;
    let mut num2 =
        ((y / 16.0 - (60.0 + 10.0 * (num * num))) as f64 / (world_surface / 6.0)) as f32;
    if num2 < 0.25 {
        num2 = 0.25;
    }
    if num2 > 1.0 {
        num2 = 1.0;
    }
    gravity *= num2;
    if wet {
        if shimmer_wet {
            gravity = 0.15;
            max_fall = 5.5;
        } else if honey_wet {
            gravity = 0.1;
            max_fall = 4.0;
        } else {
            gravity = 0.2;
            max_fall = 7.0;
        }
    }
    (gravity, max_fall)
}

/// `new Color((R*19 + r)/20, (G*19 + g)/20, (B*19 + b)/20, (A*19 + a)/20)`
/// (`NPC.cs:61281`): the integer 19/20 lerp the type-1 paint tint applies to
/// `NPC.color`. `rgb` is the target colour's added constant, `a` the added
/// alpha constant (100 for the tile arm, per-arm elsewhere).
fn paint_lerp(c: [u8; 4], rgb: [u8; 3], a: u8) -> [u8; 4] {
    let f = |old: u8, add: u8| ((old as u32 * 19 + add as u32) / 20) as u8;
    [f(c[0], rgb[0]), f(c[1], rgb[1]), f(c[2], rgb[2]), f(c[3], a)]
}

/// The family entry — `NPC.AI_001_Slimes` (`NPC.cs:61036-62442`), the
/// ported scope (module header). Writes only the fields the C# arm
/// writes: velocity, position nudges, `ai[0..3]`, `localAI[0]`,
/// `aiAction`, `direction`, `netUpdate`, `frame`/`rotation` (the -999
/// freeze) and the `TargetClosest` tracking fields. It does NOT integrate
/// position or apply gravity — the C# arm ends before the generic
/// `UpdateNPC` tail (`:91704-91732`).
pub fn ai_001_slimes(
    npc: &mut Npc,
    world: &World,
    ctx: &SlimeCtx,
    rng: &mut UnifiedRandom,
) -> SlimeEffects {
    ai_001_slimes_impl(npc, world, ctx, rng, None, None, 0.0)
}

/// [`ai_001_slimes`] with the caller's live `Main.gore` pool: the confetti
/// slime's `Next(60)` ambient gore (E6, `NPC.cs:61629-61635`) spawns through
/// `npc_hit_effect_e::confetti_slime_ambient_gore` on the same stream; `None`
/// consumes the identical draws without retaining slots (the scratch-pool
/// rule).
pub fn ai_001_slimes_with_gore(
    npc: &mut Npc,
    world: &World,
    ctx: &SlimeCtx,
    rng: &mut UnifiedRandom,
    gore: Option<&mut tr_core::gore::GorePool>,
) -> SlimeEffects {
    ai_001_slimes_impl(npc, world, ctx, rng, gore, None, 0.0)
}

/// [`ai_001_slimes`] with the live `DustPool`: the 676 ShimmerSlime's
/// `Dust.NewDustPerfect(pos, 306)` (`NPC.cs:61835`) allocates IN STEP so the
/// allocator's own draws land before the hue (`:61839`) and scale (`:61848`)
/// `NextFloat`s, exactly as C#. `tve` is `Main.timeForVisualEffects`.
pub fn ai_001_slimes_with_dust(
    npc: &mut Npc,
    world: &World,
    ctx: &SlimeCtx,
    rng: &mut UnifiedRandom,
    gore: Option<&mut tr_core::gore::GorePool>,
    dust: Option<(&mut tr_core::particles::DustPool, &tr_core::particles::SpawnCtx)>,
    tve: f32,
) -> SlimeEffects {
    ai_001_slimes_impl(npc, world, ctx, rng, gore, dust, tve)
}

fn ai_001_slimes_impl(
    npc: &mut Npc,
    world: &World,
    ctx: &SlimeCtx,
    rng: &mut UnifiedRandom,
    mut gore: Option<&mut tr_core::gore::GorePool>,
    mut dust: Option<(&mut tr_core::particles::DustPool, &tr_core::particles::SpawnCtx)>,
    tve: f32,
) -> SlimeEffects {
    let mut fx = SlimeEffects::default();
    let t = cs_type(npc);
    let (mut w, mut h) = npc.size();
    let mut wi = w as i32;
    let mut hi = h as i32;
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    // `Main.masterMode` (`Main.cs:2897`) — the world difficulty row
    // (`npc_master_mode(world)`), the third `MultiLerp` input of the
    // 658/659 shooters (`GetAttackDamage_ForProjectiles_MultiLerp(15f, 17f,
    // 20f)`, `NPC.cs:7091-7094`, called `:62010`/`:62045`/`:62094`).
    let master_mode = crate::npc::npc_master_mode(world);

    // :61038-61050 — the 75-lantern (W4-04 B2/F3). Runs BEFORE the item
    // init, in source order: the light every tick; the `Next(12)` gate and,
    // on a hit, the 3 `NextFloat` dust body (`NextVector2CircularEdge` = 1
    // float via NextVector2Unit, then the radius float, then the velocity).
    if t == 1 && npc.ai[1] == 75.0 {
        let num = 0.3f32;
        let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
        // :61041 — Lighting.AddLight(centre tile, 0.8/0.7/0.1 * num).
        let (lx, ly) = ((cx / 16.0) as i32, (cy / 16.0) as i32);
        npc.wants_ai_light
            .push((lx, ly, [0.8 * num, 0.7 * num, 0.1 * num]));
        // :61042 — the `Next(12)` gate.
        if rng.next_max(12) == 0 {
            // :61044 — `(2π·NextFloat()).ToRotationVector2()` -> (cos, sin).
            let angle = std::f32::consts::TAU * rng.next_float();
            let cos_a = (angle as f64).cos() as f32;
            let sin_a = (angle as f64).sin() as f32;
            // the radius factor `0.3 + NextFloat()*0.5` (the SECOND draw).
            let radius = 0.3 + rng.next_float() * 0.5;
            // the position: `Center + (0, height*0.2) + edge * radius`.
            let px = cx + cos_a * w * radius;
            let py = cy + h * 0.2 + sin_a * (h * 0.6) * radius;
            // the velocity `(0, -NextFloat()*0.3 - 1.5)` (the THIRD draw).
            let vy = (0.0 - rng.next_float()) * 0.3 - 1.5;
            if let Some((pool, dust_ctx)) = dust.as_mut() {
                // audit 4 c10301 — `Dust.NewDustPerfect` runs HERE, in
                // source order (`:61044`), before the item init (`:61051`)
                // and every later AI draw; the allocator's own draws land on
                // the same stream at the call point.
                let idx = pool.new_dust_perfect(
                    rng,
                    dust_ctx,
                    world,
                    glam::Vec2::new(px, py),
                    228,
                    Some(glam::Vec2::new(0.0, vy)),
                    127,
                    tr_core::particles::Color::default(),
                    1.0,
                );
                if let Some(slot) = pool.slots_mut().get_mut(idx) {
                    slot.scale = 0.5;
                    slot.fade_in = 1.1;
                    slot.no_gravity = true;
                    slot.no_light = true;
                }
            } else {
                fx.lantern_dust.push(SlimeLanternDust {
                    x: px,
                    y: py,
                    vx: 0.0,
                    vy,
                });
            }
        }
    }

    // :61051-61271 — the item-content init. I6-2 lands it here
    // (`:61051-61271` + `GenerateItemInsideBody` `:62453-62567`): the once-
    // at-spawn `ai[1]` seed (positive item id, or -1 "checked, empty").
    init_slime_item(npc, world, ctx, rng);
    // :61272-61388 — the type-1 paint tint. The port had no `Npc::color`
    // field before; it now carries the live tint (the draw's `GetColor`
    // overlay, `render/entities.rs`), so the block lands verbatim.
    if t == 1 {
        let mut flag = false;
        let y = ((npc.y + h + 1.0) / 16.0) as i32; // `(int)((Bottom.Y + 1f)/16f)`
        let x1 = ((npc.x + w) / 16.0) as i32; // `<= Right.X / 16f`
        for x in (npc.x / 16.0) as i32..=x1 {
            // `WorldGen.SolidTile3(j, num10) && tile.color() > 0 &&
            // tile.color() != 30` (`:61278`).
            if !tr_core::stray::solid_tile3(world, x, y) {
                continue;
            }
            let Some(tile) = world.tile(x, y) else { continue };
            let paint = tile.paint();
            if paint == 0 || paint == 30 {
                continue;
            }
            let rgb = tr_core::tile_light::paint_color_bytes(paint);
            // `(R*19 + color.R)/20`, alpha `(A*19 + 100)/20` (`:61281`).
            npc.color = paint_lerp(npc.color, rgb, 100);
            flag = true;
        }
        if npc.ai[1] > 0.0 && !flag {
            // `:61285-61387` — the content-slime tints, in source order (the
            // `3086`/`3736` rows carry their own alpha adds).
            let get_good = world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
            let arm = match npc.ai[1] as i32 {
                751 => Some(([185, 235, 255], 100)), // `:61289`
                2 => Some(([169, 125, 93], 150)),    // `:61293`
                3 => Some(([128, 128, 128], 150)),   // `:61297`
                9 => Some(([229, 149, 93], 150)),    // `:61301`
                150 => Some(([193, 202, 203], 100)), // `:61305`
                3086 => Some(([59, 28, 136], 150)),  // `:61309`
                3081 => Some(([138, 145, 170], 150)), // `:61313`
                147 => Some(([189, 159, 139], 150)), // `:61317`
                29 => Some(([220, 36, 117], 125)),   // `:61321`
                3609 => Some(([232, 172, 162], 150)), // `:61325`
                3736 => Some(([255, 66, 152], 125)), // `:61329`
                3737 => Some(([179, 132, 255], 125)), // `:61333`
                // `:61337` — the R byte has no added constant.
                3738 => Some(([0, 206, 180], 125)),
                1345 => Some(([200, 200, 200], 50)), // `:61341`
                5395 => Some(([198, 72, 12], 150)),  // `:61345`
                1124 => Some(([255, 158, 49], 150)), // `:61349`
                1125 => Some(([255, 156, 12], 150)), // `:61353`
                314 => Some(([79, 163, 241], 75)),   // `:61357`
                364 => Some(([37, 118, 172], 100)),  // `:61361`
                1104 => Some(([227, 52, 14], 100)),  // `:61365`
                365 => Some(([22, 119, 125], 100)),  // `:61369`
                1105 => Some(([205, 30, 199], 100)), // `:61373`
                366 => Some(([173, 15, 13], 100)),   // `:61377`
                1106 => Some(([91, 90, 119], 100)),  // `:61381`
                8 if get_good => Some(([253, 62, 3], 100)), // `:61383`
                _ => None,
            };
            if let Some((rgb, a)) = arm {
                npc.color = paint_lerp(npc.color, rgb, a);
            }
        }
    }
    //
    // :61389-61738 — the `SlimeCanContainItems[type] && ai[1] > 0` content
    // block. The STAT/EFFECT rows are ported here; the rows that spawn dust /
    // gore / minions need the `npc.rs` fx seams and stay deferred — their
    // primary `Main.rand` GATE draw is still consumed in-arm (the 81/147/184
    // "gate kept, body skipped" convention). The `_givenName` rows
    // (`NPC.cs:61459-61704`, A02-0117) write `npc.given_name` via
    // `lang::text("SpecialNPCName.*")` in the matching arm.
    let no_traps = world.seeds.contains(tr_core::seeds::SeedFlags::NO_TRAPS);
    let get_good = world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    // The C# rows read `NPC.gravity` (the field `UpdateNPC_UpdateGravity`
    // feeds, `NPC.cs:92134-92212`); [`slime_gravity`] is the port's value.
    let (gravity, _max_fall) = slime_gravity(
        npc.y,
        world.width,
        world.world_surface,
        ctx.wet,
        ctx.honey_wet,
        ctx.shimmer_wet,
    );
    let mut flag2 = false;
    if slime_can_contain_items(t) && npc.ai[1] > 0.0 {
        let item = npc.ai[1] as i32;
        // A02-0009 — `NPC.defLifeMax` / `defDefense` / `defDamage`
        // (`NPC.cs:6479-6483`): the bases `ScaleStats` snapshots at its tail
        // (`:18209-18211`, the port's `Npc::def_scaled`), NOT the SetDefaults
        // rows and NOT the live per-tick `max_hp`/`defense_override`/
        // `damage_override` this block rewrites (ore ×3, heart ×2, ...): the
        // `lifeMax == defLifeMax` gate compares against the fixed snapshot,
        // so it fires once. Fallback: the kind/variant SetDefaults rows when
        // `ScaleStats` never ran (plain Classic spawn).
        let (def_damage, def_defense, def_life_max) = npc.def_scaled.unwrap_or_else(|| {
            if npc.kind == NpcKind::Slime {
                let st = npc.slime.stats();
                (st.damage, st.defense, st.life)
            } else {
                (
                    npc.kind.contact_damage(),
                    npc.def_defense_override.unwrap_or_else(|| npc.base_defense()),
                    npc.kind.max_hp(),
                )
            }
        });
        match item {
            539 if ctx.net_mode != 1 => {
                // :61392-61406 — the dart-trap slime's 1073 dart (20 dmg, kb 2).
                let mut num11 = 300;
                if no_traps {
                    num11 -= 120;
                }
                if get_good {
                    num11 -= 120;
                }
                if rng.next_max(num11) == 0 {
                    if let Some(p) = target_of(npc, ctx.players) {
                        if p.active && !p.dead && !p.npc_type_no_aggro
                            && slime_can_hit(world, npc.x, npc.y, w, h, p)
                        {
                            let (cx, cy) = npc.center();
                            fx.shots.push(SlimeShot {
                                // `:61405` — `(int)Center.X` truncates X to int; Y stays float.
                                x: (cx as i32) as f32,
                                y: cy,
                                vx: npc.facing as f32 * 12.0,
                                vy: 0.0,
                                kind: 1073,
                                damage: 20,
                                knockback: 2.0,
                            });
                        }
                    }
                }
            }
            364 | 1104 | 365 | 1105 | 366 | 1106 => {
                // :61408-61481 — the ore slimes: 3× stats, the size step and
                // the under-player hover (`flag2`).
                npc.damage_override = Some(def_damage * 3);
                npc.defense_override = Some(def_defense + 30);
                npc.buffs.buff_immune[70] = false;
                npc.buffs.buff_immune[397] = false;
                npc.buffs.buff_immune[395] = false;
                npc.buffs.buff_immune[20] = false;
                npc.kb_resist_override = Some(0.0);
                // `lavaImmune = true` (:61410) — the live per-instance field
                // (`NPC.cs:94608` reads the instance field).
                npc.live_lava_immune = true;
                if npc.max_hp == def_life_max {
                    npc.x += (wi / 2) as f32;
                    npc.y += hi as f32;
                    npc.scale *= 1.2;
                    let nw = (wi as f32 * npc.scale) as i32;
                    let nh = (hi as f32 * npc.scale) as i32;
                    npc.size_override = Some((nw as f32, nh as f32));
                    npc.x -= (nw / 2) as f32;
                    npc.y -= nh as f32;
                    // :61423-61424 updates width/height in place: the hover
                    // gate and later SolidCollision read the new box.
                    (w, h) = npc.size();
                    wi = w as i32;
                    hi = h as i32;
                    if npc.hp == npc.max_hp {
                        npc.hp = def_life_max * 3;
                    }
                    npc.max_hp = def_life_max * 3;
                }
                // :61433-61454 — under the player: flag2 = true, direction 0,
                // `vx *= 0.5`, hover; otherwise the gravity rows. The C#
                // `CanHitWithCheck(NotSolidOrPlatforms)` is the dedicated
                // port below (not the plain `CanHit` of [`slime_can_hit`],
                // whose solid-top/platform arm differs).
                let mut hover = false;
                if let Some(p) = target_of(npc, ctx.players) {
                    hover = npc.y + h < p.y
                        && npc.x + w >= p.x
                        && npc.x <= p.x + p.width as f32
                        && slime_can_hit_with_check(world, npc.x, npc.y, w, h, p);
                }
                if hover {
                    flag2 = true;
                    npc.facing = 0;
                    npc.vx *= 0.5;
                    if npc.vy < 0.0 {
                        npc.vy = 0.0;
                    }
                    npc.vy += gravity;
                } else {
                    if npc.vy > 0.0 {
                        npc.vy += gravity;
                    }
                    if npc.vy < 0.0 {
                        npc.vy -= gravity * 0.75;
                    }
                }
                // :61455 — Lighting.AddLight(position, color.R/500, ...).
                let c = npc.color;
                npc.wants_ai_light.push((
                    (npc.x / 16.0) as i32,
                    (npc.y / 16.0) as i32,
                    [
                        c[0] as f32 / 500.0,
                        c[1] as f32 / 500.0,
                        c[2] as f32 / 500.0,
                    ],
                ));
                npc.extra_value = 0;
                // A02-0117 / :61458-61480 — the ore slimes' `_givenName` rows.
                npc.given_name = crate::lang::text(match item {
                    364 => "SpecialNPCName.CobaltSlime",
                    1104 => "SpecialNPCName.PalladiumSlime",
                    365 => "SpecialNPCName.MythrilSlime",
                    1105 => "SpecialNPCName.OrichalcumSlime",
                    366 => "SpecialNPCName.AdamantiteSlime",
                    _ => "SpecialNPCName.TitaniumSlime", // 1106
                });
            }
            2 => {
                // :61482-61489 — the Dirt Slime's +9 cadence on the ground.
                npc.given_name = crate::lang::text("SpecialNPCName.DirtSlime"); // `:61484`
                if npc.vy == 0.0 {
                    npc.ai[0] += 9.0;
                }
            }
            9 => {
                // :61490-61494 — the Wood Slime's defense row.
                npc.given_name = crate::lang::text("SpecialNPCName.WoodSlime"); // `:61492`
                npc.defense_override = Some(def_defense + 16);
            }
            3 if npc.vy != 0.0 => {
                // :61495-61502 — the Stone Slime's faster fall.
                npc.given_name = crate::lang::text("SpecialNPCName.StoneSlime"); // `:61497`
                if npc.vy > 0.0 {
                    npc.vy += gravity * 2.0;
                }
            }
            751 if npc.vy != 0.0 => {
                // :61503-61507 — the Cloud Slime's lift.
                npc.given_name = crate::lang::text("SpecialNPCName.CloudSlime"); // `:61505`
                npc.vy -= gravity * 0.6;
            }
            150 => {
                // :61508-61524 — the Web Slime: the `Next(120)` gate is
                // server-side only (`Main.netMode != 1`, :61511); on a hit the
                // two tile-coordinate rolls (`Next((int)(Left.X/16f),
                // (int)(Right.X/16f)+1)` and the Y twin, :61513-61514) are
                // consumed in source order. `:61515-61522` — on a hit the
                // inactive cell takes `WorldGen.PlaceTile(num12, num13, 51,
                // mute: true)` (`SendTileSquare` is the netMode == 2 arm; the
                // port's net_mode is 0). The AI holds `&World`, so the write
                // queues on `Npc::wants_slime_web` for the sim's slot-turn
                // drain (audit 4 c10317).
                npc.given_name = crate::lang::text("SpecialNPCName.WebSlime"); // `:61510`
                if ctx.net_mode != 1 && rng.next_max(120) == 0 {
                    let num12 = rng.next_range(
                        (npc.x / 16.0) as i32,
                        ((npc.x + w) / 16.0) as i32 + 1,
                    );
                    let num13 = rng.next_range(
                        (npc.y / 16.0) as i32,
                        ((npc.y + h) / 16.0) as i32 + 1,
                    );
                    if world.tile(num12, num13).is_some_and(|t| !t.active()) {
                        npc.wants_slime_web = Some((num12, num13));
                    }
                }
            }
            3086 => {
                // :61525-61530 — the Granite Slime.
                npc.given_name = crate::lang::text("SpecialNPCName.GraniteSlime"); // `:61527`
                npc.defense_override = Some(def_defense + 16);
                npc.kb_resist_override = Some(0.0);
            }
            3081 => {
                // :61531-61536 — the Marble Slime.
                npc.given_name = crate::lang::text("SpecialNPCName.MarbleSlime"); // `:61533`
                npc.defense_override = Some(def_defense + 16);
                npc.kb_resist_override = Some(0.0);
            }
            147 => {
                // :61537-61541 — the Spike Slime's double contact damage.
                npc.given_name = crate::lang::text("SpecialNPCName.SpikeSlime"); // `:61539`
                npc.damage_override = Some(def_damage * 2);
            }
            8 if get_good => {
                // :61542-61550 — the Torch Slime.
                npc.given_name = crate::lang::text("SpecialNPCName.TorchSlime"); // `:61544`
                npc.buffs.add_buff(24, 216000);
                npc.buffs.buff_immune[323] = true;
                npc.buffs.buff_immune[44] = true;
                npc.buffs.buff_immune[324] = true;
                npc.buffs.buff_immune[39] = true;
            }
            5395 => {
                // :61551-61562 — the Poo Slime: `Next(30) == 0`; on a hit
                // `NextVector2FromRectangle(Hitbox)` = 2 `NextFloat`
                // (Utils.cs:1283-1285, the integer-truncated top-left). The
                // PooFly particle request (:61557-61560) has no seam here.
                npc.given_name = crate::lang::text("SpecialNPCName.PooSlime"); // `:61553`
                if rng.next_max(30) == 0 {
                    let _px = (npc.x as i32) as f32 + rng.next_float() * wi as f32;
                    let _py = (npc.y as i32) as f32 + rng.next_float() * hi as f32;
                }
            }
            1124 => {
                // :61563-61580 — the Hive Slime: the `_givenName` row is
                // unconditional (`:61565`); `Next(60) == 7` AND
                // `target >= 0 && Collision.CanHit(this, Main.player[target])`
                // are server-side only (`Main.netMode != 1`, `:61567`);
                // on a hit `Next(210, 212)` (210/211 = Bee/BeeSmall), the
                // `NewNPC` (bottom-centre `(int)Center`), then
                // `Next(-20, 21)` for `velocity.X * 0.1` before `Normalize()*3`,
                // `localAI[0] = ai[1] = 60`, `CanBeReplacedByOtherNPCs`.
                npc.given_name = crate::lang::text("SpecialNPCName.HiveSlime");
                if ctx.net_mode != 1 && rng.next_max(60) == 7 {
                    if let Some(p) = target_of(npc, ctx.players) {
                        if slime_can_hit(world, npc.x, npc.y, w, h, p) {
                            let num14 = rng.next_range(210, 212);
                            let vx_roll = rng.next_range(-20, 21) as f32 * 0.1;
                            let (nx, ny) = normalize_xna(vx_roll, -1.0);
                            let kind = if num14 == 210 {
                                NpcKind::Bee
                            } else {
                                NpcKind::BeeSmall
                            };
                            let (cx, cy) = npc.center();
                            // audit 4 c10318 — `localAI[0] = 60`,
                            // `ai[1] = 60` and `CanBeReplacedByOtherNPCs`
                            // (`:61570-61577`) ride `wants_slime_bee`: the
                            // sim's `NewNPC` drain applies all three on the
                            // fresh minion (the generic `NpcSpawnRequest`
                            // carries neither field).
                            npc.wants_slime_bee = Some((
                                kind,
                                (cx as i32) as f32,
                                (cy as i32) as f32,
                                nx * 3.0,
                                ny * 3.0,
                            ));
                        }
                    }
                }
            }
            1125 => {
                // :61581-61584 — the Honey Slime is name-only.
                npc.given_name = crate::lang::text("SpecialNPCName.HoneySlime"); // `:61583`
            }
            314 => {
                // :61585-61610 — the Herb Slime: the `Next(60)` gate then
                // `Dust.NewDust(position, width, height, 41, 0, 0, 250,
                // default, 0.8)` (queued; the pool allocator draws replay on
                // the same stream at the `fx.dust` drain), the light, then the
                // `Next(180)` herb-placement gate (`PlaceSuitableHerbHere` +
                // `localAI[3]++` is a world edit — deferred, cross-file).
                npc.given_name = crate::lang::text("SpecialNPCName.HerbSlime"); // `:61587`
                if rng.next_max(60) == 0 {
                    if let Some((pool, dust_ctx)) = dust.as_mut() {
                        // audit 4 c10301 — inline `Dust.NewDust(41)` at the
                        // gate position (`:61590`); no post-spawn writes.
                        let _ = pool.new_dust(
                            rng,
                            dust_ctx,
                            world,
                            glam::Vec2::new(npc.x, npc.y),
                            wi,
                            hi,
                            41,
                            0.0,
                            0.0,
                            250,
                            tr_core::particles::Color::default(),
                            0.8,
                        );
                    } else {
                        fx.dust.push(SlimeDustSpawn {
                            x: npc.x,
                            y: npc.y,
                            width: wi,
                            height: hi,
                            dust_type: 41,
                            speed_x: 0.0,
                            speed_y: 0.0,
                            alpha: 250,
                            color: [0; 4],
                            scale: 0.8,
                            velocity_scale: 1.0,
                            no_gravity: false,
                        });
                    }
                }
                let (cx, cy) = npc.center();
                npc.wants_ai_light
                    .push(((cx / 16.0) as i32, (cy / 16.0) as i32, [0.4, 0.9, 1.0]));
                if ctx.net_mode != 1
                    && npc.vy == 0.0
                    && npc.local_ai[3] < 5.0
                    && rng.next_max(180) == 0
                {
                    // audit 4 c10318 — `:61595-61609`: `num16 = (int)(Center.X
                    // / 16f)`, `num17 = (int)((Bottom.Y - 8f) / 16f)`; with
                    // `InWorld && !active` the C# calls `PlaceSuitableHerbHere(
                    // num16, num17 + 1)` and bumps `localAI[3]` when the cell
                    // became active. The AI holds `&World`, so the write
                    // queues on `Npc::wants_slime_herb` for the sim drain.
                    let (_, bh) = npc.size();
                    let num16 = (cx / 16.0) as i32;
                    let num17 = ((npc.y + bh - 8.0) / 16.0) as i32;
                    if num16 >= 0
                        && num16 < world.width
                        && num17 >= 0
                        && num17 < world.height
                        && world.tile(num16, num17).is_some_and(|t| !t.active())
                    {
                        npc.wants_slime_herb = Some((num16, num17));
                    }
                }
            }
            3736 | 3737 | 3738 => {
                // :61611-61618 — the Balloon Slime's bounce.
                npc.given_name = crate::lang::text("SpecialNPCName.BalloonSlime"); // `:61613`
                if npc.collide_y && npc.old_vy > 4.0 {
                    npc.vy = -npc.old_vy * 0.7;
                }
            }
            1345 => {
                // :61619-61636 — the Confetti Slime: `Next(30) == 0` →
                // `Next(139, 143)` dust type + `Dust.NewDust(..., 0, -10, 0,
                // default, 1.2)` (queued) then the `Next(-30, 31)` scale and
                // `Next(-50, 51)` velocity.X jitters; `Next(60) == 0` →
                // `Next(276, 283)` gore type + `Gore.NewGore`'s own two rolls
                // (`Next(10, 31)`, `Next(-20, 21)`, Gore.cs:1401-1402) + the
                // `Next(-20, 21)` scale and `Next(-50, 51)` velocity.X
                // jitters. With a gore pool (the live wrapper) the arm spawns
                // through `npc_hit_effect_e::confetti_slime_ambient_gore`;
                // the dust-only callers consume the identical draws inline.
                npc.given_name = crate::lang::text("SpecialNPCName.ConfettiSlime"); // `:61621`
                if rng.next_max(30) == 0 {
                    let num18 = rng.next_range(139, 143);
                    if let Some((pool, dust_ctx)) = dust.as_mut() {
                        // audit 4 c10301 — `Dust.NewDust` runs inline
                        // (`:61625`), then the two post-write rolls
                        // (`:61626-61627`) in C# order.
                        let idx = pool.new_dust(
                            rng,
                            dust_ctx,
                            world,
                            glam::Vec2::new(npc.x, npc.y),
                            wi,
                            hi,
                            num18,
                            0.0,
                            -10.0,
                            0,
                            tr_core::particles::Color::default(),
                            1.2,
                        );
                        let scale_jitter = rng.next_range(-30, 31) as f32;
                        let vx_jitter = rng.next_range(-50, 51) as f32;
                        if let Some(slot) = pool.slots_mut().get_mut(idx) {
                            slot.scale *= 1.0 + scale_jitter * 0.01;
                            slot.velocity.x += vx_jitter * 0.05;
                        }
                    } else {
                        fx.dust.push(SlimeDustSpawn {
                            x: npc.x,
                            y: npc.y,
                            width: wi,
                            height: hi,
                            dust_type: num18,
                            speed_x: 0.0,
                            speed_y: -10.0,
                            alpha: 0,
                            color: [0; 4],
                            scale: 1.2,
                            velocity_scale: 1.0,
                            no_gravity: false,
                        });
                        let _scale_jitter = rng.next_range(-30, 31);
                        let _vx_jitter = rng.next_range(-50, 51);
                    }
                }
                if let Some(g) = gore.as_deref_mut() {
                    // `:61629-61635` — the confetti slime's ambient gore
                    // (E6), live: the `Next(60)` gate, the type draw, the
                    // kicks and the scale/X-jitter post-writes.
                    let _ = crate::npc_hit_effect_e::confetti_slime_ambient_gore(
                        npc, g, rng, world,
                    );
                } else if rng.next_max(60) == 0 {
                    let _num20 = rng.next_range(276, 283);
                    let _gore_vy = rng.next_range(10, 31);
                    let _gore_vx = rng.next_range(-20, 21);
                    let _gore_scale = rng.next_range(-20, 21);
                    let _gore_vx2 = rng.next_range(-50, 51);
                }
            }
            1103 => {
                // :61637-61654 — the Slush Slime: `Next(3) == 0` →
                // `Dust.NewDustDirect(pos - 2, w + 4, h + 4, 135, vx*0.4,
                // vy*0.4, 100, default, 2.5)` (queued: noGravity, `velocity *=
                // 1.8`; the `velocity.Y -= 0.75` and the `Next(4) == 0`
                // noGravity=false / `scale *= 0.5` post-writes are
                // `SlimeDustSpawn` field gaps — cross-file drain), then
                // `Next(4) == 0`.
                npc.given_name = crate::lang::text("SpecialNPCName.SlushSlime"); // `:61639`
                if rng.next_max(3) == 0 {
                    let px = npc.x + npc.net_offset.x - 2.0;
                    let py = npc.y + npc.net_offset.y - 2.0;
                    if let Some((pool, dust_ctx)) = dust.as_mut() {
                        // audit 4 c10301 — `Dust.NewDustDirect` inline
                        // (`:61643`/`:61661`), then the post-writes
                        // (`noGravity`, `velocity *= 1.8`, `velocity.Y -= 0.75`)
                        // and the `Next(4) == 0` noGravity/scale roll in
                        // source order.
                        let idx = pool.new_dust_direct(
                            rng,
                            dust_ctx,
                            world,
                            glam::Vec2::new(px, py),
                            wi + 4,
                            hi + 4,
                            135,
                            npc.vx * 0.4,
                            npc.vy * 0.4,
                            100,
                            tr_core::particles::Color::default(),
                            2.5,
                        );
                        if let Some(slot) = pool.slots_mut().get_mut(idx) {
                            slot.no_gravity = true;
                            slot.velocity *= 1.8;
                            slot.velocity.y -= 0.75;
                        }
                        if rng.next_max(4) == 0 {
                            if let Some(slot) = pool.slots_mut().get_mut(idx) {
                                slot.no_gravity = false;
                                slot.scale *= 0.5;
                            }
                        }
                    } else {
                        fx.dust.push(SlimeDustSpawn {
                            x: px,
                            y: py,
                            width: wi + 4,
                            height: hi + 4,
                            dust_type: 135,
                            speed_x: npc.vx * 0.4,
                            speed_y: npc.vy * 0.4,
                            alpha: 100,
                            color: [0; 4],
                            scale: 2.5,
                            velocity_scale: 1.8,
                            no_gravity: true,
                        });
                        let _scale_gate = rng.next_max(4) == 0;
                    }
                }
            }
            593 => {
                // :61655-61672 — the Snow Slime (the Slush twin, type 135).
                npc.given_name = crate::lang::text("SpecialNPCName.SnowSlime"); // `:61657`
                if rng.next_max(3) == 0 {
                    let px = npc.x + npc.net_offset.x - 2.0;
                    let py = npc.y + npc.net_offset.y - 2.0;
                    if let Some((pool, dust_ctx)) = dust.as_mut() {
                        // audit 4 c10301 — `Dust.NewDustDirect` inline
                        // (`:61643`/`:61661`), then the post-writes
                        // (`noGravity`, `velocity *= 1.8`, `velocity.Y -= 0.75`)
                        // and the `Next(4) == 0` noGravity/scale roll in
                        // source order.
                        let idx = pool.new_dust_direct(
                            rng,
                            dust_ctx,
                            world,
                            glam::Vec2::new(px, py),
                            wi + 4,
                            hi + 4,
                            135,
                            npc.vx * 0.4,
                            npc.vy * 0.4,
                            100,
                            tr_core::particles::Color::default(),
                            2.5,
                        );
                        if let Some(slot) = pool.slots_mut().get_mut(idx) {
                            slot.no_gravity = true;
                            slot.velocity *= 1.8;
                            slot.velocity.y -= 0.75;
                        }
                        if rng.next_max(4) == 0 {
                            if let Some(slot) = pool.slots_mut().get_mut(idx) {
                                slot.no_gravity = false;
                                slot.scale *= 0.5;
                            }
                        }
                    } else {
                        fx.dust.push(SlimeDustSpawn {
                            x: px,
                            y: py,
                            width: wi + 4,
                            height: hi + 4,
                            dust_type: 135,
                            speed_x: npc.vx * 0.4,
                            speed_y: npc.vy * 0.4,
                            alpha: 100,
                            color: [0; 4],
                            scale: 2.5,
                            velocity_scale: 1.8,
                            no_gravity: true,
                        });
                        let _scale_gate = rng.next_max(4) == 0;
                    }
                }
            }
            3347 => {
                // :61673-61679 — the Fossil Slime.
                npc.given_name = crate::lang::text("SpecialNPCName.FossilSlime"); // `:61675`
                npc.alpha = 125;
                npc.ai[0] += 1.0;
                npc.damage_override = Some(def_damage + 10);
            }
            29 => {
                // :61680-61692 — the Heart Slime.
                npc.given_name = crate::lang::text("SpecialNPCName.HeartSlime"); // `:61682`
                npc.defense_override = Some(def_defense + 4);
                if npc.max_hp == def_life_max {
                    if npc.hp == npc.max_hp {
                        npc.hp = def_life_max * 2;
                    }
                    npc.max_hp = def_life_max * 2;
                }
            }
            3609 => {
                // :61693-61698 — the Conveyor Slime.
                npc.given_name = crate::lang::text("SpecialNPCName.ConveyorSlime"); // `:61695`
                npc.defense_override = Some(def_defense + 8);
                npc.damage_override = Some(def_damage + 6);
            }
            174 => {
                // :61699-61729 — the Hell Slime (the two `Dust.NewDust`
                // bodies at :61719/:61724 are the DustRng seam).
                npc.given_name = crate::lang::text("SpecialNPCName.HellSlime"); // `:61701`
                npc.defense_override = Some(def_defense + 14);
                npc.damage_override = Some(def_damage + 20);
                if npc.max_hp == def_life_max {
                    npc.kb_resist_override = Some(npc.knock_back_resist() / 3.0);
                    npc.hp *= 2;
                    npc.max_hp *= 2;
                    let num22 = 1.2f32;
                    npc.scale *= num22;
                    npc.x += (wi / 2) as f32;
                    npc.y += hi as f32;
                    let nw = (wi as f32 * num22) as i32;
                    let nh = (hi as f32 * num22) as i32;
                    npc.size_override = Some((nw as f32, nh as f32));
                    npc.x -= (nw / 2) as f32;
                    npc.y -= nh as f32;
                    // A02-0118 / :61713-61714 updates width/height in place:
                    // the grounded (:62237) and air-steer (:62429)
                    // SolidCollision probes read the rescaled 31x22 box this
                    // same tick (the ore-slime arm at :61423-61424 does the
                    // same refresh).
                    (w, h) = npc.size();
                    wi = w as i32;
                    hi = h as i32;
                }
                // :61718-61728 — the two UNCONDITIONAL `Dust.NewDust` bodies
                // (every tick): type 6 (vx*0.2, vy*0.2, alpha 100, scale 1.7,
                // then `scale *= 0.6`, `velocity *= 2`, `velocity.Y -= 2`) and
                // type 31 (alpha 50; `scale = 0.1 + Next(5)*0.1`,
                // `fadeIn = 1.5 + Next(5)*0.1`, `velocity.Y -= 5`,
                // noGravity). Both are queued; the two `Next(5)` draws are
                // consumed here in source order and the pool allocator draws
                // replay on the same stream at the `fx.dust` drain (the
                // `velocity.Y -= 2/-5` and type-31 scale/fade post-writes are
                // `SlimeDustSpawn` field gaps — cross-file drain).
                let (cw, ch) = npc.size();
                let cwi = cw as i32;
                let chi = ch as i32;
                if let Some((pool, dust_ctx)) = dust.as_mut() {
                    // audit 4 c10301 — the two `Dust.NewDust` bodies run
                    // inline (`:61719`, `:61724`), with their post-writes and
                    // the two `Next(5)` draws in source order (the second
                    // allocator's draws land BEFORE the `Next(5)` pair).
                    let idx1 = pool.new_dust(
                        rng,
                        dust_ctx,
                        world,
                        glam::Vec2::new(npc.x + npc.net_offset.x, npc.y + npc.net_offset.y),
                        cwi,
                        chi,
                        6,
                        npc.vx * 0.2,
                        npc.vy * 0.2,
                        100,
                        tr_core::particles::Color::default(),
                        1.7,
                    );
                    if let Some(slot) = pool.slots_mut().get_mut(idx1) {
                        slot.scale *= 0.6;
                        slot.velocity *= 2.0;
                        slot.velocity.y -= 2.0;
                    }
                    let idx2 = pool.new_dust(
                        rng,
                        dust_ctx,
                        world,
                        glam::Vec2::new(npc.x, npc.y),
                        cwi,
                        chi,
                        31,
                        0.0,
                        0.0,
                        50,
                        tr_core::particles::Color::default(),
                        1.0,
                    );
                    let scale_roll = rng.next_max(5) as f32;
                    let fade_roll = rng.next_max(5) as f32;
                    if let Some(slot) = pool.slots_mut().get_mut(idx2) {
                        slot.scale = 0.1 + scale_roll * 0.1;
                        slot.fade_in = 1.5 + fade_roll * 0.1;
                        slot.velocity.y -= 5.0;
                        slot.no_gravity = true;
                    }
                } else {
                    fx.dust.push(SlimeDustSpawn {
                        x: npc.x + npc.net_offset.x,
                        y: npc.y + npc.net_offset.y,
                        width: cwi,
                        height: chi,
                        dust_type: 6,
                        speed_x: npc.vx * 0.2,
                        speed_y: npc.vy * 0.2,
                        alpha: 100,
                        color: [0; 4],
                        scale: 1.7 * 0.6,
                        velocity_scale: 2.0,
                        no_gravity: false,
                    });
                    let _scale_roll = rng.next_max(5);
                    let _fade_roll = rng.next_max(5);
                    fx.dust.push(SlimeDustSpawn {
                        x: npc.x,
                        y: npc.y,
                        width: cwi,
                        height: chi,
                        dust_type: 31,
                        speed_x: 0.0,
                        speed_y: 0.0,
                        alpha: 50,
                        color: [0; 4],
                        scale: 1.0,
                        velocity_scale: 1.0,
                        no_gravity: true,
                    });
                }
            }
            215 | 5484 | 5485 | 5534 | 5499..=5509 => {
                // :61730-61737 — the voice-change item's HP row
                // (`ItemID.Sets.IsAVoiceChangeItem`, `ItemID.cs:1088`:
                // 5507, 5502, 5485, 5484, 5506, 5503, 5534, 5499, 5500,
                // 5505, 5501, 5504, 5508, 5509, 215 — all < ItemID.Count).
                // A02-0058: 5534 (`GetRandomVoiceItem` case 13) sits in the
                // C# set between 5503 and 5499.
                if npc.max_hp == def_life_max {
                    if npc.hp == npc.max_hp {
                        npc.hp = def_life_max * 3;
                    }
                    npc.max_hp = def_life_max * 3;
                }
            }
            _ => {}
        }
    }

    // :61739-61743 — the type-1 direction-0 latch (`!flag2`: the ore slime
    // under the player keeps direction 0).
    if t == 1 && npc.facing == 0 && !flag2 {
        npc.facing = 1;
        npc.net_update = true;
    }
    // :61744-61750 — the ballooned-slime freeze: frame.Y = 0,
    // frameCounter = 0, rotation = 0, RETURN (zero draws).
    if npc.ai[0] == -999.0 {
        npc.frame = 0;
        npc.rotation = 0.0;
        fx.reset_frame_counter = true;
        return fx;
    }
    // :61751-61761 — the 244 RainbowSlime. `AI_001_SetRainbowSlimeColor()`
    // (`:62444-62451`) writes `color = (DiscoR, DiscoG, DiscoB, 100)` and
    // `alpha = 175` EVERY tick; the `AddLight(center, DiscoR/255, ...)` half
    // is the draw-side `npc_lights_b::slime_lights` feed (`:61751-61761`),
    // already ported, so it is NOT re-pushed here (the double-feed rule).
    // The colour half reads the `Main.DiscoR/G/B` snapshot `ctx.disco`
    // (`App::disco`, stamped onto `Npc::disco` at the sim slot head).
    if t == 244 {
        npc.color = [ctx.disco[0], ctx.disco[1], ctx.disco[2], 100];
        npc.alpha = 175;
    }

    // :61762-61770 — flag3, the "aggressive" gate.
    let mut flag3 = !world.day_time
        || npc.hp != npc.max_hp
        || (npc.y as f64) > world.world_surface * 16.0
        || world.slime_rain;
    if remix && t == 59 && npc.hp == npc.max_hp {
        flag3 = false;
    }
    // :61771-61781 — CorruptSlime: always aggressive; Next(30) EVERY tick
    // (the dust body is the DustRng skip; the gate draw is the arm's).
    if t == 81 {
        flag3 = true;
        if rng.next_max(30) == 0 {
            // `:61776-61779` — `Dust.NewDust(position, width, height, 14,
            // 0, 0, alpha, this.color)`, velocity *= 0.3 after the spawn.
            // C# wraps the spawn in `position += netOffset` / `-=` (`:61776`,
            // `:61779`), so the spawn carries the shifted position.
            if let Some((pool, dust_ctx)) = dust.as_mut() {
                // audit 4 c10301 — inline allocator at the source point.
                let idx = pool.new_dust(
                    rng,
                    dust_ctx,
                    world,
                    glam::Vec2::new(npc.x + npc.net_offset.x, npc.y + npc.net_offset.y),
                    wi,
                    hi,
                    14,
                    0.0,
                    0.0,
                    npc.alpha as i32,
                    tr_core::particles::Color {
                        r: npc.color[0],
                        g: npc.color[1],
                        b: npc.color[2],
                        a: npc.color[3],
                    },
                    1.0,
                );
                if let Some(slot) = pool.slots_mut().get_mut(idx) {
                    slot.velocity *= 0.3;
                }
            } else {
                fx.dust.push(SlimeDustSpawn {
                    x: npc.x + npc.net_offset.x,
                    y: npc.y + npc.net_offset.y,
                    width: wi,
                    height: hi,
                    dust_type: 14,
                    speed_x: 0.0,
                    speed_y: 0.0,
                    alpha: npc.alpha as i32,
                    color: npc.color,
                    scale: 1.0,
                    velocity_scale: 0.3,
                    no_gravity: false,
                });
            }
        }
    }
    // :61782-61785 — the Grasshopper/GoldGrasshopper proximity aggro
    // (both kinds reach this row through their wrappers). Vector2.Distance <= 200.
    if (t == 377 || t == 446) && npc.target != 255 {
        if let Some(p) = target_of(npc, ctx.players) {
            if !p.dead {
                let (cx, cy) = npc.center();
                let pcx = p.x + p.width as f32 * 0.5;
                let pcy = p.y + p.height as f32 * 0.5;
                if sqrt_f32(pcx - cx, pcy - cy) <= 200.0 && !ctx.wet {
                    flag3 = true;
                }
            }
        }
    }
    // :61786-61797 — Crimslime / HoppinJack / GoldenSlime always aggro.
    if t == 183 || t == 304 || t == 667 {
        flag3 = true;
    }
    // :61798-61802 — the RainbowSlime double-step (unported kind).
    if t == 244 {
        flag3 = true;
        npc.ai[0] += 2.0;
    }
    // :61803-61810 — IceSlime: Next(10) EVERY tick (dust body skipped).
    if t == 147 {
        if rng.next_max(10) == 0 {
            // `:61805-61808` — `Dust.NewDust(position, width, height, 76)`,
            // noGravity, velocity *= 0.1. `position += netOffset` (`:61805`).
            if let Some((pool, dust_ctx)) = dust.as_mut() {
                // audit 4 c10301 — inline allocator at the source point.
                let idx = pool.new_dust(
                    rng,
                    dust_ctx,
                    world,
                    glam::Vec2::new(npc.x + npc.net_offset.x, npc.y + npc.net_offset.y),
                    wi,
                    hi,
                    76,
                    0.0,
                    0.0,
                    0,
                    tr_core::particles::Color::default(),
                    1.0,
                );
                if let Some(slot) = pool.slots_mut().get_mut(idx) {
                    slot.no_gravity = true;
                    slot.velocity *= 0.1;
                }
            } else {
                fx.dust.push(SlimeDustSpawn {
                    x: npc.x + npc.net_offset.x,
                    y: npc.y + npc.net_offset.y,
                    width: wi,
                    height: hi,
                    dust_type: 76,
                    speed_x: 0.0,
                    speed_y: 0.0,
                    alpha: 0,
                    color: [0; 4],
                    scale: 1.0,
                    velocity_scale: 0.1,
                    no_gravity: true,
                });
            }
        }
    }
    // :61811-61829 — GoldenSlime light (npc_lights seam) + the
    // speed-short-circuited dust gate: `Length() > 1 || Next(4) != 0` —
    // speed > 1 draws NOTHING.
    if t == 667 && (sqrt_f32(npc.vx, npc.vy) > 1.0 || rng.next_max(4) != 0) {
        // :61815-61828 — audit 4 c10320: every triggering tick spawns dust
        // 246 at `position + (-8, -8)` with a `(width+16) × (height+16)` box
        // (`vector2` is built BEFORE `position += netOffset`, so the offset
        // does not shift it). Inline on the live pool; queued for scratch.
        let px = npc.x - 8.0;
        let py = npc.y - 8.0;
        let dw = wi + 16;
        let dh = hi + 16;
        if let Some((pool, dust_ctx)) = dust.as_mut() {
            let idx = pool.new_dust(
                rng,
                dust_ctx,
                world,
                glam::Vec2::new(px, py),
                dw,
                dh,
                246,
                0.0,
                0.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
            if let Some(slot) = pool.slots_mut().get_mut(idx) {
                slot.no_gravity = true;
                slot.no_light_emittance = true;
                slot.velocity *= 0.2;
                slot.scale = 1.5;
            }
        } else {
            fx.dust.push(SlimeDustSpawn {
                x: px,
                y: py,
                width: dw,
                height: dh,
                dust_type: 246,
                speed_x: 0.0,
                speed_y: 0.0,
                alpha: 0,
                color: [0; 4],
                scale: 1.5,
                velocity_scale: 0.2,
                no_gravity: true,
            });
        }
    }
    // :61830-61852 — the 676 ShimmerSlime light/dust (W4-f47 keep-one 144:
    // the kind landed, the censused skip retired). The LIGHT half is the
    // RNG-free draw-side feed (`npc_lights.rs`, torch 23 = the shimmer
    // torch's mouseTextColor pulse). The dust gate keeps the EXACT C#
    // short-circuit: `(speed > 1 && Next(3) == 0) || Next(5) == 0` —
    // speed > 1 draws Next(3) first; only on its failure (or speed <= 1,
    // which draws NOTHING for the first term) does Next(5) run.
    if t == 676 {
        let gate = (sqrt_f32(npc.vx, npc.vy) > 1.0 && rng.next_max(3) == 0)
            || rng.next_max(5) == 0;
        if gate {
            // :61835-61848 — C# order: `NextVector2FromRectangle(Hitbox)` = 2
            // NextFloat (Utils.cs:1283-1284, the INTEGER-truncated top-left),
            // then `Dust.NewDustPerfect(pos, 306)` = `NewDust` (its own
            // allocator draws), then the hue NextFloat (`:61839`) and the
            // scale NextFloat (`:61848`). The live pool allocates in step; the
            // pool-less scratch path consumes the assumed-empty-pool six.
            let px = npc.x as i32 as f32 + rng.next_float() * wi as f32;
            let py = npc.y as i32 as f32 + rng.next_float() * hi as f32;
            if let Some((pool, dust_ctx)) = dust.as_mut() {
                // `Dust.NewDustPerfect` (`Dust.cs:54-63`): the allocator's
                // draws land HERE, before the hue and scale floats.
                let idx = pool.new_dust_perfect(
                    rng,
                    dust_ctx,
                    world,
                    glam::Vec2::new(px, py),
                    306,
                    None,
                    0,
                    tr_core::particles::Color::default(),
                    1.0,
                );
                let hue_jitter = rng.next_float();
                let scale = rng.next_float() * 0.3 + 0.5;
                let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
                let mut vx = (px - cx) * 0.1;
                let mut vy = (py - cy) * 0.1;
                vx *= 0.25;
                if vy > 0.0 {
                    vy *= -1.0;
                }
                // `:61836-61850` — the post-spawn writes, sentinel included.
                let slot = pool.slot_mut(idx);
                slot.no_gravity = true;
                slot.no_light_emittance = true;
                slot.alpha = 127;
                let hue = ((tve / 300.0 + hue_jitter * 0.1) % 1.0) as f64;
                let rgb = crate::ui::color::hsl_to_rgb(hue, 1.0, 0.65, 255);
                slot.color = tr_core::particles::Color {
                    r: rgb[0],
                    g: rgb[1],
                    b: rgb[2],
                    a: 0,
                };
                slot.velocity = glam::Vec2::new(vx, vy);
                slot.scale = scale;
                slot.fade_in = 0.9;
                slot.position += npc.net_offset;
            } else {
                // Pool-less (scratch) census: `NewDustPerfect`'s `NewDust`
                // default-block draws under the assumed-empty pool
                // (`Dust.cs:177-197`; 0x0 box → clamped 5x5): Next(1), Next(1),
                // Next(-20,21), Next(-20,21), Next(3), Next(-20,21).
                let _ = rng.next_max(1);
                let _ = rng.next_max(1);
                let _ = rng.next_range(-20, 21);
                let _ = rng.next_range(-20, 21);
                let _ = rng.next_max(3);
                let _ = rng.next_range(-20, 21);
                let hue_jitter = rng.next_float();
                let scale = rng.next_float() * 0.3 + 0.5;
                let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
                let mut vx = (px - cx) * 0.1;
                let mut vy = (py - cy) * 0.1;
                vx *= 0.25;
                if vy > 0.0 {
                    vy *= -1.0;
                }
                npc.wants_shimmer_slime_dust.push(ShimmerSlimeDust {
                    x: px,
                    y: py,
                    vx,
                    vy,
                    hue_jitter,
                    scale,
                });
            }
        }
    }

    // :61853-61916 — the WHOLE SpikedIceSlime block.
    if t == 184 {
        // `:61855-61862` — Next(8) EVERY tick; on a hit the dust body runs
        // at `position - velocity`, type 76, noGravity, velocity *= 0.15;
        // C# wraps it in `position += netOffset` / `-=` (`:61857`, `:61861`).
        // Audit 4 c7952 — C# calls `Dust.NewDust` HERE, before the shot
        // gates/rolls (`:61881-61913`); with a live pool the allocator's
        // draws run inline on the same stream (the 676 precedent), and the
        // pool-less scratch path keeps the request queued.
        if rng.next_max(8) == 0 {
            if let Some((pool, dust_ctx)) = dust.as_mut() {
                let idx = pool.new_dust(
                    rng,
                    dust_ctx,
                    world,
                    glam::Vec2::new(
                        npc.x - npc.vx + npc.net_offset.x,
                        npc.y - npc.vy + npc.net_offset.y,
                    ),
                    wi,
                    hi,
                    76,
                    0.0,
                    0.0,
                    0,
                    tr_core::particles::Color::default(),
                    1.0,
                );
                let slot = pool.slot_mut(idx);
                slot.no_gravity = true;
                slot.velocity *= 0.15;
            } else {
                fx.dust.push(SlimeDustSpawn {
                    x: npc.x - npc.vx + npc.net_offset.x,
                    y: npc.y - npc.vy + npc.net_offset.y,
                    width: wi,
                    height: hi,
                    dust_type: 76,
                    speed_x: 0.0,
                    speed_y: 0.0,
                    alpha: 0,
                    color: [0; 4],
                    scale: 1.0,
                    velocity_scale: 0.15,
                    no_gravity: true,
                });
            }
        }
        flag3 = true;
        // :61864-61867 — the shot cooldown.
        if npc.local_ai[0] > 0.0 {
            npc.local_ai[0] -= 1.0;
        }
        // :61868-61915 — the lob gate: !wet && the target alive/aggro.
        if let Some(p) = target_of(npc, ctx.players) {
        if !ctx.wet && p.active && !p.dead && !p.npc_type_no_aggro {
            // :61870-61873 — the aim: own centre (FLOAT half), the
            // player's centre X but TOP Y, f64 sqrt.
            let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
            let mut num30 = p.x + p.width as f32 * 0.5 - cx;
            let mut num31 = p.y - cy;
            let num32 = sqrt_f32(num30, num31);
            let can_hit = crate::projectile::can_hit(
                world,
                npc.x,
                npc.y,
                w,
                h,
                p.x,
                p.y,
                p.width as f32,
                p.height as f32,
            );
            if ctx.expert_mode && num32 < 120.0 && can_hit && npc.vy == 0.0 {
                // :61874-61894 — the expert five-spike fan.
                npc.ai[0] = -40.0;
                if npc.vy == 0.0 {
                    npc.vx *= 0.9;
                }
                if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                    for k in 0..5 {
                        let mut sx = (k - 2) as f32;
                        let mut sy = -4.0f32;
                        sx *= 1.0 + rng.next_range(-50, 51) as f32 * 0.005;
                        sy *= 1.0 + rng.next_range(-50, 51) as f32 * 0.005;
                        let (nx, ny) = normalize_xna(sx, sy);
                        let speed = 4.0 + rng.next_range(-50, 51) as f32 * 0.01;
                        fx.shots.push(SlimeShot {
                            x: cx,
                            y: cy,
                            vx: nx * speed,
                            vy: ny * speed,
                            kind: 174,
                            damage: 9,
                            knockback: 0.0,
                        });
                        npc.local_ai[0] = 30.0;
                    }
                }
            } else if num32 < 200.0 && can_hit && npc.vy == 0.0 {
                // :61896-61913 — the classic lob: ONE Next(0, 200)
                // Y-jitter draw, 4.5-speed normalise.
                npc.ai[0] = -40.0;
                if npc.vy == 0.0 {
                    npc.vx *= 0.9;
                }
                if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                    num31 = p.y - cy - rng.next_range(0, 200) as f32;
                    let scale = 4.5 / sqrt_f32(num30, num31);
                    num30 *= scale;
                    num31 *= scale;
                    npc.local_ai[0] = 50.0;
                    fx.shots.push(SlimeShot {
                        x: cx,
                        y: cy,
                        vx: num30,
                        vy: num31,
                        kind: 174,
                        damage: 9,
                        knockback: 0.0,
                    });
                }
            }
        }
        }
    }
    // :61916-62156 — the four spike shooters (535 SpikedSlime, 658/659 the
    // Queen Slime minions, 204 SpikedJungleSlime). Each is its own block in
    // the C# (not one arm): flag3 = true, the `localAI[0]` cooldown, the
    // `!wet && active && !dead && !npcTypeNoAggro[type]` gate, an expert fan
    // and a classic lob.
    if t == 535 {
        // :61916-61970.
        flag3 = true;
        if npc.local_ai[0] > 0.0 {
            npc.local_ai[0] -= 1.0;
        }
        if let Some(p) = target_of(npc, ctx.players) {
            if !ctx.wet && p.active && !p.dead && !p.npc_type_no_aggro {
                let (cx, cy) = npc.center();
                let mut num37 = p.x + p.width as f32 * 0.5 - cx;
                let mut num38 = p.y - cy;
                let num39 = sqrt_f32(num37, num38);
                let hit = slime_can_hit(world, npc.x, npc.y, w, h, p);
                if ctx.expert_mode && num39 < 120.0 && hit && npc.vy == 0.0 {
                    // :61931-61949 — the five-spike fan (605, damage 9).
                    npc.ai[0] = -40.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        for k in 0..5 {
                            let mut sx = (k - 2) as f32;
                            let mut sy = -4.0f32;
                            sx *= 1.0 + rng.next_range(-50, 51) as f32 * 0.005;
                            sy *= 1.0 + rng.next_range(-50, 51) as f32 * 0.005;
                            let (nx, ny) = normalize_xna(sx, sy);
                            let speed = 4.0 + rng.next_range(-50, 51) as f32 * 0.01;
                            fx.shots.push(SlimeShot {
                                x: cx,
                                y: cy,
                                vx: nx * speed,
                                vy: ny * speed,
                                kind: 605,
                                damage: 9,
                                knockback: 0.0,
                            });
                            npc.local_ai[0] = 30.0;
                        }
                    }
                } else if num39 < 200.0 && hit && npc.vy == 0.0 {
                    // :61951-61968 — the classic lob (one Next(0, 200)).
                    npc.ai[0] = -40.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        num38 = p.y - cy - rng.next_range(0, 200) as f32;
                        let scale = 4.5 / sqrt_f32(num37, num38);
                        num37 *= scale;
                        num38 *= scale;
                        npc.local_ai[0] = 50.0;
                        fx.shots.push(SlimeShot {
                            x: cx,
                            y: cy,
                            vx: num37,
                            vy: num38,
                            kind: 605,
                            damage: 9,
                            knockback: 0.0,
                        });
                    }
                }
            }
        }
    }
    if t == 658 {
        // :61971-62050 — the blue Queen Slime minion.
        flag3 = true;
        if npc.local_ai[0] > 0.0 {
            npc.local_ai[0] -= 1.0;
        }
        if let Some(p) = target_of(npc, ctx.players) {
            if !ctx.wet && p.active && !p.dead && !p.npc_type_no_aggro {
                let (cx, cy) = npc.center();
                let num40 = p.x + p.width as f32 * 0.5 - cx;
                let num41 = p.y + p.height as f32 * 0.5 - cy;
                let num42 = sqrt_f32(num40, num41);
                // `NPC.CountNPCS(658)` (`:61985`): the active type-658 count,
                // the caller included (`NPC.cs:91096-91107`), stamped on the
                // world by the sim pre-pass / 658 slot-turn refresh (the
                // `any_life_crystal_slimes` snapshot pattern). At 5+ live
                // minions the expert fan gate fails and the `:62020` classic
                // lob runs instead.
                let num43 = ctx.count_npcs_658;
                let hit = slime_can_hit(world, npc.x, npc.y, w, h, p);
                if ctx.expert_mode
                    && num43 < 5
                    && num40.abs() < 500.0
                    && num41.abs() < 550.0
                    && hit
                    && npc.vy == 0.0
                {
                    // :61988-62018 — the three-spike fan (920, MultiLerp dmg).
                    npc.ai[0] = -40.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        for m in 0..3 {
                            let mut sx = (m - 1) as f32;
                            let mut sy = -4.0f32;
                            sx *= 1.0 + rng.next_range(-50, 51) as f32 * 0.005;
                            sy *= 1.0 + rng.next_range(-50, 51) as f32 * 0.005;
                            let (nx, ny) = normalize_xna(sx, sy);
                            let speed = 6.0 + rng.next_range(-50, 51) as f32 * 0.01;
                            let mut vx = nx * speed;
                            let mut vy = ny * speed;
                            if num42 > 350.0 {
                                vx *= 2.0;
                                vy *= 2.0;
                            } else if num42 > 250.0 {
                                vx *= 1.5;
                                vy *= 1.5;
                            }
                            fx.shots.push(SlimeShot {
                                x: cx,
                                y: cy,
                                vx,
                                vy,
                                kind: 920,
                                damage: attack_damage_multi_lerp(ctx.expert_mode, master_mode),
                                knockback: 0.0,
                            });
                            npc.local_ai[0] = 25.0;
                            if num43 > 4 {
                                break;
                            }
                        }
                    }
                } else if num40.abs() < 500.0 && num41.abs() < 550.0 && hit && npc.vy == 0.0 {
                    // :62020-62048 — the classic lob.
                    let num44 = num42;
                    npc.ai[0] = -40.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        let n41 = p.y - cy - rng.next_range(0, 200) as f32;
                        let mut scale = 4.5 / sqrt_f32(num40, n41);
                        scale *= 2.0;
                        if num44 > 350.0 {
                            scale *= 2.0;
                        } else if num44 > 250.0 {
                            scale *= 1.5;
                        }
                        npc.local_ai[0] = 50.0;
                        fx.shots.push(SlimeShot {
                            x: cx,
                            y: cy,
                            vx: num40 * scale,
                            vy: n41 * scale,
                            kind: 920,
                            damage: attack_damage_multi_lerp(ctx.expert_mode, master_mode),
                            knockback: 0.0,
                        });
                    }
                }
            }
        }
    }
    if t == 659 {
        // :62051-62099 — the pink Queen Slime minion (921).
        flag3 = true;
        if npc.local_ai[0] > 0.0 {
            npc.local_ai[0] -= 1.0;
        }
        if let Some(p) = target_of(npc, ctx.players) {
            if !ctx.wet && p.active && !p.dead && !p.npc_type_no_aggro {
                let (cx, cy) = npc.center();
                let num45 = p.x + p.width as f32 * 0.5 - cx;
                let num46 = p.y + p.height as f32 * 0.5 - cy;
                let num47 = sqrt_f32(num45, num46);
                let num48 = num47;
                let hit = slime_can_hit(world, npc.x, npc.y, w, h, p);
                if num45.abs() < 500.0
                    && num46.abs() < 550.0
                    && hit
                    && npc.vy == 0.0
                {
                    npc.ai[0] = -40.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        let n46 = p.y - cy - rng.next_range(0, 200) as f32;
                        let mut scale = 4.5 / sqrt_f32(num45, n46);
                        scale *= 2.0;
                        if num48 > 350.0 {
                            scale *= 1.75;
                        } else if num48 > 250.0 {
                            scale *= 1.25;
                        }
                        npc.local_ai[0] = if ctx.expert_mode { 30.0 } else { 40.0 };
                        fx.shots.push(SlimeShot {
                            x: cx,
                            y: cy,
                            vx: num45 * scale,
                            vy: n46 * scale,
                            kind: 921,
                            damage: attack_damage_multi_lerp(ctx.expert_mode, master_mode),
                            knockback: 0.0,
                        });
                    }
                }
            }
        }
    }
    if t == 204 {
        // :62100-62156 — the SpikedJungleSlime (176; the two blocks are
        // independent `if`s in the C#, not an else-chain).
        flag3 = true;
        if npc.local_ai[0] > 0.0 {
            npc.local_ai[0] -= 1.0;
        }
        if let Some(p) = target_of(npc, ctx.players) {
            if !ctx.wet && p.active && !p.dead && !p.npc_type_no_aggro {
                let (cx, cy) = npc.center();
                let mut num49 = p.x + p.width as f32 * 0.5 - cx;
                let mut num50 = p.y - cy;
                let num51 = sqrt_f32(num49, num50);
                // The C# probes a box lifted 20 px and 20 px taller
                // (`:62113`/`:62135`).
                let hit = crate::projectile::can_hit(
                    world,
                    npc.x,
                    npc.y - 20.0,
                    w,
                    h + 20.0,
                    p.x,
                    p.y,
                    p.width as f32,
                    p.height as f32,
                );
                if ctx.expert_mode && num51 < 200.0 && hit && npc.vy == 0.0 {
                    npc.ai[0] = -40.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        for k in 0..5 {
                            let mut sx = (k - 2) as f32;
                            let mut sy = -2.0f32;
                            sx *= 1.0 + rng.next_range(-50, 51) as f32 * 0.02;
                            sy *= 1.0 + rng.next_range(-50, 51) as f32 * 0.02;
                            let (nx, ny) = normalize_xna(sx, sy);
                            let speed = 3.0 + rng.next_range(-50, 51) as f32 * 0.01;
                            fx.shots.push(SlimeShot {
                                x: cx,
                                y: cy,
                                vx: nx * speed,
                                vy: ny * speed,
                                kind: 176,
                                damage: 13,
                                knockback: 0.0,
                            });
                            npc.local_ai[0] = 80.0;
                        }
                    }
                }
                if num51 < 400.0 && hit && npc.vy == 0.0 {
                    npc.ai[0] = -80.0;
                    if npc.vy == 0.0 {
                        npc.vx *= 0.9;
                    }
                    if ctx.net_mode != 1 && npc.local_ai[0] == 0.0 {
                        num50 = p.y - cy - rng.next_range(-30, 20) as f32;
                        num50 -= num51 * 0.05;
                        num49 = p.x - cx - rng.next_range(-20, 20) as f32;
                        let scale = 7.0 / sqrt_f32(num49, num50);
                        num49 *= scale;
                        num50 *= scale;
                        npc.local_ai[0] = 65.0;
                        fx.shots.push(SlimeShot {
                            x: cx,
                            y: cy,
                            vx: num49,
                            vy: num50,
                            kind: 176,
                            damage: 13,
                            knockback: 0.0,
                        });
                    }
                }
            }
        }
    }
    // :62157-62167 — the 377/446 friendly latch: below 90 it counts up,
    // at 90 the critter stops being friendly. 446 (GoldGrasshopper) applies
    // it in its own wrapper (`npc.rs::update_gold_grasshopper`, which calls
    // this arm first); the 377 wrapper stops at [`ai_001_slimes`], so the
    // latch lands here for it (C# runs it inside `AI_001_Slimes`).
    if t == 377 {
        if npc.local_ai[2] < 90.0 {
            npc.local_ai[2] += 1.0;
        } else {
            npc.friendly = false;
        }
    }
    // :62168-62175 — the 59 light + torch dust (a04-s044-1): the AddLight
    // and the every-tick `Dust.NewDust(pos, w, h, 6, vx*0.2, vy*0.2, 100,
    // default, 1.7)` body, noGravity.
    if t == 59 {
        // `NPC.cs:62171-62172` reads the CURRENT `width`/`height` (the
        // `ai[1] == 174` Hell Slime rescale at `:61713-61714` rewrote them),
        // and `width / 2` / `height / 2` are INTEGER divisions.
        let (cw, ch) = npc.size();
        let cwi = cw as i32;
        let chi = ch as i32;
        // `NPC.cs:62170` — `position += netOffset` before the AddLight.
        let (lx, ly) = (
            ((npc.x + npc.net_offset.x + (cwi / 2) as f32) / 16.0) as i32,
            ((npc.y + npc.net_offset.y + (chi / 2) as f32) / 16.0) as i32,
        );
        npc.wants_ai_light.push((lx, ly, [1.0, 0.3, 0.1]));
        if let Some((pool, dust_ctx)) = dust.as_mut() {
            // audit 4 c10301 — inline `Dust.NewDust(6)` at the source point
            // (`:62172`, with `position += netOffset` at `:62170`).
            let idx = pool.new_dust(
                rng,
                dust_ctx,
                world,
                glam::Vec2::new(npc.x + npc.net_offset.x, npc.y + npc.net_offset.y),
                cwi,
                chi,
                6,
                npc.vx * 0.2,
                npc.vy * 0.2,
                100,
                tr_core::particles::Color::default(),
                1.7,
            );
            if let Some(slot) = pool.slots_mut().get_mut(idx) {
                slot.no_gravity = true;
            }
        } else {
            fx.dust.push(SlimeDustSpawn {
                x: npc.x + npc.net_offset.x,
                y: npc.y + npc.net_offset.y,
                width: cwi,
                height: chi,
                dust_type: 6,
                speed_x: npc.vx * 0.2,
                speed_y: npc.vy * 0.2,
                alpha: 100,
                color: [0; 4],
                scale: 1.7,
                velocity_scale: 1.0,
                no_gravity: true,
            });
        }
    }

    // :62176-62179 — the ai[2] countdown (the stuck-flip's 200-tick gate).
    if npc.ai[2] > 1.0 {
        npc.ai[2] -= 1.0;
    }
    // :62180-62227 — the wet tail.
    if ctx.wet {
        if npc.collide_y {
            npc.vy = -2.0;
        }
        // :62186-62190 — the wet stuck-flip: ai[3] == position.X while
        // rising → flip + ai[2] = 200 (TICKS, not the stand-in's seconds).
        if npc.vy < 0.0 && npc.ai[3] == npc.x {
            npc.facing *= -1;
            npc.ai[2] = 200.0;
        }
        if npc.vy > 0.0 {
            npc.ai[3] = npc.x;
        }
        if t == 59 && !remix {
            // :62195-62210 — the LavaSlime buoyancy: the directionY lift
            // and the -10 cap.
            if npc.vy > 2.0 {
                npc.vy *= 0.9;
            } else if npc.direction_y < 0 {
                npc.vy -= 0.8;
            }
            npc.vy -= 0.5;
            if npc.vy < -10.0 {
                npc.vy = -10.0;
            }
        } else {
            // :62211-62222 — the generic buoyancy.
            if npc.vy > 2.0 {
                npc.vy *= 0.9;
            }
            npc.vy -= 0.5;
            if npc.vy < -4.0 {
                npc.vy = -4.0;
            }
        }
        // :62223-62226 — the re-aim at the countdown's last tick
        // (the C#'s non-short-circuit `&` on two pure reads).
        if npc.ai[2] == 1.0 && flag3 {
            aim(npc, world, ctx);
        }
    }
    // :62228-62234 — aiAction reset + the init latch.
    npc.ai_action = 0;
    if npc.ai[2] == 0.0 {
        npc.ai[0] = -100.0;
        npc.ai[2] = 1.0;
        aim(npc, world, ctx);
    }
    // :62235-62422 — the grounded machine.
    if npc.vy == 0.0 {
        // :62236-62240 — the landing unstick nudge.
        if npc.collide_y && npc.old_vy != 0.0 && solid_collision(world, npc.x, npc.y, wi, hi) {
            npc.x -= npc.vx + npc.facing as f32;
        }
        // :62241-62246 — the grounded stuck-flip + the anchor clear.
        if npc.ai[3] == npc.x {
            npc.facing *= -1;
            npc.ai[2] = 200.0;
        }
        npc.ai[3] = 0.0;
        if npc.ai[1] == 3609.0 {
            // :62247-62258 — the ConveyorSlime row (content-gated; the
            // branch is kept verbatim for the A1-5 wave).
            if npc.facing < 0 {
                npc.vx -= 0.1;
            } else {
                npc.vx += 0.1;
            }
            npc.vx = npc.vx.clamp(-2.5, 2.5);
        } else {
            // :62259-62265 — the landing brake: ×0.8 with the f64 ±0.1
            // deadband (the stand-in's ×0.6 is invented).
            npc.vx *= 0.8;
            if (npc.vx as f64) > -0.1 && (npc.vx as f64) < 0.1 {
                npc.vx = 0.0;
            }
        }
        // :62267-62271 — the cadence tick (flag3 doubles it).
        if flag3 {
            npc.ai[0] += 1.0;
        }
        npc.ai[0] += 1.0;
        // :62272-62319 — the per-type cadence bonuses.
        if t == 59 && !remix {
            npc.ai[0] += 2.0;
        }
        if t == 71 {
            npc.ai[0] += 3.0;
        }
        if t == 667 {
            npc.ai[0] += 3.0;
        }
        if t == 138 {
            npc.ai[0] += 2.0;
        }
        if t == 183 {
            npc.ai[0] += 1.0;
        }
        if t == 658 {
            npc.ai[0] += 5.0;
        }
        if t == 659 {
            npc.ai[0] += 3.0;
        }
        if t == 304 {
            // :62300 — INTEGER life/lifeMax division (0 damaged, 1 full)
            // — the int-vs-float class, port verbatim.
            let num49 = ((1 - npc.hp / npc.max_hp) * 10) as f32;
            npc.ai[0] += num49;
        }
        if t == 377 || t == 446 {
            npc.ai[0] += 3.0;
        }
        if t == 81 {
            // :62309-62319 — the C#'s `scale >= 0f` is true for every
            // live scale; port verbatim.
            if npc.scale >= 0.0 {
                npc.ai[0] += 4.0;
            } else {
                npc.ai[0] += 1.0;
            }
        }
        // :62320-62341 — the tier windows.
        let mut num50 = -1000.0f32;
        if t == 659 {
            num50 = -500.0;
        }
        if t == 667 {
            num50 = -400.0;
        }
        let mut num51 = 0;
        if npc.ai[0] >= 0.0 {
            num51 = 1;
        }
        if npc.ai[0] >= num50 && npc.ai[0] <= num50 * 0.5 {
            num51 = 2;
        }
        if npc.ai[0] >= num50 * 2.0 && npc.ai[0] <= num50 * 1.5 {
            num51 = 3;
        }
        if num51 > 0 {
            // :62342-62417 — the hop.
            npc.net_update = true;
            if flag3 && npc.ai[2] == 1.0 {
                aim(npc, world, ctx);
            }
            if num51 == 3 {
                npc.vy = -8.0;
                if t == 59 && !remix {
                    npc.vy -= 2.0;
                }
                npc.vx += 3.0 * npc.facing as f32;
                if t == 59 && !remix {
                    npc.vx += 0.5 * npc.facing as f32;
                }
                npc.ai[0] = -200.0;
                npc.ai[3] = npc.x;
            } else {
                npc.vy = -6.0;
                npc.vx += 2.0 * npc.facing as f32;
                if t == 59 && !remix {
                    npc.vx += 2.0 * npc.facing as f32;
                }
                npc.ai[0] = -120.0;
                if num51 == 1 {
                    npc.ai[0] += num50;
                } else {
                    npc.ai[0] += num50 * 2.0;
                }
            }
            if t == 659 {
                npc.vy *= 1.6;
                npc.vx *= 1.2;
            }
            if t == 685 {
                // :62387-62395 — the BoundTownSlime hop: half height,
                // fifth speed, ONE Next(2) direction-flip draw per hop.
                npc.vy *= 0.5;
                npc.vx *= 0.2;
                if rng.next_max(2) == 0 {
                    npc.facing *= -1;
                }
            }
            if t == 141 {
                npc.vy *= 1.3;
                npc.vx *= 1.2;
            }
            if t == 377 || t == 446 {
                // :62401-62416 — the Grasshopper/GoldGrasshopper rows + the ceiling check.
                npc.vy *= 0.9;
                npc.vx *= 0.6;
                if flag3 {
                    npc.facing = -npc.facing;
                    npc.vx *= -1.0;
                }
                let (cx, cy) = npc.center();
                if solid_tile(world, (cx / 16.0) as i32, (cy / 16.0) as i32 - 1)
                    && 0.0 - npc.vy + h > 16.0
                {
                    npc.vy = -(16.0 - h);
                }
            }
        } else if npc.ai[0] >= -30.0 {
            // :62418-62421 — the wind-up frame flag (FindFrame reads it).
            npc.ai_action = 1;
        }
    } else if npc.target < 255
        && ((npc.facing == 1 && npc.vx < 3.0) || (npc.facing == -1 && npc.vx > -3.0))
    {
        // :62423-62441 — the air steer.
        if npc.collide_x && npc.vx.abs() == 0.2 {
            // :62425-62428 — the 1.4-px wall nudge.
            npc.x -= 1.4 * npc.facing as f32;
        }
        if npc.collide_y && npc.old_vy != 0.0 && solid_collision(world, npc.x, npc.y, wi, hi) {
            npc.x -= npc.vx + npc.facing as f32;
        }
        // :62433-62440 — accelerate toward the facing under the 3 cap,
        // else damp ×0.93 (the f64 ±0.01 comparisons are the C#'s).
        if (npc.facing == -1 && (npc.vx as f64) < 0.01)
            || (npc.facing == 1 && (npc.vx as f64) > -0.01)
        {
            npc.vx += 0.2 * npc.facing as f32;
        } else {
            npc.vx *= 0.93;
        }
    }
    fx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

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
        World::new("t".into(), 200, 120)
    }

    /// A blue slime (24×18, `NPC.cs:8612-8615`) at the surface in daylight
    /// at full hp — `flag3 == false` (`:61762-61770`). `ai[1]` is the C# "checked,
    /// empty" latch (`-1`, `:61053`) so the item-content init never runs in
    /// the movement witnesses (it would add spawn-time draws); use
    /// [`fresh_slime`] for the init tests.
    fn slime(kind: NpcKind) -> Npc {
        let mut n = Npc::new(kind, 160.0, 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[1] = -1.0; // post-init: checked, empty
        n.ai[2] = 1.0; // post-init
        n.target = 255; // no air-steer unless a test sets it
        n
    }

    /// A spawn-fresh slime: `ai[1] == 0` so the item-content init fires.
    fn fresh_slime(kind: NpcKind) -> Npc {
        let mut n = Npc::new(kind, 160.0, 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[2] = 1.0;
        n.target = 255;
        n
    }

    fn ctx_classic<'a>(players: &'a [TargetCandidate]) -> SlimeCtx<'a> {
        SlimeCtx {
            players,
            expert_mode: false,
            net_mode: 0,
            ticker: 7,
            wet: false,
            honey_wet: false,
            shimmer_wet: false,
            no_hellstone: false,
            no_fossils: false,
            no_life_crystals: false,
            any_life_crystal_slimes: false,
            count_npcs_658: 0,
            disco: [255, 0, 0],
        }
    }

    fn day_world() -> World {
        let mut w = air();
        w.day_time = true;
        w.world_surface = 60.0; // the slime at y=16 (tile 1) is above it
        w.slime_rain = false;
        w
    }

    /// `NPC.cs:62235-62422` — the cadence is the ai[0] tick counter and
    /// draws ZERO RNG: a daylight full-hp surface slime ticks +1 per
    /// grounded tick and hops at 0 with vy=-6, vx += 2·direction,
    /// ai[0] = -120 + (-1000) = -1120. No sine, no distance gate.
    #[test]
    fn s1_d_3_slime_the_cadence_is_zero_rng_and_hops_at_tier_one() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)]; // far away — NO distance gate
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -1.0;
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(fx, SlimeEffects::default());
        assert_eq!(n.vy, -6.0, "tier-1 hop (:62366)");
        assert_eq!(n.vx, 2.0, "vx += 2·direction (:62367)");
        assert_eq!(n.ai[0], -1120.0, "ai[0] = -120 + num50 (:62372-62375)");
        assert!(n.net_update, "(:62344)");
        assert_eq!(rng, mirror, "the cadence draws NOTHING");
    }

    /// `NPC.cs:62267-62271` — flag3 (night) doubles the tick; the tier-2
    /// window [-1000, -500] resets ai[0] = -120 + 2·num50 = -2120; the
    /// tier-3 window [-2000, -1500] hops vy=-8, vx += 3·dir, ai[0] = -200
    /// and stamps ai[3] = position.X (`:62349-62362`).
    #[test]
    fn s1_d_3_slime_the_tier_windows_and_resets_match() {
        let mut w = day_world();
        w.day_time = false; // flag3
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        // tier 2: -1002 + 2 (flag3 double) = -1000 → the window's edge.
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -1002.0;
        let mut rng = UnifiedRandom::new(42);
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vy, -6.0);
        assert_eq!(n.ai[0], -2120.0, "tier 2: -120 + 2·num50 (:62379)");
        // tier 3: -2002 + 2 = -2000 → the window's edge.
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -2002.0;
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vy, -8.0, "(:62351)");
        assert_eq!(n.vx, 3.0, "(:62356)");
        assert_eq!(n.ai[0], -200.0, "(:62361)");
        assert_eq!(n.ai[3], n.x, "(:62362)");
        // tier 1 via ai[0] >= 0: -2 + 2 = 0.
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -2.0;
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[0], -1120.0, "tier 1: -120 + num50");
    }

    /// `NPC.cs:62272-62275`/`:62351-62371` — the LavaSlime rows: +2/tick
    /// cadence, tier-1 vx += 4·direction, tier-3 vy = -10 and
    /// vx += 3.5·direction.
    #[test]
    fn s1_d_3_slime_the_lava_slime_rows_match() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::LavaSlime);
        n.ai[0] = -3.0; // +1 +2 = 0 → tier 1
        let mut rng = UnifiedRandom::new(42);
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vy, -6.0);
        assert_eq!(n.vx, 4.0, "2·dir + 2·dir (:62367-62371)");
        let mut n = slime(NpcKind::LavaSlime);
        n.ai[0] = -2003.0; // +3 = -2000 → tier 3
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vy, -10.0, "-8 - 2 (:62351-62355)");
        assert_eq!(n.vx, 3.5, "3·dir + 0.5·dir (:62356-62360)");
    }

    /// c10348/c10349 — `NPC.cs:61713-61714` rescales `width`/`height` in
    /// place for the Hell Slime (`ai[1] == 174`), and the type-59 block
    /// (`:62171-62172`) reads those CURRENT ints with INTEGER halves: the
    /// LavaSlime 26x19 box becomes 31x22, so the light tile uses +31/2 = +15
    /// and +22/2 = +11 (not the stale float 13.0/9.5 of the pre-scale box)
    /// and the torch dust spawns in the 31x22 box.
    #[test]
    fn c10348_lava_slime_hell_scaling_reaches_the_light_and_dust_box() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::LavaSlime);
        n.y = 8.0; // pre-scale y: after +19 -22 the body sits at 5.0
        n.ai[1] = 174.0; // Hell Slime content row
        n.ai[0] = -50.0; // no hop this tick
        let base_hp = n.max_hp;
        let mut rng = UnifiedRandom::new(42);
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.max_hp, base_hp * 2, "the 174 row ran");
        assert_eq!(n.size_override, Some((31.0, 22.0)), "26x19 × 1.2");
        let l = *n.wants_ai_light.last().expect("the 59 light");
        // (5.0 + 11.0) / 16 = 1.0 → tile row 1 (the stale 19-box gave 0.9 → 0).
        assert_eq!((l.0, l.1), (10, 1), "(:62171) integer halves of 31x22");
        let d = fx
            .dust
            .iter()
            .find(|d| d.dust_type == 6)
            .expect("the 59 torch dust");
        assert_eq!((d.width, d.height), (31, 22), "(:62172) scaled box");
    }

    /// `NPC.cs:62259-62265` — the landing brake ×0.8 with the f64 ±0.1
    /// deadband: 0.0625 → 0.05 → snap 0; 0.25 → 0.2 stays.
    #[test]
    fn s1_d_3_slime_the_landing_brake_deadband_is_f64() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0; // no hop this tick
        n.vx = 0.0625;
        let mut rng = UnifiedRandom::new(42);
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vx, 0.0, "0.0625·0.8 = 0.05 < 0.1 → snap");
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0;
        n.vx = 0.25;
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vx, 0.25f32 * 0.8, "0.2 stays (the ×0.6 is gone)");
    }

    /// `NPC.cs:62241-62246` — the grounded stuck-flip: ai[3] == position.X
    /// → direction flips and ai[2] = 200 TICKS; ai[3] then clears to 0.
    #[test]
    fn s1_d_3_slime_the_grounded_stuck_flip_writes_ticks() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0;
        n.ai[3] = n.x;
        let mut rng = UnifiedRandom::new(42);
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.facing, -1, "direction *= -1 (:62243)");
        assert_eq!(n.ai[3], 0.0, "the anchor clears (:62246)");
        // ai[2] was 200, the countdown does not run again this tick.
        assert_eq!(n.ai[2], 200.0, "ai[2] = 200 ticks (:62244)");
    }

    /// `NPC.cs:62180-62227` — the wet tail: collideY → vy = -2, then the
    /// -0.5/tick buoyancy (cap -4); the LavaSlime arm lifts -0.8 more on
    /// directionY < 0 and caps at -10 (`:62195-62210`).
    #[test]
    fn s1_d_3_slime_the_wet_tail_and_lava_buoyancy_match() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.wet = true;
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0;
        n.collide_y = true;
        n.ai[3] = 12345.0; // not stuck
        let mut rng = UnifiedRandom::new(42);
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vy, -2.5, "-2 then -0.5 (:62184/:62205)");
        let mut n = slime(NpcKind::LavaSlime);
        n.ai[0] = -50.0;
        n.collide_y = true;
        n.direction_y = -1;
        n.ai[3] = 12345.0;
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        // f32 order: (-2 - 0.8) - 0.5 — the intermediate -2.8 rounds to
        // -2.79999995, so the result is NOT bit-equal to the literal -3.3.
        assert_eq!(n.vy, (-2.0f32 - 0.8) - 0.5, "-2 - 0.8 - 0.5 (:62203-62205)");
    }

    /// `NPC.cs:62423-62441` - the air steer: +0.2·direction under the 3
    /// cap, ×0.93 against it, and the collideX |vx| == 0.2 → 1.4-px nudge.
    #[test]
    fn s1_d_3_slime_the_air_steer_and_wall_nudge_match() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Slime);
        n.target = 0;
        n.vy = -1.0; // airborne
        n.vx = 0.0;
        let mut rng = UnifiedRandom::new(42);
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vx, 0.2, "+0.2·direction (:62435)");
        // against the facing: damp.
        let mut n = slime(NpcKind::Slime);
        n.target = 0;
        n.facing = -1;
        n.vy = -1.0;
        n.vx = 1.0;
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.vx, 1.0f32 * 0.93, "(:62439)");
        // the nudge: collideX && |vx| == 0.2.
        let mut n = slime(NpcKind::Slime);
        n.target = 0;
        n.vy = -1.0;
        n.vx = 0.2;
        n.collide_x = true;
        let x0 = n.x;
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.x, x0 - 1.4, "(:62427)");
        assert_eq!(n.vx, 0.2f32 + 0.2, "then the steer accelerates");
    }

    /// `NPC.cs:92134-92212` — gravity: 0.3 × the depth factor clamped
    /// [0.25, 1], cap 10; wet water 0.2/7, honey 0.1/4, shimmer 0.15/5.5
    /// (the two merges the live arm lacks). maxTilesX 4200 → num = 1,
    /// the offset row 70; worldSurface 300 → the factor's denominator 50.
    #[test]
    fn s1_d_3_slime_gravity_is_depth_scaled_with_the_two_merges() {
        // y = 16·70 = 1120 → num2 = 0 → clamp 0.25 → 0.075.
        assert_eq!(slime_gravity(1120.0, 4200, 300.0, false, false, false), (0.075, 10.0));
        // y = 16·120 = 1920 → num2 = 1 → 0.3.
        assert_eq!(slime_gravity(1920.0, 4200, 300.0, false, false, false), (0.3, 10.0));
        // the wet merges override the depth factor entirely.
        assert_eq!(slime_gravity(1120.0, 4200, 300.0, true, false, false), (0.2, 7.0));
        assert_eq!(slime_gravity(1120.0, 4200, 300.0, true, true, false), (0.1, 4.0));
        assert_eq!(slime_gravity(1120.0, 4200, 300.0, true, false, true), (0.15, 5.5));
        // shimmer wins over honey (the else-if order, :92196-92205).
        assert_eq!(slime_gravity(1120.0, 4200, 300.0, true, true, true), (0.15, 5.5));
    }

    /// `NPC.cs:62228-62234` — the init latch: ai[2] == 0 → ai[0] = -100,
    /// ai[2] = 1, TargetClosest (the target slot fills).
    #[test]
    fn s1_d_3_slime_the_init_latch_aims_and_seeds() {
        let w = day_world();
        let players = [cand(400.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Slime);
        n.ai[2] = 0.0;
        n.ai[0] = 0.0;
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[2], 1.0);
        assert_eq!(n.target, 0, "TargetClosest (:62233)");
        assert_eq!(n.facing, 1, "the player is to the right");
        // ai[0] = -100 then the grounded +1 → -99.
        assert_eq!(n.ai[0], -99.0);
        assert_eq!(rng, mirror, "TargetClosest is RNG-free");
    }

    /// `NPC.cs:61744-61750` — the ballooned freeze: frame/rotation zero,
    /// the frameCounter reset request, EARLY RETURN, zero draws.
    #[test]
    fn s1_d_3_slime_the_ballooned_freeze_returns_without_draws() {
        let w = day_world();
        let players = [cand(400.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -999.0;
        n.frame = 2;
        n.rotation = 0.5;
        n.vx = 1.0;
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert!(fx.reset_frame_counter);
        assert_eq!(n.frame, 0);
        assert_eq!(n.rotation, 0.0);
        assert_eq!(n.vx, 1.0, "no machine tick");
        assert_eq!(rng, mirror);
    }

    /// `NPC.cs:61803` — the IceSlime dust gate draws Next(10) EVERY tick
    /// (even airborne, even with no target) — the RNG-order contract
    /// S1-A-10: the draw is the gate, the dust body is the DustRng skip.
    #[test]
    fn s1_d_3_slime_the_ice_slime_dust_gate_draws_every_tick() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::IceSlime);
        n.vy = -1.0; // airborne — the gate still draws
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        let _ = mirror.next_max(10); // the ONE cited draw (:61803)
        assert_eq!(rng, mirror, "exactly one Next(10)");
    }

    /// W4-f47 keep-one 144 — `NPC.cs:61830-61852`: the 676 gate is
    /// `(speed > 1 && Next(3) == 0) || Next(5) == 0`. A SLOW slime
    /// (speed <= 1) draws NOTHING for the first term — exactly ONE
    /// Next(5); on a hit the body rolls 2 NextFloat (the hitbox pair), then
    /// `Dust.NewDustPerfect(pos, 306)` → `Dust.NewDust`'s six allocator
    /// draws (`Dust.cs:177-197`), then the hue jitter and the scale
    /// NextFloat (`:61839`/`:61848`, the C# order). The mirror replays
    /// the cited draws in order and compares the full stream state.
    #[test]
    fn w4_f47_the_shimmer_slime_slow_gate_draws_one_next5_then_the_quad() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        // Find a seed whose Next(5) hits 0 (a 1-in-5 gate) with the slime
        // at rest (speed 0 — the first term draws nothing).
        let mut seed = 0u64;
        loop {
            let mut probe = UnifiedRandom::new(seed as i32);
            if probe.next_max(5) == 0 {
                break;
            }
            seed += 1;
        }
        let mut n = slime(NpcKind::ShimmerSlime);
        n.ai[0] = -50.0; // mid-cadence: no hop this tick
        let mut rng = UnifiedRandom::new(seed as i32);
        let mut mirror = rng.clone();
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(mirror.next_max(5), 0, "the gate hit");
        // The body: NextVector2FromRectangle(Hitbox) = 2 NextFloat over
        // the INTEGER-truncated top-left (160, 16) 24x18 (`Utils.cs:1283`),
        // then the NewDust allocator's six draws (0x0 box → 5x5), then the
        // hue jitter + the scale NextFloat.
        let fx = mirror.next_float();
        let fy = mirror.next_float();
        let _ = mirror.next_max(1);
        let _ = mirror.next_max(1);
        let _ = mirror.next_range(-20, 21);
        let _ = mirror.next_range(-20, 21);
        let _ = mirror.next_max(3);
        let _ = mirror.next_range(-20, 21);
        let hue = mirror.next_float();
        let sc = mirror.next_float();
        assert_eq!(
            rng, mirror,
            "Next(5) + 2 NextFloat + 6 NewDust + hue + scale, nothing else"
        );
        assert_eq!(n.wants_shimmer_slime_dust.len(), 1);
        let d = n.wants_shimmer_slime_dust[0];
        assert_eq!(d.x, 160.0 + fx * 24.0);
        assert_eq!(d.y, 16.0 + fy * 18.0);
        assert_eq!(d.hue_jitter, hue);
        assert_eq!(d.scale, sc * 0.3 + 0.5);
        // The velocity: (pos - Center) * 0.1, X ×0.25, positive Y flipped
        // (`:61841-61848`); Center = (172, 25) for the 24x18 box at (160,16).
        let vx = (d.x - 172.0) * 0.1 * 0.25;
        let mut vy = (d.y - 25.0) * 0.1;
        if vy > 0.0 {
            vy *= -1.0;
        }
        assert_eq!(d.vx, vx);
        assert_eq!(d.vy, vy);
    }

    /// `NPC.cs:61830-61852` — a FAST slime (speed > 1) draws Next(3) FIRST; when
    /// it hits 0 the `||` short-circuits — NO Next(5). The stream twin
    /// pins the order: Next(3) then 2 NextFloat + the six NewDust allocator
    /// draws + hue + scale.
    #[test]
    fn w4_f47_the_shimmer_slime_fast_gate_short_circuits_the_next5() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut seed = 0u64;
        loop {
            let mut probe = UnifiedRandom::new(seed as i32);
            if probe.next_max(3) == 0 {
                break;
            }
            seed += 1;
        }
        let mut n = slime(NpcKind::ShimmerSlime);
        n.ai[0] = -50.0;
        n.vx = 2.0; // speed 2 > 1 — the first term draws
        let mut rng = UnifiedRandom::new(seed as i32);
        let mut mirror = rng.clone();
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(mirror.next_max(3), 0, "the speed gate hit");
        for _ in 0..2 {
            let _ = mirror.next_float();
        }
        let _ = mirror.next_max(1);
        let _ = mirror.next_max(1);
        let _ = mirror.next_range(-20, 21);
        let _ = mirror.next_range(-20, 21);
        let _ = mirror.next_max(3);
        let _ = mirror.next_range(-20, 21);
        for _ in 0..2 {
            let _ = mirror.next_float();
        }
        assert_eq!(
            rng, mirror,
            "Next(3) + 2 NextFloat + 6 NewDust + hue + scale — the Next(5) never ran"
        );
        assert_eq!(n.wants_shimmer_slime_dust.len(), 1);
    }

    /// `NPC.cs:61830-61852` — both gates failing: the fast slime draws Next(3)
    /// (non-zero) THEN Next(5) (non-zero) — two draws, no body, no request.
    #[test]
    fn w4_f47_the_shimmer_slime_double_miss_draws_both_gates_only() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut seed = 0u64;
        loop {
            let mut probe = UnifiedRandom::new(seed as i32);
            if probe.next_max(3) != 0 && probe.next_max(5) != 0 {
                break;
            }
            seed += 1;
        }
        let mut n = slime(NpcKind::ShimmerSlime);
        n.ai[0] = -50.0;
        n.vx = 2.0;
        let mut rng = UnifiedRandom::new(seed as i32);
        let mut mirror = rng.clone();
        ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_ne!(mirror.next_max(3), 0);
        assert_ne!(mirror.next_max(5), 0);
        assert_eq!(rng, mirror, "exactly the two gate draws");
        assert!(n.wants_shimmer_slime_dust.is_empty());
    }

    /// `NPC.cs:61896-61913` — the classic 184 lob: ai[0] = -40, vx ×0.9,
    /// ONE Next(0, 200) Y-jitter draw (after the every-tick Next(8)),
    /// localAI[0] = 50, one 174 shot at 4.5 speed, damage 9.
    #[test]
    fn s1_d_3_slime_the_spiked_ice_lob_draws_one_jitter() {
        let w = day_world();
        // the player 100 px right, same row → dist < 200, CanHit in air.
        let players = [cand(260.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::SpikedIceSlime);
        n.ai[0] = -50.0;
        n.vx = 1.0;
        // `:61868` reads `Main.player[this.target]` literally; the one
        // candidate is slot 0 (a stale 255 is the inactive placeholder,
        // which never fires the shooter).
        n.target = 0;
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        // the shooter writes -40 (:61898); 184 sets flag3 = true
        // (:61863), so the grounded cadence double-ticks +2 (:62267-62271).
        assert_eq!(n.ai[0], -38.0);
        // ×0.9 (:61901) then the landing brake ×0.8 (:62261).
        assert_eq!(n.vx, 1.0f32 * 0.9 * 0.8);
        assert_eq!(n.local_ai[0], 50.0, "(:61910)");
        assert_eq!(fx.shots.len(), 1);
        assert_eq!(fx.shots[0].kind, 174);
        assert_eq!(fx.shots[0].damage, 9);
        let jitter = mirror.next_max(8); // the dust gate (:61855)
        let _ = jitter;
        let y_jitter = mirror.next_range(0, 200); // (:61905)
        assert_eq!(rng, mirror, "exactly Next(8) + Next(0,200)");
        // the shot's speed is the 4.5 normalise of the jittered aim.
        let s = &fx.shots[0];
        let speed = sqrt_f32(s.vx, s.vy);
        assert!((speed - 4.5).abs() < 1e-4, "4.5-speed normalise");
        let _ = y_jitter;
    }

    /// `NPC.cs:61874-61894` - the expert fan: 5 spikes × 3 draws = 15
    /// draws after the Next(8) gate; localAI[0] = 30; the cooldown blocks
    /// the next volley (zero shooter draws while it counts down).
    #[test]
    fn s1_d_3_slime_the_expert_fan_draws_fifteen_and_cools_down() {
        let w = day_world();
        let players = [cand(220.0, 16.0)]; // ~60 px → < 120
        let mut ctx = ctx_classic(&players);
        ctx.expert_mode = true;
        let mut n = slime(NpcKind::SpikedIceSlime);
        n.ai[0] = -50.0;
        // `:61868`'s `Main.player[this.target]` — the one candidate is
        // slot 0; 255 is the inactive placeholder (no shooter).
        n.target = 0;
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(fx.shots.len(), 5, "the five-spike fan (:61883)");
        assert_eq!(n.local_ai[0], 30.0, "(:61892)");
        let _ = mirror.next_max(8);
        for _ in 0..15 {
            let _ = mirror.next_range(-50, 51);
        }
        assert_eq!(rng, mirror, "Next(8) + 15 fan draws");
        // next tick: the cooldown counts down, NO shooter draws.
        let mirror2 = rng.clone();
        let fx2 = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert!(fx2.shots.is_empty());
        assert_eq!(n.local_ai[0], 29.0);
        let mut m2 = mirror2;
        let _ = m2.next_max(8); // only the dust gate
        assert_eq!(rng, m2);
    }

    /// `Collision.cs:1575-1655` — WetCollision: a honey cell under the
    /// body sets (true, true, false); a shimmer cell (true, false, true);
    /// plain water (true, false, false); dry (false, false, false).
    #[test]
    fn s1_d_3_slime_wet_collision_reports_the_liquid_kind() {
        let mut w = air();
        // the slime box 24×18 at (160, 16): centre probe around tile
        // (10, 1). Fill tile (10, 1) with liquid.
        let idx = w.index(10, 1);
        w.tiles[idx].liquid = 255;
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (true, false, false));
        w.tiles[idx].set_liquid_kind(LiquidKind::Honey);
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (true, true, false));
        w.tiles[idx].set_liquid_kind(LiquidKind::Shimmer);
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (true, false, true));
        w.tiles[idx].liquid = 0;
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (false, false, false));
    }

    /// W4-f2 closeout (e9b union, research/94 §9) — the surface inset
    /// (`Collision.cs:1608-1617`): a liquid-1 cell's top drops by
    /// `(256-1)/32*2 ≈ 15.94` px and its height shrinks to 1 — a shallow
    /// probe ABOVE the inset surface misses where the full cell would
    /// hit. e9b's re-derived witness adapted to the port's shared probe
    /// (the zombie-sized 18×40 box at y=940 spans the centred 950..970;
    /// the full cell (61,60) surface 960..976 overlaps, the inset
    /// 975.94..976.94 does not).
    #[test]
    fn w4_f2_the_wet_probe_surface_inset_misses_a_shallow_box() {
        let mut w = air();
        for x in 60..64 {
            for y in 60..70 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        // Full cells: the centred box overlaps the column.
        assert!(wet_collision(&w, 61.0 * 16.0, 940.0, 18, 40).0, "full cells hit");
        // Liquid 1: every cell's surface sits at the cell bottom — the
        // probe ends at 970, above the 975.94 inset top of row 60 (the
        // rows above are dry — e9b's column placement).
        for x in 60..64 {
            for y in 60..70 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 1;
            }
        }
        assert!(
            !wet_collision(&w, 61.0 * 16.0, 940.0, 18, 40).0,
            "the inset surface sits below the probe"
        );
        // A box reaching INTO the inset band (row 60's 975.94..976.94)
        // still wets: the centred box of an 18×40 body at y=958 spans
        // 968..988 — overlaps row 60's inset sliver.
        assert!(wet_collision(&w, 61.0 * 16.0, 958.0, 18, 40).0, "the inset band hits");
    }

    /// a04-s045-4 (a) — the SLOPED-tile arm (`Collision.cs:1630-1651`): an
    /// ACTIVE liquid-less sloped tile with liquid only in the cell ABOVE
    /// wets from that above cell's kind (honey here). The above cell does
    /// not overlap the probe itself, so only the else-arm can hit.
    #[test]
    fn a04_s045_4_the_sloped_tile_wets_from_the_above_cell() {
        let mut w = air();
        let slope = w.index(10, 1);
        w.tiles[slope].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[slope].set_slope(1);
        let above = w.index(10, 0);
        w.tiles[above].liquid = 255;
        w.tiles[above].set_liquid_kind(LiquidKind::Honey);
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (true, true, false));
        w.tiles[above].set_liquid_kind(LiquidKind::Shimmer);
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (true, false, true));
        // An INACTIVE sloped tile does not count (C# `!active()` continue).
        w.tiles[slope].flags &= !tr_core::tile::FLAG_ACTIVE;
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 18), (false, false, false));
    }

    /// a04-s045-4 (b) — the FIRST overlapping liquid cell decides the kind
    /// (`Collision.cs:1617-1628`, the early return): honey above shimmer
    /// reads honey; swapping the rows reads shimmer.
    #[test]
    fn a04_s045_4_the_first_overlapping_cell_decides_the_kind() {
        let mut w = air();
        let first = w.index(10, 1);
        let second = w.index(10, 2);
        w.tiles[first].liquid = 255;
        w.tiles[first].set_liquid_kind(LiquidKind::Honey);
        w.tiles[second].liquid = 255;
        w.tiles[second].set_liquid_kind(LiquidKind::Shimmer);
        // The 50-px body's probe spans rows 1..2; row 1 is scanned first.
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 50), (true, true, false));
        w.tiles[first].set_liquid_kind(LiquidKind::Shimmer);
        w.tiles[second].set_liquid_kind(LiquidKind::Honey);
        assert_eq!(wet_collision(&w, 160.0, 16.0, 24, 50), (true, false, true));
    }

    // ---- I6-2: the slime item-content init / latch / drop ------------------
    //
    // `NPC.AI_001_Slimes`' spawn latch (`NPC.cs:61051-61271`) +
    // `AI_001_Slimes_GenerateItemInsideBody` (`:62453-62567`). Every test
    // pins the C# draw order on a mirrored stream (the RNG ledger).

    /// `:61051` — the gate: only `SlimeCanContainItems` {1,59,147,184,537},
    /// `ai[1] == 0`, `netMode != 1` and `value > 0` run the chain.
    #[test]
    fn i6_2_the_item_init_gate_requires_the_slime_set_and_ai1_zero() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        // A non-member type does nothing and draws nothing.
        let mut n = fresh_slime(NpcKind::MotherSlime);
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], 0.0, "16 is not in SlimeCanContainItems");
        assert_eq!(rng, mirror, "the gate is draw-free");
        // A client (`netMode == 1`) is refused.
        let mut client = ctx_classic(&players);
        client.net_mode = 1;
        let mut n = fresh_slime(NpcKind::Slime);
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        init_slime_item(&mut n, &w, &client, &mut rng);
        assert_eq!(n.ai[1], 0.0, "a client never rolls the body item");
        assert_eq!(rng, mirror);
        // An already-latched slime is refused (item or the -1 latch).
        for ai1 in [12.0f32, -1.0] {
            let mut n = fresh_slime(NpcKind::Slime);
            n.ai[1] = ai1;
            let mut rng = UnifiedRandom::new(42);
            let mirror = rng.clone();
            init_slime_item(&mut n, &w, &ctx, &mut rng);
            assert_eq!(n.ai[1], ai1, "ai[1] {ai1} is sticky");
            assert_eq!(rng, mirror, "the second tick draws nothing");
        }
    }

    /// a04-s045-6 — SandSlime (537) is in `SlimeCanContainItems` and its
    /// `SetDefaults` row sets `value = 75f` (`NPC.cs:15910`), so the
    /// `value > 0f` gate (`NPC.cs:61051`) passes: with `noFossils` and a
    /// `Next(5) == 0` hit the type-537 arm (`:61121-61127`) latches 3347.
    /// Without `noFossils` the arm short-circuits and draws NOTHING (the
    /// latch still takes `ai[1] = -1`, `netUpdate = true`).
    #[test]
    fn a04_s045_6_sand_slime_no_fossils_latches_3347() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(5) == 0)
            .expect("a Next(5) hit seed");
        let mut n = fresh_slime(NpcKind::SandSlime);
        assert!(slime_can_contain_items(cs_type(&n)), "537 is in the set");
        assert_eq!(n.value(), 75.0, "SandSlime value = 75f (NPC.cs:15910)");
        // noFossils false: the `&&` short-circuits — zero draws, -1 latch.
        let mut rng = UnifiedRandom::new(seed);
        let mirror = rng.clone();
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], -1.0, "checked/empty latch (:61053)");
        assert!(n.net_update, "netUpdate (:61270)");
        assert_eq!(rng, mirror, "noFossils false draws nothing");
        // noFossils true + Next(5) == 0: the 3347 arm fires.
        ctx.no_fossils = true;
        let mut n = fresh_slime(NpcKind::SandSlime);
        let mut rng = UnifiedRandom::new(seed);
        let mut mirror = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], 3347.0, ":61123-61126 type-537 arm");
        assert!(n.net_update, "netUpdate (:61270)");
        let _ = mirror.next_max(5);
        assert_eq!(rng, mirror, "exactly one Next(5) draw");
    }

    /// a04-s045-6 — the `value > 0` half of the init gate (`NPC.cs:61051`):
    /// no `SlimeCanContainItems` row has value 0 in C# (SandSlime is 75f at
    /// `:15910`), so pin the term with a synthetic `value_override = 0.0`:
    /// the chain must refuse with ZERO draws and leave `ai[1] == 0` /
    /// `netUpdate` clear.
    #[test]
    fn a04_s045_6_the_init_gate_refuses_a_zero_value_body() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = fresh_slime(NpcKind::SandSlime);
        assert!(slime_can_contain_items(cs_type(&n)), "537 is in the set");
        n.value_override = Some(0.0);
        assert_eq!(n.value(), 0.0, "the synthetic zero value");
        // `SetDefaults` already latched `netUpdate = true` (`NPC.cs:8570`);
        // clear it so the assertion below sees only what the init gate does.
        n.net_update = false;
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], 0.0, "value 0 refuses the init");
        assert!(!n.net_update, "the latch/netUpdate never ran");
        assert_eq!(rng, mirror, "the gate is draw-free");
    }

    /// `:61053`/`:61177-61182` — the classic above-surface blue slime: exactly
    /// two miss rolls (`Next(20)`, then `Next(40)`) set the `-1` "checked,
    /// empty" latch and `netUpdate`, and the latch is sticky.
    #[test]
    fn i6_2_the_classic_latch_draws_two_rolls_then_sticks() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let seed = (0..100_000)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(20) != 0 && r.next_max(40) != 0
            })
            .expect("a double-miss seed");
        let mut n = fresh_slime(NpcKind::Slime);
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], -1.0, "the checked/empty latch (:61053)");
        assert!(n.net_update, "netUpdate (:61270)");
        let mut mirror = UnifiedRandom::new(seed);
        let _ = mirror.next_max(20); // :61177 maxValue
        let _ = mirror.next_max(40); // :61182 maxValue2
        assert_eq!(rng, mirror, "exactly the two misses, in order");
        // Sticky: a second call consumes nothing (ai[1] != 0).
        let before = rng.clone();
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], -1.0);
        assert_eq!(rng, before, "the latch short-circuits");
    }

    /// `:61177-61181` — a `Next(20) == 0` hit seeds one positive item id and
    /// still sets `netUpdate`.
    #[test]
    fn i6_2_a_hit_seeds_a_positive_item_id() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(20) == 0)
            .expect("a maxValue hit seed");
        let mut n = fresh_slime(NpcKind::Slime);
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert!(n.ai[1] > 0.0, "the GenerateItemInsideBody id");
        assert!(n.net_update, "netUpdate (:61270)");
    }

    /// `:62453-62495` — `GenerateItemInsideBody` always draws `Next(4)` first;
    /// the ballooned arm then draws `Next(13)` (no lowTiles re-rolls).
    #[test]
    fn i6_2_generate_item_balloon_table_draws_next4_then_next13() {
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = UnifiedRandom::new(7);
        let item = generate_item_inside_body(true, false, 0, false, false, 0, &mut rng);
        let _ = mirror.next_max(4); // :62455 ALWAYS
        let pick = mirror.next_max(13); // :62470 balloon table
        let expect = match pick {
            1 => 4368,
            2 => 4369,
            3 => 4370,
            4 => 4371,
            5 => 4612,
            6 => 4674,
            7 | 8 | 9 => 4343,
            10 | 11 | 12 => 4344,
            _ => 4367,
        };
        assert_eq!(item, expect);
        assert_eq!(rng, mirror, "the balloon census");
    }

    /// `:62536-62553` — the first-roll `2` family (bars vs gems), pinned on a
    /// seed whose `Next(4) == 2`; the `rock && lowTiles && hardMode` ore arm
    /// is skipped (all false).
    #[test]
    fn i6_2_generate_item_case_two_bars_or_gems() {
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(4) == 2)
            .expect("a Next(4)==2 seed");
        let mut rng = UnifiedRandom::new(seed);
        let mut mirror = UnifiedRandom::new(seed);
        let item = generate_item_inside_body(false, false, 0, false, false, 0, &mut rng);
        let _ = mirror.next_max(4);
        let expect = if mirror.next_max(2) == 0 {
            mirror.next_range(11, 15)
        } else {
            mirror.next_range(699, 703)
        };
        assert_eq!(item, expect);
        assert_eq!(rng, mirror, "the bars/gems census");
    }

    /// `:61088` — LavaSlime (59) with `noHellstone && downedBoss3` and a
    /// `Next(15) == 0` hit seeds item 174. A non-remix world draws the
    /// `Next(15)` only (the `remixWorld &&` short-circuits).
    #[test]
    fn i6_2_lava_slime_no_hellstone_drops_174() {
        let mut w = day_world();
        w.downed_skeletron = true;
        let players = [cand(10000.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.no_hellstone = true;
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(15) == 0)
            .expect("a Next(15) hit seed");
        let mut n = fresh_slime(NpcKind::LavaSlime);
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], 174.0);
        let mut mirror = UnifiedRandom::new(seed);
        let _ = mirror.next_max(15);
        assert_eq!(rng, mirror, "one Next(15), no remix roll");
    }

    /// `:61093-61120` — IceSlime (147) below the surface draws `Next(40)`,
    /// and on a hit `Next(2)` chooses 1103 / 593.
    #[test]
    fn i6_2_ice_slime_below_surface_draws_the_snow_pair() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(40) == 0)
            .expect("a Next(40) hit seed");
        let mut n = fresh_slime(NpcKind::IceSlime);
        n.y = 70.0 * 16.0; // tile 70 > worldSurface 60
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        let mut mirror = UnifiedRandom::new(seed);
        let _ = mirror.next_max(40);
        let expect = if mirror.next_max(2) == 0 { 1103.0 } else { 593.0 };
        assert_eq!(n.ai[1], expect);
        assert_eq!(rng, mirror, "one Next(40) + the Next(2)");
    }

    /// `:61155-61165` — `BirthdayParty.GenuineParty` above the surface draws
    /// `Next(2)`; 0 → the `Next(3736, 3739)` balloon, else 1345.
    #[test]
    fn i6_2_genuine_party_balloons_ride_the_party_roll() {
        let mut w = day_world();
        w.party_genuine = true;
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        // Find a seed where the party `Next(2)` is 0 (the balloon arm).
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(2) == 0)
            .expect("a party-balloon seed");
        let mut n = fresh_slime(NpcKind::Slime);
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        let mut mirror = UnifiedRandom::new(seed);
        let _ = mirror.next_max(2);
        let balloon = mirror.next_range(3736, 3739);
        assert_eq!(n.ai[1], balloon as f32);
        assert_eq!(rng, mirror, "the party census");
    }

    /// `:61147` — `AnyLifeCrystalSlimes()` short-circuits the rock-layer
    /// `Next(200)` roll: on the same seed the ungated run latches the
    /// life-crystal item (29), while the gated run skips that roll and falls
    /// through to the later `Next(20)` hit.
    #[test]
    fn i6_2_any_life_crystal_slimes_skips_the_200_roll() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.no_life_crystals = true;
        // A seed whose Next(200) hits (which also makes the later Next(20)
        // hit — the same first sample).
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(200) == 0)
            .expect("a Next(200) hit seed");
        // Ungated: the rock-layer 200 roll fires and sets 29.
        let mut n = fresh_slime(NpcKind::Slime);
        n.y = 60.0 * 16.0; // tile 60 > rockLayer 54, not below worldSurface 60
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.ai[1], 29.0, "the 200 roll hit (ungated)");
        // Gated: a live life-crystal slime skips the 200 roll; the stream
        // starts at Next(20) and the hit falls into GenerateItemInsideBody.
        let mut ctx_live = ctx;
        ctx_live.any_life_crystal_slimes = true;
        let mut n2 = fresh_slime(NpcKind::Slime);
        n2.y = 60.0 * 16.0;
        let mut rng2 = UnifiedRandom::new(seed);
        init_slime_item(&mut n2, &w, &ctx_live, &mut rng2);
        assert_ne!(n2.ai[1], 29.0, "the 200 roll was skipped");
        assert!(n2.ai[1] > 0.0, "it fell through to the Next(20) hit");
    }

    /// `:61151-61154` — the lowTiles below-surface branch routes its hit
    /// through `Item.GetRandomVoiceItem` (a `Next(14)` on the same stream).
    /// `AnyLifeCrystalSlimes` skips the preceding `Next(200)` roll so the
    /// first draw is the `Next(1000)` gate.
    #[test]
    fn i6_2_voice_item_rides_next14() {
        let mut w = day_world();
        w.skyblock_low_tiles = true;
        let players = [cand(10000.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.any_life_crystal_slimes = true;
        // The slime sits below the surface; the live life-crystal gate skips
        // the 200 roll, so the first draw is Next(1000).
        let seed = (0..1_000_000)
            .find(|&s| UnifiedRandom::new(s).next_max(1000) == 0)
            .expect("a voice-item seed");
        let mut n = fresh_slime(NpcKind::Slime);
        n.y = 70.0 * 16.0; // below worldSurface 60
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        let mut mirror = UnifiedRandom::new(seed);
        let _ = mirror.next_max(1000);
        let expect = get_random_voice_item(&mut mirror);
        assert_eq!(n.ai[1], expect as f32);
        assert_eq!(rng, mirror, "the voice item's Next(14)");
        assert!(n.ai[1] > 0.0);
    }

    /// a04-s045-3 — the item-init RETRY loop (`NPC.cs:61075-61080`:
    /// `for (int i = 0; i < num2; i++)` + the `if (ai[1] != -1f) break;`
    /// guard). `lowTiles` raises `num2` to 5 (`:61056-61074`); this seed
    /// makes attempt 0 miss every one of its rolls (above the surface the
    /// attempt draws exactly `Next(15)` then `Next(20)` — the 200 rock roll
    /// is short-circuited by a live life-crystal slime, the 1000/voice roll
    /// needs `below surface`) and attempt 1 hit its `Next(15)`, so the
    /// second-attempt arm and the draw ledger are exercised for the first
    /// time (the old lowTiles witnesses all hit on `i == 0`).
    #[test]
    fn i6_2_the_low_tiles_init_retries_and_hits_on_the_second_attempt() {
        let mut w = day_world();
        w.skyblock_low_tiles = true;
        let players = [cand(10000.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.any_life_crystal_slimes = true;
        let seed = (0..1_000_000)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(15) != 0 && r.next_max(20) != 0 && r.next_max(15) == 0
            })
            .expect("an attempt-0-miss / attempt-1-hit seed");
        // y = 16: above `worldSurface * 16`, so no 1000/voice draw.
        let mut n = fresh_slime(NpcKind::Slime);
        let mut rng = UnifiedRandom::new(seed);
        init_slime_item(&mut n, &w, &ctx, &mut rng);
        assert!(n.ai[1] > 0.0, "the SECOND attempt latched an item");
        let mut mirror = UnifiedRandom::new(seed);
        let _ = mirror.next_max(15); // attempt 0: maxValue
        let _ = mirror.next_max(20); // attempt 0: maxValue2 (both miss)
        let _ = mirror.next_max(15); // attempt 1: maxValue HIT
        let rock_c = is_this_in_the_rock_layer(&w, (n.center().1 / 16.0) as i32);
        let expect = generate_item_inside_body(
            false,
            true,
            w.moon_phase,
            w.hard_mode,
            rock_c,
            ctx.net_mode,
            &mut mirror,
        );
        assert_eq!(n.ai[1], expect as f32, "the attempt-1 body item");
        assert_eq!(rng, mirror, "attempt 1's Next(15) + the body draws");
    }

    /// a04-s045-2 — every 184 (SpikedIceSlime) shooter gate has a NEGATIVE
    /// witness: `!wet` (`NPC.cs:61868`), `!npcTypeNoAggro` (same gate),
    /// `velocity.Y == 0f` (`:61874`/`:61896`) and the 200-px classic row.
    /// A regression that drops any term would fire a 174 request here.
    #[test]
    fn a04_s045_2_the_184_shooter_gates_refuse_a_shot() {
        let w = day_world();
        // (wet, no_aggro, vy, target x)
        let cases = [
            (true, false, 0.0f32, 260.0f32),
            (false, true, 0.0, 260.0),
            (false, false, -1.0, 260.0),
            (false, false, 0.0, 600.0), // ~438 px: outside the classic 200
        ];
        for &(wet, no_aggro, vy, px) in &cases {
            let mut c = cand(px, 16.0);
            c.npc_type_no_aggro = no_aggro;
            let players = [c];
            let mut ctx = ctx_classic(&players);
            ctx.wet = wet;
            let mut n = slime(NpcKind::SpikedIceSlime);
            n.ai[0] = -50.0;
            n.vx = 1.0;
            n.vy = vy;
            n.target = 0;
            let mut rng = UnifiedRandom::new(42);
            let mut mirror = UnifiedRandom::new(42);
            let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
            assert!(
                fx.shots.is_empty(),
                "case (wet {wet}, no_aggro {no_aggro}, vy {vy}, x {px}) fired"
            );
            let _ = mirror.next_max(8); // the every-tick 184 dust gate
            assert_eq!(rng, mirror, "only the Next(8) gate ran");
        }
    }

    /// a04-s045-5 — a STALE target slot (255, the slime default) must map to
    /// `None` in `target_of` and fire no 174 (`NPC.cs:61868`): a regression
    /// that fell back to `players[0]` would shoot here.
    #[test]
    fn a04_s045_5_a_stale_target_slot_fires_no_shot() {
        let w = day_world();
        let players = [cand(260.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::SpikedIceSlime); // target = 255, ai[2] = 1
        n.ai[0] = -50.0;
        n.vx = 1.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = UnifiedRandom::new(42);
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert!(fx.shots.is_empty(), "the stale slot fired a 174");
        assert_eq!(n.local_ai[0], 0.0, "no cooldown arm ran");
        let _ = mirror.next_max(8); // the every-tick 184 dust gate
        assert_eq!(rng, mirror, "only the Next(8) gate ran");
    }

    /// a04-s044-2 — the missing 377 (Grasshopper) friendly latch
    /// (`NPC.cs:62157-62167`): `localAI[2]` counts to 90, then `friendly`
    /// clears. The 446 sibling applies the same rows in its own wrapper.
    #[test]
    fn a04_s044_2_the_377_friendly_latch_counts_to_ninety() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut n = slime(NpcKind::Grasshopper);
        n.local_ai[2] = 89.0;
        let mut rng = UnifiedRandom::new(7);
        let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.local_ai[2], 90.0, "89 -> 90 (+1, not cleared)");
        assert!(n.friendly, "still friendly below the 90 latch");
        let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.local_ai[2], 90.0, "held at 90");
        assert!(!n.friendly, "the latch cleared friendly at 90");
    }

    /// c1071 — `GetAttackDamage_ForProjectiles_MultiLerp(15f, 17f, 20f)`
    /// (`NPC.cs:7091-7094`): classic 15, expert 17, master 20 (Master
    /// implies Expert, so `master` wins).
    #[test]
    fn c1071_attack_damage_multi_lerp_maps_the_three_tiers() {
        assert_eq!(attack_damage_multi_lerp(false, false), 15);
        assert_eq!(attack_damage_multi_lerp(true, false), 17);
        assert_eq!(attack_damage_multi_lerp(true, true), 20);
        assert_eq!(attack_damage_multi_lerp(false, true), 20);
    }

    /// c1071 — the 658 Blue Queen Slime minion's three-spike fan reads
    /// `GetAttackDamage_ForProjectiles_MultiLerp(15f, 17f, 20f)`
    /// (`NPC.cs:62010`): in Master (`Main.Difficulty == Master`, `:62010` is
    /// inside the `Main.expertMode` fan) the 920 spikes carry 20, not 17.
    #[test]
    fn c1071_master_mode_658_fan_hits_for_twenty() {
        let mut w = day_world();
        w.game_mode = 2; // Master (`Main.Difficulty >= Master`)
        let players = [cand(220.0, 16.0)]; // ~58 px: inside 500/550
        let mut ctx = ctx_classic(&players);
        ctx.expert_mode = true; // `Main.expertMode` is true in Master
        let mut n = slime(NpcKind::QueenSlimeMinionBlue);
        n.ai[0] = -50.0;
        n.vy = 0.0;
        n.target = 0;
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(fx.shots.len(), 3, "the three-spike fan (:61995)");
        assert!(
            fx.shots.iter().all(|s| s.kind == 920 && s.damage == 20),
            "Master 920 damage = 20f lerp (:62010-62011): {:?}",
            fx.shots.iter().map(|s| s.damage).collect::<Vec<_>>()
        );
        assert_eq!(n.local_ai[0], 25.0, "(:62012)");
        for _ in 0..9 {
            let _ = mirror.next_range(-50, 51); // 3 spikes × 3 draws
        }
        assert_eq!(rng, mirror, "exactly the nine fan jitter draws");
    }

    /// Audit 4 p01583 c10336-c10345 — `NPC.CountNPCS(658)` (`NPC.cs:61985`)
    /// gates the 658 expert three-spike fan on `num43 < 5`; with 5+ active
    /// type-658 minions the gate fails and the `:62020` classic lob runs
    /// (one 920, `localAI[0] = 50`).
    #[test]
    fn p01583_658_five_siblings_take_the_classic_lob() {
        let w = day_world();
        let players = [cand(220.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.expert_mode = true;
        ctx.count_npcs_658 = 5; // CountNPCS(658) >= 5 -> fan gate fails
        let mut n = slime(NpcKind::QueenSlimeMinionBlue);
        n.ai[0] = -50.0;
        n.vy = 0.0;
        n.target = 0;
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(fx.shots.len(), 1, "classic lob, not the 3-spike fan (:62020)");
        assert_eq!(fx.shots[0].kind, 920);
        assert_eq!(n.local_ai[0], 50.0, "(:62044)");
        let _ = mirror.next_range(0, 200);
        assert_eq!(rng, mirror, "one Next(0, 200)");
    }

    /// Audit 4 p01583 c10332 — the 81 CorruptSlime dust (`:61776-61779`)
    /// carries the `position += netOffset` shift around `Dust.NewDust`.
    #[test]
    fn p01583_81_corrupt_slime_dust_carries_net_offset() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let mut hit = None;
        for seed in 0..1000i32 {
            let mut n = slime(NpcKind::CorruptSlime);
            n.ai[0] = -50.0;
            n.net_offset = glam::Vec2::new(3.0, -2.0);
            let base = (n.x, n.y);
            let mut rng = UnifiedRandom::new(seed);
            let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
            if let Some(d) = fx.dust.first() {
                hit = Some((base, d.x, d.y, d.dust_type));
                break;
            }
        }
        let (base, dx, dy, ty) = hit.expect("a Next(30) == 0 seed");
        assert_eq!(ty, 14);
        assert_eq!((dx, dy), (base.0 + 3.0, base.1 - 2.0));
    }

    /// c1071 — the 659 Pink Queen Slime minion's classic-shaped lob always
    /// passes through `GetAttackDamage_ForProjectiles_MultiLerp(15f, 17f,
    /// 20f)` (`NPC.cs:62094`): in Master the 921 damage is 20 (and the
    /// expert cooldown is 30, `:62090-62093`).
    #[test]
    fn c1071_master_mode_659_lob_hits_for_twenty() {
        let mut w = day_world();
        w.game_mode = 2;
        let players = [cand(220.0, 16.0)];
        let mut ctx = ctx_classic(&players);
        ctx.expert_mode = true;
        let mut n = slime(NpcKind::QueenSlimeMinionPink);
        n.ai[0] = -50.0;
        n.vy = 0.0;
        n.target = 0;
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let fx = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(fx.shots.len(), 1, "the single 921 lob (:62095; damage lerp :62094)");
        assert_eq!(fx.shots[0].kind, 921);
        assert_eq!(fx.shots[0].damage, 20, "Master 921 damage = 20");
        assert_eq!(n.local_ai[0], 30.0, "expert cooldown 30 (:62092)");
        let _ = mirror.next_range(0, 200); // the lob Y jitter (:62075)
        assert_eq!(rng, mirror, "one Next(0, 200)");
    }

    /// c1074 — the Web Slime `ai[1] == 150` gate is server-only:
    /// `if (Main.netMode != 1 && Main.rand.Next(120) == 0)`
    /// (`NPC.cs:61511`). A client (netMode 1) must not consume the Next(120)
    /// draw at all; the server draws exactly one.
    #[test]
    fn c1074_web_slime_gate_draws_only_on_the_server() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players); // net_mode 0
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0;
        n.ai[1] = 150.0; // content row 150 = Web Slime (:61508)
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        let _ = mirror.next_max(120);
        assert_eq!(rng, mirror, "netMode 0 draws Next(120) (:61511)");
        let mut client = ctx_classic(&players);
        client.net_mode = 1;
        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0;
        n.ai[1] = 150.0;
        let mut rng = UnifiedRandom::new(42);
        let mirror = rng.clone();
        let _ = ai_001_slimes(&mut n, &w, &client, &mut rng);
        assert_eq!(rng, mirror, "netMode 1 skips the Next(120) entirely");
    }

    /// c1073 (`NPC.cs:61433`, `Collision.cs:492-588`,
    /// `DelegateMethods.cs:840-856`) — the ore slimes' under-player hover is
    /// gated by `Collision.CanHitWithCheck(this, Main.player[target],
    /// DelegateMethods.NotSolidOrPlatforms)`, not the plain `Collision.CanHit`
    /// of [`slime_can_hit`]. A wood-platform cell (tile 19: `tileSolid` +
    /// `tileSolidTop` + `TileID.Sets.Platforms` in the generated tables) in
    /// the line passes plain `CanHit` (the `tileSolidTop` `while` arm) but
    /// blocks the `NotSolidOrPlatforms` check (active solid/platform → false).
    #[test]
    fn c1073_ore_slime_hover_uses_can_hit_with_check_not_solid_or_platforms() {
        let mut w = air(); // 200 x 120, all air
        let i = w.index(10, 5);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 19,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let p = cand(192.0, 60.0); // centre tile (12, 5)
        // NPC box (80, 80, 16, 16) → centre tile (5, 5): the walk runs
        // row 5 and crosses the platform cell at column 10.
        assert!(
            slime_can_hit(&w, 80.0, 80.0, 16.0, 16.0, &p),
            "plain CanHit walks over the solid-top platform cell"
        );
        assert!(
            !slime_can_hit_with_check(&w, 80.0, 80.0, 16.0, 16.0, &p),
            "CanHitWithCheck(NotSolidOrPlatforms) stops on the platform"
        );
        // The delegate itself: active solid/platform false; flips to true
        // when the tile is inactive (`!active()`) or non-solid non-platform.
        let active_platform = w.tiles[i];
        assert!(!not_solid_or_platforms(&active_platform));
        let mut inactive_platform = active_platform;
        inactive_platform.flags &= !tr_core::tile::FLAG_ACTIVE;
        assert!(not_solid_or_platforms(&inactive_platform), "!active() passes");
        let mut non_solid = active_platform;
        // Tile 3 (the grass-blade plants row): `tileSolid[3] == false` and not
        // a platform (`TileID.Sets.Platforms`), unlike tile 2 (grass) which
        // IS `tileSolid` (`Main.cs` tileSolid init) — the old `kind = 2`
        // fixture picked a solid tile.
        non_solid.kind = 3;
        assert!(not_solid_or_platforms(&non_solid));
        // Clearing the platform restores the checked sight line.
        w.tiles[i] = tr_core::tile::Tile::default();
        assert!(slime_can_hit_with_check(&w, 80.0, 80.0, 16.0, 16.0, &p));
    }

    /// c10326/c10327/c10328/c10329/c10330/c10331 — `NPC.cs:61751-61761` +
    /// `AI_001_SetRainbowSlimeColor` (`:62444-62451`): every tick for type
    /// 244 the RainbowSlime writes `color = (Main.DiscoR, Main.DiscoG,
    /// Main.DiscoB, 100)` and `alpha = 175` from the live disco snapshot
    /// (`SlimeCtx::disco`), overwriting any stale tint.
    #[test]
    fn rainbow_slime_writes_disco_color_every_tick() {
        let w = day_world();
        let mut n = slime(NpcKind::RainbowSlime);
        n.color = [1, 2, 3, 4]; // stale tint: the arm must overwrite it
        let mut rng = UnifiedRandom::new(9);
        let mut ctx = ctx_classic(&[]);
        ctx.disco = [12, 34, 56];
        let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.color, [12, 34, 56, 100], "color = (DiscoR, DiscoG, DiscoB, 100)");
        assert_eq!(n.alpha, 175, "alpha = 175 (:62450)");
        // Next tick with a new disco triple: the write is per-tick.
        ctx.disco = [200, 100, 50];
        let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.color, [200, 100, 50, 100]);
        assert_eq!(n.alpha, 175);
    }

    /// A02-0009 (`NPC.cs:61411-61431`, `:61680-61692`, `:18209-18211`) —
    /// the item rows rebuild from the `ScaleStats` snapshot (`defDamage` /
    /// `defDefense` / `defLifeMax` = port `Npc::def_scaled`), not the Classic
    /// kind rows and not the live per-tick fields the rows themselves rewrite.
    /// An Expert blue slime (7 dmg / 2 def / 25 hp → 14 / 2 / 50) with ore
    /// item 364 gets damage 42 (not 21), defense 32, and the `lifeMax ==
    /// defLifeMax` gate fires ONCE (50 → 150 hp, box ×1.2, 28×21); the heart
    /// slime 29 doubles 50 → 100 and its defense is 6. A second tick changes
    /// nothing (no compounding ×3/×2 or +30/+4). The unscaled (Classic,
    /// `def_scaled == None`) fallback keeps the SetDefaults rows.
    #[test]
    fn a02_0009_item_slime_rows_use_scaled_def_stats() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);

        // Expert (`difficulty = 2`, hardMode off): the blue slime's rows are
        // 7/2/25 → the curves give damage 14, lifeMax 50, defense 2.
        let mut ore = slime(NpcKind::Slime);
        ore.apply_scale_stats(&w, Some(2.0), &[]);
        assert_eq!(ore.def_scaled, Some((14, 2, 50)), "ScaleStats snapshot");
        assert_eq!((ore.max_hp, ore.hp), (50, 50));
        ore.ai[1] = 364.0; // ore slime row
        ore.ai[0] = -50.0; // no hop this tick
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut ore, &w, &ctx, &mut rng);
        assert_eq!(ore.damage_override, Some(42), "defDamage 14 × 3 (:61412)");
        assert_eq!(ore.defense_override, Some(32), "defDefense 2 + 30 (:61411)");
        assert_eq!(ore.max_hp, 150, "defLifeMax 50 × 3 (:61431)");
        assert_eq!(ore.hp, 150, "full life × 3 (:61429)");
        assert_eq!(ore.scale, 1.0f32 * 1.2, "scale ×1.2 once (:61422)");
        assert_eq!(
            ore.size_override,
            Some((28.0, 21.0)),
            "24×18 ×1.2 int-truncated (:61423-61424)"
        );
        // Tick 2: the gate `lifeMax == defLifeMax` is false (150 != 50) and
        // the rows rebuild from the SAME snapshot — nothing compounds.
        let _ = ai_001_slimes(&mut ore, &w, &ctx, &mut rng);
        assert_eq!(ore.damage_override, Some(42), "no 9× damage");
        assert_eq!(ore.defense_override, Some(32), "no +60 defense");
        assert_eq!(ore.max_hp, 150, "no 9× life");
        assert_eq!(ore.scale, 1.0f32 * 1.2, "no 1.44 scale");

        // Heart slime 29: expert `defLifeMax` 50 → the gate fires (the old
        // Classic 25 base left a scaled 50 != 25 and skipped the row).
        let mut heart = slime(NpcKind::Slime);
        heart.apply_scale_stats(&w, Some(2.0), &[]);
        heart.ai[1] = 29.0;
        heart.ai[0] = -50.0;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut heart, &w, &ctx, &mut rng);
        assert_eq!(heart.defense_override, Some(6), "defDefense 2 + 4 (:61683)");
        assert_eq!(heart.max_hp, 100, "defLifeMax 50 × 2 (:61690)");
        assert_eq!(heart.hp, 100, "full life × 2 (:61688)");
        let _ = ai_001_slimes(&mut heart, &w, &ctx, &mut rng);
        assert_eq!(heart.max_hp, 100, "the ×2 lands once");

        // Classic (no ScaleStats): the SetDefaults fallback 7/2/25 stands.
        let mut classic = slime(NpcKind::Slime);
        assert_eq!(classic.def_scaled, None);
        classic.ai[1] = 364.0;
        classic.ai[0] = -50.0;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut classic, &w, &ctx, &mut rng);
        assert_eq!(classic.damage_override, Some(21), "7 × 3");
        assert_eq!(classic.defense_override, Some(32), "2 + 30");
        assert_eq!(classic.max_hp, 75, "25 × 3");
    }

    /// A02-0058 (`ItemID.cs:1088`, `NPC.cs:61730-61737`) —
    /// `ItemID.Sets.IsAVoiceChangeItem` includes 5534 (`GetRandomVoiceItem`
    /// case 13, `npc_ai_slime.rs:410`): a base slime carrying it gets the
    /// triple-HP row like 5484/5485/5499..5509; a non-member neighbour
    /// (5533) does not.
    #[test]
    fn a02_0058_voice_change_5534_triples_hp() {
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);

        let mut n = slime(NpcKind::Slime);
        n.ai[0] = -50.0;
        n.ai[1] = 5534.0;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
        assert_eq!(n.max_hp, 75, "defLifeMax 25 × 3 (:61736)");
        assert_eq!(n.hp, 75, "full life × 3 (:61734)");

        let mut control = slime(NpcKind::Slime);
        control.ai[0] = -50.0;
        control.ai[1] = 5484.0;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut control, &w, &ctx, &mut rng);
        assert_eq!((control.max_hp, control.hp), (75, 75), "5484 already in the set");

        let mut outsider = slime(NpcKind::Slime);
        outsider.ai[0] = -50.0;
        outsider.ai[1] = 5533.0;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut outsider, &w, &ctx, &mut rng);
        assert_eq!(
            (outsider.max_hp, outsider.hp),
            (25, 25),
            "5533 is not in ItemID.Sets.IsAVoiceChangeItem"
        );
    }

    /// A02-0117 (`NPC.cs:61459-61704`) — every content-slime arm writes its
    /// `_givenName` (`SpecialNPCName.*`) into `Npc::given_name`; the
    /// name-free rows (539 dart trap, 5484 voice item) leave it empty, and
    /// the conditional rows (3/751 only while `velocity.Y != 0`, 8 only in
    /// getGoodWorld, 1124 even on a net client) follow the C# conditions.
    #[test]
    fn a02_0117_content_slime_given_names() {
        let _lang = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let w = day_world();
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);
        let named: &[(i32, &str)] = &[
            (364, "SpecialNPCName.CobaltSlime"),
            (1104, "SpecialNPCName.PalladiumSlime"),
            (365, "SpecialNPCName.MythrilSlime"),
            (1105, "SpecialNPCName.OrichalcumSlime"),
            (366, "SpecialNPCName.AdamantiteSlime"),
            (1106, "SpecialNPCName.TitaniumSlime"),
            (2, "SpecialNPCName.DirtSlime"),
            (9, "SpecialNPCName.WoodSlime"),
            (3, "SpecialNPCName.StoneSlime"),
            (751, "SpecialNPCName.CloudSlime"),
            (150, "SpecialNPCName.WebSlime"),
            (3086, "SpecialNPCName.GraniteSlime"),
            (3081, "SpecialNPCName.MarbleSlime"),
            (147, "SpecialNPCName.SpikeSlime"),
            (8, "SpecialNPCName.TorchSlime"),
            (5395, "SpecialNPCName.PooSlime"),
            (1124, "SpecialNPCName.HiveSlime"),
            (1125, "SpecialNPCName.HoneySlime"),
            (314, "SpecialNPCName.HerbSlime"),
            (3736, "SpecialNPCName.BalloonSlime"),
            (3737, "SpecialNPCName.BalloonSlime"),
            (3738, "SpecialNPCName.BalloonSlime"),
            (1345, "SpecialNPCName.ConfettiSlime"),
            (1103, "SpecialNPCName.SlushSlime"),
            (593, "SpecialNPCName.SnowSlime"),
            (3347, "SpecialNPCName.FossilSlime"),
            (29, "SpecialNPCName.HeartSlime"),
            (3609, "SpecialNPCName.ConveyorSlime"),
            (174, "SpecialNPCName.HellSlime"),
        ];
        for &(item, key) in named {
            let mut n = slime(NpcKind::Slime);
            n.ai[0] = -50.0;
            n.ai[1] = item as f32;
            let mut gw = day_world();
            if item == 3 || item == 751 {
                n.vy = 1.5; // `velocity.Y != 0f` (:61495/:61503)
            }
            if item == 8 {
                gw.seeds = tr_core::seeds::SeedFlags::from(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
            }
            let mut rng = UnifiedRandom::new(7);
            let _ = ai_001_slimes(&mut n, &gw, &ctx, &mut rng);
            assert_eq!(n.given_name, crate::lang::text(key), "item {item} → {key}");
        }
        // 3/751 with velocity.Y == 0 fall through to `_ => {}`: no name.
        for item in [3, 751] {
            let mut n = slime(NpcKind::Slime);
            n.ai[0] = -50.0;
            n.ai[1] = item as f32;
            n.vy = 0.0;
            let mut rng = UnifiedRandom::new(7);
            let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
            assert!(n.given_name.is_empty(), "item {item} with vy == 0 sets no name");
        }
        // 8 outside getGoodWorld: the arm does not match at all.
        let mut torch = slime(NpcKind::Slime);
        torch.ai[0] = -50.0;
        torch.ai[1] = 8.0;
        let mut rng = UnifiedRandom::new(7);
        let _ = ai_001_slimes(&mut torch, &w, &ctx, &mut rng);
        assert!(torch.given_name.is_empty(), "item 8 outside getGoodWorld sets no name");
        // Name-free rows: 539 (dart trap) and 5484 (voice item).
        for item in [539, 5484] {
            let mut n = slime(NpcKind::Slime);
            n.ai[0] = -50.0;
            n.ai[1] = item as f32;
            let mut rng = UnifiedRandom::new(7);
            let _ = ai_001_slimes(&mut n, &w, &ctx, &mut rng);
            assert!(n.given_name.is_empty(), "item {item} has no _givenName row");
        }
        // 1124 on a net client: the name still lands (`:61565` is before the
        // `Main.netMode != 1` spawn gate), while the Next(60) draw is skipped.
        let mut client = ctx_classic(&players);
        client.net_mode = 1;
        let mut hive = slime(NpcKind::Slime);
        hive.ai[0] = -50.0;
        hive.ai[1] = 1124.0;
        let mut rng = UnifiedRandom::new(7);
        let mirror = rng.clone();
        let _ = ai_001_slimes(&mut hive, &w, &client, &mut rng);
        assert_eq!(hive.given_name, crate::lang::text("SpecialNPCName.HiveSlime"));
        assert_eq!(rng, mirror, "netMode 1 draws nothing for 1124");
    }

    /// A02-0118 (`NPC.cs:61713-61714`, `:62237`, `:62429`) — the Hell Slime
    /// (ai[1] == 174) resize rewrites width/height in place, so the SAME-tick
    /// grounded landing nudge probes SolidCollision with the rescaled 31x22
    /// box, not the stale 26x19 one. x = 164: after the +13/-15 shift the box
    /// spans [162, 193) — the new right edge overlaps the solid tile at
    /// column 12 (192..208); the stale 26-px box ends at 188 and does not.
    #[test]
    fn a02_0118_hell_slime_rescale_refreshes_same_tick_solid_collision_box() {
        let players = [cand(10000.0, 16.0)];
        let ctx = ctx_classic(&players);

        let mut gw = day_world();
        let ti = gw.index(12, 2);
        gw.tiles[ti] = tr_core::tile::Tile {
            kind: 1,
            ..Default::default()
        };
        gw.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut n = slime(NpcKind::LavaSlime);
        n.x = 164.0;
        n.y = 28.0;
        n.ai[1] = 174.0;
        n.ai[0] = -50.0;
        n.vx = 0.0;
        n.vy = 0.0;
        n.collide_y = true;
        n.old_vy = -4.0;
        n.facing = 1;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut n, &gw, &ctx, &mut rng);
        assert_eq!(n.size_override, Some((31.0, 22.0)), "26x19 × 1.2");
        // x: 164 + 26/2 = 177, then 177 - 31/2 = 162; the landing nudge
        // `x -= vx + direction` (:62237) fires only when SolidCollision hits.
        assert_eq!(n.x, 161.0, "the rescaled 31-px box overlaps column 12");

        // Control: without the tile the grounded nudge does not fire.
        let w = day_world();
        let mut clean = slime(NpcKind::LavaSlime);
        clean.x = 164.0;
        clean.y = 28.0;
        clean.ai[1] = 174.0;
        clean.ai[0] = -50.0;
        clean.vx = 0.0;
        clean.vy = 0.0;
        clean.collide_y = true;
        clean.old_vy = -4.0;
        clean.facing = 1;
        let mut rng = UnifiedRandom::new(42);
        let _ = ai_001_slimes(&mut clean, &w, &ctx, &mut rng);
        assert_eq!(clean.x, 162.0, "air: no SolidCollision hit, no nudge");
    }
}
