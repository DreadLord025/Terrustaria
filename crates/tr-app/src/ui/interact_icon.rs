//! `Main.DrawInterface_40_InteractItemIcon` (`Main.cs:45038-45115`), the
//! cursor item-icon pass (W4-g79 phase 5): the held tool's icon beside the
//! pointer while a tile-interaction gate arms `Player.cursorItemIconEnabled`
//! (the paint-tool gates, `world_sim/editing/paint.rs`), plus the paint
//! preview riding it — `Main.TryGetAmmo`'s brush/roller arm
//! (`Main.cs:45117-45136`) through `item::paint_tool_preview` (the
//! `FindPaintOrCoating` pick at the (22,22)/(28,28) offsets, ×0.8 scale).
//!
//! Recorded deviations (ANALYSIS "Tile paint use paths (W4-g79)"):
//! * `Main.HoveringOverAnNPC` / `Player.mouseInterface` (`:45039`) have no
//!   ported fields — the suppression is applied by the caller (`draw_hud`'s
//!   `icon_suppressed`, the NPC-hover bubble / minimap / hotbar stand-ins);
//!   this module draws only when the caller lets it through.
//! * `cursorItemIconID`/`Text`/`Push`/`Reversed` (`Player.cs:1852-1858`) ARE
//!   threaded in: the ID override replaces the held/biome kind (`:45057-45060`),
//!   a negative id fails the `:45087 num > 0` gate, `Push` shifts the icon
//!   (`:45089`), `Reversed` mirrors the UV quad (`:45083-45086`). The text arm
//!   (`:45102-45105`) and the rarity-colour second draw (`:45106-45110`,
//!   `item.color`) stay in `draw_hud` / unported.
//! * The `_itemIconCacheTime` linger (`ItemIconCacheUpdate`/`Verification`,
//!   `Main.cs:46515-46540`) IS ported (S1-W4-g81: the wiring/mining in-reach
//!   latch writes the cache, `app/mod.rs::item_icon_cache_update`; the
//!   verification decays it in `app/frame/draw.rs` after this pass) — the
//!   batch-H keep-one compose feeds the `(kind, time)` pair in; the
//!   `flag | cache` gate (`:45063-45066`) keeps the pass alive while the
//!   flag is down, but the icon drawn is still `num` (never the cached id).
//! * `Item.GetAlpha`'s spectre gFade arm (`Item.cs:49246-49252`) needs a
//!   sub-255 `Main.gFade`, and `ItemSlot.GetItemLight`'s disco/pulse arms
//!   (`ItemSlot.cs:3760-3800`) need the essScale/disco feeds the HUD pass
//!   does not carry — the tint stands at `GetAlpha`'s default arm, alpha 0
//!   (white, `Item.cs:49324-49339`), like the slot draws. The local pulse
//!   supplies only the frame clock (`Player.miscCounter`).
//! * `Item.GetDrawHitbox` (`Item.cs:49595-49632`) is ported
//!   (`slot::item_draw_hitbox_size`) for the icon's CENTRE, and the icon
//!   source is `DrawItemIcon`'s live `Main.itemAnimations` frame
//!   (`ItemSlot.cs:2854-2865`) through `slot::draw_item_icon_pulse`.

use tr_render::SpriteRenderer;

use crate::assets;
use crate::inv;
use crate::item::{INV, ItemSlot};
use crate::player::Player;

use super::slot;

/// The pass's drawn kind (`Main.cs:45043-45060`): the held item's type,
/// biome-converted while `UsingBiomeTorches` — the torch 8 through
/// `BiomeTorchHoldStyle` (`:45050`), the campfire 966 through
/// `BiomeCampfireHoldStyle` (`:45053`). The `cursorItemIconID != 0`
/// override (`:45057-45060`) is applied by the caller (`draw`'s `icon_id`).
pub(crate) fn interact_icon_kind(
    held_kind: u16,
    player: &Player,
    world: &tr_core::world::World,
) -> u16 {
    if !player.using_biome_torches() {
        return held_kind;
    }
    match held_kind {
        8 => crate::player_lights::biome_torch_hold_style(
            held_kind,
            true,
            player.zones,
            player.y,
            world,
        ),
        966 => crate::player_lights::biome_campfire_hold_style(
            held_kind,
            true,
            player.zones,
            player.y,
            world,
        ),
        _ => held_kind,
    }
}

/// The `flag` gate (`Main.cs:45061`): `cursorItemIconEnabled && num != 0 &&
/// Main.MouseDisplayItem.IsAir`. `MouseDisplayItem` falls back to
/// `Main.mouseItem` while `FakeCursorItem` is air (`Main.cs:2955-2965`) —
/// the fake cursor is unported, so the mouse item is the whole read.
pub(crate) fn interact_icon_gate(enabled: bool, kind: u16, mouse_item: &ItemSlot) -> bool {
    let mouse_air = mouse_item.kind == 0 || mouse_item.count == 0;
    enabled && kind != 0 && mouse_air
}

/// The main icon's centre (`Main.cs:45089-45092`): `(mouseX + num3, mouseY +
/// num3) + GetDrawHitbox(num).Size() * cursorScale * 0.5`, where `num3 =
/// 10 + cursorItemIconPush`. The caller applies the push to `mouse` first
/// (`draw`'s `pushed`), so this helper only adds the constant 10.
pub(crate) fn icon_center(
    mouse: [f32; 2],
    icon_w: f32,
    icon_h: f32,
    cursor_scale: f32,
) -> (f32, f32) {
    (
        mouse[0] + 10.0 + icon_w * cursor_scale * 0.5,
        mouse[1] + 10.0 + icon_h * cursor_scale * 0.5,
    )
}

/// The paint preview's top-left + size (`Main.cs:45095-45099`): the raw
/// `spriteBatch.Draw` at `(mouseX + 10, mouseY + 10) + ammoOffset` with
/// `scale = cursorScale * ammoScale` (0.8, `TryGetAmmo`'s out-default
/// `:45121`) and the DEFAULT origin — the position is the top-left, not a
/// centre (the main icon's `DrawItemIcon` centres; this arm does not).
pub(crate) fn preview_rect(
    mouse: [f32; 2],
    offset: [f32; 2],
    icon_w: f32,
    icon_h: f32,
    cursor_scale: f32,
) -> ([f32; 2], [f32; 2]) {
    let scale = cursor_scale * 0.8;
    (
        [mouse[0] + 10.0 + offset[0], mouse[1] + 10.0 + offset[1]],
        [icon_w * scale, icon_h * scale],
    )
}

/// The pass itself — the layer-40 draw (`Main.cs:45038-45115`), called
/// from `draw_hud` after the mouse-item layer (38) like the C#'s layer
/// order (`:44899-44913`). `icon_cache` is the `(kind, time)` pair the
/// S1-W4-g81 `ItemIconCacheVerification` left (the batch-H keep-one
/// compose — the C#'s ONE pass carries both lanes' halves).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    inventory: &[ItemSlot; INV],
    equip: &inv::EquipSlots,
    selected: usize,
    player: Option<&Player>,
    world: &tr_core::world::World,
    mouse_item: &ItemSlot,
    mouse: [f32; 2],
    cursor_scale: f32,
    icon_cache: (u16, i32),
    // `Player.cursorItemIconID/Push/Reversed` (`Player.cs:1852-1858`): the
    // layer-40 ID override (`Main.cs:45057-45060`, `:45089`, `:45083-45086`).
    // `id == 0` = no override.
    icon_id: i32,
    icon_push: i32,
    icon_reversed: bool,
) {
    let Some(p) = player else {
        return;
    };
    let held = inventory[selected];
    let mut kind = interact_icon_kind(held.kind, p, world);
    // `:45057-45060` — the ID override REPLACES the held/biome kind. A
    // negative id (the sign arm's -1 sentinel) fails the `:45087 num > 0`
    // draw gate; the text arm still runs in `draw_hud`.
    if icon_id < 0 {
        return;
    }
    if icon_id != 0 {
        kind = icon_id as u16;
    }
    let flag = interact_icon_gate(p.cursor_item_icon_enabled, kind, mouse_item);
    // `:45063-45066` — `flag | (_itemIconCacheTime > 0 && Main.mouseItem.type < 1)`:
    // the cache lane tests the cursor's TYPE only (`type < 1`), NOT `IsAir` —
    // an empty stack of a real kind still refuses the linger.
    let cache_live = icon_cache.1 > 0 && mouse_item.kind == 0;
    if !(flag | cache_live) {
        return;
    }
    // `:45067-45071` — `t = _itemIconCacheSelectedItemID` is swapped into
    // `cursorItemIconID` (and back at `:45111-45114`) only to arm the tint
    // override; it is never drawn. The icon is ALWAYS `num` — the current
    // post-biome, post-override `kind`, in both the flag and linger lanes.

    // W4-g35 clock: `Main.itemAnimations[*].Frame` advances once per tick, the
    // same rate as `Player.miscCounter` — the clock every other slot draw's
    // `UiPulse` carries. The essScale/disco/gFade feeds stay the recorded
    // deviation (default pulse), so only the frame rides in here.
    let pulse = super::UiPulse {
        misc_counter: p.misc_counter,
        ..super::UiPulse::default()
    };
    // `:45072-45081` — the tint chain reduces to white: the gFade/GetItemLight
    // arms are unported, and the `cursorItemIconID != 0` white override
    // (`:45074-45078`) matches that default white anyway. `:45087-45092` —
    // the main icon at cursorScale, sizeLimit 9999 (no clamp), pushed by
    // `cursorItemIconPush`.
    if kind > 0 {
        // `ItemSlot.cs:2854-2865` — the source rect is `DrawItemIcon`'s LIVE
        // `Main.itemAnimations[type].GetFrame` (the pulse's `miscCounter`);
        // `Main.cs:45090-45091` then centres on `Item.GetDrawHitbox(num).Size()`,
        // a DIFFERENT rect (one frame cell for the animated sets, one row of
        // three for food).
        if let (Some((uv, iw, ih)), Some((hit_w, hit_h))) = (
            slot::item_icon_rect(lookups, kind, pulse.misc_counter),
            slot::item_draw_hitbox_size(lookups, kind),
        ) {
            let pushed = [mouse[0] + icon_push as f32, mouse[1] + icon_push as f32];
            let center = icon_center(pushed, hit_w, hit_h, cursor_scale);
            let icon = ItemSlot { kind, ..held };
            if icon_reversed {
                // `:45083-45086` — `SpriteEffects.FlipHorizontally` mirrors
                // the UV quad (the player_layers.rs mirror precedent).
                let s = cursor_scale;
                let (w, h) = (iw * s, ih * s);
                let mirrored = [uv[2], uv[1], uv[0], uv[3]];
                r.push_ui_sprite(
                    [center.0 - w * 0.5, center.1 - h * 0.5],
                    [w, h],
                    mirrored,
                    [1.0; 4],
                );
            } else {
                // The cursor icon's fade half is unported (white tint, no
                // fade); the local frame clock gives `DrawItemIcon`'s live
                // `Main.itemAnimations` frame (`ItemSlot.cs:2854-2865`).
                slot::draw_item_icon_pulse(
                    r,
                    lookups,
                    &icon,
                    center,
                    cursor_scale,
                    [1.0; 4],
                    9999.0,
                    1.0,
                    pulse,
                );
            }
        }
        // `:45093-45100` — the ammo preview, only while the drawn kind IS
        // the held kind (the icon-ID override would skip it): the paint
        // tools' `FindPaintOrCoating` pick at the verbatim offsets.
        if kind == held.kind {
            if let Some((ammo, offset)) = crate::item::paint_tool_preview(held.kind, inventory, equip)
            {
                if let Some((uv, iw, ih)) = slot::item_icon_rect(lookups, ammo.kind, 0) {
                    // `:45099` passes `Item.GetDrawHitbox(type, null)` as the
                    // source rect (not the animation frame); the paint/coating
                    // ids `TryGetAmmo` returns are static, so tick 0's unsplit
                    // rect is that whole sheet.
                    let (pos, size) = preview_rect(mouse, offset, iw, ih, cursor_scale);
                    // `:45099` passes the same `effects` as the main icon;
                    // mirror the preview UV too when `cursorItemIconReversed`.
                    let uv = if icon_reversed {
                        [uv[2], uv[1], uv[0], uv[3]]
                    } else {
                        uv
                    };
                    // `ammoItem.GetAlpha(ammoColor)` — white at alpha 0
                    // (`Item.cs:49324-49339`, the previewed paint takes the
                    // default arm).
                    r.push_ui_sprite(pos, size, uv, [1.0; 4]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::EMPTY_SLOT;

    fn player() -> Player {
        Player::spawn(&tr_core::world::World::new("t".into(), 64, 800))
    }

    /// The gate (`Main.cs:45061`): all three conjuncts — the enable flag,
    /// a non-zero kind, an air mouse item.
    #[test]
    fn w4_g79_the_icon_gate_needs_flag_kind_and_an_air_cursor() {
        let air = EMPTY_SLOT;
        let carried = ItemSlot { kind: 9, count: 3, ..EMPTY_SLOT };
        assert!(interact_icon_gate(true, 1071, &air));
        assert!(!interact_icon_gate(false, 1071, &air), "no flag");
        assert!(!interact_icon_gate(true, 0, &air), "air held item");
        assert!(!interact_icon_gate(true, 1071, &carried), "carrying");
        // A zero-count stack is air too (`Item.IsAir`).
        let empty_stack = ItemSlot { kind: 9, count: 0, ..EMPTY_SLOT };
        assert!(interact_icon_gate(true, 1071, &empty_stack));
    }

    /// The biome conversion (`Main.cs:45045-45056`): the torch/campfire
    /// kinds convert under `UsingBiomeTorches`, everything else passes.
    #[test]
    fn w4_g79_the_icon_kind_converts_only_the_torch_and_campfire() {
        let w = tr_core::world::World::new("t".into(), 64, 800);
        let mut p = player();
        p.y = 176.0;
        // No unlock: both stay plain.
        assert_eq!(interact_icon_kind(8, &p, &w), 8);
        assert_eq!(interact_icon_kind(966, &p, &w), 966);
        p.unlocked_biome_torches = true;
        p.zones.snow = true;
        assert_eq!(interact_icon_kind(8, &p, &w), 974, "the Ice torch");
        assert_eq!(interact_icon_kind(966, &p, &w), 3048, "the Snow campfire");
        // A paint tool never converts.
        assert_eq!(interact_icon_kind(1071, &p, &w), 1071);
        // The builder toggle off restores the plain kinds.
        p.builder_acc_status[11] = 1;
        assert_eq!(interact_icon_kind(8, &p, &w), 8);
        assert_eq!(interact_icon_kind(966, &p, &w), 966);
    }

    /// The main icon's centre (`Main.cs:45089-45092`): mouse + 10 + half
    /// the scaled hitbox; the preview's top-left (`:45099`): mouse + 10 +
    /// the verbatim offset, ×0.8 scale, NO centring.
    #[test]
    fn w4_g79_the_icon_centres_and_the_preview_tops_left_at_08() {
        let mouse = [100.0, 200.0];
        // A 24x24 brush icon at cursorScale 1: centre (122, 222).
        assert_eq!(icon_center(mouse, 24.0, 24.0, 1.0), (122.0, 222.0));
        // The brush preview offset (22, 22): top-left (132, 232), the
        // 24x24 paint icon at 0.8 → 19.2 px.
        let (pos, size) = preview_rect(mouse, [22.0, 22.0], 24.0, 24.0, 1.0);
        assert_eq!(pos, [132.0, 232.0]);
        assert!((size[0] - 19.2).abs() < 1e-5 && (size[1] - 19.2).abs() < 1e-5);
        // The roller offset (28, 28) at cursorScale 1.1: scale 0.88.
        let (pos, size) = preview_rect(mouse, [28.0, 28.0], 24.0, 24.0, 1.1);
        assert_eq!(pos, [138.0, 238.0]);
        assert!((size[0] - 24.0 * 0.88).abs() < 1e-5);
    }

    /// The end-to-end pick: the brush + a stocked Red Paint draws the
    /// preview record (`TryGetAmmo`'s arm through `paint_tool_preview`),
    /// the scraper never does (`Main.cs:45124` lists only the four
    /// brush/roller ids).
    #[test]
    fn w4_g79_the_preview_pick_rides_the_brush_and_roller_only() {
        let mut inv = [EMPTY_SLOT; INV];
        let equip = inv::EquipSlots::default();
        inv[0] = ItemSlot { kind: 1073, count: 5, ..EMPTY_SLOT }; // Red Paint
        let brush = crate::item::paint_tool_preview(1071, &inv, &equip);
        assert_eq!(brush.map(|(s, o)| (s.kind, o)), Some((1073, [22.0, 22.0])));
        let roller = crate::item::paint_tool_preview(1544, &inv, &equip);
        assert_eq!(roller.map(|(s, o)| (s.kind, o)), Some((1073, [28.0, 28.0])));
        assert!(crate::item::paint_tool_preview(1100, &inv, &equip).is_none());
        // No paint stocked: no preview.
        let empty = [EMPTY_SLOT; INV];
        assert!(crate::item::paint_tool_preview(1071, &empty, &equip).is_none());
    }
}
