//! The builder-accessory toggle column (S1-W4-g81 residuals) —
//! `Main.DrawBuilderAccToggles` (`Main.cs:48665-48916`), called by
//! `DrawInterface_31_BuilderAccToggles` (`:46702-46705`, call at `:46030`)
//! at `(10, 77)`.
//! The wire-channel rows (4/5/6/7 red/blue/green/yellow + 9 actuator)
//! cycle `builderAccStatus` 0→1→2→0 (Bright/Normal/Faded — the 3=Hidden
//! arm is unreachable through the click, `:48875-48884`); row 8 toggles
//! the lens' wire-mode force; rows 0/1/2/3 the ruler-line/grid,
//! auto-actuator and auto-paint on/off pairs.
//!
//! The block-replacer (`DrawBlockReplacementIcon`, `:43651-43689`) and
//! torch-swap (`DrawTorchBiomeSwapIcon`, `:43691-43729`) side icons ride
//! the same column tail (`:48901-48913`). Their sprite quads are drawn once,
//! by `chrome::draw_block_replace_icon` / `chrome::draw_torch_biome_icon`
//! in the `draw_hud` pass (`ui/mod.rs`); this module keeps only the C# hover
//! arm (the tooltip + `mouseInterface` return) so the icon is not drawn twice
//! and the click is not flipped twice (`a12-s20-1`). The click itself rides
//! the pre-step `clicks.rs:4591-4609` arms.
//!
//! Deviations (ANALYSIS "The builder-toggle column (S1-W4-g81)"):
//! * `Main.hideUI` has no port field — the caller's `no_hud` gate stands
//!   in (the frame already skips the whole HUD branch);
//! * `PlayerInput.IgnoreMouseInterface` is false (no gamepad);
//! * `UILinkPointNavigator.SetPosition` / `Shortcuts.BUILDERACCCOUNT` are
//!   gamepad/audit seams — not ported; `DoStatefulTickSound(ref
//!   toggleAccMouseOver, state)` (`Main.cs:3461-3470`, call at `:48914`) is
//!   ported as [`acc_hover_state`] + [`draw_builder_acc_toggles_with_latch`]
//!   (the cross-file caller wiring is pending, c2424);
//! * the hover `MouseTextNoOverride` rides the port's `draw_mouse_text`
//!   (the tooltip seam the buff bar uses).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::player::Player;
use crate::ui::{color, tooltip, uistate, UiPulse};

/// The column's per-frame inputs.
pub struct ToggleInputs {
    pub mouse: Vec2,
    pub screen: Vec2,
    /// `Main.mouseLeft && Main.mouseLeftRelease` — the press-after-release
    /// conjunction (the buff-bar gate's form).
    pub left_press: bool,
    /// `Main.playerInventory` (`:48667`).
    pub inventory_open: bool,
    /// `PlayerInput.IgnoreMouseInterface`: the C# gates every builder-toggle
    /// hover on `!PlayerInput.IgnoreMouseInterface` (`:48705`) and likewise the
    /// two side icons (`:43669`, `:43709`).
    pub ignore_mouse_interface: bool,
    pub pulse: UiPulse,
}

/// `Main.GetBuilderAccsCountToShow` (`Main.cs:48918-48923`):
/// `blockReplaceIcons = 1` always, `torchGodIcons = unlockedBiomeTorches`,
/// `totalDrawnIcons = InfoAccMechShowWires*6 + rulerLine + rulerGrid +
/// autoActuator + autoPaint + blockReplaceIcons + torchGodIcons`. The total
/// delegates to the single chrome implementation (`a12-s20-4`) so the column
/// and the HUD's `pushSideToolsUp` gate can never desynchronise.
pub fn counts_to_show(p: &Player) -> (i32, i32, i32) {
    let block_replace = 1;
    let torch_god = p.unlocked_biome_torches as i32;
    let total = crate::ui::chrome::builder_accs_count_to_show(
        p.info_acc_mech_show_wires,
        p.ruler_line,
        p.ruler_grid,
        p.auto_actuator,
        p.auto_paint,
        p.unlocked_biome_torches,
    );
    (block_replace, torch_god, total)
}

/// The row's `builderAccStatus` index (`Main.cs:48686-48695`): i0→8,
/// i1→9, else i-2 (i2→0 ruler-line, i3→1 ruler-grid, i4→2 auto-actuator,
/// i5→3 auto-paint, i6→4 red, i7→5 blue, i8→6 green, i9→7 yellow).
pub fn row_status_index(i: usize) -> usize {
    match i {
        0 => 8,
        1 => 9,
        _ => i - 2,
    }
}

/// Whether the row draws at all (`Main.cs:48707-48818`'s `continue`
/// gates): row 8 + the wire rows need `InfoAccMechShowWires`, rows 0/1/2/3
/// need their accessory grant.
pub fn row_visible(p: &Player, num3: usize) -> bool {
    match num3 {
        8 | 4 | 5 | 6 | 7 | 9 => p.info_acc_mech_show_wires,
        0 => p.ruler_line,
        1 => p.ruler_grid,
        2 => p.auto_actuator,
        3 => p.auto_paint,
        _ => false,
    }
}

/// The row's tint (`Main.cs:48715`/`:48819-48833`): the on/off rows are White
/// vs (127,127,127); the wire rows add the Faded `MultiplyRGBA(0.66)` and
/// the unreachable Hidden `MultiplyRGBA(0.33)` arms. XNA's MultiplyRGBA
/// is `(byte)(a * b / 255)` per channel.
pub fn row_color(num3: usize, status: i32) -> [u8; 4] {
    let white = [255u8, 255, 255, 255];
    let grey = [127u8, 127, 127, 255];
    if matches!(num3, 4 | 5 | 6 | 7 | 9) {
        match status {
            0 => white,
            1 => grey,
            2 => multiply_rgba(grey, [168, 168, 168, 168]), // 0.66*255 = 168.3 → 168
            _ => multiply_rgba(grey, [84, 84, 84, 84]),     // 0.33*255 = 84.15 → 84
        }
    } else if status == 0 {
        white
    } else {
        grey
    }
}

/// `Color.MultiplyRGBA` — `(byte)(a * b / 255)` per channel (XNA's
/// integer form; the C# passes the float colour `new Color(0.66f,...)`
/// whose bytes are `(int)(0.66*255) = 168`).
fn multiply_rgba(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    [
        (a[0] as u32 * b[0] as u32 / 255) as u8,
        (a[1] as u32 * b[1] as u32 / 255) as u8,
        (a[2] as u32 * b[2] as u32 / 255) as u8,
        (a[3] as u32 * b[3] as u32 / 255) as u8,
    ]
}

/// The hover text's channel name (`Main.cs:48838-48855`).
fn channel_name(num3: usize) -> &'static str {
    match num3 {
        4 => "Game.RedWires",
        5 => "Game.BlueWires",
        6 => "Game.GreenWires",
        7 => "Game.YellowWires",
        _ => "Game.Actuators",
    }
}

/// The hover text's mode name (`Main.cs:48857-48871`).
fn mode_name(status: i32) -> &'static str {
    match status {
        0 => "GameUI.Bright",
        1 => "GameUI.Normal",
        2 => "GameUI.Faded",
        _ => "GameUI.Hidden",
    }
}

/// The on/off rows' hover key pairs (`Main.cs:48719`/`:48739`/`:48759`/
/// `:48779`/`:48799`).
fn on_off_keys(num3: usize) -> (&'static str, &'static str) {
    match num3 {
        8 => ("GameUI.WireModeForced", "GameUI.WireModeNormal"),
        0 => ("GameUI.RulerOn", "GameUI.RulerOff"),
        1 => ("GameUI.MechanicalRulerOn", "GameUI.MechanicalRulerOff"),
        3 => ("GameUI.PaintSprayerOn", "GameUI.PaintSprayerOff"),
        _ => ("GameUI.ActuationDeviceOn", "GameUI.ActuationDeviceOff"),
    }
}

/// `Main.DrawBuilderAccToggles`' `state` fed to `DoStatefulTickSound(ref
/// toggleAccMouseOver, state)` (`Main.cs:48914`, body `:3461-3470`): `-1`
/// when nothing is hovered (`:48671`), the visible-row ordinal `num` for a
/// hovered column row (`:48895-48898`), then `num` for the block-replace side
/// icon (`:48901-48904`, `num++`) and `num + 1` for the torch-swap icon
/// (`:48906-48912`, only while `unlockedBiomeTorches`). Later hover arms
/// override earlier ones in the C#'s write order.
pub fn acc_hover_state(
    visible_rows: usize,
    hovered_row: Option<usize>,
    block_hovered: bool,
    torch_hovered: bool,
    torch_unlocked: bool,
) -> i32 {
    let mut state = -1;
    if let Some(row) = hovered_row {
        state = row as i32;
    }
    if block_hovered {
        state = visible_rows as i32;
    }
    if torch_unlocked && torch_hovered {
        state = visible_rows as i32 + 1;
    }
    state
}

/// `Main.DrawBuilderAccToggles` (`Main.cs:48665-48916`). Returns
/// `(hovered, clicked)`: `hovered` is the `Main.mouseInterface` latch the C#
/// sets in every hover arm (`:48718`, `:48738`, `:48758`, `:48778`, `:48798`,
/// `:48836` and the two side icons) so the same press cannot also fire the
/// held item; `clicked` is the per-click `SoundEngine.PlaySound(12)` cue
/// (`:48725` etc.). The click
/// writes ride `p.builder_acc_status` in place.
///
/// Keeps the old call-site shape (a per-call discard latch). The C# end-of-draw
/// `DoStatefulTickSound(ref toggleAccMouseOver, state)` needs the persistent
/// latch, which [`draw_builder_acc_toggles_with_latch`] exposes (c2424).
pub fn draw_builder_acc_toggles(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut Player,
    inp: &ToggleInputs,
) -> (bool, Option<bool>) {
    let mut discard = -1;
    let (hovered, clicked, _) =
        draw_builder_acc_toggles_with_latch(r, lookups, p, inp, &mut discard);
    (hovered, clicked)
}

/// [`draw_builder_acc_toggles`] with the persistent `Main.toggleAccMouseOver`
/// latch (`Main.cs:48671` initialises `state = -1` each draw; the end-of-draw
/// `DoStatefulTickSound(ref toggleAccMouseOver, state)` at `:48914` →
/// `:3461-3470` plays sound 12 whenever the hovered icon changes onto any
/// icon, and leaves silently). Returns `(hovered, clicked, play_tick)` — the
/// caller plays `Menu_Tick` on `play_tick` (in addition to `clicked`).
pub fn draw_builder_acc_toggles_with_latch(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut Player,
    inp: &ToggleInputs,
    latch: &mut i32,
) -> (bool, Option<bool>, bool) {
    if !inp.inventory_open {
        return (false, None, false);
    }
    // `:48673-48676` — the sign gate (the port's sign field stays -1).
    if p.sign >= 0 {
        return (false, None, false);
    }
    let Some(sheet) = lookups.builder_acc else {
        return (false, None, false);
    };
    let (_, torch_god, total) = counts_to_show(p);
    let mut start = Vec2::new(10.0, 77.0);
    start.y += 24.0 * torch_god as f32;
    let push_up = total >= 10;
    let mut num = 0i32;
    let mut clicked = false;
    let mut hovered_any = false;
    let mut hover_text: Option<String> = None;
    let mut hovered_row: Option<usize> = None;
    for i in 0..10usize {
        let num3 = row_status_index(i);
        if !row_visible(p, num3) {
            continue;
        }
        let mut pos = start + Vec2::new(0.0, num as f32 * 24.0);
        if push_up {
            pos.y -= 24.0;
        }
        // `Utils.CenteredRectangle(pos, (14,14)).Contains(mouse)` — the
        // int-truncated rect (`Utils.cs:961-964`), gated
        // `!PlayerInput.IgnoreMouseInterface` (`:48705`).
        let rx = (pos.x - 7.0) as i32;
        let ry = (pos.y - 7.0) as i32;
        let mx = inp.mouse.x as i32;
        let my = inp.mouse.y as i32;
        let hover = !inp.ignore_mouse_interface
            && mx >= rx
            && mx < rx + 14
            && my >= ry
            && my < ry + 14;
        let status = p.builder_acc_status[num3];
        // `:48715`/`:48819-48833` - the tint is computed BEFORE the click
        // (the C# `color` assignment precedes the `flag3` increment), so
        // the click frame still draws the OLD status's tint.
        let c = row_color(num3, status);
        if hover {
            // `:48895-48898`: `if (flag2) state = num;`.
            hovered_row = Some(num as usize);
            // `:48718` et al. — every hover arm sets `mouseInterface`.
            hovered_any = true;
            let text = if matches!(num3, 4 | 5 | 6 | 7 | 9) {
                format!(
                    "{}: {}",
                    crate::lang::text(channel_name(num3)),
                    crate::lang::text(mode_name(status))
                )
            } else {
                let (on, off) = on_off_keys(num3);
                crate::lang::text(if status == 0 { on } else { off })
            };
            hover_text = Some(text);
            if inp.left_press {
                // `:48875-48884` — the wire rows cycle 0→1→2→0; the
                // on/off rows flip (`:48724` etc.).
                if matches!(num3, 4 | 5 | 6 | 7 | 9) {
                    p.builder_acc_status[num3] += 1;
                    if p.builder_acc_status[num3] >= 3 {
                        p.builder_acc_status[num3] = 0;
                    }
                } else {
                    p.builder_acc_status[num3] = if status == 0 { 1 } else { 0 };
                }
                clicked = true;
            }
        }
        // `:48889` - the 14x14 icon at `(num3*16, 16)`, origin Size/2,
        // in the PRE-click tint (the `color` local the switch computed).
        push_builder_frame(r, lookups, sheet, pos, (num3 as i32 * 16, 16, 14, 14), color::tint(c));
        if hover {
            // `:48890-48893` — the InfoIcon[13] hover ring in OurFavoriteColor.
            if let Some(ring) = lookups.info_icon_13 {
                if let Some(uv) = lookups.hud_uv(Some(&ring)) {
                    let w = ring.width as f32;
                    let h = ring.height as f32;
                    r.push_ui_sprite(
                        [pos.x - w * 0.5, pos.y - h * 0.5],
                        [w, h],
                        uv,
                        color::tint(uistate::OUR_FAVORITE_COLOR),
                    );
                }
            }
        }
        num += 1;
    }
    // `:48901-48913` — the block-replacer + torch-swap side icons. The sprite
    // quad + hover ring draw once, in `chrome`'s `draw_hud` pass; these calls
    // keep the C# hover arm's tooltip + `mouseInterface` (and must not push a
    // second copy — `a12-s20-1`).
    // `:48901-48913`: the block icon is state `num`, `num++`; the torch icon
    // (only while `unlockedBiomeTorches`) is state `num` after that `num++`.
    let block_hover = block_replace_icon_hover(r, lookups, p, inp, push_up);
    hovered_any |= block_hover;
    let mut torch_hover = false;
    if p.unlocked_biome_torches {
        torch_hover = torch_biome_icon_hover(r, lookups, p, inp, push_up);
        hovered_any |= torch_hover;
    }
    if let Some(t) = hover_text {
        tooltip::draw_mouse_text(r, lookups, inp.mouse, &t, inp.screen, inp.pulse);
    }
    // `:48914` `DoStatefulTickSound(ref toggleAccMouseOver, state)`:
    // `Main.cs:3461-3470` plays sound 12 when the state changes onto any
    // icon (not -1); leaving is silent.
    let state = acc_hover_state(
        num as usize,
        hovered_row,
        block_hover,
        torch_hover,
        p.unlocked_biome_torches,
    );
    let tick = crate::ui::chrome::stateful_tick_i32(latch, state);
    (hovered_any, if clicked { Some(true) } else { None }, tick)
}

/// `Main.DrawBuilderAccToggles`' `player.mouseInterface` claim (`Main.cs:48718`,
/// `:48738`, `:48758`, `:48778`, `:48798`, `:48836` for the column rows;
/// `:43672`/`:43712` for the block-replace/torch-swap side icons, called from
/// `:48901-48909`): TRUE while the pointer sits on any visible row's 14x14
/// toggle or on one of the two side icons — both sit OUTSIDE the inventory
/// grid rect that `mouse_interface_now` already covers. The row geometry
/// mirrors `draw_builder_acc_toggles` exactly (same `start`, `push_up`,
/// `row_visible` walk and int-truncated rect), so the hit test and the draw
/// cannot drift. `Main.playerInventory` and the sign gate are the caller's
/// (the draw's `inp.inventory_open` / `p.sign` arms).
///
/// The side icons' C# hover boxes are the retail sheet frame cells x 0.9
/// (`Main.cs:43669`, `:43709`): `UI/BlockReplace_0` is 72x22 (`Frame(3,1)` ->
/// 24x22 cell) and `Extra_211` is 104x24 (`Frame(4,1)` -> 26x24 cell). The
/// caller has no `Lookups` handle, so the fixed content dimensions live in the
/// constants below (the same frame-cell math `chrome::block_replace_hit` /
/// `chrome::torch_biome_hit` run from a loaded sheet).
pub(crate) fn builder_toggle_hit(p: &Player, mouse: Vec2, ignore_mouse_interface: bool) -> bool {
    if p.sign >= 0 || ignore_mouse_interface {
        return false;
    }
    let (_, torch_god, total) = counts_to_show(p);
    let mut start = Vec2::new(10.0, 77.0);
    start.y += 24.0 * torch_god as f32;
    let push_up = total >= 10;
    let mx = mouse.x as i32;
    let my = mouse.y as i32;
    let mut num = 0i32;
    for i in 0..10usize {
        let num3 = row_status_index(i);
        if !row_visible(p, num3) {
            continue;
        }
        let mut pos = start + Vec2::new(0.0, num as f32 * 24.0);
        if push_up {
            pos.y -= 24.0;
        }
        // `Utils.CenteredRectangle(pos, (14,14)).Contains(mouse)`.
        let rx = (pos.x - 7.0) as i32;
        let ry = (pos.y - 7.0) as i32;
        if mx >= rx && mx < rx + 14 && my >= ry && my < ry + 14 {
            return true;
        }
        num += 1;
    }
    // `Main.cs:43669-43672` / `:43709-43712`: `DrawBlockReplacementIcon` and
    // `DrawTorchBiomeSwapIcon` set `player.mouseInterface` on hover; the
    // torch icon draws only while `unlockedBiomeTorches` (`:48906`). The
    // push-up gate is `totalDrawnIcons >= 10` (`:48682`), shifting the icon
    // ys 44->23 and 68->47.
    if side_icon_hit(BLOCK_REPLACE_FRAME, if push_up { 23 } else { 44 }, mouse) {
        return true;
    }
    if p.unlocked_biome_torches
        && side_icon_hit(TORCH_BIOME_FRAME, if push_up { 47 } else { 68 }, mouse)
    {
        return true;
    }
    false
}

/// Retail sheet dimensions of the side-icon strips (`UI/BlockReplace_0`
/// 72x22 and `Extra_211` 104x24, `docs/research/113-atlas-repack-plan.md`
/// rows 128/115), pre-divided by the `Frame(3,1)`/`Frame(4,1)` columns so the
/// tuple is the C# `rectangle.Width`/`rectangle.Height`. The hover box is
/// cell x 0.9 at `x = 0`, strict on all four edges (`Main.cs:43669`, `:43709`).
const BLOCK_REPLACE_FRAME: (i32, i32) = (72 / 3, 22);
const TORCH_BIOME_FRAME: (i32, i32) = (104 / 4, 24);
const SIDE_ICON_SCALE: f32 = 0.9;

/// `DrawBlockReplacementIcon`/`DrawTorchBiomeSwapIcon`'s hover test
/// (`Main.cs:43669`, `:43709`): `mouseX > 0 && mouseX < width*0.9 &&
/// mouseY > y && mouseY < y + height*0.9` on the int-truncated pointer.
fn side_icon_hit(frame: (i32, i32), y: i32, mouse: Vec2) -> bool {
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    mx > 0
        && (mx as f32) < frame.0 as f32 * SIDE_ICON_SCALE
        && my > y
        && (my as f32) < y as f32 + frame.1 as f32 * SIDE_ICON_SCALE
}

/// `Main.DrawBlockReplacementIcon`'s hover arm (`Main.cs:43651-43689`): the
/// 3-frame `BlockReplace_0` hover box (the cell is the sheet width / 3 at
/// 0.9 scale, `(0, 44|23)`) plus its `MouseText` (`:43673`). The sprite quad
/// and hover ring are drawn once by `chrome::draw_block_replace_icon`; the
/// click flips `builderAccStatus[10]` in `clicks.rs:4591-4599` (sound 22).
///
/// The C# reads its int `Main.mouseX`/`mouseY` against these bounds, so the
/// continuous pointer is truncated first (the `chrome.rs:933-936` F4 note).
fn block_replace_icon_hover(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut Player,
    inp: &ToggleInputs,
    push_up: bool,
) -> bool {
    let Some(sheet) = lookups.block_replace_0 else {
        return false;
    };
    let y = if push_up { 23.0 } else { 44.0 };
    let scale = 0.9f32;
    let on = p.builder_acc_status[10] == 0;
    let fw = sheet.width / 3;
    let fh = sheet.height;
    let (mx, my) = (inp.mouse.x as i32, inp.mouse.y as i32);
    let hover = !inp.ignore_mouse_interface
        && mx > 0
        && (mx as f32) < fw as f32 * scale
        && my > y as i32
        && (my as f32) < y + fh as f32 * scale;
    if hover {
        let t = crate::lang::game_ui(if on { "BlockReplacerOn" } else { "BlockReplacerOff" });
        tooltip::draw_mouse_text(r, lookups, inp.mouse, &t, inp.screen, inp.pulse);
    }
    hover
}

/// `Main.DrawTorchBiomeSwapIcon`'s hover arm (`Main.cs:43691-43729`): the
/// 4-frame `Extra_211` hover box (the cell is the sheet width / 4 at 0.9
/// scale, `(0, 68|47)`) plus its `MouseText`. The sprite quad and hover ring
/// are drawn once by `chrome::draw_torch_biome_icon`; the click flips
/// `builderAccStatus[11]` in `clicks.rs:4600-4609`.
///
/// The C# reads its int `Main.mouseX`/`mouseY` against these bounds, so the
/// continuous pointer is truncated first (the `chrome.rs:966-969` F4 note).
fn torch_biome_icon_hover(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut Player,
    inp: &ToggleInputs,
    push_up: bool,
) -> bool {
    let Some(sheet) = lookups.extra_211 else {
        return false;
    };
    let y = if push_up { 47.0 } else { 68.0 };
    let scale = 0.9f32;
    let on = p.builder_acc_status[11] == 0;
    let fw = sheet.width / 4;
    let fh = sheet.height;
    let (mx, my) = (inp.mouse.x as i32, inp.mouse.y as i32);
    let hover = !inp.ignore_mouse_interface
        && mx > 0
        && (mx as f32) < fw as f32 * scale
        && my > y as i32
        && (my as f32) < y + fh as f32 * scale;
    if hover {
        let t = crate::lang::game_ui(if on { "TorchTypeSwapperOn" } else { "TorchTypeSwapperOff" });
        tooltip::draw_mouse_text(r, lookups, inp.mouse, &t, inp.screen, inp.pulse);
    }
    hover
}

/// One BuilderIcons source-rect quad centred on `pos` (the column's
/// `origin = rectangle.Size()/2`, scale 1 — `Main.cs:48889`).
fn push_builder_frame(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: tr_render::SheetRect,
    pos: Vec2,
    (sx, sy, sw, sh): (i32, i32, i32, i32),
    tint: [f32; 4],
) {
    let aw = lookups.atlas_size.0 as f32;
    let ah = lookups.atlas_size.1 as f32;
    let x0 = sheet.x as f32 + sx as f32;
    let y0 = sheet.y as f32 + sy as f32;
    let uv = [x0 / aw, y0 / ah, (x0 + sw as f32) / aw, (y0 + sh as f32) / ah];
    r.push_ui_sprite(
        [pos.x - sw as f32 * 0.5, pos.y - sh as f32 * 0.5],
        [sw as f32, sh as f32],
        uv,
        tint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Player {
        let mut p = Player::spawn(&crate::test_world_helpers::ground());
        p.info_acc_mech_show_wires = true;
        p
    }

    #[test]
    fn the_row_index_map_matches_the_csharp() {
        // `Main.cs:48686-48695`.
        assert_eq!(row_status_index(0), 8);
        assert_eq!(row_status_index(1), 9);
        assert_eq!(row_status_index(2), 0);
        assert_eq!(row_status_index(6), 4);
        assert_eq!(row_status_index(9), 7);
    }

    #[test]
    fn the_counts_fold_the_grants() {
        // `Main.cs:48918-48923`: lens 6 + blockReplace 1 = 7 base.
        let mut p = player();
        let (br, tg, total) = counts_to_show(&p);
        assert_eq!((br, tg, total), (1, 0, 7));
        p.ruler_line = true;
        p.unlocked_biome_torches = true;
        let (_, tg, total) = counts_to_show(&p);
        assert_eq!((tg, total), (1, 9));
    }

    #[test]
    fn the_wire_rows_cycle_at_three() {
        // `Main.cs:48875-48884`: 0→1→2→0 — the Hidden arm unreachable.
        let mut status = 0;
        for want in [1, 2, 0] {
            status += 1;
            if status >= 3 {
                status = 0;
            }
            assert_eq!(status, want);
        }
    }

    #[test]
    fn the_faded_tint_is_the_multiply_rgba() {
        // `Main.cs:48819-48833`: `color2.MultiplyRGBA(new Color(0.66f, ...))` -
        // every channel, alpha included: 255*168/255 = 168. Grey 127*168/255
        // = 83.6 → 83.
        let c = row_color(4, 2);
        assert_eq!(c, [83, 83, 83, 168]);
        // The Normal grey keeps alpha 255 (the C# `new Color(127,127,127)`).
        assert_eq!(row_color(4, 1), [127, 127, 127, 255]);
        assert_eq!(row_color(4, 0), [255, 255, 255, 255]);
        // The on/off rows never fade.
        assert_eq!(row_color(8, 1), [127, 127, 127, 255]);
    }

    #[test]
    fn the_visibility_gates_match_the_grants() {
        let mut p = player();
        assert!(row_visible(&p, 8));
        assert!(row_visible(&p, 4));
        assert!(!row_visible(&p, 0), "no ruler grant");
        p.ruler_line = true;
        assert!(row_visible(&p, 0));
        p.info_acc_mech_show_wires = false;
        assert!(!row_visible(&p, 8));
        assert!(!row_visible(&p, 9));
    }

    /// c2425 — the side icons' `mouseInterface` claim (`Main.cs:43669-43672`,
    /// `:43709-43712`): the block-replace `Frame(3,1)` cell is 24x22 (72x22
    /// sheet) and the torch swap `Frame(4,1)` cell 26x24 (104x24 sheet), both
    /// x 0.9 at y 44/68 (23/47 pushed up); the torch icon is gated on
    /// `unlockedBiomeTorches`.
    #[test]
    fn the_side_icon_hits_claim_the_mouse_interface() {
        let mut p = player();
        // Idle block icon: (0,44)..(21.6,63.8). x = 20 stays outside the
        // 14x14 row column (x 3..17).
        assert!(builder_toggle_hit(&p, Vec2::new(20.0, 50.0), false));
        assert!(!builder_toggle_hit(&p, Vec2::new(20.0, 50.0), true), "IgnoreMouseInterface");
        assert!(!builder_toggle_hit(&p, Vec2::new(20.0, 44.0), false), "top strict");
        assert!(!builder_toggle_hit(&p, Vec2::new(20.0, 64.0), false), "bottom strict");
        assert!(!builder_toggle_hit(&p, Vec2::new(22.0, 50.0), false), "right strict");
        assert!(!builder_toggle_hit(&p, Vec2::new(0.0, 50.0), false), "x strict");
        // Torch icon hidden until unlocked (`Main.cs:48906`).
        assert!(!builder_toggle_hit(&p, Vec2::new(20.0, 75.0), false));
        p.unlocked_biome_torches = true;
        // Torch box idle: (0,68)..(23.4,89.6).
        assert!(builder_toggle_hit(&p, Vec2::new(20.0, 75.0), false));
        assert!(!builder_toggle_hit(&p, Vec2::new(24.0, 75.0), false), "right strict");
        // Push-up (`totalDrawnIcons >= 10`, `:48682`): wires*6 + ruler_line
        // + ruler_grid + auto_actuator + block + torch = 11.
        p.ruler_line = true;
        p.ruler_grid = true;
        p.auto_actuator = true;
        assert!(counts_to_show(&p).2 >= 10);
        assert!(builder_toggle_hit(&p, Vec2::new(20.0, 30.0), false), "block at y 23");
        assert!(builder_toggle_hit(&p, Vec2::new(20.0, 50.0), false), "torch at y 47");
        assert!(!builder_toggle_hit(&p, Vec2::new(20.0, 75.0), false), "moved up");
        // The column rows still hit: first row (num3 8) at x 3..17, y 70..84.
        assert!(builder_toggle_hit(&p, Vec2::new(5.0, 80.0), false));
    }

    /// c2424 — `Main.cs:48671` starts `state = -1`, every hovered visible row
    /// sets `state = num` (`:48895-48898`), the block-replace icon is `num`
    /// and the torch icon `num + 1` after the `num++` (`:48901-48913`), then
    /// `DoStatefulTickSound(ref toggleAccMouseOver, state)` (`:48914` →
    /// `:3461-3470`) plays sound 12 whenever the state changes onto an icon
    /// (leaving to -1 is silent).
    #[test]
    fn c2424_the_stateful_tick_latch_walks_rows_then_side_icons() {
        use crate::ui::chrome::stateful_tick_i32;
        let mut latch = -1;
        let idle = acc_hover_state(7, None, false, false, false);
        assert_eq!(idle, -1);
        assert!(!stateful_tick_i32(&mut latch, idle), "leave/idle is silent");
        // Row 0 of 7 visible rows (fresh world: wires*6 + no grants).
        let row0 = acc_hover_state(7, Some(0), false, false, false);
        assert_eq!(row0, 0);
        assert!(stateful_tick_i32(&mut latch, row0), "enter row 0 sounds");
        assert!(!stateful_tick_i32(&mut latch, row0), "held hover is silent");
        // Moving to another visible row re-ticks; the ordinal counts only
        // visible rows (hidden rows never increment `num`, `Main.cs:48899`).
        let row2 = acc_hover_state(3, Some(2), false, false, false);
        assert_eq!(row2, 2);
        assert!(stateful_tick_i32(&mut latch, row2));
        // Side icons: block = visible_rows, torch = +1 while unlocked.
        assert_eq!(acc_hover_state(7, None, true, false, false), 7);
        assert_eq!(acc_hover_state(7, None, false, true, false), -1, "locked torch");
        assert_eq!(acc_hover_state(7, None, false, true, true), 8);
        assert_eq!(
            acc_hover_state(3, None, true, true, true),
            4,
            "torch arm writes after the block arm"
        );
        // Leave is silent and re-arms the latch.
        let idle = acc_hover_state(7, None, false, false, false);
        assert!(!stateful_tick_i32(&mut latch, idle));
        let block = acc_hover_state(7, None, true, false, false);
        assert!(stateful_tick_i32(&mut latch, block), "re-enter sounds again");
    }
}
