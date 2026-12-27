//! `Main.DrawInterface_40_InteractItemIcon` (`Main.cs:46201-46280`), the
//! cursor item-icon pass (W4-g79 phase 5): the held tool's icon beside the
//! pointer while a tile-interaction gate arms `Player.cursorItemIconEnabled`
//! (the paint-tool gates, `world_sim/editing/paint.rs`), plus the paint
//! preview riding it — `Main.TryGetAmmo`'s brush/roller arm
//! (`Main.cs:46282-46309`) through `item::paint_tool_preview` (the
//! `FindPaintOrCoating` pick at the (22,22)/(28,28) offsets, ×0.8 scale).
//!
//! Recorded deviations (ANALYSIS "Tile paint use paths (W4-g79)"):
//! * `Main.HoveringOverAnNPC` / `Player.mouseInterface` (`:46203`) have no
//!   ported fields — the suppression is applied by the caller (`draw_hud`'s
//!   `icon_suppressed`, the NPC-hover bubble / minimap / hotbar stand-ins);
//!   this module draws only when the caller lets it through.
//! * `cursorItemIconID`/`Text`/`Push`/`Reversed` (`Player.cs:1834-1842`) ARE
//!   threaded in: the ID override replaces the held/biome kind (`Main.cs:46221-46224`),
//!   a negative id fails the `:46252 num > 0` gate, `Push` shifts the icon
//!   (`:46254`), and `Reversed` mirrors ONLY the ammo-preview quad
//!   (`:46247-46251`, `:46264`): `ItemSlot.DrawItemIcon` takes its default
//!   `flip = false` (`UI/ItemSlot.cs:2854`), so the main icon is never flipped.
//!   The text arm (`:46267-46270`) stays in `draw_hud`; the rarity-colour
//!   second draw (`:46271-46275`, `item.color`) rides the pass below.
//! * The `_itemIconCacheTime` linger (`ItemIconCacheUpdate`/`Verification`,
//!   `Main.cs:47754-47779`) IS ported (S1-W4-g81: the wiring/mining in-reach
//!   latch writes the cache, `app/mod.rs::item_icon_cache_update`; the
//!   verification decays it in `app/frame/draw.rs` after this pass) — the
//!   batch-H keep-one compose feeds the `(kind, time)` pair in; the
//!   `flag | cache` gate (`:46228`) keeps the pass alive while the
//!   flag is down, but the icon drawn is still `num` (never the cached id).
//! * The tint chain IS the C# double pass: `currentColor = heldItem.GetAlpha(
//!   Color.White)` + the `cursorItemIconID` white override + the first
//!   `ItemSlot.GetItemLight(ref currentColor, num)` (`Main.cs:46237-46246`) feed
//!   `DrawItemIcon`, which runs `DrawItem_GetColorAndScale`'s `GetItemLight`
//!   and `item.GetAlpha(itemLight)` a second time (`UI/ItemSlot.cs:2880`,
//!   `:2887`) — see [`cursor_icon_tint`]. The live `UiPulse` feeds
//!   (`Main.essScale`/`Main.DiscoR/G/B`/`Main.gFade`) ride through
//!   [`draw_with_pulse`]; [`draw`] is the compatibility wrapper whose fallback
//!   pulse keeps the `UiPulse` defaults (`gFade` 255, `essScale` 1.0, stock
//!   `Disco` 255/0/0) + the frame clock (`Player.miscCounter`) until the
//!   `draw_hud` caller passes its live pulse (c2502 cross-file tail).
//! * `Item.GetDrawHitbox` (`Item.cs:49595-49632`) is ported
//!   (`slot::item_draw_hitbox_size`) for the icon's CENTRE, and the icon
//!   source is `DrawItemIcon`'s live `Main.itemAnimations` frame
//!   (`UI/ItemSlot.cs:2854-2865`) through `slot::draw_item_icon_pulse`.

use tr_render::SpriteRenderer;

use crate::assets;
use crate::inv;
use crate::item::{INV, ItemSlot};
use crate::player::Player;

use super::slot;

/// The pass's drawn kind (`Main.cs:46207-46224`): the held item's type,
/// biome-converted while `UsingBiomeTorches` — the torch 8 through
/// `BiomeTorchHoldStyle` (`:46214`), the campfire 966 through
/// `BiomeCampfireHoldStyle` (`:46217`). The `cursorItemIconID != 0`
/// override (`:46221-46224`) is applied by the caller (`draw`'s `icon_id`).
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

/// The `flag` gate (`Main.cs:46225`): `cursorItemIconEnabled && num != 0 &&
/// Main.MouseDisplayItem.IsAir`. `MouseDisplayItem` is `FakeCursorItem.Item`
/// while non-air, else `Main.mouseItem` (`Main.cs:3167-3177`); the caller
/// resolves its `IsAir` (the `draw_hud` `mouse_display_air`).
pub(crate) fn interact_icon_gate(enabled: bool, kind: u16, mouse_display_air: bool) -> bool {
    enabled && kind != 0 && mouse_display_air
}

/// `Main.cs:46221-46231` — the layer-40 selection shared by `draw_with_pulse`
/// and its tests: the `cursorItemIconID` override (`:46221-46224`), the live
/// `flag` gate (`:46225`, `cursorItemIconEnabled && num != 0 &&
/// MouseDisplayItem.IsAir`) and the linger `flag2` gate (`:46227`,
/// `_itemIconCacheTime > 0 && mouseItem.type < 1`). Layer 33 zeroes
/// `mouseItem.type` when `stack <= 0` (`Main.cs:46579-46582`) BEFORE this
/// pass runs, so `type < 1` is `kind == 0 || count == 0` (`Item.IsAir`): an
/// empty stack of a real kind still lingers. A negative `-1` sentinel (the
/// sign arm, `Player.cs:34306`) never draws. Returns the drawn live `num` and
/// whether the live `flag` lane won (`false` = the `!flag` linger swapped the
/// cached id into `cursorItemIconID`, `:46232-46236`); `num <= 0` draws nothing.
pub(crate) fn layer40_selection(
    icon_enabled: bool,
    icon_id: i32,
    held_kind: u16,
    mouse_item: &ItemSlot,
    icon_cache: (u16, i32),
    mouse_display_air: bool,
) -> Option<(u16, bool)> {
    if icon_id < 0 {
        return None;
    }
    let num = if icon_id != 0 { icon_id } else { i32::from(held_kind) };
    let mouse_air = mouse_item.kind == 0 || mouse_item.count == 0;
    // `flag`: `icon_enabled && num != 0 && MouseDisplayItem.IsAir` — through
    // the shared gate.
    let flag = interact_icon_gate(icon_enabled, u16::from(num != 0), mouse_display_air);
    // The linger `flag2` (`:46227`, `_itemIconCacheTime > 0 && mouseItem.type
    // < 1`): layer 33 already zeroed `mouseItem.type` when `stack <= 0`
    // (`:46579-46582`), so `type < 1` is `mouse_air` (`Item.IsAir`).
    let cache_live = icon_cache.1 > 0 && mouse_air;
    if !(flag | cache_live) {
        return None;
    }
    (num > 0).then_some((num as u16, flag))
}

/// `Main.cs:46232-46243` — the `cursorItemIconID` the tint override and the
/// colour-overlay gate (`:46271`) read after the `!flag` swap
/// (`Utils.Swap(ref t, ref cursorItemIconID)`): the live id in the flag lane,
/// the cached `_itemIconCacheSelectedItemID` in the linger lane.
pub(crate) fn layer40_override_id(flag: bool, icon_id: i32, icon_cache: (u16, i32)) -> i32 {
    if flag { icon_id } else { i32::from(icon_cache.0) }
}

/// The main icon's centre (`Main.cs:46254-46257`): `(mouseX + num3, mouseY +
/// num3) + GetDrawHitbox(num).Size() * cursorScale * 0.5`, where `num3 =
/// 10 + cursorItemIconPush`. The push is applied through
/// [`icon_center_pushed`], so this helper only adds the constant 10.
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

/// The pushed main-icon centre (`Main.cs:46254-46257`):
/// `num3 = 10 + cursorItemIconPush`, centre `(mouseX + num3, mouseY + num3) +
/// hitbox * cursorScale * 0.5`. Callers pass the raw mouse; this applies the
/// push and the constant 10 through [`icon_center`].
pub(crate) fn icon_center_pushed(
    mouse: [f32; 2],
    icon_w: f32,
    icon_h: f32,
    cursor_scale: f32,
    icon_push: i32,
) -> (f32, f32) {
    let pushed = [mouse[0] + icon_push as f32, mouse[1] + icon_push as f32];
    icon_center(pushed, icon_w, icon_h, cursor_scale)
}

/// The paint preview's top-left + size (`Main.cs:46258-46264`): the raw
/// `spriteBatch.Draw` at `(mouseX + 10, mouseY + 10) + ammoOffset` with
/// `scale = cursorScale * ammoScale` (0.8, `TryGetAmmo`'s out-default
/// `:46286`) and the DEFAULT origin — the position is the top-left, not a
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

/// `Main.DrawInterface_40_InteractItemIcon`'s pre-`DrawItemIcon` tint chain
/// (`Main.cs:46237-46246`): `currentColor = heldItem.GetAlpha(Color.White)`
/// (`:46237`, keyed on the HELD item `heldItem.type`, before the biome/override
/// substitution into `num`), the `cursorItemIconID != 0` white override
/// (`:46239-46243`) and `ItemSlot.GetItemLight(ref currentColor, num)`
/// (`:46246`, keyed on the DRAWN kind). `ItemSlot.DrawItemIcon` then runs
/// `DrawItem_GetColorAndScale`'s `GetItemLight` and `item.GetAlpha(itemLight)`
/// again (`UI/ItemSlot.cs:2880`, `:2887`) — so the cursor icon's tint carries
/// BOTH a second GetItemLight and a second GetAlpha, unlike the white-starting
/// slot draws.
fn cursor_icon_tint(
    held_kind: u16,
    drawn_kind: u16,
    icon_id: i32,
    pulse: super::UiPulse,
) -> [f32; 4] {
    // `:46237`: `heldItem.GetAlpha(Color.White)`.
    let held_alpha = crate::registry::get(held_kind).map(|d| d.alpha).unwrap_or(0);
    let mut current = crate::render::te_furniture::item_get_alpha(
        held_kind,
        held_alpha,
        pulse.g_fade,
        pulse.disco,
        [255; 4],
    );
    // `:46239-46243`: `if (cursorItemIconID != 0) currentColor = Color.White;`
    if icon_id != 0 {
        current = [255; 4];
    }
    // `:46246`: `ItemSlot.GetItemLight(ref currentColor, num)` — the drawn
    // kind; the pulse scale it also writes is discarded at the call.
    let (current, _) = crate::render::te_furniture::get_item_light(
        current,
        drawn_kind,
        pulse.ess_scale,
        pulse.disco,
    );
    [
        current[0] as f32 / 255.0,
        current[1] as f32 / 255.0,
        current[2] as f32 / 255.0,
        current[3] as f32 / 255.0,
    ]
}

/// The pass itself — the layer-40 draw (`Main.cs:46201-46280`), called
/// from `draw_hud` after the mouse-item layer (38) like the C#'s layer
/// order (`:44899-44913`). `pulse` is the frame's live `UiPulse` from
/// `draw_hud` (the feeds `Main.essScale` / `Main.DiscoR/G/B` / `Main.gFade`
/// that `Main.cs:46237-46246` reads through `Item.GetAlpha` and
/// `ItemSlot.GetItemLight`; see [`cursor_icon_tint`]). `icon_cache` is the
/// `(kind, time)` pair the S1-W4-g81 `ItemIconCacheVerification` left (the
/// batch-H keep-one compose — the C#'s ONE pass carries both lanes' halves).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_with_pulse(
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
    // `Player.cursorItemIconID/Push/Reversed` (`Player.cs:1834-1842`): the
    // layer-40 ID override (`Main.cs:46221-46224`, `:46254`), and the preview
    // mirror (`:46248-46251`, `:46264`). `id == 0` = no override.
    icon_id: i32,
    icon_push: i32,
    icon_reversed: bool,
    // A08-0150 — the effective `LocalPlayer.cursorItemIconEnabled` for the
    // layer-40 `flag` (`Main.cs:46225`): the caller clears it for the
    // resource-bar / world-hover passes (`CommonResourceBarMethods.cs:10`,
    // `Main.cs:44031`/`:44057`/`:44228`), while the `flag2` cache linger
    // (`:46227`) is unaffected.
    icon_enabled: bool,
    pulse: super::UiPulse,
    mouse_display_air: bool,
) {
    let Some(p) = player else {
        return;
    };
    let held = inventory[selected];
    let biome_kind = interact_icon_kind(held.kind, p, world);
    // `Main.cs:46221-46231` — the ID override, the live `flag` gate and the
    // linger `flag2` gate in one shared helper (`layer40_selection`), which
    // the tests call directly. A negative id (the sign arm's -1 sentinel)
    // draws nothing.
    let Some((kind, flag)) = layer40_selection(
        icon_enabled,
        icon_id,
        biome_kind,
        mouse_item,
        icon_cache,
        mouse_display_air,
    ) else {
        return;
    };
    // `Main.cs:46232-46236` — in the linger lane (`!flag`) the cached id is
    // swapped into `cursorItemIconID` (and back at `:46276-46279`) around the
    // draw: the tint override (`:46239-46243`) and the colour-overlay gate
    // (`:46271`) read the swapped id, while the drawn icon is always the live
    // `num` (the cache id is never drawn).
    let override_id = layer40_override_id(flag, icon_id, icon_cache);

    // `Main.cs:46237-46246` — the first tint pass (held-item GetAlpha, the
    // `cursorItemIconID != 0` white override, the drawn-kind GetItemLight);
    // `ItemSlot.DrawItemIcon` (`:46257`) applies GetItemLight + GetAlpha a
    // second time (`UI/ItemSlot.cs:2880`, `:2887`). `:46252-46257` — the main
    // icon at cursorScale, sizeLimit 9999 (no clamp), pushed by
    // `cursorItemIconPush`.
    if kind > 0 {
        let tint = cursor_icon_tint(held.kind, kind, override_id, pulse);
        // `ItemSlot.cs:2854-2865` — the source rect is `DrawItemIcon`'s LIVE
        // `Main.itemAnimations[type].GetFrame` (the pulse's `miscCounter`);
        // `Main.cs:46256` then centres on `Item.GetDrawHitbox(num).Size()`,
        // a DIFFERENT rect (one frame cell for the animated sets, one row of
        // three for food).
        if let Some((hit_w, hit_h)) = slot::item_draw_hitbox_size(lookups, kind) {
            let center = icon_center_pushed(mouse, hit_w, hit_h, cursor_scale, icon_push);
            let icon = ItemSlot { kind, ..held };
            // `:46257`: `ItemSlot.DrawItemIcon(ContentSamples.ItemsByType[num],
            // 21, ..., num2, 9999f, currentColor)` — `flip` is not passed
            // (`UI/ItemSlot.cs:2854` default false), so `cursorItemIconReversed`
            // never mirrors the main icon (`:46248-46251` `effects` reaches
            // only the preview draw at `:46264`).
            slot::draw_item_icon_pulse(
                r,
                lookups,
                &icon,
                center,
                cursor_scale,
                tint,
                9999.0,
                1.0,
                pulse,
            );
        }
        // `:46258-46265` — the ammo preview, only while the drawn kind IS
        // the held kind (the icon-ID override would skip it): the paint
        // tools' `FindPaintOrCoating` pick at the verbatim offsets.
        if kind == held.kind {
            if let Some((ammo, offset)) =
                crate::item::paint_tool_preview(held.kind, inventory, equip, mouse_item)
            {
                if let Some((uv, iw, ih)) = slot::item_icon_rect(lookups, ammo.kind, 0) {
                    // `:46264` passes `Item.GetDrawHitbox(type, null)` as the
                    // source rect (not the animation frame); the paint/coating
                    // ids `TryGetAmmo` returns are static, so tick 0's unsplit
                    // rect is that whole sheet.
                    let (pos, size) = preview_rect(mouse, offset, iw, ih, cursor_scale);
                    // `:46264` is the ONLY consumer of `effects`
                    // (`:46247-46251`): mirror the preview UV when
                    // `cursorItemIconReversed`.
                    let uv = crate::render::player_layers::flip_uv(uv, icon_reversed);
                    // `ammoItem.GetAlpha(ammoColor)` — white at alpha 0
                    // (`Item.cs:41515-41530`, the previewed paint takes the
                    // default arm).
                    r.push_ui_sprite(pos, size, uv, [1.0; 4]);
                }
            }
        }
    }
    // `Main.cs:46271-46275` — the rarity-colour second draw, outside the
    // `num > 0` gate: when `cursorItemIconID == 0` and the held slot's
    // `Item.color` is not `default(Color)` (XNA `Color.Transparent`
    // `(0, 0, 0, 0)`), the held item sheet draws a second time with
    // `heldItem.GetColor(Color.White)` (equal to the raw `item.color` bytes),
    // `Item.GetDrawHitbox(type, null)` as the source rect, top-left at
    // `(mouseX + 10, mouseY + 10)` (NO `cursorItemIconPush`), `cursorScale`
    // and `SpriteEffects.None` (never flipped). In the cache-linger lane
    // (`!flag`) the C# swaps the cached id into `cursorItemIconID`
    // (`:46232-46236`), so the `== 0` gate reads that swapped id
    // (`override_id`).
    if override_id == 0 {
        let slot_color = super::slot::item_color(held.kind, pulse.player_colors);
        if slot_color != [0, 0, 0, 0] {
            if let Some((uv, w, h)) = slot::item_draw_hitbox_rect(lookups, held.kind) {
                let color = crate::render::te_furniture::item_get_color(slot_color, [255; 4]);
                let tint = [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ];
                r.push_ui_sprite(
                    [mouse[0] + 10.0, mouse[1] + 10.0],
                    [w * cursor_scale, h * cursor_scale],
                    uv,
                    tint,
                );
            }
        }
    }
}

/// Compatibility wrapper for callers that do not pass the live HUD pulse yet:
/// it rebuilds only the frame clock (`Player.miscCounter`) and leaves the
/// other `UiPulse` feeds at their defaults (`Main.gFade` 255, `essScale` 1.0,
/// stock `Main.Disco` 255/0/0, c2502). `draw_hud` (`ui/mod.rs`, `pulse:
/// UiPulse` param) already holds the frame's live pulse and should call
/// [`draw_with_pulse`] with it; `app/frame/draw.rs`'s `draw_hud` pulse should
/// likewise set `g_fade: crate::item::main_g_fade(anim_time)` — both are
/// cross-file follow-ups.
#[allow(dead_code, clippy::too_many_arguments)]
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
    icon_id: i32,
    icon_push: i32,
    icon_reversed: bool,
) {
    let Some(p) = player else {
        return;
    };
    // Compat wrapper only: the item-icon frame reads `UiPulse::item_anim_ticks`
    // (`Main.DoUpdate_AnimateItemIcons`, `Main.cs:17004-17014`), so feed the
    // monotonic item-animation tick. The essScale/disco/gFade feeds stay the
    // recorded deviation (default pulse).
    let pulse = super::UiPulse {
        misc_counter: p.misc_counter,
        item_anim_ticks: crate::ui::slot::item_animation_tick(),
        ..super::UiPulse::default()
    };
    draw_with_pulse(
        r,
        lookups,
        inventory,
        equip,
        selected,
        player,
        world,
        mouse_item,
        mouse,
        cursor_scale,
        icon_cache,
        icon_id,
        icon_push,
        icon_reversed,
        p.cursor_item_icon_enabled,
        pulse,
        // Dead compat wrapper: no FakeCursorItem in scope, so the raw
        // mouse item decides `MouseDisplayItem.IsAir`.
        mouse_item.kind == 0 || mouse_item.count == 0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::EMPTY_SLOT;

    fn player() -> Player {
        Player::spawn(&tr_core::world::World::new("t".into(), 64, 800))
    }

    /// The gate (`Main.cs:46225`): all three conjuncts — the enable flag,
    /// a non-zero kind, `MouseDisplayItem.IsAir`.
    #[test]
    fn w4_g79_the_icon_gate_needs_flag_kind_and_an_air_cursor() {
        assert!(interact_icon_gate(true, 1071, true));
        assert!(!interact_icon_gate(false, 1071, true), "no flag");
        assert!(!interact_icon_gate(true, 0, true), "air held item");
        assert!(!interact_icon_gate(true, 1071, false), "carrying");
    }

    /// The biome conversion (`Main.cs:46209-46220`): the torch/campfire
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

    /// The main icon's centre (`Main.cs:46254-46257`): mouse + 10 + half
    /// the scaled hitbox; the preview's top-left (`:46264`): mouse + 10 +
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
    /// the scraper never does (`Main.cs:46289` lists only the four
    /// brush/roller ids).
    #[test]
    fn w4_g79_the_preview_pick_rides_the_brush_and_roller_only() {
        let mut inv = [EMPTY_SLOT; INV];
        let equip = inv::EquipSlots::default();
        inv[0] = ItemSlot { kind: 1073, count: 5, ..EMPTY_SLOT }; // Red Paint
        let brush = crate::item::paint_tool_preview(1071, &inv, &equip, &EMPTY_SLOT);
        assert_eq!(brush.map(|(s, o)| (s.kind, o)), Some((1073, [22.0, 22.0])));
        let roller = crate::item::paint_tool_preview(1544, &inv, &equip, &EMPTY_SLOT);
        assert_eq!(roller.map(|(s, o)| (s.kind, o)), Some((1073, [28.0, 28.0])));
        assert!(crate::item::paint_tool_preview(1100, &inv, &equip, &EMPTY_SLOT).is_none());
        // No paint stocked: no preview.
        let empty = [EMPTY_SLOT; INV];
        assert!(crate::item::paint_tool_preview(1071, &empty, &equip, &EMPTY_SLOT).is_none());
    }

    /// c2503 (a03-074): the cursor icon's tint runs `Item.GetAlpha` twice
    /// (`Main.cs:46237` on the held item, then `UI/ItemSlot.cs:2887` inside
    /// `DrawItemIcon`) and `ItemSlot.GetItemLight` twice (`Main.cs:46246` +
    /// `UI/ItemSlot.cs:2880`); `cursorItemIconID != 0` forces the first pass
    /// white (`Main.cs:46239-46243`).
    #[test]
    fn cursor_icon_tint_applies_get_alpha_twice_like_the_csharp() {
        let pulse = super::super::UiPulse::default();
        // A plain item (no GetAlpha arm, item.alpha 0): white both passes.
        assert_eq!(cursor_icon_tint(1, 1, 0, pulse), [1.0; 4]);
        // Item 23 (Gel, `item.alpha` 175): `Main.cs:46237`'s pass 1 scales
        // RGB by (255-175)/255 = 0.3137 and A = 255-175 = 80 →
        // [80,80,80,80]. `DrawItemIcon` then runs `DrawItem_GetColorAndScale`
        // (GetItemLight, `UI/ItemSlot.cs:2880`) and a second GetAlpha
        // (`:2887`): RGB 80 → 25 and A 80-175 clamps to 0.
        let t = cursor_icon_tint(23, 23, 0, pulse);
        let pass1 = [80u8, 80, 80, 80];
        for (c, b) in t.iter().zip(pass1) {
            assert!(
                (*c - b as f32 / 255.0).abs() < 1e-6,
                "first GetAlpha pass: {t:?}"
            );
        }
        let (item_light, _) = crate::render::te_furniture::draw_item_color_and_scale(
            23, 1.0, pass1, 9999.0, 16, 16, pulse.ess_scale, pulse.disco,
        );
        let second = crate::render::te_furniture::item_get_alpha(
            23, 175, pulse.g_fade, pulse.disco, item_light,
        );
        assert_eq!(second, [25, 25, 25, 0], "double GetAlpha");
        // `cursorItemIconID != 0` forces `currentColor = Color.White` before
        // the drawn-kind GetItemLight (white for a plain kind).
        assert_eq!(cursor_icon_tint(23, 1071, 1071, pulse), [1.0; 4]);
        // `ItemSlot.GetItemLight(ref currentColor, num)` keys on the DRAWN
        // kind: pulse kind 520 scales white by `essScale` here (then again
        // inside `draw_item_icon_pulse`'s `DrawItem_GetColorAndScale`).
        let mut p2 = pulse;
        p2.ess_scale = 0.5;
        let t = cursor_icon_tint(1, 520, 0, p2);
        let expect = 127.0 / 255.0; // `(int)(255 * 0.5)`
        for c in &t[..3] {
            assert!((*c - expect).abs() < 1e-6, "GetItemLight: {t:?}");
        }
    }

    /// c22890 — the layer-40 linger (`!flag`) swaps the cached id into
    /// `cursorItemIconID` (`Main.cs:46232-46236`): the tint override
    /// (`:46239-46243`) and the colour-overlay gate (`:46271`) read it, while
    /// the drawn icon stays the live `num` (`layer40_selection`).
    #[test]
    fn c22890_the_linger_override_reads_the_cached_id() {
        assert_eq!(layer40_override_id(true, 0, (509, 7)), 0, "live lane: no override");
        assert_eq!(layer40_override_id(true, 6135, (509, 7)), 6135, "live ID wins");
        assert_eq!(layer40_override_id(false, 0, (509, 7)), 509, "linger swaps the cached id in");
        assert_eq!(layer40_override_id(false, 6135, (0, 7)), 0, "linger with cache id 0");
        // A non-zero cached id forces the white tint even when the live id is 0.
        let pulse = super::super::UiPulse::default();
        assert_eq!(
            cursor_icon_tint(23, 23, layer40_override_id(false, 0, (509, 7)), pulse),
            [1.0; 4]
        );
        assert_ne!(cursor_icon_tint(23, 23, 0, pulse), [1.0; 4], "no override: dimmed Gel");
    }

    /// c2502 — the cursor icon's tint reads the live `UiPulse` feeds when the
    /// caller supplies them (the `draw_with_pulse` seam): `Main.gFade` for
    /// the ghost-item `Item.GetAlpha` arm (`Item.cs:41437-41443`),
    /// `Main.DiscoR/G/B` for the `ItemSlot.GetItemLight` disco arms
    /// (`UI/ItemSlot.cs:3791-3806`) and `Main.essScale` for the pulse arms
    /// (`:3807-3815`).
    #[test]
    fn c2502_cursor_icon_tint_reads_the_live_pulse_feeds() {
        let mut pulse = super::super::UiPulse::default();
        // Ghost item 1446: `GetAlpha` returns `(r, g, b, Main.gFade)`.
        pulse.g_fade = 120;
        let t = cursor_icon_tint(1446, 1, 0, pulse);
        assert!((t[3] - 120.0 / 255.0).abs() < 1e-6, "gFade alpha: {t:?}");
        // Rainbow glowstick 662: `GetItemLight` overwrites RGB with Disco.
        pulse.disco = [10, 20, 30];
        let t = cursor_icon_tint(1, 662, 0, pulse);
        assert!((t[0] - 10.0 / 255.0).abs() < 1e-6, "disco R: {t:?}");
        assert!((t[1] - 20.0 / 255.0).abs() < 1e-6, "disco G: {t:?}");
        assert!((t[2] - 30.0 / 255.0).abs() < 1e-6, "disco B: {t:?}");
        // `essScale` pulse arm 520 on the drawn kind.
        pulse.ess_scale = 0.7;
        let t = cursor_icon_tint(1, 520, 0, pulse);
        let expect = (255.0f32 * 0.7) as u8 as f32 / 255.0;
        for c in &t[..3] {
            assert!((*c - expect).abs() < 1e-6, "essScale: {t:?}");
        }
    }
}
