//! The world-gore `Lighting.AddLight` source (`Gore.cs:1059-1082`, S1-E-5).
//!
//! `Gore.Update`'s tail emits one light per active slot whose `light > 0`:
//! the per-channel amount is `light * scale` with the type-16/17 tweaks, and
//! the anchor is the gore's centre tile — the loaded sheet's
//! `Width() * scale / 2` (the whole packed sheet, not the framed cell) or
//! the `32f * scale / 2` fallback. `Main.UpdateWorld_Gores`
//! (`Main.cs:17971-17994`) walks slots `0..600`, so the same walk order is
//! kept here.
//!
//! J8-5: the spawn-side `Gore.light` field was already written by `NewGore`
//! (types 16/17 set it to 1) but nothing consumed it. The feed is pure over
//! the pool — no RNG parameter exists, so it cannot disturb the gore stream —
//! and lands in the shared [`EntityLights`] pair, one frame late like every
//! other family (the engine reads `previous`, `LightingEngine.cs:208-235`).
//!
//! PP6: the C# `Gore.Update` emits the light on the slot's fade-kill tick
//! too (`alpha >= 255` flips `active` *before* the light block, with no
//! return — `Gore.cs:1055-1082`). This post-pass feed replays that single
//! final frame: a slot that is now inactive but still carries the fade-tail
//! `alpha >= 255` gets its light once, then the feed zeroes its `light` so
//! the dead slot is not re-emitted on later frames (and `NewGore` resets
//! `light` when the slot is reused). No type sets a non-zero `light` other
//! than 16/17.

use crate::entity_lights::EntityLights;
use tr_core::gore::GorePool;

/// The C# tile constant used by the `AddLight` anchor division
/// (`Gore.cs:1076`/`:1080`).
const TILE_PX: f32 = 16.0;

/// `Gore.Update`'s light tail, one `AddLight` per glowing slot
/// (`Gore.cs:1059-1082`), including the fade-kill tick, plus the SpecialAI-7
/// lightning-bunny sparks (`Gore.cs:256-258`). The `&mut` lets the fade-tail
/// emission consume the dead slot's `light` (the one-shot, PP6).
pub(crate) fn feed_gore_lights(pool: &mut GorePool, lights: &mut EntityLights) {
    for i in 0..600 {
        let gore = *pool.slot(i);
        // `Gore.UpdateLightningBunnySparks` (`Gore.cs:243-260`) returns before
        // the tail light block, so its slots are handled here instead: the
        // amount is the alpha ramp `(255 - alpha) / 255 * scale` and the
        // anchor is `position + Width/2, Height/2` (the FRAMED cell, scaled -
        // unlike the tail's whole-sheet `Width()`).
        if gore.active && tr_core::gore_id::special_ai_checked(gore.gore_type) == 7 {
            let num = (255.0 - gore.alpha as f32) / 255.0 * gore.scale;
            // `Gore.cs:257-259`: the C# adds the light at `position` BEFORE
            // the `position += velocity` at `:259`. The pool has already
            // moved this tick, so step back once for the anchor.
            let anchor = gore.position - gore.velocity;
            let x = ((anchor.x + gore.width() / 2.0) / TILE_PX) as i32;
            let y = ((anchor.y + gore.height() / 2.0) / TILE_PX) as i32;
            lights.add(x, y, [num * 0.4, num, num]);
            continue;
        }
        if gore.light <= 0.0 {
            continue;
        }
        // `Gore.cs:1055-1058` deactivates BEFORE the light block; a slot
        // that left through the alpha-255 fade still emits this one frame.
        let fade_tick = !gore.active && gore.alpha >= 255;
        if !gore.active && !fade_tick {
            continue;
        }
        // `Gore.cs:1061-1063`.
        let mut num38 = gore.light * gore.scale;
        let mut num39 = gore.light * gore.scale;
        let mut num40 = gore.light * gore.scale;
        // `Gore.cs:1064-1073` — the type-16/17 channel tweaks.
        if gore.gore_type == 16 {
            num40 *= 0.3;
            num39 *= 0.8;
        } else if gore.gore_type == 17 {
            num39 *= 0.6;
            num38 *= 0.3;
        }
        // `Gore.cs:1074-1081`: the loaded sheet's whole `Width`/`Height`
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

    /// Type 16 (`Gore.cs:1064-1068`): B `* 0.3`, G `* 0.8`, R untouched.
    #[test]
    fn type_16_scales_the_blue_and_green_channels() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 16;
            g.light = 1.0;
            g.scale = 1.0;
            g.position = Vec2::new(0.0, 0.0);
            g.texture_size = Some((20, 20));
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].x, 0, "((0 + 20 * 1 / 2) / 16) truncates to 0");
        assert_eq!(got[0].y, 0);
        assert!((got[0].rgb[0] - 1.0).abs() < 1e-6, "R stays light*scale");
        assert!((got[0].rgb[1] - 0.8).abs() < 1e-6, "G *= 0.8");
        assert!((got[0].rgb[2] - 0.3).abs() < 1e-6, "B *= 0.3");
    }

    /// Type 17 (`Gore.cs:1069-1073`): G `* 0.6`, R `* 0.3`, B untouched.
    #[test]
    fn type_17_scales_the_red_and_green_channels() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 17;
            g.light = 1.0;
            g.scale = 1.0;
            g.texture_size = Some((16, 16));
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights);
        lights.end_frame();
        let got = lights.visible();
        assert_eq!(got.len(), 1);
        assert!((got[0].rgb[0] - 0.3).abs() < 1e-6, "R *= 0.3");
        assert!((got[0].rgb[1] - 0.6).abs() < 1e-6, "G *= 0.6");
        assert!((got[0].rgb[2] - 1.0).abs() < 1e-6, "B stays light*scale");
    }

    /// The unloaded fallback anchors on `32f * scale / 2` (`Gore.cs:1080`),
    /// and the light amount also scales (`:1061-1063`).
    #[test]
    fn unloaded_sheet_uses_the_32px_fallback_and_scale() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 16;
            g.light = 0.5;
            g.scale = 2.0;
            g.position = Vec2::new(48.0, 48.0);
            g.texture_size = None;
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights);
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

    /// PP6 — the fade-kill tick emits once (`Gore.cs:1055-1082`: `active`
    /// flips false, then the light block runs). The feed consumes the dead
    /// slot's `light`, so the next frame emits nothing.
    #[test]
    fn pp6_the_fade_kill_tick_emits_the_light_once() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = false;
            g.alpha = 255;
            g.gore_type = 16;
            g.light = 1.0;
            g.scale = 1.0;
            g.texture_size = Some((16, 16));
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1, "the fade tick's final glow");
        assert_eq!(pool.slot(0).light, 0.0, "consumed: one-shot");
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights);
        lights.end_frame();
        assert!(lights.visible().is_empty(), "no repeat on later frames");
    }

    /// Inactive slots and slots with no light emit nothing (`Gore.cs:310`,
    /// `:1059`), and the sentinel (600) is outside the C# walk.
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
        feed_gore_lights(&mut pool, &mut lights);
        lights.end_frame();
        assert!(lights.visible().is_empty());
    }

    /// The SpecialAI-7 lightning-bunny sparks (`Gore.cs:243-260`) emit their
    /// own light from the alpha ramp, not the `light` field: the amount is
    /// `(255 - alpha)/255 * scale` with `num*0.4` on red, and the anchor is
    /// the framed cell centre (`Gore.Width`/`Height`, `:44-66`).
    #[test]
    fn lightning_bunny_sparks_emit_the_alpha_ramp_light() {
        let mut pool = GorePool::new();
        {
            let g = slot(&mut pool, 0);
            g.active = true;
            g.gore_type = 1225; // SpecialAI 7 (`GoreID.cs:20`)
            g.light = 0.0;
            g.scale = 1.0;
            g.alpha = 0;
            g.position = Vec2::new(32.0, 32.0);
            g.texture_size = None; // unloaded: Width = Height = 1f
        }
        let mut lights = EntityLights::default();
        feed_gore_lights(&mut pool, &mut lights);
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
}
