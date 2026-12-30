//! The secret-seeds list (`UIWorldCreationAdvancedSecretSeedsList`,
//! `GameContent/UI/States/UIWorldCreationAdvancedSecretSeedsList.cs:17-459`)
//! — W4-d85 row 12. The Advanced tab's twin root (500 wide, Top 202,
//! MaxHeight 400, the -102 panel), the 40 px seed rows sorted by
//! `TextThatWasUsedToUnlock` (`CustomSort`, `:205-217`), the 56 px
//! description panel and the fat Apply panel. A row click toggles the
//! seed (`ClickSecretSeed`, `:219-236`): enabling adds the text to the
//! draft's entered list, disabling removes it; the enabled rows draw the
//! `IconRandomSeed` glow ring at the top-right (`DrawGlowRing`, `:182-203`
//! — the dead-code sine arms collapse to rotation 0, scale 1).
//!
//! The row set is `SecretSeedsTracker.SeedsForInterface` — the seeds the
//! player has unlocked (the settings-persisted tracker,
//! `SecretSeedsTracker.cs:21-40`; `SecretSeed.Enable` appends through
//! `AddSeedToTrack` + `Main.SaveSettings`, `WorldGen.cs:510-519`).
//! [`interface_rows_with_tracker`] merges the persisted `"SecretSeeds"` list
//! (`crate::settings::Settings::secret_seeds`) with the draft's entered +
//! parked texts; the screen's state carries that snapshot and the click arm
//! appends through [`crate::settings::Settings::track_secret_seed`].
//! [`interface_rows`] stays the draft-only projection the unit tests pin.
//!
//! Deviations: the enable particle burst (`SpawnParticles`, `:240-257`;
//! `Spawn_RainbowRodHit` `:259-308`, `Spawn_BestReforge` `:310-344`,
//! `DrawSeedSystems` `:441-447`; c2585) is not drawn; its `Main.rand` draws
//! ARE consumed (`prefix::secret_seeds_enable_particle_draws`: 2 + 272 +
//! 9×67 = 877 on the enable branch, c1170) — the visuals need the state's
//! persistent `SeedParticleSystem`/`SeedDust` on `SecretSeedsState`
//! (`app/flow.rs`) and the unported `ParticleRenderer`/`PrettySparkleParticle`
//! renderer path (recorded in `docs/ANALYSIS.md`); the gamepad snap points
//! are out of scope (§J.3). The
//! `MouseOverSeed` held-button re-click (`:174-177`) IS ported: the hover
//! change onto a row with the left button held re-fires `ClickSecretSeed`
//! (`App::front_hover_tick` → `secret_seeds_hover_reclick` →
//! `secret_seeds_row_click`, `app/flow.rs`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::text;
use super::uistate::{self, Style};
use super::world_creation::NewWorldDraft;
use super::{color, in_rect, panel};
use crate::assets::Lookups;
use crate::lang;

/// One row — a `WorldGen.SecretSeed` the interface tracks: the unlock
/// text (`TextThatWasUsedToUnlock`), the localization key
/// (`SecretSeedDescription.{id}`) and the enabled state.
#[derive(Clone, Debug, PartialEq)]
pub struct SeedRow {
    /// The registered id (`MICRO_SEED_ORDER`'s name).
    pub id: &'static str,
    /// `TextThatWasUsedToUnlock` — the alnum+space-filtered input
    /// (`WorldGen.cs:522-523`).
    pub unlock_text: String,
    /// `Enabled` — the draft's entered list membership.
    pub enabled: bool,
}

/// `SecretSeedDescription.{id}` — the row's description key
/// (`WorldGen.cs:3022-3058`'s registration strings).
pub fn description_key(id: &str) -> String {
    format!("SecretSeedDescription.{id}")
}

/// `TextThatWasUsedToUnlock` = `Regex.Replace(input, "[^a-zA-Z0-9 ]+", "")`
/// (`WorldGen.cs:522`) — the row's display text.
fn unlock_text_of(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect()
}

/// Resolve `text` to its registered seed (`CheckInputForSecretSeed`,
/// `WorldGen.cs:498-508`) and merge the row: an entered text beats a parked
/// one — the entered list is walked first here, mirroring the C#'s
/// `Distinct` keeping the first.
fn push_row(rows: &mut Vec<SeedRow>, text: &str, enabled: bool) {
    let Some(id) = tr_core::seeds::check_input_for_secret_seed(text) else {
        return;
    };
    if let Some(existing) = rows.iter_mut().find(|r| r.id == id) {
        existing.enabled |= enabled;
    } else {
        rows.push(SeedRow { id, unlock_text: unlock_text_of(text), enabled });
    }
}

/// `CustomSort` (`:205-217`): the C# compares with the culture-sensitive
/// `String.CompareTo`; the port compares a case-folded key and falls back to
/// the ordinal, so `Pumpkin Season` sorts after `arachnophobia` (a p/a
/// primary compare), not before it as raw bytes would.
/// The unlock text is the regex-filtered `[a-zA-Z0-9 ]` (`WorldGen.cs:522`),
/// and for that ASCII set en-US `CompareTo` orders by the case-folded
/// primary (`space < digits < letters`, the folded byte order) and breaks a
/// case-only tie lowercase-first (`"arachnophobia" < "ARACHNOPHOBIA"`); the
/// old raw-ordinal tie-break put the uppercase spelling first. Other active
/// cultures' collation rules are not modelled (no ICU dependency) — recorded
/// in `docs/ANALYSIS.md`.
fn sort_rows(rows: &mut [SeedRow]) {
    rows.sort_by(|a, b| {
        // C0994 — compare the case-folded and case-pattern keys through lazy
        // byte iterators (no per-comparison heap byte buffers); the order
        // is identical to the old gathered buffers.
        let ab = a.unlock_text.bytes();
        let bb = b.unlock_text.bytes();
        ab.clone()
            .map(|c| c.to_ascii_lowercase())
            .cmp(bb.clone().map(|c| c.to_ascii_lowercase()))
            .then_with(|| {
                ab.clone()
                    .map(|c| u8::from(c.is_ascii_uppercase()))
                    .cmp(bb.clone().map(|c| u8::from(c.is_ascii_uppercase())))
            })
    });
}

/// The interface rows from the draft's lists — the port's
/// `SecretSeedsTracker.SeedsForInterface` stand-in: every distinct
/// registered seed the entered or parked texts unlock, sorted by the
/// unlock text (`CustomSort`, `:205-217`). See
/// [`interface_rows_with_tracker`] for the persisted tracker half.
pub fn interface_rows(draft: &NewWorldDraft) -> Vec<SeedRow> {
    interface_rows_with_tracker(draft, &[])
}

/// [`interface_rows`] with the persisted `SecretSeedsTracker` list
/// (`_seedsForConfig`, `SecretSeedsTracker.cs:21-40`): a seed unlocked in an
/// earlier world-creation session keeps its row through `tracked`, while the
/// draft's lists decide the enabled state (`SecretSeed.Enabled`,
/// `UIWorldCreationAdvancedSecretSeedsList.cs:98-101` walks the tracker).
pub fn interface_rows_with_tracker(draft: &NewWorldDraft, tracked: &[String]) -> Vec<SeedRow> {
    let mut rows: Vec<SeedRow> = Vec::new();
    for text in &draft.secret_texts {
        push_row(&mut rows, text, true);
    }
    for text in &draft.disabled_secret_texts {
        push_row(&mut rows, text, false);
    }
    // The tracker only widens the row SET: a seed this draft does not carry
    // is listed disabled, exactly like a `Disabled` registry object whose
    // `SeedsForInterface` row survives (`SecretSeedsTracker.cs:47-55` never
    // removes).
    for text in tracked {
        let enabled = tr_core::seeds::check_input_for_secret_seed(text)
            .is_some_and(|id| rows.iter().any(|r| r.id == id && r.enabled));
        push_row(&mut rows, text, enabled);
    }
    sort_rows(&mut rows);
    rows
}

/// `ListPadding = 5f` (`:90`).
pub const LIST_PADDING: f32 = 5.0;
/// The row height (`:106` — `Height = 40`).
pub const ROW_H: f32 = 40.0;
/// The row stride.
pub const ROW_PITCH: f32 = ROW_H + LIST_PADDING;

// --- Geometry (`BuildPage`, `:48-131`) ----------------------------------------

/// The root: the Advanced tab's twin (`:53-62`) — MaxHeight 400 always.
pub fn root_rect(screen: Vec2) -> [f32; 4] {
    super::world_creation_advanced::root_rect(screen)
}

/// The panel: `Width 100%`, `Height (-102, 1)`, padding 0 (`:64-70`).
pub fn panel_rect(root: &[f32; 4]) -> [f32; 4] {
    [root[0], root[1], root[2], root[3] - 102.0]
}

/// The list container: `Top 4`, `Width (-20, 1)`, `Left 2`,
/// `Height (-60, 1)`, `HAlign 0.5`, `PaddingTop 8 / PaddingBottom 12`
/// (`:73-86` — `num = 56`, `num2 = 4`). The field carries the INNER rect.
pub fn list_container_inner(panel: &[f32; 4]) -> [f32; 4] {
    let outer = uistate::resolve(
        *panel,
        Style::px(2.0),
        Style::px(4.0),
        Style::new(-20.0, 1.0),
        Style::new(-60.0, 1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        panel[2],
        [0.0, 8.0, 0.0, 12.0],
    );
    uistate::inner(outer, [0.0, 8.0, 0.0, 12.0])
}

/// The `UIList`: `Width (0, 1)` detached / `(-25, 1)` attached
/// (`Recalculate`, `:343-361`), `Height (0, 1)`.
pub fn list_rect(container_inner: &[f32; 4], attached: bool) -> [f32; 4] {
    let shrink = if attached { 25.0 } else { 0.0 };
    [
        container_inner[0],
        container_inner[1],
        container_inner[2] - shrink,
        container_inner[3],
    ]
}

/// The attached scrollbar: `Height (0, 1)`, `HAlign 1` of the container
/// (`:93-96`), width 20.
pub fn scrollbar_rect(container_inner: &[f32; 4]) -> [f32; 4] {
    [
        container_inner[0] + container_inner[2] - 20.0,
        container_inner[1],
        20.0,
        container_inner[3],
    ]
}

/// The row rect at `index` — the 40+5 lattice, `Width (0, 1)` of the list.
pub fn row_rect(list: &[f32; 4], index: usize) -> [f32; 4] {
    [list[0], list[1] + index as f32 * ROW_PITCH, list[2], ROW_H]
}

/// The list content height (`UIList.cs:119-127`): N*(40+5); one row 40.
pub fn content_height(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        1 => ROW_H,
        n => n as f32 * ROW_PITCH,
    }
}

/// The description container: `Width (-20, 1)`, `Height 60` (num + num2),
/// `HAlign 0.5, VAlign 1`, `PaddingBottom 12` (`:120-129`); the highlight
/// inside is `Height 56, Top 2` (`AddDescriptionPanel`, `:136-144`). The
/// children are clamped to the container's 48 px inner height
/// (`UIElement.cs:35,315-316`), hence the 48 below.
pub fn description_rect(panel: &[f32; 4]) -> [f32; 4] {
    let w = panel[2] - 20.0;
    [
        panel[0] + (panel[2] - w) * 0.5,
        panel[1] + panel[3] - 60.0 + 2.0,
        w,
        48.0,
    ]
}

/// The Apply panel: the Advanced tab's twin (`:363-372`).
pub fn apply_rect(root: &[f32; 4]) -> [f32; 4] {
    super::world_creation_advanced::apply_rect(root)
}

// --- Hits --------------------------------------------------------------------

/// What a press does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// `ClickSecretSeed` (`:219-236`) — the row index in [`interface_rows`].
    Row(usize),
    /// `Click_GoBack` → `GoBack` (`:381-391`) — the Advanced tab returns.
    Apply,
    None,
}

/// The click table over the live geometry.
pub fn click_at(screen: Vec2, mouse: Vec2, rows: usize, scroll: f32, attached: bool) -> Click {
    let root = root_rect(screen);
    if in_rect(mouse, apply_rect(&root)) {
        return Click::Apply;
    }
    let panel = panel_rect(&root);
    let inner = list_container_inner(&panel);
    let list = list_rect(&inner, attached);
    if in_rect(mouse, list) {
        let idx = ((mouse.y - list[1] + scroll) / ROW_PITCH) as usize;
        if idx < rows {
            let rect = row_rect(&list, idx);
            let shifted = [rect[0], rect[1] - scroll, rect[2], rect[3]];
            if in_rect(mouse, shifted) {
                return Click::Row(idx);
            }
        }
    }
    Click::None
}

/// The wheel target: the list rect only. The attached `UIScrollbar` is a
/// `_containerPanel` sibling (`Recalculate`, `:358-360`) with no
/// `ScrollWheel` override (`UIScrollbar.cs:103-151` overrides only
/// `DrawSelf`/`LeftMouseDown`/`LeftMouseUp`); `UIElement.ScrollWheel`
/// (`UI/UIElement.cs:542-551`) bubbles to the parent, so a notch over the
/// bar never reaches `_worldList` (`UIList.cs:109-116`).
pub fn wheel_target(screen: Vec2, mouse: Vec2, rows: usize) -> bool {
    let root = root_rect(screen);
    let panel = panel_rect(&root);
    let inner = list_container_inner(&panel);
    let attached = content_height(rows) > inner[3];
    let list = list_rect(&inner, attached);
    in_rect(mouse, list)
}

/// `ClickSecretSeed` (`:219-236`): an enabled row disables (the text
/// leaves the entered list), a disabled row enables (the text joins it).
/// The draft's `AddSeedFromSeedmenu`/`RemoveSeedFromSeedMenu` are the
/// C#'s `_creationState2` calls (`:227`/`:233`).
pub fn toggle_row(draft: &mut NewWorldDraft, row: &SeedRow) {
    if row.enabled {
        // `SecretSeed.Disable(optionValue)` (`:228`) flips the registry
        // object's `Enabled` unconditionally. The entered list keeps the raw
        // trimmed input (`_optionSeed`, `UIWorldCreation.cs:823,844`; the
        // port's `draft.secret_texts` does too, `app/mod.rs:5457`) while the
        // row's `unlock_text` is the filtered `TextThatWasUsedToUnlock`
        // (`WorldGen.cs:498-508`). `RemoveSeedFromSeedMenu`'s exact match
        // (`:229`, `world_creation.rs:304-308`) misses punctuation/non-ASCII
        // input (`'pumpkinseason!'`), so also remove every entered text that
        // resolves to the same seed id.
        // DEVIATION (deliberate, `docs/ANALYSIS.md`): the C# removes only
        // the exact filtered `TextThatWasUsedToUnlock` and leaves the raw
        // punctuation spelling in `_secretSeedTextsEntered`; the port removes
        // it too because the entered-text list is its `Enabled` state.
        draft.remove_seed_from_seed_menu(&row.unlock_text);
        draft
            .secret_texts
            .retain(|t| tr_core::seeds::check_input_for_secret_seed(t) != Some(row.id));
        // A08-0019 / `UIWorldCreationAdvancedSecretSeedsList.cs:225-229`:
        // disabling a row does NOT touch `_disabledSecretSeedTextsEntered`
        // (only the uncalled `EnableSecretSeedOptions(false)` fills it,
        // `UIWorldCreation.cs:781-787`). The greyed row survives through the
        // persistent `SeedsForInterface` tracker (`tracked`), not through
        // `disabled_secret_texts`: parking it here let the next typed seed's
        // `EnableSecretSeedOptions(true)` (`:767-780`) silently re-enable it.
    } else {
        draft.add_seed_from_seedmenu(&row.unlock_text);
        // A parked text re-enables through the same list (the C#'s
        // `SecretSeed.Enable` flips the shared registry object).
        if let Some(i) = draft
            .disabled_secret_texts
            .iter()
            .position(|t| t == &row.unlock_text)
        {
            draft.disabled_secret_texts.remove(i);
        }
    }
}

// --- Draw --------------------------------------------------------------------

/// The panel background — `new Color(33, 43, 79) * 0.8f` (`:68`).
const PANEL_BG: [u8; 4] = [26, 34, 63, 204];
/// The description highlight — `Color.LightGray * 0.7f` (`:146`).
const DESC_HIGHLIGHT: [u8; 4] = [147, 147, 147, 178];

/// `UIScrollbar.DrawSelf`'s handle tint (`UIScrollbar.cs:113-123`) for the
/// attached bar: `_isHoveringOverHandle` (`:117`) brightens the handle to
/// full white, the resting tint stays 0.85 (`:122` `Color.White *
/// ((_isDragging || _isHoveringOverHandle) ? 1f : 0.85f)`). The hover-edge
/// sound 12 (`:118-121`) is the shared front hover tick: `front_hit` reports
/// `SCROLLBAR` over the handle and `front_hit_sounds` ticks it.
fn scrollbar_handle_alpha(
    inner: &[f32; 4],
    content: f32,
    scroll: f32,
    mouse: Vec2,
    dragging: bool,
) -> f32 {
    let bar = scrollbar_rect(inner);
    let (hovering, _) = panel::scrollbar_hover_tick(bar, inner[3], content, scroll, mouse, false);
    panel::scrollbar_handle_tint(dragging, hovering)[0]
}

/// The Apply panel's `FadedMouseOut` latch (`:376-377`, `:396-409`): the
/// ctor's `new Color(63, 82, 151) * 0.7f` (`UIPanel.cs:20`,
/// `uistate::TEXT_PANEL_BG`) until the panel is hovered once, then the
/// `FadedMouseOut` restore `new Color(63, 82, 151) * 0.8f`
/// (`uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT`) for the rest of the screen
/// instance's life. C# keeps it in the `_backButton` `UITextPanel`'s
/// `BackgroundColor` field, rebuilt by each `new
/// UIWorldCreationAdvancedSecretSeedsList` open
/// (`UIWorldCreationAdvanced.cs:209`), so the state flag belongs on
/// `SecretSeedsState` (`app/flow.rs`) — the cross-file wiring half of c2587.
pub fn apply_bg(hovered_ever: &mut bool, hovered: bool) -> [u8; 4] {
    *hovered_ever = uistate::faded_after(*hovered_ever, hovered);
    uistate::faded_panel_bg(uistate::TEXT_PANEL_BG, *hovered_ever)
}

/// The row indices overlapping the clipped list viewport at `scroll`:
/// `first = floor(scroll / ROW_PITCH)`, `last` = the last row whose top
/// (`45 * k`) lies before the viewport's content bottom `scroll + height` —
/// `UIList` draws every child under the scissor clip (`:434-436`), so a
/// partially visible bottom row at a fractional scroll is still drawn
/// (c23151/c23152; the old fixed `floor((height + LIST_PADDING) / ROW_PITCH)`
/// count skipped it).
fn visible_rows(scroll: f32, height: f32) -> (usize, usize) {
    let first = (scroll / ROW_PITCH).floor().max(0.0) as usize;
    let last = ((scroll + height + LIST_PADDING) / ROW_PITCH)
        .floor()
        .max(0.0) as usize;
    (first, last)
}

/// `UIWorldCreationAdvancedSecretSeedsList.Draw` (`:431-436`, minus the
/// gamepad points and the particle systems) with the Apply panel's persisted
/// `FadedMouseOut` latch (`_backButton.BackgroundColor`, `:376-377`,
/// `:396-409`). The caller passes `SecretSeedsState`'s flag (`app/flow.rs`),
/// fresh `false` per `SecretSeedsOpen` like C#'s new UIState
/// (`UIWorldCreationAdvanced.cs:209`).
#[allow(clippy::too_many_arguments)]
pub fn draw_screen_with_faded(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    draft: &NewWorldDraft,
    tracked: &[String],
    screen: Vec2,
    scroll: f32,
    apply_hovered_ever: &mut bool,
    mouse: Vec2,
    scroll_drag: bool,
) {
    let root = root_rect(screen);
    let panel = panel_rect(&root);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, panel, color::tint(PANEL_BG));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );

    let rows = interface_rows_with_tracker(draft, tracked);
    let inner = list_container_inner(&panel);
    let content = content_height(rows.len());
    let attached = content > inner[3];
    let list = list_rect(&inner, attached);

    r.push_clip(list);
    // Cull by actual row/viewport overlap (`UIList` draws every child under
    // the scissor rect, `:434-436`): the bottom row starting before the clip
    // edge (`scroll + list[3]`) is partially visible even when `scroll` is
    // not row-aligned (c23151/c23152).
    let (first, last) = visible_rows(scroll, list[3]);
    let mut hovered_desc: Option<&SeedRow> = None;
    for idx in first..=last {
        let Some(row) = rows.get(idx) else { break };
        let rect = row_rect(&list, idx);
        let shifted = [rect[0], rect[1] - scroll, rect[2], rect[3]];
        // `UIElement.GetElementAt` (`UI/UIElement.cs:330-358`) descends into
        // a child only when it `ContainsPoint(point)` (`:336`), so a point
        // outside `_worldList`'s rect never reaches a scrolled row scrolled
        // above the list (c23153).
        let hovered = in_rect(mouse, list) && in_rect(mouse, shifted);
        if hovered {
            hovered_desc = Some(row);
        }
        draw_row(r, lookups, shifted, row, hovered);
    }
    r.pop_clip();

    if attached {
        let bar = scrollbar_rect(&inner);
        let handle_alpha = scrollbar_handle_alpha(&inner, content, scroll, mouse, scroll_drag);
        // `new UIScrollbar()` defaults to the Blue theme
        // (`UIScrollbar.cs:56-67`): `Images/UI/Scrollbar` = `ui_scrollbar_blue`.
        panel::draw_scrollbar_themed(
            r,
            lookups,
            bar,
            inner[3],
            content,
            scroll,
            false,
            lookups.ui_scrollbar_blue,
            handle_alpha,
        );
    }

    // The description panel (`AddDescriptionPanel`, `:133-162`): the
    // highlight slice + the wrapped hovered description at 0.7
    // (PaddingLeft/Right 20, PaddingTop 4, Top 2). `UIText.DrawSelf`
    // (`UIText.cs:131-155`) centres the measured block (its widest line)
    // in the padded width and rides the small font `2 * 0.7` up.
    let desc = description_rect(&panel);
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_highlight,
        desc,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(DESC_HIGHLIGHT),
    );
    let body = match hovered_desc {
        Some(row) => lang::text(&description_key(row.id)),
        None => lang::text("UI.WorldDescriptionDefault"),
    };
    // `UIText.DrawSelf` (`UIText.cs:131-155`): the wrapped body
    // (`IsWrapped = true`, `:156`) centres its whole laid-out block — the widest
    // line, `ChatManager.GetStringSize` — in the padded width and rides
    // `2 * 0.7` up. The block starts at `Top 2` + `PaddingTop 4`.
    let lines = wrap_lines(lookups, &body, 0.7, desc[2] - 40.0);
    let body_w = lines
        .iter()
        .map(|line| text::hud_text_width(r, lookups, line, 0.7))
        .fold(0.0_f32, f32::max);
    let body_x = desc[0] + 20.0 + (desc[2] - 40.0 - body_w) * 0.5;
    let mut y = desc[1] + 2.0 + 4.0 - 2.0 * 0.7;
    for line in &lines {
        // A08-0166 / `UIText.cs:156-159`: the wrapped `UIText` paints the
        // four ±1.5 px black shadow passes before the white colour pass.
        text::draw_border_string(
            r,
            lookups,
            text::BorderFont::Ui,
            body_x,
            y,
            0.7,
            &text::BORDER_STRING_SHADOW,
            [1.0; 4],
            line,
        );
        y += text::line_height(lookups) * 0.7;
    }

    // The Apply panel (`UI.Apply`, 0.65 large, the faded pair). `:396-409`:
    // `FadedMouseOver` draws `new Color(73, 94, 171)` while hovered
    // (`draw_text_panel`'s hover pair) and `FadedMouseOut` restores
    // `new Color(63, 82, 151) * 0.8f` (`apply_bg`'s latch).
    let apply = apply_rect(&root);
    let label = lang::text("UI.Apply");
    let hovered = in_rect(mouse, apply);
    let style = uistate::TextPanelStyle {
        text_scale: 0.65,
        large: true,
        padding: 12.0,
        bg: apply_bg(apply_hovered_ever, hovered),
        border: uistate::TEXT_PANEL_BORDER,
    };
    // `UITextPanel`'s large `_textSize.X` is the Death-font measure at scale 1
    // (`UITextPanel.cs:126-131`); `draw_text_panel` applies the 0.65 itself.
    let w = text::large_text_width(r, lookups, &label);
    uistate::draw_text_panel(r, lookups, apply, &style, &label, w, hovered);
}

/// One 40 px seed row (`GroupOptionButton<SecretSeed>`, `:103-118`): the
/// `PanelGrayscale` fill, the selected rim (the default
/// `InnerHighlightRim = 7`), the hovered border, the unlock text at
/// `Left 10` (`SetTextWithoutLocalization`, `:112` — `TextOriginX = 0`,
/// V-centred), and the enabled row's `IconRandomSeed` glow at the
/// top-right + (-22, 22) (`DrawGlowRing`, `:189-201` — rotation 0,
/// scale 1, centre origin).
fn draw_row(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    row: &SeedRow,
    hovered: bool,
) {
    let (fill, accent) = super::world_creation::option_button_colors(
        row.enabled,
        hovered,
        super::world_creation::OPTION_BUTTON_COLOR,
    );
    // Hover does not recolour the selected inset rim: the C# draws the rim at
    // `Lerp(color, White, 0.7) * 0.7` and the white `_borderColor` layer
    // separately (`GroupOptionButton.cs:236-240`).
    let rim = if hovered {
        super::world_creation::option_button_colors(
            row.enabled,
            false,
            super::world_creation::OPTION_BUTTON_COLOR,
        )
        .1
    } else {
        accent
    };
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(fill),
    );
    if row.enabled {
        let rim_inset = 7.0; // the ctor default (`GroupOptionButton.cs:32`)
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_highlight,
            [rect[0] + rim_inset, rect[1] + rim_inset, rect[2] - rim_inset * 2.0, rect[3] - rim_inset * 2.0],
            10.0,
            10.0,
            10.0,
            10.0,
            color::tint(rim),
        );
    }
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            [1.0; 4],
        );
    }
    // The unlock text: `UIText` scale 1, VAlign 0.5, HAlign 0.5 with
    // `Width = (-10, 1)` / `Left = 10`, TextOriginX 0 — x = row + 10 +
    // rowW*0.5 - (rowW-10)*0.5 = row + 15 (`GroupOptionButton.cs:167-186`,
    // `UIElement.cs:309,319`). The centred box is the nominal 16 px `UIText`
    // height, not the font's line spacing: `InternalSetText` pins
    // `_textSize.Y = 16 * textScale` and `MinHeight` to it
    // (`UIText.cs:187,190`), so VAlign 0.5 over the 40 px row is +12 and the
    // small-font draw lifts 2 (`UIText.cs:138`) → row + 10.
    let ty = rect[1] + (rect[3] - 16.0) * 0.5 - 2.0;
    // A08-0166 / `UIText.cs:156-159`: the row label is a `UIText`, so the
    // four ±1.5 px black shadow passes precede the colour pass.
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Ui,
        rect[0] + 15.0,
        ty,
        1.0,
        &text::BORDER_STRING_SHADOW,
        [1.0; 4],
        &row.unlock_text,
    );
    // The glow ring (`DrawGlowRing`): centre at top-right + (-22, 22).
    if row.enabled {
        if let Some(sheet) = lookups.wc_icons[1] {
            let cx = rect[0] + rect[2] - 22.0;
            let cy = rect[1] + 22.0;
            let w = sheet.width as f32;
            let h = sheet.height as f32;
            super::push_whole(r, lookups, &sheet, [cx - w * 0.5, cy - h * 0.5, w, h], [1.0; 4]);
        }
    }
}

/// The wrapped description body — the shared `UIText.IsWrapped` builder
/// (`UIWorldCreationAdvancedSecretSeedsList.cs:156`, `UIText.cs:179` →
/// `ChatManager.LayoutSnippets` → `DynamicSpriteFont.CreateWrappedText`):
/// explicit newlines are hard breaks, over-wide words hard-break (hyphenated
/// outside CJK), and CJK cultures may break between glyphs. The width is in
/// screen px, so the unscaled builder gets it divided by the 0.7 text scale
/// (`ChatManager.cs:153`); trailing empty paragraphs produce no row
/// (`ChatManager.cs:157-171`, the `reports.rs::wrap_lines` shape).
fn wrap_lines(lookups: &Lookups, text_in: &str, scale: f32, max_w: f32) -> Vec<String> {
    let wrapped = super::text_wrap::create_wrapped_text(
        lookups.ui_font.as_ref(),
        text_in,
        if scale > 0.0 { max_w / scale } else { max_w },
        crate::lang::active_culture(),
    );
    let mut lines: Vec<String> = wrapped.split('\n').map(str::to_string).collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `BuildPage`'s geometry at 1600x900, hand-derived from the C#.
    #[test]
    fn the_layout_matches_the_source_geometry() {
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        assert_eq!(root, [550.0, 202.0, 500.0, 400.0]);
        let panel = panel_rect(&root);
        assert_eq!(panel, [550.0, 202.0, 500.0, 298.0]);
        // The container outer: Left 2, Top 4, W 480, H 238, HAlign .5 →
        // x = 550 + 2 + (500-480)*0.5 = 562; inner drops 8/12.
        let inner = list_container_inner(&panel);
        assert_eq!(inner, [562.0, 214.0, 480.0, 218.0]);
        assert_eq!(list_rect(&inner, false), [562.0, 214.0, 480.0, 218.0]);
        assert_eq!(list_rect(&inner, true), [562.0, 214.0, 455.0, 218.0]);
        assert_eq!(row_rect(&list_rect(&inner, false), 1), [562.0, 259.0, 480.0, 40.0]);
        // The description: VAlign 1 of 298, H 60 → y 440; +2 → 442. The
        // highlight's 56 px height clamps to the container's 48 px inner
        // height (`UIElement.cs:35,315-316`).
        assert_eq!(description_rect(&panel), [560.0, 442.0, 480.0, 48.0]);
        assert_eq!(apply_rect(&root), [680.0, 509.0, 240.0, 50.0]);
    }

    /// The interface rows derive from the draft's lists, sorted by the
    /// unlock text (`CustomSort`, `:205-217`).
    #[test]
    fn the_rows_sort_by_unlock_text() {
        let mut draft = NewWorldDraft::new(0, 0);
        draft.add_seed_from_seedmenu("pumpkin season");
        draft.add_seed_from_seedmenu("ARACHNOPHOBIA");
        let rows = interface_rows(&draft);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].unlock_text, "ARACHNOPHOBIA");
        assert_eq!(rows[1].unlock_text, "pumpkin season");
        assert_eq!(rows[0].id, "noSpiderCaves");
        assert_eq!(rows[1].id, "halloweenGen");
        assert!(rows.iter().all(|r| r.enabled));
        // A parked text shows disabled.
        draft.enable_secret_seed_options(false);
        let rows = interface_rows(&draft);
        assert!(rows.iter().all(|r| !r.enabled));
        // `CustomSort` (`:217`): en-US `String.CompareTo` breaks a case-only
        // tie lowercase-first (the fold is equal, the old raw-ordinal
        // fallback put the uppercase spelling first).
        let mut tied = vec![
            SeedRow { id: "noSpiderCaves", unlock_text: "ARACHNOPHOBIA".into(), enabled: false },
            SeedRow { id: "noSpiderCaves", unlock_text: "arachnophobia".into(), enabled: false },
        ];
        sort_rows(&mut tied);
        assert_eq!(tied[0].unlock_text, "arachnophobia");
        assert_eq!(tied[1].unlock_text, "ARACHNOPHOBIA");
    }

    /// C0994 — the secret-seeds sort comparator no longer allocates four
    /// temporary `Vec<u8>` per comparison; the fold/upper order is unchanged.
    #[test]
    fn a5_c0994_sort_rows_compares_without_allocating_buffers() {
        let src = include_str!("secret_seeds_list.rs").replace("\r\n", "\n");
        let prod = src.split("#[cfg(test)]").next().expect("production section");
        let body = prod.split("fn sort_rows(").nth(1).expect("sort_rows");
        let body = &body[..body.find("\n}").expect("sort_rows end")];
        assert!(!body.contains("Vec<u8>"), "no per-comparison Vec buffers: {body}");
        assert!(!body.contains("collect"), "no collecting comparator keys: {body}");
        let mut rows = vec![
            SeedRow { id: "halloweenGen", unlock_text: "Pumpkin Season".into(), enabled: false },
            SeedRow { id: "noSpiderCaves", unlock_text: "ARACHNOPHOBIA".into(), enabled: false },
            SeedRow { id: "noSpiderCaves", unlock_text: "arachnophobia".into(), enabled: false },
        ];
        sort_rows(&mut rows);
        assert_eq!(
            rows.iter().map(|r| r.unlock_text.as_str()).collect::<Vec<_>>(),
            vec!["arachnophobia", "ARACHNOPHOBIA", "Pumpkin Season"]
        );
    }

    /// The tracker widens the row set (`SecretSeedsTracker.cs:21-40`): a seed
    /// unlocked in an earlier session keeps its row, disabled until this
    /// draft enables it.
    #[test]
    fn the_tracker_widens_the_row_set() {
        let mut draft = NewWorldDraft::new(0, 0);
        draft.add_seed_from_seedmenu("pumpkin season");
        let tracked = vec!["pumpkinseason".to_string(), "ARACHNOPHOBIA".to_string()];
        let rows = interface_rows_with_tracker(&draft, &tracked);
        assert_eq!(rows.len(), 2);
        // Case-folded primary: arachnophobia before Pumpkin Season.
        assert_eq!(rows[0].id, "noSpiderCaves");
        assert!(!rows[0].enabled);
        assert_eq!(rows[1].id, "halloweenGen");
        assert!(rows[1].enabled);
        assert_eq!(rows[1].unlock_text, "pumpkin season");
        // Without a tracker the set stays the draft's (`interface_rows`).
        assert_eq!(interface_rows(&draft).len(), 1);
    }

    /// `ClickSecretSeed` (`:219-236`): an enabled row's text leaves the
    /// entered list and the row stays greyed via the `SeedsForInterface`
    /// tracker; a disabled row's text rejoins the entered list.
    #[test]
    fn the_row_toggle_moves_the_text() {
        let mut draft = NewWorldDraft::new(0, 0);
        draft.add_seed_from_seedmenu("pumpkinseason");
        let tracked = vec!["pumpkinseason".to_string()];
        let rows = interface_rows_with_tracker(&draft, &tracked);
        toggle_row(&mut draft, &rows[0]);
        assert!(!draft.has_entered_special_seed());
        let rows = interface_rows_with_tracker(&draft, &tracked);
        // The C# leaves the row in the list and only greys it
        // (`UIWorldCreationAdvancedSecretSeedsList.cs:223-227`): the source
        // is the persistent `SeedsForInterface` tracker, so the row stays
        // visible (disabled) instead of disappearing.
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].unlock_text, "pumpkinseason");
        assert!(!rows[0].enabled);
        // Re-enable through the greyed row.
        toggle_row(&mut draft, &rows[0]);
        assert!(draft.has_entered_special_seed());
        assert_eq!(draft.secret_texts, ["pumpkinseason"]);
    }

    /// A08-0019 / `UIWorldCreation.cs:767-786` +
    /// `UIWorldCreationAdvancedSecretSeedsList.cs:225-229`: disabling a row
    /// must not park its text in `disabled_secret_texts` — in 1.4.6.2
    /// `_disabledSecretSeedTextsEntered` is only written by the uncalled
    /// `EnableSecretSeedOptions(false)`, so it stays empty. The row survives
    /// through the tracker, and typing another secret seed's
    /// `EnableSecretSeedOptions(true)` must not re-enable the disabled one.
    #[test]
    fn a08_0019_disabling_a_row_does_not_park_or_re_enable_the_seed() {
        let mut draft = NewWorldDraft::new(0, 0);
        draft.add_seed_from_seedmenu("pumpkinseason");
        let tracked = vec!["pumpkinseason".to_string()];
        let rows = interface_rows_with_tracker(&draft, &tracked);
        toggle_row(&mut draft, &rows[0]);
        assert!(!draft.has_entered_special_seed());
        assert!(draft.disabled_secret_texts.is_empty());
        assert!(!draft.has_disabled_secret_seed());
        // The list still draws the row greyed out through the tracker.
        let rows = interface_rows_with_tracker(&draft, &tracked);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].enabled);
        // Typing another secret seed (`OnFinishedSettingSeed`: push +
        // `EnableSecretSeedOptions(true)`, `UIWorldCreation.cs:840-846`)
        // leaves the disabled seed off.
        draft.add_seed_from_seedmenu("arachnophobia");
        draft.enable_secret_seed_options(true);
        assert_eq!(draft.secret_texts, ["arachnophobia"]);
        assert!(draft.disabled_secret_texts.is_empty());
        let rows = interface_rows_with_tracker(&draft, &tracked);
        assert_eq!(rows.len(), 2);
        let pumpkin = rows.iter().find(|r| r.id == "halloweenGen").expect("row");
        assert!(!pumpkin.enabled, "the disabled seed stays disabled");
        let spider = rows.iter().find(|r| r.id == "noSpiderCaves").expect("row");
        assert!(spider.enabled);
    }

    /// The click table: rows through the 40+5 lattice, Apply below.
    #[test]
    fn the_click_table_routes_rows_and_apply() {
        let screen = Vec2::new(1600.0, 900.0);
        // Row 0: y 214..254; row 1: 259..299.
        assert_eq!(click_at(screen, Vec2::new(700.0, 230.0), 2, 0.0, false), Click::Row(0));
        assert_eq!(click_at(screen, Vec2::new(700.0, 270.0), 2, 0.0, false), Click::Row(1));
        assert_eq!(click_at(screen, Vec2::new(700.0, 270.0), 1, 0.0, false), Click::None);
        assert_eq!(click_at(screen, Vec2::new(800.0, 520.0), 2, 0.0, false), Click::Apply);
        // Scrolled 45: row 1 lands at 214..254.
        assert_eq!(click_at(screen, Vec2::new(700.0, 230.0), 2, 45.0, false), Click::Row(1));
    }

    /// The content height and the attach rule.
    #[test]
    fn the_content_lattice_and_attach() {
        assert_eq!(content_height(0), 0.0);
        assert_eq!(content_height(1), 40.0);
        assert_eq!(content_height(6), 270.0);
        // 6 rows (270) overflow the 218 inner → the bar attaches.
        assert!(content_height(6) > 218.0);
        assert!(content_height(4) < 218.0);
    }

    /// `UIScrollbar.DrawSelf` (`UIScrollbar.cs:113-123`): the attached
    /// handle is full white while hovered and the resting 0.85 otherwise,
    /// and its rect travels with the view (`GetHandleRectangle`).
    #[test]
    fn the_attached_scrollbar_handle_brightens_on_hover() {
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        let panel = panel_rect(&root);
        let inner = list_container_inner(&panel);
        let content = content_height(6);
        // Handle at scroll 0: [1022, 216, 20, 174] — y 250 is on it.
        let idle = panel::scrollbar_handle_tint(false, false)[0];
        let lit = panel::scrollbar_handle_tint(false, true)[0];
        assert_ne!(idle, lit);
        assert_eq!(
            scrollbar_handle_alpha(&inner, content, 0.0, Vec2::new(1030.0, 250.0), false),
            lit,
            "hovering the handle brightens it"
        );
        assert_eq!(
            scrollbar_handle_alpha(&inner, content, 0.0, Vec2::new(700.0, 250.0), false),
            idle,
            "a point over the list leaves the handle at rest"
        );
        // Scrolled to the bottom (52 px): the handle moves down to y 256..430,
        // so the old top position is off-handle and the new one is lit.
        let bar = scrollbar_rect(&inner);
        let handle = panel::scrollbar_handle_at(bar, inner[3], content, 52.0);
        let mid = Vec2::new(bar[0] + 5.0, handle[1] + handle[3] * 0.5);
        assert_eq!(scrollbar_handle_alpha(&inner, content, 52.0, mid, false), lit);
        assert_eq!(
            scrollbar_handle_alpha(&inner, content, 52.0, Vec2::new(1030.0, 250.0), false),
            idle
        );
        // `_isDragging` (`UIScrollbar.cs:122`): full white with the pointer off
        // the handle while the bar is being dragged.
        assert_eq!(
            scrollbar_handle_alpha(&inner, content, 0.0, Vec2::new(700.0, 250.0), true),
            lit
        );
    }

    /// c2584 (`a02-090`): the attached `UIScrollbar` is a `_containerPanel`
    /// sibling (`UIWorldCreationAdvancedSecretSeedsList.cs:358-360`) with no
    /// `ScrollWheel` override (`UIScrollbar.cs:103-151`); a notch over it
    /// bubbles to the container (`UI/UIElement.cs:542-551`), never to
    /// `_worldList` (`UIList.cs:109-116`), so only the list rect is a wheel
    /// target.
    #[test]
    fn the_wheel_targets_the_list_but_not_the_attached_scrollbar() {
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        let panel = panel_rect(&root);
        let inner = list_container_inner(&panel);
        // 6 rows (270 px) attach the bar: list x 562..1017, bar x 1022..1042.
        let list = list_rect(&inner, true);
        assert_eq!(list, [562.0, 214.0, 455.0, 218.0]);
        assert_eq!(scrollbar_rect(&inner), [1022.0, 214.0, 20.0, 218.0]);
        assert!(wheel_target(screen, Vec2::new(700.0, 250.0), 6));
        assert!(wheel_target(screen, Vec2::new(1010.0, 250.0), 6));
        assert!(!wheel_target(screen, Vec2::new(1030.0, 250.0), 6));
        assert!(!wheel_target(screen, Vec2::new(700.0, 500.0), 6));
        // No bar detached: the full-width list still scrolls.
        assert!(wheel_target(screen, Vec2::new(1030.0, 250.0), 1));
    }

    /// c2584 (`a02-092`): the row's `unlock_text` is the filtered
    /// `TextThatWasUsedToUnlock` (`WorldGen.cs:498-508`) while the draft
    /// keeps the raw trimmed input (`UIWorldCreation.cs:823,844`); disabling
    /// resolves the seed id like `SecretSeed.Disable(optionValue)`
    /// (`UIWorldCreationAdvancedSecretSeedsList.cs:228`), so punctuation
    /// input (`'pumpkinseason!'`) disables too.
    /// DEVIATION test (not 1:1 C# parity, `docs/ANALYSIS.md`): C#'s
    /// `RemoveSeedFromSeedMenu` is an exact `List.Remove` of the filtered
    /// text and leaves the raw `'pumpkinseason!'` in `_secretSeedTextsEntered`;
    /// the port drops every text resolving to the seed id (the entered list
    /// is its `Enabled` state), so the disable sticks.
    #[test]
    fn disabling_a_row_with_filtered_punctuation_works() {
        let mut draft = NewWorldDraft::new(0, 0);
        draft.add_seed_from_seedmenu("pumpkinseason!");
        let tracked = vec!["pumpkinseason".to_string()];
        let rows = interface_rows_with_tracker(&draft, &tracked);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "halloweenGen");
        assert_eq!(rows[0].unlock_text, "pumpkinseason");
        assert!(rows[0].enabled);
        toggle_row(&mut draft, &rows[0]);
        assert!(!draft.has_entered_special_seed());
        let rows = interface_rows_with_tracker(&draft, &tracked);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].unlock_text, "pumpkinseason");
        assert!(!rows[0].enabled);
        // Re-enabling adds the canonical filtered text.
        toggle_row(&mut draft, &rows[0]);
        assert!(draft.has_entered_special_seed());
        assert_eq!(draft.secret_texts, ["pumpkinseason"]);
    }

    /// c23151/c23152: the cull window keeps the bottom row that overlaps the
    /// 218 px list clip rect at a non-row-aligned scroll.
    #[test]
    fn the_visible_row_window_keeps_the_partial_bottom_row() {
        // Aligned at 0: rows 0..=4 (row 4 spans 180..220 within 0..218).
        assert_eq!(visible_rows(0.0, 218.0), (0, 4));
        // scroll 40: window [40, 258]; row 5 spans 225..265 → visible.
        assert_eq!(visible_rows(40.0, 218.0), (0, 5));
        // scroll 44: row 5 spans 225..265 vs [44, 262] → visible.
        assert_eq!(visible_rows(44.0, 218.0), (0, 5));
        // scroll 270 (6 rows bottom): the window walks to rows 6..=10.
        assert_eq!(visible_rows(270.0, 218.0), (6, 10));
    }

    /// c2587 (`a02-091`): the Apply panel's `FadedMouseOut` restores
    /// `new Color(63, 82, 151) * 0.8f` (`:406`) after the first hover, and
    /// the ctor `*0.7` (`UIPanel.cs:20`) never returns for that state; a
    /// fresh open starts at 0.7 again (`UIWorldCreationAdvanced.cs:209`).
    #[test]
    fn the_apply_panel_latches_the_post_hover_out_background() {
        let mut latch = false;
        assert_eq!(apply_bg(&mut latch, false), uistate::TEXT_PANEL_BG);
        assert_eq!(
            apply_bg(&mut latch, true),
            uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT,
            "the hover frame carries the restore bg; draw_text_panel paints \
             the `:399` hover pair over it"
        );
        assert_eq!(apply_bg(&mut latch, false), [50, 65, 120, 204]);
        assert_eq!(
            apply_bg(&mut latch, false),
            uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT
        );
        let mut fresh = false;
        assert_eq!(apply_bg(&mut fresh, false), uistate::TEXT_PANEL_BG);
        assert_ne!(
            uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT,
            uistate::TEXT_PANEL_BG
        );
    }

    /// A08-0166 / `UIText.cs:156-159`: the row label
    /// (`UIWorldCreationAdvancedSecretSeedsList.cs:112`) and the wrapped
    /// description body (`:148`) are `UIText`s, so both paint the four ±1.5 px
    /// black shadow passes before the white colour pass — not a bare `hud_text`.
    #[test]
    fn a08_0166_secret_seed_texts_draw_with_ui_text_shadow() {
        let src = include_str!("secret_seeds_list.rs").replace("\r\n", "\n");
        let prod = src
            .split("#[cfg(test)]")
            .next()
            .expect("production section before tests");
        assert!(
            !prod.contains("text::hud_text(r,"),
            "UIText lines must not use the bare colour pass"
        );
        assert_eq!(
            prod.matches("text::draw_border_string(").count(),
            2,
            "row unlock text + description body"
        );
        let draw_row = prod
            .split("fn draw_row(")
            .nth(1)
            .expect("draw_row function");
        assert!(draw_row.contains("text::draw_border_string("));
        assert!(draw_row.contains("&text::BORDER_STRING_SHADOW"));
        assert!(draw_row.contains("text::BorderFont::Ui"));
        assert!(draw_row.contains("&row.unlock_text"));
        let desc_loop = prod
            .split("for line in &lines {")
            .nth(1)
            .expect("description line loop");
        let desc_loop =
            &desc_loop[..desc_loop.find("y += text::line_height").expect("row advance")];
        assert!(desc_loop.contains("text::draw_border_string("));
        assert!(desc_loop.contains("&text::BORDER_STRING_SHADOW"));
        assert!(desc_loop.contains("text::BorderFont::Ui"));
    }

    /// C0537 — the description wraps through the shared
    /// `text_wrap::create_wrapped_text` port (`UIText.IsWrapped`), not the old
    /// `split_whitespace` loop: explicit newlines survive, an over-wide word
    /// hard-breaks, and the width is the 440 px limit divided by the 0.7 text
    /// scale (`ChatManager.cs:153`, `DynamicSpriteFont.cs:326`).
    #[test]
    fn a5_c0537_description_wraps_like_ui_text() {
        use crate::assets::{FontGlyph, UiFont};
        let mut font = UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            font.glyphs.insert(
                c,
                FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        let mut lookups = Lookups::default();
        lookups.ui_font = Some(font);
        // Explicit newlines stay hard breaks; trailing empty rows are dropped
        // like `ChatManager.LayoutSnippets` (`:157-171`).
        assert_eq!(
            wrap_lines(&lookups, "one\ntwo\n", 0.7, 440.0),
            vec!["one".to_string(), "two".to_string()]
        );
        assert!(wrap_lines(&lookups, "", 0.7, 440.0).is_empty());
        assert!(wrap_lines(&lookups, "\n\n", 0.7, 440.0).is_empty());
        // A single over-wide word (no spaces) hard-breaks: the old
        // split_whitespace loop kept it as one overflowing line.
        let long = "a".repeat(200);
        let rows = wrap_lines(&lookups, &long, 0.7, 440.0);
        assert!(rows.len() >= 3, "the long word hard-breaks: {}", rows.len());
        let unscaled_limit = 440.0 / 0.7;
        assert!(rows.iter().all(|line| {
            crate::ui::text_wrap::measure_string(lookups.ui_font.as_ref(), line).0
                <= unscaled_limit
        }));
        // The builder receives the width divided by the text scale: 70 glyphs
        // (560 px) fit one 0.7 row (limit 628.57) but wrap at scale 1.0 (440).
        let text = "a".repeat(70);
        assert_eq!(wrap_lines(&lookups, &text, 0.7, 440.0).len(), 1);
        assert!(wrap_lines(&lookups, &text, 1.0, 440.0).len() > 1);
    }
}
