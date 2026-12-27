//! The aiStyle-46 family — `NPC.AI()`'s `else if (this.aiStyle == 46)`
//! arm (`NPC.cs:31389-31611`), S1-D-3 (aiStyle-46 round). The Golem's
//! ATTACHED head: the ONLY style-46 user is type 246 `NPCID.GolemHead`
//! (`SetDefaults` case 246, `NPC.cs:12219-12232`: `noGravity`, 70×70,
//! aiStyle 46 `:12224`, dmg 64, def 20, 25000 HP, `HitSound` NPCHit4,
//! `DeathSound = null`, knockBackResist 0, `alpha = 255` — the silent
//! death). The detached head (249) is aiStyle 48, the fists (247/248)
//! aiStyle 47 — separate arms, separate rounds.
//!
//! The machine: the balance factor `num675` (`GetMyBalance` over the
//! spawn-time player count, 1f solo, `NPC.cs:18530-18538`; ftw +3; the
//! temple/jungle/surface enrage ×2,
//! `:31391-31399`), the hard dock tether to the body's centre
//! `(-3, -57) * scale` (snap inside 100, else normalize to 100 with the
//! `velocity.X * 0.1` tilt, `:31406-31424`), the 26-tick alpha fade that
//! pins `ai[1] = 30` (`:31426-31434`), the phase-0 fireball cycle (the
//! 300 cadence with the balance-scaled window adds, the 8-speed 258 at
//! dmg 18, `:31435-31468`), the phase-1 machine (the every-tick
//! `TargetClosest`, the three-way `localAI[1]` head turn with the ±40
//! muzzle, the `num688 = (num675+3)/4` cadence with the 40%/20% DOUBLE
//! life tiers, the dmg-24 fireball, `:31469-31523`), the eye-beam volley
//! (the `num688` cadence with the 1/3, 1/4, 1/5 INTEGER life tiers, the
//! `!CanHit` +4, the `60 + Main.rand.Next(600)` gate, the in-band
//! two-shot ±18 / side single ±30 259s at dmg 28 with the 3-tick lead
//! and `timeLeft = 300`, `:31524-31601`) and the tail phase gate
//! (`life < lifeMax / 2`, INTEGER, `:31603-31610`).
//!
//! ## RNG order (by construction)
//!
//! The arm has EXACTLY ONE `Main.rand` call site: `Main.rand.Next(600)`
//! inside the beam gate `this.ai[2] > (float)(60 + Main.rand.Next(600))`
//! (`NPC.cs:31541`). The comparison is reached on EVERY phase-1
//! (`ai[0] == 1f`) tick and C# evaluates the right-hand side
//! unconditionally — one `Next(600)` draw per phase-1 tick, whether or
//! not the volley fires. Phase 0 draws NOTHING. `TargetClosest`
//! (`NPC.cs:78605-78737`) draws nothing; the fireball/beam
//! `Projectile.NewProjectile` calls draw inside the projectile's own
//! `SetDefaults`/AI, which the port's pool owns (the `wants_hostile_shot`
//! seam, the S1-D-3 convention) — not this arm's stream. Witness:
//! `s1_d_3_s46_the_arm_draws_one_next_600_per_phase1_tick`.
//!
//! ## Host-path folds (documented in ANALYSIS "The Golem head's aiStyle-46 machine")
//!
//! - `GetMyBalance()` (`:18530-18538`): wired to the live spawn-time
//!   carrier `npc.stats_scaled_for_players` (`:18200-18202`, A02-0056) —
//!   solo `<= 1` gives the 1f base, multiplayer uses the player-count
//!   balance ladder (`npc_ai_golem::my_balance`).
//! - `Main.getGoodWorld` rides the world's FOR_THE_WORTHY seed flag (the
//!   style30/43 wiring precedent); the +3 row is ported and witnessed.
//! - `Main.player[target].ZoneLihzhardTemple`/`ZoneJungle` ride the
//!   player's live zone scan (`player.zones.temple`/`.jungle` — the
//!   golem body arm's precedent); the flags struct keeps the gate
//!   complete for the pure witnesses. While `target == 255` (the
//!   reserved empty slot the attached head spawns with) the arm uses
//!   that slot's false zone flags and centre (10, 21) (the default
//!   `new Player()` 20x42 box at (0,0), `Player.cs:56763-56766`), per
//!   `NPC.cs:31396`;
//!   the GLOBAL `Main.getGoodWorld` term (`:31392-31395`) still rides
//!   the live world (the empty slot only owns the zones and centre).
//! - `this.noTileCollide = true` (`:31400`): the port models it as the
//!   raw `position += velocity` integration at the tail (the
//!   `integrate_no_tile_collide` shape); `Npc` has no runtime flag.
//! - `StrikeNPCNoInteraction(9999, 0f, 0)` (`:31403`) is ported through
//!   `StrikeNPC_Inner`'s damage line (`NPC.cs:82220-82232`): the head
//!   takes `9999 - defense * 0.5 = 9989` (defense 20, `:12226`) per tick
//!   and dies on the third tick (25000 -> 15011 -> 5022 -> -4967: the
//!   `life -= num` at `:82368` is unclamped); the
//!   `Damage >= 9999 && owner == 255` flag (`:82220`) only suppresses the
//!   damage tracker/text, not the hp loss. `justHit = true` and the low
//!   net-update flag ride along; the arm returns before any counter write
//!   but still runs the `UpdateNPC` tail the C# executes after `AI()`
//!   (the 0.005 vx dead-band + `position += velocity`, `:91712-91742`)
//!   and queues the `HitEffect` dust 148 (`:86059-86067`) + `NPCHit4`
//!   (`:82543-82546`); the caller's death pass owns removal / the 249
//!   detach at hp <= 0 in the same tick.
//! - `Main.netMode != 1` (`:31463`/`:31519`/`:31568`/`:31595`): the port
//!   is single-player-hostile — the shots always request.
//! - `GetSpawnSource_ForProjectile()`: unported spawn-source tracking,
//!   the standing fold of every `wants_hostile_shot` arm.
//! - The beams' `timeLeft = 300` (`:31571`/`:31598`) rides the sim's
//!   timed-spawn resolution (`world_sim/npcs.rs`'s DESTROYER_LASER list
//!   at the shot drain) — GOLEM_EYE_BEAM is ON that list (the style-48
//!   free head's `:31836` beams carry the same override, so the row
//!   serves both rounds; the golem-audit merge landed it).
//!
//! ## WIRED (W4-c5, the S1-D-3 golem family's merge step)
//!
//! The aiStyle axis claims `46 =>` (`npc.rs::update_rng_dust`) and
//! `update_golem_rng`'s `GolemHead` kind arm delegates here (the
//! `ai_047_golem_fist_family` reconcile precedent — the direct-call tests
//! ride the same machine); FindFrame case 246 reads the STORED
//! `local_ai[0]` mouth flag + `local_ai[1]` turn; GOLEM_EYE_BEAM rides
//! the sim shot drain's `timeLeft = 300` list (`world_sim/npcs.rs`).
//! The wiring passes the live flags: getGood = the FTW seed, the zones =
//! the player's zone scan. The fists/body/free-head arms are untouched.

use crate::npc::Npc;
use crate::npc_target::{session_candidate_for, target_closest};
use crate::player::Player;
use tr_core::{UnifiedRandom, World};

/// The world/player flags the arm's balance block reads
/// (`NPC.cs:31392-31399`). See the module header for the parked wiring.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style46Flags {
    /// `Main.getGoodWorld` (`:31392`).
    pub get_good_world: bool,
    /// `Main.player[this.target].ZoneLihzhardTemple` (`:31396`).
    pub player_zone_temple: bool,
    /// `Main.player[this.target].ZoneJungle` (`:31396`).
    pub player_zone_jungle: bool,
}

/// The balance factor `num675` (`NPC.cs:31391-31399`): `GetMyBalance()`
/// over the spawn-time carrier (`:18530-18538`, A02-0056), `+3f` under
/// `getGoodWorld` (`:31394`),
/// then `*2f` when the target is out of BOTH the temple and the jungle
/// OR above the surface line — the C# compares
/// `(double)player.Center.Y < Main.worldSurface * 16.0` (`:31396`), a
/// DOUBLE comparison against the f64 surface row.
pub fn balance_factor(
    my_balance: f32,
    flags: Style46Flags,
    player_center_y: f32,
    world_surface: f64,
) -> f32 {
    // `:31391` — `GetMyBalance()`.
    let mut num675 = my_balance;
    // `:31392-31395`.
    if flags.get_good_world {
        num675 += 3.0;
    }
    // `:31396-31399`.
    if (!flags.player_zone_temple && !flags.player_zone_jungle)
        || (player_center_y as f64) < world_surface * 16.0
    {
        num675 *= 2.0;
    }
    num675
}

/// `NPC.AI()`'s aiStyle-46 arm (`NPC.cs:31389-31611`) — the attached
/// Golem head's whole tick. `world.golem_present/golem_x/golem_y` carry
/// `NPC.golemBoss` + `Main.npc[golemBoss].Center` (the sim's anchor,
/// `NPC.cs:19558`). The C# arm reads `Main.npc[golemBoss].Center` live
/// after the lower-slot body's `position += velocity` (`NPC.cs:91737`);
/// audit 4 c25688 closes the old one-tick lag by re-stamping the anchor
/// from the live pool at each Golem family slot turn in
/// `world_sim/npcs.rs` before that slot's AI (lower slots are already
/// post-integration, so the tether sees the same-tick centre). (The
/// fists' `golem_vx/vy` term is aiStyle-47 only, `World.golem_vx`'s doc.)
pub fn golem_head_step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    flags: Style46Flags,
    rng: &mut UnifiedRandom,
) {
    let (pcx, pcy) = player.center();
    // `:31391-31399` — the balance factor reads `Main.player[this.target]`.
    // The attached head spawns with `target = 255`, the reserved EMPTY
    // player (`NPC.cs:262`/`:5253`/`:19575`), whose zone flags are
    // both false and whose centre is the (10, 21) default (20x42 new
    // Player at (0,0)): the enrage `*2`
    // therefore rides EVERY opening tick until the first `TargetClosest`
    // inside the phase-0 fire block (`:31451`). The `+3` good-world term
    // is GLOBAL (`Main.getGoodWorld`, `:31392-31395`), independent of the
    // target slot, so it must survive the empty-slot branch: only the two
    // zone flags and the centre Y belong to the empty target. Feeding the
    // branch the session player's zones instead shifts the whole opening
    // (first fireball tick 300 vs 198). After that first scan `this.target`
    // is the live player.
    let my_balance = crate::npc_ai_golem::my_balance(npc.stats_scaled_for_players);
    let num675 = if npc.target == 255 {
        balance_factor(
            my_balance,
            Style46Flags {
                get_good_world: flags.get_good_world,
                ..Default::default()
            },
            // `Main.player[255].Center.Y`: the reserved empty slot is a
            // plain `new Player()` — 20x42 at (0,0), centre (10, 21)
            // (`Player.cs:56763-56766`), NOT 0.0 (`NPC.cs:31396`).
            21.0,
            world.world_surface,
        )
    } else {
        balance_factor(my_balance, flags, pcy, world.world_surface)
    };
    // `:31400` — `noTileCollide = true`: the raw integration at the tail.
    // `:31401-31405` — the body-gone strike: `StrikeNPCNoInteraction(
    // 9999, 0f, 0)` routes through `StrikeNPC_Inner` (`NPC.cs:82220-82232`,
    // `:82352-82369`): `max(1, CalculateDamageNPCsTake(9999, defense))`
    // = 9999 - 20 * 0.5 = 9989 for the 246 row (defense 20, `:12226`),
    // and the `Damage >= 9999 && owner == 255` flag only suppresses the
    // damage text/tracker — there is NO instant-kill branch. The 25000-HP
    // head therefore survives two ticks and dies on the third
    // (25000 -> 15011 -> 5022 -> -4967: `life -= num` has NO floor,
    // `NPC.cs:82368`). The `return` at `:31404` exits only `AI()`;
    // `UpdateNPC` still runs the tail after it: the 0.005 vx dead-band and
    // `position += velocity` (`NPC.cs:91712-91742`, the head is
    // noTileCollide), so the dying head keeps drifting with its retained
    // velocity on each strike tick.
    if !world.golem_present {
        let mut dmg = tr_core::damage::strike_npc_damage(9999, npc.defense(), false);
        if npc.red_hat_skeletron_adjustments_enabled() {
            dmg = (((dmg as f32) * 0.7) as i32).max(1);
        }
        if npc.taken_damage_multiplier > 1.0 {
            dmg = ((dmg as f32) * npc.taken_damage_multiplier) as i32;
        }
        let dmg = dmg.max(1);
        if !npc.immortal {
            // `NPC.cs:82368` — unclamped `life -= num` (death is `hp <= 0`).
            npc.hp -= dmg;
        }
        npc.just_hit = true;
        // `NPC.cs:81488` -> `HitEffect`: live strikes burst dust 148
        // (`:86059-86067`, x100 * dmg / lifeMax); the lethal tick's 249
        // detach is owned by the sim death pass (`:86068-86073`).
        if npc.hp > 0 {
            npc.capture_hit_dust(dmg, 0);
        }
        // `NPC.cs:82543-82546` — `SoundEngine.PlaySound(HitSound, position)`:
        // type 246's HitSound is NPCHit4 (`NPC.cs:12228`).
        if let Some(cue) = npc.strike_hit_cue(rng) {
            let cue = match cue {
                crate::npc::NpcHitCue::Kind(name) => crate::npc::NpcSoundCue::KindHit(name),
                crate::npc::NpcHitCue::Voice(name) => crate::npc::NpcSoundCue::VoiceHit(name),
            };
            npc.wants_sound.push(crate::npc::NpcSoundRequest {
                cue,
                x: npc.x,
                y: npc.y,
            });
        }
        npc.net_update_low = true;
        // `NPC.cs:91712-91715` + `:91735-91737` — the post-AI `UpdateNPC`
        // tail: the 0.005 vx dead-band, then `position += velocity`.
        npc.integrate_no_tile_collide(world);
        return;
    }
    let (w, _h) = npc.size();
    let (cx, cy) = npc.center();
    let scale = npc.scale;
    // `:31406-31424` — the dock tether. num676 = 100f; the dock is the
    // body's centre offset (-3, -57) * scale (the X offset subtracted
    // AFTER the delta, `:31411` — same result, kept in the C#'s order).
    let num676 = 100.0f32;
    let mut num677 = world.golem_x - cx;
    let num678 = world.golem_y - cy - 57.0 * scale;
    num677 -= 3.0 * scale;
    let mut num679 = (num677 * num677 + num678 * num678).sqrt();
    if num679 < num676 {
        // `:31413-31418` — inside the 100 ring: the RAW delta velocity
        // (a hard snap, not an approach), rotation zeroed.
        npc.rotation = 0.0;
        npc.vx = num677;
        npc.vy = num678;
    } else {
        // `:31419-31424` — outside: normalize to the 100 speed, the
        // tilt rides the WRITTEN velocity.X * 0.1f.
        num679 = num676 / num679;
        npc.vx = num677 * num679;
        npc.vy = num678 * num679;
        npc.rotation = npc.vx * 0.1;
    }
    // `:31426-31434` — the spawn fade: alpha -= 10 floored at 0 (the
    // u8 saturating_sub is the C#'s `if (alpha < 0) alpha = 0`), and
    // ai[1] pinned at 30 every fade tick.
    if npc.alpha > 0 {
        npc.alpha = npc.alpha.saturating_sub(10);
        npc.ai[1] = 30.0;
    }
    // The session-player candidate for the arm's TargetClosest calls
    // (`NPC.cs:78605-78737` via npc_target) — the shared slot-0 seam
    // reads the LIVE `Player.aggro` (`:78641`), the per-kind
    // `npcTypeNoAggro[246]` (`:78642`), `itemAnimation > 0` via
    // `swing_active` (`:78703`), the 20×42 box and the tank-pet slot. The
    // ticker is 0 until the caller migration (the zombie precedent).
    let cand = session_candidate_for(player, crate::npc::NpcKind::GolemHead);
    if npc.ai[0] == 0.0 {
        // `:31435-31468` — phase 0: the plain ++ then the balance-scaled
        // window adds. num680 = 300; the window is the first/last 20
        // (`ai[1] < 20f || ai[1] > (float)(num680 - 20)`, both STRICT).
        npc.ai[1] += 1.0;
        let num680 = 300;
        if npc.ai[1] < 20.0 || npc.ai[1] > (num680 - 20) as f32 {
            // `:31441-31442` — 2f * (num675 - 1f) / 3f, mouth open.
            npc.ai[1] += 2.0 * (num675 - 1.0) / 3.0;
            npc.local_ai[0] = 1.0;
        } else {
            // `:31446-31447` — 1f * (num675 - 1f) / 2f, mouth closed.
            npc.ai[1] += 1.0 * (num675 - 1.0) / 2.0;
            npc.local_ai[0] = 0.0;
        }
        if npc.ai[1] >= num680 as f32 {
            // `:31449-31466` — the fireball: TargetClosest FIRST, the
            // counter reset, then the 8-speed aim from Center + (0, 10).
            target_closest(npc, world, &[cand], true, 46, 0);
            npc.ai[1] = 0.0;
            let sx = cx;
            let sy = cy + 10.0 * scale;
            let num681 = 8.0f32;
            let mut num682 = pcx - sx;
            let mut num683 = pcy - sy;
            let num684 = num681 / (num682 * num682 + num683 * num683).sqrt();
            num682 *= num684;
            num683 *= num684;
            // `:31461-31465` — 258 (GolemFireball), dmg 18, knockback 0.
            npc.wants_hostile_shot.push((
                crate::projectile::GOLEM_FIREBALL,
                sx,
                sy,
                num682,
                num683,
                18,
            ));
        }
    } else if npc.ai[0] == 1.0 {
        // `:31469-31523` — phase 1: TargetClosest EVERY tick, then the
        // three-way head turn about Center.X ± width (the FULL width,
        // not half — `:31473`/`:31478`) with the ±40 muzzle offset.
        target_closest(npc, world, &[cand], true, 46, 0);
        let mut sx84 = cx;
        let sy84 = cy + 10.0 * scale;
        if pcx < cx - w {
            npc.local_ai[1] = -1.0;
            sx84 -= 40.0 * scale;
        } else if pcx > cx + w {
            npc.local_ai[1] = 1.0;
            sx84 += 40.0 * scale;
        } else {
            npc.local_ai[1] = 0.0;
        }
        // The FindFrame/render mirror (`NPC.cs:73901-73907` reads
        // localAI[1]; the port's case-246 arm reads head_turn).
        npc.head_turn = npc.local_ai[1] as i32;
        // `:31487-31496` — num688 = (num675 + 3f) / 4f; the fireball
        // cadence doubles/triples under the 40%/20% life tiers — DOUBLE
        // comparisons (`(double)life < (double)lifeMax * 0.4`).
        let num688 = (num675 + 3.0) / 4.0;
        npc.ai[1] += num688;
        if (npc.hp as f64) < (npc.max_hp as f64) * 0.4 {
            npc.ai[1] += num688;
        }
        if (npc.hp as f64) < (npc.max_hp as f64) * 0.2 {
            npc.ai[1] += num688;
        }
        // `:31497-31505` — the mouth window on the post-add counter.
        let num689 = 300;
        if npc.ai[1] < 20.0 || npc.ai[1] > (num689 - 20) as f32 {
            npc.local_ai[0] = 1.0;
        } else {
            npc.local_ai[0] = 0.0;
        }
        if npc.ai[1] >= num689 as f32 {
            // `:31506-31522` — the second TargetClosest of the fire
            // tick, the reset, the 8-speed 258 at dmg 24 from the
            // turn-offset muzzle (vector84 computed at the phase head).
            target_closest(npc, world, &[cand], true, 46, 0);
            npc.ai[1] = 0.0;
            let num690 = 8.0f32;
            let mut num691 = pcx - sx84;
            let mut num692 = pcy - sy84;
            let num693 = num690 / (num691 * num691 + num692 * num692).sqrt();
            num691 *= num693;
            num692 *= num693;
            npc.wants_hostile_shot.push((
                crate::projectile::GOLEM_FIREBALL,
                sx84,
                sy84,
                num691,
                num692,
                24,
            ));
        }
        // `:31524-31540` — the beam cadence: num688 per tick, +num688
        // at each of the life < lifeMax/3, /4, /5 tiers — INTEGER
        // divisions (`this.life < this.lifeMax / 3`, int/int), NOT the
        // fireball's double tiers; +4f while the 1×1 centre walk
        // cannot hit the player (`Collision.CanHit`, `:31537`).
        npc.ai[2] += num688;
        if npc.hp < npc.max_hp / 3 {
            npc.ai[2] += num688;
        }
        if npc.hp < npc.max_hp / 4 {
            npc.ai[2] += num688;
        }
        if npc.hp < npc.max_hp / 5 {
            npc.ai[2] += num688;
        }
        if !crate::projectile::can_hit(world, cx, cy, 1.0, 1.0, pcx, pcy, 1.0, 1.0) {
            npc.ai[2] += 4.0;
        }
        // `:31541` — the gate: ai[2] > (float)(60 + Main.rand.Next(600)).
        // The draw happens EVERY phase-1 tick (the C# evaluates the
        // right-hand side unconditionally) — the arm's ONLY rand call.
        if npc.ai[2] > (60 + rng.next_max(600)) as f32 {
            npc.ai[2] = 0.0;
            // `:31544-31545` — 259 (GolemEyeBeam), dmg 28.
            if npc.local_ai[1] == 0.0 {
                // `:31546-31574` — in-band: TWO shots from ±18 * scale
                // at the 11 speed, the 3-tick lead, timeLeft = 300.
                for num699 in 0..2 {
                    let mut sx = cx;
                    let sy = cy - 22.0 * scale;
                    if num699 == 0 {
                        sx -= 18.0 * scale;
                    } else {
                        sx += 18.0 * scale;
                    }
                    let num700 = 11.0f32;
                    let mut num701 = pcx - sx;
                    let mut num702 = pcy - sy;
                    let num703 = num700 / (num701 * num701 + num702 * num702).sqrt();
                    num701 *= num703;
                    num702 *= num703;
                    npc.wants_hostile_shot.push((
                        crate::projectile::GOLEM_EYE_BEAM,
                        sx + num701 * 3.0,
                        sy + num702 * 3.0,
                        num701,
                        num702,
                        28,
                    ));
                }
            } else if npc.local_ai[1] != 0.0 {
                // `:31575-31599` — a side turn: ONE shot from ±30 *
                // scale at the 12 speed, the same lead + timeLeft.
                let mut sx = cx;
                let sy = cy - 22.0 * scale;
                if npc.local_ai[1] == -1.0 {
                    sx -= 30.0 * scale;
                } else if npc.local_ai[1] == 1.0 {
                    sx += 30.0 * scale;
                }
                let num705 = 12.0f32;
                let mut num706 = pcx - sx;
                let mut num707 = pcy - sy;
                let num708 = num705 / (num706 * num706 + num707 * num707).sqrt();
                num706 *= num708;
                num707 *= num708;
                npc.wants_hostile_shot.push((
                    crate::projectile::GOLEM_EYE_BEAM,
                    sx + num706 * 3.0,
                    sy + num707 * 3.0,
                    num706,
                    num707,
                    28,
                ));
            }
        }
    }
    // `:31603-31610` — the tail phase gate: life < lifeMax / 2, an
    // INTEGER division (25000/2 is exact, but the odd-max_hp scaling
    // rows floor — keep int/int).
    if npc.hp < npc.max_hp / 2 {
        npc.ai[0] = 1.0;
    } else {
        npc.ai[0] = 0.0;
    }
    // The arm (`:31389-31611`) never writes `direction`/`spriteDirection`;
    // the `TargetClosest` calls own `facing`, and `sprite_dir` keeps the
    // ctor's `-1` (`NPC.cs:6529`), so the head is never horizontally
    // mirrored (FindFrame case 246 writes only `frame.Y`, `:73879-73910`).
    // `:31400` — `noTileCollide = true`: `NPC.Update`'s `position +=
    // velocity` integration (`NPC.cs:91733-91742`, the
    // `integrate_no_tile_collide` shape). Despawn is `CheckActive()`
    // (`NPC.cs:91753`) — the arm itself (`:31389-31611`) kills only on
    // `golemBoss < 0` (`:31401-31405`), never on depth.
    // A02-0098 / `NPC.cs:91733-91742` — the noTileCollide tail through the
    // shared raw integration (dead-band + old latch + water-perishable strip).
    npc.integrate_no_tile_collide(world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// The body docked at (1600, 1600) in an open air world; the head
    /// starts ON the dock (centre (1597, 1543)) so the tether writes
    /// zero velocity and the counters are the only motion.
    fn docked() -> (World, Player, Npc) {
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 50.0;
        w.golem_present = true;
        w.golem_x = 1600.0;
        w.golem_y = 1600.0;
        let mut player = Player::spawn(&w);
        // In-band (|pcx - 1597| <= 70) and below the surface line
        // (800): with the stock false zone flags the enrage x2 rides.
        player.x = 1590.0;
        player.y = 1600.0;
        let mut head = Npc::new(NpcKind::GolemHead, 1597.0 - 35.0, 1543.0 - 35.0, -1, 0.0);
        head.hp = head.max_hp;
        head.alpha = 0;
        (w, player, head)
    }

    fn flags() -> Style46Flags {
        Style46Flags::default()
    }

    /// `NPC.cs:31406-31418` — inside the 100 ring the tether writes the
    /// RAW delta (a snap, not the old stand-in's accel toward it) and
    /// zeroes the rotation; the dock is the body centre + (-3, -57) *
    /// scale.
    #[test]
    fn s1_d_3_s46_the_dock_snap_writes_the_raw_delta() {
        let (w, player, mut head) = docked();
        // Displace the head 30 right / 20 down from the dock.
        head.x += 30.0;
        head.y += 20.0;
        head.rotation = 0.5;
        let mut rng = UnifiedRandom::new(1);
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.vx, -30.0, "the raw delta, not an approach");
        assert_eq!(head.vy, -20.0);
        assert_eq!(head.rotation, 0.0, "the snap zeroes the tilt");
        // The integration lands the head exactly on the dock.
        assert_eq!(head.x + 35.0, 1597.0);
        assert_eq!(head.y + 35.0, 1543.0);
        // The scale terms: at scale 2 the dock is (-6, -114).
        let (w2, player2, mut h2) = docked();
        h2.scale = 2.0;
        h2.x = 1600.0 - 6.0 - 35.0;
        h2.y = 1600.0 - 114.0 - 35.0;
        golem_head_step(&mut h2, &w2, &player2, flags(), &mut rng);
        assert_eq!(h2.vx, 0.0, "the scaled dock holds");
        assert_eq!(h2.vy, 0.0);
    }

    /// `NPC.cs:31419-31424` — outside the ring the velocity normalizes
    /// to exactly 100 and the rotation is velocity.X * 0.1f.
    #[test]
    fn s1_d_3_s46_the_far_tether_caps_at_100_and_tilts() {
        let (w, player, mut head) = docked();
        head.x += 300.0;
        head.y += 400.0; // delta (-300, -400), length 500
        let mut rng = UnifiedRandom::new(1);
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.vx, -60.0, "-300 * (100/500)");
        assert_eq!(head.vy, -80.0);
        assert_eq!(head.rotation, -6.0, "velocity.X * 0.1");
    }

    /// `NPC.cs:31426-31434` + SetDefaults `:12231` — the 255 alpha
    /// fades by 10 a tick (26 ticks to zero) and pins ai[1] = 30 each
    /// fade tick BEFORE the phase machine adds to it.
    #[test]
    fn s1_d_3_s46_the_alpha_fade_holds_the_cadence_at_30() {
        let (w, player, mut head) = docked();
        head.alpha = 255;
        let mut rng = UnifiedRandom::new(1);
        for t in 1..=26u16 {
            golem_head_step(&mut head, &w, &player, flags(), &mut rng);
            let want = 255u8.saturating_sub((t * 10).min(255) as u8);
            assert_eq!(head.alpha, want, "the fade at tick {t}");
            // Phase 0 with the enrage x2 (num675 = 2): 30 + 1 + the
            // mid-window 0.5 = 31.5 — the pin resets every fade tick.
            assert_eq!(head.ai[1], 31.5, "the fade pin + the phase add");
        }
        assert_eq!(head.alpha, 0);
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[1], 33.0, "the pin lifts after the fade");
    }

    /// `NPC.cs:31401-31405` + `:82352-82369` + `:91712-91742` - golemBoss < 0:
    /// the 9999 StrikeNPCNoInteraction deals 9999 - 20 * 0.5 = 9989 (defense
    /// 20, `:12226`), so the 25000-HP head survives two ticks and dies on the
    /// third (25000 -> 15011 -> 5022 -> -4967, `life -= num` is unclamped);
    /// the `return` exits only `AI()`, so UpdateNPC's 0.005 vx dead-band and
    /// `position += velocity` still run on every strike tick (no counter
    /// write), and the hit tail queues dust 148 + NPCHit4.
    #[test]
    fn s1_d_3_s46_the_body_gone_arm_kills_while_drifting() {
        let (mut w, player, mut head) = docked();
        w.golem_present = false;
        head.x += 50.0;
        head.vx = 3.0;
        head.ai[1] = 7.0;
        let mut rng = UnifiedRandom::new(1);
        let x0 = head.x;
        for (tick, (want_hp, want_x)) in [(15011, x0 + 3.0), (5022, x0 + 6.0), (-4967, x0 + 9.0)]
            .into_iter()
            .enumerate()
        {
            golem_head_step(&mut head, &w, &player, flags(), &mut rng);
            assert_eq!(head.hp, want_hp, "the 9989 strike, tick {}", tick + 1);
            assert_eq!(head.vx, 3.0, "no velocity write before the return");
            assert_eq!(head.ai[1], 7.0, "no counter write");
            assert_eq!(head.x, want_x, "the post-AI position += velocity");
            assert!(head.just_hit, "StrikeNPC_Inner sets justHit (:82258)");
            assert!(head.net_update_low, "NetUpdateLowPriority (:82221)");
        }
        assert_eq!(head.hp, -4967, "the third strike is unclamped (:82368)");
        assert_eq!(
            head.wants_hit_dust.len(),
            2,
            "only the two live ticks queue dust 148"
        );
        assert_eq!(
            head.wants_sound.len(),
            3,
            "NPCHit4 (:82543-82546) on every strike tick"
        );
    }

    /// `NPC.cs:31603-31610` — the tail gate is life < lifeMax / 2
    /// (INTEGER): at exactly half the head stays phase 0.
    #[test]
    fn s1_d_3_s46_the_phase_gate_is_integer_half_life() {
        let (w, player, mut head) = docked();
        head.hp = head.max_hp / 2;
        let mut rng = UnifiedRandom::new(1);
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[0], 0.0, "the strict < at the half");
        head.hp = head.max_hp / 2 - 1;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[0], 1.0);
        // And back up: the gate is a latch-free two-way write.
        head.hp = head.max_hp;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[0], 0.0);
    }

    /// `NPC.cs:31449-31465` — the phase-0 fireball: 258 at dmg 18, the
    /// 8-speed NORMALIZED aim (the old stand-in passed the raw delta),
    /// the spawn at Center + (0, 10 * scale), the counter reset.
    #[test]
    fn s1_d_3_s46_the_phase0_fireball_is_normalized_to_8() {
        let (w, player, mut head) = docked();
        let mut rng = UnifiedRandom::new(1);
        let mut fired = None;
        for _ in 0..400 {
            let (cx, cy) = head.center();
            golem_head_step(&mut head, &w, &player, flags(), &mut rng);
            if let Some(shot) = head.wants_hostile_shot.pop() {
                fired = Some((shot, cx, cy));
                break;
            }
        }
        let ((kind, sx, sy, vx, vy, dmg), cx, cy) = fired.expect("the fireball fires");
        assert_eq!(kind, crate::projectile::GOLEM_FIREBALL);
        assert_eq!(dmg, 18, "the phase-0 damage");
        assert_eq!(sx, cx, "the muzzle x");
        assert_eq!(sy, cy + 10.0, "the muzzle y (:31453)");
        let speed = (vx * vx + vy * vy).sqrt();
        assert!((speed - 8.0).abs() < 1e-3, "the 8 speed ({speed})");
        assert_eq!(head.ai[1], 0.0, "the reset");
        assert_eq!(head.target, 0, "TargetClosest ran (:31451)");
    }

    /// `NPC.cs:31469-31522` — phase 1: the three-way turn about
    /// Center.X ± the FULL width, the ±40 muzzle, the dmg-24 fireball.
    #[test]
    fn s1_d_3_s46_the_phase1_fireball_takes_the_side_offset() {
        let (w, mut player, mut head) = docked();
        head.hp = head.max_hp / 3; // phase 1 via the tail gate
        head.ai[0] = 1.0;
        // The player far RIGHT: pcx > cx + 70.
        player.x = 1900.0;
        let mut rng = UnifiedRandom::new(1);
        let mut fired = None;
        for _ in 0..400 {
            let (cx, cy) = head.center();
            golem_head_step(&mut head, &w, &player, flags(), &mut rng);
            assert_eq!(head.local_ai[1], 1.0, "the right turn every tick");
            assert_eq!(head.head_turn, 1, "the FindFrame mirror");
            while let Some(shot) = head.wants_hostile_shot.pop() {
                if shot.0 == crate::projectile::GOLEM_FIREBALL {
                    fired = Some((shot, cx, cy));
                }
            }
            if fired.is_some() {
                break;
            }
        }
        let ((_, sx, sy, vx, vy, dmg), cx, cy) = fired.expect("the phase-1 fireball");
        assert_eq!(dmg, 24);
        assert_eq!(sx, cx + 40.0, "the +40 side muzzle (:31481)");
        assert_eq!(sy, cy + 10.0);
        let speed = (vx * vx + vy * vy).sqrt();
        assert!((speed - 8.0).abs() < 1e-3, "the 8 speed");
        // The left mirror.
        let (w2, mut player2, mut h2) = docked();
        h2.hp = h2.max_hp / 3;
        h2.ai[0] = 1.0;
        player2.x = 1200.0;
        golem_head_step(&mut h2, &w2, &player2, flags(), &mut rng);
        assert_eq!(h2.local_ai[1], -1.0);
        assert_eq!(h2.head_turn, -1);
    }

    /// `NPC.cs:31439-31447` / `:31498-31505` — localAI[0] (the mouth
    /// flag FindFrame case 246 reads, `:73882`/`:73893`) is written by
    /// the AI on the first/last 20 of the 300 cadence, both phases.
    #[test]
    fn s1_d_3_s46_the_mouth_flag_rides_the_window() {
        let (w, player, mut head) = docked();
        let mut rng = UnifiedRandom::new(1);
        // Phase 0: ai[1] = 5 -> 6 < 20 -> the window add, mouth open.
        // (FindFrame case 246 reads this flag — the read-side swap is the
        // merge step; the flag itself is the AI's write, pinned here.)
        head.ai[1] = 5.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.local_ai[0], 1.0);
        // Mid-window: closed.
        head.ai[1] = 150.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.local_ai[0], 0.0);
        // The last-20 window: 295 -> 296 (+2/3) > 280 -> open, no fire.
        head.ai[1] = 295.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.local_ai[0], 1.0);
        assert!(head.ai[1] < 300.0, "296.67 stays under the fire gate");
        // Phase 1 writes the same flag (num688 = 1.25 with num675 = 2;
        // hp 8333 < 10000 takes the 0.4 DOUBLE tier — two adds a tick).
        head.ai[0] = 1.0;
        head.hp = head.max_hp / 3;
        head.ai[1] = 150.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[1], 152.5);
        assert_eq!(head.local_ai[0], 0.0);
        head.ai[1] = 295.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.local_ai[0], 1.0, "297.5 > 280");
    }

    /// `NPC.cs:31524-31536` — the beam tiers are INTEGER divisions:
    /// 25000/3 = 8333, so hp == 8333 takes NO tier add (the float
    /// 8333.33 comparison would); hp == 8332 takes exactly one.
    #[test]
    fn s1_d_3_s46_the_beam_life_tiers_are_integer_divisions() {
        let (w, player, mut head) = docked();
        head.ai[0] = 1.0;
        head.hp = head.max_hp / 3; // 8333
        head.ai[2] = 0.0;
        let mut rng = UnifiedRandom::new(1);
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        // num688 = (2+3)/4 = 1.25; no tier (8333 !< 8333, !< 6250,
        // !< 5000); the sight is clear. The gate cannot fire at 1.25.
        assert_eq!(head.ai[2], 1.25, "the integer /3 boundary");
        head.hp = head.max_hp / 3 - 1; // 8332 < 8333
        head.ai[2] = 0.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[2], 2.5, "one tier add");
        // The /4 and /5 boundaries: hp 6250 -> one tier, 6249 -> two.
        head.hp = head.max_hp / 4;
        head.ai[2] = 0.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[2], 2.5, "6250 !< 6250");
        head.hp = head.max_hp / 4 - 1;
        head.ai[2] = 0.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[2], 3.75);
        head.hp = head.max_hp / 5 - 1; // 4999: all three tiers
        head.ai[2] = 0.0;
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[2], 5.0);
    }

    /// `NPC.cs:31537-31540` — the blocked 1×1 centre walk adds 4f to
    /// the beam cadence.
    #[test]
    fn s1_d_3_s46_the_beam_gate_adds_four_when_blocked() {
        let (mut w, mut player, mut head) = docked();
        // The player to the right, a solid column between the centres.
        player.x = 1900.0;
        for y in 90..105 {
            let i = w.index(105, y);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        head.ai[0] = 1.0;
        head.hp = head.max_hp / 3;
        head.ai[2] = 0.0;
        let mut rng = UnifiedRandom::new(1);
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[2], 1.25 + 4.0, "num688 + the blocked +4");
    }

    /// `NPC.cs:31541-31599` — the volley: ai[2] preset past the max
    /// threshold (659) fires regardless of the draw; in-band TWO 259s
    /// at dmg 28 / speed 11 from ±18 with the 3-tick lead; a side turn
    /// ONE at speed 12 from ±30.
    #[test]
    fn s1_d_3_s46_the_beam_volley_two_shot_in_band() {
        let (w, player, mut head) = docked();
        head.ai[0] = 1.0;
        head.hp = head.max_hp / 3;
        head.ai[2] = 700.0; // > 60 + 599 for any draw
        let mut rng = UnifiedRandom::new(1);
        let (cx, cy) = head.center();
        golem_head_step(&mut head, &w, &player, flags(), &mut rng);
        assert_eq!(head.ai[2], 0.0, "the volley resets");
        let beams: Vec<_> = head
            .wants_hostile_shot
            .iter()
            .filter(|s| s.0 == crate::projectile::GOLEM_EYE_BEAM)
            .copied()
            .collect();
        assert_eq!(beams.len(), 2, "the in-band two-shot");
        for (i, &(_, sx, sy, vx, vy, dmg)) in beams.iter().enumerate() {
            assert_eq!(dmg, 28);
            let speed = (vx * vx + vy * vy).sqrt();
            assert!((speed - 11.0).abs() < 1e-3, "the 11 speed");
            let side = if i == 0 { -18.0 } else { 18.0 };
            // The spawn carries the 3-tick lead along the aim.
            let dx = player.center().0 - (cx + side);
            let dy = player.center().1 - (cy - 22.0);
            let k = 11.0 / (dx * dx + dy * dy).sqrt();
            assert!((sx - (cx + side + dx * k * 3.0)).abs() < 1e-3);
            assert!((sy - (cy - 22.0 + dy * k * 3.0)).abs() < 1e-3);
        }
        // The side turn: one 12-speed shot from +30.
        let (w2, mut player2, mut h2) = docked();
        player2.x = 1900.0;
        h2.ai[0] = 1.0;
        h2.hp = h2.max_hp / 3;
        h2.ai[2] = 700.0;
        let (cx2, cy2) = h2.center();
        golem_head_step(&mut h2, &w2, &player2, flags(), &mut rng);
        let beams2: Vec<_> = h2
            .wants_hostile_shot
            .iter()
            .filter(|s| s.0 == crate::projectile::GOLEM_EYE_BEAM)
            .copied()
            .collect();
        assert_eq!(beams2.len(), 1, "the side single");
        let (_, sx, _, vx, vy, _) = beams2[0];
        let speed = (vx * vx + vy * vy).sqrt();
        assert!((speed - 12.0).abs() < 1e-3, "the 12 speed");
        assert!(sx > cx2 + 30.0, "the +30 muzzle + the lead");
        let _ = cy2;
    }

    /// The RNG witness (the module header): exactly ONE Next(600) per
    /// phase-1 tick, ZERO in phase 0 — two seeded streams stay in
    /// lockstep with a manual next_max(600) reference.
    #[test]
    fn s1_d_3_s46_the_arm_draws_one_next_600_per_phase1_tick() {
        let (w, player, head) = docked();
        // Phase 0: 120 ticks, zero draws.
        let mut h0 = head.clone();
        let mut rng_a = UnifiedRandom::new(42);
        let mut rng_b = UnifiedRandom::new(42);
        for _ in 0..120 {
            golem_head_step(&mut h0, &w, &player, flags(), &mut rng_a);
        }
        for _ in 0..8 {
            assert_eq!(rng_a.next(), rng_b.next(), "phase 0 draws nothing");
        }
        // Phase 1: one draw per tick (the gate's right-hand side is
        // unconditional), volley or not.
        let mut h1 = head.clone();
        h1.ai[0] = 1.0;
        h1.hp = h1.max_hp / 3;
        let mut rng_c = UnifiedRandom::new(42);
        let mut rng_d = UnifiedRandom::new(42);
        for _ in 0..600 {
            golem_head_step(&mut h1, &w, &player, flags(), &mut rng_c);
            h1.wants_hostile_shot.clear();
            let _ = rng_d.next_max(600);
            // Keep the head in phase 1 (the tail gate would too).
            h1.ai[0] = 1.0;
        }
        for _ in 0..8 {
            assert_eq!(rng_c.next(), rng_d.next(), "one Next(600) per tick");
        }
    }

    /// `NPC.cs:31391-31399` — the balance table: solo 1, the enrage x2
    /// out of the zones OR above the surface, the ftw +3 BEFORE the x2.
    #[test]
    fn s1_d_3_s46_the_balance_enrage_table() {
        let surface = 50.0; // the line at y = 800
        // Out of both zones, below the surface: x2.
        assert_eq!(balance_factor(1.0, flags(), 900.0, surface), 2.0);
        // In the temple AND below the surface: no enrage.
        let temple = Style46Flags {
            player_zone_temple: true,
            ..Default::default()
        };
        assert_eq!(balance_factor(1.0, temple, 900.0, surface), 1.0);
        // In the jungle only: still no enrage (the && gate).
        let jungle = Style46Flags {
            player_zone_jungle: true,
            ..Default::default()
        };
        assert_eq!(balance_factor(1.0, jungle, 900.0, surface), 1.0);
        // In the temple but ABOVE the surface line: the || arm enrages.
        assert_eq!(balance_factor(1.0, temple, 799.0, surface), 2.0);
        // Exactly on the line: the strict < keeps the temple calm.
        assert_eq!(balance_factor(1.0, temple, 800.0, surface), 1.0);
        // ftw: (1 + 3) * 2 = 8 enraged, 4 calm.
        let ftw = Style46Flags {
            get_good_world: true,
            ..Default::default()
        };
        assert_eq!(balance_factor(1.0, ftw, 900.0, surface), 8.0);
        let ftw_temple = Style46Flags {
            get_good_world: true,
            player_zone_temple: true,
            ..Default::default()
        };
        assert_eq!(balance_factor(1.0, ftw_temple, 900.0, surface), 4.0);
    }

    /// A02-0056 (`NPC.cs:31391`): the attached head's `num675` starts
    /// from `GetMyBalance()` over the head's spawn-time player count, not
    /// the solo 1. Two players -> 1.35 calm, 2.7 enraged; FTW adds +3
    /// before the x2.
    #[test]
    fn a02_0056_s46_balance_factor_uses_my_balance() {
        let surface = 50.0;
        let two = crate::npc_ai_golem::my_balance(2);
        assert_eq!(two, 1.350000023841858f32);
        let temple = Style46Flags {
            player_zone_temple: true,
            ..Default::default()
        };
        assert_eq!(balance_factor(two, temple, 900.0, surface), two);
        assert_eq!(balance_factor(two, flags(), 900.0, surface), two * 2.0);
        let ftw_temple = Style46Flags {
            get_good_world: true,
            player_zone_temple: true,
            ..Default::default()
        };
        assert_eq!(balance_factor(two, ftw_temple, 900.0, surface), two + 3.0);
    }
}
