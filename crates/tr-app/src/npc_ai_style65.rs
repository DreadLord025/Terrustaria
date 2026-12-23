//! W4-d30 (aiStyle-65) — the butterfly family, `NPC.AI`'s
//! `else if (this.aiStyle == 65) { this.AI_065_Butterflies(); }` dispatch
//! (`NPC.cs:34607-34610`) + the whole `AI_065_Butterflies` method
//! (`NPC.cs:45416-45673`), ported 1:1 as a PURE velocity machine
//! (code-only mode: no compiler/tests were run on this branch; the
//! witness tests below are written, not executed).
//!
//! ## Census (every `this.aiStyle = 65;` row in `NPC.cs`)
//!
//! Four kinds, all `SetDefaults`-verified:
//! * **Butterfly 356** (`NPCID.Butterfly`, `ID/NPCID.cs:11783`; row
//!   `NPC.cs:13571-13584`) — 10×10, damage 0, defense 0, lifeMax 5,
//!   npcSlots 0.25, `noGravity`, catchItem 1994 (the per-tick colour
//!   re-derive below shifts it 1994..2001).
//! * **GoldButterfly 444** (`ID/NPCID.cs:11955`; row `:14315-14329`) —
//!   the same zero-stat 10×10 row, catchItem 2891, rarity 3.
//! * **HellButterfly 653** (`ID/NPCID.cs:12377`; row `:17294-17308`) —
//!   10×10, `lavaImmune`, catchItem 4845 (lava bait). The ember glow +
//!   the 1/60 dust tail are 653-only.
//! * **EmpressButterfly 661** (`ID/NPCID.cs:12393`; row `:17395-17410`)
//!   — 10×10, `lavaImmune`, catchItem 4961, rarity 4. The Prismatic
//!   Lacewing: the rainbow glow + the fade/despawn machine are 661-only;
//!   its death spawns the Empress of Light (the `DoDeathEvents` case 661,
//!   `NPC.cs:80450-80460` — the boss-spawn seam, NOT this arm).
//!
//! NOT the projectile aiStyle 65 — that is the Sharknado Bolt 385
//! (`Projectile.cs:29947+`, ported as `projectile.rs::ai_sharknado_bolt`,
//! W-9), a different dispatch.
//!
//! ## The machine (C# order)
//!
//! 1. `:45420-45476` — type 661 ONLY: the rainbow `AddLight(Center, …)`,
//!    the fade counter `ai[2]` (clamped 0..num4, num4 = 50, or 60 when
//!    the target is a live player OUTSIDE the Hallow on a non-remix
//!    world — that case also forces the rise), the `ai[2] >= 60`
//!    despawn EARLY RETURN, the `Opacity` fade
//!    (`GetLerpValue(60, num4/2, ai[2], clamped)` — 1 while
//!    ai2 <= num4/2, falling to 0 at ai2 = 60), the 1/5-gated type-267
//!    shimmer dust + its half-scale clone, and
//!    `dontTakeDamage = ai[2] >= num4/2`.
//! 2. `:45477-45566` — `Main.netMode != 1` folds true (single-player):
//!    the one-time colour roll `ai[2]` (non-661, `Next(100)` ladder),
//!    the one-time scale latch `ai[3]` (`Next(75,111)*0.01f`), the
//!    `localAI[0]--` rearm timer; on expiry `Next(90,240)` +
//!    `TargetClosest()` + the FAR (>700 px, `localAI[3]` unset) speed
//!    ladder / NEAR wander quad, `netUpdate = true`.
//! 3. `:45567-45570` — `scale = ai[3]`; the 1/60 blend toward the aim.
//! 4. `:45571-45609` — the tile bounces: falling → the 3-tile down-scan
//!    (solid OR liquid flips the aim and damps ×0.9 INSIDE the loop,
//!    once per blocking tile); rising → the 30-tile down-scan for ANY
//!    solid, and only when none is found the single flip + damp.
//! 5. `:45610-45642` — the threat flee on a 15-tick cooldown (661: 10):
//!    the slot-order scan of hostile NPCs within 100 px of the centre
//!    (`Hitbox.Distance`), the averaged `DirectionFrom` push ×2, the
//!    16-speed `SafeNormalize` cap.
//! 6. `:45643-45657` — the `collideX` bounce (aim away from the
//!    velocity sign, velocity ×-0.2), the two facing ifs, the aim
//!    write-back LAST.
//! 7. `:45658-45661` — type 356: `catchItem = (short)(1994f + ai[2] -
//!    1f)`. The port's `bug_net.rs::catch_item(356, ai2)` already
//!    re-derives this every catch (`bug_net.rs:146-161`), so the module
//!    writes no item field — the wiring reads `ai[2]` through that seam.
//! 8. `:45662-45672` — type 653: the `netOffset` add, the ember
//!    `AddLight((int)Center.X/16, (int)Center.Y/16, 0.6, 0.3, 0.1)`,
//!    the 1/60-gated type-6 dust (alpha 254, velocity zeroed), the
//!    `netOffset` subtract.
//!
//! ## RNG order (by construction)
//!
//! The arm's `Main.rand` draws, in per-tick C# order:
//! 1. 661, `ai[2] > 0` after the clamp (`:45449-45474`): `Next(5)`
//!    (`:45454`); on 0: the `Dust.NewDust` internals (`:45458`, the
//!    real `DustPool::new_dust` — pressure bands + the default block),
//!    `NextVector2Circular(width, height)` (`:45459` — the angle
//!    `NextFloat` then the radial `NextFloat`, `Utils.cs:1293-1296`;
//!    the C# passes the FULL box as the half-extents, kept),
//!    `NextFloat()` (`:45460`, the velocity scale), `NextFloat()`
//!    (`:45463`, the fadeIn), then — only when the slot is not the
//!    6000 sentinel — `Dust.CloneDust`'s own `NewDust` internals
//!    (`:45467`, `Dust.cs:265-293`).
//! 2. non-661, `ai[2] == 0` (`:45479-45522`): ONE `Next(100)` — the
//!    colour ladder (roll 0 → ai2 6, 1-2 → 2, 3-8 → 3, 9-18 → 8,
//!    19-33 → 4, 34-52 → 7, 53-74 → 5, 75-99 → 1).
//! 3. `ai[3] == 0` (`:45523-45526`): ONE `Next(75, 111)` — the scale
//!    latch, drawn every tick until latched.
//! 4. rearm expiry (`:45528-45565`): `Next(90, 240)` (the timer,
//!    BEFORE the RNG-free `TargetClosest()`; C# draws `:45530` then
//!    calls it `:45531`), then the FAR branch:
//!    `Next(50, 151)` / `Next(150, 201)` (>1000) / `Next(100, 151)`
//!    (>850), `Next(100, 251)` (direction-scaled X), `Next(-50, 51)`,
//!    the CONDITIONAL `Next(100, 251)` Y-bias (only when
//!    `position.Y > player.Y - 100`); or the NEAR branch:
//!    `Next(26, 301)`, `Next(-100, 101)` ×2.
//! 5. 653 tail (`:45666-45670`): ONE `Next(60)`; on 0 the
//!    `Dust.NewDust` internals (type 6, alpha 254 — the type-6 tweak
//!    chain adds its own `Next(-10, 6)`).
//! The 661 despawn tick (`ai[2] >= 60`) returns BEFORE 2-5 — zero
//! further draws. Everything else (the blend, the bounces, the threat
//! scan, the facing) is pure maths. `UnifiedRandom` is the exact
//! `Main.rand` stream; the witnesses mirror the cited draws on a
//! cloned stream (and a twin `DustPool` for the dust internals) and
//! compare state, so a drifted order fails by construction.
//!
//! ## Documented folds (all cited)
//!
//! * `Main.netMode != 1` → true (single-player): the rearm block
//!   always runs; the despawn's `NetMessage.SendData(23)` (`:45444`)
//!   is the net seam — returned as [`Ai65Effects::despawn`].
//! * `GetTargetData()` (`:45428`, `NPC.cs:6932-6943`): 661 is NOT in
//!   `NPCID.Sets.UsesNewTargeting` (`ID/NPCID.cs:4777`), so the data
//!   is the player target when `HasValidTarget` (`NPC.cs:6688-6702` —
//!   target in 0..255, player active, !dead, !ghost) and `Invalid`
//!   otherwise; `Type == Player` always holds on the valid path. The
//!   caller resolves `Main.player[target].ZoneHallow` into
//!   [`Ai65Ctx::target_zone_hallow`] (the port's live zone scan).
//! * `Lighting.AddLight` → the [`Ai65Effects::light`] request (the
//!   `npc_lights.rs`/style64 seam). The 661 head light rides the
//!   `Vector2` overload (`Lighting.cs:139-142` — `(int)(v/16f)` per
//!   axis, the quotient truncation); the 653 tail truncates the
//!   centre BEFORE the divide (`(int)Center.X/16`). Both computed
//!   here; the two are mutually exclusive (different types).
//! * `this.Opacity` (`:45448`) — `Npc` has no opacity field; the value
//!   is RETURNED ([`Ai65Effects::opacity`]) for the wiring's draw
//!   fade. `dontTakeDamage` IS a live field, written in place.
//! * `active = false` (`:45441`) — the port's death resolution is the
//!   sim's retain; the module returns `despawn` and writes nothing
//!   else on that tick (the C# returns before every later block).
//! * The dust chains run the REAL `DustPool::new_dust`/`clone_dust`
//!   (the style75/frost-boss-b precedent) on the caller's stream —
//!   the draws are IN the arm, so a wholesale skip would break the
//!   RNG census. `Main.hslToRgb` is the byte-quantised
//!   `tile_light::hsl_to_rgb`; the `Color * 0.5f` multiplies are XNA's
//!   byte truncation (`(byte)(255f * 0.5f) = 127`, alpha included).
//! * `Main.tileSolid[type]` is the RUNTIME table (the style64 precedent):
//!   the generated `TILE_SOLID` verbatim. `SmoothWorld` clears the
//!   living-tree leaves 192 (`WorldGen.cs:16708`), but the later `Piles`
//!   pass restores them (`WorldGen.cs:19609`, `Main.tileSolid[192] = true`)
//!   and `Main.cs:10544` sets it too, so 192 IS solid at runtime.
//!   Platforms (`tileSolidTop`) do not bounce; liquid does, down-scan
//!   only (`:45578`).
//! * The normalize divides are f64 `Math.Sqrt` over an INT sum cast
//!   to f32 BEFORE the divide (`:45550`/`:45560`); NO zero guard —
//!   the C# NaN/Inf pass-through is kept (the style64 trap).
//! * `Entity.DirectionFrom` (`Entity.cs:210-213`) is XNA
//!   `Vector2.Normalize(Center - Source)` — the zero-vector NaN is
//!   kept; the 16-cap uses `SafeNormalize(Vector2.Zero)`
//!   (`Utils.cs:1928-1935` — zero/NaN falls back to (0,0)).
//! * The threat scan reuses `npc_ai_style64::Ai64NpcView` +
//!   `rect_distance` UNMODIFIED (the same `Main.npc` slot view and
//!   `Utils.cs:1548-1583` rect-to-point distance; the butterfly's own
//!   `damage == 0` excludes it, so the caller may include or drop its
//!   own view — byte-identical).
//!
//! WIRED for the GoldButterfly 444 (W4-c10 roster tail): the style-axis
//! `65 =>` claim (`npc.rs::ai_065_butterfly`) runs this module, the sim
//! pre-stamps the slot-ordered threat views (`butterfly_threat_views`,
//! the c9 Shimmerfly convention) and the FindFrame case 444
//! (`NPC.cs:73685-73719` — the 7-tick flap cycle, `rotation = vx*0.3`;
//! the 356-only `ai[2]-1` colour-row offset never fires for 444) landed
//! in `npc.rs::find_frame`. The 356/653/661 trio stays the d39/d43
//! roster lanes (the 661 fade/despawn + dust arms keep their seams).
//!
//! See docs/ANALYSIS.md "The butterfly family (W4-d30 aiStyle-65,
//! code-only)".

#![allow(dead_code)] // the 356/653/661 arms keep their seams (the d39/d43 roster lanes)

use crate::npc::Npc;
use crate::npc_ai_style64::{rect_distance, Ai64NpcView};
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::particles::{Color, DustPool, SpawnCtx, DUST_SENTINEL};
use tr_core::scene::get_lerp_value;
use tr_core::tiledata::TILE_SOLID;
use tr_core::unified_random::UnifiedRandom;
use tr_core::World;

/// `NPCID.Butterfly` (`ID/NPCID.cs:11783`; `SetDefaults` `NPC.cs:13571-13584`).
pub const BUTTERFLY: i32 = 356;
/// `NPCID.GoldButterfly` (`ID/NPCID.cs:11955`; `NPC.cs:14315-14329`).
pub const GOLD_BUTTERFLY: i32 = 444;
/// `NPCID.HellButterfly` (`ID/NPCID.cs:12377`; `NPC.cs:17294-17308`).
pub const HELL_BUTTERFLY: i32 = 653;
/// `NPCID.EmpressButterfly` (`ID/NPCID.cs:12393`; `NPC.cs:17395-17410`).
pub const EMPRESS_BUTTERFLY: i32 = 661;

/// The per-tick context the arm reads besides the NPC and the world.
pub struct Ai65Ctx<'a> {
    /// The `Main.player` slots — feeds `TargetClosest` (`:45531`) and
    /// the 661 target-data read (`:45428`). Non-empty (the C# always
    /// holds the 255 slots).
    pub players: &'a [TargetCandidate],
    /// `Main.npc[0..maxNPCs]` in slot order (the threat scan,
    /// `:45623-45631`) — the f32 sum accumulates in it.
    pub npcs: &'a [Ai64NpcView],
    /// `Main.EverLastingTicker` for the `targetSetFrame` stamp
    /// (`NPC.cs:78736`) — 0 until the ticker is plumbed.
    pub ticker: u64,
    /// `Main.GlobalTimeWrappedHourly` — the 661 rainbow hue
    /// (`:45422`/`:45458`).
    pub global_time_wrapped_hourly: f32,
    /// `Main.remixWorld` (`:45433`) — the world's REMIX seed flag.
    pub remix_world: bool,
    /// `Main.player[this.target].ZoneHallow` (`:45433`), resolved by
    /// the caller for the CURRENT target slot (the port's live zone
    /// scan; false when the target is invalid — the gate short-circuits
    /// on `Invalid` first, so the value is unread there).
    pub target_zone_hallow: bool,
}

/// The side effects the pure arm cannot apply itself.
#[derive(Default, Debug, PartialEq)]
pub struct Ai65Effects {
    /// The tick's `Lighting.AddLight` — `(tile_x, tile_y, [r, g, b])`.
    /// The 661 head light (`:45424`, the rainbow ×0.3 + 0.1) or the
    /// 653 tail light (`:45665`, the constant ember); never both (the
    /// types are disjoint). `None` only for 356/444: 661 still carries
    /// `Some` on its despawn tick (the head light runs BEFORE the
    /// despawn return at `:45439-45446`).
    pub light: Option<(i32, i32, [f32; 3])>,
    /// The 661 despawn (`:45439-45446`): `ai[2] >= 60` — the C#
    /// `active = false` + `SendData(23)` + RETURN. The caller
    /// deactivates the slot; nothing else ran this tick.
    pub despawn: bool,
    /// `this.Opacity` (`:45448`) — the 661 draw fade: 1 while
    /// ai2 <= num4/2, then linear to 0 at ai2 = 60 (`num3`).
    /// `Npc` has no opacity field; 0.0 for non-661
    /// (the C# never writes it there — the stock 1 is the draw-side
    /// default; the wiring reads this only for 661).
    pub opacity: f32,
}

/// `Main.tileSolid[type]` — the RUNTIME table: the generated `TILE_SOLID`
/// verbatim (the style64 precedent). `SmoothWorld` clears the living-tree
/// leaves (`WorldGen.cs:16708`, `tileSolid[192] = false`) but the later
/// `Piles` pass restores them (`WorldGen.cs:19609`, `tileSolid[192] = true`;
/// also `Main.cs:10544`), so 192 IS solid at runtime.
fn tile_solid_runtime(kind: u16) -> bool {
    TILE_SOLID.has(kind)
}

/// `Tile.nactive()` (`Tile.cs:240-247`): active AND not actuated-off.
fn nactive(t: &tr_core::tile::Tile) -> bool {
    t.active() && !t.inactive()
}

/// XNA `Vector2.Normalize` — the f32 sum, the f64 sqrt cast to f32,
/// the reciprocal, the two multiplies. A zero vector yields NaN
/// (0 × ∞); NO guard (the C# has none). The style64 twin, kept local
/// so this module does not edit that lane's file.
fn xna_normalize(x: f32, y: f32) -> (f32, f32) {
    let num = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * num, y * num)
}

/// `Utils.SafeNormalize(Vector2.Zero)` (`Utils.cs:1928-1935`): the
/// zero/NaN fallback to (0,0), else the XNA normalize.
fn safe_normalize_zero(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (0.0, 0.0)
    } else {
        xna_normalize(x, y)
    }
}

/// XNA `Vector2.Distance` — f32 sum, f64 sqrt cast back.
fn vector_distance(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// `Utils.NextVector2Circular(halfWidth, halfHeight)`
/// (`Utils.cs:1293-1296`): `NextVector2Unit() * (hw, hh) * NextFloat()`
/// — the angle draw then the radial draw (the editing.rs twin; the
/// `ToRotationVector2` trig is C# `(float)Math.Cos/Sin` = f64 math
/// cast back to f32).
fn next_vector2_circular(rng: &mut UnifiedRandom, hw: f32, hh: f32) -> (f32, f32) {
    let angle = rng.next_float() * std::f32::consts::TAU;
    let (ux, uy) = ((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    let radial = rng.next_float();
    (ux * hw * radial, uy * hh * radial)
}

/// `Main.hslToRgb(h, 1, 0.5) * mul` as XNA bytes — the palette's
/// byte-quantised floats recovered to bytes via `round` FIRST (the
/// `render/special_tiles.rs::cage_halo_color` precedent: a plain
/// `as u8` on the divide/multiply round-trip can truncate a hair-below
/// integer down a whole byte), then the `Color * float` operator's
/// per-component TRUNCATION (alpha included: `(byte)(255f * 0.5f) = 127`).
fn hsl_color_scaled(hue: f32, mul: f32) -> Color {
    let [r, g, b] = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.5);
    Color::new(
        ((r * 255.0).round() * mul) as u8,
        ((g * 255.0).round() * mul) as u8,
        ((b * 255.0).round() * mul) as u8,
        (255.0 * mul) as u8,
    )
}

/// The family entry — `AI_065_Butterflies` (`NPC.cs:45416-45673`).
/// Keep-one receipt (docs/research/338-band-65-72-retire.md §3b/§4 and
/// docs/research/350-c7-critter-family-final.md): the f18/d39
/// `pub fn ai_065_step` rewrite was a strict SUBSET of this arm (no 661
/// rainbow light/fade/despawn/267-dust head, no 653 netOffset/ember tail,
/// fixed 15-tick flee) and was DROPPED at merge — no duplicate style-65 body
/// is reintroduced here (E0428 forbidden); its 356 kind row and wiring were
/// re-pointed onto this canonical function.
/// `ty` is the vanilla `NPC.type`; `npc` must carry the kind's 10×10
/// `SetDefaults` box (via `size_override` until the kinds land). The
/// dust chains roll the caller's stream through the real pool (the
/// style75 precedent — the draws are IN the arm).
pub fn ai_065_butterflies(
    ty: i32,
    npc: &mut Npc,
    world: &World,
    ctx: &Ai65Ctx,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> Ai65Effects {
    debug_assert!(
        ty == BUTTERFLY || ty == GOLD_BUTTERFLY || ty == HELL_BUTTERFLY || ty == EMPRESS_BUTTERFLY,
        "aiStyle 65 has four members (356/444/653/661)"
    );
    let mut fx = Ai65Effects::default();
    // `:45418-45419` — the aim locals ride ai[0]/ai[1].
    let mut num = npc.ai[0];
    let mut num2 = npc.ai[1];

    if ty == EMPRESS_BUTTERFLY {
        // `:45422-45424` — the rainbow glow: hsl(time*0.33 % 1) ×0.3
        // + 0.1 per channel, at the Centre (the Vector2 overload's
        // `(int)(v/16f)` quotient truncation, Lighting.cs:139-142).
        let hue = (ctx.global_time_wrapped_hourly * 0.33) % 1.0;
        let [r, g, b] = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.5);
        let (cx, cy) = npc.center();
        fx.light = Some((
            (cx / 16.0) as i32,
            (cy / 16.0) as i32,
            [r * 0.3 + 0.1, g * 0.3 + 0.1, b * 0.3 + 0.1],
        ));
        // `:45425-45437` — the fade gate. num3 = 60 (the despawn
        // threshold), num4 = 50 (the clamp ceiling); a live player
        // target OUTSIDE the Hallow on a non-remix world raises the
        // ceiling to 60 AND forces the rise.
        let num3 = 60;
        let mut flag = false;
        let mut num4 = 50;
        // `GetTargetData()` (`:45428`): 661 is not in UsesNewTargeting,
        // so the data is the player target iff HasValidTarget
        // (`NPC.cs:6688-6702`).
        let valid = npc.target >= 0
            && npc.target < 255
            && (npc.target as usize) < ctx.players.len()
            && {
                let p = &ctx.players[npc.target as usize];
                p.active && !p.dead && !p.ghost
            };
        if !valid {
            flag = true; // `targetData.Invalid` (`:45429`).
        } else {
            let p = &ctx.players[npc.target as usize];
            let (pcx, pcy) = (
                p.x + p.width as f32 / 2.0,
                p.y + p.height as f32 / 2.0,
            );
            if vector_distance(pcx, pcy, cx, cy) >= 300.0 {
                flag = true; // `:45429` — the 300-px distance gate.
            }
            // `:45433-45437` — Type == Player always holds here.
            if !ctx.remix_world && !ctx.target_zone_hallow {
                num4 = num3;
                flag = true;
            }
        }
        // `:45438` — Clamp(ai[2] + (flag ? 1 : -1), 0, num4).
        npc.ai[2] = (npc.ai[2] + if flag { 1.0 } else { -1.0 }).clamp(0.0, num4 as f32);
        // `:45439-45446` — the despawn EARLY RETURN (SendData(23) is
        // the net seam; nothing below runs on this tick).
        if npc.ai[2] >= num3 as f32 {
            fx.despawn = true;
            return fx;
        }
        // `:45448` — Opacity = GetLerpValue(60, num4/2, ai[2], true).
        fx.opacity = get_lerp_value(num3 as f32, num4 as f32 / 2.0, npc.ai[2], true);
        // `:45449-45474` — the shimmer dust while fading.
        if npc.ai[2] > 0.0 {
            // `:45451-45452` — the flat 1-iteration loop.
            if rng.next_max(5) == 0 {
                // `:45456` — num6 = Lerp(0.9, 0.6, Opacity).
                let num6 = 0.9 + (0.6 - 0.9) * fx.opacity;
                // `:45458` — the type-267 dust, hue time*0.3 % 1, ×0.5.
                let dust_hue = (ctx.global_time_wrapped_hourly * 0.3) % 1.0;
                let (w, h) = npc.size();
                let num7 = dust.new_dust(
                    rng,
                    dust_ctx,
                    world,
                    glam::Vec2::new(npc.x, npc.y),
                    w as i32,
                    h as i32,
                    267,
                    0.0,
                    0.0,
                    0,
                    hsl_color_scaled(dust_hue, 0.5),
                    1.0,
                );
                // `:45459-45464` — the post-writes (the sentinel slot
                // included — the C# writes Main.dust[6000] too).
                {
                    let d = dust.slot_mut(num7);
                    let (ox, oy) = next_vector2_circular(rng, w, h);
                    d.position = glam::Vec2::new(cx + ox, cy + oy);
                    let vs = rng.next_float() * 0.8;
                    d.velocity *= vs;
                    d.velocity += glam::Vec2::new(npc.vx, npc.vy) * 0.6;
                    d.no_gravity = true;
                    d.fade_in = 0.6 + rng.next_float() * 0.7 * num6;
                    d.scale = 0.35;
                }
                // `:45465-45471` — the half-scale white clone.
                if num7 != DUST_SENTINEL {
                    let clone = dust.clone_dust(rng, dust_ctx, world, num7);
                    let d = dust.slot_mut(clone);
                    d.scale /= 2.0;
                    d.fade_in *= 0.85;
                    // `new Color(255,255,255,255) * 0.5f` — XNA byte
                    // truncation: 127 on all four channels.
                    d.color = Color::new(127, 127, 127, 127);
                }
            }
        }
        // `:45475` — dontTakeDamage = ai[2] >= num4/2 (INT division).
        npc.dont_take_damage = npc.ai[2] >= (num4 / 2) as f32;
    }

    // `:45477-45566` — the rearm block (netMode != 1 folds true).
    // `:45479-45522` — the one-time colour roll (non-661).
    if npc.ai[2] == 0.0 && ty != EMPRESS_BUTTERFLY {
        let num16 = rng.next_max(100);
        // `:45521` — the nested-ternary ladder, verbatim.
        let pick = if num16 == 0 {
            5
        } else if num16 < 3 {
            1
        } else if num16 < 9 {
            2
        } else if num16 < 19 {
            7
        } else if num16 < 34 {
            3
        } else if num16 < 53 {
            6
        } else if num16 >= 75 {
            0
        } else {
            4
        };
        npc.ai[2] = (1 + pick) as f32;
    }
    // `:45523-45526` — the one-time scale latch.
    if npc.ai[3] == 0.0 {
        npc.ai[3] = rng.next_range(75, 111) as f32 * 0.01;
    }
    // `:45527-45528` — the decrement runs EVERY tick.
    npc.local_ai[0] -= 1.0;
    if npc.local_ai[0] <= 0.0 {
        // `:45530` — the timer draw, BEFORE TargetClosest (`:45531`,
        // RNG-free — the npc_target.rs port, unmodified).
        npc.local_ai[0] = rng.next_range(90, 240) as f32;
        target_closest(npc, world, ctx.players, true, 65, ctx.ticker);
        // `:45532` — the horizontal gap to the (possibly new) target. A
        // sentinel/stale `target` (255) or an empty player slice reads the
        // C# inactive dummy slot instead of panicking (`Main.player` is a
        // fixed 256 slots, `Main.cs:1834`).
        let p = ctx.players.get(npc.target as usize).unwrap_or(&NO_TARGET);
        let (cx, _cy) = npc.center();
        let num17 = (cx - (p.x + p.width as f32 / 2.0)).abs();
        // `:45533-45553` — the FAR wander (>700, near-latch unset).
        if num17 > 700.0 && npc.local_ai[3] == 0.0 {
            let mut num18 = rng.next_range(50, 151) as f32 * 0.01;
            if num17 > 1000.0 {
                num18 = rng.next_range(150, 201) as f32 * 0.01;
            } else if num17 > 850.0 {
                num18 = rng.next_range(100, 151) as f32 * 0.01;
            }
            let num19 = npc.facing * rng.next_range(100, 251);
            let mut num20 = rng.next_range(-50, 51);
            // `:45546-45549` — the CONDITIONAL Y-bias draw.
            if npc.y > p.y - 100.0 {
                num20 -= rng.next_range(100, 251);
            }
            // `:45550-45552` — the int-sum f64 sqrt, cast BEFORE the
            // divide; NO zero guard (the C# NaN/Inf pass-through).
            let num21 = num18 / ((num19 * num19 + num20 * num20) as f64).sqrt() as f32;
            num = num19 as f32 * num21;
            num2 = num20 as f32 * num21;
        } else {
            // `:45554-45563` — the NEAR wander; the latch sticks at 1.
            npc.local_ai[3] = 1.0;
            let num22 = rng.next_range(26, 301) as f32 * 0.01;
            let num23 = rng.next_range(-100, 101);
            let num24 = rng.next_range(-100, 101);
            let num25 = num22 / ((num23 * num23 + num24 * num24) as f64).sqrt() as f32;
            num = num23 as f32 * num25;
            num2 = num24 as f32 * num25;
        }
        // `:45564`.
        npc.net_update = true;
    }

    // `:45567` — scale rides the latched ai[3] every tick.
    npc.scale = npc.ai[3];
    // `:45568-45570` — the 1/60 blend, f32 in the C#'s order.
    let num26 = 60.0f32;
    npc.vx = (npc.vx * (num26 - 1.0) + num) / num26;
    npc.vy = (npc.vy * (num26 - 1.0) + num2) / num26;

    // `:45571-45587` — falling: the 3-tile down-scan. A blocking tile
    // (solid OR liquid) flips the aim AND damps ×0.9 INSIDE the loop
    // (up to three damps in one tick). `(int)Center.X / 16` truncates
    // BEFORE the divide; the null-tile check is the C#'s own.
    if npc.vy > 0.0 {
        let num27 = 3;
        let (cx, cy) = npc.center();
        let num28 = (cx as i32) / 16;
        let num29 = (cy as i32) / 16;
        for j in num29..num29 + num27 {
            if let Some(t) = world.tile(num28, j) {
                if (nactive(t) && tile_solid_runtime(t.kind)) || t.liquid > 0 {
                    num2 *= -1.0;
                    if npc.vy > 0.0 {
                        npc.vy *= 0.9;
                    }
                }
            }
        }
    }
    // `:45588-45609` — rising: the 30-tile down-scan for ANY solid;
    // only when none is found, the single flip + damp (liquid does
    // not count here).
    if npc.vy < 0.0 {
        let num30 = 30;
        let mut flag2 = false;
        let (cx, cy) = npc.center();
        let num31 = (cx as i32) / 16;
        let num32 = (cy as i32) / 16;
        for k in num32..num32 + num30 {
            if let Some(t) = world.tile(num31, k) {
                if nactive(t) && tile_solid_runtime(t.kind) {
                    flag2 = true;
                }
            }
        }
        if !flag2 {
            num2 *= -1.0;
            if npc.vy < 0.0 {
                npc.vy *= 0.9;
            }
        }
    }

    // `:45610-45642` — the threat flee.
    if npc.local_ai[1] > 0.0 {
        npc.local_ai[1] -= 1.0;
    } else {
        // `:45616-45620` — the cooldown: 15, or 10 for the Empress.
        npc.local_ai[1] = if ty == EMPRESS_BUTTERFLY { 10.0 } else { 15.0 };
        let mut num33 = 0.0f32;
        let mut zero = (0.0f32, 0.0f32);
        let (cx, cy) = npc.center();
        // `:45623-45631` — the slot-order scan: active, damage > 0,
        // not friendly, Hitbox.Distance(Center) <= 100.
        for view in ctx.npcs {
            if view.active && view.damage > 0 && !view.friendly {
                let d = rect_distance(
                    view.x as i32,
                    view.y as i32,
                    view.width,
                    view.height,
                    cx,
                    cy,
                );
                if d <= 100.0 {
                    num33 += 1.0;
                    // `Entity.DirectionFrom` (Entity.cs:210-213).
                    let (sx, sy) = (
                        view.x + view.width as f32 / 2.0,
                        view.y + view.height as f32 / 2.0,
                    );
                    let (dx, dy) = xna_normalize(cx - sx, cy - sy);
                    zero.0 += dx;
                    zero.1 += dy;
                }
            }
        }
        // `:45632-45639` — the averaged ×2 push + the 16-cap via
        // SafeNormalize(Zero) (a NaN velocity zeroes).
        if num33 > 0.0 {
            npc.vx += zero.0 / num33 * 2.0;
            npc.vy += zero.1 / num33 * 2.0;
            let len = ((npc.vx * npc.vx + npc.vy * npc.vy) as f64).sqrt() as f32;
            if len > 16.0 {
                let (nx, ny) = safe_normalize_zero(npc.vx, npc.vy);
                npc.vx = nx * 16.0;
                npc.vy = ny * 16.0;
            }
        }
    }

    // `:45643-45647` — the wall bounce: the aim turns AWAY from the
    // velocity's sign (>= 0 → -|aim|, the NaN compare folds to the
    // first arm), the velocity kicks back ×-0.2.
    if npc.collide_x {
        num = if !(npc.vx < 0.0) { 0.0 - num.abs() } else { num.abs() };
        npc.vx *= -0.2;
    }
    // `:45648-45655` — the facing: two separate ifs; at vx == 0 (or
    // NaN) neither fires.
    if npc.vx < 0.0 {
        npc.facing = -1;
    }
    if npc.vx > 0.0 {
        npc.facing = 1;
    }
    // `:45656-45657` — the aim write-back, LAST.
    npc.ai[0] = num;
    npc.ai[1] = num2;
    // `:45658-45661` — the 356 catchItem re-derive is the
    // `bug_net.rs::catch_item(356, ai2)` seam (module docs) — no item
    // field write here.
    if ty == HELL_BUTTERFLY {
        // `:45664` — position += netOffset (the net-smoothing offset).
        npc.x += npc.net_offset.x;
        npc.y += npc.net_offset.y;
        // `:45665` — the ember light, `(int)Center.X / 16` (truncate
        // BEFORE the divide — NOT the 661 head's quotient form).
        let (cx, cy) = npc.center();
        fx.light = Some(((cx as i32) / 16, (cy as i32) / 16, [0.6, 0.3, 0.1]));
        // `:45666-45670` — the 1/60-gated type-6 dust, alpha 254.
        if rng.next_max(60) == 0 {
            let (w, h) = npc.size();
            let num34 = dust.new_dust(
                rng,
                dust_ctx,
                world,
                glam::Vec2::new(npc.x, npc.y),
                w as i32,
                h as i32,
                6,
                0.0,
                0.0,
                254,
                Color::default(),
                1.0,
            );
            dust.slot_mut(num34).velocity *= 0.0;
        }
        // `:45671` — position -= netOffset.
        npc.x -= npc.net_offset.x;
        npc.y -= npc.net_offset.y;
    }
    fx
}

#[cfg(test)]
mod tests {
    //! Witness tests — WRITTEN, NOT RUN (code-only mode). Each pins one
    //! C# branch against its citation; the RNG witnesses mirror the
    //! cited draws on a cloned `UnifiedRandom` (and a twin `DustPool`
    //! for the dust internals) and compare state, so a drifted draw
    //! order fails by construction.
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn air() -> World {
        World::new("t".into(), 400, 300)
    }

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

    /// A stand-in butterfly body: no aiStyle-65 kind exists yet, so the
    /// witnesses drive `ai_065_butterflies(ty, ...)` on a spare kind
    /// with the C#'s 10×10 box (`NPC.cs:13573-13574`) pinned via
    /// `size_override`. ai[2]/ai[3] pre-set so the one-time rolls stay
    /// out of the way unless a test wants them; live timers by default.
    fn fly(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Slime, x, y, 1, 0.0);
        n.size_override = Some((10.0, 10.0));
        n.hp = 5;
        n.max_hp = 5;
        n.ai[2] = 4.0; // a rolled colour
        n.ai[3] = 1.0; // a latched scale
        n.local_ai[0] = 50.0; // a live rearm timer
        n.local_ai[1] = 5.0; // a live flee cooldown
        n
    }

    fn ctx<'a>(players: &'a [TargetCandidate], npcs: &'a [Ai64NpcView]) -> Ai65Ctx<'a> {
        Ai65Ctx {
            players,
            npcs,
            ticker: 0,
            global_time_wrapped_hourly: 0.0,
            remix_world: false,
            target_zone_hallow: false,
        }
    }

    fn spawn_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(6400.0, 4800.0),
            max_dust_to_draw: 6000,
        }
    }

    fn solid(w: &mut World, x: i32, y: i32) {
        let t = w.tile_mut(x, y).unwrap();
        *t = Tile {
            kind: 1, // stone — in TILE_SOLID
            flags: FLAG_ACTIVE,
            ..Tile::default()
        };
    }

    /// Find a seed whose FIRST `Next(bound)` is 0 — the dust-gate
    /// witnesses need the gated branch without hand-computing the
    /// stream (the search runs at test time).
    fn seed_first_zero(bound: i32) -> u64 {
        let mut seed = 1u64;
        loop {
            let mut r = UnifiedRandom::new(seed as i32);
            if r.next_max(bound) == 0 {
                return seed;
            }
            seed += 1;
        }
    }

    /// The census: the four `this.aiStyle = 65;` rows and their NPCIDs.
    #[test]
    fn w4_d30_s65_the_family_is_the_four_butterflies() {
        assert_eq!(BUTTERFLY, 356, "NPCID.cs:11783, NPC.cs:13575");
        assert_eq!(GOLD_BUTTERFLY, 444, "NPCID.cs:11955, NPC.cs:14319");
        assert_eq!(HELL_BUTTERFLY, 653, "NPCID.cs:12377, NPC.cs:17298");
        assert_eq!(EMPRESS_BUTTERFLY, 661, "NPCID.cs:12393, NPC.cs:17399");
    }

    /// `NPC.cs:45479-45521` — the colour roll: ONE Next(100), the
    /// nested-ternary ladder. The witness replays the draw and checks
    /// the mapping for every band boundary via the mirrored roll.
    #[test]
    fn w4_d30_s65_the_colour_roll_draws_once_and_maps_the_ladder() {
        let w = air();
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        n.ai[2] = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        let roll = mirror.next_max(100);
        let want = 1 + if roll == 0 {
            5
        } else if roll < 3 {
            1
        } else if roll < 9 {
            2
        } else if roll < 19 {
            7
        } else if roll < 34 {
            3
        } else if roll < 53 {
            6
        } else if roll >= 75 {
            0
        } else {
            4
        };
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, mirror, "exactly one Next(100), nothing else");
        assert_eq!(n.ai[2], want as f32, ":45521");
        // The ladder's band edges, pinned as pure maths (`:45521`).
        let map = |r: i32| {
            1 + if r == 0 { 5 } else if r < 3 { 1 } else if r < 9 { 2 }
            else if r < 19 { 7 } else if r < 34 { 3 } else if r < 53 { 6 }
            else if r >= 75 { 0 } else { 4 }
        };
        assert_eq!((map(0), map(2), map(3), map(8)), (6, 2, 3, 3));
        assert_eq!((map(9), map(18), map(19), map(33)), (8, 8, 4, 4));
        assert_eq!((map(34), map(52), map(53), map(74)), (7, 7, 5, 5));
        assert_eq!((map(75), map(99)), (1, 1));
        // The next tick: rolled — no draw.
        let untouched = rng.clone();
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, untouched, "the colour never re-rolls");
    }

    /// `NPC.cs:45523-45526` + `:45567` — the scale latch draws
    /// Next(75,111) ONCE (ai[3] == 0), then scale rides it every tick.
    #[test]
    fn w4_d30_s65_the_scale_latch_draws_once_and_sticks() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        n.ai[3] = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        let want = mirror.next_range(75, 111) as f32 * 0.01;
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, mirror, "exactly one Next(75,111)");
        assert_eq!(n.ai[3], want, ":45525");
        assert_eq!(n.scale, want, ":45567");
        let untouched = rng.clone();
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, untouched, "the latch never re-draws");
    }

    /// `NPC.cs:45527-45564` — the NEAR rearm: Next(90,240), then
    /// Next(26,301), Next(-100,101) ×2, in order; localAI[3] latches
    /// to 1; netUpdate fires. (The 65 near speed is 26..300 — NOT the
    /// firefly's 5..150, `:45557` vs `:34059`.)
    #[test]
    fn w4_d30_s65_the_near_rearm_draws_the_cited_quad_in_order() {
        let w = air();
        let players = [cand(1620.0, 1500.0)]; // 25 px away — near
        let mut n = fly(1600.0, 1500.0);
        n.local_ai[0] = 1.0; // decrements to 0 → rearm
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let timer = mirror.next_range(90, 240);
        let speed = mirror.next_range(26, 301) as f32 * 0.01;
        let ax = mirror.next_range(-100, 101);
        let ay = mirror.next_range(-100, 101);
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, mirror, "the quad, in C# order, nothing else");
        assert_eq!(n.local_ai[0], timer as f32, ":45530");
        assert_eq!(n.local_ai[3], 1.0, ":45556 — the near latch");
        let norm = speed / ((ax * ax + ay * ay) as f64).sqrt() as f32;
        assert_eq!(n.ai[0], ax as f32 * norm, ":45561");
        // The air world's up-scan flips a negative aim once.
        assert_eq!(n.ai[1], (ay as f32 * norm).abs(), ":45562 + the up-scan flip");
        assert!(n.net_update, ":45564");
    }

    /// `NPC.cs:45533-45552` — the FAR rearm (>700, latch unset): the
    /// base speed Next(50,151), the direction-scaled Next(100,251),
    /// Next(-50,51), and the CONDITIONAL Next(100,251) Y-bias when the
    /// fly sits below player.Y - 100. Stream-clone replay pins order.
    #[test]
    fn w4_d30_s65_the_far_rearm_draws_the_y_bias_only_below_the_player() {
        let w = air();
        // The player 800 px right and 200 px ABOVE the fly: far, and
        // fly.y > player.y - 100 → the bias draw fires.
        let players = [cand(2400.0, 1300.0)];
        let mut n = fly(1600.0, 1500.0);
        n.local_ai[0] = 1.0;
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = rng.clone();
        let timer = mirror.next_range(90, 240);
        let speed = mirror.next_range(50, 151) as f32 * 0.01;
        let ax = n.facing * mirror.next_range(100, 251);
        let mut ay = mirror.next_range(-50, 51);
        ay -= mirror.next_range(100, 251); // the conditional draw
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, mirror, "the five draws, in C# order");
        assert_eq!(n.local_ai[0], timer as f32);
        assert_eq!(n.local_ai[3], 0.0, "the far branch never latches");
        let norm = speed / ((ax * ax + ay * ay) as f64).sqrt() as f32;
        assert_eq!(n.ai[0], ax as f32 * norm);
        assert_eq!(n.ai[1], (ay as f32 * norm).abs(), "the up-scan flip");

        // The player 200 px BELOW: fly.y (1500) <= player.y - 100
        // (1600) → NO bias draw; the stream is one draw shorter.
        let players2 = [cand(2400.0, 1700.0)];
        let mut n2 = fly(1600.0, 1500.0);
        n2.local_ai[0] = 1.0;
        let mut rng2 = UnifiedRandom::new(11);
        let mut mirror2 = rng2.clone();
        let _ = mirror2.next_range(90, 240);
        let speed2 = mirror2.next_range(50, 151) as f32 * 0.01;
        let ax2 = n2.facing * mirror2.next_range(100, 251);
        let ay2 = mirror2.next_range(-50, 51);
        ai_065_butterflies(
            BUTTERFLY, &mut n2, &w, &ctx(&players2, &[]), &mut rng2,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng2, mirror2, "no bias draw above the player");
        let norm2 = speed2 / ((ax2 * ax2 + ay2 * ay2) as f64).sqrt() as f32;
        assert_eq!(n2.ai[0], ax2 as f32 * norm2);
    }

    /// `NPC.cs:45568-45570` — the 1/60 blend toward the aim, and
    /// `:45648-45655` the facing writes (two separate ifs).
    #[test]
    fn w4_d30_s65_the_blend_is_one_sixtieth_and_the_facing_follows_vx() {
        let w = air();
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        n.ai[0] = 6.0;
        n.ai[1] = 0.0;
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(3);
        let untouched = rng.clone();
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, untouched, "a fully-latched idle tick draws nothing");
        assert_eq!(n.vx, (0.0 * 59.0 + 6.0) / 60.0, ":45569");
        assert_eq!(n.facing, 1, ":45652-45655");
        // vx == 0 keeps the old facing (neither if fires).
        let mut n2 = fly(1600.0, 1500.0);
        n2.ai[0] = 0.0;
        n2.ai[1] = 0.0;
        n2.facing = -1;
        ai_065_butterflies(
            BUTTERFLY, &mut n2, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(n2.facing, -1, "vx == 0 keeps the facing");
    }

    /// `NPC.cs:45571-45587` — the down-scan damp fires INSIDE the loop,
    /// once per blocking tile (three stacked solids → 0.9³), and the
    /// aim flips once per tile (three flips invert the aim — an odd
    /// count → -2.0). Liquid alone bounces too (`:45578`).
    #[test]
    fn w4_d30_s65_the_down_scan_damps_once_per_blocking_tile() {
        let mut w = air();
        // The fly centre at tile (100, 100); solids at rows 100..102.
        solid(&mut w, 100, 100);
        solid(&mut w, 100, 101);
        solid(&mut w, 100, 102);
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1600.0 - 5.0, 1600.0 - 5.0);
        n.ai[0] = 0.0;
        n.ai[1] = 2.0; // a positive aim
        n.vy = 1.0; // falling
        let mut rng = UnifiedRandom::new(3);
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        // The blend nudges vy toward 2 first: (1*59+2)/60.
        let blended = (1.0f32 * 59.0 + 2.0) / 60.0;
        assert_eq!(n.vy, blended * 0.9 * 0.9 * 0.9, "three in-loop damps");
        assert_eq!(n.ai[1], -2.0, "three flips invert the aim (odd count)");
    }

    /// `NPC.cs:45588-45609` — the up-scan: ANY solid in the 30-tile
    /// column suppresses the bounce; an empty column flips the aim
    /// once and damps once.
    #[test]
    fn w4_d30_s65_the_up_scan_bounces_only_over_an_empty_column() {
        let players = [cand(1620.0, 1500.0)];
        // Empty air: the bounce fires.
        let w = air();
        let mut n = fly(1595.0, 1595.0);
        n.ai[1] = -2.0;
        n.vy = -1.0;
        let mut rng = UnifiedRandom::new(3);
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        let blended = (-1.0f32 * 59.0 + -2.0) / 60.0;
        assert_eq!(n.vy, blended * 0.9, "the single up-scan damp");
        assert_eq!(n.ai[1], 2.0, "the aim flips positive");
        // A solid 20 tiles below: no bounce.
        let mut w2 = air();
        solid(&mut w2, 100, 120);
        let mut n2 = fly(1595.0, 1595.0);
        n2.ai[1] = -2.0;
        n2.vy = -1.0;
        ai_065_butterflies(
            BUTTERFLY, &mut n2, &w2, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(n2.vy, blended, "no damp over a solid column");
        assert_eq!(n2.ai[1], -2.0, "the aim keeps its sign");
    }

    /// `NPC.cs:45643-45647` — the collideX bounce: the aim turns away
    /// from the velocity's sign, the velocity kicks ×-0.2. `UpdateCollision`
    /// (`Collision_MoveWhileDry`, `NPC.cs:93880-93883`) latches collideX
    /// only after `Collision.TileCollision` clipped the X velocity, so the
    /// reachable AI-entry state is vx == 0.0 with collide_x == true (the
    /// blend at `:45569` then feeds num/60 into the kick).
    #[test]
    fn w4_d30_s65_the_collide_x_bounce_turns_the_aim_away() {
        let w = air();
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        n.ai[0] = 3.0;
        n.vx = 0.0; // post-TileCollision: the wall clipped the X velocity
        n.collide_x = true;
        let mut rng = UnifiedRandom::new(3);
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        // The blend runs first: (0*59+3)/60 = 0.05, then the ×-0.2 kick.
        let blended = (0.0f32 * 59.0 + 3.0) / 60.0;
        assert_eq!(n.vx, blended * -0.2, ":45646");
        assert_eq!(n.ai[0], -3.0, ":45645 — vx >= 0 → -|aim|");
        // vx = -0.01 < 0 → the facing if fires (:45648-45651).
        assert_eq!(n.facing, -1, ":45650");
    }

    /// `NPC.cs:45610-45642` — the threat flee: the 15-tick cooldown,
    /// the averaged DirectionFrom push ×2, the 16-speed cap.
    #[test]
    fn w4_d30_s65_the_threat_flee_pushes_away_and_caps_at_sixteen() {
        let w = air();
        let players = [cand(3000.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        n.local_ai[1] = 0.0; // the cooldown expired
        n.ai[0] = 0.0;
        n.ai[1] = 0.0;
        // One hostile 50 px to the LEFT — the push is to the RIGHT.
        let threat = Ai64NpcView {
            active: true,
            damage: 10,
            friendly: false,
            x: 1550.0,
            y: 1595.0,
            width: 20,
            height: 20,
        };
        let mut rng = UnifiedRandom::new(3);
        let untouched = rng.clone();
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[threat]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(rng, untouched, "the flee draws nothing");
        assert_eq!(n.local_ai[1], 15.0, ":45616 — the cooldown resets");
        assert!(n.vx > 0.0, "pushed away from the threat");
        // One threat: the unit DirectionFrom ×2 — speed exactly 2.
        let push_len = (n.vx * n.vx + n.vy * n.vy).sqrt();
        assert!((push_len - 2.0).abs() < 1e-4, "the unit push ×2, :45635");
        // A pre-existing 20-speed velocity caps to 16 along its own
        // direction (the push adds first, then the cap).
        let mut n2 = fly(1600.0, 1500.0);
        n2.local_ai[1] = 0.0;
        n2.vx = 20.0;
        n2.vy = 0.0;
        n2.ai[0] = 0.0;
        ai_065_butterflies(
            BUTTERFLY, &mut n2, &w, &ctx(&players, &[threat]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        let len = (n2.vx * n2.vx + n2.vy * n2.vy).sqrt();
        assert!((len - 16.0).abs() < 1e-4, "the 16-cap, :45637-45640");
    }

    /// `NPC.cs:45425-45448` + `:45475` — the 661 fade: a live player
    /// target outside the Hallow raises the ceiling to 60 and forces
    /// the rise; the despawn at ai2 >= 60 returns early; Opacity is
    /// the clamped reversed lerp; dontTakeDamage at ai2 >= num4/2.
    #[test]
    fn w4_d30_s65_the_empress_fade_rises_outside_the_hallow_and_despawns_at_sixty() {
        let w = air();
        let players = [cand(1620.0, 1500.0)]; // 25 px — inside 300
        let mut n = fly(1600.0, 1500.0);
        n.target = 0;
        n.ai[2] = 59.0;
        let mut c = ctx(&players, &[]);
        c.target_zone_hallow = false; // outside the Hallow → num4 = 60
        let mut rng = UnifiedRandom::new(3);
        let untouched = rng.clone();
        let fx = ai_065_butterflies(
            EMPRESS_BUTTERFLY, &mut n, &w, &c, &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert!(fx.despawn, ":45439-45447 — ai2 hits 60");
        assert_eq!(rng, untouched, "the despawn tick draws nothing further");
        assert!(fx.light.is_some(), "the head light ran before the return");
        // In the Hallow the ceiling stays 50 and a near target makes
        // the counter FALL; at ai2 = 25 the shield drops (25 >= 25).
        let mut n2 = fly(1600.0, 1500.0);
        n2.target = 0;
        n2.ai[2] = 26.0;
        let mut c2 = ctx(&players, &[]);
        c2.target_zone_hallow = true;
        let fx2 = ai_065_butterflies(
            EMPRESS_BUTTERFLY, &mut n2, &w, &c2, &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert!(!fx2.despawn);
        assert_eq!(n2.ai[2], 25.0, "the near-Hallow fall, :45438");
        assert!(n2.dont_take_damage, ":45475 — 25 >= 50/2");
        // Opacity at ai2 = 25, num4 = 50: GetLerpValue(60, 25, 25) = 1.
        assert_eq!(fx2.opacity, 1.0, ":45448 — the reversed lerp at the shield edge");
        // One more fall: ai2 = 24 → the shield drops.
        let fx3 = ai_065_butterflies(
            EMPRESS_BUTTERFLY, &mut n2, &w, &c2, &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        assert_eq!(n2.ai[2], 24.0);
        assert!(!n2.dont_take_damage, "24 < 25 — hittable again");
        // GetLerpValue(60, 25, 24) = 36/35 > 1 → clamped to 1.
        assert_eq!(fx3.opacity, 1.0, ":45448 — the clamped lerp");
    }

    /// `NPC.cs:45449-45474` — the 661 dust chain's RNG census: the
    /// Next(5) gate, the NewDust internals, the circular offset (angle
    /// then radial), the velocity NextFloat, the fadeIn NextFloat, and
    /// the CloneDust internals — mirrored on a twin pool + stream.
    #[test]
    fn w4_d30_s65_the_empress_dust_chain_matches_the_mirrored_stream() {
        let w = air();
        let players = [cand(1620.0, 1500.0)];
        let seed = seed_first_zero(5);
        let mut n = fly(1600.0, 1500.0);
        n.target = 0;
        n.ai[2] = 10.0; // fading, > 0
        let mut c = ctx(&players, &[]);
        c.target_zone_hallow = true; // the fall path keeps ai2 > 0
        let mut rng = UnifiedRandom::new(seed as i32);
        let mut pool = DustPool::new();
        let sc = spawn_ctx();
        ai_065_butterflies(EMPRESS_BUTTERFLY, &mut n, &w, &c, &mut rng, &mut pool, &sc);

        // The mirror: the same draws in the same order on a twin.
        let mut mrng = UnifiedRandom::new(seed as i32);
        let mut mpool = DustPool::new();
        assert_eq!(mrng.next_max(5), 0, "the gate");
        let opacity = get_lerp_value(60.0, 25.0, 9.0, true); // ai2 fell 10→9
        let num6 = 0.9 + (0.6 - 0.9) * opacity;
        let idx = mpool.new_dust(
            &mut mrng, &sc, &w, glam::Vec2::new(1600.0, 1500.0),
            10, 10, 267, 0.0, 0.0, 0, hsl_color_scaled(0.0, 0.5), 1.0,
        );
        {
            let d = mpool.slot_mut(idx);
            let (ox, oy) = next_vector2_circular(&mut mrng, 10.0, 10.0);
            d.position = glam::Vec2::new(1605.0 + ox, 1505.0 + oy);
            d.velocity *= mrng.next_float() * 0.8;
            d.no_gravity = true;
            d.fade_in = 0.6 + mrng.next_float() * 0.7 * num6;
            d.scale = 0.35;
        }
        if idx != DUST_SENTINEL {
            let cl = mpool.clone_dust(&mut mrng, &sc, &w, idx);
            let d = mpool.slot_mut(cl);
            d.scale /= 2.0;
            d.fade_in *= 0.85;
            d.color = Color::new(127, 127, 127, 127);
        }
        assert_eq!(rng, mrng, "the dust chain's draw order, pinned");
        // The spawned dust carries the post-writes.
        let d = pool.slot(idx);
        assert!(d.no_gravity, ":45462");
        assert_eq!(d.scale, 0.35, ":45464");
    }

    /// `NPC.cs:45662-45672` — the 653 tail: the netOffset round-trip,
    /// the constant ember light at the truncated centre tile, and the
    /// 1/60-gated type-6 dust (alpha 254, velocity zeroed) — the gate
    /// draw happens EVERY 653 tick, the dust internals only on 0.
    #[test]
    fn w4_d30_s65_the_hell_butterfly_tail_lights_and_gates_the_dust() {
        let w = air();
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        n.net_offset = glam::Vec2::new(3.0, -2.0);
        let mut rng = UnifiedRandom::new(3);
        let mut mirror = rng.clone();
        let gate = mirror.next_max(60);
        let mut pool = DustPool::new();
        let sc = spawn_ctx();
        let fx = ai_065_butterflies(
            HELL_BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng, &mut pool, &sc,
        );
        // The light reads the netOffset-SHIFTED centre (`:45664` before
        // `:45665`): cx = 1605+3 = 1608 → 100, cy = 1505-2 = 1503 → 93.
        assert_eq!(fx.light, Some((100, 93, [0.6, 0.3, 0.1])), ":45665");
        assert_eq!((n.x, n.y), (1600.0, 1500.0), "the netOffset round-trip, :45664/:45671");
        if gate == 0 {
            // The dust internals on the mirror (position carries the
            // offset at spawn time).
            let idx = pool.new_dust(
                &mut mirror, &sc, &w, glam::Vec2::new(1603.0, 1498.0),
                10, 10, 6, 0.0, 0.0, 254, Color::default(), 1.0,
            );
            pool.slot_mut(idx).velocity *= 0.0;
        }
        assert_eq!(rng, mirror, "the gate draw (+ internals on 0), in order");
    }

    /// `NPC.cs:45658-45661` — the 356 catchItem re-derive rides the
    /// `bug_net.rs::catch_item` seam: 1994 + ai[2] - 1.
    #[test]
    fn w4_d30_s65_the_butterfly_catch_item_rides_the_bug_net_seam() {
        assert_eq!(crate::bug_net::catch_item(356, 1.0), 1994);
        assert_eq!(crate::bug_net::catch_item(356, 6.0), 1999);
        assert_eq!(crate::bug_net::catch_item(356, 8.0), 2001);
        assert_eq!(crate::bug_net::catch_item(653, 0.0), 4845, "NPC.cs:17307");
        assert_eq!(crate::bug_net::catch_item(661, 0.0), 4961, "NPC.cs:17408");
    }

    /// Audit 3 c1121 — `Main.tileSolid[192]` (living-tree leaves) is true
    /// at runtime: `SmoothWorld` clears it (`WorldGen.cs:16708`) but the
    /// `Piles` pass restores it (`WorldGen.cs:19609`) and `Main.cs:10544`
    /// also sets it; the style-64 twin uses `TILE_SOLID` verbatim. The
    /// down-scan must treat a 192 tile as a blocking solid.
    #[test]
    fn audit3_c1121_living_tree_leaves_192_are_solid_at_runtime() {
        assert!(TILE_SOLID.has(192), "generated table bit 192");
        assert!(tile_solid_runtime(192), "192 is solid at runtime");
        // Tile 0 is Dirt (`tileSolid[0] = true`, `Main.cs` tile init) — the
        // plants row (3) is the non-solid control (`tileSolid[3] = false`).
        assert!(tile_solid_runtime(0), "tile 0 (dirt) is solid");
        assert!(!tile_solid_runtime(3), "tile 3 (plants) is not solid");
        let mut w = air();
        solid(&mut w, 100, 100);
        w.tile_mut(100, 100).unwrap().kind = 192;
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1595.0, 1595.0);
        n.ai[0] = 0.0;
        n.ai[1] = 2.0; // a positive aim
        n.vy = 1.0; // falling
        let mut rng = UnifiedRandom::new(3);
        ai_065_butterflies(
            BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
            &mut DustPool::new(), &spawn_ctx(),
        );
        let blended = (1.0f32 * 59.0 + 2.0) / 60.0;
        assert_eq!(n.vy, blended * 0.9, "the 192 tile damps the fall (:45583)");
        assert_eq!(n.ai[1], -2.0, "the 192 tile flips the aim (:45580)");
    }

    /// The RNG-free idle: a fully-latched butterfly with live timers,
    /// no threats and no collideX draws NOTHING (the 356/444 path).
    #[test]
    fn w4_d30_s65_the_latched_idle_tick_draws_no_rng() {
        let w = air();
        let players = [cand(1620.0, 1500.0)];
        let mut n = fly(1600.0, 1500.0);
        let mut rng = UnifiedRandom::new(99);
        let untouched = rng.clone();
        for _ in 0..5 {
            ai_065_butterflies(
                GOLD_BUTTERFLY, &mut n, &w, &ctx(&players, &[]), &mut rng,
                &mut DustPool::new(), &spawn_ctx(),
            );
        }
        assert_eq!(rng, untouched, "five idle ticks, zero draws");
    }

    /// Audit 4 c11225 — production-path witness: the `Npc::ai_065_butterfly`
    /// adapter drains the module's `Ai65Effects::light` onto
    /// `Npc::wants_ai_light` (`NPC.cs:45665` AddLight), which the sim feeds
    /// into `EntityLights` at the slot turn. A live HellButterfly 653 at
    /// (1600,1500) centres at (1605,1505) → tile (100, 94).
    #[test]
    fn c11225_hell_butterfly_queues_its_ember_light_on_the_production_adapter() {
        let w = air();
        let mut player = crate::player::Player::spawn(&w);
        let mut n = Npc::new(NpcKind::HellButterfly, 1600.0, 1500.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(3);
        n.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        let light = n
            .wants_ai_light
            .iter()
            .copied()
            .find(|l| l.2 == [0.6, 0.3, 0.1])
            .expect("653 queues its ember light on wants_ai_light");
        assert_eq!(light, (100, 94, [0.6, 0.3, 0.1]), "NPC.cs:45665");
    }
}
