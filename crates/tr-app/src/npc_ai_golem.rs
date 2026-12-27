//! S1-D-3 (golem audit/gap-fill): the Golem family's missing core, as pure
//! functions cited against the C#. The family's machines live in
//! `npc.rs::update_golem_rng` (the kind-gated seam); this module carries the
//! numeric cores the v1 arm folded or invented:
//!
//! * the enrage balance gate (`GetMyBalance` over the spawn-time player
//!   count + the outside-temple x2),
//! * the body's charge-rate ladder / slam launch / flight caps,
//! * the attached head's snap tether (the v1 ran an invented accel model),
//! * the fists' anchor (the C# folds the body's FULL velocity, not just X),
//! * the free head's hover approach + the two cadence ladders,
//! * the two `Main.rand.Next` beam triggers (the v1 folded them to flat
//!   averages — the RNG-by-construction discipline restores the draws).
//!
//! Ids (`ID/NPCID.cs:11561-11569`): Golem 245 (aiStyle 45,
//! `AI_045_Golem` `NPC.cs:19556-19831`), GolemHead 246 (aiStyle 46,
//! `NPC.cs:31389-31611`), GolemFistLeft 247 / GolemFistRight 248 (aiStyle 47,
//! `AI_047_GolemFist` `NPC.cs:19280-19554`), GolemHeadFree 249 (aiStyle 48,
//! `NPC.cs:31616-31857`). `SetDefaults` rows: `NPC.cs:12203-12260`.

use tr_core::UnifiedRandom;
use tr_core::World;

/// `NPC.GetMyBalance` (`NPC.cs:18530-18538`): solo (<= 1 scaled player)
/// returns 1f. The base when `stats_scaled_for_players <= 1`.
pub const SOLO_BALANCE: f32 = 1.0;

/// A02-0056 — `NPC.GetMyBalance` (`NPC.cs:18530-18538`) over the live
/// spawn-time carrier `Npc.stats_scaled_for_players` (`:18200-18202`):
/// solo 1f, else the player-count balance ladder (`npc_scaling`).
pub fn my_balance(stats_scaled_for_players: u8) -> f32 {
    crate::npc_scaling::get_my_balance_for(stats_scaled_for_players as i32)
}

/// The enrage gate, shared by all four arms: starts from `my_balance`
/// (`GetMyBalance`, `:18530-18538`), the body adds +2 on
/// `getGoodWorld` (`NPC.cs:19560-19563`), the head/fists/free head +3
/// (`:31392-31395`, `:19283-19286`, `:31620-31623`); then ALL FOUR double
/// the balance when the target stands outside BOTH the Lihzahrd temple
/// and the jungle, or above the world surface
/// (`:19564-19567`, `:31396-31399`, `:19287-19290`, `:31624-31627`):
/// `(!ZoneLihzhardTemple && !ZoneJungle) || Center.Y < worldSurface * 16`.
/// `get_good_world` is the real seed read (`world.seeds` FOR_THE_WORTHY in
/// `npc.rs::update_golem_rng`), not a pinned false.
pub fn enrage_balance(
    my_balance: f32,
    get_good_world: bool,
    good_world_bonus: f32,
    in_temple: bool,
    in_jungle: bool,
    player_center_y: f32,
    world_surface_px: f32,
) -> f32 {
    let mut num = my_balance;
    if get_good_world {
        num += good_world_bonus;
    }
    if (!in_temple && !in_jungle) || player_center_y < world_surface_px {
        num *= 2.0;
    }
    num
}

/// The body's grounded charge rate (`NPC.cs:19694-19727`): the base 1;
/// while `ai[1] > 0` the ladder adds +2 per DEAD part (the left fist 247
/// `flag2`, the right fist 248 `flag3`, the head 246 `flag` — the scan
/// `:19595-19617`), +1 damaged, +4 under half, +8 under a third (the int
/// divisions `lifeMax / 2`, `lifeMax / 3`), then `*= num` and the
/// getGood +100. The v1 ran a flat +1 — the whole ladder was missing.
pub fn body_charge_rate(
    windup_positive: bool,
    head_alive: bool,
    left_fist_alive: bool,
    right_fist_alive: bool,
    hp: i32,
    max_hp: i32,
    num: f32,
    get_good_world: bool,
) -> f32 {
    let mut rate = 1.0;
    if windup_positive {
        if !left_fist_alive {
            rate += 2.0;
        }
        if !right_fist_alive {
            rate += 2.0;
        }
        if !head_alive {
            rate += 2.0;
        }
        if hp < max_hp {
            rate += 1.0;
        }
        if hp < max_hp / 2 {
            rate += 4.0;
        }
        if hp < max_hp / 3 {
            rate += 8.0;
        }
        rate *= num;
        if get_good_world {
            rate += 100.0;
        }
    }
    rate
}

/// The body's slam launch (`NPC.cs:19733-19752`): `velocity.X = 4 *
/// direction`; the damaged body jumps at `-12.1 * (num + 9) / 10` floored
/// at -19.1, the healthy body at the flat -12.1. The v1 hardcoded num = 1.
pub fn body_slam_vy(hp: i32, max_hp: i32, num: f32) -> f32 {
    if hp < max_hp {
        (-12.1 * (num + 9.0) / 10.0).max(-19.1)
    } else {
        -12.1
    }
}

/// The body's flight numbers (`NPC.cs:19772-19817`, sink `:19780`): the over-player sink
/// `0.2 * (num + 1) / 2` and the horizontal cap `num7 = 3 (+1 damaged,
/// +1 half, +1 quarter) * (num + 1) / 2`. The v1 hardcoded num = 1.
pub fn body_flight_sink(num: f32) -> f32 {
    0.2 * (num + 1.0) / 2.0
}

/// The flight's horizontal speed cap (`NPC.cs:19793-19806`).
pub fn body_flight_cap(hp: i32, max_hp: i32, num: f32) -> f32 {
    let mut num7 = 3.0;
    if hp < max_hp {
        num7 += 1.0;
    }
    if hp < max_hp / 2 {
        num7 += 1.0;
    }
    if hp < max_hp / 4 {
        num7 += 1.0;
    }
    num7 * (num + 1.0) / 2.0
}

/// The attached head's tether (`NPC.cs:31406-31425`): the target is the
/// body's centre offset by `(-3 * scale, -57 * scale)`; inside 100 px the
/// velocity is the RAW delta (a one-tick snap) with rotation 0; beyond it
/// the velocity normalises to 100 and `rotation = velocity.X * 0.1`.
/// The v1 ran an invented `+9` accel with a +-7 clamp — a different
/// motion model entirely. Returns `(vx, vy, rotation)`.
pub fn head_tether_velocity(
    cx: f32,
    cy: f32,
    body_cx: f32,
    body_cy: f32,
    scale: f32,
) -> (f32, f32, f32) {
    let mut dx = body_cx - cx;
    let mut dy = body_cy - cy - 57.0 * scale;
    dx -= 3.0 * scale;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 100.0 {
        (dx, dy, 0.0)
    } else {
        let r = 100.0 / len;
        let vx = dx * r;
        let vy = dy * r;
        (vx, vy, vx * 0.1)
    }
}

/// The fists' tether anchor (`NPC.cs:19307-19308`): `body.Center +
/// body.velocity + (0, -9 * scale)`, then X += (-84 (type 247, the LEFT
/// fist) / +78 (type 248)) * scale. The v1 folded only `velocity.X` — the
/// Y term was missing (the World now carries `golem_vy`).
pub fn fist_anchor(
    body_cx: f32,
    body_cy: f32,
    body_vx: f32,
    body_vy: f32,
    left: bool,
    scale: f32,
) -> (f32, f32) {
    let x = body_cx + body_vx + (if left { -84.0 } else { 78.0 }) * scale;
    let y = body_cy + body_vy - 9.0 * scale;
    (x, y)
}

/// The fist's follow speed (`NPC.cs:19314-19331`): the base 14, +3 under
/// the own half, +3 under the own quarter, +8 while the body is damaged,
/// `*= (num + 3) / 4`, capped at 32.
pub fn fist_follow_speed(hp: i32, max_hp: i32, body_damaged: bool, num: f32) -> f32 {
    let mut num3 = 14.0;
    if hp < max_hp / 2 {
        num3 += 3.0;
    }
    if hp < max_hp / 4 {
        num3 += 3.0;
    }
    if body_damaged {
        num3 += 8.0;
    }
    num3 *= (num + 3.0) / 4.0;
    num3.min(32.0)
}

/// The fist's in-contact cadence step (`NPC.cs:19340-19353`): `num`, +num
/// under the own half, +num under the own quarter, +10*num while the body
/// is damaged. R23 G2: the C# adds each tier to `ai[1]` SEQUENTIALLY —
/// the fn takes the cadence accumulator and returns it updated.
pub fn fist_contact_step(cadence: f32, hp: i32, max_hp: i32, body_damaged: bool, num: f32) -> f32 {
    let mut ai1 = cadence;
    ai1 += num;
    if hp < max_hp / 2 {
        ai1 += num;
    }
    if hp < max_hp / 4 {
        ai1 += num;
    }
    if body_damaged {
        ai1 += 10.0 * num;
    }
    ai1
}

/// The fist's dash speed (`NPC.cs:19410-19427`): the base 12, +4 under the
/// own half, +4 under the own quarter, +10 while the body is damaged,
/// `*= (num + 3) / 4`, capped at 48.
pub fn fist_dash_speed(hp: i32, max_hp: i32, body_damaged: bool, num: f32) -> f32 {
    let mut num6 = 12.0;
    if hp < max_hp / 2 {
        num6 += 4.0;
    }
    if hp < max_hp / 4 {
        num6 += 4.0;
    }
    if body_damaged {
        num6 += 10.0;
    }
    num6 *= (num + 3.0) / 4.0;
    num6.min(48.0)
}

/// The free head's hover approach (`NPC.cs:31643-31683`): the desired
/// velocity aims at `player.Center - (0, 300)` normalised to 7; each axis
/// steps toward it by 0.05, with the DOUBLE add on a sign cross. The v1
/// added `aim * 0.05` directly (a spring, not the C#'s converge) and
/// clamped at +-7 — neither is in the source.
pub fn free_head_hover_velocity(
    vx: f32,
    vy: f32,
    cx: f32,
    cy: f32,
    pcx: f32,
    pcy: f32,
) -> (f32, f32) {
    let mut dx = pcx - cx;
    let mut dy = pcy - cy - 300.0;
    let r = 7.0 / (dx * dx + dy * dy).sqrt();
    dx *= r;
    dy *= r;
    let mut vx = vx;
    let mut vy = vy;
    if vx < dx {
        vx += 0.05;
        if vx < 0.0 && dx > 0.0 {
            vx += 0.05;
        }
    } else if vx > dx {
        vx -= 0.05;
        if vx > 0.0 && dx < 0.0 {
            vx -= 0.05;
        }
    }
    if vy < dy {
        vy += 0.05;
        if vy < 0.0 && dy > 0.0 {
            vy += 0.05;
        }
    } else if vy > dy {
        vy -= 0.05;
        if vy > 0.0 && dy < 0.0 {
            vy -= 0.05;
        }
    }
    (vx, vy)
}

/// The free head's fireball cadence step (`NPC.cs:31684-31701`):
/// `num716 = (num + 4) / 5`, extra adds while the BODY's life is under
/// 80 %, 60 %, 20 % and 10 % (the double comparisons). The v1 carried
/// only the 10 % tier. R23 G2: the C# adds each tier to `ai[1]`
/// SEQUENTIALLY (`this.ai[1] += num716` five times, each a rounded f32
/// add) — the fn takes the cadence accumulator and returns it updated,
/// NOT a pre-summed delta (a different rounding path over long fights).
pub fn free_head_fireball_step(cadence: f32, num: f32, body_hp: i32, body_max_hp: i32) -> f32 {
    let step = (num + 4.0) / 5.0;
    let mut ai1 = cadence;
    ai1 += step;
    // W1-6: the C# compares in DOUBLE (`:31686-31701`,
    // `(double)life < (double)lifeMax * 0.8` …) — f64 here, not f32.
    let (life, max) = (body_hp as f64, body_max_hp as f64);
    if life < max * 0.8 {
        ai1 += step;
    }
    if life < max * 0.6 {
        ai1 += step;
    }
    if life < max * 0.2 {
        ai1 += step;
    }
    if life < max * 0.1 {
        ai1 += step;
    }
    ai1
}

/// The free head's eye-beam cadence step (`NPC.cs:31734-31772`): `num`,
/// extra adds while the BODY's life is under `lifeMax / 1.25` and
/// `/ 1.5` (DOUBLE divisions) then `/ 2`, `/ 3`, `/ 4`, `/ 5`, `/ 6`
/// (INTEGER divisions), and `+= num * 10` while the BODY cannot hit the
/// player (`flag55`, `:31764-31772`). The v1 ran a flat +1. R23 G2: the
/// C# adds each tier to `ai[2]` SEQUENTIALLY (`this.ai[2] += num725`
/// eight times + the flag54 `+= num725 * 10f`, each a rounded f32 add)
/// — the fn takes the cadence accumulator and returns it updated, NOT
/// a pre-summed delta (a different rounding path over long fights).
pub fn free_head_barrage_step(
    cadence: f32,
    num: f32,
    body_hp: i32,
    body_max_hp: i32,
    body_line_blocked: bool,
) -> f32 {
    let mut ai2 = cadence;
    ai2 += num;
    // W1-6: the /1.25 and /1.5 tiers compare in DOUBLE (`:31736-31743`);
    // the /2../6 tiers below stay INTEGER (`:31744-31763`).
    let (life, max) = (body_hp as f64, body_max_hp as f64);
    if life < max / 1.25 {
        ai2 += num;
    }
    if life < max / 1.5 {
        ai2 += num;
    }
    if body_hp < body_max_hp / 2 {
        ai2 += num;
    }
    if body_hp < body_max_hp / 3 {
        ai2 += num;
    }
    if body_hp < body_max_hp / 4 {
        ai2 += num;
    }
    if body_hp < body_max_hp / 5 {
        ai2 += num;
    }
    if body_hp < body_max_hp / 6 {
        ai2 += num;
    }
    if body_line_blocked {
        ai2 += num * 10.0;
    }
    ai2
}

/// The free head's per-beam damage/speed tiers (`NPC.cs:31788-31824`):
/// the base 24 dmg / 11 speed, +1 dmg / +0.25 speed at each of the BODY's
/// 50/40/30/20/10 % thresholds; while the body's line is blocked
/// (`flag55`) the damage truncates `(int)(dmg * 1.5)` and the speed
/// `*= 2.5` (`:31818-31824`).
pub fn free_head_beam_tier(body_hp: i32, body_max_hp: i32, body_line_blocked: bool) -> (i32, f32) {
    let mut dmg = 24;
    let mut speed = 11.0f32;
    // W1-6: the C# tier compares are DOUBLE (`:31791-31815`,
    // `(double)life < (double)lifeMax * 0.5` …) — f64 here, not f32.
    let (life, max) = (body_hp as f64, body_max_hp as f64);
    for threshold in [0.5, 0.4, 0.3, 0.2, 0.1] {
        if life < max * threshold {
            dmg += 1;
            speed += 0.25;
        }
    }
    if body_line_blocked {
        // `:31820`: `(int)((double)num773 * 1.5)` — the double multiply.
        dmg = (dmg as f64 * 1.5) as i32;
        speed *= 2.5;
    }
    (dmg, speed)
}

/// The attached head's fireball cadence step (`NPC.cs:31437-31448`
/// phase 0 / `:31487-31496` phase 1): phase 0 is `1` base plus the
/// balance extras — `2 * (num - 1) / 3` inside the mouth window
/// (`ai[1] < 20 || > 280`), `(num - 1) / 2` outside; phase 1 is
/// `num688 = (num + 3) / 4` with the extra adds at the OWN 40 % / 20 %
/// life tiers. The v1 ran a flat +1/+2/+3 without the balance factor.
/// R23 G2: the C# adds each tier to `ai[1]` SEQUENTIALLY (`ai[1]++` then
/// one `ai[1] += ...` per tier, each a rounded f32 add) — the fn takes
/// the cadence accumulator and returns it updated, NOT a pre-summed delta.
pub fn head_fireball_step(
    cadence: f32,
    num: f32,
    phase1: bool,
    mouth_open: bool,
    hp: i32,
    max_hp: i32,
) -> f32 {
    if phase1 {
        let num688 = (num + 3.0) / 4.0;
        let mut ai1 = cadence;
        ai1 += num688;
        if (hp as f64) < (max_hp as f64) * 0.4 {
            ai1 += num688;
        }
        if (hp as f64) < (max_hp as f64) * 0.2 {
            ai1 += num688;
        }
        ai1
    } else {
        let mut ai1 = cadence;
        ai1 += 1.0;
        if mouth_open {
            ai1 += 2.0 * (num - 1.0) / 3.0;
        } else {
            ai1 += (num - 1.0) / 2.0;
        }
        ai1
    }
}

/// The attached head's beam cadence step (`NPC.cs:31524-31540`):
/// `num688 = (num + 3) / 4` base with the extra adds at the OWN
/// `lifeMax / 3`, `/ 4`, `/ 5` INTEGER tiers and the flat `+4` while
/// the head cannot hit the player. The v1 hardcoded the base 1.
/// R23 G2: the tiers land on `ai[2]` SEQUENTIALLY — the fn takes the
/// cadence accumulator and returns it updated.
pub fn head_beam_step(cadence: f32, num: f32, hp: i32, max_hp: i32, head_line_blocked: bool) -> f32 {
    let num688 = (num + 3.0) / 4.0;
    let mut ai2 = cadence;
    ai2 += num688;
    if hp < max_hp / 3 {
        ai2 += num688;
    }
    if hp < max_hp / 4 {
        ai2 += num688;
    }
    if hp < max_hp / 5 {
        ai2 += num688;
    }
    if head_line_blocked {
        ai2 += 4.0;
    }
    ai2
}

/// The fist's state-3 free-flight hover (`NPC.cs:19508-19553`): the
/// desired velocity aims at the player's centre normalised to 12; each
/// axis steps toward it by 0.4 with the TRIPLE add on a sign cross
/// (`num10 * 2f` extra). No writer of `ai[0] = 3` exists in this
/// decompilation for 247/248 — the arm is reachable only by an external
/// write; the port ports it for completeness (ANALYSIS S1-D-3).
pub fn fist_hover_velocity(
    vx: f32,
    vy: f32,
    cx: f32,
    cy: f32,
    pcx: f32,
    pcy: f32,
) -> (f32, f32) {
    let mut dx = pcx - cx;
    let mut dy = pcy - cy;
    let r = 12.0 / (dx * dx + dy * dy).sqrt();
    dx *= r;
    dy *= r;
    let mut vx = vx;
    let mut vy = vy;
    if vx < dx {
        vx += 0.4;
        if vx < 0.0 && dx > 0.0 {
            vx += 0.4 * 2.0;
        }
    } else if vx > dx {
        vx -= 0.4;
        if vx > 0.0 && dx < 0.0 {
            vx -= 0.4 * 2.0;
        }
    }
    if vy < dy {
        vy += 0.4;
        if vy < 0.0 && dy > 0.0 {
            vy += 0.4 * 2.0;
        }
    } else if vy > dy {
        vy -= 0.4;
        if vy > 0.0 && dy < 0.0 {
            vy -= 0.4 * 2.0;
        }
    }
    (vx, vy)
}

/// The DRY half of `NPC.UpdateNPC_UpdateGravity` (`NPC.cs:92182-92193`):
/// the base `NPC.gravity = 0.3` scaled by the depth factor
/// `clamp((y/16 - (60 + 10 * (maxTilesX/4200)^2)) / (worldSurface / 6),
/// 0.25, 1)`; the fall cap is `maxFallSpeed = 10`. The wet/honey/shimmer
/// overrides (`:92194-92211`) and the per-type rows (`:92138-92181`) live
/// in `Npc::apply_depth_gravity`, which reads the now-carried
/// `Npc.wet`/`honey_wet`/`shimmer_wet`. The v1 golem body never fell.
pub fn body_gravity(y: f32, max_tiles_x: i32, world_surface: f64) -> f32 {
    let num = max_tiles_x as f32 / 4200.0;
    let mut num2 = ((y / 16.0 - (60.0 + 10.0 * (num * num))) as f64 / (world_surface / 6.0)) as f32;
    if num2 < 0.25 {
        num2 = 0.25;
    }
    if num2 > 1.0 {
        num2 = 1.0;
    }
    0.3 * num2
}

/// The attached head's eye-beam trigger (`NPC.cs:31541`):
/// `ai[2] > 60 + Main.rand.Next(600)`. The v1 folded this to a flat 300
/// average; the draw is restored (one `Next(600)` per trigger check —
/// the C# evaluates the right side EVERY tick while phase 1 runs).
pub fn head_beam_trigger(rng: &mut UnifiedRandom) -> f32 {
    (60 + rng.next_max(600)) as f32
}

/// The free head's barrage trigger (`NPC.cs:31773`):
/// `ai[2] > 100 + Main.rand.Next(4800)` — one draw per tick, every tick.
/// The v1 folded this to a flat 1500 average.
pub fn free_head_barrage_trigger(rng: &mut UnifiedRandom) -> f32 {
    (100 + rng.next_max(4800)) as f32
}

/// The blocked-line lead on the free head's beams (`NPC.cs:31822-31823`):
/// `target += player.velocity.X * Main.rand.NextFloat() * 50` then the Y
/// with a SECOND `NextFloat` — two draws per beam, X before Y, only while
/// `flag54`. Returns the (x, y) lead offsets.
pub fn free_head_blocked_lead(
    player_vx: f32,
    player_vy: f32,
    rng: &mut UnifiedRandom,
) -> (f32, f32) {
    let lx = player_vx * rng.next_float() * 50.0;
    let ly = player_vy * rng.next_float() * 50.0;
    (lx, ly)
}

/// W4-d52 — the body's dead-part smoke (`NPC.cs:19638-19676`, sites
/// 19642/19649 left, 19660/19667 right): while the part is DEAD and
/// `!getGoodWorld` (`:19638`; the gate is read from `world.seeds` here —
/// an FTW world emits nothing), one
/// type-31 puff per tick at `(Center.X + dx*scale, Center.Y - 9)`, 8x8,
/// alpha 100; the post-spawn draws (`Next(100)` alpha, `Next(10)` vy,
/// `Next(10)` fadeIn) ride the caller's stream AFTER the pool's own
/// rolls, then the `Next(10) == 0` gate opens the type-6 ember whose
/// `Next(20) != 0` arm writes noGravity + `Next(10)` scale + vy--.
/// All writes land on whatever slot `NewDust` returned — the sentinel
/// included (the C#'s `Main.dust[num2]` shape).
pub fn dead_part_smoke(
    dx: f32,
    center: (f32, f32),
    scale: f32,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    use tr_core::particles::Color;
    // `:19638` — the C# wraps BOTH dead-part emitters in `if (!Main.getGoodWorld)`.
    if world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY) {
        return;
    }
    let pos = glam::Vec2::new(center.0 + dx * scale, center.1 - 9.0);
    // `:19642` / `:19660` — the type-31 smoke.
    let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, 31, 0.0, 0.0, 100, Color::default(), 1.0);
    {
        let d = dust.slot_mut(idx);
        // `:19643-19646` — alpha += Next(100), velocity *= 0.2,
        // vy -= 0.5 + Next(10)*0.1, fadeIn = 0.5 + Next(10)*0.1.
        d.alpha += rng.next_max(100);
        d.velocity *= 0.2;
        d.velocity.y -= 0.5 + rng.next_max(10) as f32 * 0.1;
        d.fade_in = 0.5 + rng.next_max(10) as f32 * 0.1;
    }
    // `:19647` / `:19665` — the 1-in-10 ember gate.
    if rng.next_max(10) == 0 {
        // `:19649` / `:19667` — the type-6 ember, default args.
        let idx =
            dust.new_dust(rng, ctx, world, pos, 8, 8, 6, 0.0, 0.0, 0, Color::default(), 1.0);
        // `:19650` / `:19668` — the 19-in-20 lift arm.
        if rng.next_max(20) != 0 {
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.scale *= 1.0 + rng.next_max(10) as f32 * 0.1;
            d.velocity.y -= 1.0;
        }
    }
}

/// W4-d52 — `Utils.NextVector2Circular` (`Utils.cs:1293-1296`): the unit
/// draw (one `NextFloat`, `ToRotationVector2`'s double cos/sin) THEN a
/// second `NextFloat` radius scale (the `npc_ai_empress` port's shape).
fn next_vector2_circular(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> (f32, f32) {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    let r = rng.next_float();
    (
        (angle as f64).cos() as f32 * half_w * r,
        (angle as f64).sin() as f32 * half_h * r,
    )
}

/// W4-d52 — the fist's wind-up charge dust (`NPC.cs:19388-19401`, site
/// 19393): while `ai[1] <= 15`, one `NewDustPerfect(Center + v4 + v3 +
/// v5, 228, v4)` per tick — v3 = Circular(80, 80), v4 = v3 * -0.05,
/// v5 = Circular(20, 20) (the draw order: v3's two floats, then v5's
/// two, then the pool's own rolls). fadeIn 1.5, scale 0.5, noGravity;
/// the getGoodWorld noLight arm (`:19396-19399`) is read from
/// `world.seeds` here.
pub fn fist_windup_dust(
    center: (f32, f32),
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    let (v3x, v3y) = next_vector2_circular(rng, 80.0, 80.0);
    let (v4x, v4y) = (v3x * -1.0 * 0.05, v3y * -1.0 * 0.05);
    let (v5x, v5y) = next_vector2_circular(rng, 20.0, 20.0);
    let pos = glam::Vec2::new(center.0 + v4x + v3x + v5x, center.1 + v4y + v3y + v5y);
    let idx = dust.new_dust_perfect(
        rng,
        ctx,
        world,
        pos,
        228,
        Some(glam::Vec2::new(v4x, v4y)),
        0,
        tr_core::particles::Color::default(),
        1.0,
    );
    // `:19394-19400` — the post-spawn writes (sentinel included).
    let d = dust.slot_mut(idx);
    d.fade_in = 1.5;
    d.scale = 0.5;
    // `:19396-19399` — `if (Main.getGoodWorld) dust.noLight = true;`
    if world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY) {
        d.no_light = true;
    }
    d.no_gravity = true;
}

/// W4-d52 — the fist's dash trail (`NPC.cs:19467-19472`, site 19471):
/// the `Next(2) == 0` gate EVERY dash tick (the draw runs even when the
/// gate fails), then v7 = velocity * 0.5, v8 = Circular(20, 20),
/// `NewDustPerfect(Center + v7 + v8, 306, v7, 0, Main.OurFavoriteColor)`
/// with scale 2. `OurFavoriteColor = (255, 231, 69)` (`Main.cs:892`).
pub fn fist_dash_dust(
    center: (f32, f32),
    velocity: (f32, f32),
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    // `:19467` — the gate draw, unconditional.
    if rng.next_max(2) != 0 {
        return;
    }
    let (v7x, v7y) = (velocity.0 * 0.5, velocity.1 * 0.5);
    let (v8x, v8y) = next_vector2_circular(rng, 20.0, 20.0);
    let pos = glam::Vec2::new(center.0 + v7x + v8x, center.1 + v7y + v8y);
    let idx = dust.new_dust_perfect(
        rng,
        ctx,
        world,
        pos,
        306,
        Some(glam::Vec2::new(v7x, v7y)),
        0,
        tr_core::particles::Color::new(255, 231, 69, 255),
        1.0,
    );
    // `:19471` — `.scale = 2f` (sentinel included).
    dust.slot_mut(idx).scale = 2.0;
}

/// W4-d52 — the body's slam-landing dust + gore row (`NPC.cs:19759-19770`,
/// site 19765): for `l` from `(int)x - 20` to `(int)x + width + 40` step
/// 20, four type-31 puffs at `(x - 20, y + height)`, box `(width + 20, 4)`,
/// alpha 100 scale 1.5, each `velocity *= 0.2`; then one gore at
/// `(l - 20, y + height - 8)` whose TYPE argument draws `Next(61, 64)` and
/// whose `GorePool::new_gore` body draws the velocity kicks
/// (`Gore.cs:1401-1402`: Y `Next(10,31)` then X `Next(-20,21)`), then
/// `velocity *= 0.4f` (`:19769`). Types 61-63 are `SafeGore`, so the
/// ChildSafety arm draws nothing.
pub fn body_landing_burst(
    x: f32,
    y: f32,
    width: i32,
    height: f32,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    gore: &mut tr_core::gore::GorePool,
    world: &World,
) {
    use tr_core::particles::Color;
    let pos = glam::Vec2::new(x - 20.0, y + height);
    let mut l = x as i32 - 20;
    while l < x as i32 + width + 40 {
        // `:19763-19767` — the four type-31 puffs.
        for _ in 0..4 {
            let idx = dust.new_dust(
                rng, ctx, world, pos, width + 20, 4, 31, 0.0, 0.0, 100, Color::default(), 1.5,
            );
            dust.slot_mut(idx).velocity *= 0.2;
        }
        // `:19768-19769` — the gore: the type argument draw, then
        // `NewGore`'s two velocity kicks inside `new_gore` (`Gore.cs:1401-1402`),
        // then the C# `Main.gore[num6].velocity *= 0.4f`.
        let gore_type = rng.next_range(61, 64);
        let idx = gore.new_gore(
            rng,
            world,
            glam::Vec2::new(l as f32 - 20.0, y + height - 8.0),
            glam::Vec2::ZERO,
            gore_type,
            1.0,
        );
        gore.slot_mut(idx).velocity *= 0.4;
        l += 20;
    }
}

/// W4-e2 — sites 31844/31849: the free head's two type-228 emitters
/// (`NPC.cs:31840-31856`), the arm's LAST block before the caller's
/// integration, gated `!Main.getGoodWorld` (`:31840`) — the gate is read
/// from `world.seeds` here, so an FTW world skips the whole block.
/// Draw order per emitter (C# argument evaluation, then internals):
/// 1. `num734 = Next(2)*2 - 1`; the first `NewDustPerfect` at
///    `Bottom + (num734*22*scale, -22*scale)` with velocity
///    `(π/2 - π/2*num734 + NextFloatDirection()*π/4).ToRotationVector2()
///    * (2 + NextFloat())`; post: `velocity += base.velocity`, noGravity.
/// 2. The second at `Bottom + (NextFloatDirection()*6*scale,
///    (NextFloat()*-4 - 8)*scale)`, velocity `UnitY * (2 + NextFloat())`;
///    post: fadeIn 0, `scale = 0.7 + NextFloat()*0.5`, noGravity,
///    `velocity += base.velocity`. `NewDustPerfect` is the 0×0-box
///    spawn whose position/velocity the caller overwrites
///    (`Dust.cs:54-63` — the pool's sentinel writes included).
pub fn free_head_dust(
    bottom: (f32, f32),
    scale: f32,
    vel: (f32, f32),
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &tr_core::World,
) {
    use tr_core::particles::Color;
    // `:31840` — the C# wraps BOTH emitters in `if (!Main.getGoodWorld)`;
    // on an FTW world the block draws nothing.
    if world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY) {
        return;
    }
    let num734 = (rng.next_max(2) * 2 - 1) as f32;
    let ang = std::f32::consts::FRAC_PI_2
        - std::f32::consts::FRAC_PI_2 * num734
        + rng.next_float_direction() * (std::f32::consts::PI / 4.0);
    let sp = 2.0 + rng.next_float();
    let idx = dust.new_dust_perfect(
        rng, ctx, world,
        glam::Vec2::new(bottom.0 + num734 * 22.0 * scale, bottom.1 - 22.0 * scale),
        228,
        // `:31845` — `ToRotationVector2` runs `Math.Cos`/`Math.Sin` in
        // DOUBLE then casts to float (`Utils.cs:1733-1736`); `ang` stays
        // f32 (the C# angle arithmetic is float).
        Some(glam::Vec2::new(
            (ang as f64).cos() as f32 * sp,
            (ang as f64).sin() as f32 * sp,
        )),
        0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.velocity += glam::Vec2::new(vel.0, vel.1);
    d.no_gravity = true;
    let ox = rng.next_float_direction() * 6.0 * scale;
    let oy = (rng.next_float() * -4.0 - 8.0) * scale;
    let sy = 2.0 + rng.next_float();
    let idx = dust.new_dust_perfect(
        rng, ctx, world,
        glam::Vec2::new(bottom.0 + ox, bottom.1 + oy),
        228,
        Some(glam::Vec2::new(0.0, sy)),
        0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.fade_in = 0.0;
    d.scale = 0.7 + rng.next_float() * 0.5;
    d.no_gravity = true;
    d.velocity += glam::Vec2::new(vel.0, vel.1);
}

#[cfg(test)]
mod tests {
    //! Witness tests — WRITTEN, NOT RUN (the S1-D-3 golem round ran in
    //! code-only mode: no cargo/rustc invocation). Each pins one cited
    //! block against hand-computed C# values.
    use super::*;

    #[test]
    fn s1_d_3_golem_the_enrage_gate_doubles_outside_the_temple() {
        // `NPC.cs:19564-19567`: outside BOTH zones -> x2 even below the
        // surface; inside the temple (or the jungle) below the surface
        // -> the solo 1; above the surface -> x2 even in the temple.
        assert_eq!(
            enrage_balance(SOLO_BALANCE, false, 2.0, false, false, 1600.0, 800.0),
            2.0
        );
        assert_eq!(
            enrage_balance(SOLO_BALANCE, false, 2.0, true, false, 1600.0, 800.0),
            1.0
        );
        assert_eq!(
            enrage_balance(SOLO_BALANCE, false, 2.0, false, true, 1600.0, 800.0),
            1.0
        );
        assert_eq!(
            enrage_balance(SOLO_BALANCE, false, 2.0, true, true, 700.0, 800.0),
            2.0
        );
        // The getGood bonuses: +2 body (`:19562`), +3 parts (`:31394`).
        assert_eq!(
            enrage_balance(SOLO_BALANCE, true, 2.0, true, false, 1600.0, 800.0),
            3.0
        );
        assert_eq!(
            enrage_balance(SOLO_BALANCE, true, 3.0, true, false, 1600.0, 800.0),
            4.0
        );
    }

    /// A02-0056 (`NPC.cs:19282` / `:19559` / `:31391` / `:31619`,
    /// `GetMyBalance` `:18530-18538`): the enrage base is the spawn-time
    /// player-count balance, NOT a pinned solo 1. Two players -> 1.35,
    /// three -> 1.9166667; the outside-temple x2 and the FTW bonuses
    /// stack on top of that base.
    #[test]
    fn a02_0056_golem_enrage_balance_uses_my_balance() {
        assert_eq!(my_balance(0), 1.0);
        assert_eq!(my_balance(1), 1.0);
        let two = my_balance(2);
        assert_eq!(two, 1.350000023841858f32);
        let three = my_balance(3);
        assert_eq!(three, 1.9166667461395264f32);
        // Matches the shared ladder (`npc_scaling::get_my_balance_for`).
        assert_eq!(two, crate::npc_scaling::get_my_balance_for(2));
        // In the temple below the surface: the raw balance.
        assert_eq!(enrage_balance(two, false, 2.0, true, false, 1600.0, 800.0), two);
        // Out of both zones: the balance doubles.
        assert_eq!(
            enrage_balance(two, false, 2.0, false, false, 1600.0, 800.0),
            two * 2.0
        );
        // FTW part bonus lands before the x2: (two + 3) * 2.
        assert_eq!(
            enrage_balance(two, true, 3.0, false, false, 1600.0, 800.0),
            (two + 3.0) * 2.0
        );
        // Solo stays the old 1 base.
        assert_eq!(
            enrage_balance(my_balance(1), true, 3.0, true, false, 1600.0, 800.0),
            4.0
        );
    }

    #[test]
    fn s1_d_3_golem_the_charge_ladder_counts_the_dead_parts() {
        // `NPC.cs:19694-19726`: full hp, all parts alive, windup positive
        // -> the bare 1. All three parts dead -> 1 + 2 + 2 + 2 = 7.
        assert_eq!(body_charge_rate(true, true, true, true, 15000, 15000, 1.0, false), 1.0);
        assert_eq!(body_charge_rate(true, false, false, false, 15000, 15000, 1.0, false), 7.0);
        // Damaged under a third: 7 + 1 + 4 + 8 = 20, x2 enraged = 40.
        assert_eq!(body_charge_rate(true, false, false, false, 4000, 15000, 2.0, false), 40.0);
        // The windup at/below zero keeps the base 1 (`ai[1] > 0f` gate).
        assert_eq!(body_charge_rate(false, false, false, false, 4000, 15000, 2.0, false), 1.0);
        // The getGood +100 lands AFTER the num multiply (`:19722-19725`).
        assert_eq!(body_charge_rate(true, true, true, true, 15000, 15000, 2.0, true), 102.0);
    }

    #[test]
    fn s1_d_3_golem_the_slam_launch_scales_with_the_balance() {
        // `NPC.cs:19737-19749`: healthy -12.1; damaged solo
        // -12.1 * 10 / 10 = -12.1; enraged -12.1 * 11 / 10 = -13.31;
        // the -19.1 floor binds at num >= ~6.78.
        assert_eq!(body_slam_vy(15000, 15000, 2.0), -12.1);
        assert!((body_slam_vy(100, 15000, 1.0) - -12.1).abs() < 1e-4);
        assert!((body_slam_vy(100, 15000, 2.0) - -13.31).abs() < 1e-3);
        assert_eq!(body_slam_vy(100, 15000, 20.0), -19.1);
    }

    #[test]
    fn s1_d_3_golem_the_flight_caps_take_the_balance_factor() {
        // `NPC.cs:19780` / `:19793-19806`: solo sink 0.2, enraged 0.3;
        // the healthy solo cap 3, the damaged-under-quarter enraged cap
        // (3+1+1+1) * 3 / 2 = 9.
        assert!((body_flight_sink(1.0) - 0.2).abs() < 1e-6);
        assert!((body_flight_sink(2.0) - 0.3).abs() < 1e-6);
        assert_eq!(body_flight_cap(15000, 15000, 1.0), 3.0);
        assert_eq!(body_flight_cap(100, 15000, 2.0), 9.0);
    }

    #[test]
    fn s1_d_3_golem_the_head_tether_snaps_inside_the_hundred() {
        // `NPC.cs:31406-31425`: the target is body - (3, 57). A head 50 px
        // left of the target snaps with the raw delta and rotation 0.
        let (vx, vy, rot) = head_tether_velocity(1547.0, 1543.0, 1600.0, 1600.0, 1.0);
        assert!((vx - 50.0).abs() < 1e-4);
        assert!((vy - 0.0).abs() < 1e-4);
        assert_eq!(rot, 0.0);
        // 300 px out: the velocity normalises to 100, rotation vx * 0.1.
        let (vx2, _, rot2) = head_tether_velocity(1297.0, 1543.0, 1600.0, 1600.0, 1.0);
        assert!((vx2 - 100.0).abs() < 1e-3);
        assert!((rot2 - 10.0).abs() < 1e-3);
    }

    #[test]
    fn s1_d_3_golem_the_fist_anchor_folds_the_full_body_velocity() {
        // `NPC.cs:19307-19308`: Center + velocity + (0, -9), X -84 (247)
        // or +78 (248). The v1 dropped the velocity.Y term.
        let (lx, ly) = fist_anchor(1600.0, 1600.0, 4.0, -12.1, true, 1.0);
        assert!((lx - (1600.0 + 4.0 - 84.0)).abs() < 1e-4);
        assert!((ly - (1600.0 - 12.1 - 9.0)).abs() < 1e-4);
        let (rx, _) = fist_anchor(1600.0, 1600.0, 4.0, -12.1, false, 1.0);
        assert!((rx - (1600.0 + 4.0 + 78.0)).abs() < 1e-4);
    }

    #[test]
    fn s1_d_3_golem_the_fist_speeds_take_the_balance_factor() {
        // `NPC.cs:19314-19331` / `:19340-19353` / `:19410-19427`: solo
        // (num 1) the factor (1+3)/4 = 1 keeps the v1 numbers; the
        // enraged num 2 scales by 5/4 and the caps still bind.
        assert_eq!(fist_follow_speed(10000, 10000, false, 1.0), 14.0);
        assert_eq!(fist_follow_speed(10000, 10000, true, 1.0), 22.0);
        assert!((fist_follow_speed(10000, 10000, true, 2.0) - 27.5).abs() < 1e-4);
        assert_eq!(fist_follow_speed(100, 10000, true, 20.0), 32.0);
        assert_eq!(fist_contact_step(0.0, 10000, 10000, true, 1.0), 11.0);
        assert_eq!(fist_contact_step(0.0, 10000, 10000, true, 2.0), 22.0);
        assert_eq!(fist_dash_speed(10000, 10000, true, 1.0), 22.0);
        assert!((fist_dash_speed(10000, 10000, true, 2.0) - 27.5).abs() < 1e-4);
        assert_eq!(fist_dash_speed(100, 10000, true, 20.0), 48.0);
    }

    #[test]
    fn s1_d_3_golem_the_free_head_hover_converges_with_the_sign_double() {
        // `NPC.cs:31643-31683`: the desired velocity is 7 toward
        // (player - (0, 300)). Standing still directly under the target
        // column: dx 0, dy -7 -> vy steps -0.05; a sign cross doubles.
        let (vx, vy) = free_head_hover_velocity(0.0, 0.0, 1600.0, 1600.0, 1600.0, 1600.0);
        assert_eq!(vx, 0.0);
        assert!((vy - -0.05).abs() < 1e-6);
        // Moving down (+0.02) while the aim is up: -0.05 once = -0.03 —
        // the sign-cross double fires only while vy is STILL positive
        // after the step (`:31676-31682`), and 0.02 - 0.05 already crossed.
        let (_, vy2) = free_head_hover_velocity(0.0, 0.02, 1600.0, 1600.0, 1600.0, 1600.0);
        assert!((vy2 - -0.03).abs() < 1e-6);
        // The true sign-cross double: +0.08 - 0.05 = +0.03 still > 0
        // while the aim is negative -> the extra -0.05 lands (-0.02).
        let (_, vy3) = free_head_hover_velocity(0.0, 0.08, 1600.0, 1600.0, 1600.0, 1600.0);
        assert!((vy3 - -0.02).abs() < 1e-6);
    }

    #[test]
    fn s1_d_3_golem_the_free_head_cadence_ladders() {
        // `NPC.cs:31684-31701`: solo step (1+4)/5 = 1; the full body adds
        // nothing; a body under 10 % adds all four -> 5. R23 G2: the fns
        // take the cadence accumulator (0 here = the per-tick delta).
        assert_eq!(free_head_fireball_step(0.0, 1.0, 15000, 15000), 1.0);
        assert_eq!(free_head_fireball_step(0.0, 1.0, 1000, 15000), 5.0);
        // Under 60 % only: 1 + 0.8 tier + 0.6 tier? 8000 < 12000 yes,
        // 8000 < 9000 yes, < 3000 no -> 3.
        assert_eq!(free_head_fireball_step(0.0, 1.0, 8000, 15000), 3.0);
        // `NPC.cs:31734-31772`: the barrage's seven tiers; a body at
        // 1/7 of max passes /1.25, /1.5, /2, /3, /4, /5, /6 -> 8; the
        // blocked line adds 10 -> 18.
        assert_eq!(free_head_barrage_step(0.0, 1.0, 15000, 15000, false), 1.0);
        assert_eq!(free_head_barrage_step(0.0, 1.0, 2000, 15000, false), 8.0);
        assert_eq!(free_head_barrage_step(0.0, 1.0, 2000, 15000, true), 18.0);
    }

    #[test]
    fn s1_d_3_golem_the_beam_tiers_and_the_blocked_escalation() {
        // `NPC.cs:31788-31824`: the full body 24/11; under 10 % 29/12.25;
        // blocked truncates (int)(24 * 1.5) = 36 and 11 * 2.5 = 27.5.
        assert_eq!(free_head_beam_tier(15000, 15000, false), (24, 11.0));
        assert_eq!(free_head_beam_tier(1000, 15000, false), (29, 12.25));
        assert_eq!(free_head_beam_tier(15000, 15000, true), (36, 27.5));
    }

    #[test]
    fn s1_d_3_golem_the_head_cadences_take_the_balance_factor() {
        // `NPC.cs:31437-31448` / `:31487-31496`: solo num 1 keeps the
        // v1's flat +1 (phase 0) and the (1+3)/4 = 1 base (phase 1);
        // enraged num 2 adds 2/3 mouth-open, 1/2 closed (phase 0) and
        // 5/4 per tier (phase 1). R23 G2: cadence accumulator (0 = delta).
        assert_eq!(head_fireball_step(0.0, 1.0, false, true, 25000, 25000), 1.0);
        assert!((head_fireball_step(0.0, 2.0, false, true, 25000, 25000) - (1.0 + 2.0 / 3.0)).abs() < 1e-5);
        assert_eq!(head_fireball_step(0.0, 2.0, false, false, 25000, 25000), 1.5);
        assert_eq!(head_fireball_step(0.0, 2.0, true, false, 25000, 25000), 1.25);
        // The under-20% head adds both tiers: 3 * 1.25 = 3.75.
        assert_eq!(head_fireball_step(0.0, 2.0, true, false, 4000, 25000), 3.75);
        // `NPC.cs:31524-31540`: solo under a fifth + blocked -> 1*4 + 4.
        assert_eq!(head_beam_step(0.0, 1.0, 4000, 25000, true), 8.0);
        assert_eq!(head_beam_step(0.0, 2.0, 25000, 25000, false), 1.25);
    }

    #[test]
    fn s1_d_3_golem_the_fist_hover_triples_the_sign_cross() {
        // `NPC.cs:19508-19552`: the 12-speed aim, the 0.4 step, the
        // TRIPLE add on a sign cross (0.4 + 0.8).
        let (vx, _) = fist_hover_velocity(0.0, 0.0, 1600.0, 1600.0, 1600.0, 1600.0);
        assert_eq!(vx, 0.0); // dx == 0, vx == 0: neither branch runs.
        let (vx2, _) = fist_hover_velocity(-0.1, 0.0, 1600.0, 1600.0, 2600.0, 1600.0);
        // aim dx = 12; -0.1 + 0.4 = 0.3 stays > 0 -> no extra add.
        assert!((vx2 - 0.3).abs() < 1e-5);
        let (vx3, _) = fist_hover_velocity(-0.5, 0.0, 1600.0, 1600.0, 2600.0, 1600.0);
        // -0.5 + 0.4 = -0.1 < 0 while aim > 0 -> +0.8 more = 0.7.
        assert!((vx3 - 0.7).abs() < 1e-5);
    }

    #[test]
    fn s1_d_3_golem_the_body_gravity_depth_factor() {
        // `NPC.cs:92182-92193`: maxTilesX 4200 -> num 1 -> the offset 70;
        // worldSurface 600 -> divisor 100. y/16 = 70 -> factor 0.25
        // (the floor), y/16 = 170 -> 1.0 (the cap), midway 120 -> 0.5.
        assert_eq!(body_gravity(70.0 * 16.0, 4200, 600.0), 0.3 * 0.25);
        assert_eq!(body_gravity(170.0 * 16.0, 4200, 600.0), 0.3);
        assert!((body_gravity(120.0 * 16.0, 4200, 600.0) - 0.15).abs() < 1e-6);
    }

    #[test]
    fn s1_d_3_golem_the_rng_triggers_draw_once_per_check() {
        // `NPC.cs:31541` / `:31773`: the triggers are 60 + Next(600) and
        // 100 + Next(4800) — one draw per check on the caller's stream.
        // Pin the exact drawn values against a mirror stream (a flat fold
        // inside the range is not the rolled value) and pin the stream
        // advance with `peek()`.
        let mut rng = UnifiedRandom::new(12345);
        let mut mirror = UnifiedRandom::new(12345);
        let a = head_beam_trigger(&mut rng);
        let want_a = (60 + mirror.next_max(600)) as f32;
        assert_eq!(a, want_a, "60 + Next(600)");
        assert_eq!(
            rng.peek(),
            mirror.peek(),
            "the head-beam trigger draw advanced the stream"
        );
        assert!((60.0..660.0).contains(&a));
        let b = free_head_barrage_trigger(&mut rng);
        let want_b = (100 + mirror.next_max(4800)) as f32;
        assert_eq!(b, want_b, "100 + Next(4800)");
        assert_eq!(
            rng.peek(),
            mirror.peek(),
            "the barrage trigger draw advanced the stream"
        );
        assert!((100.0..4900.0).contains(&b));
        // The blocked lead draws X then Y (`NPC.cs:31822-31823`): with a
        // zero player velocity the offsets are zero but the two draws still
        // land, and a non-zero velocity carries both drawn fractions.
        let (lx, ly) = free_head_blocked_lead(0.0, 0.0, &mut rng);
        assert_eq!((lx, ly), (0.0, 0.0));
        let _ = (mirror.next_float(), mirror.next_float());
        assert_eq!(
            rng.peek(),
            mirror.peek(),
            "zero-velocity lead still consumes both draws"
        );
        let want_lx2 = 10.0f32 * mirror.next_float() * 50.0;
        let want_ly2 = 4.0f32 * mirror.next_float() * 50.0;
        let (lx2, ly2) = free_head_blocked_lead(10.0, 4.0, &mut rng);
        assert_eq!((lx2, ly2), (want_lx2, want_ly2));
        assert!((0.0..500.0).contains(&lx2));
        assert!((0.0..200.0).contains(&ly2));
        assert_eq!(
            rng.peek(),
            mirror.peek(),
            "the trigger + lead draws match the mirror stream (no missing/extra draws)"
        );
    }

    #[test]
    fn w1_6_the_free_head_tiers_compare_in_double() {
        // W1-6 (`NPC.cs:31686-31701` / `:31791-31815`): the tier compares
        // are `(double)life < (double)lifeMax * k` — at the family's
        // lifeMax values (15000/16000/25000) every threshold product is
        // exactly representable, so the strict `<` boundaries hold in
        // both widths; these pins catch a regression to a rounded f32
        // product on a future lifeMax where the widths diverge.
        // Fireball: exactly at 80 % (12000 of 15000) the tier does NOT
        // add (strict `<`); one hp below adds it.
        assert_eq!(free_head_fireball_step(0.0, 1.0, 12000, 15000), 1.0);
        assert_eq!(free_head_fireball_step(0.0, 1.0, 11999, 15000), 2.0);
        // Exactly at 10 % (1500 of 15000): the 80/60/20 tiers add, the
        // 10 % tier does not -> 4.
        assert_eq!(free_head_fireball_step(0.0, 1.0, 1500, 15000), 4.0);
        assert_eq!(free_head_fireball_step(0.0, 1.0, 1499, 15000), 5.0);
        // Beam tiers: exactly at 50 % (8000 of 16000) stays 24/11; one
        // below steps to 25/11.25; exactly at 10 % (1600) carries four
        // tiers (50/40/30/20) -> 28/12; one below adds the fifth.
        assert_eq!(free_head_beam_tier(8000, 16000, false), (24, 11.0));
        assert_eq!(free_head_beam_tier(7999, 16000, false), (25, 11.25));
        assert_eq!(free_head_beam_tier(1600, 16000, false), (28, 12.0));
        assert_eq!(free_head_beam_tier(1599, 16000, false), (29, 12.25));
        // The blocked escalation truncates `(int)((double)dmg * 1.5)`
        // (`:31820`): 25 * 1.5 = 37.5 -> 37 (never rounds up).
        assert_eq!(free_head_beam_tier(7999, 16000, true), (37, 28.125));
        // The barrage's DOUBLE /1.25 and /1.5 tiers (`:31736-31743`):
        // exactly at lifeMax/1.25 (12000 of 15000) neither adds; one
        // below adds /1.25 only (12000/1.5 = 10000 boundary is lower);
        // exactly at /1.5 (10000) adds /1.25 only; 9999 adds both. The
        // INTEGER tiers /2../6 (`:31744-31763`) stay integer: at 5000
        // of 15000, /2 = 7500, /3 = 5000 — `5000 < 5000` is false.
        assert_eq!(free_head_barrage_step(0.0, 1.0, 12000, 15000, false), 1.0);
        assert_eq!(free_head_barrage_step(0.0, 1.0, 11999, 15000, false), 2.0);
        assert_eq!(free_head_barrage_step(0.0, 1.0, 10000, 15000, false), 2.0);
        assert_eq!(free_head_barrage_step(0.0, 1.0, 9999, 15000, false), 3.0);
        // 5000 of 15000: /1.25, /1.5, /2 add (3); /3 is the exact
        // integer boundary (no); /4 = 3750, /5 = 3000, /6 = 2500 no.
        assert_eq!(free_head_barrage_step(0.0, 1.0, 5000, 15000, false), 4.0);
        // R23 G2: lifeMax 21000 at the 30 % beam tier — `21000.0f32 *
        // 0.3f32` rounds ABOVE 6300.0, so an f32 compare would take the
        // tier at life == 6300; the C#'s DOUBLE product is exactly 6300
        // and the strict `<` does NOT (`:31801-31805`). One below adds
        // it (50/40/30 -> 27 dmg / 11.75).
        assert_eq!(free_head_beam_tier(6300, 21000, false), (26, 11.5));
        assert_eq!(free_head_beam_tier(6299, 21000, false), (27, 11.75));
    }

    #[test]
    fn r23_g2_the_free_head_ladders_add_per_tier_sequentially() {
        // R23 G2 (`NPC.cs:31684-31701` / `:31734-31772`): the C# adds
        // each tier to ai[1]/ai[2] SEQUENTIALLY — five/eight rounded f32
        // adds, NOT one pre-summed `+=`. At a 2^24 accumulator the f32
        // integer grid turns 2-wide and the two paths diverge:
        // - fireball, solo num 1 (step exactly 1), body under 10 % (all
        //   four tiers): each `16777216 + 1 = 16777217` is a tie that
        //   rounds to EVEN -> stays 16777216, five times (the C# stalls
        //   here too). One pre-summed `+= 5` gives 16777221 -> rounds to
        //   16777220: DIFFERENT.
        // - barrage, num 2 (step exactly 2), body under 1/6 (all seven
        //   tiers): eight `+2` adds are exact on the 2-wide grid ->
        //   16777232; also pins that the accumulator argument is honoured.
        let base = 16_777_216.0f32; // 2^24
        assert_eq!(free_head_fireball_step(base, 1.0, 1000, 15000), base);
        assert_ne!(base + 5.0, base, "the pre-sum diverges at 2^24");
        assert_eq!(
            free_head_barrage_step(base, 2.0, 1000, 15000, false),
            base + 16.0
        );
    }

    // ---- W4-d52 dust witnesses (WRITTEN, NOT RUN — code-only mode) ----

    /// A permissive whole-world ctx (the `update_rng` house pattern): the
    /// pool never culls, so every spawn lands and the draw census matches
    /// the live empty-pool path.
    fn dust_ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    /// One `NewDust` default block on an empty pool under the 50 % band
    /// (`Dust.cs:160-199`): the two position `Next(box-4)` rolls (the box
    /// clamps to >= 5), the velocity `Next(-20,21)` pair, the frame
    /// `Next(3)`, the scale `Next(-20,21)`; then the per-type tweak — the
    /// 6/228 family adds one `Next(-10,6)` (`Dust.cs:221-225`), 31/306
    /// add nothing. ChildSafety is disabled (the pool default).
    fn new_dust_draws(r: &mut UnifiedRandom, dust_type: i32, box_w: i32, box_h: i32) {
        r.next_max(box_w.max(5) - 4);
        r.next_max(box_h.max(5) - 4);
        r.next_range(-20, 21);
        r.next_range(-20, 21);
        r.next_max(3);
        r.next_range(-20, 21);
        if matches!(dust_type, 6 | 228) {
            r.next_range(-10, 6);
        }
    }

    /// `NPC.cs:19638-19656` — the dead-part smoke's full draw census: the
    /// type-31 block, the three post rolls (alpha `Next(100)`, vy
    /// `Next(10)`, fadeIn `Next(10)`), the `Next(10)` ember gate, and on a
    /// pass the type-6 block + the `Next(20)` lift gate + the `Next(10)`
    /// scale roll. The mirror replays 400 calls from one seed; the gate
    /// arms fire ~40 times, exercising both branches.
    #[test]
    fn w4_d52_dead_part_smoke_draws_match_the_oracle() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        for i in 0..400 {
            dead_part_smoke(-80.0, (1600.0, 1600.0), 1.0, &mut rng, &mut dust, &ctx, &w);
            new_dust_draws(&mut probe, 31, 8, 8);
            probe.next_max(100);
            probe.next_max(10);
            probe.next_max(10);
            if probe.next_max(10) == 0 {
                new_dust_draws(&mut probe, 6, 8, 8);
                if probe.next_max(20) != 0 {
                    probe.next_max(10);
                }
            }
            assert_eq!(rng.peek(), probe.peek(), "smoke stream @{i}");
            // The pool drains between calls so the census stays on the
            // empty-pool path (the live pool's pressure bands are the
            // d50 chain's wiring-wave concern).
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
        assert_ne!(rng.peek(), UnifiedRandom::new(52).peek(), "the smoke drew");
    }

    /// `NPC.cs:19643-19646` — the smoke's post-spawn field writes land on
    /// the returned slot: alpha 100 + the `Next(100)` roll, velocity
    /// scaled 0.2 with the vy lift, fadeIn 0.5 + the `Next(10)` roll.
    #[test]
    fn w4_d52_dead_part_smoke_writes_the_puff_fields() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        dead_part_smoke(-80.0, (1600.0, 1600.0), 1.0, &mut rng, &mut dust, &ctx, &w);
        // Replay the block to recover the rolled values.
        let px = 1600.0 - 80.0 + probe.next_max(4) as f32 + 4.0;
        let py = 1600.0 - 9.0 + probe.next_max(4) as f32 + 4.0;
        let vx = probe.next_range(-20, 21) as f32 * 0.1;
        let vy = probe.next_range(-20, 21) as f32 * 0.1;
        let _frame = probe.next_max(3);
        let scale = 1.0 + probe.next_range(-20, 21) as f32 * 0.01;
        let alpha_roll = probe.next_max(100);
        let vy_roll = probe.next_max(10);
        let fade_roll = probe.next_max(10);
        let d = dust.slot(0);
        assert!(d.active);
        assert_eq!(d.dust_type, 31);
        assert_eq!((d.position.x, d.position.y), (px, py));
        assert_eq!(d.alpha, 100 + alpha_roll);
        assert!((d.velocity.x - vx * 0.2).abs() < 1e-6);
        assert!((d.velocity.y - (vy * 0.2 - 0.5 - vy_roll as f32 * 0.1)).abs() < 1e-5);
        assert!((d.fade_in - (0.5 + fade_roll as f32 * 0.1)).abs() < 1e-6);
        assert!((d.scale - scale).abs() < 1e-6);
    }

    /// `NPC.cs:19388-19401` — the wind-up's draw census: Circular(80,80)'s
    /// two `NextFloat`s, Circular(20,20)'s two, then the 0x0-box
    /// `NewDustPerfect` block (clamped 5x5) + the 228 tweak's
    /// `Next(-10,6)`; the post writes are field-only (fadeIn 1.5, scale
    /// 0.5, noGravity). The position is Centre + v4 + v3 + v5 with
    /// v4 = v3 * -0.05.
    #[test]
    fn w4_d52_fist_windup_dust_draws_and_fields() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        fist_windup_dust((1600.0, 1600.0), &mut rng, &mut dust, &ctx, &w);
        let circ = |r: &mut UnifiedRandom, half: f32| {
            let a = std::f32::consts::PI * 2.0 * r.next_float();
            let rad = r.next_float();
            ((a as f64).cos() as f32 * half * rad, (a as f64).sin() as f32 * half * rad)
        };
        let (v3x, v3y) = circ(&mut probe, 80.0);
        let (v5x, v5y) = circ(&mut probe, 20.0);
        new_dust_draws(&mut probe, 228, 0, 0);
        assert_eq!(rng.peek(), probe.peek(), "wind-up stream");
        let d = dust.slot(0);
        assert!(d.active);
        assert_eq!(d.dust_type, 228);
        let ex = 1600.0 + v3x * -0.05 + v3x + v5x;
        let ey = 1600.0 + v3y * -0.05 + v3y + v5y;
        assert!((d.position.x - ex).abs() < 1e-3, "pos x {} vs {ex}", d.position.x);
        assert!((d.position.y - ey).abs() < 1e-3);
        assert!((d.velocity.x - v3x * -0.05).abs() < 1e-4);
        assert!((d.velocity.y - v3y * -0.05).abs() < 1e-4);
        assert_eq!(d.fade_in, 1.5);
        assert_eq!(d.scale, 0.5);
        assert!(d.no_gravity);
    }

    /// `NPC.cs:19467-19472` - the dash trail: the `Next(2)` gate draws
    /// EVERY tick (the mirror replays 200 ticks, both gate outcomes); on
    /// a pass, Circular(20,20)'s two floats + the 306 block (no tweak),
    /// velocity = the parent's * 0.5, scale 2, OurFavoriteColor
    /// (255, 231, 69) (`Main.cs:892`).
    #[test]
    fn w4_d52_fist_dash_dust_gate_draws_every_tick() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        let mut passes = 0;
        for i in 0..200 {
            fist_dash_dust((1600.0, 1600.0), (8.0, -4.0), &mut rng, &mut dust, &ctx, &w);
            if probe.next_max(2) == 0 {
                passes += 1;
                let a = std::f32::consts::PI * 2.0 * probe.next_float();
                let rad = probe.next_float();
                let _ = ((a as f64).cos() as f32 * 20.0 * rad, (a as f64).sin() as f32 * 20.0 * rad);
                new_dust_draws(&mut probe, 306, 0, 0);
            }
            assert_eq!(rng.peek(), probe.peek(), "dash stream @{i}");
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
        assert!(passes > 50 && passes < 150, "the 1-in-2 gate fired {passes}/200");
        // One pass's fields: velocity is the parent's half, scale 2, the
        // favourite colour.
        let mut dust = tr_core::particles::DustPool::new();
        let mut rng = UnifiedRandom::new(0);
        loop {
            fist_dash_dust((1600.0, 1600.0), (8.0, -4.0), &mut rng, &mut dust, &ctx, &w);
            if dust.slot(0).active {
                break;
            }
        }
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 306);
        assert_eq!((d.velocity.x, d.velocity.y), (4.0, -2.0));
        assert_eq!(d.scale, 2.0);
        assert_eq!(d.color, tr_core::particles::Color::new(255, 231, 69, 255));
    }

    /// `NPC.cs:19759-19770` — the landing row (`:19761-19770`): for a
    /// 100-wide body the column walk `(int)x-20 .. (int)x+width+40` step 20
    /// runs 8 columns; each draws 4 type-31 blocks (box width+20 x 4, the
    /// height clamps to 5) + one gore at `(l - 20, y + height - 8)` whose
    /// type draws `Next(61, 64)` and whose `GorePool::new_gore` body draws
    /// the `Gore.cs:1401-1402` Y/X kicks (61-63 are SafeGore, no
    /// ChildSafety draws), then `velocity *= 0.4f` (`:19769`). The mirror
    /// replays the whole row; the puffs' velocity is the block roll * 0.2.
    #[test]
    fn w4_d52_body_landing_burst_draws_match_the_oracle() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        body_landing_burst(1600.0, 1600.0, 100, 40.0, &mut rng, &mut dust, &ctx, &mut gore, &w);
        let mut cols = 0;
        let mut l = 1600 - 20;
        while l < 1600 + 100 + 40 {
            cols += 1;
            for _ in 0..4 {
                new_dust_draws(&mut probe, 31, 120, 4);
            }
            probe.next_range(61, 64);
            probe.next_range(10, 31);
            probe.next_range(-20, 21);
            l += 20;
        }
        assert_eq!(cols, 8, "the 100-wide body's column count");
        assert_eq!(rng.peek(), probe.peek(), "landing stream");
        assert_eq!(dust.slots().iter().filter(|s| s.active).count(), 32);
        // One gore per column (`:19768-19769`): 8 live gores, the first
        // at `(l - 20 = 1580 - 20 = 1560, y + height - 8 = 1632)` with the
        // type draw and the NewGore kicks * 0.4.
        assert_eq!(
            gore.slots().iter().filter(|g| g.active).count(),
            8,
            "one gore per 20-px column"
        );
        let mut probe3 = UnifiedRandom::new(52);
        for _ in 0..4 {
            new_dust_draws(&mut probe3, 31, 120, 4);
        }
        let g_type = probe3.next_range(61, 64);
        let g_ky = probe3.next_range(10, 31) as f32 * 0.1;
        let g_kx = probe3.next_range(-20, 21) as f32 * 0.1;
        let g = gore.slot(0);
        assert_eq!(g.gore_type, g_type);
        assert_eq!((g.position.x, g.position.y), (1560.0, 1600.0 + 40.0 - 8.0));
        assert!((g.velocity.x - g_kx * 0.4).abs() < 1e-5);
        assert!((g.velocity.y - (-g_ky * 0.4)).abs() < 1e-5);
        // The first puff's fields: the block rolls replayed, velocity
        // scaled 0.2 (`:19766`), alpha 100, scale 1.5 x the block roll.
        let mut probe2 = UnifiedRandom::new(52);
        let px = 1600.0 - 20.0 + probe2.next_max(116) as f32 + 4.0;
        let py = 1600.0 + 40.0 + probe2.next_max(1) as f32 + 4.0;
        let vx = probe2.next_range(-20, 21) as f32 * 0.1;
        let vy = probe2.next_range(-20, 21) as f32 * 0.1;
        let _frame = probe2.next_max(3);
        let scale = (1.0 + probe2.next_range(-20, 21) as f32 * 0.01) * 1.5;
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 31);
        assert_eq!(d.alpha, 100);
        assert_eq!((d.position.x, d.position.y), (px, py));
        assert!((d.velocity.x - vx * 0.2).abs() < 1e-6);
        assert!((d.velocity.y - vy * 0.2).abs() < 1e-6);
        assert!((d.scale - scale).abs() < 1e-6);
    }

    /// a04-s031-4 (`NPC.cs:19638` / `:31840`) — the FTW gate is read from
    /// `world.seeds`: the dead-part smoke and both free-head emitters draw
    /// nothing on a For the Worthy world (the C#'s `if (!getGoodWorld)`).
    #[test]
    fn a04_s031_4_the_ftw_gate_skips_the_dead_part_and_free_head_dust() {
        let mut w = World::new("t".into(), 200, 200);
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        dead_part_smoke(-80.0, (1600.0, 1600.0), 1.0, &mut rng, &mut dust, &ctx, &w);
        free_head_dust((1600.0, 1640.0), 1.0, (0.0, 0.0), &mut rng, &mut dust, &ctx, &w);
        assert_eq!(rng.peek(), probe.peek(), "the FTW gate drew nothing");
        assert!(dust.slots().iter().all(|s| !s.active), "no dust on FTW");
    }

    /// a04-s031-4 (`NPC.cs:19396-19399`) — under FTW the wind-up dust still
    /// spawns with the same draws and carries `noLight`.
    #[test]
    fn a04_s031_4_the_ftw_gate_sets_no_light_on_the_windup_dust() {
        let mut w = World::new("t".into(), 200, 200);
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let ctx = dust_ctx(&w);
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        fist_windup_dust((1600.0, 1600.0), &mut rng, &mut dust, &ctx, &w);
        let circ = |r: &mut UnifiedRandom, half: f32| {
            let a = std::f32::consts::PI * 2.0 * r.next_float();
            let rad = r.next_float();
            ((a as f64).cos() as f32 * half * rad, (a as f64).sin() as f32 * half * rad)
        };
        let _ = circ(&mut probe, 80.0);
        let _ = circ(&mut probe, 20.0);
        new_dust_draws(&mut probe, 228, 0, 0);
        assert_eq!(rng.peek(), probe.peek(), "the wind-up stream is unchanged");
        let d = dust.slot(0);
        assert!(d.active && d.no_gravity && d.no_light, "FTW sets noLight");
    }
}
