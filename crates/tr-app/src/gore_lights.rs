//! The world-gore `Lighting.AddLight` source (`Gore.cs:1128-1155`, S1-E-5).
//!
//! `Gore.Update`'s tail emits one light per active slot whose `light > 0`:
//! the per-channel amount is `light * scale` with the type-16/17 tweaks, and
//! the anchor is the gore's centre tile — the loaded sheet's
//! `Width() * scale / 2` (the whole packed sheet, not the framed cell) or
//! the `32f * scale / 2` fallback. `Main.UpdateWorld_Gores`
//! (`Main.cs:18251-18273`) walks slots `0..600`, so the same walk order is
//! kept here.
//!
//! J8-5: the spawn-side `Gore.light` field was already written by `NewGore`
//! (types 16/17 set it to 1) but nothing consumed it. The feed is pure over
//! the pool — no RNG parameter exists, so it cannot disturb the gore stream —
//! and lands in the shared [`EntityLights`] pair, one frame late like every
//! other family (the engine reads `previous`, `LightingEngine.cs:211-238`).
//!
//! PP6: the C# `Gore.Update` emits the light on the slot's fade-kill tick
//! too (`alpha >= 255` flips `active` *before* the light block, with no
//! return — `Gore.cs:1128-1131`, block `:1132-1155`). This post-pass feed
//! replays that single final frame: a slot that is now inactive but still
//! carries the fade-tail `alpha >= 255` gets its light once, then the feed
//! zeroes its `light` so the dead slot is not re-emitted on later frames
//! (and `NewGore` resets `light` when the slot is reused). No type sets a
//! non-zero `light` other than 16/17. a18-gl1-2: that consumption still runs
//! in this draw-pass feed, so the render pass mutates pool state; moving it
//! into the sim tick (`tr-core/src/gore.rs` at the fade flip, with
//! `app/frame/draw.rs` switching to a read-only feed) is a cross-file edit.
//!
//! `Gore.Update`'s `IsDrip` arm (`Gore.cs:931-1013`) feeds here too: type 716
//! (water/lava/honey drip) and type 1383 (shimmer drip) each emit a per-frame
//! frame-ladder light although their `light` stays 0 (the C# emits it before
//! `position += velocity` at `:1126`, so the anchor is the tick's PRE-move
//! position, `Gore.emit_position`, a18-gl1-8).
//! The 716 base colour is the constant `1 / 0.5 / 0.1` (`Gore.cs:941-943`); the
//! 1383 base is `LiquidRenderer.GetShimmerBaseColor` (`LiquidRenderer.cs:804-808`),
//! whose wave samples `Main.timeForVisualEffects` (`LiquidRenderer.cs:762-765`).
//! Both halves are live: the call site passes that clock as
//! `time_for_visuals` (`app/frame/draw.rs`, the tile-scanner / liquid form).
//!
//! Pause gate: every gore light funnels through
//! `Lighting.AddLight(int, int, float, float, float)` (`Lighting.cs:161-167`),
//! which drops it while `Main.gamePaused` (`Main.netMode != 2` is always true
//! for the client). The feed reads the pool's mirrored `game_paused` and
//! returns early.

use crate::entity_lights::EntityLights;
use tr_core::gore::{GorePool, GORE_SLOTS};
use tr_core::TILE_PX;

/// `Gore.Update`'s light tail, one `AddLight` per glowing slot
/// (`Gore.cs:1132-1155`), including the fade-kill tick, plus the SpecialAI-7
/// lightning-bunny sparks (`Gore.cs:244-262`) and the `IsDrip` 716/1383 arm
/// (`Gore.cs:931-1013`). The `&mut` lets the fade-tail emission consume the
/// dead slot's `light` (the one-shot, PP6). No light is emitted while the game
/// is paused (`Lighting.cs:161-167`).
pub(crate) fn feed_gore_lights(
    pool: &mut GorePool,
    lights: &mut EntityLights,
    // `Main.timeForVisualEffects` — the shimmer drip's wave clock
    // (`LiquidRenderer.GetShimmerBaseColor`, `LiquidRenderer.cs:762-765`).
    // The caller passes the same `(anim_time * 60) % 216000` form the tile
    // scanner and the liquid pass use (`app/frame/draw.rs:1106`).
    // c5550: the C# `Main.timeForVisualEffects` is a `double` (`Main.cs:1280`)
    // and `GetShimmerWave` divides it in double; keep the f64 tick count (the
    // `shimmer_base_color` helper takes `impl Into<f64>` for this reason).
    time_for_visuals: f64,
) {
    // `Lighting.AddLight(int, int, float, float, float)` (`Lighting.cs:161-167`)
    // drops every source while `Main.gamePaused`; the port mirrors the C#
    // static onto the pool (`tr-core/src/gore.rs:448-451`).
    if pool.game_paused {
        return;
    }
    for i in 0..GORE_SLOTS {
        let gore = *pool.slot(i);
        // `Gore.UpdateLightningBunnySparks` (`Gore.cs:244-262`) returns before
        // the tail light block, so its slots are handled here instead: the
        // amount is the alpha ramp `(255 - alpha) / 255 * scale` and the
        // anchor is `position + Width/2, Height/2` (the FRAMED cell, scaled -
        // unlike the tail's whole-sheet `Width()`).
        if gore.active
            && gore.updated
            && tr_core::gore_id::special_ai_checked(gore.gore_type) == 7
        {
            let num = (255.0 - gore.alpha as f32) / 255.0 * gore.scale;
            // `Gore.cs:257-261`: the C# adds the light at `position` BEFORE
            // the `position += velocity` at `:261`. `emit_position` is that
            // tick's pre-move position, captured in the sim
            // (`tr-core/src/gore.rs::update_slot`, a18-gl1-8) — exact at any
            // number of fixed steps per drawn frame.
            let anchor = gore.emit_position;
            let x = ((anchor.x + gore.width() / 2.0) / TILE_PX) as i32;
            let y = ((anchor.y + gore.height() / 2.0) / TILE_PX) as i32;
            lights.add(x, y, [num * 0.4, num, num]);
            continue;
        }
        // `Gore.cs:931-1013` — the `IsDrip` arm. Type 716 (water/lava/honey
        // drip) and type 1383 (shimmer drip) each emit a per-frame light from
        // the frame ladder although their `light` stays 0. The C# adds it
        // before `position += velocity` at `:1126`, so the anchor is the
        // tick's pre-move `position` (`emit_position`, captured in the sim —
        // a18-gl1-8; the old `position - velocity` was off by the tick's own
        // velocity writes, e.g. the fall frames' `velocity.y += 0.175`).
        // c5553/c5554: `Gore.cs:931-1013` runs after the drip animation set
        // `active = false` on its death tick (`:405`/`:468`/`:531`, no
        // return), so the light is keyed on the sim's per-tick snapshot
        // `drip_light_row` (written in `update_slot` after the animation and
        // BEFORE the collision pass can bump `frame` to 10), not on the
        // post-tick `active` nor the post-collision `frame.current_row`.
        if tr_core::gore_id::is_drip(gore.gore_type as usize) {
            // Only 716/1383 ever get a snapshot (`update_slot`).
            if let Some(row) = gore.drip_light_row {
                // `Gore.cs:939-953`: the base colour — 716 is the constant
                // `1 / 0.5 / 0.1` with `num33 = 0.6`; 1383 is
                // `LiquidRenderer.GetShimmerBaseColor(tile)` (`:948-952`)
                // with `num33 = 0.7`. The shimmer sample is the gore's own
                // tile (`position.ToTileCoordinates()`, the PRE-move anchor).
                let anchor = gore.emit_position;
                let (base_rgb, base_num33) = if gore.gore_type == 716 {
                    ([1.0f32, 0.5, 0.1], 0.6f32)
                } else {
                    // `Gore.cs:948`: `position.ToTileCoordinates()` =
                    // `(int)position.X >> 4, (int)position.Y >> 4`
                    // (`Utils.cs:1891-1894`) — the arithmetic shift, NOT a
                    // truncating divide: x in (-16, 0) lands on tile -1.
                    let tx = (anchor.x as i32) >> 4;
                    let ty = (anchor.y as i32) >> 4;
                    (
                        tr_core::tile_light::shimmer_base_color(tx, ty, time_for_visuals),
                        0.7f32,
                    )
                };
                // `Gore.cs:955-1009`: the ladder on `frame` (the C# `frame`
                // field; the pool's `SpriteFrame.current_row` — the same
                // mapping the 716 arm has always used). frame >= 15 reads 0.
                let ladder: f32 = match row {
                    0 => 0.1,
                    1 => 0.2,
                    2 => 0.3,
                    3 => 0.4,
                    4 => 0.5,
                    5 => 0.4,
                    6 => 0.2,
                    7..=9 => 0.5,
                    10 => 0.5,
                    11 => 0.4,
                    12 => 0.3,
                    13 => 0.2,
                    14 => 0.1,
                    _ => 0.0,
                };
                let num33 = base_num33 * ladder;
                // `:1010-1013` — `AddLight(position + (8,8), ...)` (the int
                // overload divides by 16 and truncates).
                let x = ((anchor.x + 8.0) / TILE_PX) as i32;
                let y = ((anchor.y + 8.0) / TILE_PX) as i32;
                lights.add(
                    x,
                    y,
                    [
                        base_rgb[0] * num33,
                        base_rgb[1] * num33,
                        base_rgb[2] * num33,
                    ],
                );
                if !gore.active {
                    // One-shot: the slot died this tick, the C# never runs
                    // its `Update` light block again.
                    pool.slot_mut(i).drip_light_row = None;
                }
            }
            continue;
        }
        if gore.light <= 0.0 {
            continue;
        }
        // c5551: `Gore.cs:1059-1082` runs inside `Gore.Update` only — a gore
        // spawned after `UpdateWorld_Gores` (16/17 from the item phase, 1225
        // from the projectile phase) has not been updated and emits nothing
        // on its spawn tick.
        if !gore.updated {
            continue;
        }
        // `Gore.cs:1128-1131` deactivates BEFORE the light block; a slot
        // that left through the alpha-255 fade still emits this one frame.
        let fade_tick = !gore.active && gore.alpha >= 255;
        if !gore.active && !fade_tick {
            continue;
        }
        // `Gore.cs:1134-1136`.
        let mut num38 = gore.light * gore.scale;
        let mut num39 = gore.light * gore.scale;
        let mut num40 = gore.light * gore.scale;
        // `Gore.cs:1137-1146` — the type-16/17 channel tweaks.
        if gore.gore_type == 16 {
            num40 *= 0.3;
            num39 *= 0.8;
        } else if gore.gore_type == 17 {
            num39 *= 0.6;
            num38 *= 0.3;
        }
        // `Gore.cs:1147-1154`: the loaded sheet's whole `Width`/`Height`
        // (`* scale`), else the `32f` fallback — both `/ 2` then `/ 16`,
        // truncating the quotient (`(int)`).
        let (w, h) = match gore.texture_size {
            Some((w, h)) => (w as f32 * gore.scale, h as f32 * gore.scale),
            None => (32.0 * gore.scale, 32.0 * gore.scale),
        };
        let x = ((gore.position.x + w / 2.0) / TILE_PX) as i32;
        let y = ((gore.position.y + h / 2.0) / TILE_PX) as i32;
        lights.add(x, y, [num38, num39, num40]);
        if fade_tick {
            // One-shot: the C# only visits an active slot in UpdateWorld_Gores.
            pool.slot_mut(i).light = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use tr_core::gore::GorePool;

    fn slot(pool: &mut GorePool, i: usize) -> &mut tr_core::gore::Gore {
        pool.slot_mut(i)
    }

    /// Type 16 (`Gore.cs:1137-1141`): B `* 0.3`, G `* 0.8`, R untouched.
    #[test]
    fn type_16_scales_the_blue_and_green_channels() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.updated = true;
            g.gore_type = 16;
            g.light = 1.0;
            g.scale = 1.0;
            g.position = Vec2::new(0.0, 0.0);
            g.texture_size = Some((20, 20));
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].x, 0, "((0 + 20 * 1 / 2) / 16) truncates to 0");
        assert_eq!(got[0].y, 0);
        assert!((got[0].rgb[0] - 1.0).abs() < 1e-6, "R stays light*scale");
        assert!((got[0].rgb[1] - 0.8).abs() < 1e-6, "G *= 0.8");
        assert!((got[0].rgb[2] - 0.3).abs() < 1e-6, "B *= 0.3");
    }

    /// Type 17 (`Gore.cs:1142-1146`): G `* 0.6`, R `* 0.3`, B untouched.
    #[test]
    fn type_17_scales_the_red_and_green_channels() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.updated = true;
            g.gore_type = 17;
            g.light = 1.0;
            g.scale = 1.0;
            g.texture_size = Some((16, 16));
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1);
        assert!((got[0].rgb[0] - 0.3).abs() < 1e-6, "R *= 0.3");
        assert!((got[0].rgb[1] - 0.6).abs() < 1e-6, "G *= 0.6");
        assert!((got[0].rgb[2] - 1.0).abs() < 1e-6, "B stays light*scale");
    }

    /// The unloaded fallback anchors on `32f * scale / 2` (`Gore.cs:1153`),
    /// and the light amount also scales (`:1134-1136`).
    #[test]
    fn unloaded_sheet_uses_the_32px_fallback_and_scale() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.updated = true;
            g.gore_type = 16;
            g.light = 0.5;
            g.scale = 2.0;
            g.position = Vec2::new(48.0, 48.0);
            g.texture_size = None;
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1);
        // (48 + 32*2/2) / 16 = 80 / 16 = 5.
        assert_eq!(got[0].x, 5);
        assert_eq!(got[0].y, 5);
        assert!((got[0].rgb[0] - 1.0).abs() < 1e-6, "0.5 * 2");
        assert!((got[0].rgb[1] - 0.8).abs() < 1e-6, "0.5 * 2 * 0.8");
        assert!((got[0].rgb[2] - 0.3).abs() < 1e-6, "0.5 * 2 * 0.3");
    }

    /// PP6 — the fade-kill tick emits once (`Gore.cs:1128-1155`: `active`
    /// flips false, then the light block runs). The feed consumes the dead
    /// slot's `light`, so the next frame emits nothing.
    #[test]
    fn pp6_the_fade_kill_tick_emits_the_light_once() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = false;
            g.updated = true;
            g.alpha = 255;
            g.gore_type = 16;
            g.light = 1.0;
            g.scale = 1.0;
            g.texture_size = Some((16, 16));
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1, "the fade tick's final glow");
        assert_eq!(pool.slot(0).light, 0.0, "consumed: one-shot");
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert!(lights.visible().is_empty(), "no repeat on later frames");
    }

    /// Inactive slots and slots with no light emit nothing (`Gore.cs:315`,
    /// `:1132`), and the sentinel (600) is outside the C# walk.
    #[test]
    fn inactive_dark_slots_and_the_sentinel_are_skipped() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.gore_type = 16;
            g.light = 1.0;
            g.active = false;
        }
        {
            let g = slot(&mut pool, 1);
            g.gore_type = 16;
            g.light = 0.0;
            g.active = true;
        }
        {
            let g = slot(&mut pool, 600);
            g.gore_type = 16;
            g.light = 1.0;
            g.active = true;
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert!(lights.visible().is_empty());
    }

    /// The SpecialAI-7 lightning-bunny sparks (`Gore.cs:244-262`) emit their
    /// own light from the alpha ramp, not the `light` field: the amount is
    /// `(255 - alpha)/255 * scale` with `num*0.4` on red, and the anchor is
    /// the framed cell centre (`Gore.Width`/`Height`, `:44-66`).
    #[test]
    fn lightning_bunny_sparks_emit_the_alpha_ramp_light() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.updated = true;
            g.gore_type = 1225; // SpecialAI 7 (`GoreID.cs:20`)
            g.light = 0.0;
            g.scale = 1.0;
            g.alpha = 0;
            g.position = Vec2::new(32.0, 32.0);
            g.emit_position = Vec2::new(32.0, 32.0);
            g.texture_size = None; // unloaded: Width = Height = 1f
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1);
        // (32 + 1/2) / 16 = 2.031 -> 2.
        assert_eq!(got[0].x, 2);
        assert_eq!(got[0].y, 2);
        assert!((got[0].rgb[0] - 0.4).abs() < 1e-6, "num * 0.4");
        assert!((got[0].rgb[1] - 1.0).abs() < 1e-6, "num");
        assert!((got[0].rgb[2] - 1.0).abs() < 1e-6, "num");
    }

    /// Every gore `AddLight` funnels through the pause gate
    /// (`Lighting.cs:161-167`): the mirrored `game_paused` (`gore.rs:448-451`)
    /// suppresses the whole family, and the slot keeps its `light` for the
    /// unpause (the C# never zeroes it either).
    #[test]
    fn the_feed_emits_nothing_while_the_game_is_paused() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 16;
            g.light = 1.0;
            g.scale = 1.0;
            g.texture_size = Some((16, 16));
        }
        pool.game_paused = true;
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert!(lights.visible().is_empty(), "Lighting.cs:163 `!Main.gamePaused`");
        assert_eq!(pool.slot(0).light, 1.0, "the slot is untouched");
    }

    /// The `IsDrip` type 716 (`Gore.cs:931-1013`): a frame-ladder light from
    /// `(position + 8, 8)`, emitted although `light` is 0, anchored at the
    /// sim-captured pre-move `emit_position` (the C#'s `AddLight` runs before
    /// `position += velocity` at `:1126`; earlier described wrongly as
    /// `position - velocity`).
    #[test]
    fn drip_716_emits_the_frame_ladder_light() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 716;
            g.light = 0.0;
            g.scale = 1.0;
            g.position = Vec2::new(40.0, 40.0);
            g.emit_position = Vec2::new(40.0, 40.0);
            // The sim's per-tick snapshot (`update_slot`), frame 0.
            g.drip_light_row = Some(0);
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1, "the drip's own light, not the zero-light tail");
        // (40 + 8) / 16 = 3.
        assert_eq!(got[0].x, 3);
        assert_eq!(got[0].y, 3);
        // frame 0 -> num33 = 0.6 * 0.1 = 0.06, base 1 / 0.5 / 0.1.
        assert!((got[0].rgb[0] - 0.06).abs() < 1e-6);
        assert!((got[0].rgb[1] - 0.03).abs() < 1e-6);
        assert!((got[0].rgb[2] - 0.006).abs() < 1e-6);

        // frame 4 -> 0.5 (`Gore.cs:969-972`).
        pool.slot_mut(0).drip_light_row = Some(4);
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert!((lights.visible()[0].rgb[0] - 0.3).abs() < 1e-6, "0.6 * 0.5");

        // frame 15+ -> 0 (`Gore.cs:1001-1004`); the C# still calls AddLight.
        pool.slot_mut(0).drip_light_row = Some(15);
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1);
        assert!(lights.visible()[0].rgb.iter().all(|c| c.abs() < 1e-6));
    }

    /// The `IsDrip` type 1383 (`Gore.cs:946-953`): the same ladder on the
    /// shimmer base colour, `num33 = 0.7`, sampled at the gore's own tile on
    /// `Main.timeForVisualEffects`. Frame 0 halves to `0.07`; frame 15 reads 0.
    #[test]
    fn drip_1383_emits_the_shimmer_base_light() {
        let mut pool = GorePool::new();
        let (tx, ty) = (2i32, 2i32);
        let clock = 1234.0f64;
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 1383;
            g.light = 0.0;
            g.scale = 1.0;
            // `(2*16, 2*16)` puts the anchor tile at (2, 2).
            g.position = Vec2::new(32.0, 32.0);
            g.emit_position = Vec2::new(32.0, 32.0);
            g.drip_light_row = Some(0);
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, clock);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1, "the shimmer drip's own light");
        assert_eq!((got[0].x, got[0].y), (tx, ty), "anchored at position + (8,8) / 16");
        let base = tr_core::tile_light::shimmer_base_color(tx, ty, clock);
        let num33 = 0.7 * 0.1;
        for c in 0..3 {
            assert!(
                (got[0].rgb[c] - base[c] * num33).abs() < 1e-6,
                "channel {c}: base * 0.7 * ladder(0)"
            );
        }
        // frame 15+ -> 0 (`Gore.cs:1001-1004`).
        pool.slot_mut(0).drip_light_row = Some(15);
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, clock);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1);
        assert!(lights.visible()[0].rgb.iter().all(|c| c.abs() < 1e-6));
    }

    /// c0635 — `Gore.cs:948`: the shimmer sample is
    /// `position.ToTileCoordinates()` = `(int)X >> 4, (int)Y >> 4`
    /// (`Utils.cs:1891-1894`). An anchor in (-16, 0) lands on tile -1, not 0
    /// (the old `/ 16` truncating divide sampled tile 0).
    #[test]
    fn c0635_drip_1383_samples_the_arithmetic_shift_tile() {
        let mut pool = GorePool::new();
        let clock = 1234.0f64;
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 1383;
            g.light = 0.0;
            g.scale = 1.0;
            g.position = Vec2::new(-8.0, -8.0);
            g.emit_position = Vec2::new(-8.0, -8.0);
            g.drip_light_row = Some(0);
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, clock);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1, "the shimmer drip's own light");
        let base = tr_core::tile_light::shimmer_base_color(-1, -1, clock);
        let wrong = tr_core::tile_light::shimmer_base_color(0, 0, clock);
        assert!(
            (base[0] - wrong[0]).abs() > 1e-4,
            "fixture: tile (-1,-1) and (0,0) sample different colours"
        );
        let num33 = 0.7 * 0.1;
        for c in 0..3 {
            assert!(
                (got[0].rgb[c] - base[c] * num33).abs() < 1e-6,
                "channel {c}: base sampled at the arithmetic-shift tile (-1, -1)"
            );
        }
        // `Gore.cs:1013` `AddLight(position + (8,8))` -> (0,0) / 16 = 0.
        assert_eq!((got[0].x, got[0].y), (0, 0));
    }

    /// c5551 — a gore spawned after `UpdateWorld_Gores` (1225 from the
    /// projectile phase, 16/17 from the item phase) has not run `Gore.Update`
    /// yet and emits nothing on its spawn tick; its first Update tick emits.
    #[test]
    fn c5551_unupdated_spawn_emits_nothing_until_its_first_update() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.updated = false;
            g.gore_type = 1225; // SpecialAI 7
            g.light = 0.0;
            g.scale = 1.0;
            g.alpha = 0;
            g.position = Vec2::new(32.0, 32.0);
            g.emit_position = Vec2::new(32.0, 32.0);
            g.texture_size = None;
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert!(
            lights.visible().is_empty(),
            "spawn tick: no Gore.Update ran, so no AddLight"
        );
        // The first Update tick (`update_slot` sets `updated = true`).
        pool.slot_mut(0).updated = true;
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1);
    }

    /// c5553/c5554 — the drip 716 death tick: the animation flips
    /// `active = false` at frame 7 without returning (`Gore.cs:466-469`), so
    /// the same Update still reaches the IsDrip light arm (`:931-1013`) and
    /// emits the frame-7 ladder (`* 0.5`). The feed replays the sim snapshot
    /// once even though `active` is now false.
    #[test]
    fn c5553_drip_716_death_tick_emits_once() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = false;
            g.updated = true;
            g.gore_type = 716;
            g.light = 0.0;
            g.scale = 1.0;
            g.position = Vec2::new(40.0, 40.0);
            g.emit_position = Vec2::new(40.0, 40.0);
            g.frame.current_row = 7;
            g.drip_light_row = Some(7);
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1, "the death tick's IsDrip light");
        assert_eq!((got[0].x, got[0].y), (3, 3));
        // 716 base 1 / 0.5 / 0.1, num33 = 0.6 * 0.5 (frame <= 9).
        assert!((got[0].rgb[0] - 0.3).abs() < 1e-6);
        assert!((got[0].rgb[1] - 0.15).abs() < 1e-6);
        assert!((got[0].rgb[2] - 0.03).abs() < 1e-6);
        assert_eq!(pool.slot(0).drip_light_row, None, "consumed: one-shot");
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights, 0.0);
        lights.end_frame();
        assert!(lights.visible().is_empty(), "no repeat on later frames");
    }
}
