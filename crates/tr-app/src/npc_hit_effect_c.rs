//! `NPC.HitEffect` — the per-NPC gore/dust table, wave C (W4-f10): the
//! THIRD batch of `Gore.NewGore*` death sites in source order, starting
//! where the second batch's nominal ~40 ends (`NPC.cs:83196` onward).
//!
//! The pool itself is already ported (`tr_core::gore::GorePool::new_gore`,
//! S1-E-4; the `GoreID.Sets` tables in `tr_core::gore_id`); this module is
//! the per-NPC spawn table the pool feeds. The death-batch dispatch is LIVE:
//! `hit_effect_c` is called from `world_sim/npcs.rs::death_hit_effect_dispatch`
//! (and the cultist despawn path), and `hit_half_gore_bodies` from the
//! hit-dust replay. Only the `StrikeNPC_Inner` call-site pair
//! (`NPC.cs:82474`/`:82480`) and the AI-arm `HitEffect()` calls remain the
//! wiring wave (`npc_hit_effect_a.rs` precedent).
//!
//! ## Claim boundary (the pushed-claims probe)
//!
//! * wave A (`W4-d55`, `ec78d152`): the FIRST 30 sites, `NPC.cs:82662-82957`
//!   (the party-hat rows, the 686/594 bursts, daybreak, 668 Deerclops, the
//!   636 Empress first gore). PUSHED.
//! * wave B (`W4-e5-gore-sites-2`): the SECOND ~40 sites, `NPC.cs:82958-83229`
//!   (the 636 tail, 657/658-660/667, the DD2 goblin/bomber/javelinst rows and
//!   the 551 Betsy NON-flipped branch). Nominal range; no pushed commits at
//!   probe time.
//! * wave C (THIS module, `W4-f10-gore-sites-3`): sites 1-561,
//!   `NPC.cs:83196-86604` — the 551 Betsy FLIPPED branch, the DD2 kobold/drakin/
//!   wither-beast/wyvern/skeleton/ogre/dark-mage rows, the 578 lightning bug,
//!   the blood-moon sea monsters (620/619/618), the pillars/martian/cultist/
//!   sharkron/eclipse/golem families and the 121 Slimer tail (site 561).
//!   The later waves' `:86816-91091` port (sites 562-1441) was the f5-claimed
//!   OVERRUN and was DELETED per f5's research/111 §8 re-census (f5 `b68eac29`,
//!   g60 §12.8 drop-hunks) — f5's `npc_hit_effect_d.rs` owns that window.
//! * `W4-g16` (projectile) / `W4-g17` (world) own the non-NPC files.
//!
//! ## Scope — this batch (source order, death halves only)
//!
//! | sites | C# lines | arm |
//! | --- | --- | --- |
//! | 71-80 | `:83232-83241` | the 551 Betsy FLIPPED branch (`spriteDirection == -1`) |
//! | 81-85 | `:83262-83267` | the 572/573 DD2 Kobold Walker death (5 gores) |
//! | 86-90 | `:83287-83292` | the 574/575 DD2 Kobold Flyer death (5 gores) |
//! | 91-95 | `:83311-83315` | the 570/571 DD2 Drakin death (5 gores, per-tier base) |
//! | 96-100 | `:83333-83337` | the 568/569 DD2 Wither Beast death (5 gores) |
//! | 101-107 | `:83364-83370` | the 558/559/560 DD2 Wyvern death (7 gores, per-tier base) |
//! | 108-110 | `:83388-83395` | the 566/567 DD2 Skeleton death: head + the first two coin-gates |
//! | 111-114 | `:83399-83411` | the 566/567 DD2 Skeleton death: the remaining four coin-gates |
//! | 115-120 | `:83432-83439` | the 576/577 DD2 Ogre FLIPPED death (6 gores, Next(5) type gate + π rotations) |
//! | 121-126 | `:83443-83448` | the 576/577 DD2 Ogre NON-flipped death (6 gores, Next(5) type gate) |
//! | 127-132 | `:83468-83473` | the 564/565 DD2 Dark Mage death: the first six gores (base 1009 ladder) |
//! | 133-137 | `:83474-83478` | the 564/565 DD2 Dark Mage death: the +6/+10/+7/+8/+9 tail |
//! | 138-141 | `:83496-83499` | the 578 DD2 Lightning Bug death (4 gores 999/998/998/997) |
//! | 142-145 | `:83524-83527` | the 620 Goblin Shark death (4 gores, base 1183 ladder, 150-dust burst) |
//! | 146-149 | `:83552-83555` | the 619 Blood Squid death (4 gores, base 1179 ladder, 150-dust fadeIn burst) |
//! | 150-155 | `:83580-83585` | the 618 Blood Nautilus death: the first six gores (base 1172, 200-dust burst) |
//! | 156-161 | `:83586-83591` | the 618 Blood Nautilus death: the +4/+4/+5/+5/+6/+6 tail |
//! | 162-165 | `:83636-83639` | the 541 Sand Elemental death (4 gores 960/961/963/962, tinted 60-dust burst) |
//! | 166-168 | `:83691-83693` | the 546 Tumbleweed death (3 gores 964/965/966, tinted 40-dust + 20 type-54 burst) |
//! | 169-174 | `:83713-83718` | the 437 Cultist Tablet `dmg == 9999` burst (6 gores 728-733, RotatedByRandom velocity) |
//! | 175-177 | `:83786-83787` | the 513-515 Tomb Crawler death (1 gore each, type-513+822, alpha copy) |
//! | 178-180 | `:83805-83806` | the 510-512 Dune Splicer death (1 gore each, type-510+819, alpha copy) |
//! | 181-183 | `:83824-83825` | the 621-623 Blood Eel death (1 gore each, type-621+1187, alpha copy, type-5 dust) |
//! | 184-188 | `:83828-83866` | the 518/416 Solar Spearman/Drakomire Rider death (5 gores, gated type-6 dust) |
//! | 189-194 | `:83901-83906` | the 419 Solar Solenian death (6 gores, gated type-6 dust) |
//! | 195-197 | `:83928` | the 412-414 Solar Crawltipede death (1 gore each, type-412+828) |
//! | 198-201 | `:83961-83964` | the 415 Solar Flare death (4 gores at Center, vel x0.8/x0.9) |
//! | 202-207 | `:84000-84005` | the 417 Solar Sroller death: the first six gores (837/838x3/839x2) |
//! | 208-209 | `:84006-84007` | the 417 Solar Sroller death: the 840/840 tail |
//! | 210-214 | `:84040-84044` | the 418 Solar Corite death (5 gores at Center, vel x0.8/x0.9) - KEPT OUT of the dispatch: `npc_death_dust::lane_covers` excludes 388/418 as `style74_death_feed`'s (`world_sim/npcs.rs`, W7 lane12 B2) |
//! | 215-217 | `:84133-84135` | the 426 Nebula Floater death (3 gores, SelectRandom dust + NPC-428 spawn seam) |
//! | 218-221 | `:84187-84190` | the 427 Nebula Soldier death (4 gores at Center, vel x0.8/x0.9) |
//! | 222-226 | `:84226-84230` | the 429 Nebula Predictor death (5 gores, projectile-578 spawn seam) |
//! | 227-233 | `:84310-84316` | the 425 Nebula Beast death (7 gores, gated type-229 dust) |
//! | 234-235 | `:84342-84343` | the 428 Nebula Brain death (2 gores, vel x0.8, Next(2) type-229/240 dust) |
//! | 236-240 | `:84379-84383` | the 424 Vortex Soldier death (5 gores, gated type-242 dust) |
//! | 241-243 | `:84416-84418` | the 423 Vortex Hornet death (3 gores at Center, vel x0.8/x0.9) |
//! | 244-246 | `:84451-84453` | the 421 Vortex Larva death (3 gores at Center, vel x0.8/x0.9) |
//! | 247-249 | `:84486-84488` | the 420 Vortex Rider death (3 gores at Center, vel x0.8/x0.9) |
//! | 250-252 | `:84585-84587` | the 409 Stardust Spider death (3 gores at Center, vel x0.8/x0.9) |
//! | 253-258 | `:84643-84648` | the 407 Stardust Cell death (6 gores, Next(3)!=0 type-17 dust gate) |
//! | 259-263 | `:84749-84753` | the 411 Stardust Soldier death (5 gores, Next(2)-gated type-229 dust) |
//! | 264-274 | `:84760-84769` | the 491 Flying Dutchman death: the head block (2 fixed + 3x3 loop gores) |
//! | 275-284 | `:84770-84777` | the 491 Flying Dutchman death: the RandomVector2 fan, iterations -1/0 |
//! | 285-289 | `:84770-84777` | the 491 Flying Dutchman death: the RandomVector2 fan, iteration 1 |
//! | 290-293 | `:84778-84782` | the 491 Flying Dutchman death: the 855 loop (2x2 gores) |
//! | 294-302 | `:84783-84788` | the 491 Flying Dutchman death: the 854/853/856 loop (3x3 gores) |
//! | 303-312 | `:84789-84796` | the 491 Flying Dutchman death: the 861/862 scatter burst, gores 0-9 |
//! | 313-322 | `:84789-84796` | the 491 Flying Dutchman death: the 861/862 scatter burst, gores 10-19 |
//! | 323-332 | `:84789-84796` | the 491 Flying Dutchman death: the 861/862 scatter burst, gores 20-29 |
//! | 333-342 | `:84829-84835` | the 492 Flying Dutchman (cannon) death: 7-dust type-31 burst + 10-gore Next(61,64) scatter |
//! | 343-348 | `:84838-84895` | the 524-527 Desert Ghoul (normal/corrupt/crimson/hallow) death (6 gores, per-tier base) |
//! | 349-352 | `:84918-84921` | the 528-529 Desert Lamia (light/dark) death (4 gores, per-tier head) |
//! | 353-357 | `:84939-84943` | the 530/531 Desert Scorpion death (5 gores 883-887, alpha-100 type-250 dust) |
//! | 358-361 | `:84961-84964` | the 532 Desert Beast death (4 gores 888-891, alpha-100 type-5 dust) |
//! | 362-366 | `:85006-85010` | the 460 Butcher death (5 gores 643/645/644/646/646) |
//! | 367-371 | `:85028-85032` | the 477 Mothron death (5 gores 687-691, type-237 dust) |
//! | 372-374 | `:85050-85052` | the 479 Mothron Spawn death (3 gores 681-683, type-237 dust) |
//! | 375-378 | `:85071-85074` | the 478 Mothron Egg death (4 gores, Next(2) dust + Next(3) type draws) |
//! | 379-383 | `:85092-85096` | the 466 Psycho death (5 gores 656/657/659/658/658) |
//! | 384-388 | `:85114-85118` | the 468 DrManFly death (5 gores 662/663/663/664/664) |
//! | 389-393 | `:85136-85140` | the 469 ThePossessed death (5 gores 665/666/666/667/667) |
//! | 394-398 | `:85158-85162` | the 463 Nailhead death (5 gores 653/654/654/655/655) |
//! | 399-403 | `:85180-85184` | the 461 CreatureFromTheDeep death (5 gores 647/648/648/649/649) |
//! | 404-408 | `:85202-85206` | the 462 Fritz death (5 gores 650/651/651/652/652) |
//! | 409-411 | `:85224-85226` | the 379/438 Cultist Archer/Devote death (3 gores 900/901/901) |
//! | 412-418+ | `:85254-85264` | the 439 Cultist Boss death (Next(1,4) bone loop + 4 fixed gores 902/903/901/901) |
//! | 419-421+ | `:85267-85285` | the 440 Cultist Boss Clone death (10-dust type-16 burst + Next(1,4) bone loop) |
//! | 422-424+ | `:85287-85315` | the 454-459 Cultist Dragon death (10-dust type-16 burst + Next(1,4) bone loop) |
//! | 425-428 | `:85334-85337` | the 372/373 Sharkron death (4 gores at Center, vel x0.8/x0.8/x0.9/x1) |
//! | 429-434 | `:85384-85389` | the 370 Duke Fishron death (6 gores, direction-spread anchors) |
//! | 435-438 | `:85407-85410` | the 381 BrainScrambler death (4 gores 587/590/588/589, type-227 dust) |
//! | 439-441 | `:85428-85430` | the 382/390 RayGunner/ScutlixRider death (3 gores 591/592/593) |
//! | 442-444 | `:85448-85450` | the 383 MartianOfficer death (3 gores 594/595/596) |
//! | 445-447 | `:85488-85490` | the 385 GrayGrunt death (3 gores 597/598/599, type-227 dust) |
//! | 448-450 | `:85508-85510` | the 386 MartianEngineer death (3 gores 600/601/602) |
//! | 451-453 | `:85531-85533` | the 387 MartianTurret death (3 gores 603/603/604, type-226 scale-0.5 dust) |
//! | 454-458 | `:85554-85558` | the 520 MartianWalker death (5 gores 851/852/848/849/850, +80 Y tail) |
//! | 459-461 | `:85576-85578` | the 389 GigaZapper death (3 gores 904/905/906, type-227 dust) |
//! | 462-463 | `:85609-85610` | the 388 MartianDrone death (2 gores 605/606, ai[0]==3 rotation-vector velocity) - KEPT OUT of the dispatch: `npc_death_dust::lane_covers` excludes 388/418 as `style74_death_feed`'s (`world_sim/npcs.rs`, W7 lane12 B2) |
//! | 464-465 | `:85641-85642` | the 399 MartianProbe death (2 gores 898/899, same rotation-vector shape) |
//! | 466-468 | `:85660-85662` | the 391 Scutlix death (3 gores 607/608/609, width/2 X offset) |
//! | 469-476 | `:85686-85699` | the 392/393/394/395 Martian Saucer family death (395 core 6 gores, 393/394 one each; 392 none) |
//! | 477-480 | `:85720-85723` | the 482 GraniteGolem death (4 gores 718-721; 483 in gate but none) |
//! | 481-484 | `:85742-85745` | the 631 RockGolem death (4 gores 1210-1213, type-1 dust) |
//! | 485-489+ | `:85849-85855` | the party Blue Slime (type 1, ai[1]==1345) confetti: Next(276,283) loop (5 living / 15 dead) |
//! | 490-494 | `:85925-85929` | the 305-314 Scarecrow death (5 gores 441-445, type-194 scale-1.1 dust) |
//! | 495-503 | `:85949` | the 327 Pumpking death (9-gore loop 476-484, vel x0, type-189 scale-1.1 dust) |
//! | 504-508 | `:85976-85980` | the 345 IceQueen death (5 gores 513/514/514/515/516, vel x0) |
//! | 509-515 | `:85970` | the 325 MourningWood death (7-gore loop 469-475, vel x0, type-191 scale-1.1 dust) |
//! | 516-524 | `:85999-86003` | the 344 Everscream death (two loops: 508-512 then 509-512, vel x0, type-196 dust) |
//! | 525 | `:86056` | the 302 SlimeMasked death (1 gore 440, type-192 gray alpha-100 dust) |
//! | 526-531 | `:86083-86088` | the 245 Golem body death: the 6 random-position 368/370 gores |
//! | 532-538 | `:86089-86095` | the 245 Golem body death: the fixed tail 360/361/362/363/364/367/366 |
//! | 539-545 | `:86099-86105` | the 249 GolemHeadFree death (4 random 368/370 + fixed 365/363/362) |
//! | 546-548 | `:86109-86111` | the 247/248 Golem fist death (3 gores 369/371/370) |
//! | 549 | `:86176` | the 243 IceGolem death (1 gore 359, 200-dust type-161 burst) |
//! | 550 | `:86158` | the 225 UmbrellaSlime death (1 gore 314, blue alpha-100 type-4 dust) |
//! | 551-552 | `:86249-86253` | the 604 LadyBug death (2 Next(2)-gated gores 1148/1149) |
//! | 553-554 | `:86273-86277` | the 669 Stinkbug death (2 Next(2)-gated gores 1275/1276) |
//! | 555-556 | `:86388-86389` | the 359 Snail hit/death (2 gores 547/548 EVERY hit; dust death-only) |
//! | 557-558 | `:86409-86410` | the 360 GlowingSnail hit/death (2 gores 549/550, same shape) |
//! | 559 | `:86430` | the 655 MagmaSnail hit/death (1 gore 1256, same shape) |
//! | 560 | `:86453` | the 154 IceTortoise death (1 gore 180, type-67 vel-scaled dust) |
//! | 561 | `:86577` | the 121 Slimer death (1 gore 94 + alpha copy, NPC-81 spawn seam; 81 spawns babies, no gore) |
//!
//! The hit (`life > 0`) halves are dmg-scaled dust loops (no gore) and
//! they ride the g62 strike lane (`npc_hit_dust`); the two NON-life-gated
//! arms (the party confetti and the snail gores) now emit their bodies on
//! that lane too (W7 lane12 B4), so only the dmg-scaled dust loops remain
//! the strike lane's.
//!
//! ## RNG contract (the death-batch `UpdateNpcs` stream)
//!
//! In C# `HitEffect` runs inside `StrikeNPC_Inner` (the call at
//! `NPC.cs:82480`, `StrikeNPC_Inner` at `:82218`, `HitEffect` at `:82647`)
//! under the strike caller's `Main.rand` swap (the projectile/melee update's
//! stage), NOT the NPC pass's — the `npc_ai_style37.rs::probe_launch_on_hit`
//! note. The port's LIVE wiring is the batched-death dispatch
//! (`world_sim/npcs.rs::death_hit_effect_dispatch`), which hands
//! `RngKey::UpdateNpcs` in: the death-pass stream swap is the documented
//! S1-E-21c deviation (same as the death-cue/dust draws). The strike-path
//! claim stays deferred to the wiring wave. Every draw below hits the
//! caller's stream in C# order:
//!
//! * 551 Betsy death: the 20-dust type-5 loop first (each `NewDust`'s 6
//!   default-block draws + the type-5 tweak, `Dust.cs:153-252`, pool-side),
//!   then the 10 gores draw ONLY the `NewGore` kicks (2 each, `Gore.cs:1401-1402`,
//!   pool-side) — the types/anchors are data, no arm-level draw.
//!
//! The dust loops run through `DustPool::new_dust` (S1-E-1) on the SAME
//! stream, so a cull refusal or a pressure-band gate consumes exactly the
//! C#'s draws (the pool owns them). The post-spawn writes land on the
//! returned slot, the sentinel included — the C# writes `Main.gore[600]`
//! too (the `npc_ai_style56.rs` precedent).
//!
//! ## Documented drops / stand-ins (this wave)
//!
//! * `!this.active` gate (`:82652`): the caller's — the fn runs on an
//!   active NPC (the strike/death path's own check).
//! * The `this.type` axis rides an explicit `npc_type` parameter (the
//!   wave-A `HitEffectInputs` / `Style39Type` precedent — the DD2/blood-moon
//!   kinds have no `NpcKind` rows yet).
//! * The 551 Betsy NON-flipped branch (`:83217-83229`, `spriteDirection != -1`)
//!   is wave B's; this module ports ONLY the flipped (`== -1`) branch and
//!   gates on `sprite_dir == -1`. The shared 20-dust death loop is ported
//!   here; the merge keeps ONE copy (keep-one).
//! * `DD2Event.CheckProgress` (`:83202`) is a hit-half (`life > 0`) event
//!   seam — the wiring wave's, no draw here.
//! * `netMode` guards: single-player port (the `netMode != 1` arms run,
//!   the `== 2` arms drop), the pool's own convention.
//!
//! See docs/ANALYSIS.md "The NPC HitEffect gore table (W4-f10, wave C)".

use crate::npc::{Npc, NpcKind};
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// `Entity.Center` (`Entity.cs:50-60`) — `(pos.X + width/2f, pos.Y + height/2f)`.
fn center(npc: &Npc) -> Vec2 {
    let (w, h) = npc.size();
    Vec2::new(npc.x + w / 2.0, npc.y + h / 2.0)
}

/// `Entity.Right` (`Entity.cs:74-84`) — `(pos.X + width, pos.Y + height/2f)`.
fn right_x(npc: &Npc) -> f32 {
    let (w, _) = npc.size();
    npc.x + w
}

/// `Entity.Top` (`Entity.cs:86-96`) — `(pos.X + width/2f, pos.Y)`.
fn top(npc: &Npc) -> Vec2 {
    let (w, _) = npc.size();
    Vec2::new(npc.x + w / 2.0, npc.y)
}

/// `Utils.SelectRandom<T>` (`Utils.cs:2620-2623`) — `choices[Next(len)]`.
fn select_random(rng: &mut UnifiedRandom, choices: &[i32]) -> i32 {
    choices[rng.next_max(choices.len() as i32) as usize]
}

/// `Utils.RandomVector2(Main.rand, min, max)` (`Utils.cs:2591-2594`): TWO
/// `NextDouble` draws, X then Y, each `(max-min)*NextDouble + min`.
fn random_vector2(rng: &mut UnifiedRandom, min: f32, max: f32) -> Vec2 {
    let x = (max - min) * rng.next_double() as f32 + min;
    let y = (max - min) * rng.next_double() as f32 + min;
    Vec2::new(x, y)
}

/// The side-effects the wiring caller owes (the roster seams this module
/// cannot reach — the wave-A `HitEffectOutcome` precedent).
#[derive(Default)]
pub struct HitEffectOutcomeC {
    /// The 426 Nebula Floater's brain-spawn seam (`NPC.cs:84136-84150`):
    /// when `CountNPCS(428) + CountNPCS(427) + CountNPCS(426)*3 < 20`, spawn
    /// 3 NPC-428s at Center with velocity
    /// `-UnitY.RotatedByRandom(2π) * Next(3,6) - UnitY*2`. `Some((cx,cy))` =
    /// the caller resolves the count gate + the spawns; the per-spawn
    /// RotatedByRandom/Next draws ride the wiring wave's roster pass.
    pub nebula_brain_spawn: Option<(f32, f32)>,
    /// The 429 Nebula Predictor's projectile-spawn seam (`NPC.cs:84231-84276`):
    /// a tile-scan loop (up to 100 tries, two `Next` draws per try) around
    /// the target player's tile that spawns ONE projectile-578 at a valid
    /// cell. `Some((cx,cy))` = the NPC Center the scan anchors on; the
    /// target-player read, the tile probes and the per-try draws are the
    /// wiring wave's (the roster/projectile seams).
    pub nebula_predictor_shot: Option<(f32, f32)>,
    /// The 491 Flying Dutchman's projectile-spawn seam (`NPC.cs:84808-84816`):
    /// 4 projectile-594s at Center, each velocity
    /// `RotatedBy((num191<2 ? +1 : -1) * (π/8 + π/4*NextFloat), (0, -NextFloat*0.5 - 0.5)) * 6`.
    /// `Some((cx,cy))` = the Center; the per-spawn NextFloat draws + the
    /// projectile spawns are the wiring wave's.
    pub dutchman_death_shots: Option<(f32, f32)>,
    /// The 121 Slimer's NPC-81 spawn seam (`NPC.cs:86569-86583`): on death
    /// the Slimer spawns one CorruptSlime (81) at `(pos.X + width/2,
    /// pos.Y + height)` with `SetDefaults(-2)` and the parent's velocity.
    /// `Some((x,y))` = the spawn anchor; the NPC spawn + the netUpdate are
    /// the wiring wave's. The 81 CorruptSlime's own baby-spawn seam
    /// (`:86584-86601`, scale>=1) is [`Self::corrupt_slime_spawn`] (no gore).
    pub slimer_spawn: Option<(f32, f32)>,
    /// The 81 CorruptSlime's baby-slime spawn seam (`NPC.cs:86584-86601`): on
    /// death, when `scale >= 1`, `Main.rand.Next(2)+2` type-1 slimes spawn at
    /// `(pos.X + width/2, pos.Y + height)`, each with
    /// `velocity.X = vx*3 + Next(-10,10)*0.1 + i*direction*0.3`,
    /// `velocity.Y = vy - (Next(0,10)*0.1 + i)` and `ai[1] = i`.
    /// `Some((x,y))` = the spawn anchor (both coords truncate, the width
    /// halved as an INTEGER, like `slimer_spawn`); the consumer
    /// (`world_sim/npcs.rs`, `apply_hit_effect_outcome_c`) runs the count
    /// draw, the per-child Next draws, the `SetDefaults(-1)` Slimeling
    /// spawns and the netUpdate. No gore (unlike the 121).
    pub corrupt_slime_spawn: Option<(f32, f32)>,
    /// The 16 slime's `Next(2)+2` Baby Slime spawn seam (`NPC.cs:85871-85888`):
    /// on death (`life <= 0`; single-player `netMode != 1`), `Next(2)+2`
    /// type-1 children with `SetDefaults(-5)` (`SlimeVariant::Baby`, base
    /// type 1) spawn at `((int)(pos.X + width/2), (int)(pos.Y + height))` with
    /// velocity `(vx*2 + Next(-20,20)*0.1 + i*direction*0.3,
    /// vy - (Next(0,10)*0.1 + i))` and `ai[0] = -1000*Next(3)`. `Some((x,y))`
    /// = the truncated bottom-centre anchor; the consumer
    /// (`world_sim/npcs.rs`, `apply_hit_effect_outcome_c`) runs the count
    /// draw, the per-child NewNPC roll + velocity/ai draws and the spawns.
    pub slime_child_spawn: Option<(f32, f32)>,
    /// The 405 Stardust Cell Big's 406 split seam (`NPC.cs:84536-84559`): on
    /// death (`life <= 0`), when `netMode != 1` (single-player runs), the
    /// count `CountNPCS(406) + CountNPCS(405)` picks 4/3/2/1 spawns of NPC
    /// 406 (Stardust Cell Small) at `((int)Center.X, (int)Bottom.Y)`, each
    /// with velocity `UnitY.RotatedByRandom(2π) * (3f + NextFloat() * 4f)`
    /// (TWO NextDouble then ONE NextFloat per spawn). `Some((x,y))` = the
    /// truncated `(int)Center.X, (int)Bottom.Y` anchor; the count gate, the
    /// per-spawn draws and the spawns are the consumer's
    /// (`world_sim/npcs.rs`, `apply_hit_effect_outcome_c`).
    pub stardust_cell_split: Option<(f32, f32)>,
    /// The DD2 Kobold death tracked-loop stops (`NPC.cs:83256-83257` for
    /// 572/573: `localAI[0]`/`localAI[1]`; `:83281` for 574/575:
    /// `localAI[2]`). Each set slot is a
    /// `SlotId::from_float(npc.local_ai[i])` the consumer stops
    /// (`SoundEngine.GetActiveSound(...)?.Stop()`; draws nothing).
    pub stop_local_ai_sounds: [bool; 3],
    /// The 246 GolemHead detach seam (`NPC.cs:86068-86074`): on death
    /// (`life <= 0`, `Main.netMode != 1`), `NewNPC(GetSpawnSource_NPCHurt(),
    /// (int)Center.X, (int)position.Y + height, 249, whoAmI)` spawns the free
    /// head 249 at the attached head's bottom-centre. The consumer
    /// (`world_sim/npcs.rs`, `apply_hit_effect_outcome_c`) gates on
    /// `!client`, pays the NewNPC getGoodWorld roll and pushes the 249.
    pub golem_head_free_spawn: bool,
}

/// `Utils.RotatedBy` (`Utils.cs:1744-1753`), centre default (0,0): the
/// cos/sin are FLOAT casts of the double radians, the products float.
fn rotated_by(v: Vec2, radians: f64) -> Vec2 {
    let num = radians.cos() as f32;
    let num2 = radians.sin() as f32;
    Vec2::new(v.x * num - v.y * num2, v.x * num2 + v.y * num)
}

/// `Utils.RotatedByRandom` (`Utils.cs:1777-1780`): TWO `NextDouble` draws
/// (`NextDouble()*max - NextDouble()*max`), then `RotatedBy`. The draws hit
/// the caller's stream (`RngKey::UpdateNpcs` on the death batch) in that order.
fn rotated_by_random(v: Vec2, max_radians: f64, rng: &mut UnifiedRandom) -> Vec2 {
    let a = rng.next_double() * max_radians;
    let b = rng.next_double() * max_radians;
    rotated_by(v, a - b)
}

/// The death-half dust loop shared by the DD2 rows (`NPC.cs` per-arm
/// `for (… < 20f) Dust.NewDust(position, width, height, Type, hitDirection, -1f)`).
/// `count` is the flat death count; the hit (`life > 0`) half's dmg-scaled
/// bound is the wiring wave's. The pool owns every draw.
fn death_dust_loop(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    dust_type: i32,
    hit_direction: f32,
    count: i32,
) {
    // The death-dust lanes already paid this kind's C# burst; the gore lane
    // must not re-draw it (the wave-D keep-one gate). The gore bodies stay.
    if crate::npc_death_dust::dust_lane_owns(npc.kind.cs_id() as i32) {
        return;
    }
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..count {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, dust_type, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
    }
}

/// The 551 Betsy FLIPPED death branch (`NPC.cs:83232-83241`, sites 71-80):
/// the 10 body gores when `spriteDirection == -1`. The types/anchors are
/// data; each spawn draws only the `NewGore` kicks (pool-side). The shared
/// 20-dust type-5 death loop (`:83213-83216`) runs FIRST (the C# order).
fn betsy_flipped_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    // `:83213-83216` — the 20-dust type-5 death burst (shared with the
    // non-flipped branch; keep-one at merge).
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    // `:83232-83241` — the flipped anchors, velocity = base.velocity,
    // scale = this.scale.
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos + Vec2::new(176.0, 54.0), vel, 1079, s); // :83232
    gore.new_gore(rng, world, pos + Vec2::new(158.0, 90.0), vel, 1080, s); // :83233
    gore.new_gore(rng, world, pos + Vec2::new(128.0, 94.0), vel, 1080, s); // :83234
    gore.new_gore(rng, world, pos + Vec2::new(0.0, 0.0), vel, 1081, s); // :83235
    gore.new_gore(rng, world, pos + Vec2::new(60.0, 12.0), vel, 1082, s); // :83236
    gore.new_gore(rng, world, pos + Vec2::new(88.0, 18.0), vel, 1083, s); // :83237
    gore.new_gore(rng, world, pos + Vec2::new(86.0, 26.0), vel, 1084, s); // :83238
    gore.new_gore(rng, world, pos + Vec2::new(40.0, 16.0), vel, 1085, s); // :83239
    gore.new_gore(rng, world, pos + Vec2::new(20.0, 10.0), vel, 1085, s); // :83240
    gore.new_gore(rng, world, pos + Vec2::new(142.0, 36.0), vel, 1086, s); // :83241
}

/// The 572/573 DD2 Kobold Walker death (`NPC.cs:83258-83267`, sites 81-85):
/// the 20-dust type-5 burst, then 5 gores 993/996/995/994/994 at
/// `Center - (10,10)` (+0/+20/+20/+34/+34 Y). The two tracked-sound stops
/// (`:83256-83257`, `localAI[0]`/`localAI[1]`) draw NO random numbers and are
/// returned as [`HitEffectOutcomeC::stop_local_ai_sounds`] (stops 0/1).
fn kobold_walker_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    // `:83262` — vector6 = Center - (10,10).
    let v6 = center(npc) - Vec2::new(10.0, 10.0);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, v6, vel, 993, s); // :83263
    gore.new_gore(rng, world, Vec2::new(v6.x, v6.y + 20.0), vel, 996, s); // :83264
    gore.new_gore(rng, world, Vec2::new(v6.x, v6.y + 20.0), vel, 995, s); // :83265
    gore.new_gore(rng, world, Vec2::new(v6.x, v6.y + 34.0), vel, 994, s); // :83266
    gore.new_gore(rng, world, Vec2::new(v6.x, v6.y + 34.0), vel, 994, s); // :83267
}

/// The 574/575 DD2 Kobold Flyer death (`NPC.cs:83282-83292`, sites 86-90):
/// the 20-dust type-5 burst, then 5 gores 1050/1051/1052/1053/1054 at
/// `Center - (30,10)` (+10/+30/+30/+0/+0 Y). The tracked-sound stop
/// (`:83281`, `localAI[2]`) draws no random numbers and is returned as
/// [`HitEffectOutcomeC::stop_local_ai_sounds`] (stop 2).
fn kobold_flyer_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    // `:83286-83287` — num61 = 1050; vector7 = Center - (30,10).
    let v7 = center(npc) - Vec2::new(30.0, 10.0);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, Vec2::new(v7.x, v7.y + 10.0), vel, 1050, s); // :83288
    gore.new_gore(rng, world, Vec2::new(v7.x, v7.y + 30.0), vel, 1051, s); // :83289
    gore.new_gore(rng, world, Vec2::new(v7.x, v7.y + 30.0), vel, 1052, s); // :83290
    gore.new_gore(rng, world, Vec2::new(v7.x, v7.y), vel, 1053, s); // :83291
    gore.new_gore(rng, world, Vec2::new(v7.x, v7.y), vel, 1054, s); // :83292
}

/// The 570/571 DD2 Drakin death (`NPC.cs:83306-83315`, sites 91-95): the
/// 20-dust type-5 burst, then 5 gores at the per-tier base
/// (`num61 = type == 570 ? 1075 : 979`, `:83310`) with the type order
/// `num61 / +2 / +2 / +3 / +1` at the +0/+20/+20/+20/+34 Y ladder.
fn drakin_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    // `:83310` — the per-tier base.
    let num61 = if npc_type == 570 { 1075 } else { 979 };
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num61, s); // :83311
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num61 + 2, s); // :83312
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num61 + 2, s); // :83313
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num61 + 3, s); // :83314
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, num61 + 1, s); // :83315
}

/// The 568/569 DD2 Wither Beast death (`NPC.cs:83328-83337`, sites 96-100):
/// the 20-dust type-5 burst, then the 5 fixed gores 1020/1021/1023/1022/1022
/// at the +0/+20/+20/+34/+34 Y ladder (the type order is NOT a base+offset
/// ladder — 1023 precedes the 1022 pair, `:83335-83337`).
fn wither_beast_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 1020, s); // :83333
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 1021, s); // :83334
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 1023, s); // :83335
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 1022, s); // :83336
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 1022, s); // :83337
}

/// The 558/559/560 DD2 Wyvern death (`NPC.cs:83351-83370`, sites 101-107):
/// the 20-dust type-5 burst, then 7 gores at the per-tier base
/// (`num66`: 558→974, 559→1040, 560→1045, `:83355-83363`) with the type
/// order `+2 / base / base / +4 / +1 / +3 / +3` at the +0/+10/+10/+10/+24/+24/+24
/// Y ladder.
fn wyvern_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    // `:83355-83363` — the per-tier base (two independent ifs, not else-if).
    let mut num66 = 974;
    if npc_type == 559 {
        num66 = 1040;
    }
    if npc_type == 560 {
        num66 = 1045;
    }
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num66 + 2, s); // :83364
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, num66, s); // :83365
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, num66, s); // :83366
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, num66 + 4, s); // :83367
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 24.0), vel, num66 + 1, s); // :83368
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 24.0), vel, num66 + 3, s); // :83369
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 24.0), vel, num66 + 3, s); // :83370
}

/// The 566/567 DD2 Skeleton death (`NPC.cs:83384-83412`, sites 108-114):
/// the 20-dust type-236 burst, the 970 head, then SIX independent
/// `Main.rand.Next(2) == 0` coin-gates (972/972/973/973/971/971). Each gate
/// draws its `Next(2)` BEFORE the conditional spawn — a refused gate still
/// consumes the draw. Sites 108-114 (the head + all six gates).
fn skeleton_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    // `:83384-83387` — the dust is type 236 (NOT 5).
    death_dust_loop(npc, dust, dust_ctx, rng, world, 236, hit_direction, 20);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 970, s); // :83388
    // `:83389-83392` — gate 1: Next(2) then the conditional 972.
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 972, s); // :83391
    }
    // `:83393-83396` — gate 2: Next(2) then the conditional 972.
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 972, s); // :83395
    }
    // `:83397-83400` — gate 3: Next(2) then the conditional 973.
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 973, s); // :83399
    }
    // `:83401-83404` — gate 4: Next(2) then the conditional 973.
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 973, s); // :83403
    }
    // `:83405-83408` — gate 5: Next(2) then the conditional 971 at +34.
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 971, s); // :83407
    }
    // `:83409-83412` — gate 6: Next(2) then the conditional 971 at +34.
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 971, s); // :83411
    }
}

/// The 576/577 DD2 Ogre FLIPPED death (`NPC.cs:83430-83439`, sites 115-120):
/// the 20-dust type-273 burst, then the 6 flipped gores. The head type is
/// `1005 + (Next(5) == 0 ? 1 : 0)` (`:83432`, the draw rides the strike
/// stream BEFORE the spawn); gores 1001 (`:83434`) and 1002 (`:83436`) get
/// `rotation = π` post-writes on the returned slot (sentinel included).
/// The non-flipped branch (`:83441-83449`) is the NEXT batch.
fn ogre_flipped_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    // `:83426-83429` — the dust is type 273.
    death_dust_loop(npc, dust, dust_ctx, rng, world, 273, hit_direction, 20);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:83432` — the head's Next(5) type gate draws first.
    let head = 1005 + if rng.next_max(5) == 0 { 1 } else { 0 };
    gore.new_gore(rng, world, pos, vel, head, s);
    gore.new_gore(rng, world, pos + Vec2::new(18.0, 28.0), vel, 1000, s); // :83433
    // `:83434-83435` — the 1001 gore, rotation = π on the slot.
    let num71 = gore.new_gore(rng, world, pos + Vec2::new(-40.0, 70.0), vel, 1001, s);
    gore.slot_mut(num71).rotation = std::f32::consts::PI;
    // `:83436-83437` — the 1002 gore, rotation = π on the slot.
    let num71 = gore.new_gore(rng, world, pos + Vec2::new(4.0, 28.0), vel, 1002, s);
    gore.slot_mut(num71).rotation = std::f32::consts::PI;
    gore.new_gore(rng, world, pos + Vec2::new(36.0, 90.0), vel, 1003, s); // :83438
    gore.new_gore(rng, world, pos + Vec2::new(32.0, 90.0), vel, 1004, s); // :83439
}

/// The 576/577 DD2 Ogre NON-flipped death (`NPC.cs:83441-83449`, sites
/// 121-126): the 20-dust type-273 burst, then the 6 non-flipped gores. The
/// head type is `1005 + (Next(5) == 0 ? 1 : 0)` (`:83443`); unlike the
/// flipped branch, the 1001/1002 gores get NO rotation write here.
fn ogre_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 273, hit_direction, 20);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:83443` — the head's Next(5) type gate draws first.
    let head = 1005 + if rng.next_max(5) == 0 { 1 } else { 0 };
    gore.new_gore(rng, world, pos + Vec2::new(48.0, 0.0), vel, head, s);
    gore.new_gore(rng, world, pos + Vec2::new(22.0, 28.0), vel, 1000, s); // :83444
    gore.new_gore(rng, world, pos + Vec2::new(48.0, 70.0), vel, 1001, s); // :83445
    gore.new_gore(rng, world, pos + Vec2::new(4.0, 28.0), vel, 1002, s); // :83446
    gore.new_gore(rng, world, pos + Vec2::new(36.0, 90.0), vel, 1003, s); // :83447
    gore.new_gore(rng, world, pos + Vec2::new(32.0, 90.0), vel, 1004, s); // :83448
}

/// The 564/565 DD2 Dark Mage death (`NPC.cs:83463-83478`, sites 127-137):
/// the 20-dust type-5 burst, then 11 gores at base `num74 = 1009`
/// (`:83467`). The type order is `base/+1/+2/+3/+4/+5/+6/+10/+7/+8/+9`
/// (the +10 = 1019 gore precedes the +7/+8/+9 trio, `:83475-83478`) at the
/// Y ladder +0/+15/+15/+15/+35/+35/+35/+35/+25/+25/+25, the +4 gore shifted
/// -20 in X (`:83472`).
fn dark_mage_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    // `:83467` — num74 = 1009.
    let num74 = 1009;
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num74, s); // :83468
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 15.0), vel, num74 + 1, s); // :83469
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 15.0), vel, num74 + 2, s); // :83470
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 15.0), vel, num74 + 3, s); // :83471
    gore.new_gore(rng, world, Vec2::new(pos.x - 20.0, pos.y + 35.0), vel, num74 + 4, s); // :83472
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 35.0), vel, num74 + 5, s); // :83473
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 35.0), vel, num74 + 6, s); // :83474
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 35.0), vel, num74 + 10, s); // :83475
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 25.0), vel, num74 + 7, s); // :83476
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 25.0), vel, num74 + 8, s); // :83477
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 25.0), vel, num74 + 9, s); // :83478
}

/// The 578 DD2 Lightning Bug death (`NPC.cs:83492-83499`, sites 138-141):
/// the 20-dust type-5 burst, then the 4 gores 999/998/998/997 at the
/// +0/+10/+10/+10 Y ladder (the 999 head at position, the rest at +10).
fn lightning_bug_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 999, s); // :83496
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, 998, s); // :83497
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, 998, s); // :83498
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, 997, s); // :83499
}

/// The 620 Goblin Shark death (`NPC.cs:83516-83527`, sites 142-145): the
/// 150-dust `NewDustDirect` type-5 burst (velocity ×2.5, scale = 1.7 — the
/// post-writes draw nothing), then 4 gores at base `num79 = 1183`
/// (`:83523`) with the type order `base/+2/+3/+1` at the +0/+20/+20/+34 Y
/// ladder. The dust runs through `new_dust_direct` (the C# `NewDustDirect`,
/// `Dust.cs:65-73`) on the strike stream.
fn goblin_shark_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83516-83522` — the 150-dust direct burst.
    for _ in 0..150 {
        let idx = dust.new_dust_direct(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.5;
        d.scale = 1.7;
    }
    // `:83523` — num79 = 1183.
    let num79 = 1183;
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num79, s); // :83524
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num79 + 2, s); // :83525
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num79 + 3, s); // :83526
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, num79 + 1, s); // :83527
}

/// The 619 Blood Squid death (`NPC.cs:83544-83555`, sites 146-149): the
/// 150-dust `NewDustDirect` type-5 burst (velocity ×2.5, fadeIn = 1.7 — the
/// post-writes draw nothing), then 4 gores at base `num82 = 1179`
/// (`:83551`) with the type order `base/+2/+3/+1` at the +0/+20/+20/+34 Y
/// ladder. Same shape as the Goblin Shark, but the dust post-write is
/// `fadeIn` (not `scale`) and the base is 1179.
fn blood_squid_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83544-83550` — the 150-dust direct burst (fadeIn, not scale).
    for _ in 0..150 {
        let idx = dust.new_dust_direct(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.5;
        d.fade_in = 1.7;
    }
    // `:83551` — num82 = 1179.
    let num82 = 1179;
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num82, s); // :83552
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num82 + 2, s); // :83553
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num82 + 3, s); // :83554
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, num82 + 1, s); // :83555
}

/// The 618 Blood Nautilus death (`NPC.cs:83572-83591`, sites 150-161): the
/// 200-dust `NewDustDirect` type-5 burst (velocity ×2.5, scale = 2.5 — the
/// DEATH scale; the hit half uses 2.0, `:83567`), then 12 gores at base
/// `num85 = 1172` (`:83579`). The first two type pairs alternate the
/// `Right.X - 30` anchor with `position`; the rest sit at `position`.
/// Sites 150-161 (all twelve gores).
fn blood_nautilus_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83572-83578` — the 200-dust direct burst (death scale 2.5).
    for _ in 0..200 {
        let idx = dust.new_dust_direct(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.5;
        d.scale = 2.5;
    }
    // `:83579` — num85 = 1172.
    let num85 = 1172;
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    let rx = right_x(npc) - 30.0;
    gore.new_gore(rng, world, Vec2::new(rx, npc.y), vel, num85, s); // :83580
    gore.new_gore(rng, world, pos, vel, num85, s); // :83581
    gore.new_gore(rng, world, Vec2::new(rx, npc.y), vel, num85 + 1, s); // :83582
    gore.new_gore(rng, world, pos, vel, num85 + 1, s); // :83583
    gore.new_gore(rng, world, pos, vel, num85 + 2, s); // :83584
    gore.new_gore(rng, world, pos, vel, num85 + 3, s); // :83585
    gore.new_gore(rng, world, pos, vel, num85 + 4, s); // :83586
    gore.new_gore(rng, world, pos, vel, num85 + 4, s); // :83587
    gore.new_gore(rng, world, pos, vel, num85 + 5, s); // :83588
    gore.new_gore(rng, world, pos, vel, num85 + 5, s); // :83589
    gore.new_gore(rng, world, pos, vel, num85 + 6, s); // :83590
    gore.new_gore(rng, world, pos, vel, num85 + 6, s); // :83591
}

/// The 541 Sand Elemental death (`NPC.cs:83619-83639`, sites 162-165): the
/// 30-iteration burst, each spawning TWO type-268 dusts tinted
/// `new Color(222,108,48) * 0.7f` with noGravity, scale 1.5, fadeIn 0.7,
/// velocity ×3 (the post-writes draw nothing), then the 4 gores
/// 960/961/963/962 at the +0/+20/+20/+40 Y ladder (the 963 precedes the
/// 962, `:83638-83639`). The tint rides the XNA `Color * float` truncation
/// (`ui::color::mul`): (155,75,33,178).
fn sand_elemental_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    _hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83596` — the tint `new Color(222,108,48) * 0.7f` (alpha 255 * 0.7).
    let t = crate::ui::color::mul([222, 108, 48, 255], 0.7);
    let tint = Color::new(t[0], t[1], t[2], t[3]);
    // `:83619-83635` — 30 iterations x 2 type-268 dusts. The C# NewDust
    // here passes NO hitDirection (the 4-arg overload, SpeedX/Y default 0).
    for _ in 0..30 {
        for _ in 0..2 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 268, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.color = tint;
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 0.7;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 960, s); // :83636
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 961, s); // :83637
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 963, s); // :83638
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 40.0), vel, 962, s); // :83639
}

/// The 546 Tumbleweed death (`NPC.cs:83667-83693`, sites 166-168): the
/// 20-iteration burst, each spawning TWO type-268 dusts tinted
/// `new Color(150,108,78) * 0.7f` (noGravity, scale 1.5, fadeIn 0.7,
/// velocity ×3), then a 20-dust type-54 burst (alpha 50, scale 1.5,
/// velocity ×2, noGravity), then the 3 gores 964/965/966 at the +0/+20/+20
/// Y ladder. The tint rides the XNA truncation: (105,75,54,178).
fn tumbleweed_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    _hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83644` — the tint `new Color(150,108,78) * 0.7f`.
    let t = crate::ui::color::mul([150, 108, 78, 255], 0.7);
    let tint = Color::new(t[0], t[1], t[2], t[3]);
    // `:83667-83683` — 20 iterations x 2 type-268 dusts (4-arg NewDust).
    for _ in 0..20 {
        for _ in 0..2 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 268, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.color = tint;
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 0.7;
            d.velocity *= 3.0;
        }
    }
    // `:83684-83690` — the 20-dust type-54 burst (alpha 50, scale 1.5).
    for _ in 0..20 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 54, 0.0, 0.0, 50,
            Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.no_gravity = true;
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 964, s); // :83691
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 965, s); // :83692
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 966, s); // :83693
}

/// The 437 Cultist Tablet `dmg == 9999` burst (`NPC.cs:83713-83718`, sites
/// 169-174): 6 gores 728-733 at `Center - (10,10)`, each with velocity
/// `Vector2.UnitY.RotatedByRandom(2π) * 5f`. The `RotatedByRandom` draws TWO
/// `NextDouble` per gore BEFORE the spawn's kicks; the types are the loop
/// index (no type draw). Gated on `dmg == 9999.0` (the C# exact-double
/// compare) — NOT a `life <= 0` gate.
fn cultist_tablet_burst(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let anchor = center(npc) - Vec2::new(10.0, 10.0);
    for num94 in 0..6 {
        // `:83717` — UnitY.RotatedByRandom(2π) * 5 (two NextDouble draws).
        let vel = rotated_by_random(Vec2::new(0.0, 1.0), 6.2831854820251465, rng) * 5.0;
        gore.new_gore(rng, world, anchor, vel, 728 + num94, 1.0);
    }
}

/// The 513-515 Tomb Crawler death (`NPC.cs:83782-83787`, sites 175-177):
/// the 50-dust type-250 burst (SpeedY -2, alpha/color/scale from the NPC),
/// then ONE gore of type `this.type - 513 + 822` at position with
/// `Main.gore[num].alpha = this.alpha` post-write. The three segments
/// (513/514/515) map to gores 822/823/824.
///
/// `this.color` stand-in: the worm kinds set NO color in `SetDefaults`
/// (`NPC.cs:8566` (`this.color = default`), so the dust color is
/// `Color::default()` (all-zero); the port's `Npc` carries `alpha` but no
/// color field (the wave-A `HitEffectInputs` stand-in convention).
fn tomb_crawler_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    let alpha = npc.alpha as i32;
    // `:83782-83785` — the 50-dust type-250 burst (SpeedY -2).
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 250, hit_direction, -2.0, alpha,
            Color::default(), npc.scale,
        );
    }
    // `:83771-83788` — the single gore + the alpha copy.
    let ty = npc_type - 513 + 822;
    let idx = gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), ty, 1.0);
    gore.slot_mut(idx).alpha = alpha;
}

/// The 510-512 Dune Splicer death (`NPC.cs:83801-83806`, sites 178-180):
/// the 50-dust type-250 burst (SpeedY -2), then ONE gore of type
/// `this.type - 510 + 819` with the alpha copy. The three segments
/// (510/511/512) map to gores 819/820/821. Same shape as the Tomb Crawler,
/// different base/type offset.
fn dune_splicer_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    let alpha = npc.alpha as i32;
    // `:83801-83804` — the 50-dust type-250 burst (SpeedY -2).
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 250, hit_direction, -2.0, alpha,
            Color::default(), npc.scale,
        );
    }
    // `:83790-83807` — the single gore + the alpha copy.
    let ty = npc_type - 510 + 819;
    let idx = gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), ty, 1.0);
    gore.slot_mut(idx).alpha = alpha;
}

/// The 621-623 Blood Eel death (`NPC.cs:83820-83825`, sites 181-183): the
/// 50-dust type-5 burst (SpeedY -2, alpha/color/scale from the NPC), then
/// ONE gore of type `this.type - 621 + 1187` with the alpha copy. The three
/// segments (621/622/623) map to gores 1187/1188/1189. Same shape as the
/// other worm arms, but the dust is type 5 (not 250). The 621-623 family
/// sets `alpha = 255` in SetDefaults (`NPC.cs:17012`), carried by `npc.alpha`.
fn blood_eel_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    let alpha = npc.alpha as i32;
    // `:83820-83823` — the 50-dust type-5 burst (SpeedY -2).
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, hit_direction, -2.0, alpha,
            Color::default(), npc.scale,
        );
    }
    // `:83809-83826` — the single gore + the alpha copy.
    let ty = npc_type - 621 + 1187;
    let idx = gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), ty, 1.0);
    gore.slot_mut(idx).alpha = alpha;
}

/// The 518/416 Solar Spearman / Drakomire Rider death (`NPC.cs:83848-83865`,
/// sites 184-188): the 20-iteration burst, each a type-241 dust then a
/// `Main.rand.Next(3) == 0`-gated type-6 dust (noGravity, scale 1.5,
/// fadeIn 1, velocity ×3); then the 5 gores 844/845/847/835/836 at the
/// +0/+20/+20/+20/+20 Y ladder. The death gate is `Next(3)` (the hit half
/// uses `Next(4)`, `:83835`).
fn solar_spearman_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83848-83860` — 20 iterations: type-241 dust + the Next(3)-gated type-6.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        // `:83851` — the death gate is Next(3) == 0 (draws before the spawn).
        if rng.next_max(3) == 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 844, s); // :83861
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 845, s); // :83862
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 847, s); // :83863
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 835, s); // :83864
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 836, s); // :83865
}

/// The 419 Solar Solenian death (`NPC.cs:83888-83906`, sites 189-194): the
/// 20-iteration burst (type-241 dust + `Next(3) == 0`-gated type-6 dust,
/// same as the Spearman), then the 6 gores 844/845/846/846/847/847 at the
/// +0/+20/+20/+20/+20/+20 Y ladder.
fn solar_solenian_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83888-83900` — 20 iterations: type-241 + the Next(3)-gated type-6.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        if rng.next_max(3) == 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 844, s); // :83901
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 845, s); // :83902
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 846, s); // :83903
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 846, s); // :83904
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 847, s); // :83905
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 847, s); // :83906
}

/// The 412-414 Solar Crawltipede death (`NPC.cs:83920-83928`, sites
/// 195-197): the 6-dust type-241 burst (SpeedX `2.5*hitDirection`, SpeedY
/// -2.5) then the 2-dust type-6 burst (alpha 100, Color.Transparent, scale
/// 2), then ONE gore of type `this.type - 412 + 828` (412/413/414 ->
/// 828/829/830). No alpha copy here (unlike the worm arms).
fn solar_crawltipede_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83920-83923` — the 6-dust type-241 burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 6) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    // `:83924-83927` — the 2-dust type-6 burst (alpha 100, transparent, scale 2).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 2) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 6, 2.5 * hit_direction, -2.5, 100,
            Color::TRANSPARENT, 2.0,
        );
    }
    // `:83928` — the single gore (no alpha copy).
    let ty = npc_type - 412 + 828;
    gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), ty, 1.0);
}

/// The 415 Solar Flare death (`NPC.cs:83951-83964`, sites 198-201): the
/// 40-iteration burst, each a type-241 dust AND an UNGATED type-6 dust
/// (noGravity, scale 1.5, fadeIn 1, velocity ×3 — no Next gate here), then
/// the 4 gores 831/832/833/834 at Center with velocity ×0.8 (831/832) and
/// ×0.9 (833/834). Scale defaults to 1 (the 3-arg NewGore).
fn solar_flare_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83951-83960` — 40 iterations: type-241 + ungated type-6.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 40) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.scale = 1.5;
        d.fade_in = 1.0;
        d.velocity *= 3.0;
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 831, 1.0); // :83961
    gore.new_gore(rng, world, c, vel * 0.8, 832, 1.0); // :83962
    gore.new_gore(rng, world, c, vel * 0.9, 833, 1.0); // :83963
    gore.new_gore(rng, world, c, vel * 0.9, 834, 1.0); // :83964
}

/// The 417 Solar Sroller death (`NPC.cs:83987-84007`, sites 202-209): the
/// 30-iteration burst (type-241 dust + `Next(2) == 0`-gated type-6 dust),
/// then the 8 gores 837/838/838/838/839/839/840/840 at the +0/+20/+38 Y
/// ladder. Sites 202-209 (all eight gores).
fn solar_sroller_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83987-83999` — 30 iterations: type-241 + the Next(2)-gated type-6.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        if rng.next_max(2) == 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 837, s); // :84000
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 838, s); // :84001
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 838, s); // :84002
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 838, s); // :84003
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 839, s); // :84004
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 839, s); // :84005
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 38.0), vel, 840, s); // :84006
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 38.0), vel, 840, s); // :84007
}

/// The 418 Solar Corite death (`NPC.cs:84030-84044`, sites 210-214): the
/// 20-iteration burst (type-241 dust + UNGATED type-6 dust, noGravity,
/// scale 1.5, fadeIn 1, velocity ×3), then the 5 gores 841/842/842/843/843
/// at Center with velocity ×0.8 (841/842/842) and ×0.9 (843/843). Scale
/// defaults to 1. Same shape as the Solar Flare, different types/counts.
/// Dispatched by `world_sim/npcs.rs::style74_death_feed` (the W4-c12 arm),
/// NOT by `hit_effect_c` - keep-one (W7 lane12 B2).
fn solar_corite_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84030-84039` — 20 iterations: type-241 + ungated type-6.
    for _ in 0..20 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.scale = 1.5;
        d.fade_in = 1.0;
        d.velocity *= 3.0;
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 841, 1.0); // :84040
    gore.new_gore(rng, world, c, vel * 0.8, 842, 1.0); // :84041
    gore.new_gore(rng, world, c, vel * 0.8, 842, 1.0); // :84042
    gore.new_gore(rng, world, c, vel * 0.9, 843, 1.0); // :84043
    gore.new_gore(rng, world, c, vel * 0.9, 843, 1.0); // :84044
}

/// The 426 Nebula Floater death (`NPC.cs:84118-84151`, sites 215-217): the
/// 20-dust type-241 burst, then the 30-dust `SelectRandom(229,240,161)`
/// burst (noGravity, scale `1.25 + NextFloat`, fadeIn 0.25, velocity ×2,
/// noLight), then the 3 gores 799/800/801 at Top/Center/Center with
/// velocity ×0.7/×0.8/×0.9. The NPC-428 brain-spawn seam
/// (`:84136-84150`) is RETURNED ([`HitEffectOutcomeC::nebula_brain_spawn`])
/// — the roster count gate + the per-spawn draws are the wiring wave's.
fn nebula_floater_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    outcome: &mut HitEffectOutcomeC,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84118-84121` — the 20-dust type-241 burst.
    death_dust_loop(npc, dust, dust_ctx, rng, world, 241, hit_direction, 20);
    // `:84122-84132` — the 30-dust SelectRandom(229,240,161) burst.
    for _ in 0..30 {
        let ty = select_random(rng, &[229, 240, 161]);
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.scale = 1.25 + rng.next_float();
        d.fade_in = 0.25;
        d.velocity *= 2.0;
        d.no_light = true;
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, top(npc), vel * 0.7, 799, 1.0); // :84133
    gore.new_gore(rng, world, center(npc), vel * 0.8, 800, 1.0); // :84134
    gore.new_gore(rng, world, center(npc), vel * 0.9, 801, 1.0); // :84135
    // `:84136-84150` — the brain-spawn seam (netMode != 1, single-player
    // runs); the count gate + the spawns are the caller's.
    let c = center(npc);
    outcome.nebula_brain_spawn = Some((c.x, c.y));
}

/// The 427 Nebula Soldier death (`NPC.cs:84172-84190`, sites 218-221): the
/// 10-dust type-241 burst, then the 20-dust `SelectRandom(229,229,240)`
/// burst (noGravity, scale `1.25 + NextFloat`, fadeIn 0.25, velocity ×3,
/// noLight), then the 4 gores 802/803/804/805 at Center with velocity
/// ×0.8/×0.9/×0.9/×0.8. No spawn seam here.
fn nebula_soldier_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84172-84175` — the 10-dust type-241 burst.
    death_dust_loop(npc, dust, dust_ctx, rng, world, 241, hit_direction, 10);
    // `:84176-84186` — the 20-dust SelectRandom(229,229,240) burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        let ty = select_random(rng, &[229, 229, 240]);
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.scale = 1.25 + rng.next_float();
        d.fade_in = 0.25;
        d.velocity *= 3.0;
        d.no_light = true;
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 802, 1.0); // :84187
    gore.new_gore(rng, world, c, vel * 0.9, 803, 1.0); // :84188
    gore.new_gore(rng, world, c, vel * 0.9, 804, 1.0); // :84189
    gore.new_gore(rng, world, c, vel * 0.8, 805, 1.0); // :84190
}

/// The 429 Nebula Predictor death (`NPC.cs:84213-84276`, sites 222-226):
/// the 20-iteration burst (type-241 dust + `Next(3) == 0`-gated type-229
/// dust, noGravity, scale 1.5, fadeIn 1, velocity ×3), then the 5 gores
/// 808/809/809/810/810 at the +0/+20/+20/+34/+34 Y ladder. The
/// projectile-578 tile-scan spawn seam (`:84231-84276`) is RETURNED
/// ([`HitEffectOutcomeC::nebula_predictor_shot`]) — the target-player read,
/// the tile probes and the per-try `Next` draws are the wiring wave's.
fn nebula_predictor_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    outcome: &mut HitEffectOutcomeC,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84213-84225` — 20 iterations: type-241 + the Next(3)-gated type-229.
    for _ in 0..20 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        if rng.next_max(3) == 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 229, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 808, s); // :84226
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 809, s); // :84227
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 809, s); // :84228
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 810, s); // :84229
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 810, s); // :84230
    // `:84231-84276` — the projectile-spawn seam (netMode != 1, single-player
    // runs); the scan + the spawn are the caller's.
    let c = center(npc);
    outcome.nebula_predictor_shot = Some((c.x, c.y));
}

/// The 425 Nebula Beast death (`NPC.cs:84297-84316`, sites 227-233): the
/// 20-iteration burst (type-241 dust + `Next(3) == 0`-gated type-229 dust,
/// noGravity, scale 1.5, fadeIn 1, velocity ×3), then the 7 gores
/// 796/797/798/809/809/810/810 — 796 at position, 797 at Center, 798/809/809
/// at +20 Y, 810/810 at +34 Y.
fn nebula_beast_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84297-84309` — 20 iterations: type-241 + the Next(3)-gated type-229.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        if rng.next_max(3) == 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 229, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 796, s); // :84310
    gore.new_gore(rng, world, center(npc), vel, 797, s); // :84311
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 798, s); // :84312
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 809, s); // :84313
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 809, s); // :84314
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 810, s); // :84315
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 810, s); // :84316
}

/// The 428 Nebula Brain death (`NPC.cs:84330-84343`, sites 234-235): the
/// 10-iteration burst, each a type-241 dust then a `Next(2) == 0` ? type-229
/// : type-240 dust (the gate picks the type, both branches spawn), then the
/// 2 gores 806/807 at position with velocity ×0.8. Scale defaults to 1.
fn nebula_brain_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84330-84341` — 10 iterations: type-241 + the Next(2)-picked 229/240.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 10) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 241, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        // `:84333-84340` — the gate picks the type; both branches spawn.
        let ty = if rng.next_max(2) == 0 { 229 } else { 240 };
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy) * 0.8;
    gore.new_gore(rng, world, pos, vel, 806, 1.0); // :84342
    gore.new_gore(rng, world, pos, vel, 807, 1.0); // :84343
}

/// The Vortex death dust burst shared by the 424/423/421/420 arms
/// (`NPC.cs:84366-84377` et al.): `count` iterations, each a type-249 dust
/// then a type-242 dust (noGravity, scale 1.5, fadeIn 1, velocity ×3). When
/// `gate` is `Some(n)` the type-242 spawn is `Next(n) == 0`-gated (the draw
/// still fires); when `None` it is ungated. The 424 arm gates `Next(3)`;
/// the 423/421/420 death halves are ungated.
fn vortex_death_dust(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    count: i32,
    gate: Option<i32>,
) {
    // The death-dust lanes already paid this kind's C# burst; the gore lane
    // must not re-draw it (the wave-D keep-one gate). The gore bodies stay.
    if crate::npc_death_dust::dust_lane_owns(npc.kind.cs_id() as i32) {
        return;
    }
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..count {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 249, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let take = match gate {
            Some(n) => rng.next_max(n) == 0,
            None => true,
        };
        if take {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 242, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
}

/// The 424 Vortex Soldier death (`NPC.cs:84366-84383`, sites 236-240): the
/// 20-iteration type-249 + `Next(3) == 0`-gated type-242 burst, then the 5
/// gores 793/794/794/795/795 at the +0/+20/+20/+34/+34 Y ladder.
fn vortex_soldier_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    vortex_death_dust(npc, dust, dust_ctx, rng, world, hit_direction, 20, Some(3));
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 793, s); // :84379
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 794, s); // :84380
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 794, s); // :84381
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 795, s); // :84382
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 795, s); // :84383
}

/// The 423 Vortex Hornet death (`NPC.cs:84406-84418`, sites 241-243): the
/// 20-iteration UNGATED type-249 + type-242 burst, then the 3 gores
/// 790/791/792 at Center with velocity ×0.8/×0.8/×0.9. Scale defaults to 1.
fn vortex_hornet_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    vortex_death_dust(npc, dust, dust_ctx, rng, world, hit_direction, 20, None);
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 790, 1.0); // :84416
    gore.new_gore(rng, world, c, vel * 0.8, 791, 1.0); // :84417
    gore.new_gore(rng, world, c, vel * 0.9, 792, 1.0); // :84418
}

/// The 421 Vortex Larva death (`NPC.cs:84441-84453`, sites 244-246): the
/// 10-iteration UNGATED type-249 + type-242 burst, then the 3 gores
/// 785/786/787 at Center with velocity ×0.8/×0.8/×0.9. Same shape as the
/// Hornet, 10 iterations and different types.
fn vortex_larva_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    vortex_death_dust(npc, dust, dust_ctx, rng, world, hit_direction, 10, None);
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 785, 1.0); // :84451
    gore.new_gore(rng, world, c, vel * 0.8, 786, 1.0); // :84452
    gore.new_gore(rng, world, c, vel * 0.9, 787, 1.0); // :84453
}

/// The 420 Vortex Rider death (`NPC.cs:84476-84488`, sites 247-249): the
/// 10-iteration UNGATED type-249 + type-242 burst, then the 3 gores
/// 782/783/784 at Center with velocity ×0.8/×0.8/×0.9. Same shape as the
/// Larva, different types.
fn vortex_rider_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    vortex_death_dust(npc, dust, dust_ctx, rng, world, hit_direction, 10, None);
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 782, 1.0); // :84486
    gore.new_gore(rng, world, c, vel * 0.8, 783, 1.0); // :84487
    gore.new_gore(rng, world, c, vel * 0.9, 784, 1.0); // :84488
}

/// The 409 Stardust Spider death (`NPC.cs:84561-84589`, sites 250-252): the
/// 20-iteration UNGATED type-17 + type-229 burst (the 229 gets noGravity,
/// velocity ×3 — NO scale/fadeIn writes here), then the 3 gores 775/776/777
/// at Center with velocity ×0.8/×0.8/×0.9. Scale defaults to 1.
fn stardust_spider_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84577-84584` — 20 iterations: type-17 + ungated type-229.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 17, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 229, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 775, 1.0); // :84585
    gore.new_gore(rng, world, c, vel * 0.8, 776, 1.0); // :84586
    gore.new_gore(rng, world, c, vel * 0.9, 777, 1.0); // :84587
}

/// The 407 Stardust Cell death (`NPC.cs:84616-84650`, sites 253-258): the
/// 20-iteration burst, each a `Next(3) != 0`-gated type-17 dust (the INVERSE
/// gate — the draw fires, the spawn is skipped on 0) then an UNGATED
/// type-229 dust (noGravity, velocity ×3); then the 6 gores 778/779 at Top
/// (vel ×0.8) and 780/781/780/781 at Center (vel ×0.9). Scale defaults to 1.
fn stardust_cell_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84632-84642` — 20 iterations: the Next(3)!=0-gated type-17 + ungated 229.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        // `:84634` — the INVERSE gate: spawn when Next(3) != 0.
        if rng.next_max(3) != 0 {
            dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 17, hit_direction, -1.0, 0,
                Color::default(), 1.0,
            );
        }
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 229, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
    }
    let t = top(npc);
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, t, vel * 0.8, 778, 1.0); // :84643
    gore.new_gore(rng, world, t, vel * 0.8, 779, 1.0); // :84644
    gore.new_gore(rng, world, c, vel * 0.9, 780, 1.0); // :84645
    gore.new_gore(rng, world, c, vel * 0.9, 781, 1.0); // :84646
    gore.new_gore(rng, world, c, vel * 0.9, 780, 1.0); // :84647
    gore.new_gore(rng, world, c, vel * 0.9, 781, 1.0); // :84648
}

/// The 405/406 Stardust Cell DEATH half (`NPC.cs:84515-84559`): the
/// 60-iteration type-229 ring. Each iteration draws the DEAD `vector16`
/// (`NextDouble` then `Next(24, 41)` — computed, never read), spawns a
/// type-229 dust in the `width / 4` CENTRE box (INTEGER division, doubled),
/// re-anchors `position = Center + Normalize(pos - Center) * num170 * scale -
/// (4, 4)`, sets the velocity (`vector17 * len * 2f` for i < 30, else
/// `2f * vector17 * Next(45, 91) / 10f`), `noGravity = true` and
/// `scale = 0.7f` (NO NextFloat draw here, unlike the live ring). Then the
/// 405 split seam: `if (type == 405 && Main.netMode != 1)` returns the
/// `(int)Center.X, (int)Bottom.Y` anchor for the consumer; the 406 small
/// cell has no spawn. The live ring (`life > 0`) stays in `npc_hit_dust`.
fn stardust_cell_death_ring(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    outcome: &mut HitEffectOutcomeC,
) {
    let (w, h) = npc.size();
    let c = center(npc);
    let scale = npc.scale;
    let num170 = w as i32 / 4; // `:84519` — INTEGER width / 4
    for i in 0..60u32 {
        // `:84520` — the dead vector16: NextDouble then Next(24, 41).
        let _ = rng.next_double();
        let _ = rng.next_range(24, 41);
        let idx = dust.new_dust(
            rng, dust_ctx, world,
            Vec2::new(c.x - num170 as f32, c.y - num170 as f32),
            num170 * 2, num170 * 2, 229, 0.0, 0.0, 0, Color::default(), 1.0,
        ); // `:84521`
        let d = dust.slot_mut(idx);
        // `:84523-84524` — XNA `Vector2.Normalize(dust.position - Center)`
        // (unguarded: a zero offset gives NaN, like the live ring), then
        // `Center + vector17 * num170 * scale - new Vector2(4f)`.
        let off = Vec2::new(d.position.x - c.x, d.position.y - c.y);
        let sq = off.x * off.x + off.y * off.y;
        let inv = 1.0f32 / ((sq as f64).sqrt() as f32);
        let n = off * inv;
        d.position = Vec2::new(
            c.x + n.x * num170 as f32 * scale - 4.0,
            c.y + n.y * num170 as f32 * scale - 4.0,
        );
        if i < 30 {
            // `:84527` — vector17 * dust.velocity.Length() * 2f.
            let vlen = d.velocity.length();
            d.velocity = n * vlen * 2.0;
        } else {
            // `:84531` — 2f * vector17 * Next(45, 91) / 10f (C# order).
            d.velocity = (n * 2.0) * rng.next_range(45, 91) as f32 / 10.0;
        }
        d.no_gravity = true; // `:84533`
        d.scale = 0.7; // `:84534`
    }
    // `:84536-84558` — `type == 405 && Main.netMode != 1` (single-player
    // runs): the count gate + the per-spawn draws are the consumer's.
    if npc_type == 405 {
        outcome.stardust_cell_split = Some((c.x as i32 as f32, (npc.y + h) as i32 as f32));
    }
}

/// The 411 Stardust Soldier death (`NPC.cs:84724-84755`, sites
/// 259-263): the 20-iteration burst (type-17 dust + `Next(2) == 0`-gated
/// type-229 dust, noGravity only — no velocity/scale write), then the 5
/// gores 772/773/773/774/774 at the +0/+20/+20/+34/+34 Y ladder.
fn stardust_soldier_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84740-84748` — 20 iterations: type-17 + the Next(2)-gated type-229.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 20) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 17, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        if rng.next_max(2) == 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, 229, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            dust.slot_mut(idx).no_gravity = true;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 772, s); // :84749
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 773, s); // :84750
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 773, s); // :84751
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 774, s); // :84752
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 774, s); // :84753
}

/// The 491 Flying Dutchman death's HEAD block (`NPC.cs:84760-84769`, sites
/// 264-274): the anchor `vector15 = Center - (60,60)` and the facing unit
/// `vector16 = ((spriteDirection != 1) ? 1 : -1, 0).RotatedBy(rotation)`,
/// then the 858 gore at `+ vector16 * (width/2)` and the 857 at
/// `+ vector16 * (width/3)` (the C# `base.width / 2` / `/ 3` are INTEGER
/// divisions — width is int), then the `num183 = -1..1` loop's 3×3 = 9 gores
/// of type 859 at `width * (0.45/0.4/0.35 + num183*0.1)`. No arm-level draws
/// (the types/anchors are data); each spawn draws only the NewGore kicks.
/// The rest of the 491 arm (the RandomVector2 fan, the 855/854/853/856
/// loops, the 30-gore 861/862 burst, the 120-dust burst and the projectile
/// seam) lands with the next batches.
fn dutchman_death_head(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, _h) = npc.size();
    // `:84760` — vector15 = Center - (60,60).
    let v15 = center(npc) - Vec2::new(60.0, 60.0);
    // `:84761` — vector16 = (dir, 0).RotatedBy(rotation); dir = +1 unless
    // spriteDirection == 1.
    let dir = if npc.sprite_dir != 1 { 1.0 } else { -1.0 };
    let v16 = rotated_by(Vec2::new(dir, 0.0), npc.rotation as f64);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:84762-84763` — the integer width/2 and width/3.
    let wi = w as i32;
    gore.new_gore(rng, world, v15 + v16 * (wi / 2) as f32, vel, 858, s);
    gore.new_gore(rng, world, v15 + v16 * (wi / 3) as f32, vel, 857, s);
    // `:84764-84769` — the num183 = -1..1 loop, 3 gores of 859 each.
    for num183 in -1..2 {
        let f = num183 as f32;
        gore.new_gore(rng, world, v15 + v16 * (w * (0.45 + f * 0.1)), vel, 859, s); // :84766
        gore.new_gore(rng, world, v15 + v16 * (w * (0.4 + f * 0.1)), vel, 859, s); // :84767
        gore.new_gore(rng, world, v15 + v16 * (w * (0.35 + f * 0.1)), vel, 859, s); // :84768
    }
}

/// The 491 Flying Dutchman death's RandomVector2 FAN (`NPC.cs:84770-84777`,
/// sites 275-289): the `num184 = -1..1` loop, each spawning 5 gores of type
/// `SelectRandom(860,892,893)` at `v15 + v16*(width*k) - (0,drop) +
/// RandomVector2(-40,40)`. The per-gore draw order is the C# argument
/// evaluation: the position's `RandomVector2` (TWO NextDouble, X then Y)
/// FIRST, then the type's `SelectRandom` (ONE Next(3)), then the NewGore
/// kicks. Sites 275-289 (all three iterations).
fn dutchman_death_fan(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, _h) = npc.size();
    let v15 = center(npc) - Vec2::new(60.0, 60.0);
    let dir = if npc.sprite_dir != 1 { 1.0 } else { -1.0 };
    let v16 = rotated_by(Vec2::new(dir, 0.0), npc.rotation as f64);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:84770` — num184 = -1..1 (all three iterations).
    for num184 in -1..2 {
        let _ = num184; // the anchors do not depend on the loop index here
        // `:84772` — width*0.35, drop 200.
        let p = v15 + v16 * (w * 0.35) - Vec2::new(0.0, 200.0) + random_vector2(rng, -40.0, 40.0);
        let ty = select_random(rng, &[860, 892, 893]);
        gore.new_gore(rng, world, p, vel, ty, s);
        // `:84773` — width*0.15, drop 200.
        let p = v15 + v16 * (w * 0.15) - Vec2::new(0.0, 200.0) + random_vector2(rng, -40.0, 40.0);
        let ty = select_random(rng, &[860, 892, 893]);
        gore.new_gore(rng, world, p, vel, ty, s);
        // `:84774` — width*-0.35, drop 200.
        let p = v15 + v16 * (w * -0.35) - Vec2::new(0.0, 200.0) + random_vector2(rng, -40.0, 40.0);
        let ty = select_random(rng, &[860, 892, 893]);
        gore.new_gore(rng, world, p, vel, ty, s);
        // `:84775` — width*-0.15, drop 300.
        let p = v15 + v16 * (w * -0.15) - Vec2::new(0.0, 300.0) + random_vector2(rng, -40.0, 40.0);
        let ty = select_random(rng, &[860, 892, 893]);
        gore.new_gore(rng, world, p, vel, ty, s);
        // `:84776` — width*-0.15, drop 300 (the repeat).
        let p = v15 + v16 * (w * -0.15) - Vec2::new(0.0, 300.0) + random_vector2(rng, -40.0, 40.0);
        let ty = select_random(rng, &[860, 892, 893]);
        gore.new_gore(rng, world, p, vel, ty, s);
    }
}

/// The 491 Flying Dutchman death's 855 loop (`NPC.cs:84778-84782`, sites
/// 290-293): the `num185 = 0..1` loop, each spawning 2 gores of type 855 at
/// `v15 + v16*(width*±0.15) - (0, 160 + 60*num185)`. No arm-level draws.
fn dutchman_death_855(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, _h) = npc.size();
    let v15 = center(npc) - Vec2::new(60.0, 60.0);
    let dir = if npc.sprite_dir != 1 { 1.0 } else { -1.0 };
    let v16 = rotated_by(Vec2::new(dir, 0.0), npc.rotation as f64);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:84778` — num185 = 0..1.
    for num185 in 0..2 {
        let drop = (160 + 60 * num185) as f32;
        gore.new_gore(rng, world, v15 + v16 * (w * 0.15) - Vec2::new(0.0, drop), vel, 855, s); // :84780
        gore.new_gore(rng, world, v15 + v16 * (w * -0.15) - Vec2::new(0.0, drop), vel, 855, s); // :84781
    }
}

/// The 491 Flying Dutchman death's 854/853/856 loop (`NPC.cs:84783-84788`,
/// sites 294-302): the `num186 = -1..1` loop, each spawning 3 gores — 854 at
/// `width*(0.25 + num186*0.1)`, 853 at `width*(-0.45 + num186*0.1)`, 856 at
/// `width*(0.05 + num186*0.1)`, all dropped by `(0, 20 + 40*num186)`. No
/// arm-level draws.
fn dutchman_death_854(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, _h) = npc.size();
    let v15 = center(npc) - Vec2::new(60.0, 60.0);
    let dir = if npc.sprite_dir != 1 { 1.0 } else { -1.0 };
    let v16 = rotated_by(Vec2::new(dir, 0.0), npc.rotation as f64);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:84783` — num186 = -1..1.
    for num186 in -1..2 {
        let f = num186 as f32;
        let drop = (20 + 40 * num186) as f32;
        gore.new_gore(rng, world, v15 + v16 * (w * (0.25 + f * 0.1)) - Vec2::new(0.0, drop), vel, 854, s); // :84785
        gore.new_gore(rng, world, v15 + v16 * (w * (-0.45 + f * 0.1)) - Vec2::new(0.0, drop), vel, 853, s); // :84786
        gore.new_gore(rng, world, v15 + v16 * (w * (0.05 + f * 0.1)) - Vec2::new(0.0, drop), vel, 856, s); // :84787
    }
}

/// The 491 Flying Dutchman death's 861/862 SCATTER burst (`NPC.cs:84789-84796`,
/// sites 303-332): 30 gores of type `Next(861,863)` at `Center - (60,60)`
/// with velocity Zero, then per-gore post-writes: `alpha = 100`, velocity =
/// `Vector2.Transform((4,0), rotZ(NextDouble*2π))` = `(4cosθ, 4sinθ)` (ONE
/// NextDouble), position = `(pos.X - 20 + (width+40)*NextFloat, pos.Y - 240
/// + (height+240-20)*NextFloat)` (TWO NextFloat). The per-gore draw order:
/// the type `Next(861,863)` FIRST (the C# named-arg Type evaluates before
/// Position/Velocity, but those are data here), then the NewGore kicks
/// (pool), then the post-write NextDouble + two NextFloat. Sites 303-332
/// (all 30 gores).
///
/// NOTE: the 861/862 types hit the pool's sticky=false arm (`Gore.cs:1343`)
/// and the SpecialAI==1 velocity roll is NOT in the 861/862 set, so the
/// post-write velocity overwrite is the final value.
fn dutchman_death_scatter(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    let anchor = center(npc) - Vec2::new(60.0, 60.0);
    // `:84789` — num187 = 0..30 (all 30 gores).
    for _ in 0..30 {
        // `:84789-84796` — the type draw, then the spawn at the anchor, vel Zero.
        let ty = rng.next_range(861, 863);
        let idx = gore.new_gore(rng, world, anchor, Vec2::ZERO, ty, 1.0);
        // `:84793` — alpha = 100 (no draw).
        let g = gore.slot_mut(idx);
        g.alpha = 100;
        // `:84794` — velocity = Transform((4,0), rotZ(NextDouble*2π)).
        // XNA Matrix.CreateRotationZ computes (float)Math.Cos/Sin in f64 over
        // the f32-rounded angle.
        let theta = (rng.next_double() * 6.2831854820251465) as f32;
        let c = (theta as f64).cos() as f32;
        let s = (theta as f64).sin() as f32;
        gore.slot_mut(idx).velocity = Vec2::new(4.0 * c, 4.0 * s);
        // `:84795` — the position re-roll (two NextFloat).
        let px = npc.x - 20.0 + (w + 40.0) * rng.next_float();
        let py = npc.y - 240.0 + (h + 240.0 - 20.0) * rng.next_float();
        gore.slot_mut(idx).position = Vec2::new(px, py);
    }
}

/// The 491 Flying Dutchman death's TAIL (`NPC.cs:84797-84816`): the
/// 120-iteration dust burst, each a type-6 dust (alpha 100, scale 2.5,
/// noGravity, velocity ×5) then a type-6 dust (alpha 100, scale 1.5,
/// velocity ×4, noGravity) — the post-writes draw nothing; then the
/// projectile-594 spawn seam (`:84808-84816`) is RETURNED
/// ([`HitEffectOutcomeC::dutchman_death_shots`]) — the per-spawn NextFloat
/// draws + the spawns are the wiring wave's. No gore sites here; this
/// completes the 491 arm's strike-stream census.
fn dutchman_death_tail(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    outcome: &mut HitEffectOutcomeC,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84797-84816` — 120 iterations x 2 type-6 dusts.
    for _ in 0..120 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 100,
            Color::default(), 2.5,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 5.0;
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 6, 0.0, 0.0, 100,
            Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 4.0;
        d.no_gravity = true;
    }
    // `:84808-84816` — the projectile-spawn seam (netMode != 1, single-player
    // runs); the per-spawn draws + the spawns are the caller's.
    let c = center(npc);
    outcome.dutchman_death_shots = Some((c.x, c.y));
}

/// The 492 Flying Dutchman cannon death (`NPC.cs:84819-84837`, sites
/// 333-342): the 7-dust type-31 burst (alpha 100, scale 1.5, velocity ×1.4
/// — the post-write draws nothing), then 10 gores of type `Next(61,64)` at
/// position with velocity Zero, then per-gore post-writes: `alpha = 100`,
/// velocity = `Vector2.Transform((1,0), rotZ(NextDouble*2π))` =
/// `(cosθ, sinθ)` (ONE NextDouble). The per-gore draw order: the type
/// `Next(61,64)` FIRST, then the NewGore kicks (pool), then the post-write
/// NextDouble. The 61/62/63 types hit the pool's sticky=false arm
/// (`Gore.cs:1341`), no SpecialAI roll.
fn dutchman_cannon_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84823-84828` — the 7-dust type-31 burst.
    for _ in 0..7 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 31, 0.0, 0.0, 100,
            Color::default(), 1.5,
        );
        dust.slot_mut(idx).velocity *= 1.4;
    }
    // `:84829-84835` — the 10-gore scatter.
    for _ in 0..10 {
        let ty = rng.next_range(61, 64);
        let idx = gore.new_gore(rng, world, pos, Vec2::ZERO, ty, 1.0);
        let g = gore.slot_mut(idx);
        g.alpha = 100;
        let theta = (rng.next_double() * 6.2831854820251465) as f32;
        gore.slot_mut(idx).velocity = to_rotation_vector2(theta);
    }
}

/// The 378 ChatteringTeethBomb death (`NPC.cs:83696-83711`): the `life <= 0`
/// half of the arm is 20 type-7 dusts via the 4-arg
/// `Dust.NewDust(position, width, height, 7)` (zero velocity, alpha 0,
/// default colour, scale 1). The `life > 0` half (`dmg/lifeMax*50` dust-7) is
/// `npc_hit_dust`'s live 378 arm; 378 is in neither death-dust lane, so no
/// keep-one gate applies here.
fn chattering_teeth_bomb_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:83707-83710` — the 20-dust type-7 burst.
    for _ in 0..20 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 7, 0.0, 0.0, 0,
            Color::default(), 1.0,
        );
    }
}

/// The 524-527 Desert Ghoul death (`NPC.cs:84838-84896`, sites 343-348):
/// the per-tier params (`num205` accent-dust type, `num206 = 5` base dust,
/// `num207` gore base): 524 → (0, 5, 863), 525 → (75, 5, 867), 526 →
/// (170, 5, 871), 527 → (67, 5, 879). The 20-iteration type-5 burst with a
/// `Next(3) == 0 && num205 > 0`-gated accent dust (noGravity, scale 1.5,
/// fadeIn 1, velocity ×3) — the C# `&&` evaluates `Next(3)` FIRST, so the
/// draw fires even for 524 (num205 == 0) but the spawn is skipped. Then the
/// 6 gores `num207 / +1 / +2 / +2 / +3 / +3` at the +0/+0/+20/+20/+34/+34 Y
/// ladder.
fn desert_ghoul_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    // `:84838-84857` — the per-tier params.
    let (num196, num198) = match npc_type {
        525 => (75, 867),
        526 => (170, 871),
        527 => (67, 879),
        _ => (0, 863), // 524
    };
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84876-84888` — 20 iterations: type-5 + the gated accent dust.
    for _ in 0..20 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, hit_direction, -1.0, 0,
            Color::default(), 1.0,
        );
        // `:84879` — Next(3) draws FIRST (the && left operand), then the
        // num205 > 0 check gates the spawn.
        if rng.next_max(3) == 0 && num196 > 0 {
            let idx = dust.new_dust(
                rng, dust_ctx, world, pos, w as i32, h as i32, num196, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 1.0;
            d.velocity *= 3.0;
        }
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num198, s); // :84889
    gore.new_gore(rng, world, pos, vel, num198 + 1, s); // :84890
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num198 + 2, s); // :84891
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, num198 + 2, s); // :84892
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, num198 + 3, s); // :84893
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, num198 + 3, s); // :84894
}

/// The 528-529 Desert Lamia death (`NPC.cs:84897-84923`, sites 349-352):
/// the 20-dust type-5 burst (no accent), then the 4 gores — the head is
/// `num211` (528 → 875, 529 → 876, `:84899-84904`), then 877/877 at +20 Y
/// and 878 at +34 Y (the tail types are FIXED, not base-relative).
fn desert_lamia_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    // `:84897-84904` — the per-tier head.
    let num202 = if npc_type == 529 { 876 } else { 875 };
    death_dust_loop(npc, dust, dust_ctx, rng, world, 5, hit_direction, 20);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, num202, s); // :84918
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 877, s); // :84919
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 877, s); // :84920
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 878, s); // :84921
}

/// The 530/531 Desert Scorpion death (`NPC.cs:84924-84945`, sites 353-357):
/// the 20-dust type-250 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5, alpha
/// 100), then the 5 gores 883/884/885/886/887 at position. Scale defaults
/// to 1 (the 3-arg NewGore).
fn desert_scorpion_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84935-84938` — the 20-dust type-250 burst (alpha 100).
    for _ in 0..20 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 250, 2.5 * hit_direction, -2.5, 100,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, pos, vel, 883, 1.0); // :84939
    gore.new_gore(rng, world, pos, vel, 884, 1.0); // :84940
    gore.new_gore(rng, world, pos, vel, 885, 1.0); // :84941
    gore.new_gore(rng, world, pos, vel, 886, 1.0); // :84942
    gore.new_gore(rng, world, pos, vel, 887, 1.0); // :84943
}

/// The 532 Desert Beast death (`NPC.cs:84946-84966`, sites 358-361): the
/// 50-dust type-5 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5, alpha 100),
/// then the 4 gores 888/889/890/891 at position. Scale defaults to 1.
fn desert_beast_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:84957-84960` — the 50-dust type-5 burst (alpha 100).
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.5 * hit_direction, -2.5, 100,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, pos, vel, 888, 1.0); // :84961
    gore.new_gore(rng, world, pos, vel, 889, 1.0); // :84962
    gore.new_gore(rng, world, pos, vel, 890, 1.0); // :84963
    gore.new_gore(rng, world, pos, vel, 891, 1.0); // :84964
}

/// The 460 Butcher death (`NPC.cs:84991-85012`, sites 362-366): the 50-dust
/// type-5 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the 5 gores
/// 643/645/644/646/646 — 643 at position, 645/644 at +20 Y (645 precedes
/// 644), 646/646 at +34 Y.
fn butcher_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85002-85005` — the 50-dust type-5 burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 643, s); // :85006
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 645, s); // :85007
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 644, s); // :85008
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 646, s); // :85009
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 646, s); // :85010
}

/// The 477 Mothron death (`NPC.cs:85013-85034`, sites 367-371): the 50-dust
/// type-237 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the 5 gores
/// 687/688/689/690/691 all at position.
fn mothron_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85024-85027` — the 50-dust type-237 burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 237, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 687, s); // :85028
    gore.new_gore(rng, world, pos, vel, 688, s); // :85029
    gore.new_gore(rng, world, pos, vel, 689, s); // :85030
    gore.new_gore(rng, world, pos, vel, 690, s); // :85031
    gore.new_gore(rng, world, pos, vel, 691, s); // :85032
}

/// The 479 Mothron Spawn death (`NPC.cs:85035-85054`, sites 372-374): the
/// 50-dust type-237 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the
/// 3 gores 681/682/683 at position.
fn mothron_spawn_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85046-85049` — the 50-dust type-237 burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 237, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 681, s); // :85050
    gore.new_gore(rng, world, pos, vel, 682, s); // :85051
    gore.new_gore(rng, world, pos, vel, 683, s); // :85052
}

/// The 478 Mothron Egg death (`NPC.cs:85055-85076`, sites 375-378): the
/// 50-dust burst of type `237 + Next(2)` (the type draw fires per dust,
/// SpeedX `2.5*hitDirection`, SpeedY -2.5), then the 4 gores 684/685/686 and
/// `684 + Next(3)` (the last gore's type draw fires before its spawn).
fn mothron_egg_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85067-85070` — the 50-dust burst, type 237 + Next(2).
    for _ in 0..50 {
        let ty = 237 + rng.next_max(2);
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 684, s); // :85071
    gore.new_gore(rng, world, pos, vel, 685, s); // :85072
    gore.new_gore(rng, world, pos, vel, 686, s); // :85073
    // `:85074` — the type draw fires before the spawn.
    let ty = 684 + rng.next_max(3);
    gore.new_gore(rng, world, pos, vel, ty, s);
}

/// The shared 5-gore death shape of the 466/468/469/463/461/462 arms
/// (`NPC.cs:85077-85098` et al.): the 50-dust type-5 burst (SpeedX
/// `2.5*hitDirection`, SpeedY -2.5), then 5 gores — the head at position,
/// two of the "middle" type at +20 Y, two of the "tail" type at +34 Y. The
/// per-arm type triple `(head, middle, tail)` is data; the 466 arm's middle
/// (659) precedes its tail (658) in the type ids but the SHAPE is identical.
fn five_gore_type5_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    head: i32,
    middle: i32,
    tail: i32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // The 50-dust type-5 burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, head, s);
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, middle, s);
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, middle, s);
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, tail, s);
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, tail, s);
}

/// The 466 Psycho death (`NPC.cs:85077-85098`, sites 379-383): the shared
/// 5-gore shape with types 656/659/658 (the middle 659 at +20, the tail 658
/// at +34 — the C# order is 656/657/659/658/658, so the +20 pair is
/// 657 THEN 659, NOT a repeated middle). Ported explicitly to keep the
/// distinct +20 types.
fn psycho_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 656, s); // :85092
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 657, s); // :85093
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 659, s); // :85094
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 658, s); // :85095
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 658, s); // :85096
}

/// The 468 DrManFly death (`NPC.cs:85099-85120`, sites 384-388): the shared
/// 5-gore shape with types 662/663/664 (the +20 pair is the repeated 663).
fn dr_man_fly_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    five_gore_type5_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, 662, 663, 664);
}

/// The 469 ThePossessed death (`NPC.cs:85121-85142`, sites 389-393): the
/// shared 5-gore shape with types 665/666/667.
fn the_possessed_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    five_gore_type5_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, 665, 666, 667);
}

/// The 463 Nailhead death (`NPC.cs:85143-85164`, sites 394-398): the shared
/// 5-gore shape with types 653/654/655.
fn nailhead_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    five_gore_type5_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, 653, 654, 655);
}

/// The 461 CreatureFromTheDeep death (`NPC.cs:85165-85186`, sites 399-403):
/// the shared 5-gore shape with types 647/648/649.
fn creature_from_the_deep_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    five_gore_type5_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, 647, 648, 649);
}

/// The 462 Fritz death (`NPC.cs:85187-85208`, sites 404-408): the shared
/// 5-gore shape with types 650/651/652.
fn fritz_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    five_gore_type5_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, 650, 651, 652);
}

/// The 379/438 Cultist Archer / Devote death (`NPC.cs:85209-85228`, sites
/// 409-411): the 30-dust type-5 burst (SpeedX `2.5*hitDirection`, SpeedY
/// -2.5), then the 3 gores 900/901/901 — 900 at position, the 901 pair at
/// +20 Y.
fn cultist_archer_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85220-85223` — the 30-dust type-5 burst.
    for _ in 0..30 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 900, s); // :85224
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 901, s); // :85225
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 901, s); // :85226
}

/// The shared cultist BONE-SPATTER loop (`NPC.cs:85254-85260` et al.):
/// `Next(1,4)` draws the count (1-3), then per gore a `Next(11,14)` type at
/// `(pos.X, pos.Y + height/2 - 10)` with velocity `(hitDirection, 0)`, then
/// the post-write `velocity *= 0.8`. The count draw fires ONCE before the
/// loop; the type draw fires per gore BEFORE its spawn. The `height/2` is
/// the C# integer division (height is int).
fn cultist_bone_spatter(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (_w, h) = npc.size();
    let count = rng.next_range(1, 4);
    let anchor = Vec2::new(npc.x, npc.y + (h as i32 / 2) as f32 - 10.0);
    let s = npc.scale;
    for _ in 0..count {
        let ty = rng.next_range(11, 14);
        let idx = gore.new_gore(rng, world, anchor, Vec2::new(hit_direction, 0.0), ty, s);
        gore.slot_mut(idx).velocity *= 0.8;
    }
}

/// The 439 Cultist Boss death (`NPC.cs:85229-85266`, sites 412-418+): the
/// 30-dust type-5 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the
/// 10-dust type-16 burst (scale 1.5, velocity ×2, noGravity), then the
/// `Next(1,4)` bone-spatter loop ([`cultist_bone_spatter`], 1-3 gores of
/// `Next(11,14)`), then the 4 fixed gores 902/903/901/901 at the
/// +0/+10/+20/+20 Y ladder. The bone loop's site count is variable (the
/// 4 fixed gores are sites 415-418 when the loop draws 1).
fn cultist_boss_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85243-85246` — the 30-dust type-5 burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    // `:85247-85253` — the 10-dust type-16 burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 10) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 16, 0.0, 0.0, 0,
            Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.no_gravity = true;
    }
    // `:85254-85260` — the bone-spatter loop.
    cultist_bone_spatter(npc, gore, rng, world, hit_direction);
    // `:85261-85264` — the 4 fixed gores.
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 902, s); // :85261
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, 903, s); // :85262
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 901, s); // :85263
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 901, s); // :85264
}

/// The shared cultist type-16 death dust burst (`NPC.cs:85271-85277` /
/// `:85301-85307`): `count` type-16 dusts (scale 1.5, velocity ×2,
/// noGravity — the post-writes draw nothing).
fn cultist_type16_dust(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    count: i32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..count {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 16, 0.0, 0.0, 0,
            Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.no_gravity = true;
    }
}

/// The 440 Cultist Boss Clone death (`NPC.cs:85267-85286`, sites 419-421+):
/// the 10-dust type-16 burst then the `Next(1,4)` bone-spatter loop (1-3
/// gores of `Next(11,14)`). No fixed gores — the clone is just the spatter.
fn cultist_clone_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    cultist_type16_dust(npc, dust, dust_ctx, rng, world, 10);
    cultist_bone_spatter(npc, gore, rng, world, hit_direction);
}

/// The 454-459 Cultist Dragon death (`NPC.cs:85287-85316`, sites 422-424+):
/// the 10-dust type-16 burst then the `Next(1,4)` bone-spatter loop. Same
/// shape as the clone (the hit half differs — dmg-scaled type-16, the
/// wiring wave's).
fn cultist_dragon_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    cultist_type16_dust(npc, dust, dust_ctx, rng, world, 10);
    cultist_bone_spatter(npc, gore, rng, world, hit_direction);
}

/// The 372/373 Sharkron death (`NPC.cs:85317-85339`, sites 425-428): the
/// 75-dust type-5 burst at `Center - (25,25)` with a 50x50 box (SpeedX
/// `2*hitDirection`, SpeedY -2, velocity ÷2 post-write), then the 4 gores
/// 583/577/578/579 at Center with velocity ×0.8/×0.8/×0.9/×1. Scale
/// defaults to 1.
fn sharkron_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    // `:85328-85332` — the 75-dust burst at Center-(25,25), 50x50 box.
    let dust_pos = center(npc) - Vec2::new(25.0, 25.0);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 75) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, dust_pos, 50, 50, 5, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).velocity /= 2.0;
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    gore.new_gore(rng, world, c, vel * 0.8, 583, 1.0); // :85334
    gore.new_gore(rng, world, c, vel * 0.8, 577, 1.0); // :85335
    gore.new_gore(rng, world, c, vel * 0.9, 578, 1.0); // :85336
    gore.new_gore(rng, world, c, vel, 579, 1.0); // :85337
}

/// The 371 Detonating Bubble DEATH half (`NPC.cs:85340-85368`): the every-hit
/// sound `PlaySound(4, (int)position.X, (int)position.Y, 3)` (`:85342`) is
/// the NPCDeath3 row the death pass's `death_cue` already plays on this path
/// (and `Npc::capture_hit_dust` queues the same cue for a landed hit — the
/// C# HitEffect plays it on both halves); the `life <= 0` half is the
/// 60-iteration type-212 ring: each iteration draws the DEAD `vector22`
/// (`NextDouble` then `Next(24, 41)`), spawns a type-212 dust in the 50x50
/// `Center - (25, 25)` box, re-anchors `position = Center + Normalize(pos -
/// Center) * 25 * scale` (NO `-4` offset here), sets the velocity
/// (`vector23 * len` for i < 30, else `vector23 * Next(45, 91) / 10f`), then
/// the HSL hue draw (`0.4 + NextDouble * 0.2`, sat 0.9, lum 0.5), `Color.Lerp
/// (color, White, 0.3f)`, `noGravity = true` and `scale = 0.7f`.
fn detonating_bubble_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let c = center(npc);
    let scale = npc.scale;
    let num269 = 25;
    for i in 0..60u32 {
        // `:85349` — the dead vector22: NextDouble then Next(24, 41).
        let _ = rng.next_double();
        let _ = rng.next_range(24, 41);
        let idx = dust.new_dust(
            rng, dust_ctx, world,
            Vec2::new(c.x - num269 as f32, c.y - num269 as f32),
            num269 * 2, num269 * 2, 212, 0.0, 0.0, 0, Color::default(), 1.0,
        ); // `:85350`
        let d = dust.slot_mut(idx);
        // `:85352-85353` — XNA `Vector2.Normalize(dust.position - Center)`
        // (unguarded), then `Center + vector23 * 25f * scale`.
        let off = Vec2::new(d.position.x - c.x, d.position.y - c.y);
        let sq = off.x * off.x + off.y * off.y;
        let inv = 1.0f32 / ((sq as f64).sqrt() as f32);
        let n = off * inv;
        d.position = Vec2::new(
            c.x + n.x * 25.0 * scale,
            c.y + n.y * 25.0 * scale,
        );
        if i < 30 {
            // `:85356` — vector23 * dust.velocity.Length().
            let vlen = d.velocity.length();
            d.velocity = n * vlen;
        } else {
            // `:85360` — vector23 * Next(45, 91) / 10f (C# left-to-right).
            d.velocity = n * rng.next_range(45, 91) as f32 / 10.0;
        }
        // `:85362` — hslToRgb((float)(0.4 + NextDouble * 0.2), 0.9f, 0.5f).
        // The 0.4 / 0.2 literals are the float-widened doubles the C# writes.
        let hue = (0.4000000059604645 + rng.next_double() * 0.20000000298023224) as f32;
        let [r, g, b] = tr_core::tile_light::hsl_to_rgb(hue, 0.9, 0.5);
        let hsl = Color::new(
            (r * 255.0).round() as u8,
            (g * 255.0).round() as u8,
            (b * 255.0).round() as u8,
            255,
        );
        // `:85363` — Color.Lerp(color, Color.White, 0.3f).
        d.color = tr_core::dust_table::lerp_color(hsl, Color::WHITE, 0.3);
        d.no_gravity = true; // `:85364`
        d.scale = 0.7; // `:85365`
    }
}

/// The 370 Duke Fishron death (`NPC.cs:85369-85391`, sites 429-434): the
/// 150-dust type-5 burst (SpeedX `2*hitDirection`, SpeedY -2), then the 6
/// gores at the direction-spread anchors: 576 at `Center - UnitX*20*dir`,
/// 574 at `Center - UnitY*30`, 575 at Center, 573 at `Center + UnitX*20*dir`,
/// then 574/575 again at `Center - UnitY*30` / Center. `base.direction`
/// rides the port's `facing` (the direction/facing fold, npc.rs).
fn duke_fishron_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85380-85383` — the 150-dust type-5 burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 150) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 5, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    let dir = npc.facing as f32;
    gore.new_gore(rng, world, c - Vec2::new(20.0 * dir, 0.0), vel, 576, s); // :85384
    gore.new_gore(rng, world, c - Vec2::new(0.0, 30.0), vel, 574, s); // :85385
    gore.new_gore(rng, world, c, vel, 575, s); // :85386
    gore.new_gore(rng, world, c + Vec2::new(20.0 * dir, 0.0), vel, 573, s); // :85387
    gore.new_gore(rng, world, c - Vec2::new(0.0, 30.0), vel, 574, s); // :85388
    gore.new_gore(rng, world, c, vel, 575, s); // :85389
}

/// The 381 BrainScrambler death (`NPC.cs:85392-85412`, sites 435-438): the
/// 30-dust type-227 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the
/// 4 gores 587/590 at position, 588 at +20 Y, 589 at +34 Y (the 590 precedes
/// the 588 — NOT a base+offset ladder).
fn brain_scrambler_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85403-85406` — the 30-dust type-227 burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 587, s); // :85407
    gore.new_gore(rng, world, pos, vel, 590, s); // :85408
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 588, s); // :85409
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 589, s); // :85410
}

/// The 382/390 RayGunner / ScutlixRider death (`NPC.cs:85413-85432`, sites
/// 439-441): the 30-dust type-227 burst, then the 3 gores 591/592/593 at the
/// +0/+20/+34 Y ladder.
fn ray_gunner_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 591, s); // :85428
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 592, s); // :85429
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 593, s); // :85430
}

/// The 383 MartianOfficer death (`NPC.cs:85433-85452`, sites 442-444): the
/// 30-dust type-227 burst, then the 3 gores 594/595/596 at the +0/+20/+34 Y
/// ladder. Same shape as the RayGunner, different types.
fn martian_officer_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 594, s); // :85448
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 595, s); // :85449
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 596, s); // :85450
}

/// The 385 GrayGrunt death (`NPC.cs:85473-85492`, sites 445-447): the
/// 30-dust type-227 burst, then the 3 gores 597/598/599 at the +0/+20/+34 Y
/// ladder. Same shape as the RayGunner.
fn gray_grunt_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 597, s); // :85488
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 598, s); // :85489
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 599, s); // :85490
}

/// The 386 MartianEngineer death (`NPC.cs:85493-85512`, sites 448-450): the
/// 30-dust type-227 burst, then the 3 gores 600/601/602 at the +0/+20/+34 Y
/// ladder.
fn martian_engineer_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 600, s); // :85508
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 601, s); // :85509
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 602, s); // :85510
}

/// The 387 MartianTurret death (`NPC.cs:85513-85535`, sites 451-453): the
/// 30-dust type-226 burst (SpeedX `-1.5*hitDirection`, SpeedY -1.5, scale
/// 0.5 post-write), then the 3 gores 603/603/604 at the +0/+20/+34 Y ladder
/// (the 603 repeats at +0 and +20).
fn martian_turret_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85526-85530` — the 30-dust type-226 burst (scale 0.5).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 226, -1.5 * hit_direction, -1.5, 0,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).scale = 0.5;
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 603, s); // :85531
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 603, s); // :85532
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 604, s); // :85533
}

/// The 520 MartianWalker death (`NPC.cs:85536-85560`, sites 454-458): the
/// 30-dust type-226 burst (SpeedX `-1.5*hitDirection`, SpeedY -1.5, scale
/// 0.5 post-write), then the 5 gores 851/852 at position and 848/849/850 at
/// +80 Y (the tall walker's leg gores).
fn martian_walker_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85549-85553` — the 30-dust type-226 burst (scale 0.5).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 226, -1.5 * hit_direction, -1.5, 0,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).scale = 0.5;
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 851, s); // :85554
    gore.new_gore(rng, world, pos, vel, 852, s); // :85555
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 80.0), vel, 848, s); // :85556
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 80.0), vel, 849, s); // :85557
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 80.0), vel, 850, s); // :85558
}

/// The 389 GigaZapper death (`NPC.cs:85561-85580`, sites 459-461): the
/// 30-dust type-227 burst, then the 3 gores 904/905/906 at the +0/+20/+34 Y
/// ladder. Same shape as the RayGunner.
fn giga_zapper_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 904, s); // :85576
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 905, s); // :85577
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 906, s); // :85578
}

/// `Utils.ToRotationVector2` (`Utils.cs:1733-1736`): `((float)cos(f),
/// (float)sin(f))` — the f64 trig over the f32 angle.
fn to_rotation_vector2(f: f32) -> Vec2 {
    Vec2::new((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// The shared MartianDrone/Probe death velocity (`NPC.cs:85599-85610` /
/// `:85631-85642`): `base.velocity`, but when `ai[0] == 3` it becomes
/// `rotation.ToRotationVector2()` (X flipped when `spriteDirection == 1`)
/// ×5. No draws — the velocity is data.
fn martian_drone_velocity(npc: &Npc) -> Vec2 {
    let mut v = Vec2::new(npc.vx, npc.vy);
    if npc.ai[0] == 3.0 {
        v = to_rotation_vector2(npc.rotation);
        if npc.sprite_dir == 1 {
            v.x *= -1.0;
        }
        v *= 5.0;
    }
    v
}

/// The 388 MartianDrone death (`NPC.cs:85581-85612`, sites 462-463): the
/// 10-dust type-226 burst (SpeedX `-2.5*hitDirection`, SpeedY -2.5, scale
/// 0.5 post-write), then the 2 gores 605/606 at `Center - (10,10)` with the
/// [`martian_drone_velocity`].
/// Dispatched by `world_sim/npcs.rs::style74_death_feed` (the W4-c12 arm,
/// which calls this single copy), NOT by `hit_effect_c` - keep-one
/// (W7 lane12 B2).
pub(crate) fn martian_drone_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85594-85597` — the 10-dust type-226 burst (scale 0.5).
    for _ in 0..10 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 226, -2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).scale = 0.5;
    }
    let v = martian_drone_velocity(npc);
    let anchor = center(npc) - Vec2::new(10.0, 10.0);
    let s = npc.scale;
    gore.new_gore(rng, world, anchor, v, 605, s); // :85609
    gore.new_gore(rng, world, anchor, v, 606, s); // :85610
}

/// The 399 MartianProbe death (`NPC.cs:85613-85644`, sites 464-465): the
/// 10-dust type-226 burst (scale 0.5), then the 2 gores 898/899 at
/// `Center - (10,10)` with the same [`martian_drone_velocity`].
fn martian_probe_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 10) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 226, -2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).scale = 0.5;
    }
    let v = martian_drone_velocity(npc);
    let anchor = center(npc) - Vec2::new(10.0, 10.0);
    let s = npc.scale;
    gore.new_gore(rng, world, anchor, v, 898, s); // :85641
    gore.new_gore(rng, world, anchor, v, 899, s); // :85642
}

/// The 391 Scutlix death (`NPC.cs:85645-85664`, sites 466-468): the 30-dust
/// type-227 burst, then the 3 gores 607/608 at `position + UnitX*width/2`
/// (the C# `base.width / 2f` is a FLOAT division) and 609 at +20 Y.
fn scutlix_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 227, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    let half = Vec2::new(w / 2.0, 0.0);
    gore.new_gore(rng, world, pos + half, vel, 607, s); // :85660
    gore.new_gore(rng, world, pos + half, vel, 608, s); // :85661
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 609, s); // :85662
}

/// The 392/393/394/395 Martian Saucer family death (`NPC.cs:85665-85702`,
/// sites 469-476): the 30-dust type-228 burst (SpeedX `-1.5*hitDirection`,
/// SpeedY -1.5, scale 0.5 post-write), then the per-type gores at Center:
/// the 395 core spawns 6 (610/611/612/613/614/615 at the spread anchors),
/// the 393 turret spawns 616, the 394 cannon spawns 617; the 392 saucer
/// itself spawns NO gore (the C# has no 392 arm inside the block).
fn martian_saucer_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85678-85682` — the 30-dust type-228 burst (scale 0.5).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 30) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 228, -1.5 * hit_direction, -1.5, 0,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).scale = 0.5;
    }
    let c = center(npc);
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    // `:85683-85691` — the 395 core's 6 gores.
    if npc_type == 395 {
        gore.new_gore(rng, world, c + Vec2::new(-20.0, -10.0), vel, 610, s); // :85686
        gore.new_gore(rng, world, c + Vec2::new(20.0, -10.0), vel, 611, s); // :85687
        gore.new_gore(rng, world, c + Vec2::new(-50.0, 0.0), vel, 612, s); // :85688
        gore.new_gore(rng, world, c + Vec2::new(50.0, 0.0), vel, 613, s); // :85689
        gore.new_gore(rng, world, c + Vec2::new(-60.0, 10.0), vel, 614, s); // :85690
        gore.new_gore(rng, world, c + Vec2::new(0.0, 30.0), vel, 615, s); // :85691
    }
    // `:85693-85696` — the 393 turret's single gore.
    if npc_type == 393 {
        gore.new_gore(rng, world, c, vel, 616, s); // :85695
    }
    // `:85697-85700` — the 394 cannon's single gore.
    if npc_type == 394 {
        gore.new_gore(rng, world, c, vel, 617, s); // :85699
    }
}

/// The 482 GraniteGolem death (`NPC.cs:85703-85723`, sites 477-480): the
/// 30-dust type-240 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the
/// 4 gores 718/719/720/721 at the +0/+10/+20/+40 Y ladder. The 483
/// GraniteFlyer shares the gate but spawns NO gore (the C# `if (type==482)`
/// inside).
fn granite_golem_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85714-85716` — the 30-dust type-240 burst.
    for _ in 0..30 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 240, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    // `:85718-85723` — only the 482 spawns gores.
    if npc_type == 482 {
        let vel = Vec2::new(npc.vx, npc.vy);
        let s = npc.scale;
        gore.new_gore(rng, world, pos, vel, 718, s); // :85720
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, 719, s); // :85721
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 720, s); // :85722
        gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 40.0), vel, 721, s); // :85723
    }
}

/// The 631 RockGolem death (`NPC.cs:85727-85745`, sites 481-484): the
/// 30-dust type-1 burst (SpeedX `2.5*hitDirection`, SpeedY -2.5), then the
/// 4 gores 1210/1211/1212/1213 at the +0/+10/+20/+40 Y ladder (the same
/// shape as the GraniteGolem, different dust/types).
fn rock_golem_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85738-85740` — the 30-dust type-1 burst.
    for _ in 0..30 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 1, 2.5 * hit_direction, -2.5, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 1210, s); // :85742
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 10.0), vel, 1211, s); // :85743
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 1212, s); // :85744
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 40.0), vel, 1213, s); // :85745
}

/// The party Blue Slime confetti (`NPC.cs:85834-85857`, sites 485-489+):
/// gated on `type == 1 && ai[1] == 1345` (the party variant). `num314 = 5`,
/// tripled to 15 when `life <= 0`. First the `num314*2`-dust confetti burst
/// (type `Next(139,143)`, SpeedY -10, scale 1.2, then scale ×`1+Next(-30,31)*0.01`
/// and velocity.X += `Next(-50,51)*0.05`), then the `num314`-gore loop: type
/// `Next(276,283)` at position with velocity `(0,-10)`, then scale
/// ×`1+Next(-20,21)*0.01` and velocity.X += `Next(-50,51)*0.05`. The per-gore
/// draw order: the type draw, the NewGore kicks (pool), then the two
/// post-write draws. This is a HIT-half arm too (the confetti fires on every
/// hit of the party slime, not just death) — the `life <= 0` only triples
/// the count.
fn party_slime_confetti(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85836-85840` — num314 = 5, tripled on death.
    let mut num314 = 5;
    if npc.hp <= 0 {
        num314 *= 3;
    }
    // `:85841-85848` — the num314*2 dust confetti.
    for _ in 0..num314 * 2 {
        let ty = rng.next_range(139, 143);
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, 0.0, -10.0, 0,
            Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.scale *= 1.0 + rng.next_range(-30, 31) as f32 * 0.01;
        d.velocity.x += rng.next_range(-50, 51) as f32 * 0.05;
    }
    // `:85849-85856` — the num314 gore confetti.
    for _ in 0..num314 {
        let ty = rng.next_range(276, 283);
        let idx = gore.new_gore(rng, world, pos, Vec2::new(0.0, -10.0), ty, 1.0);
        let g = gore.slot_mut(idx);
        g.scale *= 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
        g.velocity.x += rng.next_range(-50, 51) as f32 * 0.05;
    }
}

/// The 1/16/71/244/535 slime family death (`NPC.cs:85858-85890`): 50x
/// `Dust.NewDust(position, width, height, 4, 2*hitDirection, -2f, alpha,
/// this.color)`; the 16 also spawns `Next(2)+2` Baby Slimes
/// (`SetDefaults(-5)` -> `SlimeVariant::Baby`, base type 1) through
/// [`HitEffectOutcomeC::slime_child_spawn`]. The `life > 0` half
/// (`dmg/lifeMax*100` dust-4) is `npc_hit_dust`'s live `1 | 16 | 71 | 244 |
/// 535` arm.
fn slime_family_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    outcome: &mut HitEffectOutcomeC,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    let alpha = npc.alpha as i32;
    let color = crate::npc_hit_dust::hit_color(npc);
    // `:85867-85870` — the 50x type-4 gel burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 4, 2.0 * hit_direction, -2.0,
            alpha, color, 1.0,
        );
    }
    if npc_type == 16 {
        // `:85871-85888` — the spawn seam anchor: `(int)(position.X +
        // width/2), (int)(position.Y + height)` (integer width/2, both
        // truncate — the `slimer_spawn` rule).
        let anchor_x = (npc.x + (w as i32 / 2) as f32) as i32 as f32;
        let anchor_y = (npc.y + h) as i32 as f32;
        outcome.slime_child_spawn = Some((anchor_x, anchor_y));
    }
}

/// The 305-314 Scarecrow death (`NPC.cs:85910-85929`, sites 490-494): the
/// 60-dust type-194 burst (SpeedX `2*hitDirection`, SpeedY -2, scale 1.1),
/// then the 5 gores 441/442/443/444/445 at the +0/+20/+20/+34/+34 Y ladder.
fn scarecrow_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85921-85923` — the 60-dust type-194 burst (scale 1.1).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 60) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 194, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.1,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 441, s); // :85925
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 442, s); // :85926
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 20.0), vel, 443, s); // :85927
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 444, s); // :85928
    gore.new_gore(rng, world, Vec2::new(pos.x, pos.y + 34.0), vel, 445, s); // :85929
}

/// The 327 Pumpking death (`NPC.cs:85932-85949`, sites 495-503): the
/// 60-dust type-189 burst (SpeedX `2*hitDirection`, SpeedY -2, scale 1.1),
/// then the 9-gore loop `num332 = 476..=484` at position with velocity ×0.
fn pumpking_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85943-85945` — the 60-dust type-189 burst (scale 1.1).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 60) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 189, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.1,
        );
    }
    let s = npc.scale;
    // `:85947-85949` — the 476..=484 loop, velocity x0.
    for num332 in 476..=484 {
        gore.new_gore(rng, world, pos, Vec2::ZERO, num332, s);
    }
}

/// The 345 IceQueen death (`NPC.cs:85976-85980`, sites 504-508): NO dust
/// burst — the 5 gores 513/514/514/515/516 at position with velocity ×0
/// (the 514 repeats).
fn ice_queen_death(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let pos = Vec2::new(npc.x, npc.y);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, Vec2::ZERO, 513, s); // :85976
    gore.new_gore(rng, world, pos, Vec2::ZERO, 514, s); // :85977
    gore.new_gore(rng, world, pos, Vec2::ZERO, 514, s); // :85978
    gore.new_gore(rng, world, pos, Vec2::ZERO, 515, s); // :85979
    gore.new_gore(rng, world, pos, Vec2::ZERO, 516, s); // :85980
}

/// The 325 MourningWood death (`NPC.cs:85953-85970`, sites 509-515): the
/// 60-dust type-191 burst (SpeedX `2*hitDirection`, SpeedY -2, scale 1.1),
/// then the 7-gore loop `num335 = 469..=475` at position with velocity ×0.
fn mourning_wood_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85964-85966` — the 60-dust type-191 burst (scale 1.1).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 60) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 191, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.1,
        );
    }
    let s = npc.scale;
    // `:85968-85970` — the 469..=475 loop, velocity x0.
    for num335 in 469..=475 {
        gore.new_gore(rng, world, pos, Vec2::ZERO, num335, s);
    }
}

/// The 344 Everscream death (`NPC.cs:85982-86005`, sites 516-524): the
/// 60-dust type-196 burst (SpeedX `2*hitDirection`, SpeedY -2), then TWO
/// gore loops — `num338 = 508..=512` (5 gores) then `num339 = 509..=512`
/// (4 gores), all at position with velocity ×0.
fn everscream_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:85993-85995` — the 60-dust type-196 burst.
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 60) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 196, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
    }
    let s = npc.scale;
    // `:85997-86000` — the 508..=512 loop, velocity x0.
    for num338 in 508..=512 {
        gore.new_gore(rng, world, pos, Vec2::ZERO, num338, s);
    }
    // `:86001-86004` — the 509..=512 loop, velocity x0.
    for num339 in 509..=512 {
        gore.new_gore(rng, world, pos, Vec2::ZERO, num339, s);
    }
}

/// The 302 SlimeMasked death (`NPC.cs:86041-86057`, site 525): the 50-dust
/// type-192 burst (SpeedX `2*hitDirection`, SpeedY -2, alpha 100, color
/// `(100,100,100,100)`), then the single gore 440 at position.
fn slime_masked_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:86052-86055` — the 50-dust type-192 burst (gray, alpha 100).
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 192, 2.0 * hit_direction, -2.0, 100,
            Color::new(100, 100, 100, 100), 1.0,
        );
    }
    gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), 440, npc.scale); // :86056
}

/// The 245 Golem body death's random-position gores (`NPC.cs:86081-86095`,
/// sites 526-531): 6 gores alternating 368/370, each at
/// `position + (Next(width), Next(height))` — the two position draws fire
/// per gore BEFORE its spawn (the C# argument evaluation). The 50-dust
/// type-148 burst runs first (shared with the 249/247/248 arms), then the
/// fixed tail 360/361/362/363/364/367/366 at position (sites 532-538).
/// Sites 526-538 (all 13 body gores).
fn golem_body_random_gores(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:86077-86079` — the 50-dust type-148 burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 148, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    let wi = w as i32;
    let hi = h as i32;
    // `:86083-86088` — the 6 alternating 368/370 random-position gores.
    for i in 0..6 {
        let px = pos.x + rng.next_max(wi) as f32;
        let py = pos.y + rng.next_max(hi) as f32;
        let ty = if i % 2 == 0 { 368 } else { 370 };
        gore.new_gore(rng, world, Vec2::new(px, py), vel, ty, s);
    }
    // `:86089-86095` — the fixed tail at position (the 367 precedes the 366).
    gore.new_gore(rng, world, pos, vel, 360, s); // :86089
    gore.new_gore(rng, world, pos, vel, 361, s); // :86090
    gore.new_gore(rng, world, pos, vel, 362, s); // :86091
    gore.new_gore(rng, world, pos, vel, 363, s); // :86092
    gore.new_gore(rng, world, pos, vel, 364, s); // :86093
    gore.new_gore(rng, world, pos, vel, 367, s); // :86094
    gore.new_gore(rng, world, pos, vel, 366, s); // :86095
}

/// The 249 GolemHeadFree death (`NPC.cs:86099-86105`, sites 539-545): the
/// 50-dust type-148 burst, then 4 random-position gores alternating 368/370
/// (Next(width)+Next(height) per gore), then the fixed 365/363/362 at
/// position.
fn golem_head_free_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:86077-86079` — the shared 50-dust type-148 burst.
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 148, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    let wi = w as i32;
    let hi = h as i32;
    // `:86099-86102` — the 4 alternating 368/370 random-position gores.
    for i in 0..4 {
        let px = pos.x + rng.next_max(wi) as f32;
        let py = pos.y + rng.next_max(hi) as f32;
        let ty = if i % 2 == 0 { 368 } else { 370 };
        gore.new_gore(rng, world, Vec2::new(px, py), vel, ty, s);
    }
    // `:86103-86105` — the fixed tail at position.
    gore.new_gore(rng, world, pos, vel, 365, s); // :86103
    gore.new_gore(rng, world, pos, vel, 363, s); // :86104
    gore.new_gore(rng, world, pos, vel, 362, s); // :86105
}

/// The 247/248 Golem fist death (`NPC.cs:86109-86111`, sites 546-548): the
/// 50-dust type-148 burst, then the 3 gores 369/371/370 at position (the
/// `else` arm of the 245-249 block — the fists and any other non-245/246/249
/// member).
fn golem_fist_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..50 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 148, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
    }
    let vel = Vec2::new(npc.vx, npc.vy);
    let s = npc.scale;
    gore.new_gore(rng, world, pos, vel, 369, s); // :86109
    gore.new_gore(rng, world, pos, vel, 371, s); // :86110
    gore.new_gore(rng, world, pos, vel, 370, s); // :86111
}

/// The 243 IceGolem death (`NPC.cs:86161-86178`, site 549): the 200-dust
/// type-161 burst (SpeedX `2*hitDirection`, SpeedY -2), then the single
/// gore 359 at position.
fn ice_golem_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:86172-86174` — the 200-dust type-161 burst.
    for _ in 0..200 {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 161, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
    }
    gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), 359, npc.scale); // :86176
}

/// The 225 UmbrellaSlime death (`NPC.cs:86143-86160`, site 550): the
/// 50-dust type-4 burst (SpeedX `2*hitDirection`, SpeedY -2, alpha 100,
/// color `(0,80,255,100)`), then the single gore 314 at position.
/// The burst is KEEP-ONE: the g59 death-dust lane already pays the identical
/// 50× type-4 death burst for 225 (`npc_death_dust::dust_lane_owns(225)`),
/// so the count is gated off here (`death_dust_count`) — the gore stays
/// unconditional, exactly like the scarecrow/pumpking siblings.
fn umbrella_slime_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:86154-86156` — the 50-dust type-4 burst (blue, alpha 100); gated off
    // when the g59 death-dust lane owns the 225's burst (keep-one).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 50) {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 4, 2.0 * hit_direction, -2.0, 100,
            Color::new(0, 80, 255, 100), 1.0,
        );
    }
    gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), 314, npc.scale); // :86158
}

/// The shared critter gated-dust burst (`NPC.cs:86232-86255` /
/// `:86256-86279` et al.): 6 dusts of `dust_type` (SpeedX `2*hitDirection`,
/// SpeedY -2), each `Next(2) == 0` ? (noGravity, scale `hi*this.scale`) :
/// (scale `lo*this.scale`). The gate draw fires per dust; both branches
/// write the scale. The LadyBug/Stinkbug use (198, 1.5, 0.8); the snails
/// use (201/202/174, 1.2, 0.7).
fn critter_gated_dust(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    dust_type: i32,
    hi: f32,
    lo: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..6 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, dust_type, 2.0 * hit_direction, -2.0, 0,
            Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        if rng.next_max(2) == 0 {
            d.no_gravity = true;
            d.scale = hi * npc.scale;
        } else {
            d.scale = lo * npc.scale;
        }
    }
}

/// A02-0016 / `NPC.cs:86024-86040`, `:86126-86142`, `:86498-86513` — the
/// plain death-dust singles: `count` iterations of
/// `Dust.NewDust(position, width, height, dust_type, 2*hitDirection, -2f,
/// alpha, color, scale)` (no post-spawn writes).
#[allow(clippy::too_many_arguments)]
fn death_dust_single(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    count: i32,
    dust_type: i32,
    alpha: i32,
    color: Color,
    scale: f32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..count {
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, dust_type,
            2.0 * hit_direction, -2.0, alpha, color, scale,
        );
    }
}

/// A02-0016 / `NPC.cs:83737-83769` — the 583/584/585 fairy death: 20
/// `Dust.NewDustDirect(Center - 2, 8, 8, 278, 0, 0, 200, Lerp(value,
/// value2, NextFloat()), 0.65f)`, each then `velocity *= 1.5` and
/// `noGravity = true`.
fn fairy_death(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (value, value2) = match npc_type {
        584 => (Color::new(50, 205, 50, 255), Color::new(32, 178, 170, 255)),
        585 => (Color::new(65, 105, 225, 255), Color::new(173, 216, 230, 255)),
        _ => (Color::new(255, 105, 180, 255), Color::new(255, 182, 193, 255)),
    };
    let pos = center(npc) - Vec2::new(2.0, 2.0);
    for _ in 0..20 {
        let t = rng.next_float();
        let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
        let tint = Color::new(
            ch(value.r, value2.r), ch(value.g, value2.g),
            ch(value.b, value2.b), ch(value.a, value2.a),
        );
        let idx = dust.new_dust_direct(
            rng, dust_ctx, world, pos, 8, 8, 278, 0.0, 0.0, 200, tint, 0.65,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 1.5;
        d.no_gravity = true;
    }
}

/// A02-0016 / `NPC.cs:86211-86231` — the 677 Shimmer Slime death:
/// `RequestParticleSpawn(clientOnly: true, ShimmerArrow, {Center, velocity})`
/// (the synchronous orchestrator body runs on the UpdateNPCs stream; its
/// 8 type-306 dusts and draws precede the burst), then the 6-type-310 gated
/// burst (1.5/0.8).
fn shimmer_arrow_death_dust(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    let settings = crate::orchestrator_dust::OrchestraSettings {
        position: center(npc),
        movement: Vec2::new(npc.vx, npc.vy),
        info: 0,
        invoker: 0,
    };
    crate::orchestrator_dust::shimmer_arrow(&settings, rng, dust, dust_ctx, world);
    critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 310, 1.5, 0.8);
}

/// A02-0016 — the 24 death-dust-only arms inside `NPC.cs:83196-86604`
/// that have no gore body and are in neither `npc_hit_dust`'s live lane nor
/// `npc_death_dust`'s g59/g60 lanes. Called once from `hit_effect_c` on
/// death; each arm keeps the C# count/type/arguments and draw order.
#[allow(clippy::too_many_arguments)]
fn death_dust_only_arm(
    npc: &Npc,
    npc_type: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    match npc_type {
        // `NPC.cs:83737-83769` — 583/584/585 fairies.
        583..=585 => fairy_death(npc, npc_type, dust, dust_ctx, rng, world),
        // `NPC.cs:85765-85780` — 653 (6 × type 174, gate 1.5/0.8).
        653 => critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 174, 1.5, 0.8),
        // `NPC.cs:85781-85814` — the lunar pillars 333-336: 50 × type 4,
        // alpha 150, the per-type tint.
        333..=336 => {
            let tint = match npc_type {
                333 => Color::new(73, 147, 221, 200),
                334 => Color::new(24, 146, 79, 200),
                335 => Color::new(194, 46, 50, 200),
                _ => Color::new(228, 200, 1, 200),
            };
            death_dust_single(
                npc, dust, dust_ctx, rng, world, hit_direction, 50, 4, 150, tint, 1.0,
            );
        }
        // `NPC.cs:85815-85831` — 537: 50 × type 32.
        537 => death_dust_single(
            npc, dust, dust_ctx, rng, world, hit_direction, 50, 32, 0, Color::default(), 1.0,
        ),
        // `NPC.cs:86024-86040` — 304 HoppinJack: 60 × type 189, scale 1.3.
        304 => death_dust_single(
            npc, dust, dust_ctx, rng, world, hit_direction, 60, 189, 0, Color::default(), 1.3,
        ),
        // `NPC.cs:86126-86142` — 204: 50 × type 4, alpha 100, green tint.
        204 => death_dust_single(
            npc, dust, dust_ctx, rng, world, hit_direction, 50, 4, 100,
            Color::new(149, 208, 104, 255), 1.0,
        ),
        // `NPC.cs:86195-86210` — 355/358/654: 6 × type 198, gate 1.5/0.8.
        355 | 358 | 654 => {
            critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 198, 1.5, 0.8)
        }
        // `NPC.cs:86211-86231` — 677 Shimmer Slime.
        677 => shimmer_arrow_death_dust(npc, dust, dust_ctx, rng, world, hit_direction),
        // `NPC.cs:86280-86295` — 356: 6 × type 199, gate 1.5/0.8.
        356 => critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 199, 1.5, 0.8),
        // `NPC.cs:86296-86311` — 484-487: 6 × type 248+(type-484), gate 1.2/0.7.
        484..=487 => critter_gated_dust(
            npc, dust, dust_ctx, rng, world, hit_direction, 248 + npc_type - 484, 1.2, 0.7,
        ),
        // `NPC.cs:86312-86327` — 357: 6 × type 200, gate 1.2/0.7.
        357 => critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 200, 1.2, 0.7),
        // `NPC.cs:86328-86343` — 606: 6 × type 124, gate 1.2/0.7.
        606 => critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 124, 1.2, 0.7),
        // `NPC.cs:86344-86359` — 377: 6 × type 40, gate 1.2/0.7.
        377 => critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 40, 1.2, 0.7),
        // `NPC.cs:86498-86513` — 141 Toxic Sludge: 50 × type 4, this.alpha,
        // the (210,230,140) tint.
        141 => death_dust_single(
            npc, dust, dust_ctx, rng, world, hit_direction, 50, 4, npc.alpha as i32,
            Color::new(210, 230, 140, 255), 1.0,
        ),
        _ => {}
    }
}

/// The 604 LadyBug death (`NPC.cs:86232-86255`, sites 551-552): the shared
/// critter gated-dust burst, then TWO independent `Next(2) == 0`-gated gores
/// 1148/1149 at position (each gate draws before its conditional spawn).
/// Scale defaults to 1.
fn ladybug_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 198, 1.5, 0.8);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, pos, vel, 1148, 1.0); // :86249
    }
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, pos, vel, 1149, 1.0); // :86253
    }
}

/// The 669 Stinkbug death (`NPC.cs:86256-86279`, sites 553-554): the shared
/// critter gated-dust burst, then TWO independent `Next(2) == 0`-gated gores
/// 1275/1276 at position. Same shape as the LadyBug, different types.
fn stinkbug_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
) {
    critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, 198, 1.5, 0.8);
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, pos, vel, 1275, 1.0); // :86273
    }
    if rng.next_max(2) == 0 {
        gore.new_gore(rng, world, pos, vel, 1276, 1.0); // :86277
    }
}

/// The 359 Snail / 360 GlowingSnail / 655 MagmaSnail hit/death
/// (`NPC.cs:86370-86430`, sites 555-559): the gated-dust burst runs ONLY on
/// death (`life <= 0`), but the gores spawn on EVERY hit (they sit OUTSIDE
/// the death block). The 359 spawns 547/548 (type-201 dust), the 360 spawns
/// 549/550 (type-202 dust), the 655 spawns 1256 (type-174 dust); all use the
/// 1.2/0.7 gated scales. `gore_types` is the per-arm list.
fn snail_hit(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    dust_type: i32,
    gore_types: &[i32],
) {
    // The dust burst is death-only.
    if npc.hp <= 0 {
        critter_gated_dust(npc, dust, dust_ctx, rng, world, hit_direction, dust_type, 1.2, 0.7);
    }
    // The gores fire on every hit.
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    for &ty in gore_types {
        gore.new_gore(rng, world, pos, vel, ty, npc.scale);
    }
}

/// W7 lane12 B4 - the snail arms' HIT-half gore bodies for the strike lane.
/// `snail_hit` above runs from the death pass only; the g62 strike replay
/// (`npc_hit_dust::replay_hit_dust`) owns the strike's dust but has no snail
/// arm, so a living snail's every-strike gores never spawned. The C# draws
/// nothing for them (`Gore.NewGore` at `:86388`/`:86409`/`:86430` has
/// constant arguments - only the pool's two kicks), so this seam reads the
/// snapshot's position/velocity/scale and spawns in C# order.
///
/// Only `life > 0` hits reach here: the killing blow's snapshot is replayed
/// by the death pass (`snail_hit`'s dust + gores), so no double spawn.
pub(crate) fn hit_half_gore_bodies(
    npc_type: i32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    scale: f32,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let gore_types: &[i32] = match npc_type {
        // `:86388-86389` - the 359 Snail: 547 + 548.
        359 => &[547, 548],
        // `:86409-86410` - the 360 GlowingSnail: 549 + 550.
        360 => &[549, 550],
        // `:86430` - the 655 MagmaSnail: 1256.
        655 => &[1256],
        _ => return,
    };
    let pos = Vec2::new(x, y);
    let vel = Vec2::new(vx, vy);
    for &ty in gore_types {
        gore.new_gore(rng, world, pos, vel, ty, scale);
    }
}

/// The 154 IceTortoise death (`NPC.cs:86432-86453`, site 560): the 50-dust
/// type-67 burst (SpeedX/Y = `base.velocity`, alpha 90, scale 1.5, then
/// noGravity + velocity ×0.2 post-writes), then the single gore 180 at
/// position.
fn ice_tortoise_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    // `:86446-86448` — the 50-dust type-67 burst (velocity-scaled).
    for _ in 0..50 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 67, npc.vx, npc.vy, 90,
            Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.2;
    }
    gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), 180, npc.scale); // :86453
}

/// The 121 Slimer death (`NPC.cs:86552-86583`, site 561): the 50-dust
/// type-14 burst (SpeedX `hitDirection`, SpeedY 0, alpha/color from the NPC,
/// velocity ×2 post-write), then the NPC-81 spawn seam (RETURNED) and the
/// single gore 94 via `NewGoreDirect` with `alpha = this.alpha` post-write.
/// The 81 CorruptSlime shares the dust burst but spawns baby slimes (no
/// gore) — see [`corrupt_slime_death`] below.
///
/// `this.color` stand-in: the 81/121 slimes set NO color in `SetDefaults`
/// (`NPC.cs:9838-9851` / `:10466`), so the dust color is `Color::default()`;
/// `alpha` rides `npc.alpha` (55 in SetDefaults).
fn slimer_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    outcome: &mut HitEffectOutcomeC,
    net_mode: i32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    let alpha = npc.alpha as i32;
    // `:86563-86568` — the 50-dust type-14 burst (velocity x2).
    for _ in 0..50 {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 14, hit_direction, 0.0, alpha,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).velocity *= 2.0;
    }
    // `:86569` — everything below is inside `if (Main.netMode != 1)`.
    if net_mode == 1 {
        return;
    }
    // A03-0063 / `NPC.cs:86573-86577`: the C# `NewNPC(..., 81)` precedes the
    // gore-94 draw; its `getGoodWorld` roll (`NPC.cs:81731`) is paid HERE
    // BEFORE the gore's kicks, not in the consumer after gore 94.
    crate::world_sim::npcs::ftw_new_npc_draw(
        rng,
        world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
    );
    // `:86571-86577` — the NPC-81 spawn seam (the anchor is the C#'s
    // `(int)(pos.X + width/2), (int)(pos.Y + height)`). The division is the
    // INTEGER `width / 2` and BOTH coordinates truncate (W7 lane12 F5).
    let anchor_x = (npc.x + (w as i32 / 2) as f32) as i32 as f32;
    let anchor_y = (npc.y + h) as i32 as f32;
    outcome.slimer_spawn = Some((anchor_x, anchor_y));
    // `:86577` — the gore 94 + the alpha copy (NewGoreDirect == new_gore).
    let idx = gore.new_gore(rng, world, pos, Vec2::new(npc.vx, npc.vy), 94, npc.scale);
    gore.slot_mut(idx).alpha = alpha;
}

/// The 81 CorruptSlime death (`NPC.cs:86561-86601`, the `type == 81` half of
/// the shared 81/121 arm): the shared 50-dust type-14 burst (SpeedX
/// `hitDirection`, SpeedY 0, alpha/color from the NPC, velocity ×2 post-write),
/// then — only when `scale >= 1` — the baby-slime spawn seam (RETURNED as
/// [`HitEffectOutcomeC::corrupt_slime_spawn`]). Unlike the 121 there is NO
/// gore: `:86584` is an `else if (scale >= 1f)` with no `Gore.NewGore`.
///
/// `this.color` stand-in: the 81 sets NO color in `SetDefaults`
/// (`NPC.cs:10466`), so the dust color is `Color::default()`; `alpha` rides
/// `npc.alpha` (55 in SetDefaults).
fn corrupt_slime_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    hit_direction: f32,
    outcome: &mut HitEffectOutcomeC,
    net_mode: i32,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    let alpha = npc.alpha as i32;
    // `:86563-86568` — the 50-dust type-14 burst (velocity x2); gated when a
    // death-dust lane owns the 81's burst (keep-one).
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 50) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, 14, hit_direction, 0.0, alpha,
            Color::default(), 1.0,
        );
        dust.slot_mut(idx).velocity *= 2.0;
    }
    // `:86584-86601` — the baby-slime spawn seam: `else if (scale >= 1f)`
    // inside the `Main.netMode != 1` block (`:86569`). The anchor is the
    // C#'s `(int)(pos.X + width/2), (int)(pos.Y + height)` (INTEGER
    // width/2, both coords truncate — the `slimer_spawn` rule).
    if net_mode != 1 && npc.scale >= 1.0 {
        let anchor_x = (npc.x + (w as i32 / 2) as f32) as i32 as f32;
        let anchor_y = (npc.y + h) as i32 as f32;
        outcome.corrupt_slime_spawn = Some((anchor_x, anchor_y));
    }
}

/// `NPC.HitEffect(hitDirection, dmg)` (`NPC.cs:82647+`) — wave C: the third
/// batch of gore sites, `:83196-86604` (sites 1-561; the `:86605+` overrun
/// was deleted per f5 research/111 §8 — f5's `npc_hit_effect_d.rs` owns it).
/// `npc.hp` is `this.life` AT THE CALL
/// (the strike writes it before calling, `:82474`/`:82480`); the death (`life <= 0`)
/// halves carry gore here, plus the 437 tablet's `dmg == 9999.0` burst (a
/// dmg-gated arm, not life-gated). `hit_direction` is the C# `hitDirection`
/// (a velocity offset for the dust, no extra draw); `dmg` rides the tablet
/// gate (the dmg-scaled hit-half dust loops are the wiring wave's).
///
/// The wiring wave folds the dispatch into the wave-A/B `StrikeNPC_Inner`
/// claim. Returns the roster side-effects the wiring caller owes
/// ([`HitEffectOutcomeC`]).
pub fn hit_effect_c(
    npc: &mut Npc,
    npc_type: i32,
    hit_direction: f32,
    dmg: f64,
    gore: &mut GorePool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) -> HitEffectOutcomeC {
    // A03-0063 — the solo/headless wrapper: `Main.netMode == 0`.
    hit_effect_c_net(
        npc, npc_type, hit_direction, dmg, gore, dust, dust_ctx, rng, world, 0,
    )
}

/// [`hit_effect_c`] with the live `Main.netMode` (`1` = client): the 121
/// Slimer `NewNPC(..., 81)` For-the-Worthy roll and its gore 94
/// (`NPC.cs:86569-86583`) are inside `if (Main.netMode != 1)` and the FTW
/// roll precedes the gore (A03-0063).
#[allow(clippy::too_many_arguments)]
pub fn hit_effect_c_net(
    npc: &mut Npc,
    npc_type: i32,
    hit_direction: f32,
    dmg: f64,
    gore: &mut GorePool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    net_mode: i32,
) -> HitEffectOutcomeC {
    let mut outcome = HitEffectOutcomeC::default();
    // F191 c1189/c1190 — the port's `cs_id()` returns the true vanilla
    // `NPC.type` for these kinds (Sharkron2 = 373 via WIRE_IDS; DukeFishron
    // = 370; the Golem parts GolemHead/GolemFistLeft/GolemFistRight/
    // GolemHeadFree = 246/247/248/249 — `npc/data.rs`). The C# `HitEffect`
    // arms key on that same true vanilla `NPC.type` (`NPC.cs:85317-85338`
    // 372/373; `:86059-86113` 245-249). The remap below is therefore a
    // no-op guard that keeps the dispatch explicit.
    let npc_type = match npc.kind {
        NpcKind::Sharkron2 => 373,
        NpcKind::GolemHead => 246,
        NpcKind::GolemFistLeft => 247,
        NpcKind::GolemFistRight => 248,
        NpcKind::GolemHeadFree => 249,
        _ => npc_type,
    };
    // `:83196-83244` — the 551 Betsy arm; this module owns the FLIPPED
    // (`spriteDirection == -1`) death branch only (the non-flipped branch
    // is wave B's).
    if npc_type == 551 && npc.hp <= 0 && npc.sprite_dir == -1 {
        betsy_flipped_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83245-83268` — the 572/573 DD2 Kobold Walker arm (sites 81-85).
    if (npc_type == 572 || npc_type == 573) && npc.hp <= 0 {
        // `:83256-83257` — the death stops the tracked localAI[0]/[1] loops.
        outcome.stop_local_ai_sounds[0] = true;
        outcome.stop_local_ai_sounds[1] = true;
        kobold_walker_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83270-83293` — the 574/575 DD2 Kobold Flyer arm (sites 86-90).
    if (npc_type == 574 || npc_type == 575) && npc.hp <= 0 {
        // `:83281` — the death stops the tracked localAI[2] loop.
        outcome.stop_local_ai_sounds[2] = true;
        kobold_flyer_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83295-83316` — the 570/571 DD2 Drakin arm (sites 91-95).
    if (npc_type == 570 || npc_type == 571) && npc.hp <= 0 {
        drakin_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83318-83338` — the 568/569 DD2 Wither Beast arm (sites 96-100).
    if (npc_type == 568 || npc_type == 569) && npc.hp <= 0 {
        wither_beast_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83340-83371` — the 558/559/560 DD2 Wyvern arm (sites 101-107).
    if (npc_type == 558 || npc_type == 559 || npc_type == 560) && npc.hp <= 0 {
        wyvern_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83373-83413` — the 566/567 DD2 Skeleton arm (sites 108-114, all
    // six coin-gates).
    if (npc_type == 566 || npc_type == 567) && npc.hp <= 0 {
        skeleton_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83415-83450` — the 576/577 DD2 Ogre arm: the FLIPPED branch
    // (`spriteDirection == -1`, sites 115-120) vs the non-flipped branch
    // (sites 121-126).
    if (npc_type == 576 || npc_type == 577) && npc.hp <= 0 {
        if npc.sprite_dir == -1 {
            ogre_flipped_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
        } else {
            ogre_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
        }
    }
    // `:83452-83479` — the 564/565 DD2 Dark Mage arm (sites 127-137, all
    // eleven gores).
    if (npc_type == 564 || npc_type == 565) && npc.hp <= 0 {
        dark_mage_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83481-83500` — the 578 DD2 Lightning Bug arm (sites 138-141).
    if npc_type == 578 && npc.hp <= 0 {
        lightning_bug_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83502-83528` — the 620 Goblin Shark arm (sites 142-145).
    if npc_type == 620 && npc.hp <= 0 {
        goblin_shark_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83530-83556` — the 619 Blood Squid arm (sites 146-149).
    if npc_type == 619 && npc.hp <= 0 {
        blood_squid_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83558-83592` — the 618 Blood Nautilus arm (sites 150-161, all
    // twelve gores).
    if npc_type == 618 && npc.hp <= 0 {
        blood_nautilus_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83594-83640` — the 541 Sand Elemental arm (sites 162-165).
    if npc_type == 541 && npc.hp <= 0 {
        sand_elemental_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83642-83694` — the 546 Tumbleweed arm (sites 166-168).
    if npc_type == 546 && npc.hp <= 0 {
        tumbleweed_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83696-83711` — the 378 ChatteringTeethBomb arm: the death half only
    // here (20× dust 7); the live half rides `npc_hit_dust`'s 378 arm.
    if npc_type == 378 && npc.hp <= 0 {
        chattering_teeth_bomb_death(npc, dust, dust_ctx, rng, world);
    }
    // `:83713-83718` — the 437 Cultist Tablet burst (sites 169-174), gated
    // on the exact `dmg == 9999.0` double compare (NOT life <= 0).
    if npc_type == 437 && dmg == 9999.0 {
        cultist_tablet_burst(npc, gore, rng, world);
    }
    // `:83771-83788` — the 513-515 Tomb Crawler arm (sites 175-177).
    if (513..=515).contains(&npc_type) && npc.hp <= 0 {
        tomb_crawler_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83790-83807` — the 510-512 Dune Splicer arm (sites 178-180).
    if (510..=512).contains(&npc_type) && npc.hp <= 0 {
        dune_splicer_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83809-83826` — the 621-623 Blood Eel arm (sites 181-183).
    if (621..=623).contains(&npc_type) && npc.hp <= 0 {
        blood_eel_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83828-83866` — the 518/416 Solar Spearman / Drakomire Rider arm
    // (sites 184-188).
    if (npc_type == 518 || npc_type == 416) && npc.hp <= 0 {
        solar_spearman_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83868-83907` — the 419 Solar Solenian arm (sites 189-194).
    if npc_type == 419 && npc.hp <= 0 {
        solar_solenian_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83909-83929` — the 412-414 Solar Crawltipede arm (sites 195-197).
    if (412..=414).contains(&npc_type) && npc.hp <= 0 {
        solar_crawltipede_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83931-83965` — the 415 Solar Flare arm (sites 198-201).
    if npc_type == 415 && npc.hp <= 0 {
        solar_flare_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:83967-84008` — the 417 Solar Sroller arm (sites 202-209, all eight
    // gores).
    if npc_type == 417 && npc.hp <= 0 {
        solar_sroller_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84010-84045` — the 418 Solar Corite arm (sites 210-214).
    // W7 lane12 B2 - the 418 Solar Corite arm (sites 210-214) is OWNED by
    // `world_sim/npcs.rs::style74_death_feed` (the W4-c12 aiStyle-74 feed,
    // the same C# arm). `npc_death_dust::lane_covers` excludes 388/418 for
    // exactly that reason; dispatching here too would double every draw.

    // `:84098-84150` — the 426 Nebula Floater arm (sites 215-217).
    if npc_type == 426 && npc.hp <= 0 {
        nebula_floater_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, &mut outcome);
    }
    // `:84152-84191` — the 427 Nebula Soldier arm (sites 218-221).
    if npc_type == 427 && npc.hp <= 0 {
        nebula_soldier_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84193-84275` — the 429 Nebula Predictor arm (sites 222-226).
    if npc_type == 429 && npc.hp <= 0 {
        nebula_predictor_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, &mut outcome);
    }
    // `:84277-84317` — the 425 Nebula Beast arm (sites 227-233).
    if npc_type == 425 && npc.hp <= 0 {
        nebula_beast_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84319-84344` — the 428 Nebula Brain arm (sites 234-235).
    if npc_type == 428 && npc.hp <= 0 {
        nebula_brain_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84346-84384` — the 424 Vortex Soldier arm (sites 236-240).
    if npc_type == 424 && npc.hp <= 0 {
        vortex_soldier_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84386-84419` — the 423 Vortex Hornet arm (sites 241-243).
    if npc_type == 423 && npc.hp <= 0 {
        vortex_hornet_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84421-84454` — the 421 Vortex Larva arm (sites 244-246).
    if npc_type == 421 && npc.hp <= 0 {
        vortex_larva_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84456-84489` — the 420 Vortex Rider arm (sites 247-249).
    if npc_type == 420 && npc.hp <= 0 {
        vortex_rider_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84491-84559` — the 405/406 Stardust Cell arm: DEATH half only here
    // (hp <= 0) — the 60-dust type-229 ring plus the 405 -> 1-4 NPC-406
    // split seam; the live (`life > 0`) ring rides `npc_hit_dust` (405 | 406).
    if (npc_type == 405 || npc_type == 406) && npc.hp <= 0 {
        stardust_cell_death_ring(npc, npc_type, dust, dust_ctx, rng, world, &mut outcome);
    }
    // `:84561-84588` — the 409 Stardust Spider arm (sites 250-252).
    if npc_type == 409 && npc.hp <= 0 {
        stardust_spider_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84616-84649` — the 407 Stardust Cell arm (sites 253-258).
    if npc_type == 407 && npc.hp <= 0 {
        stardust_cell_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84724-84755` — the 411 Stardust Soldier arm (sites 259-263).
    if npc_type == 411 && npc.hp <= 0 {
        stardust_soldier_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84756-84817` — the 491 Flying Dutchman arm, COMPLETE: the HEAD block
    // (sites 264-274) + the full fan (sites 275-289) + the 855 loop (sites
    // 290-293) + the 854/853/856 loop (sites 294-302) + the full scatter
    // (sites 303-332) + the 120-dust tail + the projectile seam.
    if npc_type == 491 && npc.hp <= 0 {
        dutchman_death_head(npc, gore, rng, world);
        dutchman_death_fan(npc, gore, rng, world);
        dutchman_death_855(npc, gore, rng, world);
        dutchman_death_854(npc, gore, rng, world);
        dutchman_death_scatter(npc, gore, rng, world);
        dutchman_death_tail(npc, dust, dust_ctx, rng, world, &mut outcome);
    }
    // `:84819-84836` — the 492 Flying Dutchman cannon arm (sites 333-342).
    // Audit 4 p01625 c11362 — the style-75 orphan death already ran this
    // arm inline (`hit_effect_inline_done`): no replay.
    if npc_type == 492 && npc.hp <= 0 && !npc.hit_effect_inline_done {
        dutchman_cannon_death(npc, dust, dust_ctx, gore, rng, world);
    }
    // `:84838-84895` — the 524-527 Desert Ghoul arm (sites 343-348).
    if (524..=527).contains(&npc_type) && npc.hp <= 0 {
        desert_ghoul_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84897-84922` — the 528-529 Desert Lamia arm (sites 349-352).
    if (npc_type == 528 || npc_type == 529) && npc.hp <= 0 {
        desert_lamia_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84924-84944` — the 530/531 Desert Scorpion arm (sites 353-357).
    if (npc_type == 530 || npc_type == 531) && npc.hp <= 0 {
        desert_scorpion_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84946-84965` — the 532 Desert Beast arm (sites 358-361).
    if npc_type == 532 && npc.hp <= 0 {
        desert_beast_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:84991-85011` — the 460 Butcher arm (sites 362-366).
    if npc_type == 460 && npc.hp <= 0 {
        butcher_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85013-85033` — the 477 Mothron arm (sites 367-371).
    if npc_type == 477 && npc.hp <= 0 {
        mothron_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85035-85053` — the 479 Mothron Spawn arm (sites 372-374).
    if npc_type == 479 && npc.hp <= 0 {
        mothron_spawn_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85055-85075` — the 478 Mothron Egg arm (sites 375-378).
    if npc_type == 478 && npc.hp <= 0 {
        mothron_egg_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85077-85097` — the 466 Psycho arm (sites 379-383).
    if npc_type == 466 && npc.hp <= 0 {
        psycho_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85099-85119` — the 468 DrManFly arm (sites 384-388).
    if npc_type == 468 && npc.hp <= 0 {
        dr_man_fly_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85121-85141` — the 469 ThePossessed arm (sites 389-393).
    if npc_type == 469 && npc.hp <= 0 {
        the_possessed_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85143-85163` — the 463 Nailhead arm (sites 394-398).
    if npc_type == 463 && npc.hp <= 0 {
        nailhead_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85165-85185` — the 461 CreatureFromTheDeep arm (sites 399-403).
    if npc_type == 461 && npc.hp <= 0 {
        creature_from_the_deep_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85187-85207` — the 462 Fritz arm (sites 404-408).
    if npc_type == 462 && npc.hp <= 0 {
        fritz_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85209-85227` — the 379/438 Cultist Archer / Devote arm (sites
    // 409-411). c11396: a 438 devotee orphan-killed in `style83_step`
    // already burned the 30-dust + 3-gore HitEffect() lane inline at its
    // own AI turn (`hit_effect_inline_done`), so the batched death pass
    // must skip the replay (one C# statement, one draw set).
    if (npc_type == 379 || npc_type == 438) && npc.hp <= 0 && !npc.hit_effect_inline_done {
        cultist_archer_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85229-85265` — the 439 Cultist Boss arm (sites 412-418+, the bone
    // loop's count is variable).
    if npc_type == 439 && npc.hp <= 0 {
        cultist_boss_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85267-85285` — the 440 Cultist Boss Clone arm (sites 419-421+).
    if npc_type == 440 && npc.hp <= 0 {
        cultist_clone_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85287-85315` — the 454-459 Cultist Dragon arm (sites 422-424+).
    if (454..=459).contains(&npc_type) && npc.hp <= 0 {
        cultist_dragon_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85317-85338` — the 372/373 Sharkron arm (sites 425-428).
    // F191 c1189 — OWNED by `world_sim/npcs.rs::style74_death_feed`
    // (a04-s121-4, the same C# arm: the 75 dust then the 4 gores). The
    // 388/418 precedent above: dispatching here too would double every
    // gore. The `Sharkron2 => 373` normalization above keeps the Sharkron2
    // cs_id 373 (its own value; DukeFishron is 370) out of the 370 Duke
    // Fishron arm below; the
    // `sharkron_death` helper stays for its direct-gore witness.
    // `:85340-85367` — the 371 Detonating Bubble arm: DEATH half only (the
    // 60-dust type-212 ring; the every-hit `PlaySound(4, …3)` is the
    // NPCDeath3 cue the death pass already plays and `capture_hit_dust`
    // queues for landed hits).
    if npc_type == 371 && npc.hp <= 0 {
        detonating_bubble_death(npc, dust, dust_ctx, rng, world);
    }
    // `:85369-85390` — the 370 Duke Fishron arm (sites 429-434).
    if npc_type == 370 && npc.hp <= 0 {
        duke_fishron_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85392-85411` — the 381 BrainScrambler arm (sites 435-438).
    if npc_type == 381 && npc.hp <= 0 {
        brain_scrambler_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85413-85431` — the 382/390 RayGunner / ScutlixRider arm (sites
    // 439-441).
    if (npc_type == 382 || npc_type == 390) && npc.hp <= 0 {
        ray_gunner_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85433-85451` — the 383 MartianOfficer arm (sites 442-444).
    if npc_type == 383 && npc.hp <= 0 {
        martian_officer_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85473-85491` — the 385 GrayGrunt arm (sites 445-447).
    if npc_type == 385 && npc.hp <= 0 {
        gray_grunt_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85493-85511` — the 386 MartianEngineer arm (sites 448-450).
    if npc_type == 386 && npc.hp <= 0 {
        martian_engineer_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85513-85534` — the 387 MartianTurret arm (sites 451-453).
    if npc_type == 387 && npc.hp <= 0 {
        martian_turret_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85536-85559` — the 520 MartianWalker arm (sites 454-458).
    if npc_type == 520 && npc.hp <= 0 {
        martian_walker_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85561-85579` — the 389 GigaZapper arm (sites 459-461).
    if npc_type == 389 && npc.hp <= 0 {
        giga_zapper_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85581-85611` — the 388 MartianDrone arm (sites 462-463).
    // W7 lane12 B2 - the 388 MartianDrone arm (sites 462-463) is OWNED by
    // `world_sim/npcs.rs::style74_death_feed` (the W4-c12 aiStyle-74 feed,
    // the same C# arm). `npc_death_dust::lane_covers` excludes 388/418 for
    // exactly that reason; dispatching here too would double every draw.

    // `:85613-85643` — the 399 MartianProbe arm (sites 464-465).
    if npc_type == 399 && npc.hp <= 0 {
        martian_probe_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85645-85663` — the 391 Scutlix arm (sites 466-468).
    if npc_type == 391 && npc.hp <= 0 {
        scutlix_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85665-85701` — the 392/393/394/395 Martian Saucer family arm
    // (sites 469-476; the 392 saucer spawns no gore).
    // Audit 4 p01625 c11362 — a style-75 ORPHAN death already ran this arm
    // inline (`hit_effect_inline_done`; dust burned by `style75_step`): no
    // replay. A strike/death-pass kill keeps the canonical arm.
    if (npc_type == 392 || npc_type == 393 || npc_type == 394 || npc_type == 395)
        && npc.hp <= 0
        && !npc.hit_effect_inline_done
    {
        martian_saucer_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85703-85725` — the 482/483 GraniteGolem/Flyer arm (sites 477-480;
    // the 483 flyer spawns no gore).
    if (npc_type == 482 || npc_type == 483) && npc.hp <= 0 {
        granite_golem_death(npc, npc_type, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85727-85746` — the 631 RockGolem arm (sites 481-484).
    if npc_type == 631 && npc.hp <= 0 {
        rock_golem_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85832-85889` — the party Blue Slime confetti (sites 485-489+); the
    // gate is type==1 && ai[1]==1345, and it fires on EVERY hit (the count
    // triples on death), so it is NOT life-gated here.
    if npc_type == 1 && npc.ai[1] == 1345.0 {
        party_slime_confetti(npc, dust, dust_ctx, gore, rng, world);
    }
    // `:85858-85890` — the slime family (1/16/71/244/535) DEATH half: the
    // 50x dust-4 burst (`2*hitDirection, -2f, alpha, this.color`) plus the
    // 16's `Next(2)+2` Baby Slime seam. The `life > 0` half (`dmg/lifeMax
    // *100` dust-4) is npc_hit_dust's `1 | 16 | 71 | 244 | 535` arm.
    if matches!(npc_type, 1 | 16 | 71 | 244 | 535) && npc.hp <= 0 {
        slime_family_death(npc, npc_type, dust, dust_ctx, rng, world, hit_direction, &mut outcome);
    }
    // `:85910-85930` — the 305-314 Scarecrow arm (sites 490-494).
    if (305..=314).contains(&npc_type) && npc.hp <= 0 {
        scarecrow_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85932-85951` — the 327 Pumpking arm (sites 495-503).
    if npc_type == 327 && npc.hp <= 0 {
        pumpking_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85974-85980` — the 345 IceQueen arm (sites 504-508).
    if npc_type == 345 && npc.hp <= 0 {
        ice_queen_death(npc, gore, rng, world);
    }
    // `:85953-85972` — the 325 MourningWood arm (sites 509-515).
    if npc_type == 325 && npc.hp <= 0 {
        mourning_wood_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:85982-86005` — the 344 Everscream arm (sites 516-524, both loops).
    if npc_type == 344 && npc.hp <= 0 {
        everscream_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:86041-86057` — the 302 SlimeMasked arm (site 525).
    if npc_type == 302 && npc.hp <= 0 {
        slime_masked_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:86059-86113` — the 245-249 Golem family arm. The 245 body (sites
    // 526-538), the 249 free head (sites 539-545) and the 247/248 fists
    // (sites 546-548) spawn gores; the 246 head spawns a 249
    // (`NPC.cs:86068-86073`, `NewNPC((int)Center.X, (int)position.Y + height,
    // 249, whoAmI)` — returned as the consumer's roster seam, no dust/gore
    // here). The vanilla types arrive from the `npc_type` normalization at
    // the head of this function.
    if npc.hp <= 0 {
        if npc_type == 245 {
            golem_body_random_gores(npc, dust, dust_ctx, gore, rng, world, hit_direction);
        } else if npc_type == 246 {
            outcome.golem_head_free_spawn = true;
        } else if npc_type == 249 {
            golem_head_free_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
        } else if npc_type == 247 || npc_type == 248 {
            golem_fist_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
        }
    }
    // `:86161-86209` — the 243 IceGolem arm (site 549).
    if npc_type == 243 && npc.hp <= 0 {
        ice_golem_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:86143-86159` — the 225 UmbrellaSlime arm (site 550).
    if npc_type == 225 && npc.hp <= 0 {
        umbrella_slime_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:86232-86254` — the 604 LadyBug arm (sites 551-552).
    if npc_type == 604 && npc.hp <= 0 {
        ladybug_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:86256-86278` — the 669 Stinkbug arm (sites 553-554).
    if npc_type == 669 && npc.hp <= 0 {
        stinkbug_death(npc, dust, dust_ctx, gore, rng, world, hit_direction);
    }
    // `:86370-86430` — the 359/360/655 snail arms (sites 555-559); the gores
    // fire on EVERY hit (the dust is death-only), so NOT life-gated here.
    if npc_type == 359 {
        snail_hit(npc, dust, dust_ctx, gore, rng, world, hit_direction, 201, &[547, 548]);
    }
    if npc_type == 360 {
        snail_hit(npc, dust, dust_ctx, gore, rng, world, hit_direction, 202, &[549, 550]);
    }
    if npc_type == 655 {
        snail_hit(npc, dust, dust_ctx, gore, rng, world, hit_direction, 174, &[1256]);
    }
    // A02-0016 / `NPC.cs:83737-83769`, `:85765-85831`, `:86024-86040`,
    // `:86126-86142`, `:86195-86359`, `:86498-86513` — the death-dust-only
    // arms (no gore bodies, no death-dust lane coverage): 141/204/304/537/
    // 333-336/653, 355-358/654/677/484-487/606/377 and 583-585 fairies.
    if npc.hp <= 0 {
        death_dust_only_arm(npc, npc_type, dust, dust_ctx, rng, world, hit_direction);
    }
    // `:86432-86454` — the 154 IceTortoise arm (site 560).
    if npc_type == 154 && npc.hp <= 0 {
        ice_tortoise_death(npc, dust, dust_ctx, gore, rng, world);
    }
    // `:86552-86603` — the 81/121 CorruptSlime/Slimer arm: both halves pay the
    // shared 50-dust type-14 death burst; only the 121 spawns a gore (site 561)
    // + the NPC-81 seam, and only the 81 (scale>=1) returns the baby-spawn
    // seam (`:86584-86601`).
    if npc_type == 121 && npc.hp <= 0 {
        slimer_death(npc, dust, dust_ctx, gore, rng, world, hit_direction, &mut outcome, net_mode);
    }
    if npc_type == 81 && npc.hp <= 0 {
        corrupt_slime_death(npc, dust, dust_ctx, rng, world, hit_direction, &mut outcome, net_mode);
    }
    outcome
}

// ---- witness tests (WRITTEN, NOT RUN — code-only mode, no compiler) ----
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn air() -> World {
        World::new("t".into(), 400, 400)
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
        }
    }

    /// A DD2-boss-shaped stand-in: the unported kinds ride a placeholder
    /// kind with the C# box through `size_override` (the wave-A `boss`
    /// precedent). Betsy's box is 232x156 (`NPC.cs` SetDefaults case 551).
    fn boss(x: f32, y: f32, w: f32, h: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 100, 0.0);
        n.size_override = Some((w, h));
        n.hp = 0;
        n.scale = 1.0;
        n.sprite_dir = -1;
        n
    }

    /// c12438/c12439 — the gore-lane witness with its REAL kind (so
    /// `death_dust_count` sees the true `cs_id` and the keep-one gate fires
    /// for lane-owned kinds) and the C# box through `size_override`.
    fn real_boss(kind: NpcKind, x: f32, y: f32, w: f32, h: f32) -> Npc {
        let mut n = Npc::new(kind, x, y, 100, 0.0);
        n.size_override = Some((w, h));
        n.hp = 0;
        n.scale = 1.0;
        n.sprite_dir = -1;
        n
    }

    /// `NPC.cs:83232-83241` — the flipped Betsy death spawns the 10 body
    /// gores with the flipped anchors, in source order, at velocity =
    /// base.velocity (+ the NewGore kicks) and scale = this.scale.
    #[test]
    fn w4_f10_the_betsy_flipped_death_spawns_the_ten_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 232.0, 156.0);
        n.vx = 2.0;
        n.vy = -1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        betsy_flipped_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..10].iter().map(|g| g.gore_type).collect();
        assert_eq!(
            types,
            vec![1079, 1080, 1080, 1081, 1082, 1083, 1084, 1085, 1085, 1086]
        );
        // The flipped anchors (position + offset), the first gore at (276,154).
        assert_eq!(gore.slot(0).position, Vec2::new(100.0 + 176.0, 100.0 + 54.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(9).position, Vec2::new(100.0 + 142.0, 100.0 + 36.0));
        // The 20-dust type-5 death burst ran first (the pool holds the dust).
        let dust_active = dust.slots().iter().filter(|d| d.active).count();
        assert!(dust_active >= 15, "the death burst spawned: {dust_active}");
    }

    /// `NPC.cs:83232-83241` — the flipped branch draws ONLY the NewGore
    /// kicks per gore (the types are data); the twin replay mirrors the
    /// 20-dust census then the 10 gores' two kicks each on the strike stream.
    #[test]
    fn w4_f10_the_betsy_flipped_death_draws_only_the_kicks() {
        let w = air();
        let n = boss(100.0, 100.0, 232.0, 156.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(3);
        betsy_flipped_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        // The twin: 20 type-5 dusts (6 default-block draws each; type 5 hits
        // no tweak, Dust.cs:214-252) then 10 gores x 2 kicks.
        let mut twin = UnifiedRandom::new(3);
        let (bw, bh) = (232, 156);
        for _ in 0..20 {
            let _px = twin.next_max(bw - 4);
            let _py = twin.next_max(bh - 4);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        for _ in 0..10 {
            let _ky = twin.next_range(10, 31); // NewGore Y kick
            let _kx = twin.next_range(-20, 21); // NewGore X kick
        }
        assert_eq!(rng.peek(), twin.peek(), "the flipped death mirrors the C# draws");
    }

    /// `NPC.cs:83262-83267` — the Kobold Walker death: 5 gores
    /// 993/996/995/994/994 at Center-(10,10) with the +0/+20/+20/+34/+34
    /// Y ladder, after the 20-dust burst.
    #[test]
    fn w4_f10_the_kobold_walker_death_spawns_the_five_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 46.0);
        n.vx = 1.5;
        n.vy = -0.5;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(9);
        kobold_walker_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, -1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![993, 996, 995, 994, 994]);
        // Center = (120,123); vector6 = (110,113).
        assert_eq!(gore.slot(0).position, Vec2::new(110.0, 113.0));
        assert_eq!(gore.slot(1).position, Vec2::new(110.0, 133.0));
        assert_eq!(gore.slot(3).position, Vec2::new(110.0, 147.0));
        assert_eq!(gore.slot(4).position, Vec2::new(110.0, 147.0));
    }

    /// `NPC.cs:83287-83292` — the Kobold Flyer death: 5 gores
    /// 1050-1054 at Center-(30,10) with the +10/+30/+30/+0/+0 Y ladder.
    #[test]
    fn w4_f10_the_kobold_flyer_death_spawns_the_five_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 54.0, 44.0);
        n.vx = -2.0;
        n.vy = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(13);
        kobold_flyer_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![1050, 1051, 1052, 1053, 1054]);
        // Center = (127,122); vector7 = (97,112).
        assert_eq!(gore.slot(0).position, Vec2::new(97.0, 122.0));
        assert_eq!(gore.slot(1).position, Vec2::new(97.0, 142.0));
        assert_eq!(gore.slot(3).position, Vec2::new(97.0, 112.0));
        assert_eq!(gore.slot(4).position, Vec2::new(97.0, 112.0));
    }

    /// `NPC.cs:83245-83293` — both kobold arms draw the 20-dust census then
    /// only the NewGore kicks (5 gores x 2); the twin replay pins the stream.
    #[test]
    fn w4_f10_the_kobold_deaths_mirror_the_csharp_draws() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 46.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(21);
        kobold_walker_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let mut twin = UnifiedRandom::new(21);
        for _ in 0..20 {
            let _px = twin.next_max(36);
            let _py = twin.next_max(42);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        for _ in 0..5 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the walker death mirrors the C# draws");
    }

    /// `NPC.cs:83256-83257` (572/573: `localAI[0]`/`localAI[1]`) and `:83281`
    /// (574/575: `localAI[2]`): the death returns the tracked-sound stop slots.
    #[test]
    fn w4_f10_the_kobold_deaths_request_the_localai_sound_stops() {
        let w = air();
        for (ty, want) in [
            (572, [true, true, false]),
            (573, [true, true, false]),
            (574, [false, false, true]),
            (575, [false, false, true]),
        ] {
            let mut n = boss(100.0, 100.0, 40.0, 46.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(5);
            let out = hit_effect_c(
                &mut n, ty, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w,
            );
            assert_eq!(out.stop_local_ai_sounds, want, "type {ty}");
        }
    }

    /// `NPC.cs:83310-83315` — the Drakin death's per-tier base: 570 rides
    /// 1075, 571 rides 979; the type order is base/+2/+2/+3/+1.
    #[test]
    fn w4_f10_the_drakin_death_uses_the_per_tier_base() {
        let w = air();
        for (ty, base) in [(570, 1075), (571, 979)] {
            let n = boss(100.0, 100.0, 60.0, 48.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(17);
            drakin_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
            assert_eq!(
                types,
                vec![base, base + 2, base + 2, base + 3, base + 1],
                "tier {ty}"
            );
            assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
            assert_eq!(gore.slot(4).position, Vec2::new(100.0, 134.0));
        }
    }

    /// `NPC.cs:83333-83337` — the Wither Beast death: the fixed type order
    /// 1020/1021/1023/1022/1022 (1023 precedes the 1022 pair).
    #[test]
    fn w4_f10_the_wither_beast_death_keeps_the_fixed_type_order() {
        let w = air();
        let n = boss(100.0, 100.0, 66.0, 52.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(19);
        wither_beast_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, -1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![1020, 1021, 1023, 1022, 1022]);
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
        assert_eq!(gore.slot(4).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:83364-83370` — the Wyvern death's per-tier base and the
    /// +2/base/base/+4/+1/+3/+3 type order at the +0/+10/+24 Y ladder.
    #[test]
    fn w4_f10_the_wyvern_death_uses_the_per_tier_base() {
        let w = air();
        for (ty, base) in [(558, 974), (559, 1040), (560, 1045)] {
            let n = boss(100.0, 100.0, 60.0, 60.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(23);
            wyvern_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..7].iter().map(|g| g.gore_type).collect();
            assert_eq!(
                types,
                vec![base + 2, base, base, base + 4, base + 1, base + 3, base + 3],
                "tier {ty}"
            );
            assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
            assert_eq!(gore.slot(1).position, Vec2::new(100.0, 110.0));
            assert_eq!(gore.slot(4).position, Vec2::new(100.0, 124.0));
        }
    }

    /// `NPC.cs:83373-83413` — the Skeleton death: the 970 head always
    /// spawns; the six coin-gates draw Next(2) BEFORE the conditional spawn,
    /// so the stream advances even when a gate refuses. The twin replay pins
    /// the head kicks + all six gate draws regardless of the gate outcomes.
    #[test]
    fn w4_f10_the_skeleton_death_gates_draw_before_the_spawn() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 56.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(29);
        skeleton_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        // The head always lands (site 108).
        assert_eq!(gore.slot(0).gore_type, 970);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        // The twin: 20 type-236 dusts, the head's 2 kicks, then the six
        // Next(2) gates; a taken gate adds its 2 kicks.
        let mut twin = UnifiedRandom::new(29);
        for _ in 0..20 {
            let _px = twin.next_max(40);
            let _py = twin.next_max(52);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        let _ky = twin.next_range(10, 31);
        let _kx = twin.next_range(-20, 21);
        for _ in 0..6 {
            if twin.next_max(2) == 0 {
                let _gy = twin.next_range(10, 31);
                let _gx = twin.next_range(-20, 21);
            }
        }
        assert_eq!(rng.peek(), twin.peek(), "the skeleton gates mirror the C# draws");
        // Every spawned coin-gore is one of the six gate types.
        for g in gore.slots()[1..7].iter().filter(|g| g.active) {
            assert!(matches!(g.gore_type, 971 | 972 | 973), "gate type {}", g.gore_type);
        }
    }

    /// `NPC.cs:83430-83440` — the Ogre FLIPPED death: the head's Next(5)
    /// type gate draws first, the 1001/1002 gores get rotation = π, and the
    /// twin replay mirrors the census + the head gate + the six gores' kicks.
    #[test]
    fn w4_f10_the_ogre_flipped_death_rotates_the_two_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 96.0, 104.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(31);
        ogre_flipped_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        // The head is 1005 or 1006 (the Next(5) gate).
        assert!(matches!(gore.slot(0).gore_type, 1005 | 1006));
        assert_eq!(gore.slot(1).gore_type, 1000);
        assert_eq!(gore.slot(2).gore_type, 1001);
        assert_eq!(gore.slot(2).rotation, std::f32::consts::PI);
        assert_eq!(gore.slot(3).gore_type, 1002);
        assert_eq!(gore.slot(3).rotation, std::f32::consts::PI);
        assert_eq!(gore.slot(4).gore_type, 1003);
        assert_eq!(gore.slot(5).gore_type, 1004);
        // The twin: 20 type-273 dusts, the Next(5) head gate, then 6 gores'
        // kicks (the rotation writes draw nothing).
        let mut twin = UnifiedRandom::new(31);
        for _ in 0..20 {
            let _px = twin.next_max(92);
            let _py = twin.next_max(100);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        let _head_gate = twin.next_max(5);
        for _ in 0..6 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the ogre flipped death mirrors the C# draws");
    }

    /// `NPC.cs:83441-83449` — the Ogre NON-flipped death: the Next(5) head
    /// gate, the 6 non-flipped anchors, and NO rotation write on 1001/1002.
    #[test]
    fn w4_f10_the_ogre_non_flipped_death_has_no_rotation() {
        let w = air();
        let mut n = boss(100.0, 100.0, 96.0, 104.0);
        n.sprite_dir = 1;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(37);
        ogre_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert!(matches!(gore.slot(0).gore_type, 1005 | 1006));
        assert_eq!(gore.slot(0).position, Vec2::new(148.0, 100.0));
        assert_eq!(gore.slot(2).gore_type, 1001);
        assert_eq!(gore.slot(2).rotation, 0.0); // no π write in this branch
        assert_eq!(gore.slot(3).gore_type, 1002);
        assert_eq!(gore.slot(3).rotation, 0.0);
        assert_eq!(gore.slot(5).position, Vec2::new(132.0, 190.0));
    }

    /// `NPC.cs:83467-83478` — the Dark Mage death: 11 gores at base 1009,
    /// the +10 (1019) gore precedes the +7/+8/+9 trio, the +4 gore shifted
    /// -20 in X, and the Y ladder +0/+15/+35/+25.
    #[test]
    fn w4_f10_the_dark_mage_death_spawns_the_eleven_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 48.0, 64.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(41);
        dark_mage_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..11].iter().map(|g| g.gore_type).collect();
        assert_eq!(
            types,
            vec![1009, 1010, 1011, 1012, 1013, 1014, 1015, 1019, 1016, 1017, 1018]
        );
        // The +4 gore (index 4) is shifted -20 in X at +35 Y.
        assert_eq!(gore.slot(4).position, Vec2::new(80.0, 135.0));
        // The +10 gore (index 7) sits at +35 Y with no X shift.
        assert_eq!(gore.slot(7).position, Vec2::new(100.0, 135.0));
        // The +7/+8/+9 trio (indices 8-10) sits at +25 Y.
        assert_eq!(gore.slot(8).position, Vec2::new(100.0, 125.0));
        assert_eq!(gore.slot(10).position, Vec2::new(100.0, 125.0));
    }

    /// `NPC.cs:83496-83499` — the Lightning Bug death: the 999 head at
    /// position, then 998/998/997 at +10 Y.
    #[test]
    fn w4_f10_the_lightning_bug_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 34.0, 34.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        lightning_bug_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![999, 998, 998, 997]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 110.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 110.0));
    }

    /// `NPC.cs:83524-83527` — the Goblin Shark death: base 1183, the
    /// base/+2/+3/+1 type order at +0/+20/+20/+34 Y, after the 150-dust
    /// direct burst (velocity ×2.5, scale 1.7).
    #[test]
    fn w4_f10_the_goblin_shark_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 64.0, 44.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(47);
        goblin_shark_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![1183, 1185, 1186, 1184]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
        // The 150-dust burst ran (the pool holds the dust); the post-writes
        // set scale 1.7 on the live slots.
        let dust_active = dust.slots().iter().filter(|d| d.active).count();
        assert!(dust_active >= 100, "the burst spawned: {dust_active}");
        let live = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(live.scale, 1.7);
    }

    /// `NPC.cs:83552-83555` — the Blood Squid death: base 1179, the
    /// base/+2/+3/+1 type order, and the dust post-write is fadeIn = 1.7
    /// (NOT scale) — the shape differs from the Goblin Shark only there.
    #[test]
    fn w4_f10_the_blood_squid_death_uses_fade_in_not_scale() {
        let w = air();
        let n = boss(100.0, 100.0, 48.0, 48.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(53);
        blood_squid_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, -1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![1179, 1181, 1182, 1180]);
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
        // The live dust slots carry fadeIn 1.7 (the post-write); the scale
        // stays the NewDust roll x the 1.0 Scale arg (in [0.8, 1.2], never
        // the forced 1.7 the Goblin Shark arm writes).
        let live = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(live.fade_in, 1.7);
        assert!(live.scale <= 1.2, "scale stays the roll: {}", live.scale);
    }

    /// `NPC.cs:83558-83592` — the Blood Nautilus death: all twelve gores at
    /// base 1172, the first two type pairs alternate the Right.X-30 anchor
    /// with position, then +2/+3/+4/+4/+5/+5/+6/+6 at position; after the
    /// 200-dust burst (death scale 2.5).
    #[test]
    fn w4_f10_the_blood_nautilus_death_spawns_the_twelve_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 90.0, 90.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(59);
        blood_nautilus_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..12].iter().map(|g| g.gore_type).collect();
        assert_eq!(
            types,
            vec![1172, 1172, 1173, 1173, 1174, 1175, 1176, 1176, 1177, 1177, 1178, 1178]
        );
        // Right.X = 190; the alternation anchor is (160, 100).
        assert_eq!(gore.slot(0).position, Vec2::new(160.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(2).position, Vec2::new(160.0, 100.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 100.0));
        // The tail (indices 4-11) all sit at position.
        for i in 4..12 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
        // The 200-dust burst ran; the death post-write is scale 2.5.
        let dust_active = dust.slots().iter().filter(|d| d.active).count();
        assert!(dust_active >= 150, "the burst spawned: {dust_active}");
        let live = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(live.scale, 2.5);
    }

    /// `NPC.cs:83636-83639` — the Sand Elemental death: the 4 gores
    /// 960/961/963/962 (963 precedes 962) at +0/+20/+20/+40 Y, after the
    /// 30x2 tinted type-268 burst (tint (155,75,33,178), noGravity, scale
    /// 1.5, fadeIn 0.7).
    #[test]
    fn w4_f10_the_sand_elemental_death_tints_the_burst() {
        let w = air();
        let n = boss(100.0, 100.0, 60.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(61);
        sand_elemental_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![960, 961, 963, 962]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 140.0));
        // The tinted burst: (222,108,48,255) * 0.7 truncates to (155,75,33,178).
        let live = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(live.color, Color::new(155, 75, 33, 178));
        assert!(live.no_gravity);
        assert_eq!(live.scale, 1.5);
        assert_eq!(live.fade_in, 0.7);
    }

    /// `NPC.cs:83691-83693` — the Tumbleweed death: the 3 gores
    /// 964/965/966 at +0/+20/+20 Y, after the 20x2 tinted type-268 burst
    /// (tint (105,75,54,178)) and the 20-dust type-54 burst (alpha 50,
    /// scale 1.5, noGravity).
    #[test]
    fn w4_f10_the_tumbleweed_death_spawns_the_three_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 48.0, 48.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(67);
        tumbleweed_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![964, 965, 966]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
        // The tinted type-268 dust: (150,108,78,255) * 0.7 = (105,75,54,178).
        let tinted = dust.slots().iter().find(|d| d.active && d.dust_type == 268).unwrap();
        assert_eq!(tinted.color, Color::new(105, 75, 54, 178));
        assert_eq!(tinted.scale, 1.5);
        // The type-54 dust carries alpha 50 and noGravity.
        let t54 = dust.slots().iter().find(|d| d.active && d.dust_type == 54).unwrap();
        assert_eq!(t54.alpha, 50);
        assert!(t54.no_gravity);
    }

    /// `NPC.cs:83713-83718` — the Cultist Tablet burst: 6 gores 728-733 at
    /// Center-(10,10), each velocity UnitY.RotatedByRandom(2π)*5 (two
    /// NextDouble draws per gore BEFORE the kicks). The twin replay pins
    /// the 6x(2 rotation + 2 kick) draw sequence.
    #[test]
    fn w4_f10_the_cultist_tablet_burst_rotates_the_velocity() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 60.0);
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(71);
        cultist_tablet_burst(&n, &mut gore, &mut rng, &w);
        let types: Vec<i32> = gore.slots()[..6].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![728, 729, 730, 731, 732, 733]);
        // Center = (120,130); the anchor is (110,120).
        for i in 0..6 {
            assert_eq!(gore.slot(i).position, Vec2::new(110.0, 120.0));
        }
        // The twin: per gore two NextDouble (the rotation) then the two kicks.
        let mut twin = UnifiedRandom::new(71);
        for _ in 0..6 {
            let _a = twin.next_double();
            let _b = twin.next_double();
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the tablet burst mirrors the C# draws");
    }

    /// `NPC.cs:83771-83788` — the Tomb Crawler death: one gore per segment
    /// (513/514/515 -> 822/823/824) with the alpha copy, after the 50-dust
    /// type-250 burst. The color stand-in is default (the worm kinds set no
    /// SetDefaults color).
    #[test]
    fn w4_f10_the_tomb_crawler_death_maps_the_segments() {
        let w = air();
        for (ty, gore_ty) in [(513, 822), (514, 823), (515, 824)] {
            let mut n = boss(100.0, 100.0, 22.0, 22.0);
            n.alpha = 120;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(73);
            tomb_crawler_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            assert_eq!(gore.slot(0).gore_type, gore_ty, "segment {ty}");
            assert_eq!(gore.slot(0).alpha, 120);
            assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
            // The 50-dust type-250 burst ran.
            let dust_active = dust.slots().iter().filter(|d| d.active).count();
            assert!(dust_active >= 40, "the burst spawned: {dust_active}");
        }
    }

    /// `NPC.cs:83790-83807` — the Dune Splicer death: one gore per segment
    /// (510/511/512 -> 819/820/821) with the alpha copy.
    #[test]
    fn w4_f10_the_dune_splicer_death_maps_the_segments() {
        let w = air();
        for (ty, gore_ty) in [(510, 819), (511, 820), (512, 821)] {
            let mut n = boss(100.0, 100.0, 34.0, 34.0);
            n.alpha = 120;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(79);
            dune_splicer_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, -1.0);
            assert_eq!(gore.slot(0).gore_type, gore_ty, "segment {ty}");
            assert_eq!(gore.slot(0).alpha, 120, "segment {ty} alpha copy");
        }
    }

    /// `NPC.cs:83809-83826` — the Blood Eel death: one gore per segment
    /// (621/622/623 -> 1187/1188/1189) with the alpha copy (the family sets
    /// alpha 255), after the 50-dust type-5 burst.
    #[test]
    fn w4_f10_the_blood_eel_death_maps_the_segments() {
        let w = air();
        for (ty, gore_ty) in [(621, 1187), (622, 1188), (623, 1189)] {
            let mut n = boss(100.0, 100.0, 28.0, 28.0);
            n.alpha = 255;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(83);
            blood_eel_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            assert_eq!(gore.slot(0).gore_type, gore_ty, "segment {ty}");
            assert_eq!(gore.slot(0).alpha, 255);
            // The dust is type 5 (not 250).
            let d5 = dust.slots().iter().find(|d| d.active && d.dust_type == 5);
            assert!(d5.is_some(), "the type-5 burst ran");
        }
    }

    /// `NPC.cs:83828-83866` — the Solar Spearman death: the 5 gores
    /// 844/845/847/835/836 at +0/+20 Y, after the 20-iteration type-241 +
    /// Next(3)-gated type-6 burst. The twin replay pins the gate draws.
    #[test]
    fn w4_f10_the_solar_spearman_death_gates_the_type_six_dust() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 56.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(89);
        solar_spearman_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![844, 845, 847, 835, 836]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        // The twin: 20 x (type-241 6-draw census + Next(3) gate; a taken gate
        // adds the type-6 census + its tweak draw), then the 5 gores' kicks.
        let mut twin = UnifiedRandom::new(89);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(36);
            let _py = r.next_max(52);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..20 {
            census(&mut twin); // type 241 (no tweak)
            if twin.next_max(3) == 0 {
                census(&mut twin); // type 6 default block
                let _tweak = twin.next_range(-10, 6); // type-6 tweak (Dust.cs:223)
            }
        }
        for _ in 0..5 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the spearman death mirrors the C# draws");
    }

    /// `NPC.cs:83901-83906` — the Solar Solenian death: the 6 gores
    /// 844/845/846/846/847/847 at +0/+20 Y (the 846/847 pairs).
    #[test]
    fn w4_f10_the_solar_solenian_death_spawns_the_six_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 44.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(97);
        solar_solenian_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..6].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![844, 845, 846, 846, 847, 847]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        for i in 1..6 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 120.0));
        }
    }

    /// `NPC.cs:83928` — the Solar Crawltipede death: one gore per segment
    /// (412/413/414 -> 828/829/830), no alpha copy, after the 6-dust
    /// type-241 + 2-dust type-6 (alpha 100, transparent, scale 2) bursts.
    #[test]
    fn w4_f10_the_solar_crawltipede_death_maps_the_segments() {
        let w = air();
        for (ty, gore_ty) in [(412, 828), (413, 829), (414, 830)] {
            let n = boss(100.0, 100.0, 30.0, 30.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(101);
            solar_crawltipede_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            assert_eq!(gore.slot(0).gore_type, gore_ty, "segment {ty}");
            assert_eq!(gore.slot(0).alpha, 0); // no alpha copy
            // The type-6 dust carries alpha 100 + transparent + the 2x scale.
            let d6 = dust.slots().iter().find(|d| d.active && d.dust_type == 6).unwrap();
            assert_eq!(d6.alpha, 100);
            assert_eq!(d6.color, Color::TRANSPARENT);
            // The Scale=2f arg (`NPC.cs:83926`): NewDust rolls 1 + Next(-20,21)*0.01
            // and the type-6 tweak multiplies by 0.7, so 2x lands in [1.12, 1.68];
            // a dropped multiplier tops out at 0.84.
            assert!(d6.scale > 0.84 && d6.scale <= 1.68 + 1e-3, "the 2x scale arg: {}", d6.scale);
        }
    }

    /// `NPC.cs:83961-83964` — the Solar Flare death: the 4 gores
    /// 831/832/833/834 at Center, velocity x0.8 (831/832) and x0.9
    /// (833/834), after the 40x(type-241 + ungated type-6) burst.
    #[test]
    fn w4_f10_the_solar_flare_death_scales_the_velocity() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        n.vx = 50.0;
        n.vy = 2.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(103);
        solar_flare_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![831, 832, 833, 834]);
        // Center = (120,120).
        for i in 0..4 {
            assert_eq!(gore.slot(i).position, Vec2::new(120.0, 120.0));
        }
        // The velocity is x0.8 / x0.9 plus the NewGore X kick in [-2, 2]
        // (`Gore.cs:1402`); vx = 50 puts the 40 / 45 / 50 scalings outside the
        // kick window, so a dropped multiplier cannot pass.
        assert!((gore.slot(0).velocity.x - 40.0).abs() <= 2.01);
        assert!((gore.slot(2).velocity.x - 45.0).abs() <= 2.01);
    }

    /// `NPC.cs:84000-84007` — the Solar Sroller death: all 8 gores
    /// 837/838x3/839x2/840x2 at +0/+20/+38 Y, after the 30x(type-241 +
    /// Next(2)-gated type-6) burst.
    #[test]
    fn w4_f10_the_solar_sroller_death_spawns_the_eight_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 46.0, 46.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(107);
        solar_sroller_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..8].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![837, 838, 838, 838, 839, 839, 840, 840]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        for i in 1..6 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 120.0));
        }
        // The 840/840 tail sits at +38 Y.
        assert_eq!(gore.slot(6).position, Vec2::new(100.0, 138.0));
        assert_eq!(gore.slot(7).position, Vec2::new(100.0, 138.0));
    }

    /// `NPC.cs:84040-84044` — the Solar Corite death: the 5 gores
    /// 841/842/842/843/843 at Center, velocity x0.8 (841/842/842) and x0.9
    /// (843/843), after the 20x(type-241 + ungated type-6) burst.
    #[test]
    fn w4_f10_the_solar_corite_death_spawns_the_five_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 36.0, 36.0);
        n.vx = 50.0;
        n.vy = -2.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(109);
        solar_corite_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![841, 842, 842, 843, 843]);
        // Center = (118,118).
        for i in 0..5 {
            assert_eq!(gore.slot(i).position, Vec2::new(118.0, 118.0));
        }
        // The velocity x0.8 / x0.9 plus the NewGore X kick in [-2, 2]
        // (`Gore.cs:1402`); vx = 50 puts the 40 / 45 / 50 scalings outside the
        // kick window, so a dropped multiplier cannot pass.
        assert!((gore.slot(0).velocity.x - 40.0).abs() <= 2.01);
        assert!((gore.slot(3).velocity.x - 45.0).abs() <= 2.01);
    }

    /// `NPC.cs:84133-84135` — the Nebula Floater death: the 3 gores
    /// 799/800/801 at Top/Center/Center, velocity x0.7/x0.8/x0.9, after the
    /// 20-dust type-241 + 30-dust SelectRandom(229,240,161) bursts; the
    /// brain-spawn seam is returned.
    #[test]
    fn w4_f10_the_nebula_floater_death_returns_the_brain_seam() {
        let w = air();
        let mut n = boss(100.0, 100.0, 44.0, 44.0);
        n.vx = 2.0;
        n.vy = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(113);
        let mut out = HitEffectOutcomeC::default();
        nebula_floater_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0, &mut out);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![799, 800, 801]);
        // Top = (122,100); Center = (122,122).
        assert_eq!(gore.slot(0).position, Vec2::new(122.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(122.0, 122.0));
        assert_eq!(gore.slot(2).position, Vec2::new(122.0, 122.0));
        // The brain-spawn seam carries the Center.
        assert_eq!(out.nebula_brain_spawn, Some((122.0, 122.0)));
        // The twin: 20 type-241 dusts, then 30 x (SelectRandom Next(3) +
        // 6-draw census + NextFloat scale), then the 3 gores' kicks.
        let mut twin = UnifiedRandom::new(113);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(40);
            let _py = r.next_max(40);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..20 {
            census(&mut twin);
        }
        for _ in 0..30 {
            let _sel = twin.next_max(3);
            census(&mut twin);
            let _sf = twin.next_float();
        }
        for _ in 0..3 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the floater death mirrors the C# draws");
    }

    /// `NPC.cs:84187-84190` — the Nebula Soldier death: the 4 gores
    /// 802/803/804/805 at Center, velocity x0.8/x0.9/x0.9/x0.8, after the
    /// 10-dust type-241 + 20-dust SelectRandom(229,229,240) bursts.
    #[test]
    fn w4_f10_the_nebula_soldier_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 52.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(127);
        nebula_soldier_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![802, 803, 804, 805]);
        // Center = (120,126).
        for i in 0..4 {
            assert_eq!(gore.slot(i).position, Vec2::new(120.0, 126.0));
        }
    }

    /// `NPC.cs:84226-84230` — the Nebula Predictor death: the 5 gores
    /// 808/809/809/810/810 at +0/+20/+34 Y, after the 20x(type-241 +
    /// Next(3)-gated type-229) burst; the projectile-spawn seam is returned.
    #[test]
    fn w4_f10_the_nebula_predictor_death_returns_the_shot_seam() {
        let w = air();
        let n = boss(100.0, 100.0, 48.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(131);
        let mut out = HitEffectOutcomeC::default();
        nebula_predictor_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0, &mut out);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![808, 809, 809, 810, 810]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
        // The shot seam carries the Center = (124,130).
        assert_eq!(out.nebula_predictor_shot, Some((124.0, 130.0)));
    }

    /// `NPC.cs:84310-84316` — the Nebula Beast death: the 7 gores
    /// 796/797/798/809/809/810/810 (796 at position, 797 at Center, the
    /// 798/809 pair at +20, the 810 pair at +34).
    #[test]
    fn w4_f10_the_nebula_beast_death_spawns_the_seven_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 50.0, 50.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(137);
        nebula_beast_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..7].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![796, 797, 798, 809, 809, 810, 810]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        // Center = (125,125).
        assert_eq!(gore.slot(1).position, Vec2::new(125.0, 125.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(5).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:84342-84343` — the Nebula Brain death: the 2 gores 806/807
    /// at position, velocity x0.8, after the 10x(type-241 + Next(2)-picked
    /// 229/240) burst. The twin replay pins the gate draws (both branches
    /// spawn a dust).
    #[test]
    fn w4_f10_the_nebula_brain_death_picks_the_dust_type() {
        let w = air();
        let mut n = boss(100.0, 100.0, 36.0, 36.0);
        n.vx = 5.0;
        n.vy = 0.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(139);
        nebula_brain_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..2].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![806, 807]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        // The velocity x0.8 plus the kicks.
        assert!((gore.slot(0).velocity.x - 4.0).abs() <= 2.0);
        // The twin: 10 x (type-241 census + Next(2) gate + the picked dust's
        // census), then the 2 gores' kicks.
        let mut twin = UnifiedRandom::new(139);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(32);
            let _py = r.next_max(32);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..10 {
            census(&mut twin); // type 241
            let _gate = twin.next_max(2);
            census(&mut twin); // the picked 229/240 (neither hits a tweak)
        }
        for _ in 0..2 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the brain death mirrors the C# draws");
    }

    /// `NPC.cs:84379-84383` — the Vortex Soldier death: the 5 gores
    /// 793/794/794/795/795 at +0/+20/+34 Y, after the 20x(type-249 +
    /// Next(3)-gated type-242) burst.
    #[test]
    fn w4_f10_the_vortex_soldier_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 52.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(149);
        vortex_soldier_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![793, 794, 794, 795, 795]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:84416-84418` — the Vortex Hornet death: the 3 gores
    /// 790/791/792 at Center, velocity x0.8/x0.8/x0.9, after the 20x
    /// UNGATED (type-249 + type-242) burst. The twin replay pins the
    /// ungated census (no gate draw).
    #[test]
    fn w4_f10_the_vortex_hornet_death_is_ungated() {
        let w = air();
        let mut n = boss(100.0, 100.0, 38.0, 38.0);
        n.vx = 2.0;
        n.vy = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(151);
        vortex_hornet_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![790, 791, 792]);
        // Center = (119,119).
        for i in 0..3 {
            assert_eq!(gore.slot(i).position, Vec2::new(119.0, 119.0));
        }
        // The twin: 20 x (type-249 census + type-242 census + its tweak
        // draw), no gate; then the 3 gores' kicks.
        let mut twin = UnifiedRandom::new(151);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(34);
            let _py = r.next_max(34);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..20 {
            census(&mut twin); // type 249 (no tweak)
            census(&mut twin); // type 242 default block
            let _tweak = twin.next_range(-10, 6); // type-242 tweak (Dust.cs:223)
        }
        for _ in 0..3 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the hornet death mirrors the C# draws");
    }

    /// `NPC.cs:84451-84453` / `:84486-84488` — the Vortex Larva / Rider
    /// deaths: 3 gores each at Center, velocity x0.8/x0.8/x0.9, after the
    /// 10x ungated (type-249 + type-242) burst. The types differ per arm.
    #[test]
    fn w4_f10_the_vortex_larva_and_rider_deaths_spawn_their_gores() {
        let w = air();
        for (ty, gores, f) in [
            (421, [785, 786, 787], vortex_larva_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32)),
            (420, [782, 783, 784], vortex_rider_death),
        ] {
            let n = boss(100.0, 100.0, 40.0, 40.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(157);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, gores, "kind {ty}");
            // Center = (120,120).
            for i in 0..3 {
                assert_eq!(gore.slot(i).position, Vec2::new(120.0, 120.0));
            }
        }
    }

    /// c12427 — the real lane-owned kinds (`cs_id()` 424 / 423, whose death
    /// dust the dust lanes already pay, `npc_death_dust::dust_lane_owns`):
    /// `vortex_death_dust` early-returns, so the gore lane emits the gores
    /// with ZERO dust. The `NpcKind::Zombie` placeholder twins above stay
    /// for the dust-census draw order.
    #[test]
    fn c12427_the_vortex_death_is_gore_only_for_real_lane_owned_kinds() {
        let w = air();
        for (kind, ty, gores) in [
            (NpcKind::Predictor, 424, vec![793, 794, 794, 795, 795]),
            (NpcKind::NebulaBeast, 423, vec![790, 791, 792]),
        ] {
            assert_eq!(kind.cs_id(), ty as u16);
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.hp = 0;
            n.scale = 1.0;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(151);
            if ty == 424 {
                vortex_soldier_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            } else {
                vortex_hornet_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            }
            assert_eq!(
                dust.slots().iter().filter(|d| d.active).count(),
                0,
                "the dust lane owns the {ty} burst"
            );
            let types: Vec<i32> = gore.slots()[..gores.len()].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, gores, "kind {ty}");
        }
    }

    /// `NPC.cs:84585-84587` — the Stardust Spider death: the 3 gores
    /// 775/776/777 at Center, velocity x0.8/x0.8/x0.9, after the 20x
    /// ungated (type-17 + type-229) burst.
    #[test]
    fn w4_f10_the_stardust_spider_death_spawns_the_three_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 30.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(163);
        stardust_spider_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![775, 776, 777]);
        // Center = (120,115).
        for i in 0..3 {
            assert_eq!(gore.slot(i).position, Vec2::new(120.0, 115.0));
        }
    }

    /// `NPC.cs:84643-84648` — the Stardust Cell death: the 6 gores
    /// 778/779 at Top (vel x0.8) and 780/781/780/781 at Center (vel x0.9),
    /// after the 20x(Next(3)!=0-gated type-17 + ungated type-229) burst. The
    /// twin replay pins the INVERSE gate (the draw fires even when skipped).
    #[test]
    fn w4_f10_the_stardust_cell_death_uses_the_inverse_gate() {
        let w = air();
        let n = boss(100.0, 100.0, 36.0, 36.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(167);
        stardust_cell_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..6].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![778, 779, 780, 781, 780, 781]);
        // Top = (118,100); Center = (118,118).
        assert_eq!(gore.slot(0).position, Vec2::new(118.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(118.0, 100.0));
        assert_eq!(gore.slot(2).position, Vec2::new(118.0, 118.0));
        // The twin: 20 x (Next(3) gate; a taken gate adds the type-17
        // census; then the type-229 census), then the 6 gores' kicks.
        let mut twin = UnifiedRandom::new(167);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(32);
            let _py = r.next_max(32);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..20 {
            if twin.next_max(3) != 0 {
                census(&mut twin); // type 17 (no tweak)
            }
            census(&mut twin); // type 229 (no tweak)
        }
        for _ in 0..6 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the cell death mirrors the C# draws");
    }

    /// `NPC.cs:84749-84753` — the Stardust Soldier death: the 5 gores
    /// 772/773/773/774/774 at +0/+20/+34 Y, after the 20x(type-17 +
    /// Next(2)-gated type-229) burst.
    #[test]
    fn w4_f10_the_stardust_soldier_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 40.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(173);
        stardust_soldier_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![772, 773, 773, 774, 774]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:84760-84769` — the Dutchman death head block: the 858/857
    /// gores at the integer width/2 and width/3 anchors, then the 3x3 loop
    /// of 859 gores. The facing unit flips on spriteDirection == 1.
    #[test]
    fn w4_f10_the_dutchman_death_head_spawns_the_eleven_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 350.0, 120.0);
        n.sprite_dir = -1; // dir = +1
        n.rotation = 0.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(179);
        dutchman_death_head(&n, &mut gore, &mut rng, &w);
        let types: Vec<i32> = gore.slots()[..11].iter().map(|g| g.gore_type).collect();
        assert_eq!(
            types,
            vec![858, 857, 859, 859, 859, 859, 859, 859, 859, 859, 859]
        );
        // Center = (275,160); v15 = (215,100); v16 = (1,0).
        // width/2 = 175 -> (390,100); width/3 = 116 -> (331,100).
        assert_eq!(gore.slot(0).position, Vec2::new(390.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(331.0, 100.0));
        // The num183=-1 first 859: width*(0.45-0.1)=350*0.35=122.5 -> (337.5,100).
        assert_eq!(gore.slot(2).position, Vec2::new(215.0 + 350.0 * 0.35, 100.0));
    }

    /// `NPC.cs:84761` — the facing unit flips when spriteDirection == 1
    /// (dir = -1), mirroring the head anchors across the anchor point.
    #[test]
    fn w4_f10_the_dutchman_death_head_flips_on_sprite_direction() {
        let w = air();
        let mut n = boss(100.0, 100.0, 350.0, 120.0);
        n.sprite_dir = 1; // dir = -1
        n.rotation = 0.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(181);
        dutchman_death_head(&n, &mut gore, &mut rng, &w);
        // v16 = (-1,0); width/2 = 175 -> (215-175,100) = (40,100).
        assert_eq!(gore.slot(0).position, Vec2::new(40.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(215.0 - 116.0, 100.0));
    }

    /// `NPC.cs:84770-84777` — the Dutchman fan (all three iterations): 15
    /// gores of type SelectRandom(860,892,893), each drawing RandomVector2
    /// (two NextDouble) THEN SelectRandom (Next(3)) THEN the kicks. The twin
    /// replay pins that per-gore order.
    #[test]
    fn w4_f10_the_dutchman_fan_draws_position_then_type() {
        let w = air();
        // y 400 keeps every -200/-300 fan drop (plus the ±40 jitter)
        // inside the 400-tile world (`Gore.DeactivateIfOutsideOfWorld`).
        let mut n = boss(100.0, 400.0, 350.0, 120.0);
        n.sprite_dir = -1;
        n.rotation = 0.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(191);
        dutchman_death_fan(&n, &mut gore, &mut rng, &w);
        // 3 iterations x 5 gores = 15.
        let active = gore.slots()[..15].iter().filter(|g| g.active).count();
        assert_eq!(active, 15);
        for g in &gore.slots()[..15] {
            assert!(matches!(g.gore_type, 860 | 892 | 893), "fan type {}", g.gore_type);
        }
        // The twin: per gore two NextDouble (RandomVector2) + Next(3)
        // (SelectRandom) + the two kicks, then SpecialAI 1's two
        // NextFloat velocity draws (`Gore.cs:1477-1480`) for 860/892/893.
        let mut twin = UnifiedRandom::new(191);
        for _ in 0..15 {
            let _rx = twin.next_double();
            let _ry = twin.next_double();
            let _sel = twin.next_max(3);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
            let _vx = twin.next_float();
            let _vtheta = twin.next_float();
        }
        assert_eq!(rng.peek(), twin.peek(), "the fan mirrors the C# argument order");
    }

    /// `NPC.cs:84778-84782` — the Dutchman 855 loop: 4 gores of type 855 at
    /// width*±0.15 with drops 160 and 220 (160 + 60*num191).
    #[test]
    fn w4_f10_the_dutchman_855_loop_spawns_the_four_gores() {
        let w = air();
        // y 300 keeps the 160/220 drops inside the world.
        let mut n = boss(100.0, 300.0, 350.0, 120.0);
        n.sprite_dir = -1;
        n.rotation = 0.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(193);
        dutchman_death_855(&n, &mut gore, &mut rng, &w);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![855, 855, 855, 855]);
        // v15 = (215,300); width*0.15 = 52.5. num191=0 drop 160 -> y=140.
        assert_eq!(gore.slot(0).position, Vec2::new(215.0 + 52.5, 300.0 - 160.0));
        assert_eq!(gore.slot(1).position, Vec2::new(215.0 - 52.5, 300.0 - 160.0));
        // num191=1 drop 220 -> y=80.
        assert_eq!(gore.slot(2).position, Vec2::new(215.0 + 52.5, 300.0 - 220.0));
        assert_eq!(gore.slot(3).position, Vec2::new(215.0 - 52.5, 300.0 - 220.0));
    }

    /// `NPC.cs:84783-84788` — the Dutchman 854/853/856 loop: 9 gores, the
    /// per-iteration type order 854/853/856 at the width-fraction anchors
    /// with drops 20 + 40*num192 (-20/20/60).
    #[test]
    fn w4_f10_the_dutchman_854_loop_spawns_the_nine_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 350.0, 120.0);
        n.sprite_dir = -1;
        n.rotation = 0.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(197);
        dutchman_death_854(&n, &mut gore, &mut rng, &w);
        let types: Vec<i32> = gore.slots()[..9].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![854, 853, 856, 854, 853, 856, 854, 853, 856]);
        // v15 = (215,100). num192=-1: 854 at width*0.15=52.5, drop -20 -> y=120.
        assert_eq!(gore.slot(0).position, Vec2::new(215.0 + 350.0 * 0.15, 120.0));
        // 853 at width*(-0.55)=-192.5, drop -20.
        assert_eq!(gore.slot(1).position, Vec2::new(215.0 - 350.0 * 0.55, 120.0));
        // num192=0: 854 at width*0.25=87.5, drop 20 -> y=80.
        assert_eq!(gore.slot(3).position, Vec2::new(215.0 + 350.0 * 0.25, 80.0));
        // num192=1: 856 at width*0.15=52.5, drop 60 -> y=40.
        assert_eq!(gore.slot(8).position, Vec2::new(215.0 + 350.0 * 0.15, 40.0));
    }

    /// `NPC.cs:84789-84796` — the Dutchman scatter (all 30 gores): 30 gores
    /// of type Next(861,863), alpha 100, velocity (4cosθ,4sinθ) from one
    /// NextDouble, position re-rolled with two NextFloat. The twin replay
    /// pins the per-gore order: type Next(861,863) + 2 kicks + NextDouble +
    /// 2 NextFloat.
    #[test]
    fn w4_f10_the_dutchman_scatter_draws_type_kicks_then_post() {
        let w = air();
        let n = boss(100.0, 100.0, 350.0, 120.0);
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(199);
        dutchman_death_scatter(&n, &mut gore, &mut rng, &w);
        let active = gore.slots()[..30].iter().filter(|g| g.active).count();
        assert_eq!(active, 30);
        for g in &gore.slots()[..30] {
            assert!(matches!(g.gore_type, 861 | 862), "scatter type {}", g.gore_type);
            assert_eq!(g.alpha, 100);
            // The velocity magnitude is 4 (the (4,0) rotation).
            assert!((g.velocity.length() - 4.0).abs() < 0.01);
            // sticky=false for 861/862 (Gore.cs:1415).
            assert!(!g.sticky);
        }
        // The twin: per gore Next(861,863) + 2 kicks + NextDouble + 2 NextFloat.
        let mut twin = UnifiedRandom::new(199);
        for _ in 0..30 {
            let _ty = twin.next_range(861, 863);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
            let _theta = twin.next_double();
            let _px = twin.next_float();
            let _py = twin.next_float();
        }
        assert_eq!(rng.peek(), twin.peek(), "the scatter mirrors the C# draw order");
    }

    /// `NPC.cs:84797-84816` — the Dutchman tail: the 120x2 type-6 dust
    /// burst (alpha 100, scales 2.5/1.5, velocity x5/x4, noGravity) then the
    /// projectile seam returned. The twin replay pins the 240 dust censuses
    /// (type 6 hits the tweak draw, Dust.cs:221-226).
    #[test]
    fn w4_f10_the_dutchman_tail_runs_the_dust_burst_and_returns_the_seam() {
        let w = air();
        let n = boss(100.0, 100.0, 350.0, 120.0);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(211);
        let mut out = HitEffectOutcomeC::default();
        dutchman_death_tail(&n, &mut dust, &ctx(), &mut rng, &w, &mut out);
        // Center = (275,160).
        assert_eq!(out.dutchman_death_shots, Some((275.0, 160.0)));
        // The twin: 240 type-6 dusts, each the 6-draw census + the tweak draw.
        let mut twin = UnifiedRandom::new(211);
        for _ in 0..240 {
            let _px = twin.next_max(346);
            let _py = twin.next_max(116);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
            let _tweak = twin.next_range(-10, 6); // type-6 tweak
        }
        assert_eq!(rng.peek(), twin.peek(), "the tail mirrors the C# dust draws");
    }

    /// `NPC.cs:84829-84835` — the Dutchman cannon death: 10 gores of type
    /// Next(61,64), alpha 100, velocity (cosθ,sinθ) from one NextDouble,
    /// after the 7-dust type-31 burst. The twin replay pins the per-gore
    /// order: type Next(61,64) + 2 kicks + NextDouble.
    #[test]
    fn w4_f10_the_dutchman_cannon_death_scatters_the_ten_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 30.0, 30.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(223);
        dutchman_cannon_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w);
        let active = gore.slots()[..10].iter().filter(|g| g.active).count();
        assert_eq!(active, 10);
        for g in &gore.slots()[..10] {
            assert!(matches!(g.gore_type, 61 | 62 | 63), "cannon type {}", g.gore_type);
            assert_eq!(g.alpha, 100);
            assert!((g.velocity.length() - 1.0).abs() < 0.01);
            assert!(!g.sticky); // 61/62/63 sticky=false
        }
        // The twin: 7 type-31 dusts (6-draw census, no tweak), then per gore
        // Next(61,64) + 2 kicks + NextDouble.
        let mut twin = UnifiedRandom::new(223);
        for _ in 0..7 {
            let _px = twin.next_max(26);
            let _py = twin.next_max(26);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        for _ in 0..10 {
            let _ty = twin.next_range(61, 64);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
            let _theta = twin.next_double();
        }
        assert_eq!(rng.peek(), twin.peek(), "the cannon death mirrors the C# draw order");
    }

    /// `NPC.cs:84838-84895` — the Desert Ghoul death: the per-tier gore base
    /// (524→863, 525→867, 526→871, 527→879) with the base/+1/+2/+2/+3/+3
    /// order. The accent-dust gate draws Next(3) even for 524 (num205==0).
    #[test]
    fn w4_f10_the_desert_ghoul_death_uses_the_per_tier_base() {
        let w = air();
        for (ty, base) in [(524, 863), (525, 867), (526, 871), (527, 879)] {
            let n = boss(100.0, 100.0, 40.0, 50.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(227);
            desert_ghoul_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..6].iter().map(|g| g.gore_type).collect();
            assert_eq!(
                types,
                vec![base, base + 1, base + 2, base + 2, base + 3, base + 3],
                "ghoul {ty}"
            );
            assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
            assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
            assert_eq!(gore.slot(4).position, Vec2::new(100.0, 134.0));
        }
    }

    /// `NPC.cs:84879` — the ghoul accent gate draws Next(3) BEFORE the
    /// num205>0 check, so the 524 arm (num205==0) still advances the stream
    /// 20 times. The twin replay pins that for both 524 and 525.
    #[test]
    fn w4_f10_the_desert_ghoul_gate_draws_even_when_accent_is_zero() {
        let w = air();
        for ty in [524, 525] {
            let n = boss(100.0, 100.0, 40.0, 50.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(229);
            desert_ghoul_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let mut twin = UnifiedRandom::new(229);
            let census = |r: &mut UnifiedRandom| {
                let _px = r.next_max(36);
                let _py = r.next_max(46);
                let _vx = r.next_range(-20, 21);
                let _vy = r.next_range(-20, 21);
                let _row = r.next_max(3);
                let _scale = r.next_range(-20, 21);
            };
            for _ in 0..20 {
                census(&mut twin); // type 5
                if twin.next_max(3) == 0 && ty != 524 {
                    census(&mut twin); // the accent dust
                    // `Dust.cs:221-226`: type 75 re-rolls velocity.Y.
                    if ty == 525 {
                        let _vy = twin.next_range(-10, 6);
                    }
                }
            }
            for _ in 0..6 {
                let _ky = twin.next_range(10, 31);
                let _kx = twin.next_range(-20, 21);
            }
            assert_eq!(rng.peek(), twin.peek(), "ghoul {ty} mirrors the C# draws");
        }
    }

    /// `NPC.cs:84918-84921` — the Desert Lamia death: the per-tier head
    /// (528→875, 529→876) then the FIXED 877/877/878 tail.
    #[test]
    fn w4_f10_the_desert_lamia_death_uses_the_per_tier_head() {
        let w = air();
        for (ty, head) in [(528, 875), (529, 876)] {
            let n = boss(100.0, 100.0, 40.0, 60.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(233);
            desert_lamia_death(&n, ty, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, vec![head, 877, 877, 878], "lamia {ty}");
            assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
        }
    }

    /// `NPC.cs:84939-84943` — the Desert Scorpion death: the 5 gores
    /// 883-887 at position, after the 20-dust type-250 alpha-100 burst.
    #[test]
    fn w4_f10_the_desert_scorpion_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 30.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(239);
        desert_scorpion_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![883, 884, 885, 886, 887]);
        for i in 0..5 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
        // The dust carries alpha 100.
        let d = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(d.alpha, 100);
    }

    /// `NPC.cs:84961-84964` — the Desert Beast death: the 4 gores 888-891
    /// at position, after the 50-dust type-5 alpha-100 burst.
    #[test]
    fn w4_f10_the_desert_beast_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 60.0, 50.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(241);
        desert_beast_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, -1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![888, 889, 890, 891]);
        for i in 0..4 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:85006-85010` — the Butcher death: the 5 gores
    /// 643/645/644/646/646 (645 precedes 644 at +20 Y).
    #[test]
    fn w4_f10_the_butcher_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 46.0, 56.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(251);
        butcher_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![643, 645, 644, 646, 646]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:85028-85032` — the Mothron death: the 5 gores 687-691 all at
    /// position, after the 50-dust type-237 burst.
    #[test]
    fn w4_f10_the_mothron_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 60.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(257);
        mothron_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![687, 688, 689, 690, 691]);
        for i in 0..5 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:85050-85052` — the Mothron Spawn death: the 3 gores 681-683
    /// at position, after the 50-dust type-237 burst.
    #[test]
    fn w4_f10_the_mothron_spawn_death_spawns_the_three_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 36.0, 36.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(263);
        mothron_spawn_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![681, 682, 683]);
        for i in 0..3 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:85061-85074` — the Mothron Egg death: the dust type draw
    /// (237+Next(2)) fires per dust, and the last gore's type draw
    /// (684+Next(3)) fires before its spawn. The twin replay pins both.
    #[test]
    fn w4_f10_the_mothron_egg_death_draws_the_dust_and_gore_types() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 40.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(269);
        mothron_egg_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        // The first three gores are fixed; the fourth is 684-686.
        assert_eq!(gore.slot(0).gore_type, 684);
        assert_eq!(gore.slot(1).gore_type, 685);
        assert_eq!(gore.slot(2).gore_type, 686);
        assert!(matches!(gore.slot(3).gore_type, 684 | 685 | 686));
        // The twin: 50 x (Next(2) type draw + 6-draw census), then 3 gores'
        // kicks, then Next(3) + the fourth gore's kicks.
        let mut twin = UnifiedRandom::new(269);
        for _ in 0..50 {
            let _ty = twin.next_max(2);
            let _px = twin.next_max(36);
            let _py = twin.next_max(36);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        for _ in 0..3 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        let _gty = twin.next_max(3);
        let _ky = twin.next_range(10, 31);
        let _kx = twin.next_range(-20, 21);
        assert_eq!(rng.peek(), twin.peek(), "the egg death mirrors the C# draws");
    }

    /// `NPC.cs:85092-85096` — the Psycho death: the 5 gores
    /// 656/657/659/658/658 (the +20 pair is the DISTINCT 657 then 659).
    #[test]
    fn w4_f10_the_psycho_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 56.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(271);
        psycho_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![656, 657, 659, 658, 658]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:85114-85118` — the DrManFly death: the shared 5-gore shape
    /// with types 662/663/664 (the +20 pair is the repeated 663).
    #[test]
    fn w4_f10_the_dr_man_fly_death_uses_the_shared_shape() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 56.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(277);
        dr_man_fly_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![662, 663, 663, 664, 664]);
    }

    /// `NPC.cs:85136-85140` / `:85158-85162` — the ThePossessed / Nailhead
    /// deaths: the shared 5-gore shape with types 665/666/667 and
    /// 653/654/655 respectively.
    #[test]
    fn w4_f10_the_possessed_and_nailhead_deaths_use_the_shared_shape() {
        let w = air();
        for (f, gores) in [
            (the_possessed_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32), [665, 666, 666, 667, 667]),
            (nailhead_death, [653, 654, 654, 655, 655]),
        ] {
            let n = boss(100.0, 100.0, 44.0, 56.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(281);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, gores);
            assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
            assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
            assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
        }
    }

    /// `NPC.cs:85180-85184` / `:85202-85206` — the CreatureFromTheDeep /
    /// Fritz deaths: the shared 5-gore shape with types 647/648/649 and
    /// 650/651/652 respectively.
    #[test]
    fn w4_f10_the_creature_and_fritz_deaths_use_the_shared_shape() {
        let w = air();
        for (f, gores) in [
            (creature_from_the_deep_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32), [647, 648, 648, 649, 649]),
            (fritz_death, [650, 651, 651, 652, 652]),
        ] {
            let n = boss(100.0, 100.0, 44.0, 56.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(283);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, gores);
        }
    }

    /// `NPC.cs:85224-85226` — the Cultist Archer death: the 3 gores
    /// 900/901/901 at +0/+20 Y, after the 30-dust type-5 burst.
    #[test]
    fn w4_f10_the_cultist_archer_death_spawns_the_three_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 56.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(293);
        cultist_archer_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![900, 901, 901]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
    }

    /// `NPC.cs:85229-85265` — the Cultist Boss death: the Next(1,4) bone
    /// loop (1-3 gores of Next(11,14), velocity x0.8) then the 4 fixed gores
    /// 902/903/901/901. The twin replay pins the count draw + per-bone type
    /// draw + kicks + the fixed gores.
    #[test]
    fn w4_f10_the_cultist_boss_death_runs_the_bone_loop_then_the_fixed_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(307);
        cultist_boss_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        // The twin: 30 type-5 dusts + 10 type-16 dusts (each 6-draw census;
        // type 16 hits no tweak), then Next(1,4) count, then per bone
        // Next(11,14) + 2 kicks, then the 4 fixed gores' kicks.
        let mut twin = UnifiedRandom::new(307);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(36);
            let _py = r.next_max(56);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..30 {
            census(&mut twin);
        }
        for _ in 0..10 {
            census(&mut twin);
        }
        let count = twin.next_range(1, 4);
        for _ in 0..count {
            let _ty = twin.next_range(11, 14);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        for _ in 0..4 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the boss death mirrors the C# draws");
        // The last four gores are the fixed 902/903/901/901.
        let n_active = gore.slots().iter().filter(|g| g.active).count();
        let fixed: Vec<i32> = gore.slots()[n_active - 4..n_active].iter().map(|g| g.gore_type).collect();
        assert_eq!(fixed, vec![902, 903, 901, 901]);
        // The bone gores (if any) are 11-13 with velocity x0.8.
        for g in &gore.slots()[..n_active - 4] {
            assert!(matches!(g.gore_type, 11 | 12 | 13));
        }
    }

    /// `NPC.cs:85267-85285` / `:85287-85315` — the Cultist Clone / Dragon deaths: the
    /// 10-dust type-16 burst then the Next(1,4) bone loop (1-3 gores of
    /// Next(11,14), velocity x0.8), no fixed gores. The twin replay pins the
    /// count draw + per-bone type draw + kicks.
    #[test]
    fn w4_f10_the_cultist_clone_and_dragon_deaths_run_the_bone_loop() {
        let w = air();
        for f in [
            cultist_clone_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32),
            cultist_dragon_death,
        ] {
            let n = boss(100.0, 100.0, 40.0, 60.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(311);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let mut twin = UnifiedRandom::new(311);
            for _ in 0..10 {
                let _px = twin.next_max(36);
                let _py = twin.next_max(56);
                let _vx = twin.next_range(-20, 21);
                let _vy = twin.next_range(-20, 21);
                let _row = twin.next_max(3);
                let _scale = twin.next_range(-20, 21);
            }
            let count = twin.next_range(1, 4);
            for _ in 0..count {
                let _ty = twin.next_range(11, 14);
                let _ky = twin.next_range(10, 31);
                let _kx = twin.next_range(-20, 21);
            }
            assert_eq!(rng.peek(), twin.peek(), "the clone/dragon death mirrors the C# draws");
            // Every gore is a bone (11-13).
            for g in gore.slots().iter().filter(|g| g.active) {
                assert!(matches!(g.gore_type, 11 | 12 | 13));
            }
        }
    }

    /// `NPC.cs:85334-85337` — the Sharkron death: the 4 gores
    /// 583/577/578/579 at Center, velocity x0.8/x0.8/x0.9/x1, after the
    /// 75-dust type-5 burst at Center-(25,25).
    #[test]
    fn w4_f10_the_sharkron_death_spawns_the_four_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 50.0, 50.0);
        n.vx = 100.0;
        n.vy = 100.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(313);
        sharkron_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![583, 577, 578, 579]);
        // Center = (125,125).
        for i in 0..4 {
            assert_eq!(gore.slot(i).position, Vec2::new(125.0, 125.0));
        }
        // c12432 — the velocity scales: 583/577 x0.8, 578 x0.9, 579 x1.
        // Gore.NewGore kicks X by Next(-20,21)*0.1 (±2.0) and Y by
        // -Next(10,31)*0.1 (1.0..3.0), so the base 100 makes ±2.0
        // discriminating (a dropped multiplier cannot pass).
        let check = |slot: usize, f: f32| {
            let v = gore.slot(slot).velocity;
            assert!(
                v.x >= 100.0 * f - 2.0 && v.x <= 100.0 * f + 2.0,
                "slot {slot} vx {} not 100 x {f}",
                v.x
            );
            assert!(
                v.y >= 100.0 * f - 3.0 && v.y <= 100.0 * f - 1.0,
                "slot {slot} vy {} not 100 x {f}",
                v.y
            );
        };
        check(0, 0.8);
        check(1, 0.8);
        check(2, 0.9);
        check(3, 1.0);
    }

    /// `NPC.cs:85384-85389` — the Duke Fishron death: the 6 gores at the
    /// direction-spread anchors (576/573 at Center±UnitX*20*dir, 574 at
    /// Center-UnitY*30, 575 at Center, then 574/575 again).
    #[test]
    fn w4_f10_the_duke_fishron_death_spreads_the_six_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 100.0, 100.0);
        n.facing = 1;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(317);
        duke_fishron_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..6].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![576, 574, 575, 573, 574, 575]);
        // Center = (150,150); dir=1.
        assert_eq!(gore.slot(0).position, Vec2::new(130.0, 150.0));
        assert_eq!(gore.slot(1).position, Vec2::new(150.0, 120.0));
        assert_eq!(gore.slot(2).position, Vec2::new(150.0, 150.0));
        assert_eq!(gore.slot(3).position, Vec2::new(170.0, 150.0));
        assert_eq!(gore.slot(4).position, Vec2::new(150.0, 120.0));
        assert_eq!(gore.slot(5).position, Vec2::new(150.0, 150.0));
    }

    /// `NPC.cs:85407-85410` — the BrainScrambler death: the 4 gores
    /// 587/590/588/589 (590 at position precedes the 588 at +20).
    #[test]
    fn w4_f10_the_brain_scrambler_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 50.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(331);
        brain_scrambler_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![587, 590, 588, 589]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:85428-85430` / `:85448-85450` — the RayGunner / MartianOfficer
    /// deaths: the 3-gore +0/+20/+34 ladder with types 591/592/593 and
    /// 594/595/596 respectively.
    #[test]
    fn w4_f10_the_ray_gunner_and_officer_deaths_spawn_the_ladders() {
        let w = air();
        for (f, gores) in [
            (ray_gunner_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32), [591, 592, 593]),
            (martian_officer_death, [594, 595, 596]),
        ] {
            let n = boss(100.0, 100.0, 44.0, 50.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(337);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, gores);
            assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
            assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
            assert_eq!(gore.slot(2).position, Vec2::new(100.0, 134.0));
        }
    }

    /// `NPC.cs:85488-85490` / `:85508-85510` — the GrayGrunt /
    /// MartianEngineer deaths: the 3-gore +0/+20/+34 ladder with types
    /// 597/598/599 and 600/601/602 respectively.
    #[test]
    fn w4_f10_the_gray_grunt_and_engineer_deaths_spawn_the_ladders() {
        let w = air();
        for (f, gores) in [
            (gray_grunt_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32), [597, 598, 599]),
            (martian_engineer_death, [600, 601, 602]),
        ] {
            let n = boss(100.0, 100.0, 44.0, 50.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(347);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
            assert_eq!(types, gores);
        }
    }

    /// `NPC.cs:85531-85533` — the MartianTurret death: the 3 gores
    /// 603/603/604 (603 repeats at +0 and +20), after the 30-dust type-226
    /// scale-0.5 burst.
    #[test]
    fn w4_f10_the_martian_turret_death_repeats_the_603() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 50.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(349);
        martian_turret_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![603, 603, 604]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 134.0));
        // The dust carries scale 0.5.
        let d = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(d.scale, 0.5);
    }

    /// `NPC.cs:85554-85558` — the MartianWalker death: the 5 gores
    /// 851/852 at position and 848/849/850 at +80 Y (the leg gores).
    #[test]
    fn w4_f10_the_martian_walker_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 60.0, 110.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(353);
        martian_walker_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![851, 852, 848, 849, 850]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 180.0));
        assert_eq!(gore.slot(4).position, Vec2::new(100.0, 180.0));
    }

    /// `NPC.cs:85576-85578` — the GigaZapper death: the 3 gores 904/905/906
    /// at the +0/+20/+34 ladder.
    #[test]
    fn w4_f10_the_giga_zapper_death_spawns_the_ladder() {
        let w = air();
        let n = boss(100.0, 100.0, 44.0, 50.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(359);
        giga_zapper_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![904, 905, 906]);
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:85609-85610` — the MartianDrone death: the 2 gores 605/606
    /// at Center-(10,10); the velocity is base.velocity normally, but
    /// rotation.ToRotationVector2()*5 (X flipped on spriteDirection==1)
    /// when ai[0]==3.
    #[test]
    fn w4_f10_the_martian_drone_death_uses_the_rotation_velocity() {
        let w = air();
        // Normal: velocity = base.velocity (+ the NewGore kicks: X ±2.0,
        // Y -1.0..-3.0).
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        n.vx = 20.0;
        n.vy = 10.0;
        n.ai[0] = 0.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(367);
        martian_drone_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(gore.slot(0).gore_type, 605);
        assert_eq!(gore.slot(1).gore_type, 606);
        // Center-(10,10) = (110,110).
        assert_eq!(gore.slot(0).position, Vec2::new(110.0, 110.0));
        assert!(gore.slot(0).velocity.x >= 18.0 && gore.slot(0).velocity.x <= 22.0);
        assert!(gore.slot(0).velocity.y >= 7.0 && gore.slot(0).velocity.y <= 9.0);
        // ai[0]==3: velocity = rotation vector *5 (rotation 0 -> (5,0)).
        let mut n2 = boss(100.0, 100.0, 40.0, 40.0);
        n2.ai[0] = 3.0;
        n2.rotation = 0.0;
        n2.sprite_dir = -1;
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(367);
        martian_drone_death(&n2, &mut dust2, &ctx(), &mut gore2, &mut rng2, &w, 1.0);
        // The X term is 5 +/- 2.0; the Y term is -1..-3 (the kick only).
        assert!(gore2.slot(0).velocity.x >= 3.0 && gore2.slot(0).velocity.x <= 7.0);
        assert!(gore2.slot(0).velocity.y >= -3.0 && gore2.slot(0).velocity.y <= -1.0);
        // spriteDirection==1 flips X.
        let mut n3 = boss(100.0, 100.0, 40.0, 40.0);
        n3.ai[0] = 3.0;
        n3.rotation = 0.0;
        n3.sprite_dir = 1;
        let mut gore3 = GorePool::new();
        let mut dust3 = DustPool::new();
        let mut rng3 = UnifiedRandom::new(367);
        martian_drone_death(&n3, &mut dust3, &ctx(), &mut gore3, &mut rng3, &w, 1.0);
        assert!(gore3.slot(0).velocity.x <= -3.0 && gore3.slot(0).velocity.x >= -7.0);
        assert!(gore3.slot(0).velocity.y >= -3.0 && gore3.slot(0).velocity.y <= -1.0);
    }

    /// `NPC.cs:85641-85642` — the MartianProbe death: the 2 gores 898/899
    /// at Center-(10,10), same rotation-velocity shape as the drone.
    #[test]
    fn w4_f10_the_martian_probe_death_spawns_the_two_gores() {
        let w = air();
        // c12439 — the real 399 kind: the dust lane owns the 10x226 burst.
        let mut n = real_boss(NpcKind::MartianProbe, 100.0, 100.0, 30.0, 30.0);
        assert_eq!(n.kind.cs_id(), 399);
        n.vx = 20.0;
        n.vy = 10.0;
        n.ai[0] = 0.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(373);
        martian_probe_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(gore.slot(0).gore_type, 898);
        assert_eq!(gore.slot(1).gore_type, 899);
        // Center-(10,10) = (105,105).
        assert_eq!(gore.slot(0).position, Vec2::new(105.0, 105.0));
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        // Normal: velocity = base.velocity (+ kicks X ±2.0, Y -1..-3).
        assert!(gore.slot(0).velocity.x >= 18.0 && gore.slot(0).velocity.x <= 22.0);
        assert!(gore.slot(0).velocity.y >= 7.0 && gore.slot(0).velocity.y <= 9.0);
        // ai[0]==3: velocity = rotation vector *5 (rotation 0 -> (5,0)).
        let mut n2 = boss(100.0, 100.0, 30.0, 30.0);
        n2.ai[0] = 3.0;
        n2.rotation = 0.0;
        n2.sprite_dir = -1;
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(373);
        martian_probe_death(&n2, &mut dust2, &ctx(), &mut gore2, &mut rng2, &w, 1.0);
        assert!(gore2.slot(0).velocity.x >= 3.0 && gore2.slot(0).velocity.x <= 7.0);
        assert!(gore2.slot(0).velocity.y >= -3.0 && gore2.slot(0).velocity.y <= -1.0);
        // spriteDirection==1 flips X.
        let mut n3 = boss(100.0, 100.0, 30.0, 30.0);
        n3.ai[0] = 3.0;
        n3.rotation = 0.0;
        n3.sprite_dir = 1;
        let mut gore3 = GorePool::new();
        let mut dust3 = DustPool::new();
        let mut rng3 = UnifiedRandom::new(373);
        martian_probe_death(&n3, &mut dust3, &ctx(), &mut gore3, &mut rng3, &w, 1.0);
        assert!(gore3.slot(0).velocity.x <= -3.0 && gore3.slot(0).velocity.x >= -7.0);
        assert!(gore3.slot(0).velocity.y >= -3.0 && gore3.slot(0).velocity.y <= -1.0);
    }

    /// `NPC.cs:85660-85662` — the Scutlix death: the 3 gores 607/608 at
    /// position+width/2 (float division) and 609 at +20 Y.
    #[test]
    fn w4_f10_the_scutlix_death_offsets_by_half_width() {
        let w = air();
        // c12439 — the real 391 kind: the dust lane owns the 30x227 burst.
        let n = real_boss(NpcKind::Scutlix, 100.0, 100.0, 50.0, 40.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(379);
        scutlix_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![607, 608, 609]);
        // width/2 = 25 -> (125,100).
        assert_eq!(gore.slot(0).position, Vec2::new(125.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(125.0, 100.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
    }

    /// `NPC.cs:85686-85699` — the Martian Saucer family death: the 395
    /// core spawns 6 gores at the spread anchors, the 393/394 spawn one
    /// each at Center, and the 392 saucer spawns none.
    #[test]
    fn w4_f10_the_martian_saucer_family_death_per_type() {
        let w = air();
        // The 395 core: 6 gores. c12439 — the real 395 kind (the dust lane
        // owns the 392-395 30x228 burst).
        let n = real_boss(NpcKind::MartianSaucerCore, 100.0, 100.0, 100.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(383);
        martian_saucer_death(&n, 395, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        let types: Vec<i32> = gore.slots()[..6].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![610, 611, 612, 613, 614, 615]);
        // Center = (150,130); the 610 anchor is (130,120).
        assert_eq!(gore.slot(0).position, Vec2::new(130.0, 120.0));
        assert_eq!(gore.slot(5).position, Vec2::new(150.0, 160.0));
        // The 393 turret: one gore 616 at Center.
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(383);
        martian_saucer_death(&n, 393, &mut dust2, &ctx(), &mut gore2, &mut rng2, &w, 1.0);
        assert_eq!(gore2.slot(0).gore_type, 616);
        assert_eq!(gore2.slot(0).position, Vec2::new(150.0, 130.0));
        // The 394 cannon: one gore 617.
        let mut gore3 = GorePool::new();
        let mut dust3 = DustPool::new();
        let mut rng3 = UnifiedRandom::new(383);
        martian_saucer_death(&n, 394, &mut dust3, &ctx(), &mut gore3, &mut rng3, &w, 1.0);
        assert_eq!(gore3.slot(0).gore_type, 617);
        // The 392 saucer: no gore.
        let mut gore4 = GorePool::new();
        let mut dust4 = DustPool::new();
        let mut rng4 = UnifiedRandom::new(383);
        martian_saucer_death(&n, 392, &mut dust4, &ctx(), &mut gore4, &mut rng4, &w, 1.0);
        assert_eq!(gore4.slots().iter().filter(|g| g.active).count(), 0);
    }

    /// `NPC.cs:85720-85723` — the GraniteGolem death: the 4 gores
    /// 718/719/720/721 at +0/+10/+20/+40 Y; the 483 flyer spawns none.
    #[test]
    fn w4_f10_the_granite_golem_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 50.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(389);
        granite_golem_death(&n, 482, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![718, 719, 720, 721]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 110.0));
        assert_eq!(gore.slot(2).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 140.0));
        // The 483 flyer: no gore.
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(389);
        granite_golem_death(&n, 483, &mut dust2, &ctx(), &mut gore2, &mut rng2, &w, 1.0);
        assert_eq!(gore2.slots().iter().filter(|g| g.active).count(), 0);
    }

    /// `NPC.cs:85742-85745` — the RockGolem death: the 4 gores
    /// 1210/1211/1212/1213 at +0/+10/+20/+40 Y, after the 30-dust type-1
    /// burst.
    #[test]
    fn w4_f10_the_rock_golem_death_spawns_the_four_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 50.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(397);
        rock_golem_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..4].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![1210, 1211, 1212, 1213]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 140.0));
    }

    /// `NPC.cs:85849-85856` — the party slime confetti: the gore loop draws
    /// Next(276,283) per gore + 2 kicks + the scale Next(-20,21) + the
    /// velocity.X Next(-50,51). The count is 5 living / 15 dead. The twin
    /// replay pins the full dust+gore draw sequence for the death count.
    #[test]
    fn w4_f10_the_party_slime_confetti_draws_the_full_sequence() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 30.0);
        n.ai[1] = 1345.0;
        n.hp = 0; // death -> num314 = 15
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(401);
        party_slime_confetti(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w);
        // 15 gores of type 276-282.
        let active = gore.slots()[..15].iter().filter(|g| g.active).count();
        assert_eq!(active, 15);
        for g in &gore.slots()[..15] {
            assert!((276..283).contains(&g.gore_type), "confetti type {}", g.gore_type);
        }
        // The twin: 30 dusts x (Next(139,143) + 6-draw census + Next(-30,31)
        // + Next(-50,51)), then 15 gores x (Next(276,283) + 2 kicks +
        // Next(-20,21) + Next(-50,51)).
        let mut twin = UnifiedRandom::new(401);
        for _ in 0..30 {
            let _ty = twin.next_range(139, 143);
            let _px = twin.next_max(36);
            let _py = twin.next_max(26);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
            let _sj = twin.next_range(-30, 31);
            let _xj = twin.next_range(-50, 51);
        }
        for _ in 0..15 {
            let _ty = twin.next_range(276, 283);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
            let _sj = twin.next_range(-20, 21);
            let _xj = twin.next_range(-50, 51);
        }
        assert_eq!(rng.peek(), twin.peek(), "the confetti mirrors the C# draws");
    }

    /// `NPC.cs:85858-85890` — the slime family (1/16/71/244/535) death
    /// half: 50x dust-4 at `(2*hitDirection, -2f, alpha, this.color)`; the
    /// 16 returns the `Next(2)+2` Baby Slime spawn seam, the 1 does not.
    #[test]
    fn w4_f10_the_slime_family_death_bursts_fifty_and_seams_the_16() {
        let w = air();
        let mut n = boss(100.0, 100.0, 30.0, 44.0);
        n.alpha = 120;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(433);
        let mut out = HitEffectOutcomeC::default();
        slime_family_death(&n, 16, &mut dust, &ctx(), &mut rng, &w, 1.0, &mut out);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 50, "fifty type-4 puffs");
        assert!(live.iter().all(|d| d.dust_type == 4));
        assert!(live.iter().all(|d| d.alpha == 120), "this.alpha carried");
        // Anchor: `(int)(100 + 30/2), (int)(100 + 44)` = (115, 144).
        assert_eq!(out.slime_child_spawn, Some((115.0, 144.0)));
        // The twin: 50 default dust-4 draws (6 each), nothing else.
        let mut twin = UnifiedRandom::new(433);
        for _ in 0..50 {
            let _px = twin.next_max(26);
            let _py = twin.next_max(40);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the slime family death mirrors the C# draws");
        // A non-16 member (1) draws the same burst but spawns no children.
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(433);
        let mut out2 = HitEffectOutcomeC::default();
        slime_family_death(&n, 1, &mut dust2, &ctx(), &mut rng2, &w, 1.0, &mut out2);
        assert_eq!(out2.slime_child_spawn, None, "only the 16 spawns");
    }

    /// `NPC.cs:85925-85929` — the Scarecrow death: the 5 gores
    /// 441/442/443/444/445 at +0/+20/+34 Y, after the 60-dust type-194
    /// scale-1.1 burst.
    #[test]
    fn w4_f10_the_scarecrow_death_spawns_the_five_gores() {
        let w = air();
        // c12439 — the real 305 kind: the dust lane owns the 305-314 burst.
        let n = real_boss(NpcKind::Scarecrow1, 100.0, 100.0, 44.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(409);
        scarecrow_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![441, 442, 443, 444, 445]);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        assert_eq!(gore.slot(1).position, Vec2::new(100.0, 120.0));
        assert_eq!(gore.slot(3).position, Vec2::new(100.0, 134.0));
    }

    /// `NPC.cs:85949` — the Pumpking death: the 9-gore loop 476-484 at
    /// position with velocity x0, after the 60-dust type-189 scale-1.1
    /// burst.
    #[test]
    fn w4_f10_the_pumpking_death_spawns_the_nine_gore_loop() {
        let w = air();
        // c12439 — the real 327 kind: the dust lane owns the 60x189 burst.
        let n = real_boss(NpcKind::Pumpking, 100.0, 100.0, 60.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(419);
        pumpking_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        let types: Vec<i32> = gore.slots()[..9].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![476, 477, 478, 479, 480, 481, 482, 483, 484]);
        for i in 0..9 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:85976-85980` — the IceQueen death: the 5 gores
    /// 513/514/514/515/516 at position with velocity x0, no dust burst.
    #[test]
    fn w4_f10_the_ice_queen_death_spawns_the_five_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 50.0, 60.0);
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(421);
        ice_queen_death(&n, &mut gore, &mut rng, &w);
        let types: Vec<i32> = gore.slots()[..5].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![513, 514, 514, 515, 516]);
        for i in 0..5 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:85970` — the MourningWood death: the 7-gore loop 469-475 at
    /// position with velocity x0, after the 60-dust type-191 scale-1.1
    /// burst.
    #[test]
    fn w4_f10_the_mourning_wood_death_spawns_the_seven_gore_loop() {
        let w = air();
        // c12439 — the real 325 kind: the dust lane owns the 60x191 burst.
        let n = real_boss(NpcKind::MourningWood, 100.0, 100.0, 60.0, 80.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(431);
        mourning_wood_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        let types: Vec<i32> = gore.slots()[..7].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![469, 470, 471, 472, 473, 474, 475]);
        for i in 0..7 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:85999-86003` — the Everscream death: the two gore loops
    /// 508-512 then 509-512 (9 gores) at position with velocity x0, after
    /// the 60-dust type-196 burst.
    #[test]
    fn w4_f10_the_everscream_death_spawns_both_loops() {
        let w = air();
        // c12439 — the real 344 kind: the dust lane owns the 60x196 burst.
        let n = real_boss(NpcKind::Everscream, 100.0, 100.0, 60.0, 80.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(433);
        everscream_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        let types: Vec<i32> = gore.slots()[..9].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![508, 509, 510, 511, 512, 509, 510, 511, 512]);
        for i in 0..9 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:86056` — the SlimeMasked death: the single gore 440 at
    /// position, after the 50-dust type-192 gray alpha-100 burst.
    #[test]
    fn w4_f10_the_slime_masked_death_spawns_the_single_gore() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 30.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(439);
        slime_masked_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(gore.slot(0).gore_type, 440);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        let d = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(d.color, Color::new(100, 100, 100, 100));
        assert_eq!(d.alpha, 100);
    }

    /// `NPC.cs:86083-86095` — the Golem body's 13 gores: the 6 random-
    /// position 368/370 (Next(width)+Next(height) per gore before spawn)
    /// then the fixed tail 360/361/362/363/364/367/366 at position. The twin
    /// replay pins the per-gore position draws + kicks.
    #[test]
    fn w4_f10_the_golem_body_random_gores_draw_position_first() {
        let w = air();
        let n = boss(100.0, 100.0, 60.0, 80.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(443);
        golem_body_random_gores(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..13].iter().map(|g| g.gore_type).collect();
        assert_eq!(
            types,
            vec![368, 370, 368, 370, 368, 370, 360, 361, 362, 363, 364, 367, 366]
        );
        // The fixed tail sits at position.
        for i in 6..13 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
        // The twin: 50 type-148 dusts, then 6 x (Next(60) + Next(80) + 2
        // kicks), then the 7 fixed gores' kicks.
        let mut twin = UnifiedRandom::new(443);
        for _ in 0..50 {
            let _px = twin.next_max(56);
            let _py = twin.next_max(76);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        for _ in 0..6 {
            let _px = twin.next_max(60);
            let _py = twin.next_max(80);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        for _ in 0..7 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the golem body mirrors the C# draws");
    }

    /// `NPC.cs:86099-86105` — the GolemHeadFree death: the 4 random
    /// 368/370 gores then the fixed 365/363/362 at position.
    #[test]
    fn w4_f10_the_golem_head_free_death_spawns_the_seven_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 50.0, 50.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(449);
        golem_head_free_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..7].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![368, 370, 368, 370, 365, 363, 362]);
        for i in 4..7 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:86109-86111` — the Golem fist death: the 3 gores
    /// 369/371/370 at position.
    #[test]
    fn w4_f10_the_golem_fist_death_spawns_the_three_gores() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 40.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(457);
        golem_fist_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![369, 371, 370]);
        for i in 0..3 {
            assert_eq!(gore.slot(i).position, Vec2::new(100.0, 100.0));
        }
    }

    /// `NPC.cs:86176` — the IceGolem death: the single gore 359 at
    /// position, after the 200-dust type-161 burst.
    #[test]
    fn w4_f10_the_ice_golem_death_spawns_the_single_gore() {
        let w = air();
        let n = boss(100.0, 100.0, 50.0, 60.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(461);
        ice_golem_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(gore.slot(0).gore_type, 359);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
    }

    /// `NPC.cs:86158` — the UmbrellaSlime death: the single gore 314 at
    /// position, after the 50-dust type-4 blue alpha-100 burst.
    #[test]
    fn w4_f10_the_umbrella_slime_death_spawns_the_single_gore() {
        let w = air();
        // c12438/c12439 — the real 225 kind: the dust lane owns the 50x4
        // blue burst (`dust_lane_owns(225)`), so the gore lane emits only
        // the gore 314.
        let n = real_boss(NpcKind::UmbrellaSlime, 100.0, 100.0, 40.0, 30.0);
        assert_eq!(n.kind.cs_id(), 225);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(463);
        umbrella_slime_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(gore.slot(0).gore_type, 314);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        // The analogous non-lane kind (Zombie, cs_id 3) still exercises the
        // gated dust branch: blue alpha-100 type-4.
        let n2 = boss(100.0, 100.0, 40.0, 30.0);
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(463);
        umbrella_slime_death(&n2, &mut dust2, &ctx(), &mut gore2, &mut rng2, &w, 1.0);
        assert_eq!(gore2.slot(0).gore_type, 314);
        let d = dust2.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(d.color, Color::new(0, 80, 255, 100));
    }

    /// `NPC.cs:86249-86253` / `:86273-86277` — the LadyBug / Stinkbug
    /// deaths: the critter gated-dust burst then two Next(2)-gated gores.
    /// The twin replay pins the gate draws (both branches spawn a dust; the
    /// gore gates draw even when refused).
    #[test]
    fn w4_f10_the_ladybug_and_stinkbug_deaths_gate_the_gores() {
        let w = air();
        for (f, gores) in [
            (ladybug_death as fn(&Npc, &mut DustPool, &SpawnCtx, &mut GorePool, &mut UnifiedRandom, &World, f32), [1148, 1149]),
            (stinkbug_death, [1275, 1276]),
        ] {
            let n = boss(100.0, 100.0, 20.0, 20.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(467);
            f(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
            // The twin: 6 x (6-draw census + Next(2) gate), then 2 x (Next(2)
            // gate; a taken gate adds 2 kicks).
            let mut twin = UnifiedRandom::new(467);
            for _ in 0..6 {
                let _px = twin.next_max(16);
                let _py = twin.next_max(16);
                let _vx = twin.next_range(-20, 21);
                let _vy = twin.next_range(-20, 21);
                let _row = twin.next_max(3);
                let _scale = twin.next_range(-20, 21);
                let _gate = twin.next_max(2);
            }
            for _ in 0..2 {
                if twin.next_max(2) == 0 {
                    let _ky = twin.next_range(10, 31);
                    let _kx = twin.next_range(-20, 21);
                }
            }
            assert_eq!(rng.peek(), twin.peek(), "the critter death mirrors the C# draws");
            // Every spawned gore is one of the two gated types.
            for g in gore.slots().iter().filter(|g| g.active) {
                assert!(gores.contains(&g.gore_type), "critter type {}", g.gore_type);
            }
        }
    }

    /// `NPC.cs:86388-86389` / `:86409-86410` / `:86430` — the snail hit:
    /// the gores fire on EVERY hit (547/548, 549/550, 1256), the gated dust
    /// only on death. A living snail spawns gores but no dust.
    #[test]
    fn w4_f10_the_snail_hit_spawns_gores_even_when_living() {
        let w = air();
        // Living snail: gores but no dust.
        let mut n = boss(100.0, 100.0, 24.0, 20.0);
        n.hp = 10;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(479);
        snail_hit(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0, 201, &[547, 548]);
        let types: Vec<i32> = gore.slots()[..2].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![547, 548]);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
        // Dead snail: gores + the gated dust.
        let mut n2 = boss(100.0, 100.0, 24.0, 20.0);
        n2.hp = 0;
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(479);
        snail_hit(&n2, &mut dust2, &ctx(), &mut gore2, &mut rng2, &w, 1.0, 202, &[549, 550]);
        let types2: Vec<i32> = gore2.slots()[..2].iter().map(|g| g.gore_type).collect();
        assert_eq!(types2, vec![549, 550]);
        assert!(dust2.slots().iter().filter(|d| d.active).count() > 0);
        // The MagmaSnail: one gore 1256.
        let mut n3 = boss(100.0, 100.0, 24.0, 20.0);
        n3.hp = 0;
        let mut gore3 = GorePool::new();
        let mut dust3 = DustPool::new();
        let mut rng3 = UnifiedRandom::new(479);
        snail_hit(&n3, &mut dust3, &ctx(), &mut gore3, &mut rng3, &w, 1.0, 174, &[1256]);
        assert_eq!(gore3.slot(0).gore_type, 1256);
    }

    /// `NPC.cs:86453` — the IceTortoise death: the single gore 180 at
    /// position, after the 50-dust type-67 velocity-scaled burst.
    #[test]
    fn w4_f10_the_ice_tortoise_death_spawns_the_single_gore() {
        let w = air();
        let mut n = boss(100.0, 100.0, 50.0, 40.0);
        n.vx = 3.0;
        n.vy = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(487);
        ice_tortoise_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w);
        assert_eq!(gore.slot(0).gore_type, 180);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        // The dust carries noGravity and the velocity x0.2 post-write.
        let d = dust.slots().iter().find(|d| d.active).unwrap();
        assert!(d.no_gravity);
    }

    /// `NPC.cs:86577` — the Slimer death: the gore 94 with the alpha copy
    /// (55), after the 50-dust type-14 velocity-x2 burst; the NPC-81 spawn
    /// seam is returned.
    #[test]
    fn w4_f10_the_slimer_death_spawns_the_gore_and_returns_the_seam() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 30.0);
        n.alpha = 55;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(491);
        let mut out = HitEffectOutcomeC::default();
        slimer_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0, &mut out, 0);
        assert_eq!(gore.slot(0).gore_type, 94);
        assert_eq!(gore.slot(0).alpha, 55);
        assert_eq!(gore.slot(0).position, Vec2::new(100.0, 100.0));
        // The spawn anchor = (pos.X + width/2, pos.Y + height) = (120,130).
        assert_eq!(out.slimer_spawn, Some((120.0, 130.0)));
    }

    /// A03-0063 — the 121 Slimer's `NewNPC(..., 81)` For-the-Worthy Next(3)
    /// roll (`NPC.cs:86573` -> `:81731`) runs BEFORE the gore-94 draw
    /// (`:86577`), inside the `Main.netMode != 1` block (`:86569`); on the
    /// client neither the roll, the gore nor the spawn seam is produced.
    #[test]
    fn a03_0063_slimer_ftw_draw_precedes_gore_and_is_client_gated() {
        let mut w = air();
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut n = boss(100.0, 100.0, 40.0, 30.0);
        n.alpha = 55;
        // Client (netMode 1): the 50-dust burst only — no roll, no gore, no
        // spawn seam. `r_client` therefore sits right after the 50 dust draws.
        let mut g_client = GorePool::new();
        let mut d_client = DustPool::new();
        let mut r_client = UnifiedRandom::new(491);
        let mut o_client = HitEffectOutcomeC::default();
        slimer_death(&n, &mut d_client, &ctx(), &mut g_client, &mut r_client, &w, 1.0, &mut o_client, 1);
        assert!(o_client.slimer_spawn.is_none(), "client spawns no 81");
        assert!(
            !g_client.slots().iter().any(|g| g.active),
            "client draws no gore 94 (:86569 wraps it)"
        );
        assert_eq!(d_client.slots().iter().filter(|d| d.active).count(), 50);
        // Expected host stream: the client's post-dust state + the FTW
        // Next(3) at NewNPC, then the same gore-94 draws.
        let mut expected = r_client.clone();
        let _ = expected.next_max(3);
        let mut g_exp = GorePool::new();
        g_exp.new_gore(
            &mut expected,
            &w,
            Vec2::new(100.0, 100.0),
            Vec2::new(n.vx, n.vy),
            94,
            n.scale,
        );
        let mut g_host = GorePool::new();
        let mut d_host = DustPool::new();
        let mut r_host = UnifiedRandom::new(491);
        let mut o_host = HitEffectOutcomeC::default();
        slimer_death(&n, &mut d_host, &ctx(), &mut g_host, &mut r_host, &w, 1.0, &mut o_host, 0);
        assert_eq!(o_host.slimer_spawn, Some((120.0, 130.0)));
        assert_eq!(g_host.slot(0).gore_type, 94);
        assert_eq!(g_host.slot(0).alpha, 55);
        assert_eq!(
            r_host, expected,
            "the FTW Next(3) sits between the 50 dust draws and the gore-94 draws"
        );
    }

    /// `NPC.cs:86552-86568` / `:86584-86601` — the 81 CorruptSlime death: the shared 50-dust
    /// type-14 velocity-x2 burst, then the scale-gated baby-slime seam. No
    /// gore at all (the 81's arm is an `else if (scale >= 1f)`).
    #[test]
    fn w4_f10_the_corrupt_slime_death_gates_the_baby_seam_on_scale() {
        let w = air();
        let mut n = Npc::new(NpcKind::CorruptSlime, 100.0, 100.0, 1, 0.0);
        n.hp = 0;
        n.scale = 1.0;
        n.alpha = 55;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(811);
        let mut out = HitEffectOutcomeC::default();
        corrupt_slime_death(&n, &mut dust, &ctx(), &mut rng, &w, 1.0, &mut out, 0);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 50);
        // The anchor = (pos.X + width/2, pos.Y + height) = (122, 133).
        assert_eq!(out.corrupt_slime_spawn, Some((122.0, 133.0)));
        assert!(out.slimer_spawn.is_none());

        // scale < 1: the seam stays empty (no draw, no spawn).
        let mut small = Npc::new(NpcKind::CorruptSlime, 100.0, 100.0, 1, 0.0);
        small.hp = 0;
        small.scale = 0.5;
        let mut out2 = HitEffectOutcomeC::default();
        corrupt_slime_death(&small, &mut dust, &ctx(), &mut rng, &w, 1.0, &mut out2, 0);
        assert!(out2.corrupt_slime_spawn.is_none());
    }

    /// The f10-overrun DELETE receipt (f5 research/111 §8, re-censused at
    /// this tip `012bdcec3`): the `:85560-89832` window is f5's
    /// (`npc_hit_effect_d.rs`) — the dispatcher here must spawn NOTHING for
    /// the deleted arms' kinds. Spot-kinds across the deleted band: 50
    /// KingSlime (the band head), 369 town pet, 87 Wyvern (the NAME-TWIN —
    /// the DD2 558 fn stays), 134 Destroyer, 156 RedDevil (the band tail).
    /// WRITTEN, NOT RUN (code-only).
    #[test]
    fn w4_f10_the_overrun_delete_leaves_the_f5_window_unclaimed() {
        let w = air();
        for ty in [50, 369, 87, 134, 156] {
            let mut n = boss(100.0, 100.0, 60.0, 48.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            let out = hit_effect_c(&mut n, ty, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
            assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 0);
            assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);
            assert!(out.nebula_brain_spawn.is_none());
            assert!(out.slimer_spawn.is_none());
        }
        // The DD2 558 Wyvern twin KEEPS its 7-gore per-tier arm (site 101-107).
        let mut n = boss(100.0, 100.0, 60.0, 48.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        hit_effect_c(&mut n, 558, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
        assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 7);
    }

    /// The wave-C dispatch gates the flipped Betsy branch on
    /// `spriteDirection == -1` and `life <= 0`; a non-flipped or living
    /// Betsy spawns nothing here (the non-flipped branch is wave B's).
    #[test]
    fn w4_f10_the_dispatch_gates_the_flipped_betsy_branch() {
        let w = air();
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(5);
        // Flipped + dead -> the 10 gores.
        let mut n = boss(100.0, 100.0, 232.0, 156.0);
        hit_effect_c(&mut n, 551, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
        assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 10);
        // Non-flipped -> nothing here (wave B's branch).
        let mut gore2 = GorePool::new();
        let mut dust2 = DustPool::new();
        let mut n2 = boss(100.0, 100.0, 232.0, 156.0);
        n2.sprite_dir = 1;
        hit_effect_c(&mut n2, 551, 1.0, 10.0, &mut gore2, &mut dust2, &ctx(), &mut rng, &w);
        assert_eq!(gore2.slots().iter().filter(|g| g.active).count(), 0);
        // Living -> nothing (the hit half is dust-only, the wiring wave's).
        let mut gore3 = GorePool::new();
        let mut dust3 = DustPool::new();
        let mut n3 = boss(100.0, 100.0, 232.0, 156.0);
        n3.hp = 50;
        hit_effect_c(&mut n3, 551, 1.0, 10.0, &mut gore3, &mut dust3, &ctx(), &mut rng, &w);
        assert_eq!(gore3.slots().iter().filter(|g| g.active).count(), 0);
    }

    /// F191 c1189 — `NPC.cs:85317-85338` (372/373) vs `:85369-85390`
    /// (370): the Sharkron pair's death arm is owned by
    /// `world_sim/npcs.rs::style74_death_feed` (the 388/418 precedent);
    /// `hit_effect_c` must not re-spawn the four gores. Sharkron2's cs_id is
    /// 373 (WIRE_IDS; DukeFishron is 370), so the pair must not fall into
    /// the Duke Fishron six-gore arm.
    #[test]
    fn f191_the_sharkron_pair_is_owned_by_the_style74_feed() {
        let w = air();
        for kind in [NpcKind::Sharkron, NpcKind::Sharkron2] {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.hp = 0;
            n.scale = 1.0;
            let ty = kind.cs_id() as i32;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(401);
            hit_effect_c(&mut n, ty, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
            assert_eq!(
                gore.slots().iter().filter(|g| g.active).count(),
                0,
                "the style74 feed owns the 372/373 gores ({kind:?})"
            );
            assert_eq!(
                dust.slots().iter().filter(|d| d.active).count(),
                0,
                "the dust lanes own the 75-dust burst ({kind:?})"
            );
        }
    }

    /// F191 c1190 — `NPC.cs:86059-86113`: the 245-249 Golem arm keys on
    /// the true vanilla type; `cs_id()` returns each part's own id
    /// (GolemHead 246, GolemFistLeft 247, GolemFistRight 248,
    /// GolemHeadFree 249; only the bestiary credit folds onto the body 245).
    /// 246 spawns no dust/gore (the 249 spawn is the roster seam);
    /// 249/247/248 keep their own arms; only 245 is the 13-gore body.
    #[test]
    fn f191_the_golem_parts_use_their_true_vanilla_types() {
        let w = air();
        let cases: [(NpcKind, usize, usize, &[i32]); 5] = [
            (NpcKind::Golem, 13, 50, &[368, 370, 368, 370, 368, 370]),
            (NpcKind::GolemHead, 0, 0, &[]),
            (NpcKind::GolemHeadFree, 7, 50, &[368, 370, 368, 370]),
            (NpcKind::GolemFistLeft, 3, 50, &[369, 371, 370]),
            (NpcKind::GolemFistRight, 3, 50, &[369, 371, 370]),
        ];
        for (kind, want_gores, want_dust, prefix) in cases {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.hp = 0;
            n.scale = 1.0;
            let ty = kind.cs_id() as i32;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(409);
            hit_effect_c(&mut n, ty, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
            let gores: Vec<i32> = gore
                .slots()
                .iter()
                .filter(|g| g.active)
                .map(|g| g.gore_type)
                .collect();
            assert_eq!(gores.len(), want_gores, "{kind:?}");
            assert_eq!(&gores[..prefix.len()], prefix, "{kind:?}");
            let dust_n = dust.slots().iter().filter(|d| d.active).count();
            assert_eq!(dust_n, want_dust, "{kind:?}");
        }
    }

    /// c12412/c12413 — `NPC.cs:84491-84559`: the 405/406 Stardust Cell death
    /// arm. The 60-iteration type-229 ring draws the DEAD `NextDouble` +
    /// `Next(24, 41)`, the `width / 4` box census (6 draws) and `Next(45, 91)`
    /// only for i >= 30; 405 returns the split seam at `(int)Center.X,
    /// (int)Bottom.Y`, 406 returns none, and neither spawns a gore.
    #[test]
    fn c12412_the_stardust_cell_death_ring_draws_sixty_and_splits_the_405() {
        let w = air();
        for (kind, empty_split, ty, anchor) in [
            (NpcKind::StardustCellBig, false, 405, (122.0, 144.0)),
            (NpcKind::StardustCellSmall, true, 406, (0.0, 0.0)),
        ] {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.hp = 0;
            n.scale = 1.0;
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(419);
            let out = hit_effect_c(
                &mut n, ty, 1.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w,
            );
            if empty_split {
                assert_eq!(out.stardust_cell_split, None, "406 does not split");
            } else {
                assert_eq!(out.stardust_cell_split, Some(anchor), "405 split anchor");
            }
            assert_eq!(
                gore.slots().iter().filter(|g| g.active).count(),
                0,
                "no gore in the 405/406 arm"
            );
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 60, "the 60-dust ring");
            assert!(live
                .iter()
                .all(|d| d.dust_type == 229 && d.no_gravity && d.scale == 0.7));
            // The twin: per iteration the dead NextDouble + Next(24, 41),
            // the (w/4)*2 box census (6 draws), Next(45, 91) for i >= 30.
            let step = (if ty == 405 { 44i32 } else { 22i32 }) / 4;
            let mut twin = UnifiedRandom::new(419);
            for i in 0..60u32 {
                let _ = twin.next_double();
                let _ = twin.next_range(24, 41);
                let _px = twin.next_max(step * 2 - 4);
                let _py = twin.next_max(step * 2 - 4);
                let _vx = twin.next_range(-20, 21);
                let _vy = twin.next_range(-20, 21);
                let _row = twin.next_max(3);
                let _scale = twin.next_range(-20, 21);
                if i >= 30 {
                    let _speed = twin.next_range(45, 91);
                }
            }
            assert_eq!(rng.peek(), twin.peek(), "405/406 {ty} mirrors the C# draws");
        }
    }

    /// c12414 — `NPC.cs:85340-85367`: the 371 Detonating Bubble death arm.
    /// The 60-iteration type-212 ring draws the DEAD `NextDouble` +
    /// `Next(24, 41)`, the 50x50 Centre-25 census (6 draws), `Next(45, 91)`
    /// for i >= 30 and the `NextDouble` hue after it; every dust keeps
    /// noGravity and scale 0.7.
    #[test]
    fn c12414_the_detonating_bubble_death_ring_draws_sixty() {
        let w = air();
        let mut n = Npc::new(NpcKind::DetonatingBubble, 100.0, 100.0, 1, 0.0);
        n.hp = 0;
        n.scale = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(421);
        hit_effect_c(&mut n, 371, 0.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
        assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 0);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 60, "the 60-dust type-212 burst");
        assert!(
            live.iter()
                .all(|d| d.dust_type == 212 && d.no_gravity && d.scale == 0.7),
            "type-212, noGravity, scale 0.7"
        );
        assert!(live.iter().all(|d| d.color != Color::default()), "the hsl+Lerp colour wrote");
        // The twin: per iteration dead NextDouble + Next(24, 41), the 6-draw
        // 50x50 census, Next(45, 91) for i >= 30, then the hue NextDouble.
        let mut twin = UnifiedRandom::new(421);
        for i in 0..60u32 {
            let _ = twin.next_double();
            let _ = twin.next_range(24, 41);
            let _px = twin.next_max(46);
            let _py = twin.next_max(46);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
            if i >= 30 {
                let _speed = twin.next_range(45, 91);
            }
            let _hue = twin.next_double();
        }
        assert_eq!(rng.peek(), twin.peek(), "the 371 death mirrors the C# draws");
    }

    /// c12416 — the witness with the REAL 551 kind (`DD2Betsy`,
    /// `cs_id() == 551`): the gore lane's dust loop is gated off because the
    /// death-dust lane owns 551 (`npc_death_dust::dust_lane_owns(551)`), so
    /// `betsy_flipped_death` emits the 10 gores with ZERO dust. The
    /// `NpcKind::Zombie` placeholder rows above stay for the gore geometry.
    #[test]
    fn c12416_the_betsy_flipped_death_is_gore_only_for_the_real_551_kind() {
        let w = air();
        let mut n = Npc::new(NpcKind::DD2Betsy, 100.0, 100.0, 1, 0.0);
        n.hp = 0;
        n.scale = 1.0;
        n.sprite_dir = -1;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(431);
        betsy_flipped_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            0,
            "the dust lane owns 551's 20-dust burst"
        );
        let types: Vec<i32> = gore.slots()[..10].iter().map(|g| g.gore_type).collect();
        assert_eq!(
            types,
            vec![1079, 1080, 1080, 1081, 1082, 1083, 1084, 1085, 1085, 1086]
        );
    }

    /// c12401 — the REAL 439 Cultist Boss (`NpcKind::AncientCultist`): the
    /// death-dust lane owns 439 (`dust_lane_owns(439)`), so the gore lane's
    /// `death_dust_count` gate skips BOTH dust loops and the RNG matches a
    /// twin that starts at the bone loop (`NPC.cs:85254-85264`).
    #[test]
    fn c12401_the_cultist_boss_gore_lane_skips_lane_owned_dust_for_the_real_439() {
        let w = air();
        let mut n = Npc::new(NpcKind::AncientCultist, 100.0, 100.0, 1, 0.0);
        n.size_override = Some((40.0, 60.0));
        n.hp = 0;
        n.scale = 1.0;
        assert_eq!(n.kind.cs_id(), 439);
        assert!(crate::npc_death_dust::dust_lane_owns(439));
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(307);
        cultist_boss_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            0,
            "the dust lane owns 439's 30x5 + 10x16 burst"
        );
        let mut twin = UnifiedRandom::new(307);
        let count = twin.next_range(1, 4);
        for _ in 0..count {
            let _ty = twin.next_range(11, 14);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        for _ in 0..4 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the 439 gore lane starts at the bone loop");
        let n_active = gore.slots().iter().filter(|g| g.active).count();
        let fixed: Vec<i32> = gore.slots()[n_active - 4..n_active].iter().map(|g| g.gore_type).collect();
        assert_eq!(fixed, vec![902, 903, 901, 901]);
    }

    /// c12401 — the REAL 387 MartianTurret (`NpcKind::MartianTurret`): the
    /// dust lane owns 387, so the gore lane emits ZERO dust (no scale-0.5
    /// slot) and only the 3 gores 603/603/604 plus their kicks draw.
    #[test]
    fn c12401_the_martian_turret_gore_lane_skips_lane_owned_dust_for_the_real_387() {
        let w = air();
        let mut n = Npc::new(NpcKind::MartianTurret, 100.0, 100.0, 1, 0.0);
        n.size_override = Some((44.0, 50.0));
        n.hp = 0;
        n.scale = 1.0;
        assert_eq!(n.kind.cs_id(), 387);
        assert!(crate::npc_death_dust::dust_lane_owns(387));
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(349);
        martian_turret_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w, 1.0);
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            0,
            "the dust lane owns 387's 30x226 burst"
        );
        let types: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![603, 603, 604]);
        let mut twin = UnifiedRandom::new(349);
        for _ in 0..3 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "the 387 gore lane draws only the 3 gore kicks");
    }

    /// c12401 — the composite C# order (`NPC.cs:85243-85264`): the 439
    /// death-dust lane (`death_dust_feed` -> `death_dust_draws`) pays
    /// 30×type-5 then 10×type-16, then the gore lane pays the bone loop and
    /// the 4 fixed gores — the combined stream matches one twin of the C#
    /// sequence.
    #[test]
    fn c12401_the_cultist_boss_death_dust_feed_then_gore_lane_matches_csharp_order() {
        let w = air();
        let mut n = Npc::new(NpcKind::AncientCultist, 100.0, 100.0, 1, 0.0);
        n.size_override = Some((40.0, 60.0));
        n.hp = 0;
        n.scale = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let ctx = ctx();
        let mut rng = UnifiedRandom::new(307);
        {
            let mut fx = crate::npc_death_dust::DeathFx {
                ty: 439,
                pos: Vec2::new(n.x, n.y),
                w: 40,
                h: 60,
                vel: Vec2::new(0.0, 0.0),
                hit_dir: 1,
                old_pos: [Vec2::ZERO; 60],
                trail_len: 0,
                rng: &mut rng,
                dust: &mut dust,
                ctx: &ctx,
                world: &w,
            };
            crate::npc_death_dust::death_dust_draws(&mut fx);
        }
        cultist_boss_death(&n, &mut dust, &ctx, &mut gore, &mut rng, &w, 1.0);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 40, "30 type-5 + 10 type-16 dusts");
        assert_eq!(live.iter().filter(|d| d.dust_type == 5).count(), 30);
        assert_eq!(live.iter().filter(|d| d.dust_type == 16).count(), 10);
        let mut twin = UnifiedRandom::new(307);
        let census = |r: &mut UnifiedRandom| {
            let _px = r.next_max(36);
            let _py = r.next_max(56);
            let _vx = r.next_range(-20, 21);
            let _vy = r.next_range(-20, 21);
            let _row = r.next_max(3);
            let _scale = r.next_range(-20, 21);
        };
        for _ in 0..30 {
            census(&mut twin);
        }
        for _ in 0..10 {
            census(&mut twin);
        }
        let count = twin.next_range(1, 4);
        for _ in 0..count {
            let _ty = twin.next_range(11, 14);
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        for _ in 0..4 {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "dust feed then gore lane mirrors C# 85243-85264");
    }

    /// c12409 — `NPC.cs:83696-83711`: the 378 ChatteringTeethBomb death arm
    /// emits 20× type-7 dust on death (nothing for the live half here — that
    /// rides `npc_hit_dust`'s 378 arm).
    #[test]
    fn c12409_the_chattering_teeth_bomb_death_emits_twenty_dust_7() {
        let w = air();
        let mut n = Npc::new(NpcKind::ChatteringTeethBomb, 100.0, 100.0, 1, 0.0);
        n.size_override = Some((30.0, 30.0));
        n.hp = 0;
        n.scale = 1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(433);
        hit_effect_c(&mut n, 378, 0.0, 10.0, &mut gore, &mut dust, &ctx(), &mut rng, &w);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 20);
        // `Dust.cs:197-198`: the Scale arg (1) multiplies the NewDust roll
        // `1 + Next(-20, 21) * 0.01`, so the stored scale is in [0.8, 1.2].
        assert!(live.iter().all(|d| d.dust_type == 7 && d.alpha == 0));
        assert!(
            live.iter().all(|d| (0.8..=1.2).contains(&d.scale)),
            "scale is the NewDust roll 1 + Next(-20, 21) * 0.01"
        );
        assert!(live.iter().any(|d| d.scale != 1.0), "the roll was applied");
        assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 0);
    }

    /// A02-0016 — `NPC.cs:83737-83769`, `:85765-85831`, `:86024-86040`,
    /// `:86126-86142`, `:86195-86359`, `:86498-86513`: every death-dust-only
    /// arm pays its C# burst (count, dust type, alpha/tint and the gated
    /// critter scale writes); the 141 burst also mirrors the C# NewDust draw
    /// order on the UpdateNPCs stream.
    #[test]
    fn a02_0016_death_dust_only_arms_emit_their_csharp_bursts() {
        let w = air();
        let c = ctx();
        let dead = |alpha: u8, scale: f32| {
            let mut n = Npc::new(NpcKind::Zombie, 100.0, 100.0, 1, 0.0);
            n.size_override = Some((40.0, 30.0));
            n.hp = 0;
            n.alpha = alpha;
            n.scale = scale;
            n
        };

        // Plain `Dust.NewDust` death bursts: (type, count, dust, alpha, tint).
        let singles: [(i32, usize, i32, i32, Color); 8] = [
            (141, 50, 4, 77, Color::new(210, 230, 140, 255)),
            (204, 50, 4, 100, Color::new(149, 208, 104, 255)),
            (304, 60, 189, 0, Color::default()),
            (537, 50, 32, 0, Color::default()),
            (333, 50, 4, 150, Color::new(73, 147, 221, 200)),
            (334, 50, 4, 150, Color::new(24, 146, 79, 200)),
            (335, 50, 4, 150, Color::new(194, 46, 50, 200)),
            (336, 50, 4, 150, Color::new(228, 200, 1, 200)),
        ];
        for (ty, count, dust_type, alpha, tint) in singles {
            let mut n = dead(77, 1.5);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(907);
            hit_effect_c(&mut n, ty, 1.0, 0.0, &mut gore, &mut dust, &c, &mut rng, &w);
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), count, "type {ty} count");
            assert!(
                live.iter().all(|d| d.dust_type == dust_type && d.alpha == alpha),
                "type {ty} dust type/alpha"
            );
            if tint != Color::default() {
                assert!(live.iter().all(|d| d.color == tint), "type {ty} tint");
            }
            if ty == 304 {
                assert!(
                    live.iter().all(|d| d.scale >= 1.04 - 1e-5 && d.scale <= 1.56 + 1e-5),
                    "304 keeps the 1.3 scale argument"
                );
                assert!(live.iter().any(|d| d.scale != 1.3), "304 scale rolled");
            }
            assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 0);
        }

        // The 6-dust Next(2)-gated critter bursts: (type, dust, hi, lo).
        let gated: [(i32, i32, f32, f32); 12] = [
            (653, 174, 1.5, 0.8),
            (355, 198, 1.5, 0.8),
            (358, 198, 1.5, 0.8),
            (654, 198, 1.5, 0.8),
            (356, 199, 1.5, 0.8),
            (484, 248, 1.2, 0.7),
            (485, 249, 1.2, 0.7),
            (486, 250, 1.2, 0.7),
            (487, 251, 1.2, 0.7),
            (357, 200, 1.2, 0.7),
            (606, 124, 1.2, 0.7),
            (377, 40, 1.2, 0.7),
        ];
        for (ty, dust_type, hi, lo) in gated {
            let mut n = dead(0, 1.5);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(907);
            hit_effect_c(&mut n, ty, 1.0, 0.0, &mut gore, &mut dust, &c, &mut rng, &w);
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 6, "type {ty} count");
            assert!(
                live.iter().all(|d| d.dust_type == dust_type && d.alpha == 0),
                "type {ty} dust type/alpha"
            );
            for d in &live {
                let want = if d.no_gravity { hi * 1.5 } else { lo * 1.5 };
                assert!(
                    (d.scale - want).abs() < 1e-6,
                    "type {ty} gated scale: {} vs {want}",
                    d.scale
                );
            }
        }

        // 583/584/585 fairies: 20 NewDustDirect type-278 puffs, alpha 200,
        // scale 0.65, velocity x1.5 + noGravity.
        for ty in 583..=585 {
            let mut n = dead(0, 1.0);
            let mut gore = GorePool::new();
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(907);
            hit_effect_c(&mut n, ty, 1.0, 0.0, &mut gore, &mut dust, &c, &mut rng, &w);
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 20, "fairy {ty} count");
            for d in &live {
                assert_eq!(d.dust_type, 278, "fairy {ty} type");
                assert_eq!(d.alpha, 200, "fairy {ty} alpha");
                assert_eq!(d.color.a, 255, "fairy {ty} tint alpha");
                assert!(d.no_gravity, "fairy {ty} noGravity");
                // `Dust.NewDust` sets `scale = (1 + Next(-20,21)*0.01) * Scale`
                // (`Dust.cs:197-198`), so the 0.65 argument jitters 0.52..0.78.
                let lo = 0.65 * 0.8 - 1e-5;
                let hi = 0.65 * 1.2 + 1e-5;
                assert!(
                    d.scale >= lo && d.scale <= hi,
                    "fairy {ty} scale {} outside 0.65 * [0.8, 1.2]",
                    d.scale
                );
            }
        }

        // 677: the ShimmerArrow orchestrator's 8 type-306 dusts + the 6
        // gated type-310 dusts.
        let mut n = dead(0, 1.5);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(907);
        hit_effect_c(&mut n, 677, 1.0, 0.0, &mut gore, &mut dust, &c, &mut rng, &w);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.iter().filter(|d| d.dust_type == 306).count(), 8);
        let burst: Vec<_> = live.iter().filter(|d| d.dust_type == 310).collect();
        assert_eq!(burst.len(), 6);
        for d in burst {
            let want = if d.no_gravity { 1.5 * 1.5 } else { 0.8 * 1.5 };
            assert!((d.scale - want).abs() < 1e-6, "677 gated scale");
        }

        // 141 draw-order twin: 50 x the 6-draw NewDust census, nothing else.
        let mut n = dead(77, 1.5);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(907);
        hit_effect_c(&mut n, 141, 1.0, 0.0, &mut gore, &mut dust, &c, &mut rng, &w);
        let mut twin = UnifiedRandom::new(907);
        for _ in 0..50 {
            let _px = twin.next_max(36);
            let _py = twin.next_max(26);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek(), "141 death mirrors C# 86498-86513");
    }
}
