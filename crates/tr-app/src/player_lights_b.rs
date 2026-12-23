//! The Player `Lighting.AddLight` GAP batch (`S1-E-5`, W4-e7 census close).
//!
//! `player_lights.rs` landed 32 of Player.cs's 46 `AddLight` sites and listed
//! 14 as dropped ("each needs a mount/armor/stealth system the port does not
//! carry yet"). The census close ported the **10 whose dependencies had landed**
//! (the mount roster, the armor-slot registry resolution, `melee_swing.rs`'s
//! hitbox/placement, the wing-slot table and `Item.GetPhaseColor`'s inputs).
//! W4-e7 DOC-SWEEP lane 23 adds the **Snapping Stone trio** (3 more sites,
//! `:24749-24763`) now that the flags/cooldown landed in `player.rs`. The
//! wing-27 Shroomite light (`PlayerFrame`, `:36361-36365`) is NOT here: it
//! rides the `PlayerFrame` walking-effect drain,
//! `player_boot_dust.rs::drain_walk_effects`, so all 14 sites are live. Same shape
//! as `npc_lights_b.rs`: pure fns returning `(tile_x, tile_y, rgb)` triples that
//! the draw feed appends to the ONE [`crate::entity_lights::EntityLights`]
//! pair (`LightingEngine.cs:36-38`, one list pair per engine, max-merged
//! `:208-235` one frame late). No arm draws `Main.rand` — every rand-bearing
//! dust branch is skipped wholesale, so the UpdatePlayers stream is untouched.
//!
//! Ported here (13 sites):
//! * **Rudolph's three-tile trail** (`Player.Update`, `Player.cs:24670-24677`):
//!   `mount.Active && mount.Type == 0`, three lights at `num`, `num+direction`,
//!   `num+direction*2`, all (0.5, 0.2, 0.05). `num`/`j` use the **int** division
//!   inside the cast (`(int)(position.X + (float)(width / 2)) / 16`), the live
//!   `height` for the y half (mounted Rudolph is 42+20 = 62 tall).
//! * **The Snapping Stone trio** (`Player.Update`, `:24749-24763`, W4-e7 lane
//!   23): while `accSnappingStoneLightUp` (`cooldown == 0`), each worn member's
//!   centre light — Snapping Stone (0.1, 0.25, 0.4), Pyroclast (0.4, 0.25, 0.1),
//!   Armlet of Ruin (0.2, 0.25, 0.6). The flags/cooldown/grants/clears/tick
//!   landed in `player.rs`; the strike machine (`TryMakingSnappingStoneStrike`,
//!   `Projectile.cs:14275-14393`) now lives in `snapping_stone.rs` and arms the
//!   360-tick cooldown, so the lights dim while a strike cools down and relight
//!   at the recharge (the C# behaviour for a struck accessory).
//! * **The three armor-set lights** (`UpdateArmorLights`, `:31437-31611`): the
//!   head/body/legs slot colour triplets, the +0.5 per matching-set bonus, the
//!   `spinningpoint` anchors rotated by `fullRotation` about
//!   `fullRotationOrigin`. TWO C# overwrite quirks are kept verbatim: body case
//!   190 (`:31514-31518`) and legs case 130 (`:31545-31549`) write the HEAD
//!   triplet (`num`/`num2`/`num3`), not their own.
//! * **The Chillet dash light** (`DashMovement`, `:21504-21515`): the dash-6
//!   active tick's centre light, (0.6, 0.3, 0.1) for the Ignis pair (63/65)
//!   else (0.5, 0.1, 0.6). The 8-dust loop after it draws `Main.rand` — skipped
//!   wholesale; the `AddLight` line itself is RNG-free.
//! * **The Kazzymodus wing light** (`WingFrame`, `:29786-29793`): wings 28,
//!   airborne, `base.Bottom` (0.3, 0.1, 0.4).
//! * **The phase-blade held light** (`ItemCheck_EmitUseVisuals`, `:45379-45386`):
//!   `Item.GetPhaseColor(shoot) * 0.5f` at the swing `itemLocation + (6, -14)`.
//! * **The Chillet melee-swing light** (`ItemCheck_EmitUseVisuals` tail,
//!   `:45499-45504`): the mount 62-65 melee swing's `itemRectangle.Center`,
//!   the dash colour × 0.5 (Vector3 float math, NOT byte).
//!
//! **The wing-27 Shroomite light** (`PlayerFrame`, `:36361-36365`,
//! `0.4f * stealth` at `(int)Center.X/16, (int)Center.Y/16`, gated
//! `wings == 27 && wingsLogic == wings`) is NOT ported here: it sits on
//! `PlayerFrame`, whose walking-effect drain
//! (`player_boot_dust.rs::drain_walk_effects`) already feeds it straight into
//! `entity_lights` from `WalkEffectDust`'s `wings`/`wings_logic`/`stealth`
//! triple (the `update_stealth` producer, `player.rs`). One source per light —
//! a copy here would double the C#'s single write (the 676 precedent). The light
//! pets are Projectile.AI sites (projectile family); NightOwl sets
//! `nightVision` only. The Snapping Stone STRIKE machine (the cooldown setter
//! `Projectile.cs:14311-14312` + `TryMakingSnappingStoneStrike`) landed in
//! `snapping_stone.rs` (W4-e7 lane 23) — its lights are above.
//!
//! **Deliberate folds (recorded, ANALYSIS "The Player lights gap batch"):**
//! * `vortexStealthActive` is LIVE (`player.rs`'s `vortex_stealth_active`, the
//!   KeyDoubleTap toggle `Player.cs:57526-57529`) and gates `armor_lights`
//!   exactly as `:31439-31442`. `isDisplayDollOrInanimate` folds false (no
//!   display dolls).
//! * `wings` is the VISIBLE wing slot (`Player::visible_wings()`, the
//!   `UpdateVisibleAccessories` port, `player.rs:18130`) and `wingsLogic` the
//!   gameplay wing (`:15702`); `WingFrame`'s `flag = wingsLogic != wings`
//!   (`:29713`) stays live. The wing-28 block (`:29786-29793`) requires the
//!   visible wing to be 28 AND `wingsLogic == wings`, so a hidden functional
//!   wing on the ground/mount, a mismatched gameplay wing or a vanity-only
//!   wing emits nothing. The merman `wings = 0` clear (`:25762`) rides
//!   `visible_wings()`.
//! * The generated `ItemDef` carries `no_melee`/`no_use_graphic`
//!   (`item::no_melee`/`item::no_use_graphic`, the G3-1/G3-9 columns): the
//!   phase-blade gate reduces to the 18-kind list (all 18 are
//!   `noUseGraphic = false`, verified per-case in `Item.cs`) and the Chillet
//!   swing gate reads all three flags (`melee && !noMelee && !noUseGraphic`).
//!   The swing lights dispatch by useStyle (C# `ItemCheck_ApplyUseStyle`
//!   `:51382-52107`): useStyle 1 through `melee_swing.rs`'s
//!   `swing_item_placement`/`melee_hitbox`, useStyle 3 (the Umbrella 946 /
//!   Tragic Umbrella 4707 — the only gate-passing non-1 melee kinds; the
//!   Shield of Cthulhu 3097 is useStyle 0 and never starts a use, `:43143`)
//!   through `player.rs::thrust_item_placement`/`thrust_melee_hitbox`. The
//!   swing `itemLocation`'s `mountOffset` IS carried (`HeightOffsetHitboxCenter`
//!   = `mount.PlayerOffsetHitbox`, `:43009` → `:3240-3254`) — the Chillet
//!   swing light runs mounted; the separate `ApplyItemPositionOffsetFromMount`
//!   `+ pos` of the held-light family is a different offset (not present on
//!   these two sites). `gravDir` is 1.
//! * `GetPhaseColor`'s float `Color` ctor clamps then byte-casts
//!   (`render/pylons.rs::color_bytes` precedent, `Color.cs`); `* 0.5f` is the
//!   truncating byte `Color operator*`; the rainbow 1101/1102 arm rides
//!   `Utils.MultiLerp` (`Utils.cs:292-303`) over the 9-entry palette at
//!   `miscCounterNormalized` (`:3376`). Both counters wrap at 300
//!   (`UpdateMiscCounter`, `:29538-29545`; port `world_sim/player.rs:2149`),
//!   so `% 300` only guards stale/test values.

use glam::Vec2;
use tr_core::TILE_PX;

use crate::player::Player;

/// The `AddLight(Vector2, …)` overload's tile form (`Lighting.cs:139-147`):
/// `(int)(v / 16f)` per axis — truncate the QUOTIENT, not the pixel.
fn quot_tile(v: Vec2) -> (i32, i32) {
    ((v.x / TILE_PX) as i32, (v.y / TILE_PX) as i32)
}

/// Rudolph's three-tile trail (`Player.Update`, `Player.cs:24670-24677`).
/// `mount.Active && mount.Type == 0`; the int-division centre anchor, the
/// live mounted height, three lights stepping by `direction`.
pub(crate) fn rudolph_trail(p: &Player) -> Vec<(i32, i32, [f32; 3])> {
    if !p.mount.is_active() || p.mount.kind() != 0 {
        return Vec::new();
    }
    // `:24672-24673`: `(int)(position.X + (float)(width / 2)) / 16` — the
    // width/2 is INT division inside the cast; the y half reads the live
    // height (Rudolph grows the hitbox to 42 + heightBoost 20 = 62).
    let num = (p.x + (p.width as i32 / 2) as f32) as i32 / 16;
    let j = (p.y + (p.height as i32 / 2) as f32 - 14.0) as i32 / 16;
    let rgb = [0.5, 0.2, 0.05];
    vec![
        (num, j, rgb),
        (num + p.facing, j, rgb),
        (num + p.facing * 2, j, rgb),
    ]
}

/// `Utils.RotatedBy(spinningpoint, radians, center)` (`Utils.cs:1744-1753`):
/// the float cos/sin of the double angle, centre-relative. Both the point and
/// the centre are position-relative here (the C# `fullRotationOrigin` is the
/// hitbox centre offset, `PlayerSleepingHelper.cs:74`).
fn rotate_about(v: Vec2, radians: f32, center: Vec2) -> Vec2 {
    let num = (radians as f64).cos() as f32;
    let num2 = (radians as f64).sin() as f32;
    let d = v - center;
    center + Vec2::new(d.x * num - d.y * num2, d.x * num2 + d.y * num)
}

/// The three armor-set lights (`UpdateArmorLights`, `Player.cs:31437-31611`).
/// `head`/`body`/`legs` are the functional armor slots' registry ids
/// (`:25802-25804` assign them from `GetEffectiveArmor(0/1/2)` BEFORE this
/// runs at `:25865`; the vanity override is `PlayerFrame`'s, later). The two
/// overwrite quirks (body 190 / legs 130 write the HEAD triplet) are kept.
pub(crate) fn armor_lights(p: &Player) -> Vec<(i32, i32, [f32; 3])> {
    // `:31439-31442`: `if (vortexStealthActive) { return; }` — the Vortex
    // set's stealth toggle suppresses every armor light.
    if p.vortex_stealth_active {
        return Vec::new();
    }
    // The slots come from `GetEffectiveArmor` (`:5687-5707`), NOT the raw
    // `armor[]`: a favourited shared-loadout item fills an air live slot.
    let slot = |i: usize, f: fn(&crate::registry::ItemDef) -> i16| {
        crate::registry::get(p.get_effective_armor(i).0.kind).map_or(-1, f)
    };
    let head = slot(0, |d| d.head_slot);
    let body = slot(1, |d| d.body_slot);
    let legs = slot(2, |d| d.leg_slot);
    // The HEAD triplet (`:31443-31493`).
    let (mut num, mut num2, mut num3) = match head {
        11 => (0.92, 0.8, 0.65),
        216 => (0.7, 0.95, 0.82),
        285 => (1.0, 0.88, 0.73),
        169 => (0.0, 0.36, 0.4),
        170 => (0.4, 0.16, 0.36),
        171 => (0.5, 0.25, 0.05),
        189 => (0.9, 0.9, 0.7),
        178 => (0.1, 0.2, 0.3),
        211 => (0.2, 0.4, 0.8),
        _ => (0.0, 0.0, 0.0),
    };
    // The BODY triplet (`:31494-31524`) — case 190 writes the HEAD triplet.
    let (mut num4, mut num5, mut num6) = (0.0f32, 0.0f32, 0.0f32);
    match body {
        175 => (num4, num5, num6) = (0.0, 0.36, 0.4),
        176 => (num4, num5, num6) = (0.4, 0.16, 0.36),
        177 => (num4, num5, num6) = (0.5, 0.25, 0.05),
        190 => (num, num2, num3) = (0.9, 0.9, 0.7), // `:31514-31518` quirk
        205 => (num4, num5, num6) = (0.2, 0.4, 0.8),
        _ => {}
    }
    // The LEGS triplet (`:31525-31550`) — case 130 writes the HEAD triplet.
    let (mut num7, mut num8, mut num9) = (0.0f32, 0.0f32, 0.0f32);
    match legs {
        110 => (num7, num8, num9) = (0.0, 0.36, 0.4),
        111 => (num7, num8, num9) = (0.4, 0.16, 0.36),
        112 => (num7, num8, num9) = (0.5, 0.25, 0.05),
        130 => (num, num2, num3) = (0.9, 0.9, 0.7), // `:31545-31549` quirk
        _ => {}
    }
    let mut out = Vec::new();
    let pos = Vec2::new(p.x, p.y);
    let origin = Vec2::new(p.full_rotation_origin.0, p.full_rotation_origin.1);
    let rot = p.full_rotation;
    let w2 = (p.width as i32 / 2) as f32;
    let h2 = (p.height as i32 / 2) as f32;
    let dir = p.facing as f32;
    // A light's tile: `(int)(position + spinningpoint) / 16` (`:31567-31568`
    // etc.), the point rotated about the origin only when `fullRotation != 0`.
    let emit = |out: &mut Vec<(i32, i32, [f32; 3])>, sp: Vec2, rgb: [f32; 3]| {
        let sp = if rot != 0.0 { rotate_about(sp, rot, origin) } else { sp };
        let x = (pos.x + sp.x) as i32 / 16;
        let y = (pos.y + sp.y) as i32 / 16;
        out.push((x, y, rgb));
    };
    // HEAD light (`:31551-31570`): +0.5 per triplet match with body / legs.
    if num != 0.0 || num2 != 0.0 || num3 != 0.0 {
        let mut num10 = 1.0f32;
        if num == num4 && num2 == num5 && num3 == num6 {
            num10 += 0.5;
        }
        if num == num7 && num2 == num8 && num3 == num9 {
            num10 += 0.5;
        }
        let sp = Vec2::new(w2 + 8.0 * dir, 2.0);
        emit(&mut out, sp, [num * num10, num2 * num10, num3 * num10]);
    }
    // BODY light (`:31571-31590`).
    if num4 != 0.0 || num5 != 0.0 || num6 != 0.0 {
        let mut num11 = 1.0f32;
        if num4 == num && num5 == num2 && num6 == num3 {
            num11 += 0.5;
        }
        if num4 == num7 && num5 == num8 && num6 == num9 {
            num11 += 0.5;
        }
        let sp = Vec2::new(w2 + 8.0, h2);
        emit(&mut out, sp, [num4 * num11, num5 * num11, num6 * num11]);
    }
    // LEGS light (`:31591-31610`): the y anchor is FLOAT height * 0.75.
    if num7 != 0.0 || num8 != 0.0 || num9 != 0.0 {
        let mut num12 = 1.0f32;
        if num7 == num4 && num8 == num5 && num9 == num6 {
            num12 += 0.5;
        }
        if num7 == num && num8 == num2 && num9 == num3 {
            num12 += 0.5;
        }
        let sp = Vec2::new(w2 + 8.0 * dir, p.height * 0.75);
        emit(&mut out, sp, [num7 * num12, num8 * num12, num9 * num12]);
    }
    out
}

/// The Chillet dash light (`DashMovement`, `Player.cs:21504-21515`): the
/// dash-6 active tick (`dashDelay < 0`), not the direction-flip end branch.
/// `base.Center` via the quotient-truncating overload; the Ignis pair (63/65)
/// burns warm, the rest purple. The 8-dust loop after it is skipped (RNG).
pub(crate) fn chillet_dash_light(p: &Player) -> Option<(i32, i32, [f32; 3])> {
    // `:21506`: `Math.Sign(velocity.X) != direction || dashType != 6` ends the
    // dash (no light); the else arm lights. `Math.Sign(0.0) == 0`, so a zero vx
    // takes the stop branch; Rust's `f32::signum(0.0)` is `1.0`, hence the
    // explicit 3-way sign below instead of `p.vx.signum()`.
    if p.dash != 6 || p.dash_delay >= 0 || p.dash_type != 6 {
        return None;
    }
    let vx_sign = if p.vx > 0.0 {
        1
    } else if p.vx < 0.0 {
        -1
    } else {
        0
    };
    if vx_sign != p.facing {
        return None;
    }
    let kind = p.mount.kind();
    let rgb = if kind == 63 || kind == 65 {
        [0.6, 0.3, 0.1]
    } else {
        [0.5, 0.1, 0.6]
    };
    let (cx, cy) = p.center();
    let (x, y) = quot_tile(Vec2::new(cx, cy));
    Some((x, y, rgb))
}

/// The Kazzymodus wing light (`WingFrame`, `Player.cs:29786-29793`): wings 28,
/// `ShouldDrawWingsThatAreAlwaysAnimated` (`:31025-31036`), `!flag` (`:29713`,
/// `wingsLogic == wings`) and airborne. `base.Bottom` (0.3, 0.1, 0.4). The
/// `WingFrame` call sits in the `CCed` else arm (`:26984-27005`); `CCed` is the
/// getter `:3364-3374`.
pub(crate) fn kazzymodus_wing_light(p: &Player) -> Option<(i32, i32, [f32; 3])> {
    // `:29786`: `wings == 28 && ShouldDrawWingsThatAreAlwaysAnimated()`, then
    // `:29788` `!flag && velocity.Y != 0` with `flag = wingsLogic != wings`
    // (`:29713`). `wings` is the VISIBLE wing slot (`visible_wings()`), not
    // `wings_logic`; both must be 28 (no gate on `has_wings` in the C#).
    if p.cced() || p.visible_wings() != 28 || p.wings_logic != 28 {
        return None;
    }
    // `ShouldDrawWingsThatAreAlwaysAnimated`: vy != 0 && grappling[0] <= -1 &&
    // (!wet || !ShouldFloatInWater) && mount.CanUseWings.
    if p.vy == 0.0 || p.grappling_active || (p.wet && p.should_float_in_water()) {
        return None;
    }
    if !p.mount.can_use_wings() {
        return None;
    }
    let (bx, by) = p.bottom();
    let (x, y) = quot_tile(Vec2::new(bx, by));
    Some((x, y, [0.3, 0.1, 0.4]))
}

/// `Item.GetPhaseColorDirect` (`Item.cs:41302-41359`): the per-colour float
/// triplet (the `num *= …` products off the 1f base).
fn phase_direct(shoot: u16) -> [f32; 3] {
    match shoot {
        1059 | 1065 => [0.1, 0.5, 1.2],
        1060 | 1066 => [1.0, 0.2, 0.1],
        1061 | 1067 => [0.1, 1.0, 0.2],
        1062 | 1068 => [0.8, 0.1, 1.0],
        1063 | 1069 => [0.8, 0.9, 1.0],
        1064 | 1070 => [0.8, 0.8, 0.0],
        1071 | 1072 => [0.9, 0.5, 0.0],
        1075 | 1076 => [1.05, 0.1, 0.4],
        _ => [1.0, 1.0, 1.0],
    }
}

/// FNA `new Color(float, float, float)` (`Color.cs`): `Math.Round(Clamp(v,
/// 0f, 1f) * 255f)` — **banker's rounding**, not a truncation (0.1 → 26,
/// 0.5 → 128, 0.9 → 230; the same rule as `proj_lights_a.rs::phase_blade_color`).
fn color_bytes(v: [f32; 3]) -> [u8; 3] {
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
    [f(v[0]), f(v[1]), f(v[2])]
}

/// `Color.Lerp` (`MonoGame Color.cs`): float lerp then the truncating byte
/// cast per channel (`tr_core::dust_table::lerp_color` precedent).
fn lerp_bytes(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    [ch(a[0], b[0]), ch(a[1], b[1]), ch(a[2], b[2])]
}

/// `Utils.MultiLerp(percent, colors)` (`Utils.cs:292-303`): the 1/(n-1) band
/// walk, then `Color.Lerp` of the bracketing pair.
fn multi_lerp_color(percent: f32, colors: &[[u8; 3]]) -> [u8; 3] {
    let num = 1.0f32 / (colors.len() as f32 - 1.0);
    let mut num2 = num;
    let mut num3 = 0usize;
    while percent / num2 > 1.0 && num3 < colors.len() - 2 {
        num2 += num;
        num3 += 1;
    }
    let t = (percent - num * num3 as f32) / num;
    lerp_bytes(colors[num3], colors[num3 + 1], t)
}

/// `Item.GetPhaseColor` (`Item.cs:41243-41300`): the 9-entry palette
/// (`_phaseColors`, `:41245-41259`), the shoot→index switch, and the rainbow
/// 1101/1102 `MultiLerp` at `miscCounterNormalized`. Returns bytes.
fn phase_color(shoot: u16, misc_counter: u32) -> [u8; 3] {
    let palette: [[u8; 3]; 9] = [
        color_bytes(phase_direct(1059)),
        color_bytes(phase_direct(1060)),
        color_bytes(phase_direct(1061)),
        color_bytes(phase_direct(1062)),
        color_bytes(phase_direct(1063)),
        color_bytes(phase_direct(1064)),
        color_bytes(phase_direct(1071)),
        color_bytes(phase_direct(1075)),
        color_bytes(phase_direct(1059)),
    ];
    match shoot {
        1059 | 1065 => palette[0],
        1060 | 1066 => palette[1],
        1061 | 1067 => palette[2],
        1062 | 1068 => palette[3],
        1063 | 1069 => palette[4],
        1064 | 1070 => palette[5],
        1071 | 1072 => palette[6],
        1075 | 1076 => palette[7],
        1101 | 1102 => {
            // `miscCounterNormalized` = miscCounter / 300f (`:3376`); both
            // counters wrap at 300 (`UpdateMiscCounter`, `:29538-29545`), so
            // `% 300` only guards stale/test values.
            let percent = (misc_counter % 300) as f32 / 300.0;
            multi_lerp_color(percent, &palette)
        }
        _ => [255, 255, 255],
    }
}

/// The 18 phase-blade / phasesaber kinds (`Player.cs:45379`): 5670/5671,
/// 5535/5536, 4258/4259, 198-203, 3764-3769. All are `noUseGraphic = false`
/// (verified per-case in `Item.cs`), so the gate reduces to this list.
fn is_phase_blade(kind: u16) -> bool {
    matches!(kind, 5670 | 5671 | 5535 | 5536 | 4258 | 4259)
        || (198..=203).contains(&kind)
        || (3764..=3769).contains(&kind)
}

/// The C#'s integer `itemAnimation` / `itemAnimationMax` ticks out of the
/// port's per-frame seconds timers (the `editing.rs::ticks_of` convention):
/// `round(secs * 60)` at the 60 Hz fixed step. The timers decay by `dt` and
/// carry float error (0.29999997 s * 60 = 17.999998 is the C#'s 18), so a
/// truncating cast lands one tick low for most of the swing.
fn anim_ticks(secs: f32) -> i32 {
    (secs * 60.0).round() as i32
}

/// The swing `itemLocation` the useStyle-1 lights read.
/// `melee_swing.rs::swing_item_placement` over the integer tick counters (the
/// draw's `swing_anim * 60` convention, `render/entities.rs:4890`). The C#
/// `ItemCheck_ApplyUseStyle`'s `mountOffset` is `HeightOffsetHitboxCenter`
/// (`Player.cs:43009` → `:3240-3254`), i.e. `mount.PlayerOffsetHitbox` while
/// mounted — the port's `player_offset_hitbox()`; 0 unmounted.
/// The player extent is the LIVE `p.width`/`p.height`: C# reads the live
/// fields (`(float)width * 0.5f`, `:51450`/`:51481`/`:51537`), which the
/// Rat/Pixie mounts shrink to 14/8 (`Mount.cs:6328-6329`).
fn swing_placement(p: &Player, kind: u16, frame_w: f32, frame_h: f32) -> Option<Vec2> {
    let anim = anim_ticks(p.frame_inputs.swing_anim);
    let max = anim_ticks(p.frame_inputs.swing_anim_max).max(1);
    let mount_offset = p.mount.player_offset_hitbox() as f32;
    let (loc, _) = crate::melee_swing::swing_item_placement(
        kind as i32,
        anim,
        max,
        p.facing,
        1.0,
        [p.x, p.y],
        p.width,
        p.height,
        frame_w,
        frame_h,
        mount_offset,
    );
    Some(Vec2::new(loc[0], loc[1]))
}

/// The phase-blade held light (`ItemCheck_EmitUseVisuals`,
/// `Player.cs:45379-45386`): `GetPhaseColor(shoot) * 0.5f` at
/// `(int)((itemLocation.X + 6 + velocity.X) / 16f)`,
/// `(int)((itemLocation.Y - 14) / 16f)`. The outer `ItemCheck` gates are
/// `itemAnimation > 0 && !dontAttack` (`:44063-44068`), reached only under
/// `!JustDroppedAnItem && IsAllowedToHoldItems` (`:43257-43265`).
pub(crate) fn phase_blade_light(
    p: &Player,
    kind: u16,
    frame_w: f32,
    frame_h: f32,
) -> Option<(i32, i32, [f32; 3])> {
    if p.just_dropped_an_item || !crate::player_lights::held_items_allowed(p) {
        return None;
    }
    if !p.frame_inputs.swing_active || !is_phase_blade(kind) {
        return None;
    }
    let shoot = crate::registry::get(kind).and_then(|d| d.projectile)?;
    let loc = swing_placement(p, kind, frame_w, frame_h)?;
    // `Color * 0.5f` — the truncating byte operator*, then `(float)(int)R / 255`.
    let c = phase_color(shoot, p.misc_counter);
    let half = |b: u8| (b as f32 * 0.5) as u8;
    let rgb = [
        half(c[0]) as f32 / 255.0,
        half(c[1]) as f32 / 255.0,
        half(c[2]) as f32 / 255.0,
    ];
    let (x, y) = quot_tile(Vec2::new(loc.x + 6.0 + p.vx, loc.y - 14.0));
    Some((x, y, rgb))
}

/// The Chillet melee-swing light (`ItemCheck_EmitUseVisuals` tail,
/// `Player.cs:45499-45504`): mount 62-65, a melee swing, the dash colour × 0.5
/// (Vector3 FLOAT math) at `itemRectangle.Center`. The rect follows
/// `ItemCheck_GetMeleeHitbox` (`:45571-45662`) off the `ItemCheck_ApplyUseStyle`
/// `itemLocation` for the item's useStyle: style 1 the swing arc
/// (`melee_swing::swing_item_placement` + `melee_hitbox`), style 3 the thrust
/// arm (`player.rs::thrust_item_placement` + `thrust_melee_hitbox`,
/// `:51745-51778`); a style-3 swing past two thirds sets `dontAttack`
/// (`:45640-45644`), which skips `EmitUseVisuals` and this light with it.
/// `prefix` feeds the prefixed `item.scale` (`Item.cs:577`) that
/// `GetAdjustedItemScale` (`:42970-42978`) reads.
pub(crate) fn chillet_swing_light(
    p: &Player,
    kind: u16,
    prefix: u16,
    frame_w: f32,
    frame_h: f32,
) -> Option<(i32, i32, [f32; 3])> {
    let kind_mount = p.mount.kind();
    if p.just_dropped_an_item || !crate::player_lights::held_items_allowed(p) {
        return None;
    }
    if !p.mount.is_active() || !(62..=65).contains(&kind_mount) {
        return None;
    }
    if !p.frame_inputs.swing_active {
        return None;
    }
    let def = crate::registry::get(kind)?;
    // `sItem.melee && !noMelee && !noUseGraphic` (`:45499`) — all three are
    // generated `ItemDef` columns (`item::no_melee`/`item::no_use_graphic`,
    // G3-1/G3-9). C# has NO useStyle predicate: ANY held melee item lights
    // while mounted.
    if !def.melee || crate::item::no_melee(kind) || crate::item::no_use_graphic(kind) {
        return None;
    }
    let style = crate::item::use_style(kind);
    let anim = anim_ticks(p.frame_inputs.swing_anim);
    let max = anim_ticks(p.frame_inputs.swing_anim_max).max(1);
    // `:45640-45644` — the useStyle-3 spear stops attacking past two thirds
    // (`dontAttack = true`), which skips `EmitUseVisuals` and this light.
    if style == 3 && (anim as f64) > (max as f64) * 0.666 {
        return None;
    }
    // `Item.Prefix` scales `item.scale` (`Item.cs:577`); the C# reads that
    // prefixed value through `GetAdjustedItemScale` (`:42970-42978`).
    let item_scale = crate::prefix::prefixed_stats_of(def, prefix).scale;
    let scale = crate::player::adjusted_item_scale(item_scale, def.melee, p.melee_scale_glove);
    let mount_offset = p.mount.player_offset_hitbox() as f32;
    let rect = match style {
        1 => {
            let loc = swing_placement(p, kind, frame_w, frame_h)?;
            crate::melee_swing::melee_hitbox(
                kind as i32,
                anim,
                max,
                p.facing,
                1.0,
                [loc.x, loc.y],
                frame_w as i32,
                frame_h as i32,
                scale,
            )
        }
        3 => {
            // `:51747-51771` — the thrust arm's `itemLocation`; `remaining`
            // is `(float)itemAnimation / (float)itemAnimationMax` (`:51757`).
            let remaining = anim as f32 / max as f32;
            let (loc, _) = crate::player::thrust_item_placement(
                p.x,
                p.y,
                p.width,
                p.facing as f32,
                remaining,
                frame_w,
                scale,
                mount_offset,
                kind as i32,
            );
            let (x, y, w, h) = crate::player::thrust_melee_hitbox(
                loc,
                frame_w,
                frame_h,
                scale,
                p.facing,
                remaining,
                kind as i32,
            )?;
            crate::melee_swing::MeleeRect {
                x,
                y,
                width: w,
                height: h,
            }
        }
        _ => {
            // No other gate-passing melee kind exists in 1.4.6.2: the
            // registry audit leaves only style 0 (Shield of Cthulhu 3097),
            // which never starts a use (`:43143`: `item.useStyle != 0`), so
            // this arm is unreachable. Keep the scaled/flipped base rect
            // (`:45600-45610`) as the defensive fallback.
            let loc = swing_placement(p, kind, frame_w, frame_h)?;
            let (num, num2) = match kind {
                5094 | 5095 => (frame_w as i32 - 10, frame_h as i32 - 10),
                5096 => (frame_w as i32 - 12, frame_h as i32 - 12),
                5097 => (frame_w as i32 - 8, frame_h as i32 - 8),
                _ => (frame_w as i32, frame_h as i32),
            };
            let mut r = crate::melee_swing::MeleeRect {
                x: loc.x as i32,
                y: loc.y as i32,
                width: (num as f32 * scale) as i32,
                height: (num2 as f32 * scale) as i32,
            };
            if p.facing == -1 {
                r.x -= r.width;
            }
            r.y -= r.height; // `gravDir == 1f`
            r
        }
    };
    // `Rectangle.Center` = (X + Width/2, Y + Height/2), int halves.
    let center = Vec2::new(
        (rect.x + rect.width / 2) as f32,
        (rect.y + rect.height / 2) as f32,
    );
    // Vector3 * 0.5f — float, NOT the byte Color operator*.
    let base = if kind_mount == 63 || kind_mount == 65 {
        [0.6f32, 0.3, 0.1]
    } else {
        [0.5, 0.1, 0.6]
    };
    let rgb = [base[0] * 0.5, base[1] * 0.5, base[2] * 0.5];
    let (x, y) = quot_tile(center);
    Some((x, y, rgb))
}

/// The Snapping Stone trio's ready lights (`Player.Update`,
/// `Player.cs:24749-24763`): while `accSnappingStoneLightUp`
/// (`accSnappingStoneCooldown == 0`, the getter `:3378-3386`), each worn
/// member adds its centre light — Snapping Stone (0.1, 0.25, 0.4),
/// Pyroclast (0.4, 0.25, 0.1), Armlet of Ruin (0.2, 0.25, 0.6). All three
/// are independent `if`s (a player wearing two members lights both), at
/// `base.Center` via the `AddLight(Vector2, …)` quotient-truncating tile
/// form (`Lighting.cs:144-147`). W4-e7 lane 23: the flags/cooldown landed
/// (`player.rs`); the strike machine that arms the 360-tick cooldown landed
/// in `snapping_stone.rs` (`Projectile.cs:14311-14312`), so the lights dim
/// for the lockout. No arm draws `Main.rand`.
pub(crate) fn snapping_stone_lights(p: &Player) -> Vec<(i32, i32, [f32; 3])> {
    if !p.acc_snapping_stone_light_up() {
        return Vec::new();
    }
    let (cx, cy) = p.center();
    let tile = quot_tile(Vec2::new(cx, cy));
    let mut out = Vec::new();
    if p.acc_snapping_stone {
        out.push((tile.0, tile.1, [0.1, 0.25, 0.4]));
    }
    if p.acc_pyroclast {
        out.push((tile.0, tile.1, [0.4, 0.25, 0.1]));
    }
    if p.acc_armlet_of_ruin {
        out.push((tile.0, tile.1, [0.2, 0.25, 0.6]));
    }
    out
}

/// The whole gap batch, in the C#'s intra-`Update` family order (Rudolph trail
/// `:24670` → the Snapping Stone trio `:24749` → armor `:25865` → dash
/// (`DashMovement` `:26675`/`:26942`, light `:21515`) → wing (`WingFrame`
/// `:27005`, light `:29790`) → the two use-visual lights inside
/// `ItemCheckWrapped` `:28498`). The `EntityLights` max-merge is commutative
/// and no arm draws RNG, so the order only documents the C# layout.
///
/// `held_prefix` is the held slot's rolled prefix for the Chillet swing
/// light's `item.scale` (`Item.cs:577`); the draw feed calls
/// [`player_lights_b_prefixed`] with the selected slot's prefix.
pub(crate) fn player_lights_b_prefixed(
    p: &Player,
    held_kind: u16,
    held_prefix: u16,
    frame_w: f32,
    frame_h: f32,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = rudolph_trail(p);
    out.extend(snapping_stone_lights(p));
    out.extend(armor_lights(p));
    if let Some(l) = chillet_dash_light(p) {
        out.push(l);
    }
    if let Some(l) = kazzymodus_wing_light(p) {
        out.push(l);
    }
    if let Some(l) = phase_blade_light(p, held_kind, frame_w, frame_h) {
        out.push(l);
    }
    if let Some(l) = chillet_swing_light(p, held_kind, held_prefix, frame_w, frame_h) {
        out.push(l);
    }
    out
}

/// [`player_lights_b_prefixed`] with the held prefix folded to 0 (the
/// prefix-0 entry point; the draw feed calls [`player_lights_b_prefixed`]
/// with the held slot's rolled prefix, c1572).
pub(crate) fn player_lights_b(
    p: &Player,
    held_kind: u16,
    frame_w: f32,
    frame_h: f32,
) -> Vec<(i32, i32, [f32; 3])> {
    player_lights_b_prefixed(p, held_kind, 0, frame_w, frame_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::world::World;

    fn player() -> Player {
        Player::spawn(&World::new("t".into(), 64, 800))
    }

    /// Equip an armor-slot item the way the tick does: the raw `equipped`
    /// snapshot AND the live `armor_items` slot `GetEffectiveArmor` reads
    /// (`world_sim/player.rs:1958-1964`). The armor lights resolve through
    /// the helper (`Player.cs:25802-25804`), so `equipped` alone no longer
    /// lights.
    fn equip_armor(p: &mut Player, slot: usize, kind: u16) {
        p.equipped[slot] = kind;
        p.armor_items[slot] = crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: u32::from(kind != 0),
            prefix: 0,
        };
    }

    #[test]
    fn rudolph_trail_steps_three_tiles_by_direction() {
        // `:24672-24676`: at (160, 176), mounted height 62: num = (160+10)/16
        // = 10, j = (176+31-14)/16 = 193/16 = 12. Facing right → 10, 11, 12.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        assert!(p.set_mount(0, false), "Rudolph equips");
        // set_mount grows the hitbox to 42 + heightBoost 20 = 62, bottom-
        // anchored (y shifts -20); re-pin so num/j read the intended centre.
        p.x = 160.0;
        p.y = 176.0;
        let lights = rudolph_trail(&p);
        assert_eq!(
            lights,
            vec![
                (10, 12, [0.5, 0.2, 0.05]),
                (11, 12, [0.5, 0.2, 0.05]),
                (12, 12, [0.5, 0.2, 0.05]),
            ]
        );
        p.facing = -1;
        let lights = rudolph_trail(&p);
        assert_eq!(lights[1].0, 9);
        assert_eq!(lights[2].0, 8);
    }

    #[test]
    fn rudolph_trail_needs_the_reindeer_mount() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        assert!(rudolph_trail(&p).is_empty(), "unmounted");
        assert!(p.set_mount(2, false), "the slime mount equips");
        assert!(rudolph_trail(&p).is_empty(), "not Rudolph");
    }

    #[test]
    fn armor_lights_three_slots_and_the_match_bonus() {
        // The Spectre set: head 169 (0, .36, .4), body 175 (0, .36, .4),
        // legs 110 (0, .36, .4) — all three triplets equal → each light ×2.
        // Mining Helmet 88 → head_slot 11 is a different colour; use the
        // registry to resolve real kinds. Find kinds carrying the slots.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        // Resolve kinds by slot id from the registry (the draw's convention).
        let find = |slot: i16, f: fn(&crate::registry::ItemDef) -> i16| {
            (1u16..7000).find(|&k| crate::registry::get(k).is_some_and(|d| f(d) == slot))
        };
        let head_kind = find(169, |d| d.head_slot).expect("a head 169 kind");
        let body_kind = find(175, |d| d.body_slot).expect("a body 175 kind");
        let legs_kind = find(110, |d| d.leg_slot).expect("a legs 110 kind");
        equip_armor(&mut p, 0, head_kind);
        equip_armor(&mut p, 1, body_kind);
        equip_armor(&mut p, 2, legs_kind);
        let lights = armor_lights(&p);
        assert_eq!(lights.len(), 3, "head + body + legs");
        // All triplets (0, .36, .4) match → ×2 → (0, .72, .8).
        for l in &lights {
            assert_eq!(l.2, [0.0, 0.72, 0.8]);
        }
        // head anchor (w2 + 8*dir, 2) = (18, 2) → tile ((160+18)/16, (176+2)/16)
        // = (11, 11). body (w2+8, h2) = (18, 21) → (11, 12). legs (18, 31.5) →
        // (11, 12).
        assert_eq!((lights[0].0, lights[0].1), (11, 11));
        assert_eq!((lights[1].0, lights[1].1), (11, 12));
        assert_eq!((lights[2].0, lights[2].1), (11, 12));
    }

    #[test]
    fn armor_body_190_overwrites_the_head_triplet() {
        // `:31514-31518`: body 190 writes num/num2/num3 = (.9, .9, .7), NOT the
        // body triplet. With no head/legs, only the HEAD light fires at ×1.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        let find = |slot: i16, f: fn(&crate::registry::ItemDef) -> i16| {
            (1u16..7000).find(|&k| crate::registry::get(k).is_some_and(|d| f(d) == slot))
        };
        equip_armor(&mut p, 1, find(190, |d| d.body_slot).expect("a body 190 kind"));
        let lights = armor_lights(&p);
        assert_eq!(lights.len(), 1, "only the head triplet is lit");
        assert_eq!(lights[0].2, [0.9, 0.9, 0.7]);
    }

    #[test]
    fn armor_legs_130_overwrites_the_head_triplet() {
        // `:31545-31549`: legs 130 writes the HEAD triplet too.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        let find = |slot: i16, f: fn(&crate::registry::ItemDef) -> i16| {
            (1u16..7000).find(|&k| crate::registry::get(k).is_some_and(|d| f(d) == slot))
        };
        equip_armor(&mut p, 2, find(130, |d| d.leg_slot).expect("a legs 130 kind"));
        let lights = armor_lights(&p);
        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].2, [0.9, 0.9, 0.7]);
    }

    #[test]
    fn armor_lights_read_the_effective_armor_slot() {
        // `:25802-25804`: the slots come from `GetEffectiveArmor`, so a kind
        // living in the live `armor_items` slot (the `equipped` snapshot not
        // yet refreshed) still lights — the old `equipped`-only read missed it.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        let find = |slot: i16, f: fn(&crate::registry::ItemDef) -> i16| {
            (1u16..7000).find(|&k| crate::registry::get(k).is_some_and(|d| f(d) == slot))
        };
        let kind = find(169, |d| d.head_slot).expect("a head 169 kind");
        p.armor_items[0] = crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix: 0,
        };
        let lights = armor_lights(&p);
        assert_eq!(lights.len(), 1, "the effective head slot lights");
        assert_eq!(lights[0].2, [0.0, 0.36, 0.4]);
    }

    #[test]
    fn armor_lights_are_suppressed_by_vortex_stealth() {
        // `:31439-31442`: `if (vortexStealthActive) { return; }` — the full
        // Vortex set (169/175/110) lights three tiles when visible and none
        // while the stealth toggle is on.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        let find = |slot: i16, f: fn(&crate::registry::ItemDef) -> i16| {
            (1u16..7000).find(|&k| crate::registry::get(k).is_some_and(|d| f(d) == slot))
        };
        equip_armor(&mut p, 0, find(169, |d| d.head_slot).expect("a head 169 kind"));
        equip_armor(&mut p, 1, find(175, |d| d.body_slot).expect("a body 175 kind"));
        equip_armor(&mut p, 2, find(110, |d| d.leg_slot).expect("a legs 110 kind"));
        assert_eq!(armor_lights(&p).len(), 3, "the visible Vortex set lights");
        p.vortex_stealth_active = true;
        assert!(armor_lights(&p).is_empty(), "stealth suppresses every light");
    }

    #[test]
    fn chillet_dash_colour_splits_on_the_ignis_pair() {
        let mut p = player();
        p.facing = 1;
        p.vx = 16.0;
        p.dash = 6;
        p.dash_type = 6;
        p.dash_delay = -1;
        assert!(p.set_mount(62, false), "the Chillet equips");
        // set_mount grows the hitbox bottom-anchored (shifting y); re-pin the
        // position so the centre is (170, 197) → quotient tile (10, 12).
        p.x = 160.0;
        p.y = 176.0;
        assert_eq!(chillet_dash_light(&p), Some((10, 12, [0.5, 0.1, 0.6])));
        assert!(p.set_mount(63, false), "the Ignis Chillet equips");
        p.x = 160.0;
        p.y = 176.0;
        assert_eq!(chillet_dash_light(&p), Some((10, 12, [0.6, 0.3, 0.1])));
    }

    #[test]
    fn chillet_dash_gates_on_the_active_non_flip_tick() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.vx = 16.0;
        p.dash = 6;
        p.dash_type = 6;
        p.dash_delay = -1;
        assert!(p.set_mount(62, false));
        assert!(chillet_dash_light(&p).is_some());
        p.dash_delay = 0; // ready, not dashing
        assert!(chillet_dash_light(&p).is_none());
        p.dash_delay = -1;
        p.vx = -16.0; // direction flip → the end branch, no light
        assert!(chillet_dash_light(&p).is_none());
        p.vx = 16.0;
        p.dash = 2; // not a mount dash
        assert!(chillet_dash_light(&p).is_none());
    }

    #[test]
    fn kazzymodus_wing_lights_the_bottom_when_airborne() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        // `:29786`: `wings == 28` is the VISIBLE wing slot (`visible_wings()`),
        // and `:29788` `!flag` means `wingsLogic == wings`. Equip the wing
        // item 3228 (`wing_slot` 28) and set the gameplay wing alongside.
        p.equipped[3] = 3228;
        p.wings_logic = 28;
        p.has_wings = true;
        p.vy = 2.0;
        // Bottom (170, 218) → quotient tile (10, 13).
        assert_eq!(kazzymodus_wing_light(&p), Some((10, 13, [0.3, 0.1, 0.4])));
        p.vy = 0.0;
        assert!(kazzymodus_wing_light(&p).is_none(), "grounded");
        p.vy = 2.0;
        p.grappling_active = true;
        assert!(kazzymodus_wing_light(&p).is_none(), "grappling");
        p.grappling_active = false;
        p.frozen = true;
        assert!(kazzymodus_wing_light(&p).is_none(), "CCed");
    }

    #[test]
    fn kazzymodus_wing_light_gates_on_visible_and_gameplay_wings() {
        // `:29713` `flag = wingsLogic != wings`; `:29786` `wings == 28`.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.equipped[3] = 3228; // visible wings 28
        p.vy = 2.0;
        p.wings_logic = 27; // gameplay wing differs → `flag` true → no light
        assert!(kazzymodus_wing_light(&p).is_none(), "wingsLogic != wings");
        p.wings_logic = 28;
        assert!(kazzymodus_wing_light(&p).is_some(), "both 28");
        // A cosmetic-only wing (visible 28, no gameplay wing) emits nothing.
        p.wings_logic = 0;
        assert!(kazzymodus_wing_light(&p).is_none(), "vanity-only wing");
        // No visible wing at all (wingsLogic 28, slot empty) emits nothing.
        p.wings_logic = 28;
        p.equipped[3] = 0;
        assert!(kazzymodus_wing_light(&p).is_none(), "no visible wings");
    }

    #[test]
    fn phase_color_byte_math_pins_the_blue_blade() {
        // Blue Phaseblade 198 → shoot 1059 → (0.1, 0.5, 1.2) → FNA banker's
        // rounded bytes (26, 128, 255) (1.2 clamps to 255). * 0.5 → (13, 64, 127).
        let c = phase_color(1059, 0);
        assert_eq!(c, [26, 128, 255]);
        let half = |b: u8| (b as f32 * 0.5) as u8;
        assert_eq!([half(c[0]), half(c[1]), half(c[2])], [13, 64, 127]);
    }

    #[test]
    fn phase_color_rainbow_walks_the_palette() {
        // At miscCounter 0 the MultiLerp sits at palette[0] (the blue base).
        assert_eq!(phase_color(1101, 0), [26, 128, 255]);
        // The palette entries as literals from C# `GetPhaseColorDirect`
        // (`Item.cs:41247-41259`/`:41302-41359`) + FNA `new Color(float)`
        // (clamp, *255, banker's round: 0.1 -> 26, 0.9 -> 230, 1.05 -> 255).
        assert_eq!(phase_color(1059, 0), [26, 128, 255]);
        assert_eq!(phase_color(1060, 0), [255, 51, 26]);
        assert_eq!(phase_color(1061, 0), [26, 255, 51]);
        assert_eq!(phase_color(1062, 0), [204, 26, 255]);
        assert_eq!(phase_color(1063, 0), [204, 230, 255]);
        assert_eq!(phase_color(1064, 0), [204, 204, 0]);
        assert_eq!(phase_color(1071, 0), [230, 128, 0]);
        assert_eq!(phase_color(1075, 0), [255, 26, 102]);
        // At miscCounter 150 (percent 0.5) `Utils.MultiLerp` (`Utils.cs:292-303`)
        // walks num3 to 3 with t = 1.0 -> palette[4] (1063).
        assert_eq!(phase_color(1101, 150), [204, 230, 255]);
        // A band boundary: miscCounter 75 (percent 0.25) gives num3 = 1,
        // t = 1.0 -> palette[2] (1061).
        assert_eq!(phase_color(1101, 75), [26, 255, 51]);
        // The defensive 300 fold: both counters reset at 300
        // (`UpdateMiscCounter`, `:29538-29545`), so a stale 300 equals 0.
        assert_eq!(phase_color(1101, 300), phase_color(1101, 0));
    }

    #[test]
    fn phase_blade_light_gates_on_the_swing_and_kind() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_active = true;
        p.frame_inputs.swing_anim = 10.0 / 60.0;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        // A non-phaseblade kind never lights.
        assert!(phase_blade_light(&p, 8, 20.0, 20.0).is_none());
        // The Blue Phaseblade lights while swinging.
        assert!(phase_blade_light(&p, 198, 40.0, 40.0).is_some());
        p.frame_inputs.swing_active = false;
        assert!(phase_blade_light(&p, 198, 40.0, 40.0).is_none());
    }

    #[test]
    fn chillet_swing_light_halves_the_dash_colour_float() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_active = true;
        p.frame_inputs.swing_anim = 10.0 / 60.0;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        assert!(p.set_mount(62, false));
        // A melee useStyle-1 kind (the Iron Broadsword 4 is melee swing).
        let l = chillet_swing_light(&p, 4, 0, 32.0, 32.0).expect("the swing lights");
        // Vector3 × 0.5 float: (0.5, 0.1, 0.6) → (0.25, 0.05, 0.3).
        assert_eq!(l.2, [0.25, 0.05, 0.3]);
        assert!(p.set_mount(63, false));
        let l = chillet_swing_light(&p, 4, 0, 32.0, 32.0).expect("the Ignis swing");
        assert_eq!(l.2, [0.3, 0.15, 0.05]);
    }

    #[test]
    fn chillet_swing_light_needs_the_mount_and_melee() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.frame_inputs.swing_active = true;
        p.frame_inputs.swing_anim = 10.0 / 60.0;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        // Unmounted → no light.
        assert!(chillet_swing_light(&p, 4, 0, 32.0, 32.0).is_none());
        assert!(p.set_mount(62, false));
        // A non-melee kind (the torch 8) → no light.
        assert!(chillet_swing_light(&p, 8, 0, 20.0, 20.0).is_none());
    }

    #[test]
    fn chillet_swing_light_uses_the_thrust_placement_for_style_3() {
        // Umbrella 946 is the only non-1 gate-passing melee kind (useStyle 3,
        // `Item.cs:10473-10484`). C# `ItemCheck_ApplyUseStyle`'s thrust arm
        // (`Player.cs:51745-51778`) feeds `ItemCheck_GetMeleeHitbox`
        // (`:45571-45662`): the wrapped `itemLocation` + the stab growth.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_active = true;
        p.frame_inputs.swing_anim = 11.0 / 60.0;
        p.frame_inputs.swing_anim_max = 22.0 / 60.0;
        assert!(p.set_mount(62, false));
        // set_mount resized the hitbox to 46 tall and shifted y; re-pin.
        p.x = 160.0;
        p.y = 176.0;
        // Mount 62 frame 0: player_offset_hitbox = -10 + 4 = -6.
        assert_eq!(p.mount.player_offset_hitbox(), -6);
        // By hand: loc = (160 + 10 + (22 - 4), 176 + 24 - 6) = (188, 194);
        // remaining 11/22 = 0.5 → num = 0.5*44*1.2 - 10 = 16.4 → loc.x
        // 171.6; umbrella nudge -6 → 165.6. Hitbox: x 165, y 194-44=150,
        // w 44*1.4=61, h 44*0.6=26; y += 26 → 176; umbrella h 40, w 51.
        // Center = (165+25, 176+20) = (190, 196) → tile (11, 12).
        let l = chillet_swing_light(&p, 946, 0, 44.0, 44.0).expect("the umbrella lights");
        assert_eq!(l, (11, 12, [0.25, 0.05, 0.3]));
        // Style-1 placement would have put the centre at (196, 156) → (12, 9).
        assert_ne!(l.0, 12);
        // Past two thirds `dontAttack` skips EmitUseVisuals (`:45640-45644`).
        p.frame_inputs.swing_anim = 15.0 / 60.0;
        assert!(chillet_swing_light(&p, 946, 0, 44.0, 44.0).is_none(), "wind-up");
    }

    #[test]
    fn chillet_swing_light_reads_the_prefixed_item_scale() {
        // `Item.Prefix` scales `item.scale` (`Item.cs:577`); `GetAdjustedItemScale`
        // (`Player.cs:42970-42978`) reads the prefixed value.
        let mut p = player();
        p.x = 171.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_active = true;
        p.frame_inputs.swing_anim = 10.0 / 60.0;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        assert!(p.set_mount(62, false));
        p.x = 171.0;
        p.y = 176.0;
        // Middle third, Iron Broadsword 44x44: loc = (171+10+4, 176+8-6) =
        // (185, 178). Scale 1.0 → 44x44 rect, center (185+22, 178-44+22) =
        // (207, 156) → tile (12, 9). Massive (prefix 2, ×1.18) → 51x51,
        // center (185+25, 178-51+25) = (210, 152) → tile (13, 9).
        assert_eq!(chillet_swing_light(&p, 4, 0, 44.0, 44.0).map(|l| (l.0, l.1)), Some((12, 9)));
        assert_eq!(
            chillet_swing_light(&p, 4, 2, 44.0, 44.0).map(|l| (l.0, l.1)),
            Some((13, 9))
        );
        // The prefixed batch entry threads the prefix through.
        let batch = player_lights_b_prefixed(&p, 4, 2, 44.0, 44.0);
        assert!(batch.contains(&(13, 9, [0.25, 0.05, 0.3])));
    }

    #[test]
    fn swing_ticks_round_the_seconds_timer() {
        // C# compares integer `itemAnimation` in double (`Player.cs:45613`,
        // `:45623`, `:45640`); the port's seconds timer decays by dt and
        // drifts just below the tick (`0.29999997 s * 60 = 17.999998`).
        let below = 6.9999f32 / 60.0;
        assert_eq!((below * 60.0) as i32, 6, "truncating cast is one tick low");
        assert_eq!(anim_ticks(below), 7);
        // The swing placement crosses the 0.666 boundary on that tick:
        // max 20 → middle third at anim 7 (Y 176 + 10), END third at 6
        // (Y 176 + 24). Frame 24x28, unmounted.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        p.frame_inputs.swing_anim = below;
        let loc = swing_placement(&p, 4, 24.0, 28.0).expect("placement");
        assert_eq!((loc.x, loc.y), (172.0, 186.0));
    }

    #[test]
    fn the_batch_is_empty_for_a_plain_idle_player() {
        let p = player();
        assert!(player_lights_b(&p, 0, 0.0, 0.0).is_empty());
    }

    // W4-e7 DOC-SWEEP lane 23 — the Snapping Stone trio's ready lights
    // (`Player.cs:24749-24763`). WRITTEN NOT RUN (code-only).

    #[test]
    fn snapping_stone_lights_each_member_at_the_centre() {
        // At (160, 176) with the 20x42 body the centre is (170, 197) →
        // quotient tile (10, 12). Each worn member adds its own colour.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        assert!(snapping_stone_lights(&p).is_empty(), "nothing worn");
        p.acc_snapping_stone = true;
        assert_eq!(snapping_stone_lights(&p), vec![(10, 12, [0.1, 0.25, 0.4])]);
        p.acc_snapping_stone = false;
        p.acc_pyroclast = true;
        assert_eq!(snapping_stone_lights(&p), vec![(10, 12, [0.4, 0.25, 0.1])]);
        p.acc_pyroclast = false;
        p.acc_armlet_of_ruin = true;
        assert_eq!(snapping_stone_lights(&p), vec![(10, 12, [0.2, 0.25, 0.6])]);
    }

    #[test]
    fn snapping_stone_lights_stack_independent_members() {
        // `:24751-24762` — three independent `if`s: wearing two members
        // lights both, in the C#'s SnappingStone → Pyroclast → Armlet order.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.acc_snapping_stone = true;
        p.acc_armlet_of_ruin = true;
        assert_eq!(
            snapping_stone_lights(&p),
            vec![(10, 12, [0.1, 0.25, 0.4]), (10, 12, [0.2, 0.25, 0.6])]
        );
    }

    #[test]
    fn snapping_stone_lights_gate_on_the_cooldown() {
        // `accSnappingStoneLightUp` = `cooldown == 0` (`:3378-3386`): a
        // non-zero cooldown (the strike lockout) suppresses every light.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.acc_snapping_stone = true;
        p.acc_pyroclast = true;
        p.acc_armlet_of_ruin = true;
        assert_eq!(snapping_stone_lights(&p).len(), 3, "ready");
        p.acc_snapping_stone_cooldown = 360;
        assert!(snapping_stone_lights(&p).is_empty(), "the strike lockout");
        p.acc_snapping_stone_cooldown = 1;
        assert!(snapping_stone_lights(&p).is_empty(), "still cooling");
        p.acc_snapping_stone_cooldown = 0;
        assert_eq!(snapping_stone_lights(&p).len(), 3, "recharged");
    }

    #[test]
    fn snapping_stone_lights_join_the_batch() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.acc_pyroclast = true;
        let batch = player_lights_b(&p, 0, 0.0, 0.0);
        assert!(batch.contains(&(10, 12, [0.4, 0.25, 0.1])), "the trio rides the batch");
    }

    #[test]
    fn swing_placement_reads_the_live_player_width() {
        // `Player.cs:51450`/`:51481`/`:51537` read the live `width * 0.5f`;
        // mount 55 (Rat) / 61 (Pixie) shrink it to 14 / 8
        // (`Mount.cs:6328-6329`). Middle third, frame 24x28: x = 160 + width/2
        // + (12 - 10).
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        p.frame_inputs.swing_anim = 6.9999 / 60.0;
        assert_eq!(
            swing_placement(&p, 4, 24.0, 28.0).map(|v| (v.x, v.y)),
            Some((172.0, 186.0)),
            "width 20 (live default)"
        );
        p.width = 14.0; // Rat (mount 55) override
        assert_eq!(
            swing_placement(&p, 4, 24.0, 28.0).map(|v| (v.x, v.y)),
            Some((169.0, 186.0)),
            "live width 14, not the WIDTH constant"
        );
        p.width = 8.0; // Pixie (mount 61) override
        assert_eq!(
            swing_placement(&p, 4, 24.0, 28.0).map(|v| v.x),
            Some(166.0),
            "live width 8"
        );
    }

    #[test]
    fn swing_lights_gate_on_just_dropped_and_allowed_to_hold() {
        // `Player.cs:43257-43265`: ItemCheck_OwnerOnlyCode (and the
        // use-visual lights inside it) runs only under
        // `!JustDroppedAnItem && IsAllowedToHoldItems`; mounts 55/56/61 clear
        // `IsAllowedToHoldItems` (`Mount.cs:5201-5209`).
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.frame_inputs.swing_active = true;
        p.frame_inputs.swing_anim = 10.0 / 60.0;
        p.frame_inputs.swing_anim_max = 20.0 / 60.0;
        assert!(p.set_mount(62, false));
        assert!(chillet_swing_light(&p, 4, 0, 32.0, 32.0).is_some());
        assert!(phase_blade_light(&p, 198, 40.0, 40.0).is_some());
        p.just_dropped_an_item = true;
        assert!(chillet_swing_light(&p, 4, 0, 32.0, 32.0).is_none(), "drop tick");
        assert!(phase_blade_light(&p, 198, 40.0, 40.0).is_none(), "drop tick");
        p.just_dropped_an_item = false;
        assert!(p.set_mount(61, false), "the Pixie mounts");
        assert!(phase_blade_light(&p, 198, 40.0, 40.0).is_none(), "mount 61 holds nothing");
    }
}
