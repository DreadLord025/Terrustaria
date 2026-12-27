//! I1-2 — the `NPC.UpdateNPC` post-AI block that the port never had:
//!
//! * `GetHurtByOtherNPCs` / `BeHurtByOtherNPC` (`NPC.cs:93695-93760`) —
//!   hostile NPCs damage each other, including the Dryad's ward reflect
//!   (`:93744-93751`) and the bee retaliation (`:93752-93759`).
//! * `CheckLifeRegen` (`NPC.cs:93762-93788`) — friendly/town NPCs slowly
//!   heal (1 point per 180 accumulated, +10 with the Dryad's ward, +5
//!   for the Guide 22, +9 for the 209).
//! * `CheckDrowning` (`NPC.cs:96512-96557`) — town NPCs lose breath in
//!   water and drown.
//!
//! The C# calls run inside each NPC's `UpdateNPC` after `AI()` and the
//! gravity/dead-band block, gated on
//! `Main.netMode != 1 && this.type != 37 && (this.friendly ||
//! NPCID.Sets.TakesDamageFromHostilesWithoutBeingFriendly[this.type])`
//! (`:91716-91728`). a04-s033-8: the port runs the block at each NPC's own
//! slot turn from the fixed-step slot loop
//! ([`hostile_regen_drown_slot`], `world_sim/npcs.rs`), so the block's
//! `UpdateNPCs` draws land before the next slot's `AI()`. The slot call
//! sits after the gravity step and BEFORE `UpdateCollision`
//! (`NPC.cs:91704-91715`, `:91716-91728`, `:91729-91732`), matching C#.

use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

use crate::npc::{Npc, NpcKind};

/// `NPCID.Sets.CritterThatCanTurnOnPlayers` (`NPCID.cs:4781`).
fn critter_can_turn_on_players(cs: i32) -> bool {
    matches!(cs, 645 | 639 | 644 | 642 | 643 | 641 | 640 | 299 | 539 | 538)
}

/// `NPCID.Sets.TakesDamageFromHostilesWithoutBeingFriendly`
/// (`NPCID.cs:4783`).
fn takes_damage_from_hostiles(cs: i32) -> bool {
    matches!(
        cs,
        46 | 55
            | 74
            | 148
            | 149
            | 230
            | 297
            | 298
            | 299
            | 303
            | 355
            | 356
            | 358
            | 359
            | 360
            | 361
            | 362
            | 363
            | 364
            | 365
            | 366
            | 367
            | 377
            | 357
            | 374
            | 442
            | 443
            | 444
            | 445
            | 446
            | 448
            | 538
            | 539
            | 337
            | 540
            | 484
            | 485
            | 486
            | 487
            | 592
            | 593
            | 595
            | 596
            | 597
            | 598
            | 599
            | 600
            | 601
            | 602
            | 603
            | 604
            | 605
            | 606
            | 607
            | 608
            | 609
            | 611
            | 689
            | 612
            | 613
            | 614
            | 615
            | 616
            | 617
            | 625
            | 626
            | 627
            | 639
            | 640
            | 641
            | 642
            | 643
            | 644
            | 645
            | 646
            | 647
            | 648
            | 649
            | 650
            | 651
            | 652
            | 653
            | 654
            | 655
            | 583
            | 584
            | 585
            | 669
            | 671
            | 672
            | 673
            | 674
            | 675
            | 677
            | 687
            | 688
    )
}

/// `NPCID.Sets.HurtingBees` (`NPCID.cs:4787`). `pub(crate)` so the sim can
/// take the tick-start `npcsFoundForCheckActive[210]/[211]` snapshot
/// (`NPC.cs:7255-7273`, a04-s033-8).
pub(crate) fn hurting_bees(cs: i32) -> bool {
    cs == 210 || cs == 211
}

/// `NPCID.Sets.CanBeHurtByBees` (`NPCID.cs:4789`): the set is
/// `CreateBoolSet(true, 210, 211, 222)` — true everywhere EXCEPT the bees
/// and the 222.
fn can_be_hurt_by_bees(cs: i32) -> bool {
    cs != 210 && cs != 211 && cs != 222
}

fn skeleton(cs: i32) -> bool {
    // `NPCID.Sets.Skeletons` (`NPCID.cs:4865`) verbatim:
    // 77, 449-452, 481, 201-203, 21, 324, 110, 323, 293, 291, 322, 292,
    // 197, 167, 44, 635. (The 453 Skeleton Merchant exemption at
    // `NPC.cs:93719` reads this set.)
    matches!(
        cs,
        77 | 449
            | 450
            | 451
            | 452
            | 481
            | 201
            | 202
            | 203
            | 21
            | 324
            | 110
            | 323
            | 293
            | 291
            | 322
            | 292
            | 197
            | 167
            | 44
            | 635
    )
}

/// `NPC.townNPC` (`NPC.cs:6551`) — [`NpcKind::is_town_npc_flag`], the port's
/// `is_town_npc_like` minus the Skeleton Merchant 453, whose
/// `isLikeATownNPC` row (`NPC.cs:6887`) does NOT set `townNPC`
/// (`:14439-14453`). Only 453 can drown wrongly.
fn is_town_npc_flag(kind: NpcKind) -> bool {
    kind.is_town_npc_flag()
}

/// `Rectangle.Intersects` (`x/y/w/h` rects).
fn intersects(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

/// `NPC.GetMeleeCollisionData` (`NPC.cs:96567-96752`): the attacker's
/// melee rect differs for a handful of types. `npc_rect` starts as the
/// full `Hitbox` and a special body strip only REPLACES it when the victim
/// overlaps that strip (`:96613`, `:96622`, `:96637`, `:96690`, `:96706`),
/// so a victim that only touches the attacker's normal body still collides
/// (`:93717-93719`). Returns `None` when the rect is emptied (the 400).
/// The per-row `damageMultiplier` (`:96582`, `:96596`, `:96614`, `:96623`,
/// `:96638`, `:96691`, `:96707` - 1.25/1.35/1.75) and the 576/577
/// `specialHitSetter = 2` override (`:96651-96675`) ride the same read.
/// The chain's final `else` is the Deerclops (668): an unconditional
/// 80 px height trim plus the frame-15 64x180 leg strip (`:96710-96751`).
pub(crate) fn melee_rect(
    npc: &Npc,
    victim_hitbox: (f32, f32, f32, f32),
) -> Option<((f32, f32, f32, f32), f32, Option<i32>)> {
    let (w, h) = npc.size();
    let cs = npc.kind.cs_id() as i32;
    // `Entity.Hitbox` (`Entity.cs:171-176`) and every `(int)` cast in
    // `GetMeleeCollisionData` (`NPC.cs:96605-96745`) truncate to integer
    // Rectangle coordinates; mirror that truncation on both sides.
    let victim_hitbox = (
        victim_hitbox.0 as i32 as f32,
        victim_hitbox.1 as i32 as f32,
        victim_hitbox.2 as i32 as f32,
        victim_hitbox.3 as i32 as f32,
    );
    let mut rect = (npc.x as i32 as f32, npc.y as i32 as f32, w, h);
    let mut damage_multiplier = 1.0f32;
    let mut special_override: Option<i32> = None;
    if ((430..=436).contains(&cs) || cs == 591) && npc.ai[2] > 5.0 {
        let num = 34.0;
        if npc.sprite_dir < 0 {
            rect.0 -= num;
        }
        rect.2 += num;
        damage_multiplier *= 1.25;
    } else if (494..=495).contains(&cs) && npc.ai[2] > 5.0 {
        let num = 18.0;
        if npc.sprite_dir < 0 {
            rect.0 -= num;
        }
        rect.2 += num;
        damage_multiplier *= 1.25;
    } else if cs == 400 {
        return None;
    } else if cs == 460 {
        let cx = npc.center().0 as i32 as f32;
        let mut r = (cx, npc.y as i32 as f32 + h - 20.0, 30.0, 14.0);
        if npc.facing < 0 {
            r.0 -= r.2;
        }
        // `:96611` — the full hitbox stays the fallback when the victim
        // does not touch the strip.
        if intersects(victim_hitbox, r) {
            rect = r;
            damage_multiplier *= 1.35;
        }
    } else if cs == 417 && npc.ai[0] == 6.0 && npc.ai[3] > 0.0 && npc.ai[3] < 4.0 {
        // `Utils.CenteredRectangle(nPC.Center, new Vector2(100f))` (`:96619`,
        // `Utils.cs:961-964`): the `(int)` wraps the whole `Center - 50`.
        let (cx, cy) = npc.center();
        let r = (
            (cx - 50.0) as i32 as f32,
            (cy - 50.0) as i32 as f32,
            100.0,
            100.0,
        );
        if intersects(victim_hitbox, r) {
            rect = r;
            damage_multiplier *= 1.35;
        }
    } else if cs == 466 {
        // `:96626-96640` — the 30x8 body strip, 32 px above the bottom.
        let cx = npc.center().0 as i32 as f32;
        let mut r = (cx, npc.y as i32 as f32 + h - 32.0, 30.0, 8.0);
        if npc.facing < 0 {
            r.0 -= r.2;
        }
        if intersects(victim_hitbox, r) {
            rect = r;
            damage_multiplier *= 1.75;
        }
    } else if cs == 576 || cs == 577 {
        // `:96641-96694` — the OOA flyers' per-frame body rect.
        let (cx, cy) = npc.center();
        let (mut rw, mut rh, mut off_x, mut off_y) = (30.0f32, 8.0f32, 0.0f32, 0.0f32);
        let flag = match npc.frame as i32 {
            15 => {
                special_override = Some(crate::id_tables::IMMUNITY_LEGACY_UNUSED2);
                rw = 120.0;
                rh = 30.0;
                off_y = 24.0;
                true
            }
            16 => {
                special_override = Some(crate::id_tables::IMMUNITY_LEGACY_UNUSED2);
                rw = 120.0;
                rh = 60.0;
                off_x = 10.0;
                true
            }
            17 => {
                special_override = Some(crate::id_tables::IMMUNITY_LEGACY_UNUSED2);
                rw = 100.0;
                rh = 90.0;
                off_x = 50.0;
                true
            }
            18 => {
                special_override = Some(crate::id_tables::IMMUNITY_LEGACY_UNUSED2);
                rw = 100.0;
                rh = 50.0;
                off_x = 90.0;
                off_y = 10.0;
                true
            }
            _ => false,
        };
        if flag {
            let mut r = (
                cx as i32 as f32 - off_x * npc.facing as f32,
                cy as i32 as f32 - rh + off_y,
                rw,
                rh,
            );
            if npc.facing < 0 {
                r.0 -= rw;
            }
            if intersects(victim_hitbox, r) {
                rect = r;
                damage_multiplier *= 1.75;
            }
        }
    } else if (cs == 552 || cs == 553 || cs == 554)
        && npc.ai[0] > 0.0
        && npc.ai[0] < 24.0
    {
        // `:96695-96709` — the OOA goblins' 34x14 body strip.
        let cx = npc.center().0 as i32 as f32;
        let mut r = (cx, npc.y as i32 as f32 + h - 20.0, 34.0, 14.0);
        if npc.facing < 0 {
            r.0 -= r.2;
        }
        if intersects(victim_hitbox, r) {
            rect = r;
            damage_multiplier *= 1.35;
        }
    } else if cs == 668 {
        // `:96710-96751` — the Deerclops. The final `else` trims the top
        // 80 px off the full hitbox unconditionally for the 668, then lets
        // the 64x180 leg strip (frame row 15, except `ai[0] == 4`) replace
        // the rect when the victim touches it. No `damageMultiplier` row.
        rect.3 -= 80.0;
        if npc.frame == 15 && npc.ai[0] != 4.0 {
            let (cx, cy) = npc.center();
            // `num5 = -42`, `num6 = 80`: X = Center.X + 42*direction
            // (minus the 64 width facing left), Y = Center.Y - 100.
            let mut r = (
                cx as i32 as f32 + 42.0 * npc.facing as f32,
                cy as i32 as f32 - 100.0,
                64.0,
                180.0,
            );
            if npc.facing < 0 {
                r.0 -= r.2;
            }
            if intersects(victim_hitbox, r) {
                rect = r;
            }
        }
    }
    Some((rect, damage_multiplier, special_override))
}

/// `NPC.damage` live field read by this block (`NPC.cs:93715` `nPC.damage > 0`,
/// `:93735` `Main.DamageVar(thatNPC.damage)`, `:93754` `num2 = damage;`).
/// A02-0057: the `ScaleStats`-scaled `difficulty_damage` sits above the
/// Classic SetDefaults row (under the AI `damage_override`); slime variants
/// carry their own row like `Npc::contact_with_flags` (`npc.rs`).
fn contact_damage(n: &Npc) -> i32 {
    n.damage_override.or(n.difficulty_damage).unwrap_or_else(|| {
        if n.kind == NpcKind::Slime {
            n.slime.stats().damage
        } else {
            n.kind.contact_damage()
        }
    })
}

/// `NPC.BeHurtByOtherNPC` (`NPC.cs:93728-93760`).
fn be_hurt_by_other_npc(
    npcs: &mut [Npc],
    idx: usize,
    attacker: usize,
    rng: &mut UnifiedRandom,
    expert: bool,
) {
    let self_ty = npcs[idx].kind.cs_id() as i32;
    let num = if self_ty == 548 { 20 } else { 30 };
    let that_damage = contact_damage(&npcs[attacker]);
    // SPEC-CORRECTION (`NPC.cs:93721`/`:93735`): the `damageMultiplier` the
    // caller threads by ref into `GetMeleeCollisionData` (`:93718`) is NOT
    // read on this lane - `BeHurtByOtherNPC(i, nPC)` takes only the attacker
    // and `Main.DamageVar(thatNPC.damage)` uses the raw damage. Keep parity.
    let mut num2 = tr_core::damage::damage_var(rng, that_damage as f32, 0.0);
    if self_ty == 695 || self_ty == 696 {
        num2 = 5;
    }
    let (self_cx, _) = npcs[idx].center();
    let (that_cx, _) = npcs[attacker].center();
    // `NPC.cs:93741` — `num4 = thatNPC.Center.X > Center.X ? -1 : 1`; the
    // two `num4 *= -1` flips below are cumulative.
    let mut dir = if that_cx > self_cx { -1 } else { 1 };
    let defense = npcs[idx].defense();
    // `NPC.StrikeNPC_Inner` (`:82222-82232`) applies the defense line, then
    // the Red Hat Skeletron 0.7x, then the live `takenDamageMultiplier`
    // (guarded `> 1f`), then the min-1 clamp; `StrikeNPCNoInteraction`
    // returns that post-multiplier amount (`:82555`), which `:93742` binds to
    // `num5`. The strike arm below (`Npc::strike_pooled`) applies the same chain.
    let dealt_base = tr_core::damage::strike_npc_damage(num2, defense, false);
    let mut num5 = dealt_base;
    if npcs[idx].red_hat_skeletron_adjustments_enabled() {
        num5 = ((num5 as f32 * 0.7f32) as i32).max(1);
    }
    if npcs[idx].taken_damage_multiplier > 1.0 {
        num5 = (num5 as f32 * npcs[idx].taken_damage_multiplier) as i32;
    }
    let num5 = num5.max(1);
    // `StrikeNPCNoInteraction(num2, 6, num4)` (`NPC.cs:93742`) — the pool
    // arm (carrier mirror, immortal/takenDamageMultiplier gates), no
    // interaction; the explicit `dir` is C#'s `num4` (`:93741`), and `expert`
    // is `Main.expertMode` for the strong-hit knockback gate
    // (`NPC.cs:82410-82415`).
    Npc::strike_projectile_with_hit_direction(npcs, idx, dealt_base, 6.0, false, None, expert, dir, &mut *rng);
    npcs[idx].immune[255] = num;
    // `:93744-93751` — the Dryad's ward reflects `num5 / 3` back. The integer
    // division may be 0; the struck NPC's own `StrikeNPC` applies the min-1
    // clamp (`:82222-82232`), so no explicit floor belongs on this line.
    if npcs[idx].buffs.find_buff_index(165).is_some() {
        let back = num5 / 3;
        let that_def = npcs[attacker].defense();
        let back = tr_core::damage::strike_npc_damage(back, that_def, false);
        // `NPC.cs:93748-93749` — `num4 *= -1` before the reflect strike.
        dir = -dir;
        Npc::strike_projectile_with_hit_direction(npcs, attacker, back, 6.0, false, None, expert, dir, &mut *rng);
        npcs[attacker].immune[255] = num;
    }
    // `:93752-93759` — a bee that hits something takes the victim's
    // contact damage back; `num4 *= -1` floors again (`NPC.cs:93756-93757`),
    // so alone it is `-orig` and after the Dryad's ward (which already
    // flipped once) the double flip restores `orig`.
    if hurting_bees(npcs[attacker].kind.cs_id() as i32) {
        let dmg = contact_damage(&npcs[idx]);
        let that_def = npcs[attacker].defense();
        let dmg = tr_core::damage::strike_npc_damage(dmg, that_def, false).max(1);
        dir = -dir;
        Npc::strike_projectile_with_hit_direction(npcs, attacker, dmg, 6.0, false, None, expert, dir, &mut *rng);
        npcs[attacker].immune[255] = num;
    }
}

/// `NPC.GetHurtByOtherNPCs(acceptableNPCIDs)` (`NPC.cs:93695-93726`).
fn get_hurt_by_other_npcs(
    npcs: &mut [Npc],
    idx: usize,
    accept: impl Fn(i32) -> bool,
    rng: &mut UnifiedRandom,
    expert: bool,
) {
    let self_ty = npcs[idx].kind.cs_id() as i32;
    let style = npcs[idx].kind.ai_style();
    // `:93697` — the early return.
    if npcs[idx].dont_take_damage
        || npcs[idx].dont_take_damage_from_hostiles
        || npcs[idx].immortal
        || (critter_can_turn_on_players(self_ty) && style == 3)
    {
        return;
    }
    // `:93703-93706` — the per-source immunity.
    if npcs[idx].immune[255] != 0 {
        return;
    }
    let (sw, sh) = npcs[idx].size();
    // `Rectangle hitbox = Hitbox;` (`NPC.cs:93707`) — Entity.Hitbox is the
    // integer-truncated rectangle (`Entity.cs:171-176`).
    let hitbox = (npcs[idx].x as i32 as f32, npcs[idx].y as i32 as f32, sw, sh);
    let mut hit: Option<usize> = None;
    for j in 0..npcs.len() {
        if j == idx {
            continue;
        }
        let that_ty = npcs[j].kind.cs_id() as i32;
        if accept(that_ty)
            // `nPC.active` (`NPC.cs:93715`): live AND not on the despawn
            // path (an expired timer slot is `active = false` in the C# but
            // still sits in the port list until the retain).
            && npcs[j].hp > 0
            && !npcs[j].despawn_expired()
            && !npcs[j].friendly
            && contact_damage(&npcs[j]) > 0
            && !critter_can_turn_on_players(that_ty)
        {
            let Some((npc_rect, _damage_multiplier, _special_override)) =
                melee_rect(&npcs[j], hitbox)
            else {
                continue;
            };
            if intersects(hitbox, npc_rect)
                && (self_ty != 453 || !skeleton(that_ty))
                && that_ty != 624
                && that_ty != 690
            {
                hit = Some(j);
                break;
            }
        }
    }
    if let Some(j) = hit {
        be_hurt_by_other_npc(npcs, idx, j, rng, expert);
    }
}

/// `NPC.CheckLifeRegen` (`NPC.cs:93762-93788`).
pub fn check_life_regen(n: &mut Npc) {
    if n.hp < n.max_hp {
        let mut num = 1;
        if n.buffs.find_buff_index(165).is_some() {
            num += 10;
        }
        match n.kind.cs_id() {
            22 => num += 5,
            209 => num += 9,
            _ => {}
        }
        n.friendly_regen += num;
        if n.friendly_regen > 180 {
            n.friendly_regen = 0;
            n.hp += 1;
            // `NetUpdateLowPriority` (`NPC.cs:93785`): the change test —
            // it only arms the low-priority latch, NOT the full `netUpdate`
            // (a04-s033-7; `NPC.cs:90578-90581`).
            n.net_update_low = true;
        }
    }
}

/// `NPC.CheckDrowning` (`NPC.cs:96512-96557`).
pub fn check_drowning(
    npcs: &mut [Npc],
    i: usize,
    world: &World,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
) {
    let (w, h) = npcs[i].size();
    // `NPC.cs:96514` calls `Collision.DrownCollision(..., 1f)` — the shared
    // port passes `grav_dir = 1` (probe at the body TOP, the solid-floor
    // exclusion on the FIRST scanned row). Do not duplicate the formula.
    let flag = crate::collision::drown_collision(
        world,
        npcs[i].x,
        npcs[i].y,
        w as i32,
        h as i32,
        1.0,
        false,
    );
    if flag {
        npcs[i].breath_counter += 1;
        if npcs[i].breath_counter >= 7 {
            npcs[i].breath_counter = 0;
            npcs[i].breath -= 1;
            if npcs[i].breath <= 0 {
                npcs[i].friendly_regen = 0;
                npcs[i].breath = 0;
                npcs[i].hp -= 2;
                // `NetUpdateLowPriority()` (`NPC.cs:96528`) — the low lane
                // (a04-s033-7), not the full-priority `netUpdate`.
                npcs[i].net_update_low = true;
                if npcs[i].hp <= 0 {
                    npcs[i].hp = 1;
                    // `StrikeNPCNoInteraction(2, 0f, 0)` (`:96532`) — the
                    // drowning kill is i-frame free (no `hurt_cd` gate) and
                    // applies the defense + `takenDamageMultiplier` line
                    // (`:82222-82232`) ONCE inside `hurt_from_projectile`
                    // (the LIVE instance field, not the kind default).
                    // `hurt_from_projectile` is the port's gate-free strike
                    // twin and carries the C# `townNPC` reaction
                    // (`:82267-82288`). C# passes `hitDirection = 0`
                    // (`StrikeNPCNoInteraction(2, 0f, 0)`), passed explicitly
                    // (`Some(0)`) so `last_hit_dir`/hit-dust/hit-direction
                    // consumers see the C# 0, not a from-side +1.
                    let dmg =
                        tr_core::damage::strike_npc_damage(2, npcs[i].defense(), false).max(1);
                    let from_x = npcs[i].x;
                    let _ = Npc::hurt_from_projectile(
                        npcs, i, dmg, from_x, 0.0, false, false, Some(0), rng,
                    );
                }
            }
        }
    } else {
        npcs[i].breath += 3;
        if npcs[i].breath > 200 {
            npcs[i].breath = 200;
        }
        npcs[i].breath_counter = 0;
    }
    // `:96547-96556` — the bubble-dust gate. Past the `Next(20)` roll the
    // C# calls the real `Dust.NewDust(position + ((10+num)*direction,
    // num2+4), width-8, 8, 34, 0, 0, 0, default, 1.2f)`: the six internals
    // (position X/Y, velocity X/Y, frame `Next(3)`, scale) and the
    // off-screen / `netMode` / pool-pressure gates all live in
    // [`DustPool::new_dust`] (`Dust.cs:75-256`), so an off-screen NPC no
    // longer burns six draws (a04-s033-5).
    if flag
        && rng.next_max(20) == 0
        && !npcs[i].lava_wet
        && !npcs[i].honey_wet
        && !npcs[i].shimmer_wet
    {
        // `:96551-96554` — the 369/663 (Princess/Zoologist) lift the spawn
        // 8 px up (`num2 = 8`); every other town NPC keeps 0.
        let num2 = if matches!(npcs[i].kind.cs_id(), 369 | 663) {
            8.0
        } else {
            0.0
        };
        let pos = Vec2::new(
            npcs[i].x + 10.0 * npcs[i].facing as f32,
            npcs[i].y + num2 + 4.0,
        );
        dust.new_dust(
            rng,
            ctx,
            world,
            pos,
            w as i32 - 8,
            8,
            34,
            0.0,
            0.0,
            0,
            Color::default(),
            1.2,
        );
    }
}

/// The I1-2 pass over the whole list. Kept as the test/whole-list entry: it
/// now just folds [`hostile_regen_drown_slot`] over every slot in order.
///
/// `bees_active` is the TICK-START snapshot (`Main.npcsFoundForCheckActive
/// [210]/[211]`, `NPC.cs:7255-7273` + `:91725`), computed by the caller
/// BEFORE the NPC loop — not a live scan of the post-AI list (a04-s033-8).
pub fn hostile_regen_drown_pass(
    npcs: &mut [Npc],
    world: &World,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    bees_active: bool,
    rng: &mut UnifiedRandom,
) {
    for i in 0..npcs.len() {
        hostile_regen_drown_slot(&mut *npcs, i, world, &mut *dust, ctx, bees_active, &mut *rng);
    }
}

/// One slot's share of [`hostile_regen_drown_pass`] — the phase-correct
/// entry (a04-s033-8): the C# runs this block at the NPC's OWN slot turn,
/// between the gravity step (`NPC.cs:91704-91715`) and `UpdateCollision`
/// (`:91729-91742`), so the drowning-dust and hurt-reflect draws land on
/// the `UpdateNPCs` stream BEFORE the next slot's `AI()` instead of at the
/// sim tail. `npcs` is the whole live list (the hurt scan reads the
/// siblings — slots before `i` are already post-update, slots after `i` are
/// still pre-AI, exactly like `Main.npc[]`).
pub fn hostile_regen_drown_slot(
    npcs: &mut [Npc],
    i: usize,
    world: &World,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    bees_active: bool,
    rng: &mut UnifiedRandom,
) {
    if npcs[i].hp <= 0 {
        return;
    }
    let ty = npcs[i].kind.cs_id() as i32;
    // `Main.expertMode` (`Main.cs:2899`) — the world-only derivation the
    // `Npc` arms share (`App::expert_mode`'s mirror, the Journey override
    // being the documented fold); `StrikeNPC_Inner`'s strong-hit knockback
    // gate reads it (`NPC.cs:82410-82415`).
    let expert = crate::npc::npc_expert_mode(world);
    // `:91716-91724` — the friendly / takes-damage gate (netMode 0,
    // type != 37 Old Man).
    if ty != 37 && (npcs[i].friendly || takes_damage_from_hostiles(ty)) {
        if is_town_npc_flag(npcs[i].kind) {
            check_drowning(npcs, i, world, &mut *dust, ctx, &mut *rng);
        }
        check_life_regen(&mut npcs[i]);
        get_hurt_by_other_npcs(&mut *npcs, i, |_| true, &mut *rng, expert);
    }
    // `:91725-91728` — the bee lane.
    if bees_active
        && can_be_hurt_by_bees(ty)
        && (ty != 1 || (npcs[i].ai[1] != 1124.0 && npcs[i].ai[1] != 1125.0))
    {
        get_hurt_by_other_npcs(&mut *npcs, i, hurting_bees, &mut *rng, expert);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::LiquidKind;

    fn npc(kind: NpcKind) -> Npc {
        let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        n
    }

    /// `NPC.CheckLifeRegen` (`NPC.cs:93762-93788`): the Guide (22) adds
    /// 1 + 5 = 6 per tick; the accumulator heals at >180, i.e. on the
    /// 31st tick (180 is not > 180).
    #[test]
    fn i1_2_check_life_regen_heals_after_180() {
        let mut n = npc(NpcKind::Guide);
        n.hp = n.max_hp - 10;
        for _ in 0..30 {
            check_life_regen(&mut n);
        }
        assert_eq!(n.friendly_regen, 180, "30 × (1 + 5)");
        assert_eq!(n.hp, n.max_hp - 10, "180 is not > 180");
        // `SetDefaults` latches `netUpdate = true` on a fresh NPC
        // (`NPC.cs:8570`); clear it so the heal tick's own writes are seen.
        n.net_update = false;
        check_life_regen(&mut n);
        assert_eq!(n.hp, n.max_hp - 9, "the 186th point heals");
        assert_eq!(n.friendly_regen, 0);
        assert!(n.net_update_low, "NetUpdateLowPriority arms the low lane");
        assert!(!n.net_update, "a low-priority heal is NOT a full netUpdate");
    }

    /// The pre-AI spawn ctx the drowning/`new_dust` path needs.
    fn dust_ctx(w: &World) -> SpawnCtx {
        crate::npc::permissive_dust_ctx(w)
    }

    /// The Dryad's ward (`:93767-93770`) adds 10: 11 per tick.
    #[test]
    fn i1_2_check_life_regen_dryad_ward_adds_ten() {
        let mut n = npc(NpcKind::Zombie);
        n.hp = n.max_hp - 1;
        n.buffs.add_buff(165, 3600);
        check_life_regen(&mut n);
        assert_eq!(n.friendly_regen, 11, "1 + 10");
    }

    fn water_world() -> World {
        let mut w = World::new("t".into(), 200, 120);
        w.world_surface = 40.0;
        for x in 40..44 {
            for y in 40..44 {
                let t = w.tile_mut(x, y).unwrap();
                t.liquid = 255;
                t.set_liquid_kind(LiquidKind::Water);
            }
        }
        w
    }

    /// `NPC.CheckDrowning` (`NPC.cs:96512-96557`): one breath per 7 wet
    /// ticks, then a 2-life loss; leaving the water recovers 3/tick.
    #[test]
    fn i1_2_check_drowning_drains_breath_every_seven_ticks() {
        let w = water_world();
        let mut n = npc(NpcKind::Guide);
        n.x = 40.0 * 16.0;
        n.y = 40.0 * 16.0;
        n.breath = 1;
        let mut npcs = [n];
        let mut rng = UnifiedRandom::new(1);
        let mut dust = DustPool::new();
        let ctx = dust_ctx(&w);
        for _ in 0..6 {
            check_drowning(&mut npcs, 0, &w, &mut dust, &ctx, &mut rng);
        }
        assert_eq!(npcs[0].breath, 1, "the 7th tick hasn't landed");
        check_drowning(&mut npcs, 0, &w, &mut dust, &ctx, &mut rng);
        assert_eq!(npcs[0].breath, 0, "one breath lost");
        assert_eq!(npcs[0].hp, npcs[0].max_hp - 2, "the drowning 2-life loss");
    }

    #[test]
    fn i1_2_check_drowning_recovers_out_of_water() {
        let w = World::new("t".into(), 200, 120);
        let mut n = npc(NpcKind::Guide);
        n.breath = 10;
        n.breath_counter = 5;
        let mut npcs = [n];
        let mut rng = UnifiedRandom::new(1);
        let mut dust = DustPool::new();
        let ctx = dust_ctx(&w);
        check_drowning(&mut npcs, 0, &w, &mut dust, &ctx, &mut rng);
        assert_eq!(npcs[0].breath, 13);
        assert_eq!(npcs[0].breath_counter, 0);
    }

    /// `NPC.GetHurtByOtherNPCs`/`BeHurtByOtherNPC` (`NPC.cs:93695-93760`):
    /// an adjacent hostile hits the friendly victim (the `friendly` gate
    /// at `:93715`), arms `immune[255] = 30`, and the next tick is gated.
    #[test]
    fn i1_2_hostile_npc_hurts_a_friendly_victim_once() {
        let w = World::new("t".into(), 200, 120);
        let mut victim = npc(NpcKind::Guide);
        victim.hp = victim.max_hp;
        let mut attacker = npc(NpcKind::Zombie);
        attacker.x = 100.0;
        attacker.y = 100.0;
        let mut npcs = vec![victim, attacker];
        let mut rng = UnifiedRandom::new(7);
        let mut dust = DustPool::new();
        let ctx = dust_ctx(&w);
        let before = npcs[0].hp;
        hostile_regen_drown_pass(&mut npcs, &w, &mut dust, &ctx, false, &mut rng);
        assert!(npcs[0].hp < before, "the friendly guide took hostile damage");
        assert_eq!(npcs[0].immune[255], 30, "the per-source window");
        // The immunity gate: a second pass while immune[255] != 0 does
        // not hurt again.
        let after = npcs[0].hp;
        hostile_regen_drown_pass(&mut npcs, &w, &mut dust, &ctx, false, &mut rng);
        assert_eq!(npcs[0].hp, after, "immune[255] suppresses the next hit");
    }

    /// The bee lane (`NPC.cs:91725-91728`): with a live bee, a non-bee
    /// victim is stung and the bee takes the victim's contact damage back
    /// (`:93752-93759`).
    #[test]
    fn i1_2_bees_sting_and_take_retaliation() {
        let w = World::new("t".into(), 200, 120);
        let mut victim = npc(NpcKind::Zombie);
        let mut bee = npc(NpcKind::Bee);
        bee.x = 100.0;
        bee.y = 100.0;
        let mut npcs = vec![victim, bee];
        let mut rng = UnifiedRandom::new(9);
        let mut dust = DustPool::new();
        let ctx = dust_ctx(&w);
        let (vh, bh) = (npcs[0].hp, npcs[1].hp);
        hostile_regen_drown_pass(&mut npcs, &w, &mut dust, &ctx, true, &mut rng);
        assert!(npcs[0].hp < vh, "the bee stung the zombie");
        assert!(npcs[1].hp < bh, "the zombie's contact damage reflected");
    }

    /// c1067 (`NPC.cs:82410-82415`, `:93742`) — `BeHurtByOtherNPC`'s
    /// `StrikeNPCNoInteraction(num2, 6, num4)` carries `Main.expertMode`
    /// into `StrikeNPC_Inner`'s `num8 = num * 10` (expert `* 15`) strong-hit
    /// knockback gate. A Guide victim whose `lifeMax` sits between
    /// `dealt * 10` and `dealt * 15` takes the WEAK hit under Classic
    /// (velocity SET: `-num3 * 0.5` / `-num3 * 0.75 * 0.5`, kb resist 0.5)
    /// and the STRONG hit under Expert (`-num3` / `-num3 * 0.75`, no resist).
    #[test]
    fn c1067_hostile_regen_feeds_world_expert_mode_into_the_strike() {
        let run = |game_mode: i32| -> (f32, f32) {
            let mut w = World::new("t".into(), 200, 120);
            w.game_mode = game_mode; // 0 classic, 1 expert (`npc_expert_mode`)
            let mut victim = npc(NpcKind::Guide);
            victim.kb_resist_override = Some(0.5);
            let attacker = {
                let mut a = npc(NpcKind::Zombie);
                a.x = 104.0; // right of the guide (x 100), hitboxes overlap
                a.y = 100.0;
                a
            };
            let seed = 7;
            let mut twin = UnifiedRandom::new(seed);
            let num2 =
                tr_core::damage::damage_var(&mut twin, contact_damage(&attacker) as f32, 0.0);
            let dealt = tr_core::damage::strike_npc_damage(num2, victim.defense(), false);
            let dealt = (dealt as f32 * victim.kind.taken_damage_multiplier()) as i32;
            victim.max_hp = dealt * 10 + 1; // dealt*10 <= max_hp < dealt*15
            victim.hp = victim.max_hp;
            let mut npcs = vec![victim, attacker];
            let mut rng = UnifiedRandom::new(seed);
            let mut dust = DustPool::new();
            let ctx = dust_ctx(&w);
            hostile_regen_drown_pass(&mut npcs, &w, &mut dust, &ctx, false, &mut rng);
            assert_eq!(npcs[0].hp, npcs[0].max_hp - dealt, "the strike landed");
            (npcs[0].vx, npcs[0].vy)
        };
        let (vx_c, vy_c) = run(0);
        assert!((vx_c + 1.5).abs() < 1e-5, "classic weak-hit vx = -num3*0.5: {vx_c}");
        assert!((vy_c + 1.125).abs() < 1e-5, "classic weak-hit vy = -num3*0.75*0.5: {vy_c}");
        let (vx_e, vy_e) = run(1);
        assert!((vx_e + 3.0).abs() < 1e-5, "expert strong-hit vx = -num3: {vx_e}");
        assert!((vy_e + 2.25).abs() < 1e-5, "expert strong-hit vy = -num3*0.75: {vy_e}");
    }

    /// c1068 (`NPC.cs:93741-93759`) — the hit direction is the C#
    /// `num4 = thatNPC.Center.X > Center.X ? -1 : 1` with two CUMULATIVE
    /// `num4 *= -1` flips (`:93748` in the Dryad-ward block, `:93756` in the
    /// bee block). The attacker stands right of the victim → `dir = -1`.
    /// The bug witness is the BOTH arm: without the ward the bee strike is
    /// `-orig = +1` (what the old from-victim re-derivation also produced),
    /// but with the ward also firing the bee strike must flip back to
    /// `orig = -1` (`:93748` then `:93756`).
    #[test]
    fn c1068_bee_retaliation_flips_hit_direction_cumulatively() {
        // Bee only: the bee arm flips num4 once → +1.
        let mut npcs = vec![npc(NpcKind::Guide), npc(NpcKind::Bee)];
        npcs[1].hp = 1000;
        npcs[1].max_hp = 1000;
        npcs[0].x = 100.0;
        npcs[1].x = 140.0;
        let mut rng = UnifiedRandom::new(9);
        be_hurt_by_other_npc(&mut npcs, 0, 1, &mut rng, false);
        assert_eq!(npcs[0].last_hit_dir, -1, "victim pushed away from the bee");
        assert_eq!(npcs[1].last_hit_dir, 1, "bee arm flips num4 once");

        // Dryad ward only: the reflect uses the flipped dir (+1).
        let mut npcs = vec![npc(NpcKind::Guide), npc(NpcKind::Zombie)];
        npcs[0].buffs.add_buff(165, 3600);
        npcs[0].x = 100.0;
        npcs[1].x = 140.0;
        let mut rng = UnifiedRandom::new(9);
        be_hurt_by_other_npc(&mut npcs, 0, 1, &mut rng, false);
        assert_eq!(npcs[1].last_hit_dir, 1, "dryad ward flips num4 once");

        // Both: the ward flip (+1) then the bee arm flip returns to (-1).
        let mut npcs = vec![npc(NpcKind::Guide), npc(NpcKind::Bee)];
        npcs[1].hp = 1000;
        npcs[1].max_hp = 1000;
        npcs[0].buffs.add_buff(165, 3600);
        npcs[0].x = 100.0;
        npcs[1].x = 140.0;
        let mut rng = UnifiedRandom::new(9);
        be_hurt_by_other_npc(&mut npcs, 0, 1, &mut rng, false);
        assert_eq!(
            npcs[1].last_hit_dir, -1,
            "with the ward also firing the bee arm flips back to orig"
        );
    }

    /// A02-0057 (`NPC.cs:93715,93735,93754`) — `BeHurtByOtherNPC` /
    /// `GetHurtByOtherNPCs` read the LIVE `NPC.damage`: the AI
    /// `damage_override` on top, then the `ScaleStats`-scaled
    /// `difficulty_damage`, then the Classic SetDefaults row (slime variants
    /// their own stats row).
    #[test]
    fn a02_0057_contact_damage_reads_difficulty_damage() {
        let mut z = npc(NpcKind::Zombie);
        assert_eq!(contact_damage(&z), 14, "classic zombie SetDefaults row");
        z.difficulty_damage = Some(28);
        assert_eq!(contact_damage(&z), 28, "expert/master scaled damage");
        z.damage_override = Some(0);
        assert_eq!(contact_damage(&z), 0, "the AI override stays on top");

        let mut sl = npc(NpcKind::Slime);
        sl.slime = crate::npc::SlimeVariant::Slimeling;
        assert_eq!(contact_damage(&sl), 45, "slimeling row, not the kind 7");
        sl.difficulty_damage = Some(90);
        assert_eq!(contact_damage(&sl), 90, "expert slimeling scaled damage");

        // Behaviour: an Expert-scaled attacker deals the scaled damage
        // through `BeHurtByOtherNPC` (`Main.DamageVar(thatNPC.damage)`).
        let w = World::new("t".into(), 200, 120);
        let mut victim = npc(NpcKind::Guide);
        victim.max_hp = 500;
        victim.hp = 500;
        let mut attacker = npc(NpcKind::Zombie);
        attacker.difficulty_damage = Some(28);
        let seed = 7;
        let mut twin = UnifiedRandom::new(seed);
        let num2 = tr_core::damage::damage_var(&mut twin, 28.0, 0.0);
        let dealt = tr_core::damage::strike_npc_damage(num2, victim.defense(), false);
        let dealt = (dealt as f32 * victim.kind.taken_damage_multiplier()) as i32;
        let mut npcs = vec![victim, attacker];
        let mut rng = UnifiedRandom::new(seed);
        let mut dust = DustPool::new();
        let ctx = dust_ctx(&w);
        hostile_regen_drown_pass(&mut npcs, &w, &mut dust, &ctx, false, &mut rng);
        assert_eq!(npcs[0].hp, 500 - dealt, "the scaled attacker damage landed");
    }

    /// I1-4 — the aiStyle-0 arm runs the generic `UpdateNPC` tail: a bound
    /// NPC in the air falls (gravity) before the AI's own damp is observed.
    #[test]
    fn i1_4_bound_ai_runs_the_update_tail() {
        let w = World::new("t".into(), 200, 120);
        let mut p = crate::player::Player::spawn(&w);
        let mut n = npc(NpcKind::BoundGoblin);
        n.x = 100.0;
        n.y = 40.0;
        n.vx = 0.0;
        n.vy = 0.0;
        let y0 = n.y;
        let mut rng = UnifiedRandom::new(3);
        n.update_rng(&w, &mut p, 1.0 / 60.0, &mut rng);
        assert!(n.y > y0, "the gravity tail moved the bound NPC down");
    }

    /// I2-4 — the live slime dispatch now runs the faithful
    /// `AI_001_Slimes` init latch (`NPC.cs:61511-61517`: `ai[2] == 0` →
    /// `ai[0] = -100`, `ai[2] = 1`), not the retired `hop_timer` stand-in.
    #[test]
    fn i2_4_slime_dispatch_runs_the_faithful_machine() {
        let w = World::new("t".into(), 200, 120);
        let mut p = crate::player::Player::spawn(&w);
        let mut n = npc(NpcKind::Slime);
        n.ai[2] = 0.0;
        let mut rng = UnifiedRandom::new(42);
        n.update_rng(&w, &mut p, 1.0 / 60.0, &mut rng);
        assert_eq!(n.ai[2], 1.0, "the init latch (:61515)");
        assert_ne!(n.ai[0], 0.0, "the ai[0] cadence counter ran");
        assert!(n.frame_counter >= 0.0);
    }

    /// I2-5 — the shared gravity seam uses the vanilla base/cap
    /// (`NPC.cs:90880-90881`).
    #[test]
    fn i2_5_gravity_constants_are_vanilla() {
        assert_eq!(crate::npc::GRAVITY, 0.3);
        assert_eq!(crate::npc::MAX_FALL, 10.0);
    }
}
