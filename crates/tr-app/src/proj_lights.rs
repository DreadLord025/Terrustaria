//! The projectile `Lighting.AddLight` sources (`S1-E-5`).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:157-163`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-54`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:208-235`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the item family
//! (`entity_lights.rs::item_light`) and the NPC family
//! (`npc_lights.rs::npc_light`); the tile-anchor vocabulary is shared from
//! there too.
//!
//! Ported here: `Projectile.ProjLight` (`Projectile.cs:16175-16686`) — the
//! per-type colour chain that multiplies the slot's `light` amount into one
//! `AddLight` at the integer-halved centre (`:16684`), called from `Update`
//! (`:17041`) once per movement sub-step, after `HandleMovement` (`:17025`)
//! and the active re-check (`:17037-17040`). The `light > 0f` early return
//! (`:16177-16180`) is [`proj_light`]'s first gate; the amounts ride
//! `projectile.rs::set_defaults_light` (the `SetDefaults` slice) onto the
//! slot at spawn, and the aiStyle-24 arm rewrites its shard's amount every
//! tick (`:25953`, `ai_crystal_storm`).
//!
//! **Feed cadence (c1508 closed — c1574).** In C# `ProjLight()` sits inside
//! `Update`'s `while (numUpdates >= 0)` sub-step loop
//! (`Projectile.cs:16710-17041`, one `numUpdates--` at `:16712`), so a
//! projectile with `extraUpdates > 0` appends one `AddLight` **per sub-step**
//! at each sub-step's post-movement box; `LightingEngine` max-merges the whole
//! per-frame list (`LightingEngine.cs:208-235`), so the multi-step trail
//! lights its intermediate tile cells. The port matches this: `projectile.rs`
//! (its `while num_updates >= 0` loop) captures [`proj_light`] per sub-step
//! right after `HandleMovement` and the `if (!active) return;` re-check into
//! the pool's `pending_proj_lights`, and `world_sim/projectiles.rs::step`
//! drains those entries into `EntityLights` (`drain_proj_lights`); `draw.rs`
//! no longer feeds `proj_light` once per frame. This module stays the
//! per-call function (`:17041` call payload); [`proj_light_rng`] takes the
//! update RNG and `LightParams::mouse_text_color` for the 867/1000 arms.
//!
//! **Absent arms** (of the 107 `Projectile.cs` call sites, this chain's
//! `:16659` is the one ported — see ANALYSIS "Entity lights (S1-E-5)" for
//! the full drop register):
//!
//! * `:16655` — the Jack 'O Lantern (870)'s `FloodFillTile` + `AddLight`
//!   pair: the kind has no `proj_data` row, and the flood fill has no port.
//! * The RNG arms 867 (`:16237-16244`) and 1000 (`:16245-16252`) ARE ported
//!   in [`proj_light_rng`]: each draws `Main.rand.Next(28, 42)` once per
//!   call from the shared update stream and adds
//!   `(270 - Main.mouseTextColor) / 500f` (`p.mouse_text_color`), then sets
//!   `(0.1, 0.3 + num4/2, 0.6 + num4)` for the Shroomerang 867 and
//!   `(0.3 + num5*0.25, 0.35 + num5*0.75, 0.5 + num5)` for the Trimarang
//!   1000 (both are lit rows since a10-0003: `light = 0.6`). C0055.
//! * The eight arms 876 (`:16231`), 1114 (`:16312`), 257 (`:16329`), 9
//!   (`:16334`), 92 (`:16345`), 19 (`:16389`), 22 (`:16399`) and 209
//!   (`:16639`, the `(255-alpha)/255` fade) ARE ported in the chain below
//!   (the `alpha` parameter is 209's). Of these only 92 (FALLING_STAR,
//!   light 0.9 from the aiStyle-5 tick), 1114 and 209 (Truffle pet, light
//!   0.5) have `proj_data` rows.
//! * The `switch` bobbers 987-993 (`:16186-16220`) are ported: each of the
//!   seven arms scales the amount per channel, and the 993 disco arm
//!   multiplies by `Main.DiscoR/G/B / 255f`. The 251 RainbowBack
//!   (`:16655-16666`) IS a rowed kind (light 0.3) and is ported; the 79
//!   Rainbow Rod bullet (`:16505-16510`) and the 1089 Rainbow Glowstick
//!   (`:16434-16439`, S1-P-i42) are ported rows too — their colour rides
//!   `LightParams::disco`.
//! * The glowstick family's six arms (50/515/870/53/473/1089,
//!   `:16408-16439`) landed with S1-P-i42; the 870 `FloodFillTile` spread
//!   (`:16648-16655`) is the documented skip (the centre `AddLight` lands).
//! * The 211 Wisp (`:16625-16638`) IS a rowed kind (`Projectile.cs:3026-3037`
//!   sets `light = 1f` at `:3035`): the chain arm (`num *= 0.5f;
//!   num2 *= 0.9f; num3 *= 1f;`) is ported. The arm's tail then rewrites
//!   `this.light` to `1.5f` (`localAI[0] == 0f`) or `1f` (`:16630-16637`) —
//!   a slot write the pure draw-pass feed cannot do; the `SetDefaults`
//!   light and that write-back are the cross-file part of c1509
//!   (`projectile/data.rs::set_defaults_light` + the frame feed).
//! * The harp notes 76/77/78 (`:16523-16528`: `num *= 1f; num2 *= 0.3f;
//!   num3 *= 0.6f;`) and the Mushroom Spear spore 131 (`:16593-16597`:
//!   `num *= 0.1f; num2 *= 0.4f;`) are rowed kinds whose `SetDefaults`
//!   lights (`0.3f` at `Projectile.cs:1607`, `0.5f` at `:2238`) landed in
//!   `set_defaults_light` (`projectile/data.rs`, c17443/c17444), along with
//!   the 955 Star Cannon star (`1f` at `:9075`).
//! * The 259 Golem eye beam's `Main.getGoodWorld` blackout (`:16234-16243`)
//!   is ported: the feed passes the world's For-the-Worthy flag.
//! * The per-tick `light` writers outside `ProjLight`: the aiStyle-24 shard
//!   (`:25953`) is live (`projectile.rs::ai_crystal_storm`); the aiStyle-5
//!   writer (`:24247-24257` — kind 92 `light = 0.9f`, live in
//!   `special_arrows.rs`; 12/955 ride their rowed `set_defaults_light`
//!   arms) and the
//!   FlameArrow's water transform (`:16822-16826` — `TransformType(1)` +
//!   `light = 0f`, the projectile-water work) are dropped with their
//!   systems. Until the transform lands, a wet FlameArrow keeps its light
//!   where the C# zeroes it (ANALYSIS records the deviation).

use glam::Vec2;
use tr_core::lighting::LightParams;
use tr_core::loot::DropRng;

use crate::projectile::{
    ANTI_GRAVITY_HOOK, BALL_OF_FIRE, BALL_OF_FROST, BLUE_FAIRY, BULLET_SNOWMAN, CHRISTMAS_HOOK,
    CHLOROPHYTE_BULLET, CRYSTAL_BULLET, CRYSTAL_SHARD, CRYSTAL_SHARD_MELEE, CRYSTAL_STORM,
    CRYSTAL_VILE_HEAD, CRYSTAL_VILE_SHAFT,
    CURSED_BULLET, CURSED_FLAME, CURSED_FLAME_FRIENDLY, DEMON_SCYTHE,
    DEMON_SICKLE,
    DESTROYER_LASER, DUAL_HOOK_BLUE, DUAL_HOOK_RED, ENCHANTED_BEAM, EXPLODING_BULLET, EYE_LASER,
    FLAMELASH,
    FALLING_STAR, FLAME_ARROW, FLAMING_SCYTHE, FROST_HYDRA, GOLDEN_BULLET, GOLEM_EYE_BEAM, GREEN_FAIRY,
    GREEN_LASER, HIGH_VELOCITY_BULLET,
    ICE_BLOCK, ICE_BOOMERANG, ICHOR_ARROW, ICHOR_BULLET,
    ILLUMINANT_HOOK, LIGHT_BEAM, LIGHT_DISC, MAGIC_MISSILE, MAGNET_SPHERE_BALL, METEOR_SHOT,
    MINI_RETINA_LASER, MUSKET_BALL, NANO_BULLET, NATURAL_FALLING_STAR, NIGHT_BEAM, PARTY_BULLET,
    PINK_FAIRY, PIRATE_ARROW, PROBE_LASER, PURPLE_LASER, RAINBOW_ROD_BULLET, SHADOW_ORB, SILVER_BULLET,
    SWORD_BEAM,
    TERRA_BEAM, UNHOLY_ARROW, UNHOLY_TRIDENT, UNHOLY_TRIDENT_HOSTILE, VAMPIRE_KNIFE,
    VENOM_BULLET, WATER_BOLT,
    CURSED_ARROW, FROSTBURN_ARROW, HELLFIRE_ARROW,
    EIGHTH_NOTE, MUSHROOM_SPORE, QUARTER_NOTE, TIED_EIGHTH_NOTE, WISP,
};

/// The 8-argument compatibility wrapper for the not-yet-wired callsites
/// (`projectile.rs:73559` still calls this form; C0055 cross-file follow-up):
/// runs [`proj_light_rng`] with [`NominalLightRng`] so the shared update
/// stream is left untouched. Switch that live sub-step feed to
/// [`proj_light_rng`] with the pool's `rng` to match C#.
pub(crate) fn proj_light(
    kind: u16,
    light: f32,
    pos: Vec2,
    width: f32,
    height: f32,
    good_world: bool,
    alpha: i32,
    p: &LightParams,
) -> Option<(i32, i32, [f32; 3])> {
    proj_light_rng(
        kind,
        light,
        pos,
        width,
        height,
        good_world,
        alpha,
        p,
        &mut NominalLightRng,
    )
}

/// The compatibility wrapper's stand-in stream: the mid-band
/// `Next(28, 42)` value (35), so the 867/1000 arms keep the C# formula shape
/// without consuming the live `Main.rand` stream. Unused once the callsite
/// passes its real `rng` to [`proj_light_rng`].
struct NominalLightRng;

impl DropRng for NominalLightRng {
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        min + (max - min) / 2
    }

    fn next_float(&mut self) -> f32 {
        0.5
    }
}

/// `Projectile.ProjLight` (`Projectile.cs:16175-16686`): the `AddLight`
/// source this projectile contributes for one movement sub-step, or `None`.
/// `projectile.rs` calls it once per sub-step (the c1574 capture).
///
/// `light` is the slot's current amount (`SetDefaults` at spawn, rewritten
/// per tick by the aiStyle-24 arm); `pos`/`width`/`height` are the slot's
/// post-movement box; `good_world` is `Main.getGoodWorld` (the 259 blackout);
/// `alpha` is the slot's `alpha` (the 209 fade); `p` carries
/// `Main.DiscoR/G/B` for the disco arms (79/251/993/1089) and
/// `Main.mouseTextColor` (`p.mouse_text_color`, the 867/1000 arms).
/// `rng` is the shared `UpdateProjectiles` stream (`Main.rand`): the 867 and
/// 1000 arms draw `Main.rand.Next(28, 42)` once per call (`:16239`/`:16247`,
/// C0055); every other arm is RNG-free and never touches the stream.
///
/// The tail (`:16659`) positions the light at
/// `(int)((position.X + (float)(width / 2)) / 16f)` — the C# halves the
/// **integer** width/height *before* the float cast. The tail below repeats
/// that integer half verbatim (`(width as i32 / 2) as f32`): an odd side
/// (the F455 post-scale 5x5/7x7 bullets) keeps the C#'s truncated 2/3 px
/// instead of `XAnchor::Center`'s 2.5/3.5 px. `proj_center_halves_the_
/// integer_box_like_the_csharp_tail` pins it for every lit row.
pub(crate) fn proj_light_rng(
    kind: u16,
    light: f32,
    pos: Vec2,
    width: f32,
    height: f32,
    good_world: bool,
    alpha: i32,
    p: &LightParams,
    rng: &mut dyn DropRng,
) -> Option<(i32, i32, [f32; 3])> {
    // `:16155-16158` — `if (!(this.light > 0f)) return;`.
    if !(light > 0.0) {
        return None;
    }
    // `:16159-16161` — num/num2/num3 all start at `this.light`.
    let mut r = light;
    let mut g = light;
    let mut b = light;
    // `:16184-16221` — the `switch (type)`: only the seven 987-993 glowstick
    // bobbers take it. Each arm multiplies the amount per channel; the 993
    // disco arm multiplies by `Main.DiscoR/G/B / 255f`. The `if`-chain below
    // is `:16222-16672` in source order; every arm whose kind has no row is
    // absent (the register in ANALYSIS).
    match kind {
        987 => {
            r *= 0.6;
            g *= 0.5;
            b *= 0.1;
        }
        988 => {
            r *= 0.8;
            g *= 0.35;
            b *= 0.0;
        }
        989 => {
            r *= 0.0;
            g *= 0.65;
            b *= 0.0;
        }
        990 => {
            r *= 0.0;
            g *= 0.35;
            b *= 0.7;
        }
        991 => {
            r *= 0.9;
            g *= 0.0;
            b *= 0.5;
        }
        992 => {
            r *= 0.75;
            g *= 0.0;
            b *= 0.75;
        }
        993 => {
            r *= p.disco[0] as f32 / 255.0;
            g *= p.disco[1] as f32 / 255.0;
            b *= p.disco[2] as f32 / 255.0;
        }
        _ => {}
    }
    if kind == ANTI_GRAVITY_HOOK {
        // `:16200-16204` — 446: `num *= 0f; num3 *= 0.8f;`.
        r *= 0.0;
        b *= 0.8;
    } else if kind == CRYSTAL_VILE_HEAD || kind == CRYSTAL_VILE_SHAFT {
        // `:16227-16230` — 493/494: `num2 *= 0.3f;`.
        g *= 0.3;
    } else if kind == 876 {
        // `:16231-16236` — 876: `num *= 0.1f; num2 *= 0.7f; num3 *= 1f;`.
        r *= 0.1;
        g *= 0.7;
        b *= 1.0;
    } else if kind == 867 {
        // `:16237-16244` — 867 Shroomerang (light 0.6, `:8384`): one
        // `Main.rand.Next(28, 42)` draw per call; `num4` adds the
        // mouse-text fade; R/G/B are absolute.
        let num4 = rng.next_range(28, 42) as f32 * 0.005
            + (270 - p.mouse_text_color as i32) as f32 / 500.0;
        r = 0.1;
        g = 0.3 + num4 / 2.0;
        b = 0.6 + num4;
    } else if kind == 1000 {
        // `:16245-16252` — 1000 Trimarang (light 0.6, `:9553`): one
        // `Main.rand.Next(28, 42)` draw per call; all three channels scale
        // `num5`, absolute values.
        let num5 = rng.next_range(28, 42) as f32 * 0.005
            + (270 - p.mouse_text_color as i32) as f32 / 500.0;
        r = 0.3 + num5 * 0.25;
        g = 0.35 + num5 * 0.75;
        b = 0.5 + num5;
    } else if kind == FLAMING_SCYTHE {
        // `:16268-16271` — 329: `num3 *= 0.1f; num2 *= 0.9f;`.
        b *= 0.1;
        g *= 0.9;
    } else if kind == VAMPIRE_KNIFE {
        // `:16288-16291` — 304: `num2 *= 0.2f; num3 *= 0.1f;`.
        g *= 0.2;
        b *= 0.1;
    } else if kind == 263 {
        // `:16293-16296` — 263: `num2 *= 0.7f; num *= 0.1f;`.
        g *= 0.7;
        r *= 0.1;
    } else if kind == 274 {
        // `:16298-16301` — 274: `num2 *= 0.1f; num *= 0.7f;`.
        g *= 0.1;
        r *= 0.7;
    } else if kind == 1114 {
        // `:16312-16317` — 1114: `num *= 0.6f; num2 *= 0.45f; num3 *= 0.2f;`.
        r *= 0.6;
        g *= 0.45;
        b *= 0.2;
    } else if kind == 257 {
        // `:16329-16333` — 257: `num2 *= 0.9f; num *= 0.1f;`.
        g *= 0.9;
        r *= 0.1;
    } else if kind == 9 {
        // `:16334-16338` — 9: `num2 *= 0.1f; num3 *= 0.6f;`.
        g *= 0.1;
        b *= 0.6;
    } else if kind == FALLING_STAR {
        // `:16345-16349` — 92: `num2 *= 0.6f; num *= 0.8f;` (the blue channel
        // keeps the amount — no `num3` line).
        g *= 0.6;
        r *= 0.8;
    } else if kind == 19 {
        // `:16389-16393` — 19: `num2 *= 0.5f; num3 *= 0.1f;`.
        g *= 0.5;
        b *= 0.1;
    } else if kind == 22 {
        // `:16399-16403` — 22: `num = 0f; num2 = 0f;` (blue keeps the amount).
        r = 0.0;
        g = 0.0;
    } else if kind == 209 {
        // `:16639-16648` — 209: `num6 = (255f - alpha) / 255f`, then
        // `num *= 0.3f; num2 *= 0.4f; num3 *= 1.75f;` and each channel times
        // `num6` (the statement order below keeps the C# f32 rounding).
        let fade = (255.0 - alpha as f32) / 255.0;
        r *= 0.3;
        g *= 0.4;
        b *= 1.75;
        b *= fade;
        r *= fade;
        g *= fade;
    } else if kind == 93 {
        // `:16350-16354` — 93: `num2 *= 1f; num *= 1f; num3 *= 0.01f;`.
        g *= 1.0;
        r *= 1.0;
        b *= 0.01;
    } else if kind == SHADOW_ORB {
        // `:16384-16387` — 18: `num2 *= 0.1f; num *= 0.6f;`.
        g *= 0.1;
        r *= 0.6;
    } else if kind == BLUE_FAIRY {
        // `:16464-16468` — 72: `num *= 0.45f; num2 *= 0.75f; num3 = 1f;`.
        r *= 0.45;
        g *= 0.75;
        b = 1.0;
    } else if kind == PINK_FAIRY {
        // `:16470-16474` — 86: `num *= 1f; num2 *= 0.45f; num3 = 0.75f;`.
        r *= 1.0;
        g *= 0.45;
        b = 0.75;
    } else if kind == GREEN_FAIRY {
        // `:16476-16480` — 87: `num *= 0.45f; num2 = 1f; num3 *= 0.75f;`.
        r *= 0.45;
        g = 1.0;
        b *= 0.75;
    } else if kind == GOLEM_EYE_BEAM {
        // `:16234-16243` — 259: `num3 *= 0.1f`, then the getGoodWorld
        // blackout zeroes all three.
        b *= 0.1;
        if good_world {
            r = 0.0;
            g = 0.0;
            b = 0.0;
        }
    } else if kind == FLAME_ARROW || kind == crate::projectile::FLAMING_ARROW_HOSTILE {
        // `:16273-16277` — 2/82 (hostile 82 shares the arm): `num2 *=
        // 0.75f; num3 *= 0.55f;`.
        g *= 0.75;
        b *= 0.55;
    } else if kind == FROSTBURN_ARROW {
        // `:16254-16258` — 172: `num2 *= 0.55f; num *= 0.35f;`.
        g *= 0.55;
        r *= 0.35;
    } else if kind == CHRISTMAS_HOOK {
        // `:16229-16233` — 332: `num3 *= 0.1f; num2 *= 0.6f;`.
        b *= 0.1;
        g *= 0.6;
    } else if kind == FROST_HYDRA {
        // `:16259-16263` — 308: `num2 *= 0.7f; num *= 0.1f;`.
        g *= 0.7;
        r *= 0.1;
    } else if kind == MAGNET_SPHERE_BALL {
        // `:16279-16282` — 254: `num *= 0.1f;`.
        r *= 0.1;
    } else if kind == CRYSTAL_STORM {
        // `:16283-16287` — 94: `num *= 0.5f; num2 *= 0f;`.
        r *= 0.5;
        g *= 0.0;
    } else if kind == CURSED_FLAME_FRIENDLY
        || kind == CURSED_FLAME
        || kind == CURSED_BULLET
        || kind == CURSED_ARROW
    {
        // `:16294-16299` — 95/96/103/104 (the 103 water bolt has no row; the
        // 104 CursedBullet joins via S1-P-i18): `num *= 0.35f; num2 *= 1f;
        // num3 *= 0f;`.
        r *= 0.35;
        g *= 1.0;
        b *= 0.0;
    } else if kind == ILLUMINANT_HOOK {
        // `:16315-16320` — 488: absolute `num = 0.3f; num3 = 0.25f;
        // num2 = 0f;` — the amount is ignored past the gate.
        r = 0.3;
        b = 0.25;
        g = 0.0;
    } else if kind == UNHOLY_ARROW {
        // `:16300-16304` — 4: `num2 *= 0.1f; num *= 0.5f;`.
        g *= 0.1;
        r *= 0.5;
    } else if kind == NATURAL_FALLING_STAR || kind == 955 {
        // `:16332-16337` — 12/955: `num *= 0.9f; num2 *= 0.8f; num3 *= 0.1f;`.
        r *= 0.9;
        g *= 0.8;
        b *= 0.1;
    } else if kind == SILVER_BULLET {
        // W4-d1 SEAL — `:16343-16347` — 981: `num2 *= 0.7f; num3 *= 0.7f;`
        // (its OWN arm — the 14/110/180/242/302 sibling below scales the
        // blue by 0.1, the silver keeps 0.7 on both).
        g *= 0.7;
        b *= 0.7;
    } else if kind == MUSKET_BALL || kind == BULLET_SNOWMAN || kind == PIRATE_ARROW
        || kind == HIGH_VELOCITY_BULLET || kind == 302
    {
        // `:16362-16366` — 14/110/180/242/302 (the 242 HighVelocity joins via
        // S1-P-i18): `num2 *= 0.7f; num3 *= 0.1f;`.
        g *= 0.7;
        b *= 0.1;
    } else if kind == BALL_OF_FIRE {
        // `:16348-16353` — 15: `num2 *= 0.4f; num3 *= 0.1f; num = 1f;`.
        g *= 0.4;
        b *= 0.1;
        r = 1.0;
    } else if kind == MAGIC_MISSILE {
        // `:16354-16359` — 16: `num *= 0.1f; num2 *= 0.4f; num3 = 1f;`.
        r *= 0.1;
        g *= 0.4;
        b = 1.0;
    } else if kind == GREEN_LASER {
        // `:16370-16374` — 20: `num *= 0.1f; num3 *= 0.3f;`.
        r *= 0.1;
        b *= 0.3;
    } else if kind == WATER_BOLT {
        // `:16380-16385` — 27: `num *= 0f; num2 *= 0.3f; num3 = 1f;`.
        r *= 0.0;
        g *= 0.3;
        b = 1.0;
    } else if kind == FLAMELASH {
        // `:16386-16390` — 34: `num2 *= 0.1f; num3 *= 0.1f;`.
        g *= 0.1;
        b *= 0.1;
    } else if kind == HELLFIRE_ARROW {
        // `:16397-16401` — 41: `num2 *= 0.8f; num3 *= 0.6f;`.
        g *= 0.8;
        b *= 0.6;
    } else if kind == METEOR_SHOT {
        // `:16391-16396` — 36 (S1-P-i18): `num = 0.8f; num2 *= 0.2f;
        // num3 *= 0.6f;` — the red channel is absolute.
        r = 0.8;
        g *= 0.2;
        b *= 0.6;
    } else if kind == DEMON_SICKLE || kind == DEMON_SCYTHE {
        // `:16402-16407` — 44/45: `num3 = 1f; num *= 0.6f; num2 *= 0.1f;`.
        b = 1.0;
        r *= 0.6;
        g *= 0.1;
    } else if kind == crate::projectile::GLOWSTICK {
        // `:16408-16412` — 50: `num *= 0.7f; num3 *= 0.8f;` (S1-P-i42).
        r *= 0.7;
        b *= 0.8;
    } else if kind == crate::projectile::BOUNCY_GLOWSTICK {
        // `:16413-16417` — 515: `num2 *= 0.6f; num3 *= 0.85f;`.
        g *= 0.6;
        b *= 0.85;
    } else if kind == crate::projectile::FAIRY_GLOWSTICK {
        // `:16418-16422` — 870: `num *= 0.9f; num2 = 0.35f;`. The
        // `FloodFillTile` spread (`:16673-16681`, radius 4.5) rides the
        // per-sub-step feed in `projectile.rs` (`tile_lights::
        // flood_fill_light_open_stop`); this pure chain returns the centre
        // `AddLight(Center)` entry.
        r *= 0.9;
        g = 0.35;
    } else if kind == crate::projectile::STICKY_GLOWSTICK {
        // `:16423-16427` — 53: `num *= 0.7f; num2 *= 0.8f;`.
        r *= 0.7;
        g *= 0.8;
    } else if kind == crate::projectile::SPELUNKER_GLOWSTICK {
        // `:16428-16433` — 473: `num *= 1.05f; num2 *= 0.95f; num3 *= 0.55f;`.
        r *= 1.05;
        g *= 0.95;
        b *= 0.55;
    } else if kind == crate::projectile::RAINBOW_GLOWSTICK {
        // `:16434-16439` — 1089: absolute `Main.DiscoR/G/B / 255f` (the
        // amount is ignored past the gate, the 79 precedent).
        r = p.disco[0] as f32 / 255.0;
        g = p.disco[1] as f32 / 255.0;
        b = p.disco[2] as f32 / 255.0;
    } else if kind == DUAL_HOOK_BLUE {
        // `:16458-16463` — 73: `num *= 0.4f; num2 *= 0.6f; num3 *= 1f;`.
        r *= 0.4;
        g *= 0.6;
        b *= 1.0;
    } else if kind == DUAL_HOOK_RED {
        // `:16464-16469` — 74: `num *= 1f; num2 *= 0.4f; num3 *= 0.6f;`.
        r *= 1.0;
        g *= 0.4;
        b *= 0.6;
    } else if kind == PARTY_BULLET {
        // `:16470-16475` — 284 (S1-P-i18): `num *= 1f; num2 *= 0.1f;
        // num3 *= 0.8f;`.
        r *= 1.0;
        g *= 0.1;
        b *= 0.8;
    } else if kind == NANO_BULLET {
        // `:16476-16481` — 285 (S1-P-i18): `num *= 0.1f; num2 *= 0.5f;
        // num3 *= 1f;`.
        r *= 0.1;
        g *= 0.5;
        b *= 1.0;
    } else if kind == EXPLODING_BULLET {
        // `:16482-16487` — 286 (S1-P-i18): `num *= 1f; num2 *= 0.5f;
        // num3 *= 0.1f;`.
        r *= 1.0;
        g *= 0.5;
        b *= 0.1;
    } else if kind == GOLDEN_BULLET {
        // `:16488-16493` — 287 (S1-P-i18): `num *= 0.9f; num2 *= 1f;
        // num3 *= 0.4f;`.
        r *= 0.9;
        g *= 1.0;
        b *= 0.4;
    } else if kind == VENOM_BULLET {
        // `:16494-16498` — 283 (S1-P-i18): `num *= 0.8f; num2 *= 0.1f;` — the
        // blue channel keeps the amount (no `num3` line in the C# block).
        r *= 0.8;
        g *= 0.1;
    } else if kind == QUARTER_NOTE || kind == EIGHTH_NOTE || kind == TIED_EIGHTH_NOTE {
        // `:16523-16528` — 76/77/78 (the harp notes): `num *= 1f;
        // num2 *= 0.3f; num3 *= 0.6f;`.
        r *= 1.0;
        g *= 0.3;
        b *= 0.6;
    } else if kind == RAINBOW_ROD_BULLET {
        // `:16505-16510` — 79: absolute `Main.DiscoR/G/B / 255f` — the
        // amount is ignored past the gate.
        r = p.disco[0] as f32 / 255.0;
        g = p.disco[1] as f32 / 255.0;
        b = p.disco[2] as f32 / 255.0;
    } else if kind == ICE_BLOCK {
        // `:16511-16516` — 80: `num *= 0f; num2 *= 0.8f; num3 *= 1f;`.
        r *= 0.0;
        g *= 0.8;
        b *= 1.0;
    } else if kind == EYE_LASER || kind == PURPLE_LASER {
        // `:16517-16522` — 83/88: `num *= 0.7f; num2 *= 0f; num3 *= 1f;`.
        r *= 0.7;
        g *= 0.0;
        b *= 1.0;
    } else if kind == DESTROYER_LASER {
        // `:16523-16528` — 100: `num *= 1f; num2 *= 0.5f; num3 *= 0f;`.
        r *= 1.0;
        g *= 0.5;
        b *= 0.0;
    } else if kind == MINI_RETINA_LASER || kind == PROBE_LASER {
        // `:16553-16558` — 84/389: `num *= 0.8f;
        // num2 *= 0f; num3 *= 0.5f;`.
        r *= 0.8;
        g *= 0.0;
        b *= 0.5;
    } else if kind == CRYSTAL_BULLET || kind == CRYSTAL_SHARD {
        // `:16535-16540` — 89/90 (S1-P-i18): `num2 *= 0.2f; num3 *= 1f;
        // num *= 0.05f;`.
        g *= 0.2;
        b *= 1.0;
        r *= 0.05;
    } else if kind == CRYSTAL_SHARD_MELEE {
        // `:16541-16546` — 1134: `num2 *= 0.2f; num3 *= 0.9f; num *= 0.5f;`.
        g *= 0.2;
        b *= 0.9;
        r *= 0.5;
    } else if kind == LIGHT_DISC {
        // `:16547-16552` — 106: `num *= 0f; num2 *= 0.5f; num3 *= 1f;`.
        r *= 0.0;
        g *= 0.5;
        b *= 1.0;
    } else if kind == ICE_BOOMERANG {
        // `:16553-16558` — 113: `num *= 0.25f; num2 *= 0.75f; num3 *= 1f;`.
        r *= 0.25;
        g *= 0.75;
        b *= 1.0;
    } else if kind == UNHOLY_TRIDENT || kind == UNHOLY_TRIDENT_HOSTILE {
        // `:16559-16564` — 114/115: `num *= 0.5f; num2 *= 0.05f;
        // num3 *= 1f;`.
        r *= 0.5;
        g *= 0.05;
        b *= 1.0;
    } else if kind == SWORD_BEAM {
        // `:16565-16568` — 116: `num3 *= 0.25f;`.
        b *= 0.25;
    } else if kind == MUSHROOM_SPORE {
        // `:16593-16597` — 131: `num *= 0.1f; num2 *= 0.4f;` — the blue
        // channel keeps the amount (no `num3` line in the C# block).
        r *= 0.1;
        g *= 0.4;
    } else if kind == TERRA_BEAM || kind == NIGHT_BEAM {
        // `:16574-16578` — 132/157: `num *= 0.2f; num3 *= 0.6f;`.
        r *= 0.2;
        b *= 0.6;
    } else if kind == LIGHT_BEAM {
        // `:16579-16584` — 156: `num *= 1f; num3 *= 0.6f; num2 = 0f;`.
        r *= 1.0;
        b *= 0.6;
        g = 0.0;
    } else if kind == ENCHANTED_BEAM {
        // `:16585-16590` — 173: `num *= 0.3f; num3 *= 1f; num2 = 0.4f;`.
        r *= 0.3;
        b *= 1.0;
        g = 0.4;
    } else if kind == CHLOROPHYTE_BULLET {
        // `:16591-16595` — 207 (S1-P-i18): `num *= 0.4f; num3 *= 0.4f;` — the
        // green channel keeps the amount (no `num2` line in the C# block).
        r *= 0.4;
        b *= 0.4;
    } else if kind == BALL_OF_FROST {
        // `:16596-16600` — 253: `num = 0f; num2 *= 0.4f;`.
        r = 0.0;
        g *= 0.4;
    } else if kind == WISP {
        // `:16625-16638` — 211 Wisp: `num *= 0.5f; num2 *= 0.9f;
        // num3 *= 1f;`. The C# tail (`:16630-16637`) then rewrites
        // `this.light` to `1.5f` (`localAI[0] == 0f`) or `1f` for the next
        // call — that slot write runs in the per-sub-step feed after this
        // call (`projectile.rs`).
        r *= 0.5;
        g *= 0.9;
        b *= 1.0;
    } else if matches!(kind, 226 | 221 | 229) {
        // `:16649-16654` — 226 (221/229 share the arm; the 229
        // ChlorophyteOrb is the lit one): `num *= 0.25f; num2 *= 1f;
        // num3 *= 0.5f;`.
        r *= 0.25;
        g *= 1.0;
        b *= 0.5;
    } else if kind == 251 {
        // `:16630-16641` — RainbowBack's disco tint, scaled by the amount:
        // `num = ((DiscoR/255) + 1) / 2 * light` per channel.
        r = (p.disco[0] as f32 / 255.0 + 1.0) / 2.0 * light;
        g = (p.disco[1] as f32 / 255.0 + 1.0) / 2.0 * light;
        b = (p.disco[2] as f32 / 255.0 + 1.0) / 2.0 * light;
    } else if kind == ICHOR_ARROW || kind == ICHOR_BULLET {
        // `:16642-16647` — 278/279: `num *= 1f; num2 *= 1f; num3 *= 0f;`.
        r *= 1.0;
        g *= 1.0;
        b *= 0.0;
    }
    // Kinds with no chain arm (the 6 Enchanted Boomerang, the plain hooks
    // 13/32 and their riders) keep num/num2/num3 at the amount on all three
    // channels — the C# fall-through leaves them untouched.
    //
    // `:16673-16681` — the 870 flood-fill spread runs in the feed
    // (`projectile.rs`); this pure chain returns the centre `AddLight`
    // (the common integer-halved tail `:16684`,
    // `(int)((position.X + (float)(width / 2)) / 16f)`).
    let half_w = (width as i32 / 2) as f32;
    let half_h = (height as i32 / 2) as f32;
    Some((
        ((pos.x + half_w) / 16.0) as i32,
        ((pos.y + half_h) / 16.0) as i32,
        [r, g, b],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, spawnable_kinds};

    fn at(kind: u16, light: f32) -> Option<(i32, i32, [f32; 3])> {
        proj_light(
            kind,
            light,
            Vec2::new(160.0, 176.0),
            16.0,
            16.0,
            false,
            0,
            &LightParams::default(),
        )
    }

    #[test]
    fn the_harp_notes_and_mushroom_spore_scale_the_amount() {
        // `:16523-16528` — 76/77/78: `num *= 1f; num2 *= 0.3f; num3 *= 0.6f;`.
        for kind in [QUARTER_NOTE, EIGHTH_NOTE, TIED_EIGHTH_NOTE] {
            let l = crate::projectile::set_defaults_light(kind); // `:1607` — 0.3
            assert_eq!(l, 0.3f32, "kind {kind} SetDefaults light");
            assert_eq!(
                at(kind, l).unwrap().2,
                [l, l * 0.3, l * 0.6],
                "kind {kind}"
            );
        }
        // `:16593-16597` — 131: `num *= 0.1f; num2 *= 0.4f;` — blue keeps
        // the amount (no `num3` line).
        let m = crate::projectile::set_defaults_light(MUSHROOM_SPORE); // `:2238` — 0.5
        assert_eq!(m, 0.5f32);
        assert_eq!(
            at(MUSHROOM_SPORE, m).unwrap().2,
            [m * 0.1, m * 0.4, m]
        );
    }

    #[test]
    fn the_wisp_arm_scales_half_and_nine_tenths() {
        // `:16625-16638` — 211: `num *= 0.5f; num2 *= 0.9f; num3 *= 1f;`
        // (the SetDefaults light is 1f, `Projectile.cs:3035`; the arm's
        // `this.light` rewrite by `localAI[0]` stays with the slot side).
        let l = 1.0f32;
        let (x, y, rgb) = at(WISP, l).expect("the wisp lights");
        assert_eq!(rgb, [l * 0.5, l * 0.9, l]);
        // The C# tail (`:16630-16637`) rewrites the slot's `light` to 1.5
        // (`localAI[0] == 0f`) or 1.0 in the sub-step feed; the next call
        // then emits the 1.5-scaled (0.75, 0.9*1.5, 1.5).
        let b = 1.5f32;
        let (_, _, bright) = at(WISP, b).expect("the wisp lights");
        assert_eq!(bright, [b * 0.5, b * 0.9, b]);
        // The helper box centres on (168, 184) → tile (10, 11); the C#'s
        // 24×24 Wisp box ((172, 188)) lands on the same tile.
        assert_eq!((x, y), (10, 11));
    }

    #[test]
    fn the_zero_amount_early_returns() {
        // `:16155-16158` — `!(this.light > 0f)` returns before the chain,
        // even for the absolute-colour kinds (488/79).
        assert!(at(MUSKET_BALL, 0.0).is_none());
        assert!(at(ILLUMINANT_HOOK, 0.0).is_none());
        assert!(at(RAINBOW_ROD_BULLET, 0.0).is_none());
        // Negative and NaN amounts fail the `> 0f` test too.
        assert!(at(MUSKET_BALL, -0.5).is_none());
        assert!(at(MUSKET_BALL, f32::NAN).is_none());
    }

    #[test]
    fn the_bullets_take_the_common_14_110_180_arm() {
        // `:16338-16342` — (l, 0.7l, 0.1l); the musket ball's 0.5
        // (`Projectile.cs:957`) gives (0.5, 0.35, 0.05). The box (160, 176,
        // 16, 16) centres on (168, 184) → tile (10, 11).
        let l = 0.5f32;
        let (x, y, rgb) = at(MUSKET_BALL, l).expect("the musket ball lights");
        assert_eq!((x, y), (10, 11));
        assert_eq!(rgb, [l, l * 0.7, l * 0.1]);
        assert_eq!(at(BULLET_SNOWMAN, l).unwrap().2, [l, l * 0.7, l * 0.1]);
        assert_eq!(at(PIRATE_ARROW, l).unwrap().2, [l, l * 0.7, l * 0.1]);
    }

    #[test]
    fn the_flame_arrow_arm_and_the_armless_boomerang() {
        // `:16273-16277` — 2/82: (l, 0.75l, 0.55l).
        let l = 1.0f32; // `Projectile.cs:824`
        assert_eq!(at(FLAME_ARROW, l).unwrap().2, [l, l * 0.75, l * 0.55]);
        assert_eq!(
            at(crate::projectile::FLAMING_ARROW_HOSTILE, l).unwrap().2,
            [l, l * 0.75, l * 0.55]
        );
        // The 6 Enchanted Boomerang has NO chain arm — the amount rides
        // all three channels (`:16159-16161`'s start values).
        let e = 0.4f32; // `:872`
        assert_eq!(
            at(crate::projectile::ENCHANTED_BOOMERANG, e).unwrap().2,
            [e, e, e]
        );
    }

    #[test]
    fn the_absolute_colour_arms_ignore_the_amount() {
        // 15 (`:16348-16353`): r pinned to 1, g/b scale the amount.
        let l = 0.8f32; // `:970`
        assert_eq!(at(BALL_OF_FIRE, l).unwrap().2, [1.0, l * 0.4, l * 0.1]);
        // 16 (`:16354-16359`): b pinned to 1.
        assert_eq!(at(MAGIC_MISSILE, l).unwrap().2, [l * 0.1, l * 0.4, 1.0]);
        // 488 (`:16315-16320`): fully absolute — a doubled amount changes
        // nothing.
        assert_eq!(at(ILLUMINANT_HOOK, 0.3).unwrap().2, [0.3, 0.0, 0.25]);
        assert_eq!(at(ILLUMINANT_HOOK, 0.6).unwrap().2, [0.3, 0.0, 0.25]);
        // 27 (`:16380-16385`): r zeroed, b pinned to 1.
        assert_eq!(at(WATER_BOLT, 1.0).unwrap().2, [0.0, 0.3, 1.0]);
        // 45 (`:16402-16407`): b pinned to 1.
        let d = 0.2f32; // `:1288`
        assert_eq!(at(DEMON_SCYTHE, d).unwrap().2, [d * 0.6, d * 0.1, 1.0]);
        // 173 (`:16585-16590`): g pinned to 0.4.
        assert_eq!(at(ENCHANTED_BEAM, d).unwrap().2, [d * 0.3, 0.4, d]);
        // 253 (`:16596-16600`): r zeroed absolutely.
        let f = 0.8f32; // `:3364`
        assert_eq!(at(BALL_OF_FROST, f).unwrap().2, [0.0, f * 0.4, f]);
    }

    #[test]
    fn the_rainbow_rod_bullet_rides_the_disco_params() {
        // `:16505-16510` — absolute Main.DiscoR/G/B / 255f.
        let p = LightParams {
            disco: [51, 102, 204],
            ..Default::default()
        };
        let got = proj_light(
            RAINBOW_ROD_BULLET,
            0.8, // `:1600`
            Vec2::new(160.0, 176.0),
            32.0,
            32.0,
            false,
            0,
            &p,
        )
        .expect("the rainbow rod bullet lights");
        assert_eq!(got.2, [51.0 / 255.0, 102.0 / 255.0, 204.0 / 255.0]);
        // The 32x32 box centres on (176, 192) → tile (11, 12).
        assert_eq!((got.0, got.1), (11, 12));
    }

    #[test]
    fn the_golem_eye_beam_blacks_out_on_the_good_world() {
        // `:16234-16243` — 259: (0.3, 0.3, 0.03) normally, all-zero under
        // Main.getGoodWorld (the source still appends the zero light).
        let l = 0.3f32; // `:3436`
        assert_eq!(at(GOLEM_EYE_BEAM, l).unwrap().2, [l, l, l * 0.1]);
        let dark = proj_light(
            GOLEM_EYE_BEAM,
            l,
            Vec2::new(160.0, 176.0),
            8.0,
            8.0,
            true,
            0,
            &LightParams::default(),
        )
        .expect("the zeroed light is still appended");
        assert_eq!(dark.2, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_crystal_storm_arm_halves_red_and_kills_green() {
        // `:16283-16287` — 94: (0.5l, 0, l). The aiStyle-24 arm rewrites
        // the amount to `scale * 0.5f` per tick (`:25953`): at scale 1.2
        // the shard contributes (0.3, 0, 0.6).
        let l = 1.2f32 * 0.5;
        assert_eq!(at(CRYSTAL_STORM, l).unwrap().2, [l * 0.5, 0.0, l]);
        // 1134 (`:16541-16546`): the yoyo shard's (0.5l, 0.2l, 0.9l).
        let s = 0.5f32; // `:10644`
        assert_eq!(
            at(CRYSTAL_SHARD_MELEE, s).unwrap().2,
            [s * 0.5, s * 0.2, s * 0.9]
        );
    }

    #[test]
    fn the_lasers_and_hooks_keep_their_arm_colours() {
        // 83/88 (`:16517-16522`): (0.7l, 0, l).
        let l = 0.75f32; // `:1639`/`:1709`
        assert_eq!(at(EYE_LASER, l).unwrap().2, [l * 0.7, 0.0, l]);
        assert_eq!(at(PURPLE_LASER, l).unwrap().2, [l * 0.7, 0.0, l]);
        // 100 (`:16523-16528`): (l, 0.5l, 0).
        assert_eq!(at(DESTROYER_LASER, l).unwrap().2, [l, l * 0.5, 0.0]);
        // 389 + 84 (`:16553-16558`): (0.8l, 0, 0.5l) — the 84 PinkLaser's
        // SetDefaults light 0.75 (`:1684`) rides `set_defaults_light`.
        assert_eq!(at(MINI_RETINA_LASER, l).unwrap().2, [l * 0.8, 0.0, l * 0.5]);
        assert_eq!(at(PROBE_LASER, l).unwrap().2, [l * 0.8, 0.0, l * 0.5]);
        // 73/74 (`:16458-16469`): the blue/red mirror pair at 0.4 (`:1546`).
        let h = 0.4f32;
        assert_eq!(at(DUAL_HOOK_BLUE, h).unwrap().2, [h * 0.4, h * 0.6, h]);
        assert_eq!(at(DUAL_HOOK_RED, h).unwrap().2, [h, h * 0.4, h * 0.6]);
        // 446 (`:16200-16204`): (0, l, 0.8l) at 0.7 (`:5186`).
        let a = 0.7f32;
        assert_eq!(at(ANTI_GRAVITY_HOOK, a).unwrap().2, [0.0, a, a * 0.8]);
        // 332 (`:16229-16233`): (l, 0.6l, 0.1l) at 0.5 (`:4256`).
        let c = 0.5f32;
        assert_eq!(at(CHRISTMAS_HOOK, c).unwrap().2, [c, c * 0.6, c * 0.1]);
    }

    #[test]
    fn the_glowstick_family_arms_match_the_csharp_colours() {
        // S1-P-i42 — `Projectile.cs:16408-16439`, the six glowstick arms at
        // light = 1 (`set_defaults_light`). The expectations are the f32
        // PRODUCTS (the C# multiplies the f32 amount), not rounded literals.
        let l = 1.0f32;
        // 50 (`:16410-16411`): (0.7l, l, 0.8l).
        assert_eq!(
            at(crate::projectile::GLOWSTICK, l).unwrap().2,
            [l * 0.7, l, l * 0.8]
        );
        // 515 (`:16415-16416`): (l, 0.6l, 0.85l).
        assert_eq!(
            at(crate::projectile::BOUNCY_GLOWSTICK, l).unwrap().2,
            [l, l * 0.6, l * 0.85]
        );
        // 870 (`:16420-16421`): (0.9l, 0.35, l) — g absolute.
        assert_eq!(
            at(crate::projectile::FAIRY_GLOWSTICK, l).unwrap().2,
            [l * 0.9, 0.35, l]
        );
        // 53 (`:16425-16426`): (0.7l, 0.8l, l).
        assert_eq!(
            at(crate::projectile::STICKY_GLOWSTICK, l).unwrap().2,
            [l * 0.7, l * 0.8, l]
        );
        // 473 (`:16430-16432`): (1.05l, 0.95l, 0.55l).
        assert_eq!(
            at(crate::projectile::SPELUNKER_GLOWSTICK, l).unwrap().2,
            [l * 1.05, l * 0.95, l * 0.55]
        );
    }

    #[test]
    fn the_rainbow_glowstick_rides_the_disco_params() {
        // `:16434-16439` — 1089: absolute Main.DiscoR/G/B / 255f.
        let p = LightParams {
            disco: [255, 128, 0],
            ..Default::default()
        };
        let got = proj_light(
            crate::projectile::RAINBOW_GLOWSTICK,
            1.0,
            Vec2::new(160.0, 176.0),
            6.0,
            6.0,
            false,
            0,
            &p,
        )
        .expect("the rainbow glowstick lights");
        assert_eq!(got.2, [1.0, 128.0 / 255.0, 0.0]);
    }

    #[test]
    fn the_negative_position_truncates_the_quotient() {
        // `(int)(v / 16f)` truncates toward zero: the 16x16 box at
        // (-20, -20) centres on (-12, -12); -12/16 = -0.75 → 0 on both axes.
        let got = proj_light(
            MUSKET_BALL,
            0.5,
            Vec2::new(-20.0, -20.0),
            16.0,
            16.0,
            false,
            0,
            &LightParams::default(),
        )
        .unwrap();
        assert_eq!((got.0, got.1), (0, 0));
    }

    #[test]
    fn proj_center_halves_the_integer_box_like_the_csharp_tail() {
        // `:16659` halves the INTEGER width/height before the float cast
        // (`(int)((position.X + (float)(width / 2)) / 16f)`). The tail
        // repeats that integer half, so odd post-scale sides (36's 5x5,
        // 90's 7x7 — F455) land on the C# tile.
        let pos = Vec2::new(159.5, 175.25);
        for kind in spawnable_kinds() {
            let Some(d) = proj_data(kind) else { continue };
            if d.light <= 0.0 {
                continue;
            }
            let ix = ((pos.x + (d.w as i32 / 2) as f32) / 16.0) as i32;
            let iy = ((pos.y + (d.h as i32 / 2) as f32) / 16.0) as i32;
            let got = proj_light(
                kind,
                d.light,
                pos,
                d.w,
                d.h,
                false,
                0,
                &LightParams::default(),
            )
            .unwrap_or_else(|| panic!("kind {kind} lights"));
            assert_eq!((got.0, got.1), (ix, iy), "kind {kind}");
        }
    }

    #[test]
    fn the_209_1114_257_9_19_22_876_arms_match_the_csharp_colours() {
        // `:16345-16349` — the Falling Star (92): `num2 *= 0.6f; num *= 0.8f;`
        // (blue keeps the amount). The aiStyle-5 tick sets light 0.9.
        let l = 0.9f32;
        assert_eq!(
            at(FALLING_STAR, l).unwrap().2,
            [l * 0.8, l * 0.6, l]
        );
        // `:16231-16236` — 876: `num *= 0.1f; num2 *= 0.7f; num3 *= 1f;`.
        assert_eq!(at(876, l).unwrap().2, [l * 0.1, l * 0.7, l]);
        // `:16312-16317` — 1114: `0.6 / 0.45 / 0.2`.
        assert_eq!(at(1114, l).unwrap().2, [l * 0.6, l * 0.45, l * 0.2]);
        // `:16329-16333` — 257: `num2 *= 0.9f; num *= 0.1f;`.
        assert_eq!(at(257, l).unwrap().2, [l * 0.1, l * 0.9, l]);
        // `:16334-16338` — 9: `num2 *= 0.1f; num3 *= 0.6f;`.
        assert_eq!(at(9, l).unwrap().2, [l, l * 0.1, l * 0.6]);
        // `:16389-16393` — 19: `num2 *= 0.5f; num3 *= 0.1f;`.
        assert_eq!(at(19, l).unwrap().2, [l, l * 0.5, l * 0.1]);
        // `:16399-16403` — 22: `num = 0f; num2 = 0f;`.
        assert_eq!(at(22, l).unwrap().2, [0.0, 0.0, l]);
        // `:16639-16648` — 209: `num6 = (255 - alpha) / 255` times
        // `0.3 / 0.4 / 1.75`; alpha 0 leaves the full colour.
        let full = proj_light(
            209,
            0.5,
            Vec2::new(160.0, 176.0),
            12.0,
            32.0,
            false,
            0,
            &LightParams::default(),
        )
        .unwrap();
        assert_eq!(full.2, [0.5 * 0.3, 0.5 * 0.4, 0.5 * 1.75]);
        let faded = proj_light(
            209,
            0.5,
            Vec2::new(160.0, 176.0),
            12.0,
            32.0,
            false,
            102,
            &LightParams::default(),
        )
        .unwrap();
        let f = (255.0f32 - 102.0) / 255.0;
        assert_eq!(faded.2, [0.5 * 0.3 * f, 0.5 * 0.4 * f, 0.5 * 1.75 * f]);
    }

    /// Scripted `DropRng` for the C0055 arms: records every `(min, max)`
    /// range draw and returns the scripted value clamped into the band.
    struct ScriptRng {
        value: i32,
        draws: Vec<(i32, i32)>,
    }

    impl tr_core::loot::DropRng for ScriptRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.value.clamp(min, max - 1)
        }

        fn next_float(&mut self) -> f32 {
            0.5
        }
    }

    fn at_rng(
        kind: u16,
        light: f32,
        p: &LightParams,
        rng: &mut dyn tr_core::loot::DropRng,
    ) -> Option<(i32, i32, [f32; 3])> {
        proj_light_rng(
            kind,
            light,
            Vec2::new(160.0, 176.0),
            16.0,
            16.0,
            false,
            0,
            p,
            rng,
        )
    }

    /// `:16239-16240` / `:16247-16248` in f32: `(float)Next(28, 42) * 0.005f`
    /// then `+= (float)(270 - Main.mouseTextColor) / 500f`.
    fn num_tail(draw: i32, mouse_text_color: u8) -> f32 {
        draw as f32 * 0.005 + (270 - mouse_text_color as i32) as f32 / 500.0
    }

    #[test]
    fn a5_c0055_867_1000_light_arms_draw_next_28_42_and_colour() {
        // C0055 — `Projectile.cs:16237-16252`: 867/1000 are lit rows
        // (`light = 0.6` from `:8384`/`:9553`, a10-0003), each arm draws
        // `Main.rand.Next(28, 42)` once per ProjLight call and replaces the
        // amount with the mouseTextColor-modulated colour.
        assert_eq!(crate::projectile::set_defaults_light(867), 0.6);
        assert_eq!(crate::projectile::set_defaults_light(1000), 0.6);

        for (kind, draw, mtc) in [
            (867u16, 28, 225u8),
            (867, 41, 190),
            (1000, 28, 255),
            (1000, 41, 200),
        ] {
            let p = LightParams {
                mouse_text_color: mtc,
                ..Default::default()
            };
            let mut rng = ScriptRng {
                value: draw,
                draws: Vec::new(),
            };
            let lit = at_rng(kind, 0.6, &p, &mut rng).expect("867/1000 light");
            // Exactly one `Next(28, 42)` draw per call.
            assert_eq!(rng.draws, vec![(28, 42)], "kind {kind}: one Next(28, 42)");
            let n = num_tail(draw, mtc);
            let want = if kind == 867 {
                [0.1f32, 0.3 + n / 2.0, 0.6 + n]
            } else {
                [0.3 + n * 0.25, 0.35 + n * 0.75, 0.5 + n]
            };
            assert_eq!(lit.2, want, "kind {kind} draw {draw} mtc {mtc}");
            // The box (160, 176, 16x16) centres on (168, 184) -> tile (10, 11).
            assert_eq!((lit.0, lit.1), (10, 11));
        }
    }

    #[test]
    fn a5_c0055_867_1000_advance_the_shared_stream_once_per_call() {
        // The live `UpdateProjectiles` stream: each 867/1000 call consumes
        // exactly one `Next(28, 42)`, so a following AI/dust draw lands on
        // the C# stream position.
        let p = LightParams::default();
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut reference = tr_core::tile_light::FastRandom::new(7);
        for kind in [867u16, 1000, 867, 1000] {
            let _ = at_rng(kind, 0.6, &p, &mut rng).expect("lit");
            let _ = reference.next_range(28, 42);
        }
        assert_eq!(rng.next_range(0, 1000), reference.next_range(0, 1000));

        // The `light > 0f` gate precedes the chain: a dark 867 draws nothing.
        let mut probe = ScriptRng {
            value: 35,
            draws: Vec::new(),
        };
        assert!(at_rng(867, 0.0, &p, &mut probe).is_none());
        assert!(probe.draws.is_empty(), "zero light must not draw");

        // Every other arm stays RNG-free.
        for kind in [876u16, 446, 329, 999] {
            let mut probe = ScriptRng {
                value: 35,
                draws: Vec::new(),
            };
            assert!(at_rng(kind, 0.6, &p, &mut probe).is_some());
            assert!(probe.draws.is_empty(), "kind {kind} must not draw");
        }
    }

    #[test]
    fn a5_c0055_proj_light_wrapper_keeps_the_colour_formula_without_stream() {
        // The 8-arg compatibility wrapper (un-wired callsites/tests) keeps
        // the C# formula with the nominal mid-band draw 35 and the stock
        // mouseTextColor 225; `p.mouse_text_color` drives the fade term.
        let l = 0.6f32;
        let p = LightParams::default();
        assert_eq!(p.mouse_text_color, 225, "the stock mouseTextColor");
        let n = num_tail(35, 225);
        assert_eq!(at(867, l).unwrap().2, [0.1f32, 0.3 + n / 2.0, 0.6 + n]);
        assert_eq!(
            at(1000, l).unwrap().2,
            [0.3 + n * 0.25, 0.35 + n * 0.75, 0.5 + n]
        );
        // `(270 - mtc) / 500f`: a brighter cursor dims both arms.
        let bright = LightParams {
            mouse_text_color: 255,
            ..Default::default()
        };
        let mut rng = ScriptRng {
            value: 35,
            draws: Vec::new(),
        };
        let got = at_rng(867, l, &bright, &mut rng).unwrap();
        let nb = num_tail(35, 255);
        assert_eq!(got.2, [0.1f32, 0.3 + nb / 2.0, 0.6 + nb]);
        assert!(got.2[2] < at(867, l).unwrap().2[2]);
        assert_eq!(rng.draws, vec![(28, 42)]);
    }
}
