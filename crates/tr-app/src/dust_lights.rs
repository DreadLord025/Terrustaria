//! The Dust `Lighting.AddLight` sources (`S1-E-5`, dust family).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:161-167`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-57`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:211-238`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the item family
//! (`entity_lights.rs::item_light`) and the NPC family
//! (`npc_lights.rs::npc_light`); the tile-anchor vocabulary is shared from
//! there too.
//!
//! Ported here: the RNG-free `AddLight` arms of `Dust.UpdateDust`'s FIRST
//! ladder — the standalone per-type statements between the `:485` move and
//! the `:895` torch-family chain, the torch/fire family itself
//! (`Dust.cs:895-1097`) and the Sandnado arm (`:1111-1127`). 42 of the dust
//! family's 94 call sites. Every dust arm anchors on the dust's own
//! `position` — `(int)(dust.position.X / 16f)` per axis, i.e. the
//! [`XAnchor::Center`] form with a zero box (a dust has no width/height);
//! for the arms whose `AddLight` precedes their `customData` follower
//! (`325/86-92/286/263/264/182/261/43`, A05-0018) the anchor is the
//! AddLight-time `Dust::arm_light_pos` stamp, since the follower moves the
//! stored `position` after the light.
//!
//! # What stays dropped, exactly
//!
//! * **No arm here draws RNG and none mutates the dust.** The `Main.rand`
//!   arms (235's `Next(-100,101)` pair `:890`, 159's `Next(2)` tail `:1142`,
//!   and every rand-bearing arm of the second chain) are skipped wholesale,
//!   so the stream position is untouched — the same rule the item/NPC
//!   families follow. The scale/velocity mutations that share an arm with a
//!   light (206's `scale -= 0.1f` `:815`, 174's `scale -= 0.01f` `:880`, the
//!   family's `velocity.Y += 0.05f` `:899`) belong to the per-type chain
//!   (`tr_core::dust_physics::type_chain`, WIRED as the `type_arm` hook at
//!   W4-d50): the feed reads the POST-update pool record, so each arm undoes
//!   only what the chain did AFTER its C# `AddLight`. Every first-ladder
//!   light precedes the generic fadeIn ramp/burn-out (`Dust.cs:2158-2206`)
//!   and, for `noGravity` dust with `fadeIn == 0`, the final `:2412-2419`
//!   tail (`scale -= 0.04f`, `particles.rs` `update_dust`, `Dust.cs:2412-2419`),
//!   so [`pre_ramp_scale`] (the bare-record fallback) inverts both steps once
//!   and each arm adds its own
//!   order: 206/174 read it directly (the chain's decrement matches the C#
//!   arm's), 230 recovers the PRE-increment value (the C# light reads it
//!   before `:658`), 309 recovers the PRE-shrink (`/ 0.97`, the light
//!   precedes `:497`), 261 additionally undoes the drift (`:726-735`:
//!   -0.0025, the fadeIn-gated +0.0025).
//! * **`customData` is carried per tag kind** on the `Dust` record
//!   (`custom_color`/`custom_npc`/`custom_vec`/`custom_int`/`custom_float`/
//!   `custom_player` in `particles.rs`): the 75 (CursedTorch) arm's
//!   `customData is float` branch (`:940-943`, `num60 * (float)customData`)
//!   reads [`Dust::custom_float`]; `None` takes the `else` (`:946`). The
//!   follower halves (325/86-92/263/264/182/261/230's `position += owner
//!   delta`) are position mutations, not lights — S1-E-3.
//! * **The second chain's lights (`Dust.cs:1128-2389`, the other 52 sites)**
//!   live in `dust_lights_b.rs` (`feed_dust_chain_lights`, 42 + 52 = the
//!   family's 94 sites), fed immediately after this feed in
//!   `app/frame/draw.rs` in the same slot order; they are NOT dropped. (213/
//!   260's own light at `:800` is in the FIRST ladder and is ported here — the
//!   minecart wheel sparks glow.)
//!
//! The feed runs in the frame pass (`app/frame/draw.rs`) beside the item and
//! NPC feeds, after the step, in `Main.dust` slot order — the same order
//! `UpdateDust` walks (`Dust.cs:439`). Slots past `maxDustToDraw` were
//! already deactivated by the update pass (`Dust.cs:2470-2473`,
//! `particles.rs`), so for those the active check agrees. For the
//! `i < maxDustToDraw` branch it does NOT: the C# body has no `continue`
//! after its in-body kills (`:449-452` `scale > 10`, `:453` ChildSafety,
//! `:2420-2423` below the screen, `:2465-2468` the `num117` floor), so a dust
//! that dies during the tick still runs its light arm once. The feed
//! therefore keys on the per-tick [`Dust::lit`] flag `particles.rs`'s
//! `update_dust` writes (true when the slot ran the `UpdateDust` body this
//! tick, cleared on dead slots and on recycled spawns), reproducing that
//! final-tick light.

use tr_core::lighting::LightParams;
use tr_core::particles::{DUST_SENTINEL, Dust, DustPool};
use tr_core::tile_light::torch_color;

use crate::entity_lights::{EntityLights, XAnchor, tile_x, tile_y};

/// The C# cap idiom `if (num > m) num = m;` — not `f32::min`, which resolves
/// NaN differently; the port mirrors the branch.
#[inline]
fn cap(v: f32, m: f32) -> f32 {
    if v > m { m } else { v }
}

/// The `Dust.UpdateDust` generic fadeIn tail (`Dust.cs:2158-2206`, the chain's
/// `dust_physics::type_chain` blocks at `dust_physics.rs:902-941`): every
/// first-ladder `AddLight` fires BEFORE it, so the POST-update pool record the
/// feed reads has already been offset by one step. Invert that step here:
///
/// * live `fadeIn` in (0,100): 46 and the minecart sparks grow +0.1, the
///   generic arm +0.03;
/// * `fadeIn == 0` (or >= 100): 304 skips the burn-out, the sparks lose 0.2,
///   the rest 0.01. Afterwards the `Dust.cs:2412-2419` final `else if`
///   (`dust.type != 304 && dust.noGravity`, `dust.fadeIn == 0f`) takes a
///   further `scale -= 0.04f` (`particles.rs` `update_dust`, `Dust.cs:2412-2419`),
///   so every non-304
///   `noGravity` dust with `fadeIn == 0` recovers another +0.04 here.
///
/// 235's `+0.007` plus the player-distance damping is not invertible from the
/// record and 235 has no arm in this module. This function is only the
/// BARE-RECORD fallback (no stamped scratch): a ramp tick that crosses `fadeIn`
/// (PRE in (0,100), POST 0) is indistinguishable from a spawn-time 0 here.
/// The live path reads [`Dust::arm_light_scale`], stamped by
/// `dust_physics::type_chain` before the fadeIn branch (`Dust.cs:2158`), so the
/// crossing tick (PRE in (0,100) → POST 0) is exact: the stamp is the arm's
/// AddLight-time scale itself (neither the ramp increment nor the
/// burn-out/noGravity tail is in it).
fn pre_ramp_scale(d: &Dust) -> f32 {
    if d.fade_in > 0.0 && d.fade_in < 100.0 {
        match d.dust_type {
            46 | 213 | 260 => d.scale - 0.1,
            _ => d.scale - 0.03,
        }
    } else if d.dust_type == 304 {
        d.scale
    } else if d.dust_type == 213 || d.dust_type == 260 {
        // `:2198-2201` −0.2, then `:2412-2419` −0.04 (`fadeIn == 0` only).
        d.scale + 0.2 + if d.no_gravity && d.fade_in == 0.0 { 0.04 } else { 0.0 }
    } else {
        // `:2204` −0.01, then `:2412-2419` −0.04 (`fadeIn == 0` only).
        d.scale + 0.01 + if d.no_gravity && d.fade_in == 0.0 { 0.04 } else { 0.0 }
    }
}

/// `Lighting.AddLight(int i, int j, int torchID, float lightAmount)`
/// (`Lighting.cs:149-153`): `TorchID.TorchColor(torchID)` scaled per channel
/// by `lightAmount`.
#[inline]
fn torch_rgb(id: i32, amount: f32, p: &LightParams) -> [f32; 3] {
    let c = torch_color(id, p);
    [c[0] * amount, c[1] * amount, c[2] * amount]
}

/// The torch/fire family chain (`Dust.cs:895-1097`): the shared
/// `!noLight && !noLightEmittance` gate, `num30 = scale * 1.4f`, then the
/// per-type cap + colour. The `velocity.Y += 0.05f` gravity half (`:899`)
/// and the 228/229/279 follower half (`:901-922`) are mutations — S1-E-3's.
/// `pre` is [`pre_ramp_scale`]'s PRE-tail scale — the family light precedes
/// the `:2158-2206` tail.
fn torch_family_light(d: &Dust, pre: f32, p: &LightParams) -> Option<[f32; 3]> {
    // `:923` — the gate wraps the whole light block.
    if d.no_light || d.no_light_emittance {
        return None;
    }
    let mut num30 = pre * 1.4; // `:925`
    let rgb = match d.dust_type {
        // `:926-933` — WaterCandle: cap 1, (0.1, 0.4, 1).
        29 => {
            num30 = cap(num30, 1.0);
            [num30 * 0.1, num30 * 0.4, num30]
        }
        // `:934-948` — CursedTorch: cap 1, torch id 8. A float `customData`
        // (`Dust::custom_float`) multiplies the amount (`:940-943`); the
        // `else` (`:946`) uses `num30` unscaled.
        75 => {
            num30 = cap(num30, 1.0);
            let amount = match d.custom_float {
                Some(cd) => num30 * cd,
                None => num30,
            };
            torch_rgb(8, amount, p)
        }
        // `:949-956` — IchorTorch: torch id 11.
        169 => {
            num30 = cap(num30, 1.0);
            torch_rgb(11, num30, p)
        }
        // `:957-964` — IceTorch: torch id 9.
        135 => {
            num30 = cap(num30, 1.0);
            torch_rgb(9, num30, p)
        }
        // `:965-972` — OrangeTorch: torch id 10.
        158 => {
            num30 = cap(num30, 1.0);
            torch_rgb(10, num30, p)
        }
        // `:973-980` — GoldFlame: (0.7, 0.65, 0.3).
        228 => {
            num30 = cap(num30, 1.0);
            [num30 * 0.7, num30 * 0.65, num30 * 0.3]
        }
        // `:981-988` — Vortex: (0.3, 0.65, 0.7).
        229 => {
            num30 = cap(num30, 1.0);
            [num30 * 0.3, num30 * 0.65, num30 * 0.7]
        }
        // `:989-996` — PinkTorch: torch id 15.
        242 => {
            num30 = cap(num30, 1.0);
            torch_rgb(15, num30, p)
        }
        // `:997-1005` — DesertTorch: torch id 16, amount * 0.95.
        293 => {
            num30 = cap(num30, 1.0);
            torch_rgb(16, num30 * 0.95, p)
        }
        // `:1006-1013` — CoralTorch: torch id 17.
        294 => {
            num30 = cap(num30, 1.0);
            torch_rgb(17, num30, p)
        }
        // `:1014-1021` — the seven basic torches 59-65: cap 0.8 (not 1),
        // torch id `1 + type - 59`.
        59..=65 => {
            num30 = cap(num30, 0.8);
            torch_rgb(1 + d.dust_type - 59, num30, p)
        }
        // `:1022-1030` — Flare: *1.3 THEN cap 1, (1, 0.45, 0.2).
        127 => {
            num30 *= 1.3;
            num30 = cap(num30, 1.0);
            [num30, num30 * 0.45, num30 * 0.2]
        }
        // `:1031-1039` — BlueFlare: *1.3 THEN cap 1, (0.2, 0.45, 1).
        187 => {
            num30 *= 1.3;
            num30 = cap(num30, 1.0);
            [num30 * 0.2, num30 * 0.45, num30]
        }
        // `:1040-1047` — CorruptTorch: torch id 18.
        295 => {
            num30 = cap(num30, 1.0);
            torch_rgb(18, num30, p)
        }
        // `:1048-1055` — CrimsonTorch: torch id 19.
        296 => {
            num30 = cap(num30, 1.0);
            torch_rgb(19, num30, p)
        }
        // `:1056-1063` — HallowedTorch: torch id 20.
        297 => {
            num30 = cap(num30, 1.0);
            torch_rgb(20, num30, p)
        }
        // `:1064-1071` — JungleTorch: torch id 21.
        298 => {
            num30 = cap(num30, 1.0);
            torch_rgb(21, num30, p)
        }
        // `:1072-1079` — MushroomTorch: torch id 22.
        307 => {
            num30 = cap(num30, 1.0);
            torch_rgb(22, num30, p)
        }
        // `:1080-1087` — ShimmerTorch: torch id 23 (animated, rides
        // `LightParams::mouse_text_color`).
        310 => {
            num30 = cap(num30, 1.0);
            torch_rgb(23, num30, p)
        }
        // `:1088-1095` — the else arm (Torch 6, SilverFlame 279, Terragrim
        // 302): cap 0.6, (1, 0.65, 0.4).
        _ => {
            num30 = cap(num30, 0.6);
            [num30, num30 * 0.65, num30 * 0.4]
        }
    };
    Some(rgb)
}

/// The `Dust.UpdateDust` light contribution of one dust record this tick,
/// or `None`. Pure: no RNG, no mutation (module docs). `p` resolves the
/// animated torch colours (demon 65, shimmer 310) exactly as the item
/// family's torch arm does.
pub(crate) fn dust_light(d: &Dust, p: &LightParams) -> Option<(i32, i32, [f32; 3])> {
    // The standalone arms of the FIRST ladder, in source order
    // (`Dust.cs:491-887`). Each type matches at most one arm, so the match
    // is the ladder's dispatch; the family chain (`:895`) and the Sandnado
    // arm (`:1111`) follow it in the C#'s else-if order.
    // Every first-ladder arm's `AddLight` precedes the generic fadeIn
    // ramp/burn-out (`Dust.cs:2158-2206`), so the pool record is already
    // offset by it: recover the PRE-tail scale once and let each arm add
    // only its own C# order (see [`pre_ramp_scale`]).
    // The live path carries the exact AddLight-time scale stamped by
    // `dust_physics::type_chain` (`Dust::arm_light_scale`); only a bare
    // record (no stamped scratch) falls back to inverting the POST record.
    let pre = d.arm_light_scale.unwrap_or_else(|| pre_ramp_scale(d));
    let rgb: [f32; 3] = match d.dust_type {
        // `:491-498` — ShimmerSpark: `color/255 * scale` per channel, the
        // `AddLight(Vector2, r, g, b)` overload (`Lighting.cs:144-147`).
        // The light reads the PRE-shrink scale (`:496` precedes `:497`'s
        // `scale *= 0.97f`, now the chain's): recover it from the
        // PRE-tail scale.
        309 => {
            // Stamped: the entry scale IS the pre-shrink light scale; bare
            // record: undo `*= 0.97` on the PRE-tail scale.
            let shrink = d.arm_light_scale.unwrap_or(pre / 0.97);
            [
                d.color.r as f32 / 255.0 * shrink,
                d.color.g as f32 / 255.0 * shrink,
                d.color.b as f32 / 255.0 * shrink,
            ]
        }
        // `:499-515` — PinkPhaseblade: gate both flags, `scale*0.6` cap 1,
        // quadratic (1.05, 0.1, 0.4).
        325 => {
            if d.no_light || d.no_light_emittance {
                return None;
            }
            let num4 = cap(pre * 0.6, 1.0);
            [
                num4 * (num4 * 1.05),
                num4 * (num4 * 0.1),
                num4 * (num4 * 0.4),
            ]
        }
        // `:530-575` — the gem dusts 86-92 + OrangeStainedGlass 286: gate
        // both flags, `scale*0.6` cap 1, then the `type - 85` switch. The
        // switch has no case 7 (GemDiamond is 91 = case 6; the unnamed 92
        // falls through) and no case 201 (286), so both keep the
        // unmultiplied white `num5 * num5`.
        86..=92 | 286 => {
            if d.no_light || d.no_light_emittance {
                return None;
            }
            let num5 = cap(pre * 0.6, 1.0);
            let (mut num7, mut num8, mut num9) = (num5, num5, num5);
            match d.dust_type - 85 {
                // `:543-547` — Sapphire (88): (0, 0.1, 1.3).
                3 => {
                    num7 *= 0.0;
                    num8 *= 0.1;
                    num9 *= 1.3;
                }
                // `:548-552` — Ruby (90): (1, 0.1, 0.1).
                5 => {
                    num7 *= 1.0;
                    num8 *= 0.1;
                    num9 *= 0.1;
                }
                // `:553-557` — Emerald (89): (0, 1, 0.1).
                4 => {
                    num7 *= 0.0;
                    num8 *= 1.0;
                    num9 *= 0.1;
                }
                // `:558-562` — Amethyst (86): (0.9, 0, 0.9).
                1 => {
                    num7 *= 0.9;
                    num8 *= 0.0;
                    num9 *= 0.9;
                }
                // `:563-567` — Diamond (91): (1.3, 1.3, 1.3).
                6 => {
                    num7 *= 1.3;
                    num8 *= 1.3;
                    num9 *= 1.3;
                }
                // `:568-572` — Topaz (87): (0.9, 0.9, 0).
                2 => {
                    num7 *= 0.9;
                    num8 *= 0.9;
                    num9 *= 0.0;
                }
                _ => {}
            }
            [num5 * num7, num5 * num8, num5 * num9]
        }
        // `:592-596` — AmberBolt: gate `!noLight` ONLY (no emittance gate),
        // `(0.9, 0.6, 0) * scale * 0.6`, the Vector2 overload.
        262 => {
            if d.no_light {
                return None;
            }
            [
                0.9 * pre * 0.6,
                0.6 * pre * 0.6,
                0.0 * pre * 0.6,
            ]
        }
        // `:630-636` — PortalBolt/Trail: gate `!noLight` only,
        // `color.ToVector3() * scale * 0.4`.
        263 | 264 => {
            if d.no_light {
                return None;
            }
            [
                d.color.r as f32 / 255.0 * pre * 0.4,
                d.color.g as f32 / 255.0 * pre * 0.4,
                d.color.b as f32 / 255.0 * pre * 0.4,
            ]
        }
        // `:649-659` — type 230: NO gate, NO cap; `num10 = scale*0.6`,
        // multipliers (0.5, 0.9, 1). The colour is computed BEFORE the
        // `scale += 0.02f` (`:658`, now the chain's): the record carries the
        // incremented scale, so recover the PRE-increment value from the
        // PRE-tail scale (`pre - 0.02`).
        230 => {
            // Stamped: the entry scale IS the pre-increment light scale;
            // bare record: undo the chain's `+= 0.02` on the PRE-tail scale.
            let num10 = d.arm_light_scale.unwrap_or(pre - 0.02) * 0.6;
            [num10 * (num10 * 0.5), num10 * (num10 * 0.9), num10 * num10]
        }
        // `:675-689` — type 172: `scale*0.5` cap 1, (0, 0.25, 1).
        172 => {
            let num15 = cap(pre * 0.5, 1.0);
            [num15 * (num15 * 0.0), num15 * (num15 * 0.25), num15 * num15]
        }
        // `:690-707` — type 182: gate `!noLight` only, `scale*0.25` cap 1,
        // (1, 0.2, 0.1). The `rotation++` is S1-E-3's.
        182 => {
            if d.no_light {
                return None;
            }
            let num16 = cap(pre * 0.25, 1.0);
            [num16 * num16, num16 * (num16 * 0.2), num16 * (num16 * 0.1)]
        }
        // `:715-725` — AncientLight: gate both flags, `scale*0.3` cap 1,
        // `(0.4, 0.6, 0.7) * num17`, the Vector2 overload. The light reads
        // the PRE-drift scale (`:724` precedes the `:726-735` noGravity
        // grow + the −0.0025 shrink, now the chain's): undo the net drift
        // on the POST-update record (research/69 §5 retire, the 261 key).
        // The generic tail (`:2158-2206`) runs AFTER the light too: a live
        // `fadeIn` in (0,100) takes the ramp's +0.03 (`:2187-2190`); a
        // `fadeIn` of 0 or >= 100 takes the burn-out's -0.01 (`:2202-2205`).
        // (`dust_physics`'s `w4_d50_the_261_ancient_light_drift_and_damp`
        // pins both post values: 0.99 and 1.0275 from a pre-light 1.0.)
        // Only the POST `fadeIn` survives on the record, so invert by it:
        //   (0,100): ramp tick - no grow, -0.0025 +0.03
        //   == 0 && noGravity: grow +0.0025 -0.0025, then -0.01, then the
        //       second-chain `:2412-2419` tail -0.04 (`type != 304`, `fadeIn == 0`)
        //   else (== 0 w/ gravity, or >= 100): -0.0025 -0.01
        // A ramp tick that crosses `fadeIn` (PRE in (0,100), POST 0) is
        // indistinguishable from a spawn-time 0 - one tick per life.
        261 => {
            if d.no_light || d.no_light_emittance {
                return None;
            }
            // Stamped: the entry scale IS the pre-drift light scale (the
            // stamp is taken before the drift and before the fadeIn branch).
            let pre = d.arm_light_scale.unwrap_or_else(|| {
                if d.fade_in > 0.0 && d.fade_in < 100.0 {
                    d.scale - 0.03 + 0.0025
                } else if d.fade_in == 0.0 && d.no_gravity {
                    d.scale + 0.01 + 0.04
                } else {
                    d.scale + 0.0025 + 0.01
                }
            });
            let num17 = cap(pre * 0.3, 1.0);
            [0.4 * num17, 0.6 * num17, 0.7 * num17]
        }
        // `:742-756` — CrystalPulse: `scale*0.35` cap 1, (0.9, 0.1, 0.75).
        254 => {
            let num18 = cap(pre * 0.35, 1.0);
            [
                num18 * (num18 * 0.9),
                num18 * (num18 * 0.1),
                num18 * (num18 * 0.75),
            ]
        }
        // `:757-771` — CrystalPulse2: `scale*0.25` cap 1, same colour.
        255 => {
            let num19 = cap(pre * 0.25, 1.0);
            [
                num19 * (num19 * 0.9),
                num19 * (num19 * 0.1),
                num19 * (num19 * 0.75),
            ]
        }
        // `:780-801` — the minecart Sparks (213) and SparksMech (260):
        // `num20 = scale / 2.5 * 0.2`, the base vector /255 THEN cap num20
        // at 1 THEN multiply. 213 = (255, 217, 48), 260 = (255, 48, 48).
        // The `rotation = 0f` is S1-E-3's (the port's 213 arm already
        // rebuilds rotation, `minecart.rs`).
        213 | 260 => {
            let num20 = pre / 2.5 * 0.2;
            let base = if d.dust_type == 213 {
                [255.0f32, 217.0, 48.0]
            } else {
                [255.0f32, 48.0, 48.0]
            };
            let num20 = cap(num20, 1.0);
            [
                base[0] / 255.0 * num20,
                base[1] / 255.0 * num20,
                base[2] / 255.0 * num20,
            ]
        }
        // `:802-812` — Chlorophyte: `scale*0.2`, NO cap, (0.25, 1, 0.5).
        157 => {
            let num21 = pre * 0.2;
            [num21 * (num21 * 0.25), num21 * num21, num21 * (num21 * 0.5)]
        }
        // `:813-824` — type 206: the C# decrements `scale -= 0.1f` FIRST
        // (`:815`), then lights from the new scale. The decrement is the
        // chain's now (W4-d50 wiring), so the arm reads the PRE-tail scale
        // directly — the C# order (decrement, then light) already holds.
        206 => {
            let num22 = pre * 0.4;
            [num22 * (num22 * 0.1), num22 * (num22 * 0.6), num22 * num22]
        }
        // `:825-835` — type 163: `scale*0.25`, (0.25, 1, 0.05).
        163 => {
            let num23 = pre * 0.25;
            [
                num23 * (num23 * 0.25),
                num23 * num23,
                num23 * (num23 * 0.05),
            ]
        }
        // `:836-846` — type 205: `scale*0.25`, (1, 0.05, 1).
        205 => {
            let num24 = pre * 0.25;
            [num24 * num24, num24 * (num24 * 0.05), num24 * num24]
        }
        // `:847-857` — IchorSplash: `scale*0.5`, (1, 1, 0.05).
        170 => {
            let num25 = pre * 0.5;
            [num25 * num25, num25 * num25, num25 * (num25 * 0.05)]
        }
        // `:858-867` — UltraBrightTorch: torch id 12 at `scale*0.6`, NO
        // cap. `num57`/`num58` (`:862-865`) are computed and unused in the
        // C# — dead, not ported.
        156 => torch_rgb(12, pre * 0.6, p),
        // `:868-873` — BoneTorch: gate `!noLightEmittance` ONLY (no noLight
        // gate), torch id 13 at `scale*0.6`, NO cap.
        234 => {
            if d.no_light_emittance {
                return None;
            }
            torch_rgb(13, pre * 0.6, p)
        }
        // `:878-887` — InfernoFlame: `scale -= 0.01f` FIRST (`:880`), then
        // `num29 = scale*1` cap 0.6, (1, 0.4, 0). The decrement is the
        // chain's now (W4-d50 wiring), so the arm reads the PRE-tail scale
        // directly — the C# order already holds.
        174 => {
            let num29 = cap(pre, 0.6);
            [num29, num29 * 0.4, 0.0]
        }
        // `:895-1097` — the torch/fire family (its own else-if chain after
        // the rand-drawing 235 arm, which is skipped wholesale).
        228
        | 279
        | 229
        | 6
        | 242
        | 135
        | 127
        | 187
        | 75
        | 169
        | 29
        | 59..=65
        | 158
        | 293..=298
        | 302
        | 307
        | 310 => match torch_family_light(d, pre, p) {
            Some(rgb) => rgb,
            None => return None,
        },
        // `:1111-1121` — Sandnado: gate `!noLight` only, `scale*1.4` cap 1,
        // `(0.7, 0.65, 0.3) * num31`, the Vector2 overload. The customData
        // velocity half (`:1122-1126`) is dropped with the field.
        269 => {
            if d.no_light {
                return None;
            }
            let num31 = cap(pre * 1.4, 1.0);
            [0.7 * num31, 0.65 * num31, 0.3 * num31]
        }
        _ => return None,
    };
    // Every arm anchors `(int)(position / 16f)` per axis — the Center form
    // with a zero box (the dust position IS the anchor; no width/height).
    // A05-0018 / `Dust.cs:514`/`:574`/`:635`/`:706`/`:724`/`:1516`: these
    // arms light BEFORE their `customData` Player/Projectile follower moves
    // `position` (`:516-528`, `:576-591`, `:637-647`, `:708-713`, `:736-740`,
    // `:1518-1522`), so anchor on the AddLight-time stamp `arm_light_pos`
    // (bare test record: stored position). 27/45 and 267 push first and read
    // the stored position.
    let pos = match d.dust_type {
        325 | 86..=92 | 286 | 263 | 264 | 182 | 261 | 43 => {
            d.arm_light_pos.unwrap_or(d.position)
        }
        _ => d.position,
    };
    Some((
        tile_x(pos, 0.0, XAnchor::Center),
        tile_y(pos, 0.0, XAnchor::Center),
        rgb,
    ))
}

/// The dust family's feed: walk the pool in `Main.dust` slot order
/// (`Dust.cs:439`) and append every active dust's contribution to the shared
/// [`EntityLights`] pair. Pure over the pool — no RNG parameter exists, so
/// the feed cannot move any stream (the witness test pins the pool update's
/// draws around it).
pub(crate) fn feed_dust_lights(pool: &DustPool, p: &LightParams, lights: &mut EntityLights) {
    for d in pool.slots().iter().take(DUST_SENTINEL) {
        // `lit` is the per-tick "ran the UpdateDust body" flag
        // (`particles.rs::update_dust`): a dust the body deactivated (below
        // the screen, `scale > 10`, ChildSafety, the floor) still lit in C#
        // — the AddLight arms precede the kills and there is no `continue`.
        if !d.lit {
            continue;
        }
        if let Some((x, y, rgb)) = dust_light(d, p) {
            lights.add(x, y, rgb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use tr_core::UnifiedRandom;
    use tr_core::particles::{Color, UpdateCtx};

    fn params() -> LightParams {
        let mut p = LightParams::default();
        p.demon_torch = 1.0;
        p.disco = [255, 0, 0];
        p
    }

    fn dust(ty: i32, scale: f32, pos: Vec2) -> Dust {
        Dust {
            active: true,
            dust_type: ty,
            scale,
            position: pos,
            // A bare test record stands for a dust that ran the update body
            // this tick (the feed keys on `lit`, not `active`).
            lit: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_plain_torch_dust_takes_the_else_arm_cap_06() {
        // `:1088-1095` — type 6 at scale 1: num30 = 1.4 -> cap 0.6,
        // (0.6, 0.39, 0.24). Position (160, 176) -> tile (10, 11).
        let (x, y, rgb) =
            dust_light(&dust(6, 1.0, Vec2::new(160.0, 176.0)), &params()).expect("torch 6 lights");
        assert_eq!((x, y), (10, 11));
        assert_eq!(rgb, [0.6, 0.6 * 0.65, 0.6 * 0.4]);
    }

    #[test]
    fn the_basic_torch_dusts_cap_at_08_and_ride_the_torch_table() {
        // `:1014-1021` — 59 (BlueTorch) -> torch id 1, cap 0.8:
        // TORCH_LIGHT[1] = [0, 0.1, 1.3] * 0.8.
        let p = params();
        let got = dust_light(&dust(59, 1.0, Vec2::ZERO), &p).unwrap().2;
        assert_eq!(got, torch_rgb(1, 0.8, &p));
        assert_eq!(got, [0.0, 0.1 * 0.8, 1.3 * 0.8]);
        // 65 (DemonTorch) -> torch id 7, the animated ramp.
        let mut p1 = params();
        p1.demon_torch = 1.0;
        assert_eq!(
            dust_light(&dust(65, 1.0, Vec2::ZERO), &p1).unwrap().2,
            [0.5 * 0.8, 0.3 * 0.8, 1.0 * 0.8]
        );
        p1.demon_torch = 0.0;
        assert_eq!(
            dust_light(&dust(65, 1.0, Vec2::ZERO), &p1).unwrap().2,
            [1.0 * 0.8, 0.3 * 0.8, 0.5 * 0.8]
        );
    }

    #[test]
    fn the_cursed_torch_dust_takes_both_custom_data_branches() {
        // `:934-948` — 75: cap 1, torch id 8 = [1.0, 1.6, 0.5]. Without a
        // float `customData` the `else` (`:946`) uses `num30`; with one the
        // `customData is float` branch (`:940-943`) uses `num30 * cd`.
        let got = dust_light(&dust(75, 1.0, Vec2::ZERO), &params()).unwrap().2;
        assert_eq!(got, [1.0, 1.6, 0.5]);
        // Record 0.5 (post-burn-out from 0.51): the PRE-tail scale is 0.51,
        // num30 = 0.714, under the cap.
        let n = (0.5f32 + 0.01) * 1.4;
        let got = dust_light(&dust(75, 0.5, Vec2::ZERO), &params()).unwrap().2;
        assert_eq!(got, [n, 1.6 * n, 0.5 * n]);
        // Float customData 0.5: the amount is `num30 * 0.5`.
        let mut d = dust(75, 0.5, Vec2::ZERO);
        d.custom_float = Some(0.5);
        let scaled = n * 0.5;
        let got = dust_light(&d, &params()).unwrap().2;
        assert_eq!(got, [scaled, 1.6 * scaled, 0.5 * scaled]);
    }

    #[test]
    fn the_flare_arms_multiply_13_before_capping() {
        // `:1022-1039` — 127/187: num30 = scale*1.4*1.3 THEN cap 1. Record 0.6
        // (the burn-out took the pre-light 0.61) gives 0.61*1.4 = 0.854,
        // *1.3 = 1.1102 -> cap 1.
        let p = params();
        assert_eq!(
            dust_light(&dust(127, 0.6, Vec2::ZERO), &p).unwrap().2,
            [1.0, 0.45, 0.2]
        );
        // Record 0.5 -> pre 0.51: 0.51*1.4*1.3 = 0.9282, under the cap.
        let n = (0.5f32 + 0.01) * 1.4 * 1.3;
        assert_eq!(
            dust_light(&dust(187, 0.5, Vec2::ZERO), &p).unwrap().2,
            [n * 0.2, n * 0.45, n]
        );
    }

    #[test]
    fn the_family_gate_is_both_flags() {
        // `:923` — either flag kills the family light.
        let p = params();
        let mut d = dust(6, 1.0, Vec2::ZERO);
        d.no_light = true;
        assert!(dust_light(&d, &p).is_none());
        d.no_light = false;
        d.no_light_emittance = true;
        assert!(dust_light(&d, &p).is_none());
    }

    #[test]
    fn the_single_flag_gates_differ_per_arm() {
        let p = params();
        // 262 (AmberBolt, `:592`) gates `!noLight` only — emittance alone
        // does NOT mute it. The record 1.0 carries the burn-out tail's
        // −0.01, so the light reads 1.01.
        let mut d = dust(262, 1.0, Vec2::ZERO);
        d.no_light_emittance = true;
        let pre = 1.0f32 + 0.01;
        assert_eq!(
            dust_light(&d, &p).unwrap().2,
            [0.9 * pre * 0.6, 0.6 * pre * 0.6, 0.0]
        );
        d.no_light = true;
        assert!(dust_light(&d, &p).is_none());
        // 234 (BoneTorch, `:868`) gates `!noLightEmittance` only — noLight
        // alone does NOT mute it. Torch id 13 = [0.95, 0.75, 1.3], amount
        // scale*0.6 with NO cap; record 2.0 -> pre 2.01 -> 1.206.
        let mut d = dust(234, 2.0, Vec2::ZERO);
        d.no_light = true;
        let amount = (2.0f32 + 0.01) * 0.6;
        assert_eq!(
            dust_light(&d, &p).unwrap().2,
            [0.95 * amount, 0.75 * amount, 1.3 * amount]
        );
        d.no_light_emittance = true;
        assert!(dust_light(&d, &p).is_none());
    }

    #[test]
    fn the_minecart_spark_lights_its_own_tile() {
        // `:780-801` — 213: the record 2.5 carries the burn-out's −0.2, so the
        // PRE-tail scale is 2.7: num20 = 2.7/2.5*0.2 = 0.216,
        // (255, 217, 48)/255 * 0.216. This is the port's live dust type
        // (`minecart.rs::spawn_spark`).
        let pre = 2.5f32 + 0.2;
        let n = pre / 2.5 * 0.2;
        let got = dust_light(&dust(213, 2.5, Vec2::new(160.0, 176.0)), &params()).unwrap();
        assert_eq!((got.0, got.1), (10, 11));
        assert_eq!(
            got.2,
            [255.0 / 255.0 * n, 217.0 / 255.0 * n, 48.0 / 255.0 * n]
        );
        // 260 (SparksMech) is the red variant.
        assert_eq!(
            dust_light(&dust(260, 2.5, Vec2::ZERO), &params())
                .unwrap()
                .2,
            [n, 48.0 / 255.0 * n, 48.0 / 255.0 * n]
        );
        // The cap: record 25 -> pre 25.2 -> num20 = 2.016 -> 1.
        assert_eq!(
            dust_light(&dust(213, 25.0, Vec2::ZERO), &params())
                .unwrap()
                .2,
            [1.0, 217.0 / 255.0, 48.0 / 255.0]
        );
    }

    #[test]
    fn negative_positions_truncate_the_quotient() {
        // `(int)(v / 16f)` truncates toward zero: -20/16 = -1.25 -> -1.
        let (x, y, _) = dust_light(&dust(213, 1.0, Vec2::new(-20.0, -20.0)), &params()).unwrap();
        assert_eq!((x, y), (-1, -1));
        // -4/16 = -0.25 -> 0 (the CenterTruncated form would differ only
        // after adding a half-box; a dust has none).
        let (x, y, _) = dust_light(&dust(6, 1.0, Vec2::new(-4.0, -4.0)), &params()).unwrap();
        assert_eq!((x, y), (0, 0));
    }

    #[test]
    fn the_gem_dust_switch_colours_and_the_default_white() {
        let p = params();
        // 88 (Sapphire, case 3): record 1.0 -> pre 1.01 -> num5 = 0.606
        // -> (0, n*0.1*n, n*1.3*n).
        let n = (1.0f32 + 0.01) * 0.6;
        assert_eq!(
            dust_light(&dust(88, 1.0, Vec2::ZERO), &p).unwrap().2,
            [0.0, n * (n * 0.1), n * (n * 1.3)]
        );
        // 92 (case 7) and 286 (case 201) have NO switch case: white n*n.
        assert_eq!(
            dust_light(&dust(92, 1.0, Vec2::ZERO), &p).unwrap().2,
            [n * n, n * n, n * n]
        );
        assert_eq!(
            dust_light(&dust(286, 1.0, Vec2::ZERO), &p).unwrap().2,
            [n * n, n * n, n * n]
        );
    }

    #[test]
    fn the_uncapped_arms_stay_uncapped() {
        let p = params();
        // 230 (`:649-659`): no gate, no cap. POST-update record 2.01 (the
        // chain's +0.02 then the tail's −0.01 from 2.0) -> pre-tail 2.02 ->
        // pre-increment 2.0 -> num10 = 1.2.
        let n = (2.01f32 + 0.01 - 0.02) * 0.6;
        assert_eq!(
            dust_light(&dust(230, 2.01, Vec2::ZERO), &p).unwrap().2,
            [n * (n * 0.5), n * (n * 0.9), n * n]
        );
        // 156 (`:858-867`): torch 12 at scale*0.6, no cap. Record 2.0 ->
        // pre-tail 2.01 -> amount 1.206.
        // `TorchID.cs:149` seeds Ultra Bright green at 1.3499999f (one f32
        // ULP below 1.35, the palette's W4-d66 witness) - read the table.
        let torch = tr_core::tile_light::torch_color(12, &p);
        let amount = (2.0f32 + 0.01) * 0.6;
        assert_eq!(
            dust_light(&dust(156, 2.0, Vec2::ZERO), &p).unwrap().2,
            [torch[0] * amount, torch[1] * amount, torch[2] * amount]
        );
        // 325 (`:499-515`) DOES cap: record 2.0 -> pre 2.01 -> num4 = 1.
        assert_eq!(
            dust_light(&dust(325, 2.0, Vec2::ZERO), &p).unwrap().2,
            [1.05, 0.1, 0.4]
        );
    }

    #[test]
    fn the_post_decrement_arms_read_the_decremented_scale() {
        // The records below are the real POST-tick values the wired
        // `dust_physics::type_chain` leaves (its `w4_d50_the_standalone_arms_*`
        // witness pins them): each arm's own decrement already matches the
        // C# order, but the generic fadeIn tail (`:2158-2206`) still has to
        // be undone by [`pre_ramp_scale`].
        let p = params();
        // 206 (`:813-824`): the record 0.89 is 1.0 − 0.1 (the C# arm's
        // decrement) − 0.01 (the burn-out); the light reads 0.9 ->
        // num22 = 0.36.
        let n = (0.89f32 + 0.01) * 0.4;
        assert_eq!(
            dust_light(&dust(206, 0.89, Vec2::ZERO), &p).unwrap().2,
            [n * (n * 0.1), n * (n * 0.6), n * n]
        );
        // 174 (`:878-887`): record 0.98 = 1.0 − 0.01 − 0.01 -> pre-light
        // 0.99 -> cap 0.6.
        assert_eq!(
            dust_light(&dust(174, 0.98, Vec2::ZERO), &p).unwrap().2,
            [0.6, 0.6 * 0.4, 0.0]
        );
        // Record 0.28 (post-decrement from 0.29), under the cap -> 0.29.
        let n = 0.28f32 + 0.01;
        assert_eq!(
            dust_light(&dust(174, 0.28, Vec2::ZERO), &p).unwrap().2,
            [n, n * 0.4, 0.0]
        );
    }

    #[test]
    fn a_real_206_record_from_type_chain_feeds_the_csharp_colour() {
        // Cross-pin (a18-dl1-1): run the wired `dust_physics::type_chain` on a
        // 206 spawned at scale 1.0 — its C# arm's `scale -= 0.1f` (`:815`)
        // plus the `:2204` burn-out −0.01 land 0.89 on the record — then feed
        // that POST-tick record: the light must read the arm's pre-tail 0.9.
        let mut d = dust(206, 1.0, Vec2::ZERO);
        let mut rng = UnifiedRandom::new(7);
        let w = tr_core::World::new(String::from("dust_lights"), 16, 16);
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns: Vec<tr_core::dust_physics::DustChildSpawn> = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut env = tr_core::dust_physics::DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: false,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        tr_core::dust_physics::type_chain(&mut d, &mut rng, &mut env);
        assert_eq!(d.scale, 0.9f32 - 0.01, "the chain's post-tick 206 record");
        let n = (0.9f32 - 0.01 + 0.01) * 0.4;
        assert_eq!(
            dust_light(&d, &params()).unwrap().2,
            [n * (n * 0.1), n * (n * 0.6), n * n]
        );
    }

    #[test]
    fn a05_0107_torch_family_light_reads_post_custom_int_damp_scale() {
        // `Dust.cs:609-628` runs before the torch-family light (`:925`):
        // for 6/135/158 with an int customData the light uses the damped scale.
        let p = params();
        for (custom_int, solid_hit, damped) in [
            (1, false, 0.3f32 * 0.98),
            (0, true, 0.3f32 * 0.9),
        ] {
            let mut d = dust(6, 0.3, Vec2::ZERO);
            d.custom_int = Some(custom_int);
            let mut rng = UnifiedRandom::new(7);
            let w = tr_core::World::new(String::from("dust_lights"), 16, 16);
            let solid = move |_: Vec2, _: f32, _: f32| solid_hit;
            let wet = |_: Vec2, _: f32, _: f32| false;
            let light = |_: i32, _: i32| Color::WHITE;
            let mut spawns: Vec<tr_core::dust_physics::DustChildSpawn> = Vec::new();
            let mut sand = 0;
            let mut snow = 0;
            let mut env = tr_core::dust_physics::DustPhysicsEnv {
                world: &w,
                show_sandstorm_visuals: false,
                player_vx: 0.0,
                player_vy: 0.0,
                player_wet: false,
                player_centers: &[],
                player_delta: Vec2::ZERO,
                projectile_delta: &|_: usize| None::<Vec2>,
                solid_collision: &solid,
                wet_collision: &wet,
                light_color: &light,
                spawns: &mut spawns,
                sand_storm_count: &mut sand,
                snow_dust: &mut snow,
            };
            tr_core::dust_physics::type_chain(&mut d, &mut rng, &mut env);
            // The chain's burn-out (`:2204`) lands after the light.
            assert_eq!(d.scale, damped - 0.01, "post-tick 6 record");
            let n = damped * 1.4;
            assert_eq!(
                dust_light(&d, &p).unwrap().2,
                [n, n * 0.65, n * 0.4]
            );
        }
    }

    #[test]
    fn w4_d50_the_230_recovers_the_pre_increment_scale() {
        // `:649-659`: the C# light reads the scale BEFORE `+= 0.02` (`:658`).
        // The real POST-tick record 1.01 (the chain grew 1.0 by +0.02, the
        // tail took −0.01) recovers num10 = 1.0 * 0.6.
        let n = (1.01f32 + 0.01 - 0.02) * 0.6;
        assert_eq!(
            dust_light(&dust(230, 1.01, Vec2::ZERO), &params()).unwrap().2,
            [n * (n * 0.5), n * (n * 0.9), n * n]
        );
    }

    #[test]
    fn w4_d50_the_261_recovers_the_pre_drift_scale() {
        // `:715-735`: the light precedes the noGravity grow (+0.0025 when
        // fadeIn == 0), the −0.0025 shrink and the `:2158-2206` tail.
        // The pool record is POST-update; `dust_physics`'s
        // `w4_d50_the_261_ancient_light_drift_and_damp` pins the post values
        // from a pre-light 1.0, so feed those records (pre = post + undo):
        // (a) noGravity + fadeIn 0: grow/shrink cancel, then the burn-out
        // −0.01, then the `:2412-2419` noGravity tail −0.04 → post 0.95;
        // pre = post + 0.01 + 0.04.
        let mut d = dust(261, 0.95, Vec2::ZERO);
        d.no_gravity = true;
        d.fade_in = 0.0;
        let n = (0.95f32 + 0.01 + 0.04) * 0.3;
        assert_eq!(
            dust_light(&d, &params()).unwrap().2,
            [0.4 * n, 0.6 * n, 0.7 * n]
        );
        // (b) gravity: no grow, the −0.0025 shrink, then the burn-out
        // −0.01 → post 0.9875; pre = post + 0.0125.
        let d = dust(261, 0.9875, Vec2::ZERO);
        let n = (0.9875f32 + 0.0025 + 0.01) * 0.3;
        assert_eq!(
            dust_light(&d, &params()).unwrap().2,
            [0.4 * n, 0.6 * n, 0.7 * n]
        );
        // (c) noGravity + live fadeIn: no grow, only the shrink, then the
        // ramp's +0.03 → post 1.0275; pre = post + 0.03 − 0.0025.
        let mut d = dust(261, 1.0275, Vec2::ZERO);
        d.no_gravity = true;
        d.fade_in = 5.0;
        let n = (1.0275f32 - 0.03 + 0.0025) * 0.3;
        assert_eq!(
            dust_light(&d, &params()).unwrap().2,
            [0.4 * n, 0.6 * n, 0.7 * n]
        );
    }

    #[test]
    fn the_no_gravity_fade_in_zero_tail_lowers_every_arm() {
        // `Dust.cs:2412-2419`: after the fadeIn burn-out (`:2196-2206`), a
        // non-304 `noGravity` dust with `fadeIn == 0` takes `scale -= 0.04f`
        // (`particles.rs` `update_dust`, `Dust.cs:2412-2419`). Every first-ladder light precedes it, so
        // [`pre_ramp_scale`] must add the 0.04 back (a18-007 / c0614).
        let p = params();

        // 182 (`:690-706`): `scale*0.25`, (1, 0.2, 0.1). noGravity + fadeIn 0:
        // record 0.45 = 0.5 − 0.01 − 0.04; the light reads 0.5*0.25.
        let mut d = dust(182, 0.45, Vec2::ZERO);
        d.no_gravity = true;
        d.fade_in = 0.0;
        let pre = 0.45f32 + 0.01 + 0.04;
        let n = pre * 0.25;
        assert_eq!(
            dust_light(&d, &p).unwrap().2,
            [n * n, n * (n * 0.2), n * (n * 0.1)]
        );
        // Gravity: only the −0.01 burn-out, no −0.04 (`:2412` needs noGravity).
        let mut d = dust(182, 0.49, Vec2::ZERO);
        d.no_gravity = false;
        d.fade_in = 0.0;
        let n = (0.49f32 + 0.01) * 0.25;
        assert_eq!(
            dust_light(&d, &p).unwrap().2,
            [n * n, n * (n * 0.2), n * (n * 0.1)]
        );
        // `fadeIn >= 100` never takes the −0.04 (`:2415` tests `== 0f`).
        let mut d = dust(182, 0.49, Vec2::ZERO);
        d.no_gravity = true;
        d.fade_in = 100.0;
        let n = (0.49f32 + 0.01) * 0.25;
        assert_eq!(
            dust_light(&d, &p).unwrap().2,
            [n * n, n * (n * 0.2), n * (n * 0.1)]
        );
        // 206 (`:813-824`): a noGravity dust with fadeIn 0 spawned at scale 1.0
        // takes the arm's −0.1 (`:815`), the burn-out −0.01 (`:2204`) and the
        // tail −0.04 (`:2417`), so the POST record is 1.0-0.1-0.01-0.04 = 0.85
        // and the light reads the 0.9 scale (num22 = 0.9*0.4). Pin the C#
        // literal 0.9 (not derived from the record): adding the offsets back
        // lands 1 ULP above 0.9f32, so compare with a tight tolerance.
        let mut d = dust(206, 0.85, Vec2::ZERO);
        d.no_gravity = true;
        d.fade_in = 0.0;
        let n = 0.9f32 * 0.4;
        let want = [n * (n * 0.1), n * (n * 0.6), n * n];
        let got = dust_light(&d, &p).unwrap().2;
        for i in 0..3 {
            assert!(
                (got[i] - want[i]).abs() < 1e-6,
                "channel {i}: {} vs C# {}",
                got[i],
                want[i]
            );
        }
        // 213 (`:780-801`): arm −0.2, tail −0.04: record 0.76 recovers 1.0 →
        // num20 = 1.0 / 2.5 * 0.2.
        let mut d = dust(213, 0.76, Vec2::ZERO);
        d.no_gravity = true;
        d.fade_in = 0.0;
        let pre = 0.76f32 + 0.2 + 0.04;
        let n = pre / 2.5 * 0.2;
        assert_eq!(
            dust_light(&d, &p).unwrap().2,
            [255.0 / 255.0 * n, 217.0 / 255.0 * n, 48.0 / 255.0 * n]
        );
    }

    #[test]
    fn the_shimmer_spark_rides_its_own_colour() {
        // 309 (`:491-498`): color/255 * the PRE-shrink scale — the light
        // precedes `*= 0.97` (`:497`). The real POST-tick record 0.475
        // (= 0.5 * 0.97 − 0.01, the burn-out) recovers 0.5.
        let mut d = dust(309, 0.5 * 0.97 - 0.01, Vec2::ZERO);
        d.color = Color::new(200, 100, 50, 255);
        let pre = (0.5f32 * 0.97 - 0.01 + 0.01) / 0.97;
        assert_eq!(
            dust_light(&d, &params()).unwrap().2,
            [200.0 / 255.0 * pre, 100.0 / 255.0 * pre, 50.0 / 255.0 * pre]
        );
    }

    #[test]
    fn an_unported_type_is_dark() {
        // 268 (the flying sand) has no AddLight arm in the ported range;
        // 153 (the web puff) likewise. The second chain's types (e.g. 159)
        // are fed by `dust_lights_b.rs::feed_dust_chain_lights`, not here;
        // 227 is a ChildSafety DangerousDust id (`Dust.cs:453-474`), not a
        // light type.
        let p = params();
        for ty in [268, 153, 227, 0, 16] {
            assert!(dust_light(&dust(ty, 1.0, Vec2::ZERO), &p).is_none());
        }
    }

    #[test]
    fn the_feed_walks_slot_order_and_skips_dead_slots() {
        let mut pool = DustPool::new();
        // Slot 2: a torch; slot 5: a spark; slot 3: dead.
        *pool.slot_mut(2) = dust(6, 1.0, Vec2::new(32.0, 32.0));
        *pool.slot_mut(5) = dust(213, 2.5, Vec2::new(64.0, 64.0));
        let mut dead = dust(6, 1.0, Vec2::ZERO);
        dead.active = false;
        dead.lit = false;
        *pool.slot_mut(3) = dead;
        let mut lights = EntityLights::default();
        feed_dust_lights(&pool, &params(), &mut lights);
        lights.end_frame();
        let vis = lights.visible();
        assert_eq!(vis.len(), 2);
        assert_eq!((vis[0].x, vis[0].y), (2, 2), "slot 2 first");
        assert_eq!((vis[1].x, vis[1].y), (4, 4), "slot 5 second");
        // The feed is deterministic: the same pool gives the same key.
        let mut again = EntityLights::default();
        feed_dust_lights(&pool, &params(), &mut again);
        again.end_frame();
        assert_eq!(again.key(), lights.key());
    }

    #[test]
    fn the_feed_lights_a_dust_that_was_killed_in_this_tick() {
        // C# `Dust.cs:2420-2423` sets `active = false` after the AddLight
        // arms (`:491-1120`) and there is no `continue`: a dust the update
        // body deactivated still lights on its final tick. `update_dust`
        // marks that with `lit` (cleared on slots that never ran the body).
        let mut pool = DustPool::new();
        let mut dying = dust(6, 1.0, Vec2::new(32.0, 32.0));
        dying.active = false; // killed at the tail this tick
        dying.lit = true; // ...but the body ran
        *pool.slot_mut(1) = dying;
        let mut lights = EntityLights::default();
        feed_dust_lights(&pool, &params(), &mut lights);
        lights.end_frame();
        let vis = lights.visible();
        assert_eq!(vis.len(), 1, "the dying dust still emits its final light");
        assert_eq!((vis[0].x, vis[0].y), (2, 2));
        assert_eq!(vis[0].rgb, [0.6, 0.6 * 0.65, 0.6 * 0.4]);
    }

    #[test]
    fn the_feed_leaves_the_update_stream_untouched() {
        // The RNG witness: two identical pools, two identical streams. Run
        // the pool update on both (the ChildSafety re-type rolls ride
        // `Main.rand`), feed the lights on ONE between the updates, and
        // compare the streams afterwards — the feed takes no RNG and draws
        // nothing, so every subsequent draw must match.
        let setup = || {
            let mut pool = DustPool::new();
            pool.child_safety.disabled = false; // arm the gate so the re-type rolls rand
            let mut d = dust(227, 1.0, Vec2::new(100.0, 100.0));
            d.first_frame = true; // the dangerous-type re-type rolls rand
            *pool.slot_mut(0) = d;
            *pool.slot_mut(1) = dust(213, 2.5, Vec2::new(100.0, 100.0));
            *pool.slot_mut(2) = dust(6, 1.0, Vec2::new(100.0, 100.0));
            pool
        };
        let ctx = UpdateCtx {
            max_dust_to_draw: 6000,
            screen_position: Vec2::ZERO,
            screen_height: 10000.0,
        };
        let mut a = setup();
        let mut b = setup();
        let mut ra = UnifiedRandom::new(42);
        let mut rb = UnifiedRandom::new(42);
        a.update_dust(&ctx, &mut ra, |_, _| false);
        b.update_dust(&ctx, &mut rb, |_, _| false);
        // The feed under test — only on A.
        let mut lights = EntityLights::default();
        feed_dust_lights(&a, &params(), &mut lights);
        // A second update (more potential rolls), then the raw streams.
        a.update_dust(&ctx, &mut ra, |_, _| false);
        b.update_dust(&ctx, &mut rb, |_, _| false);
        for _ in 0..32 {
            assert_eq!(ra.next_max(1_000_000), rb.next_max(1_000_000));
        }
        // And the feed found the live spark + torch (the 227 was re-typed
        // or killed by ChildSafety — either way it emits no ported light).
        lights.end_frame();
        assert!(
            lights
                .visible()
                .iter()
                .any(|l| l.rgb == [0.6, 0.6 * 0.65, 0.6 * 0.4])
        );
    }

    #[test]
    fn a_fade_in_crossing_tick_reads_the_stamped_pre_ramp_scale() {
        // `Dust.cs:2158-2194` branches on the PRE-update `fadeIn`: type 182
        // with PRE fadeIn 0.5, scale 0.5, noGravity takes the ramp (+0.03 ->
        // 0.53 > 0.5, fadeIn = 0), skips the burn-out branch, then the
        // `:2412-2419` noGravity tail takes -0.04 -> post 0.49. The `:706`
        // light read the PRE-ramp 0.5. The POST record (fadeIn 0, noGravity)
        // looks like a spawn-time 0, which made the old inversion read
        // 0.49+0.01+0.04 = 0.54; the stamped `arm_light_scale` keeps 0.5.
        let mut d = dust(182, 0.5, Vec2::ZERO);
        d.fade_in = 0.5;
        d.no_gravity = true;
        let mut rng = UnifiedRandom::new(7);
        let w = tr_core::World::new(String::from("dust_lights"), 16, 16);
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns: Vec<tr_core::dust_physics::DustChildSpawn> = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut env = tr_core::dust_physics::DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: false,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        assert!(!tr_core::dust_physics::type_chain(&mut d, &mut rng, &mut env));
        // The caller's `:2412-2419` tail (`particles.rs::update_dust_impl`).
        d.velocity *= 0.92;
        if d.fade_in == 0.0 {
            d.scale -= 0.04;
        }
        assert!((d.scale - 0.49).abs() < 1e-6, "post record: ramp then tail");
        assert_eq!(d.fade_in, 0.0, "fadeIn reset on the crossing tick");
        let num16 = 0.5f32 * 0.25;
        assert_eq!(
            dust_light(&d, &params()).unwrap().2,
            [
                num16 * num16,
                num16 * (num16 * 0.2),
                num16 * (num16 * 0.1)
            ]
        );
    }

    /// A05-0018 / `Dust.cs:514`/`:574`/`:635`/`:706`/`:724`: these first-ladder
    /// arms call `Lighting.AddLight` BEFORE their `customData` Player /
    /// Projectile follower moves `position` (`:516-528`, `:576-591`,
    /// `:637-647`, `:708-713`, `:736-740`), so they anchor on the AddLight-time
    /// `arm_light_pos` stamp. The 228/229/279 family chain follows first
    /// (`:901-921`) and lights after, so it keeps the stored position.
    #[test]
    fn a05_0018_pre_follower_arms_anchor_on_arm_light_pos() {
        let p = params();
        let stamp = Some(Vec2::new(160.0, 176.0)); // tile (10, 11)
        let post = Vec2::new(176.0, 176.0); // tile (11, 11)
        for ty in [325, 86, 92, 286, 263, 264, 182, 261] {
            let mut d = dust(ty, 1.0, post);
            d.arm_light_pos = stamp;
            let (x, y, _) = dust_light(&d, &p).unwrap();
            assert_eq!((x, y), (10, 11), "type {ty} anchors on the pre-follower tile");
            d.arm_light_pos = None;
            let (x, y, _) = dust_light(&d, &p).unwrap();
            assert_eq!((x, y), (11, 11), "type {ty} bare record falls back to position");
        }
        for ty in [228, 229, 279, 269] {
            let mut d = dust(ty, 1.0, post);
            d.arm_light_pos = stamp;
            let (x, y, _) = dust_light(&d, &p).unwrap();
            assert_eq!((x, y), (11, 11), "type {ty} lights on the stored position");
        }
    }
}
