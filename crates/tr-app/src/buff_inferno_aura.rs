//! W4-f12 gap 2 — the Inferno (116) aura's NPC damage ring
//! (`Player.cs:10287-10339`, the `ApplyDamageToNPC` core `:20582-20606`):
//! while the buff rides, every hostile NPC within 200 px of the player's
//! centre gets Hellfire (323) for 120 ticks; on the 60-tick cadence
//! (`infernoCounter % 60 == 0`) the ring also strikes for 20 damage.
//!
//! The flag / light / cadence halves ride `buff_effects.rs` (wave B) and
//! `player_lights.rs`; this module is the roster scan the wiring deferred.
//!
//! The PvP twin (`:10318-10339`) is single-player dead code (`hostile`
//! defaults false, no second player) — the `!hostile` early-out is kept.
//!
//! RNG census: the scan draws only on the damage tick — the Stardust Cell
//! `OnHit` branch (`Player.cs:6936-6953`) rolls `Next(2)` / `Next(4)` on the
//! caller's `UpdatePlayers` stream after titanium/dodge/regen and BEFORE the
//! strike's combat-text placement (`CombatText.NewText`, `NPC.cs:82233-82249`,
//! two draws); the `HitEffect` probe roll (`NPC.cs:82480`) then the `HitSound`
//! pitch (`NPC.cs:82543-82546`) draw after. The per-strike `sink` runs the
//! probe / audio seam draws right after each landed strike, inside the NPC
//! iteration (`ApplyDamageToNPC` is called per NPC at `Player.cs:10310`), so
//! with 2+ struck NPCs every NPC's text / probe / sound draws complete before
//! the next NPC.
//!
//! Code-only worker: witnesses WRITTEN, NOT RUN (no cargo/tests/graphify).

use crate::npc::Npc;
use crate::player::Player;
use glam::Vec2;

/// One landed aura strike — the caller drains it onto the app seams (the
/// Destroyer probe launch + the hit sound need `&mut App`, which the scan's
/// `&mut [Npc]` borrow cannot hand over — the request-queue convention).
pub struct InfernoStrike {
    /// The NPC slot struck (the probe-launch / sound reads).
    pub idx: usize,
}

/// `Player.CanNPCBeHitByPlayerOrPlayerProjectile` (`Player.cs:20658-20674`)
/// with `projectile = null`: the critter refusal. `dontHurtCritters` (the
/// Guide to Critter Companions 4767/5323) blocks `CountsAsCritter` kinds
/// UNLESS the critter has turned hostile (`IsCritterThatIsHostileToPlayers`,
/// `NPC.cs:19861-19868`: `CritterThatCanTurnOnPlayers` && aiStyle 3).
///
/// The 99-id `CountsAsCritter` set is the shared `projectile::
/// COUNTS_AS_CRITTER` (`NPCID.cs:4829`) — the same set the FlamingJack's
/// target gates read, not a Goldfish-only stand-in. The port does not model
/// the critter turn-on transform (`npc_ai_critter.rs` header: the AI style is
/// kind-static), so the hostile-turn exemption is currently always false for
/// the critter kinds the port can build.
fn can_npc_be_hit(n: &Npc, dont_hurt_critters: bool) -> bool {
    if !dont_hurt_critters {
        return true;
    }
    if is_critter_that_is_hostile_to_players(n) {
        return true;
    }
    !counts_as_critter(n)
}

/// `NPCID.Sets.CountsAsCritter[npc.type]` (`NPCID.cs:4829`) — indexed by
/// the vanilla `NPC.type` (`cs_id`), NOT the port-local protocol id
/// (`to_u16`: WallOfFlesh 46 / BrainOfCthulhu 55 / GolemHead 74 collide
/// with critter ids, while Goldfish 22 / Bunny 270 miss theirs). The shared
/// id set is `projectile::COUNTS_AS_CRITTER`.
fn counts_as_critter(n: &Npc) -> bool {
    crate::projectile::COUNTS_AS_CRITTER.contains(&n.kind.cs_id())
}

/// `NPC.IsCritterThatIsHostileToPlayers` (`NPC.cs:19861-19868`):
/// `CritterThatCanTurnOnPlayers[type] && aiStyle == 3`. The set is the ten-id
/// `TURN_CRITTERS` (`NPCID.cs:4781`) indexed by the vanilla `type`
/// (`cs_id`); the port's `aiStyle` is kind-static, so a built critter is
/// never `3`.
fn is_critter_that_is_hostile_to_players(n: &Npc) -> bool {
    crate::npc_ai3_speeds::TURN_CRITTERS.contains(&n.kind.cs_id()) && n.kind.ai_style() == 3
}

/// The Inferno aura ring (`Player.cs:10287-10313`): one pass over the NPC
/// roster, in slot order. Returns the landed-strike requests the caller
/// drains (probe launch + hit sound). `damage_tick` is the
/// `infernoCounter % 60 == 0` gate the wave-B arm already computed.
///
/// The `whoAmI != Main.myPlayer` early `continue` (`:10295-10298`) folds to
/// false in the single-player port — the scan always runs for the local
/// player. The `!this.hostile` PvP gate (`:10314-10317`) returns before the
/// player ring; the port has one player, so the twin is unreachable.
pub fn inferno_aura_scan(
    p: &mut Player,
    projectiles: &mut crate::projectile::ProjectilePool,
    npcs: &mut [Npc],
    damage_tick: bool,
    metrics: &tr_core::scene::SceneMetrics,
    rng: &mut tr_core::UnifiedRandom,
    texts: &mut Vec<crate::combat_text::CombatText>,
    font: Option<&crate::assets::UiFont>,
) -> Vec<InfernoStrike> {
    inferno_aura_scan_with_sink(
        p,
        projectiles,
        npcs,
        damage_tick,
        metrics,
        rng,
        texts,
        font,
        0,
        &mut |_npcs: &mut [Npc], _idx: usize, _rng: &mut tr_core::UnifiedRandom| {},
    )
}

/// The [`inferno_aura_scan`] body with a per-strike `sink`: invoked with the
/// struck NPC slot and the caller's stream immediately after that NPC's
/// strike, inside the roster scan. `ApplyDamageToNPC` runs per NPC inside the
/// `k` loop (`Player.cs:10308-10311`), so `StrikeNPC_Inner`'s `HitEffect`
/// probe roll (`NPC.cs:82480`) and `HitSound` pitch (`NPC.cs:82543-82546`)
/// must draw before the next NPC's `OnHit` / combat text.
pub fn inferno_aura_scan_with_sink(
    p: &mut Player,
    projectiles: &mut crate::projectile::ProjectilePool,
    npcs: &mut [Npc],
    damage_tick: bool,
    metrics: &tr_core::scene::SceneMetrics,
    rng: &mut tr_core::UnifiedRandom,
    texts: &mut Vec<crate::combat_text::CombatText>,
    font: Option<&crate::assets::UiFont>,
    net_mode: u8,
    sink: &mut dyn FnMut(&mut [Npc], usize, &mut tr_core::UnifiedRandom),
) -> Vec<InfernoStrike> {
    let mut strikes = Vec::new();
    if !p.inferno {
        return strikes;
    }
    let (pcx, pcy) = p.center();
    let radius = crate::buff_effects::INFERNO_RADIUS;
    let debuff = crate::buff_effects::INFERNO_DEBUFF_ID;
    let debuff_time = crate::buff_effects::INFERNO_DEBUFF_TIME;
    let base_damage = crate::buff_effects::INFERNO_DAMAGE;
    for idx in 0..npcs.len() {
        // `nPC.active && !nPC.friendly && nPC.damage > 0 && !nPC.dontTakeDamage
        // && !nPC.buffImmune[num3] && CanNPCBeHit... && Distance <= num4`
        // (`:10302`). The port's `active` is `hp > 0`; `damage` is the
        // contact-damage seam (`damage_override` wins, `npc.rs:5532`).
        let n = &npcs[idx];
        let damage = n.damage_override.unwrap_or_else(|| n.kind.contact_damage());
        if n.hp <= 0
            || n.friendly
            || damage <= 0
            || n.dont_take_damage
            || n.buffs.buff_immune[debuff as usize]
            || !can_npc_be_hit(n, p.dont_hurt_critters)
        {
            continue;
        }
        let (nw, nh) = n.size();
        let (ncx, ncy) = (n.x + nw * 0.5, n.y + nh * 0.5);
        // The banner net id is captured HERE (the `n` borrow ends before the
        // mutable buff write below — NLL) via `NPC.BannerID()`
        // (`NPC.cs:7679-7686`: the NPC's own `netID`/`type`, NOT the bestiary
        // fold) — the same `BannerID()` the C# `GetBannerBuffEffect` reads
        // (`Player.cs:20623-20626`). Slimes use their variant's negative net
        // id; `Hide = true` kinds like CultistArcherWhite (380) keep their
        // own id, so `NPCtoBanner` maps it to banner 180
        // (`BannerSystem.cs:871-872`), not the folded Blue archer's 92.
        let net_id = crate::banners::npc_banner_net_id(n);
        let dx = pcx - ncx;
        let dy = pcy - ncy;
        if (dx * dx + dy * dy).sqrt() > radius {
            continue;
        }
        // `if (nPC.FindBuffIndex(num3) == -1) nPC.AddBuff(num3, 120)`
        // (`:10304-10307`).
        if npcs[idx].buffs.find_buff_index(debuff).is_none() {
            npcs[idx].buffs.add_buff(debuff, debuff_time);
        }
        if !damage_tick {
            continue;
        }
        // `this.ApplyDamageToNPC(nPC, damage, 0f, 0, crit: false, null, 2348)`
        // (`:10310`) — the `:20582-20606` core, RNG-exact:
        //   1. the banner buff scales the damage (`:20584-20587`),
        //   2. `OnHit` (`:20588`) — the ported families run below, before the
        //      armour-pen add, in `Player.OnHit`'s exact order
        //      (`Player.cs:6918-6976`): the Titanium Storm arm, the dodge +
        //      regen grants, the Stardust Cell shot and the petal/crystal-leaf
        //      pair. The pool + `&mut Player` are the scan's own
        //      arguments (a08-bia01-1),
        //   3. `checkArmorPenetration(GetArmorPenetration(melee: false), 0f)`
        //      (`:20589`) — the ichor/broken-armor/Betsy bonuses join the
        //      player's flat pen,
        //   4. `StrikeNPC` (`:20592`) — the combat text BEFORE the life
        //      write (`NPC.cs:82233-82249`), then the defence line + pool.
        let me = 0u8; // `Main.myPlayer` folds to 0 in the single-player port
        let expert = p.buffs.expert_mode;
        let mut dmg = base_damage;
        // `GetBannerBuffEffect(npc, out effect)` (`Player.cs:20623-20637`) +
        // `effect.DamageDealt.Sample(Main.Difficulty)` (`:20584-20587`): the
        // per-banner `NPCBannerBuff` snapshot gates the buff, then the
        // strength pair samples the difficulty curve —
        // Classic `1.5/0.75` (DD2 `1.1/0.9167`), Expert/Master `2.0/0.5`
        // (DD2 `1.2/0.8333`) via `tr_core::bestiary::banner_effect`.
        let banner = tr_core::bestiary::npc_to_banner(net_id);
        if banner > 0
            && metrics
                .npc_banner_buff
                .get(banner as usize)
                .copied()
                .unwrap_or(false)
        {
            let (dealt, _) = tr_core::bestiary::banner_effect(banner, expert);
            dmg = (dmg as f32 * dealt) as i32;
        }
        // `Player.cs:20588` — `OnHit(npc.Center.X, npc.Center.Y, npc)` between
        // the banner scale and `checkArmorPenetration`, called
        // UNCONDITIONALLY by `ApplyDamageToNPC` (`:20588`; the `life > 5`
        // guard belongs to the melee `PlayerAttack` copy at `:44843`, not
        // here). The scan already skipped dead NPCs. Its draws (the Stardust
        // Cell's `Next(2)` / `Next(4)` and the petal's `Next(screenHeight)` +
        // two jitters + the scale) ride the caller's stream, so they precede
        // the strike exactly like the melee lane's.
        if npcs[idx].hp > 0 {
            // A08-0088 — `Player.OnHit`'s first act (`Player.cs:6914-6917`):
            // `TryTracking(victim.whoAmI)`.
            crate::ui::bars::request_tracking(npcs[idx].uid);
            let victim_chaseable = crate::projectile::chaseable(&npcs[idx]);
            let victim_vel = Vec2::new(npcs[idx].vx, npcs[idx].vy);
            let victim_blocked =
                npcs[idx].spawned_from_statue || npcs[idx].kind.net_id() == 488;
            // `:6918-6927` — Titanium Storm FIRST (before the dodge/regen
            // grants): the `flag` is the statue / Target Dummy 488 or a
            // live cooldown (`titaniumStormCooldown > 0`).
            let cooldown_blocked = p.titanium_storm_cooldown > 0;
            if p.titanium_storm_on_hit(victim_blocked || cooldown_blocked) {
                let (cx, cy) = p.center();
                // `NewProjectile(..., Center, Vector2.Zero, 908, ...)`
                // (`Player.cs:6925`) centres the box (`Projectile.cs:10943-
                // 10944`: `position = X - width/2, Y - height/2`) — 908 is
                // 14x14, so spawn the top-left at Center - (7, 7).
                let (hw, hh) = crate::projectile::proj_data(
                    crate::projectile::TITANIUM_STORM_SHARD,
                )
                .map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
                projectiles.spawn_with_data_ai_owned(
                    908, 0, cx - hw, cy - hh, 0.0, 0.0, 50, 15.0, 0.0, 0.0,
                );
            }
            // `:6928-6935` — Hallowed dodge (59) then Palladium regen (58).
            p.on_hit_dodge_grant();
            // `:6936-6953` — Stardust Cell: every active owned 613 off
            // cooldown rolls `Next(2)`; on 0 it fires a 614 at the victim
            // (`damage / 3`, direction 20 px/tick) and re-arms
            // `localAI[1] = 30 + Next(4) * 10`.
            if p.stardust_minion {
                let who_am_i = idx as f32;
                for i in 0..projectiles.slots().len() {
                    let fire = {
                        let pr = &projectiles.slots()[i];
                        pr.active
                            && pr.owner == me
                            && pr.kind == crate::projectile::STARDUST_CELL
                            && !(pr.local_ai[1] > 0.0)
                            && rng.next_range(0, 2) == 0
                    };
                    if !fire {
                        continue;
                    }
                    let (px, py, owner, shot_damage) = {
                        let pr = &projectiles.slots()[i];
                        (
                            pr.pos.x + pr.w * 0.5,
                            pr.pos.y + pr.h * 0.5,
                            pr.owner,
                            pr.damage / 3,
                        )
                    };
                    let mut vector = Vec2::new(ncx - px, ncy - py);
                    if vector.length() > 0.0 {
                        vector = vector.normalize();
                    }
                    vector *= 20.0;
                    let (hw, hh) = crate::projectile::proj_data(
                        crate::projectile::STARDUST_CELL_MINION_SHOT,
                    )
                    .map_or((8.0, 8.0), |d| (d.w * 0.5, d.h * 0.5));
                    projectiles.spawn_with_data_ai_owned(
                        crate::projectile::STARDUST_CELL_MINION_SHOT,
                        owner,
                        px - hw,
                        py - hh,
                        vector.x,
                        vector.y,
                        shot_damage,
                        0.0,
                        0.0,
                        who_am_i,
                    );
                    projectiles.set_local_ai1(
                        i,
                        30.0 + rng.next_range(0, 4) as f32 * 10.0,
                    );
                }
            }
            projectiles.petal_on_hit(p, ncx, ncy, rng);
            projectiles.crystal_leaf_on_hit(p, ncx, ncy, victim_chaseable, victim_vel);
        }
        let n_defense = npcs[idx].defense();
        // `NPC.checkArmorPenetration` reads the latched `ichor`/`brokenArmor`/
        // `betsysCurse` fields (`UpdateNPC_BuffSetFlags`), not the live buff
        // table (audit4 c24409).
        let buff_flags = npcs[idx].last_buff_flags;
        let ichor = buff_flags.ichor;
        let broken_armor = buff_flags.broken_armor;
        let betsys_curse = buff_flags.betsys_curse;
        dmg += tr_core::damage::check_armor_penetration(
            p.get_armor_penetration(false),
            0.0,
            n_defense,
            ichor,
            broken_armor,
            betsys_curse,
        );
        // `StrikeNPC_Inner`'s defence/crit line (`NPC.cs:82222`) - no
        // DamageVar here (the aura passes a flat 20, `:10219`).
        let mut amount = tr_core::damage::strike_npc_damage(dmg, n_defense, false);
        // `NPC.cs:82223-82226` — the red-hat Skeletron adjustments:
        // `if (RedHatSkeletronAdjustmentsEnabled()) num = Math.Max(1,
        // (int)((float)num * 0.7f));` — ahead of the `takenDamageMultiplier`
        // line (`:82227-82230`), so the 0.7 truncates before the multiplier.
        let raw_amount = amount;
        if npcs[idx].red_hat_skeletron_adjustments_enabled() {
            amount = ((amount as f32 * 0.7f32) as i32).max(1);
        }
        // `strike_pooled` applies the same red-hat + `taken_damage_multiplier`
        // folds once (NPC.cs:82223-82232), so the strike takes the RAW amount
        // (passing the pre-adjusted `amount` would double-apply the 0.7x).
        // `StrikeNPC_Inner`'s `takenDamageMultiplier` (`NPC.cs:82227-82230`)
        // scales `num` BEFORE the combat text, and `:82232` floors it at 1;
        // the strike pool applies the same factor to the life write, so the
        // displayed number matches the life removed (the Crawltipede tail).
        let multiplier = npcs[idx].taken_damage_multiplier;
        let shown = (if multiplier > 1.0 {
            ((amount as f32) * multiplier) as i32
        } else {
            amount
        })
        .max(1);
        // The combat text (`NPC.cs:82233-82249`): `lifeMax > 1` spawns the
        // hostile-coloured number at the hitbox, BEFORE the strike. The
        // placement draws ride the caller's `UpdatePlayers` stream (the C#
        // `CombatText.NewText` runs inside `StrikeNPC`, under the player
        // update's `Main.rand` swap). The font measure matches the melee
        // strike's (`world_sim/editing.rs`): the combat font when loaded,
        // the 8px/char stand-in otherwise.
        // `CombatText.NewText(new Rectangle((int)position.X, (int)position.Y,
        // width, height), ...)` (`NPC.cs:82238`/`:82247`) truncates the
        // top-left to ints before the placement draws.
        let (nx, ny) = (npcs[idx].x as i32 as f32, npcs[idx].y as i32 as f32);
        if npcs[idx].max_hp > 1 {
            let text = shown.to_string();
            let size = match font {
                Some(f) => crate::ui::text::font_text_size(f, &text),
                None => [text.chars().count() as f32 * 8.0, 10.0],
            };
            let location = crate::combat_text::Rect { x: nx, y: ny, width: nw, height: nh };
            let color = crate::combat_text::damage_text_color(false, false, false);
            crate::combat_text::spawn(
                texts, location, color, text, false, false, size, 1.0, net_mode, rng,
            );
        }
        // The strike itself: the `realLife` pool arm + the interaction flag
        // + the knockback (`Npc::strike_projectile_with_hit_direction` —
        // the aura is not a melee swing, so no `hurt_cd` gate; knockback 0,
        // crit false, owner the local player). `Player.cs:10310` passes
        // `direction = 0`, so the hit dust is symmetric rather than the
        // player-centre comparison's ±1.
        //
        // The shared pool arms the port-only 0.18 s melee lockout
        // (`npc.rs`, `strike_pooled`'s `hurt_cd = 0.18`); the C# aura never
        // writes the per-player hit immunity — `ApplyDamageToNPC`
        // (`Player.cs:20582-20606`) and `StrikeNPC` (`:82172-82556`) leave
        // `npc.immune[whoAmI]` alone (only `PlayerAttack`/`TryHittingNPC`/
        // `CollideWithNPCs` write it) — so the pre-strike value is restored
        // after the hit (`just_hit` and the dust stay, `hurt_cd` does not).
        let prev_hurt_cd = npcs[idx].hurt_cd;
        let landed = Npc::strike_projectile_with_hit_direction(
            npcs,
            idx,
            raw_amount,
            0.0,
            false,
            Some(me),
            expert,
            0,
            &mut *rng,
        );
        if landed {
            // The aura must not lock the target's melee window
            // (`Player.cs:20592` has no `immune` write).
            npcs[idx].hurt_cd = prev_hurt_cd;
            // `Player.cs:20597-20601`: `lastCreatureHit` is the struck NPC's
            // banner index (`BannerSystem.NPCtoBanner(npc.BannerID())`) when
            // `NPCtoBanner` answers >= 0 (`0` = no banner overwrites `-1` too).
            if banner >= 0 {
                p.last_creature_hit = banner;
            }
            strikes.push(InfernoStrike { idx });
            // C# runs `ApplyDamageToNPC` per NPC inside the `k` loop
            // (`Player.cs:10308-10311`) -> `StrikeNPC_Inner`'s `HitEffect`
            // probe roll + `HitSound` pitch (`NPC.cs:82480`, `:82543-82546`)
            // draw before the next NPC's `OnHit` / combat text.
            sink(npcs, idx, rng);
        }
    }
    // `if (!this.hostile) continue;` (`:10314-10317`) — the PvP player ring
    // (`:10318-10339`) needs a second hostile player; the single-player port
    // never reaches it (recorded, not ported).
    strikes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::{UnifiedRandom, World};

    fn player() -> Player {
        Player::spawn(&World::new("t".into(), 64, 800))
    }

    fn zombie_at(x: f32, y: f32) -> Npc {
        Npc::new(NpcKind::Zombie, x, y, 1, 0.0)
    }

    fn metrics() -> tr_core::scene::SceneMetrics {
        tr_core::scene::SceneMetrics::new()
    }

    /// `Player.cs:10302-10307`: a hostile NPC in the ring gets Hellfire 323
    /// for 120 ticks even on a non-damage tick; the strike waits for the
    /// 60-tick cadence.
    #[test]
    fn w4_f12_inferno_spreads_hellfire_without_the_damage_tick() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, false, &metrics(), &mut rng, &mut texts, None,
        );
        assert!(strikes.is_empty(), "no strike off the cadence");
        assert!(npcs[0].buffs.has_buff(323), "Hellfire spreads (`:10306`)");
        assert_eq!(npcs[0].buffs.buff_time_of(323), 120);
        assert_eq!(npcs[0].hp, npcs[0].max_hp, "no damage off the cadence");
    }

    /// `Player.cs:10308-10311` + `NPC.cs:82222`: on the cadence the ring
    /// strikes for 20 − defence/2 (the zombie's 6 → 17), the combat text
    /// spawns, and the life drops.
    #[test]
    fn w4_f12_inferno_strikes_on_the_cadence() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1, "one landed strike");
        assert_eq!(npcs[0].hp, hp0 - 17, "20 − 6/2 = 17 (`NPC.cs:82222`)");
        assert_eq!(texts.len(), 1, "the combat text spawned (`:82247`)");
        assert_eq!(texts[0].text, "17");
    }

    /// `Player.cs:10302`: the radius gate — an NPC beyond 200 px is skipped
    /// (no debuff, no strike).
    #[test]
    fn w4_f12_inferno_respects_the_radius() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx + 400.0, cy)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert!(strikes.is_empty());
        assert!(!npcs[0].buffs.has_buff(323), "out of the ring");
    }

    /// `Player.cs:10302`: friendly / zero-damage / dontTakeDamage / immune
    /// NPCs are all refused.
    #[test]
    fn w4_f12_inferno_refuses_the_gated_npcs() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut friendly = zombie_at(cx, cy);
        friendly.friendly = true;
        let mut immune = zombie_at(cx, cy);
        immune.buffs.buff_immune[323] = true;
        let mut shielded = zombie_at(cx, cy);
        shielded.dont_take_damage = true;
        let mut goldfish = Npc::new(NpcKind::Goldfish, cx, cy, 1, 0.0); // damage 0
        let mut npcs = vec![friendly, immune, shielded, goldfish];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert!(strikes.is_empty(), "every gate refuses");
        assert!(npcs.iter().all(|n| !n.buffs.has_buff(323)));
    }

    /// `Player.cs:20658-20674`: the critter book's refusal — a
    /// Goldfish (damage forced > 0 so it reaches the critter gate) is
    /// skipped while `dontHurtCritters` holds.
    #[test]
    fn w4_f12_inferno_critter_book_refuses_the_goldfish() {
        let mut p = player();
        p.inferno = true;
        p.dont_hurt_critters = true;
        let (cx, cy) = p.center();
        let mut goldfish = Npc::new(NpcKind::Goldfish, cx, cy, 1, 0.0);
        goldfish.damage_override = Some(10);
        let mut npcs = vec![goldfish];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert!(strikes.is_empty(), "the book refuses the critter");
        // Without the book the same goldfish reaches the critter gate. In
        // the C# a catchable Goldfish 55 is friendly (`Main.cs:9331` ->
        // `NPC.cs:17851-17855`), which the aura's `!nPC.friendly` gate also
        // refuses; clear that flag to model the hostile (uncatchable) fish
        // this gate row is about.
        npcs[0].friendly = false;
        p.dont_hurt_critters = false;
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1, "no book -> the critter is hittable");
    }

    /// F026 c0512 / a05-088 — `Player.CanNPCBeHitByPlayerOrPlayerProjectile`
    /// (`Player.cs:20658-20674`) indexes `NPCID.Sets.CountsAsCritter` by the
    /// vanilla `npc.type` (`NPCID.cs:4829`), not the port-local protocol id
    /// (`to_u16`): hostile NPCs whose protocol id collides with a critter id
    /// (ZombieDoctor to_u16 230; WallOfFlesh 46; BrainOfCthulhu 55; GolemHead
    /// 74) stay hittable under the critter book, while real critters whose
    /// protocol id misses the set (Bunny to_u16 270 / cs_id 46, Goldfish 22 /
    /// 55) are refused.
    #[test]
    fn w4_f12_inferno_critter_gate_uses_the_vanilla_type_not_to_u16() {
        let mut p = player();
        p.inferno = true;
        p.dont_hurt_critters = true;
        let (cx, cy) = p.center();
        // ZombieDoctor: to_u16 230 is in the critter set, cs_id 319 is not a
        // critter — the hostile zombie must still take the Hellfire strike.
        let doctor = Npc::new(NpcKind::ZombieDoctor, cx, cy, 1, 0.0);
        assert_eq!(doctor.kind.to_u16(), 230);
        assert_eq!(doctor.kind.cs_id(), 319);
        assert!(!doctor.friendly, "the holiday zombie is hostile");
        let mut npcs = vec![doctor];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1, "the to_u16 230 collision must not hide the zombie");
        assert!(npcs[0].buffs.has_buff(323), "Hellfire lands on the zombie");
        // Real critters: clear the catchable `friendly` flag so only the
        // critter-book gate is under test.
        for kind in [NpcKind::Bunny, NpcKind::Goldfish] {
            let mut critter = Npc::new(kind, cx, cy, 1, 0.0);
            critter.friendly = false;
            critter.damage_override = Some(10);
            let mut npcs = vec![critter];
            let mut texts = Vec::new();
            let mut rng = UnifiedRandom::new(0);
            let strikes = inferno_aura_scan(
                &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
            );
            assert!(strikes.is_empty(), "{kind:?} is a critter (cs_id in the set)");
            assert!(!npcs[0].buffs.has_buff(323), "{kind:?} takes no Hellfire");
        }
    }

    /// `Player.cs:20589` + `NPC.cs:82127-82151`: the ichor debuff's +15
    /// penetration joins the aura's strike (the zombie's 6 defence caps the
    /// pen at 6/2 = 3, so 20 + 3 − 3 = 20).
    #[test]
    fn w4_f12_inferno_ichor_penetration_joins_the_strike() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        npcs[0].buffs.add_buff(69, 600); // Ichor
        // The C# checkArmorPenetration reads the latched `ichor` flag
        // (`UpdateNPC_BuffSetFlags`), not the live buff table (audit4 c24409).
        npcs[0].last_buff_flags.ichor = true;
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        inferno_aura_scan(&mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None);
        // pen = min(15, 6)/2 = 3; dmg = 20 + 3 = 23; strike = 23 − 3 = 20.
        assert_eq!(npcs[0].hp, hp0 - 20, "the ichor pen lifts the strike");
    }

    /// `Player.cs:20582-20606` + `:20592`: the aura's `ApplyDamageToNPC`
    /// never writes the per-player hit immunity (`npc.immune[whoAmI]` is
    /// only armed by `PlayerAttack`/`TryHittingNPC`/`CollideWithNPCs`), so
    /// the strike must not leave the port's shared 0.18 s melee lockout
    /// (`npc.rs`, `strike_pooled`) armed — and must not refresh a window
    /// another lane already set.
    #[test]
    fn w4_f12_inferno_strike_arms_no_hurt_cd() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1, "the strike landed");
        assert_eq!(npcs[0].hurt_cd, 0.0, "the aura arms no melee lockout");
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        npcs[0].hurt_cd = 0.05;
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1, "the strike still lands");
        assert_eq!(npcs[0].hurt_cd, 0.05, "the other lane's window survives");
    }

    /// `Player.cs:20588` — the aura's `ApplyDamageToNPC` runs `OnHit` on the
    /// same strike: the Palladium regen arm (buff 58) fires on the damage
    /// tick and never on the debuff-only pass (`a08-bia01-1`).
    #[test]
    fn w4_f12_inferno_strike_runs_the_on_hit_families() {
        let mut p = player();
        p.inferno = true;
        p.on_hit_regen = true; // the `OnHit` Palladium arm (`:6942-6945`)
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let mut pool = crate::projectile::ProjectilePool::new();
        let strikes = inferno_aura_scan(
            &mut p, &mut pool, &mut npcs, false, &metrics(), &mut rng, &mut texts, None,
        );
        assert!(strikes.is_empty());
        assert!(
            p.buffs.find_buff_index(58).is_none(),
            "no OnHit off the damage cadence"
        );
        let strikes = inferno_aura_scan(
            &mut p, &mut pool, &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1, "the strike landed");
        assert!(
            p.buffs.find_buff_index(58).is_some(),
            "the OnHit Palladium arm ran (`:20588`)"
        );
    }

    /// The scan draws nothing off the cadence; on the cadence the combat
    /// text's two placement draws ride the caller's stream (the C#
    /// `CombatText.NewText` order, `CombatText.cs:88-89`).
    #[test]
    fn w4_f12_inferno_rng_census() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let pristine = UnifiedRandom::new(0);
        inferno_aura_scan(&mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, false, &metrics(), &mut rng, &mut texts, None);
        assert_eq!(rng, pristine, "the debuff-only pass draws nothing");
        inferno_aura_scan(&mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None);
        assert_ne!(rng, pristine, "the strike's combat text draws");
    }

    /// F130 c0514 / a05-090 — `Player.ApplyDamageToNPC` (`Player.cs:20584-20587`)
    /// scales the banner bonus with `effect.DamageDealt.Sample(Main.Difficulty)`,
    /// not the Classic key: the normal banner deals 1.5x on Classic and 2.0x
    /// on Expert/Master (`ItemID.cs:23-31`, the `LinearCurve` keys Classic/Expert).
    #[test]
    fn w4_f12_inferno_banner_scales_with_difficulty() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut m = metrics();
        let banner = tr_core::bestiary::npc_to_banner(3); // Zombie net id 3
        assert_eq!(banner, 87, "the zombie banner index");
        m.npc_banner_buff[banner as usize] = true;
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &m, &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 27, "classic banner 1.5x: 20*1.5 - 6/2 = 27");
        p.buffs.expert_mode = true;
        npcs[0].hp = hp0;
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &m, &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 37, "expert banner 2.0x: 20*2 - 6/2 = 37");
    }

    /// F130 c0515 / a05-094 — `Player.OnHit` (`Player.cs:6918-6945`) runs the
    /// Titanium Storm arm (306) BEFORE the Hallowed dodge (59) and Palladium
    /// regen (58) grants; the buff-slot order witnesses the call order.
    #[test]
    fn w4_f12_inferno_on_hit_titanium_precedes_dodge_and_regen() {
        let mut p = player();
        p.inferno = true;
        p.on_hit_titanium_storm = true;
        p.on_hit_dodge = true;
        p.on_hit_regen = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(
            p.buffs.active_types(),
            vec![306, 59, 58],
            "C# OnHit order: Titanium Storm :6918, dodge :6928, regen :6932"
        );
    }

    /// F130 c0515 / a05-092 — `Player.OnHit`'s stardustMinion arm
    /// (`Player.cs:6936-6953`): every active owned 613 off cooldown rolls
    /// `Next(2)`; on 0 it fires a 614 at the victim (`damage / 3`, direction
    /// 20 px/tick, `ai1 = victim.whoAmI`) and re-arms
    /// `localAI[1] = 30 + Next(4) * 10`.
    #[test]
    fn w4_f12_inferno_on_hit_stardust_cell_fires_the_614() {
        let p0 = player();
        let (cx, cy) = p0.center();
        let mut fired_seed = None;
        for seed in 0..64i32 {
            let mut p = player();
            p.inferno = true;
            p.stardust_minion = true;
            let mut npcs = vec![zombie_at(cx + 30.0, cy + 30.0)];
            let mut pool = crate::projectile::ProjectilePool::new();
            let cell = pool
                .spawn_with_data_ai_owned(
                    crate::projectile::STARDUST_CELL,
                    0,
                    cx - 12.0,
                    cy - 12.0,
                    0.0,
                    0.0,
                    90,
                    0.0,
                    0.0,
                    0.0,
                )
                .expect("the 613 cell spawns");
            let mut texts = Vec::new();
            let mut rng = UnifiedRandom::new(seed);
            let strikes = inferno_aura_scan(
                &mut p, &mut pool, &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
            );
            assert_eq!(strikes.len(), 1);
            let Some(shot) = pool
                .slots()
                .iter()
                .find(|s| s.active && s.kind == crate::projectile::STARDUST_CELL_MINION_SHOT)
            else {
                continue;
            };
            fired_seed = Some(seed);
            let mut check = UnifiedRandom::new(seed);
            assert_eq!(check.next_range(0, 2), 0, "the branch only fires on Next(2) == 0");
            let n4 = check.next_range(0, 4);
            assert_eq!(
                pool.slots()[cell].local_ai[1],
                30.0 + n4 as f32 * 10.0,
                "localAI[1] = 30 + Next(4) * 10"
            );
            assert_eq!(shot.owner, 0);
            assert_eq!(shot.ai[0], 0.0);
            assert_eq!(shot.ai[1], 0.0, "victim.whoAmI = NPC slot 0");
            assert_eq!(shot.damage, 30, "projectile.damage / 3 = 90 / 3");
            assert!((shot.pos.x - (cx - 8.0)).abs() < 1e-3, "centred 16x16 box: {:?}", shot.pos);
            assert!((shot.pos.y - (cy - 8.0)).abs() < 1e-3, "centred 16x16 box: {:?}", shot.pos);
            let len = shot.vel.length();
            assert!((len - 20.0).abs() < 1e-3, "direction length 20: {len}");
            assert!(shot.vel.x > 0.0 && shot.vel.y > 0.0, "aims at the victim: {:?}", shot.vel);
            break;
        }
        let seed = fired_seed.expect("some seed draws Next(2) == 0");
        // The same seed with the summon flag cleared fires nothing.
        let mut p = player();
        p.inferno = true;
        let mut npcs = vec![zombie_at(cx + 30.0, cy + 30.0)];
        let mut pool = crate::projectile::ProjectilePool::new();
        pool.spawn_with_data_ai_owned(
            crate::projectile::STARDUST_CELL, 0, cx - 12.0, cy - 12.0, 0.0, 0.0, 90, 0.0, 0.0, 0.0,
        );
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(seed);
        inferno_aura_scan(&mut p, &mut pool, &mut npcs, true, &metrics(), &mut rng, &mut texts, None);
        assert!(
            !pool
                .slots()
                .iter()
                .any(|s| s.active && s.kind == crate::projectile::STARDUST_CELL_MINION_SHOT),
            "stardustMinion=false skips the branch"
        );
        // A cell on cooldown (localAI[1] > 0) short-circuits BEFORE Next(2):
        // the stream stays identical to a scan with no cell.
        let mut p_a = player();
        p_a.inferno = true;
        p_a.stardust_minion = true;
        let mut npcs_a = vec![zombie_at(cx + 30.0, cy + 30.0)];
        let mut pool_a = crate::projectile::ProjectilePool::new();
        let cell = pool_a
            .spawn_with_data_ai_owned(
                crate::projectile::STARDUST_CELL, 0, cx - 12.0, cy - 12.0, 0.0, 0.0, 90, 0.0, 0.0, 0.0,
            )
            .unwrap();
        pool_a.slots_mut()[cell].local_ai[1] = 5.0;
        let mut texts_a = Vec::new();
        let mut rng_a = UnifiedRandom::new(seed);
        inferno_aura_scan(&mut p_a, &mut pool_a, &mut npcs_a, true, &metrics(), &mut rng_a, &mut texts_a, None);
        assert!(
            !pool_a
                .slots()
                .iter()
                .any(|s| s.active && s.kind == crate::projectile::STARDUST_CELL_MINION_SHOT),
            "the cooldown suppresses the shot"
        );
        assert_eq!(pool_a.slots()[cell].local_ai[1], 5.0, "the cooldown is untouched");
        let mut p_b = player();
        p_b.inferno = true;
        p_b.stardust_minion = true;
        let mut npcs_b = vec![zombie_at(cx + 30.0, cy + 30.0)];
        let mut pool_b = crate::projectile::ProjectilePool::new();
        let mut texts_b = Vec::new();
        let mut rng_b = UnifiedRandom::new(seed);
        inferno_aura_scan(&mut p_b, &mut pool_b, &mut npcs_b, true, &metrics(), &mut rng_b, &mut texts_b, None);
        assert_eq!(rng_a, rng_b, "localAI[1] > 0 skips Next(2) without drawing");
    }

    /// c0513 / a05-091 — `Player.GetBannerBuffEffect` (`Player.cs:20623-20626`)
    /// calls `BannerSystem.NPCtoBanner(npc.BannerID())`; `NPC.BannerID()`
    /// (`NPC.cs:7679-7686`) returns the NPC's own net id/type, NOT the
    /// bestiary fold. CultistArcherWhite (380, `Hide = true`, folded onto the
    /// Blue archer 379 in the bestiary) must use banner 180
    /// (`BannerSystem.cs:871-872`), not 92 (`NPCtoBanner(379)`).
    #[test]
    fn w4_f12_inferno_white_cultist_archer_uses_its_own_banner() {
        let probe = Npc::new(NpcKind::CultistArcherWhite, 0.0, 0.0, 1, 0.0);
        let net_id = crate::banners::npc_banner_net_id(&probe);
        assert_eq!(net_id, 380, "NPC.BannerID() reads the vanilla type (:7681-7685)");
        let banner = tr_core::bestiary::npc_to_banner(net_id);
        assert_eq!(banner, 180, "380 -> banner 180 (`BannerSystem.cs:871-872`)");
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        // Banner 180 fires: (int)(20 * 1.5) - 14/2 = 30 - 7 = 23
        // (`Player.cs:20584-20586`, `NPC.cs:82222`).
        let mut m = metrics();
        m.npc_banner_buff[banner as usize] = true;
        let mut npcs = vec![Npc::new(NpcKind::CultistArcherWhite, cx - 10.0, cy - 10.0, 1, 0.0)];
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &m, &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 23, "white archer banner 180: 20*1.5 - 14/2 = 23");
        // The folded Blue banner 92 must NOT boost it (the pre-fix fold).
        let mut m92 = metrics();
        assert_eq!(tr_core::bestiary::npc_to_banner(379), 92);
        m92.npc_banner_buff[92] = true;
        let mut npcs = vec![Npc::new(NpcKind::CultistArcherWhite, cx - 10.0, cy - 10.0, 1, 0.0)];
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &m92, &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 13, "banner 92 is the Blue archer's, not 380's");
    }

    /// c0516 / a05-095 — `NPC.StrikeNPC_Inner` (`NPC.cs:82223-82226`): while
    /// `RedHatSkeletronAdjustmentsEnabled()` holds, the damage takes
    /// `Math.Max(1, (int)((float)num * 0.7f))`. SkeletronHead (def 10,
    /// 20 - 10/2 = 15) drops to `max(1, (int)(15 * 0.7f)) = 10`.
    #[test]
    fn w4_f12_inferno_red_hat_skeletron_takes_the_70_percent_adjustment() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let plain = Npc::new(NpcKind::SkeletronHead, cx - 10.0, cy - 10.0, 1, 0.0);
        assert!(!plain.red_hat_skeletron_adjustments_enabled());
        let mut npcs = vec![plain];
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 15, "20 - 10/2 = 15 (`NPC.cs:82222`)");
        // The red-hat latch (`ai[3] == 1`, `NPC.cs:67537`) takes 0.7.
        let mut hat = Npc::new(NpcKind::SkeletronHead, cx - 10.0, cy - 10.0, 1, 0.0);
        hat.ai[3] = 1.0;
        assert!(hat.red_hat_skeletron_adjustments_enabled());
        let mut npcs = vec![hat];
        let hp0 = npcs[0].hp;
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 10, "max(1, (int)(15 * 0.7f)) = 10 (`NPC.cs:82225`)");
    }

    /// c4496 / `NPC.cs:82227-82232`: `StrikeNPC_Inner` scales `num` by the
    /// LIVE `takenDamageMultiplier` field (mutated at runtime, e.g. the
    /// Selenian dive's 3.0) for both the life write and the shown number;
    /// the kind-static helper is 1.0 for a Zombie.
    #[test]
    fn w4_f12_inferno_shown_text_uses_live_taken_damage_multiplier() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut z = zombie_at(cx - 10.0, cy - 10.0);
        assert_eq!(z.kind.taken_damage_multiplier(), 1.0, "kind-static stays 1.0");
        z.taken_damage_multiplier = 3.0;
        let hp0 = z.hp;
        let mut npcs = vec![z];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs, true, &metrics(), &mut rng, &mut texts, None,
        );
        assert_eq!(strikes.len(), 1);
        assert_eq!(npcs[0].hp, hp0 - 51, "(20 - 6/2) * 3 = 51 life removed");
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].text, "51", "the combat text shows the live-multiplied number");
    }

    /// c4497 / `NPC.cs:82238`/`:82247`: the combat-text `Rectangle` is built
    /// from `(int)position.X` / `(int)position.Y`, so the placement starts at
    /// the truncated top-left (a fractional NPC position spawns the text at
    /// the same spot as its int-truncated twin).
    #[test]
    fn w4_f12_inferno_combat_text_rect_truncates_the_position() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let frac = zombie_at(cx - 10.3, cy - 10.7);
        let (tx, ty) = (frac.x as i32 as f32, frac.y as i32 as f32);
        let mut npcs_a = vec![frac];
        let mut texts_a = Vec::new();
        let mut rng_a = UnifiedRandom::new(0);
        inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs_a, true, &metrics(), &mut rng_a, &mut texts_a, None,
        );
        let mut npcs_b = vec![zombie_at(tx, ty)];
        let mut texts_b = Vec::new();
        let mut rng_b = UnifiedRandom::new(0);
        inferno_aura_scan(
            &mut p, &mut crate::projectile::ProjectilePool::new(), &mut npcs_b, true, &metrics(), &mut rng_b, &mut texts_b, None,
        );
        assert_eq!(texts_a.len(), 1);
        assert_eq!(texts_b.len(), 1);
        assert_eq!(texts_a[0].position, texts_b[0].position, "position truncated like (int)");
        assert_eq!(texts_a[0].text, texts_b[0].text);
    }

    /// c4499/c4501/c4502 / `Player.cs:10308-10311`: the per-strike sink runs
    /// inside the roster loop right after each landed strike, so with 2
    /// struck NPCs the probe/sound drain order is slot order 0,1 (the C#
    /// runs `ApplyDamageToNPC` per NPC before the next `k`).
    #[test]
    fn w4_f12_inferno_sink_runs_per_npc_in_slot_order() {
        let mut p = player();
        p.inferno = true;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0), zombie_at(cx + 10.0, cy - 10.0)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let mut order: Vec<usize> = Vec::new();
        let strikes = inferno_aura_scan_with_sink(
            &mut p,
            &mut crate::projectile::ProjectilePool::new(),
            &mut npcs,
            true,
            &metrics(),
            &mut rng,
            &mut texts,
            None,
            0,
            &mut |_npcs: &mut [Npc], idx: usize, _rng: &mut UnifiedRandom| order.push(idx),
        );
        assert_eq!(strikes.len(), 2, "both zombies struck");
        assert_eq!(order, vec![0, 1], "each landed strike drains per NPC, slot order");
        assert_eq!(texts.len(), 2, "one combat text per struck NPC");
    }

    /// A05 C0727 / `Player.cs:20597-20601`: `ApplyDamageToNPC` writes
    /// `lastCreatureHit = BannerSystem.NPCtoBanner(npc.BannerID())` when the
    /// banner index is >= 0 (Zombie net id 3 → banner 87).
    #[test]
    fn a5_c0727_inferno_strike_records_last_creature_hit() {
        let mut p = player();
        p.inferno = true;
        assert_eq!(p.last_creature_hit, -1, "fresh player starts at -1");
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let mut texts = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let strikes = inferno_aura_scan(
            &mut p,
            &mut crate::projectile::ProjectilePool::new(),
            &mut npcs,
            true,
            &metrics(),
            &mut rng,
            &mut texts,
            None,
        );
        assert_eq!(strikes.len(), 1, "the strike landed");
        assert_eq!(p.last_creature_hit, 87, "zombie banner id 87 (`:20597-20601`)");
    }

    /// A01-0004 / `Player.cs:10287-10311`: the Inferno (116) arm runs its NPC
    /// aura ring INSIDE `UpdateBuffs` — inside `update_with_grapple_pooled`
    /// right after the buff-frame pass set `inferno` (before the accessory
    /// pass, `UpdateEquips`, regen and movement) — not from the world-sim's
    /// post-tick drain list. Driving the pooled tick directly (no world-sim
    /// drain runs here) must spread Hellfire and land the 60-tick strike.
    #[test]
    fn a01_0004_inferno_scan_runs_inside_the_pooled_tick_at_the_116_slot() {
        let world = World::new("a01-0004".into(), 64, 800);
        let mut p = Player::spawn(&world);
        p.buffs.add_buff(116, 600); // Inferno potion
        // Tick head increments 59 -> 60, `60 % 60 == 0` arms the strike.
        p.inferno_counter = 59;
        let (cx, cy) = p.center();
        let mut npcs = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let hp0 = npcs[0].hp;
        let mut pool = crate::projectile::ProjectilePool::default();
        let mut rng = UnifiedRandom::new(7);
        let mut texts = Vec::new();
        let m = metrics();
        p.update_with_grapple_pooled(
            &mut crate::player::WorldHandle::Shared(&world),
            crate::player::PlayerInput::default(),
            &[],
            false,
            false,
            false,
            None,
            &mut rng,
            &mut npcs,
            None,
            true,
            Some(&mut pool),
            None,
            None,
            None,
            Some(crate::player::InfernoAuraInputs {
                metrics: &m,
                texts: &mut texts,
                font: None,
                net_mode: 0,
            }),
            true,
        );
        assert!(p.inferno, "the 116 arm set the flag in-tick");
        assert!(
            npcs[0].buffs.has_buff(323),
            "Hellfire spread inside the tick (`:10306`)"
        );
        assert_eq!(
            npcs[0].hp,
            hp0 - 17,
            "20 - 6/2 = 17 strike landed inside the tick (`:10310`)"
        );
        assert_eq!(texts.len(), 1, "the combat text queued inside the tick");

        // Control: without the Inferno buff the pooled tick hits nothing even
        // on the 60-tick counter, so the ring is tied to the 116 arm's slot.
        let mut p2 = Player::spawn(&world);
        p2.inferno_counter = 59;
        let mut npcs2 = vec![zombie_at(cx - 10.0, cy - 10.0)];
        let hp0_2 = npcs2[0].hp;
        let mut pool2 = crate::projectile::ProjectilePool::default();
        let mut rng2 = UnifiedRandom::new(7);
        let mut texts2 = Vec::new();
        p2.update_with_grapple_pooled(
            &mut crate::player::WorldHandle::Shared(&world),
            crate::player::PlayerInput::default(),
            &[],
            false,
            false,
            false,
            None,
            &mut rng2,
            &mut npcs2,
            None,
            true,
            Some(&mut pool2),
            None,
            None,
            None,
            Some(crate::player::InfernoAuraInputs {
                metrics: &m,
                texts: &mut texts2,
                font: None,
                net_mode: 0,
            }),
            true,
        );
        assert!(!p2.inferno);
        assert_eq!(npcs2[0].hp, hp0_2, "no Inferno buff -> no ring strike");
        assert!(texts2.is_empty());
    }
}
