//! The reports page (`UIReportsPage`,
//! `GameContent/UI/States/UIReportsPage.cs:16-248`) — W4-d85 row 10. The
//! Workshop issue-log screen `Main.OpenReportsMenu` opens
//! (`Main.cs:53796-53807`): the 0.8-wide container (MaxWidth 500 /
//! MinWidth 300) at Top 230, the `(33,43,79)*0.8` panel, the 28 px
//! "Reports Page" header, the highlighted log area with the wrapped
//! report rows + dividers (ListPadding 40), the scrollbar that attaches
//! only when the content overflows (`Recalculate`, `:190-208`) and
//! `GoToBottom` (`:125`) runs after `SetScrollbar` (`:124`) on the laid-out
//! detached list (`Append`, `:117`), opening the page at the bottom — and the
//! fat Back panel.
//!
//! The reporters (`IProvideReports.GetReports`) are `Main.IssueReporter`
//! (the [`GeneralIssueReporter`] below — the only non-Steam producer is
//! the resource-pack music failure, `LegacyAudioSystem.cs:114-119`) +
//! the Steam Workshop reporter (`SocialAPI.Workshop != null` only). The
//! port has no resource-pack pipeline, so the log is empty and the
//! `Workshop.ReportLogsInitialMessage` row draws (`PopulateLogs`'s empty
//! arm, `:147-160`) — the exact vanilla state with no packs and no Steam
//! (docs/research/112-doc-sweep-screens.md §3). **The page has no report
//! SUBMIT**: `UIReportsPage` is a read-only log viewer; the only "send"
//! in the C# is the SteamUGC publish (`WorkshopHelper.cs:247-318`,
//! `CreateItem`/`SubmitItemUpdate`), Steam-only and out of scope (§38).
//! The screen is reachable through `TR_UI=reports` (the port's preset;
//! the vanilla entries are the Workshop hub's Reports button,
//! `UIWorkshopHub.cs:295-300`, and the issue indicator's click,
//! `IssueReportsIndicator.cs:64-68`).

use std::sync::atomic::{AtomicU64, Ordering};

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::text;
use super::uistate::{self, Style};
use super::{color, in_rect, panel};
use crate::assets::Lookups;
use crate::lang;

/// One `IssueReport` (`DataStructures/IssueReport.cs:5-16`) — the text
/// plus the sort key (`timeReported`). The C# key is `DateTime.Now`; the
/// port uses a process-global monotonic creation counter, which preserves
/// the same relative order across every reporter without a wall clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub text: String,
    /// `timeReported` (`IssueReport.cs:11`) - the global creation sequence.
    pub time_reported: u64,
}

/// The shared creation clock behind [`Report::time_reported`]. Every
/// reporter (general + Workshop) allocates from it, so `PopulateLogs`'
/// `orderby report.timeReported` (`UIReportsPage.cs:145-147`) interleaves
/// the two logs exactly as they were produced.
static NEXT_REPORT_SEQ: AtomicU64 = AtomicU64::new(0);

impl Report {
    /// `new IssueReport(text)` (`IssueReport.cs:9-15`): stamps `timeReported`.
    pub fn new(text: String) -> Self {
        Self {
            text,
            time_reported: NEXT_REPORT_SEQ.fetch_add(1, Ordering::Relaxed),
        }
    }
}

/// `GeneralIssueReporter` (`DataStructures/GeneralIssueReporter.cs:5-18`)
/// — `Main.IssueReporter` (`Main.cs:2351`, created `:11135`): an unbounded
/// append log. The only non-Steam producer is the resource-pack music
/// replacement failure (`LegacyAudioSystem.FindReplacementTrack`'s catch,
/// `LegacyAudioSystem.cs:114-119` — "A resource pack failed to load
/// {assetPath}!"); the port has no resource-pack pipeline, so the log
/// stays empty exactly as vanilla with no packs installed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeneralIssueReporter {
    reports: Vec<Report>,
}

impl GeneralIssueReporter {
    /// `AddReport` (`:9-12`) — `new IssueReport(text)` appends.
    pub fn add_report(&mut self, text: String) {
        self.reports.push(Report::new(text));
    }

    /// `GetReports` (`:14-17`) — the live list.
    pub fn get_reports(&self) -> &[Report] {
        &self.reports
    }
}

/// `WorkshopIssueReporter._maxReports` (`Social/Base/WorkshopIssueReporter.
/// cs:10`) — the Steam reporter's 1000-entry ring: `AddReport` appends then
/// drops from the front while over the cap (`:18-26`). Steam-only
/// (`SocialAPI.Workshop != null`, `Main.cs:53800-53803`); the port's
/// `Workshop == null` state never constructs one — the shape is pinned
/// here for the census.
pub const WORKSHOP_MAX_REPORTS: usize = 1000;

/// The Workshop reporter's capped append (`AddReport`, `:18-26`) over a
/// caller-owned log — the ring rule without the Steam events.
pub fn workshop_add_report(reports: &mut Vec<Report>, text: String) {
    reports.push(Report::new(text));
    while reports.len() > WORKSHOP_MAX_REPORTS {
        reports.remove(0);
    }
}

/// `Main.OpenReportsMenu`'s reporter merge (`Main.cs:53796-53807`):
/// `Main.IssueReporter` first, then `SocialAPI.Workshop.IssueReporter`
/// when Steam is live; `PopulateLogs` then orders the merged rows by
/// `timeReported` (an interleaved global order, `UIReportsPage.cs:145-147`).
pub fn merged_reports(general: &[Report], workshop: Option<&[Report]>) -> Vec<Report> {
    let mut out = general.to_vec();
    if let Some(w) = workshop {
        out.extend_from_slice(w);
    }
    out.sort_by_key(|r| r.time_reported);
    out
}

// `PopulateLogs` (`UIReportsPage.cs:143-188`) orders by `timeReported`; the
// merge applies it once at open (`merged_reports`, `Main.cs:53796-53807`),
// so the draw reads `ReportsState.reports` directly instead of re-sorting
// every frame.

/// `ListPadding = 40f` (`UIReportsPage.cs:112`).
pub const LIST_PADDING: f32 = 40.0;

// --- Geometry (`BuildPage`, `UIReportsPage.cs:48-136`) ------------------------

/// The outer container: `Width (0, 0.8)`, `MaxWidth 500`, `MinWidth 300`,
/// `Top 230`, `Height (-230, 1)`, `HAlign 0.5` (`:51-57`).
pub fn container_rect(screen: Vec2) -> [f32; 4] {
    uistate::resolve(
        [0.0, 0.0, screen.x, screen.y],
        Style::px(0.0),
        Style::px(230.0),
        Style::new(0.0, 0.8),
        Style::new(-230.0, 1.0),
        0.5,
        0.0,
        300.0,
        0.0,
        500.0,
        [0.0; 4],
    )
}

/// The `UIPanel`: `Width (0, 1)`, `Height (-110, 1)` (`:59-63`).
pub fn panel_rect(container: &[f32; 4]) -> [f32; 4] {
    [container[0], container[1], container[2], container[3] - 110.0]
}

/// The header strip: `Width (0, 1)`, `Height 28` (`:70-76`), inside the
/// panel's 12 px padding.
pub fn header_rect(panel: &[f32; 4]) -> [f32; 4] {
    let inner = uistate::inner(*panel, [12.0; 4]);
    [inner[0], inner[1], inner[2], 28.0]
}

/// The log container: `HAlign 0.5, VAlign 1, Width (0, 1),
/// Height (-40, 1), Top -2` (`:81-90`), inside the panel's inner rect.
pub fn log_rect(panel: &[f32; 4]) -> [f32; 4] {
    let inner = uistate::inner(*panel, [12.0; 4]);
    [inner[0], inner[1] + 40.0 - 2.0, inner[2], inner[3] - 40.0]
}

/// The `UIList` inside the log area: `HAlign 0.5`, `Width (-10, 1)` when
/// the scrollbar is detached, `(-25, 1)` when attached (`BuildPage`,
/// `:104-112`; `Recalculate`, `:194`/`:200`), `Height (0, 1)`,
/// `PaddingRight 20`. The list centres inside the log (`UIElement.cs:319`):
/// x = log.x + 5 detached, log.x + 12.5 attached, and the full log width
/// after an attached→detached transition (`Recalculate`, `:194-199` sets
/// `(0, 1)`; nothing restores the ctor `(-10, 1)`). `list_rect` is the
/// never-attached form; [`list_rect_latched`] carries the sticky
/// `_isScrollbarAttached` latch (c1191).
pub fn list_rect(log: &[f32; 4], scrollbar_attached: bool) -> [f32; 4] {
    list_rect_latched(log, scrollbar_attached, false)
}

/// [`list_rect`] with `UIReportsPage`'s sticky attach latch: attached
/// `(-25, 1)` (`:204`), detached after a previous attach `(0, 1)` (`:198`),
/// and the ctor `(-10, 1)` (`:108`) only before the first attach.
pub fn list_rect_latched(
    log: &[f32; 4],
    scrollbar_attached: bool,
    ever_attached: bool,
) -> [f32; 4] {
    let shrink = if scrollbar_attached {
        25.0
    } else if ever_attached {
        0.0
    } else {
        10.0
    };
    [log[0] + shrink * 0.5, log[1], log[2] - shrink, log[3]]
}

/// One report `UIText`'s wrap width: the list's inner width (`PaddingRight
/// 20`, `:110`) less the item's own `Width (-10, 1)` (`:163-172`) —
/// `UIText.cs:179` wraps at `GetInnerDimensions().Width`.
pub fn report_wrap_w(list: &[f32; 4]) -> f32 {
    list[2] - 30.0
}

/// The empty-log message's wrap width: `Width (0, 1)` of the list inner
/// (`:147-160`), so only the 20 px `PaddingRight` narrows it.
pub fn empty_wrap_w(list: &[f32; 4]) -> f32 {
    list[2] - 20.0
}

/// The attached scrollbar: `Height (0, 1)`, `HAlign 1` of the log
/// container (`:119-122`), width 20.
pub fn scrollbar_rect(log: &[f32; 4]) -> [f32; 4] {
    [log[0] + log[2] - 20.0, log[1], 20.0, log[3]]
}

/// The Back panel: `Width (-10, 0.5)`, `Height 50`, `VAlign 1`,
/// `HAlign 0.5`, `Top -45` (`:126-131`).
pub fn back_rect(container: &[f32; 4]) -> [f32; 4] {
    let w = container[2] * 0.5 - 10.0;
    [
        container[0] + container[2] * 0.5 - w * 0.5,
        container[1] + container[3] - 45.0 - 50.0,
        w,
        50.0,
    ]
}

/// One report row's height: the wrapped `UIText` at scale 1 with
/// `WrappedTextBottomPadding = 0` (`:163-172`) — the line count times the
/// Mouse font's line spacing (`UIText.InternalSetText`, `UIText.cs:
/// 179-184`), plus the divider child's own height (the `UIImage`'s
/// `Height = asset.Height()`, `:176-183` — `UI/Divider` is 4 px tall).
/// The row's `MinHeight` is the text height (`UIText.cs:190`); the
/// divider appends BELOW the text inside the same element (its `VAlign
/// 1` rides the text's own height, so the row's outer height is
/// `max(textH, dividerH)` = textH for any non-empty wrap).
pub fn row_height(lines: usize, lookups: &Lookups) -> f32 {
    // `ChatManager.LayoutSnippets` yields no snippet for an empty or
    // newline-only text (`ChatManager.cs:153-163`), so `GetStringSize` is
    // (0, 0) and the row height is 0 (c23015).
    (lines as f32) * text::line_height(lookups)
}

/// The list content height (`UIList.RecalculateChildren`,
/// `UIList.cs:118-130`): the leading empty `UIElement` (0 px, `:114`),
/// each row + 40 padding, the trailing empty element (`:186-187`) — with the
/// single-item special case dropping the padding. The empty log's
/// initial-message row counts as one item between the two empties.
pub fn content_height(row_heights: &[f32]) -> f32 {
    // items = [empty(0)] + rows + [empty(0)]; N = rows + 2, never 1. The
    // shared `UIList.RecalculateChildren` port (`uistate.rs:278-285`) owns
    // the per-item padding and the `Count == 1` drop, so the two screens
    // cannot drift.
    let items: Vec<f32> = std::iter::once(0.0)
        .chain(row_heights.iter().copied())
        .chain(std::iter::once(0.0))
        .collect();
    uistate::list_total_height(&items, LIST_PADDING)
}

/// `UIScrollbar.GoToBottom` (`UIScrollbar.cs:51-54`): `ViewPosition =
/// _maxViewSize - _viewSize` (the setter clamps to `[0, max - view]`,
/// `:45`). At the open `BuildPage` has already laid the list out
/// (`Append`, `UIReportsPage.cs:117`) before `SetScrollbar` (`:124`), so
/// `SetView` has real sizes and the page opens at the bottom (A08-0053).
pub fn go_to_bottom(view_h: f32, content_h: f32) -> f32 {
    (content_h - view_h).max(0.0)
}

/// Whether the scrollbar attaches (`Recalculate`'s `CanScroll` arm,
/// `:190-208` — `UIScrollbar.CanScroll` is `maxView != view`).
pub fn scrollbar_attaches(view_h: f32, content_h: f32) -> bool {
    // `UIScrollbar.SetView` (`:74`) clamps the view into `[0, maxViewSize]`
    // before `CanScroll` (`:49`) compares it with the max: a short log
    // (content < view) pins the view to the content, so the bar detaches.
    let view = view_h.clamp(0.0, content_h);
    content_h != view
}

/// The wrapped log's attach state and content height with
/// `UIReportsPage.Recalculate`'s two passes: the initial detached `UIList`
/// (`Width (-10, 1)`, `:104-112`) decides whether the bar attaches; once
/// it does, the C# re-lays the list out at `(-25, 1)` (`:194`/`:200`) and
/// the narrower `UIText` can grow a line, so the content is re-measured at
/// the attached width (`UIList.cs:118-130`). Renderer-free — the draw, the
/// wheel and `open_reports` share one answer.
pub(crate) fn log_content(log: &[f32; 4], rows: &[&Report], lookups: &Lookups) -> (bool, f32) {
    let (attached, content, _) = log_content_latched(log, rows, lookups, false);
    (attached, content)
}

/// [`log_content`] with the sticky attach latch (c1191) and the first
/// (detached-width) pass returned alongside: `(attached, settled_content,
/// detached_content)`. The C# `GoToBottom` (`UIReportsPage.cs:125`) runs on
/// the `SetScrollbar` view/max of that detached layout (`:117`/`:124`), so
/// `open_reports` sets the initial `ReportsState::scroll` from
/// `detached_content` (`go_to_bottom(log[3], detached_content)`, A08-0053);
/// the attached pass (`Recalculate`, `:190-208`) only re-clamps it.
pub(crate) fn log_content_latched(
    log: &[f32; 4],
    rows: &[&Report],
    lookups: &Lookups,
    ever_attached: bool,
) -> (bool, f32, f32) {
    let measure = |list: [f32; 4]| -> f32 {
        if rows.is_empty() {
            let lines = wrap_line_count(
                &lang::text("Workshop.ReportLogsInitialMessage"),
                empty_wrap_w(&list),
                lookups,
            );
            content_height(&[row_height(lines, lookups)])
        } else {
            let heights: Vec<f32> = rows
                .iter()
                .map(|rep| {
                    let lines = wrap_line_count(&rep.text, report_wrap_w(&list), lookups);
                    row_height(lines, lookups)
                })
                .collect();
            content_height(&heights)
        }
    };
    let detached = measure(list_rect_latched(log, false, ever_attached));
    if scrollbar_attaches(log[3], detached) {
        (true, measure(list_rect(log, true)), detached)
    } else {
        (false, detached, detached)
    }
}

// --- The issue indicator (`IssueReportsIndicator.cs:10-80`) ------------------
//
// The consumer-side half of the reporter pipeline (W4-d85 FINAL): the
// menu-tail button `Main.DrawMenu` draws (`Main.cs:53272`, right before
// `DrawCursor`) that opens this page. `AttemptLettingPlayerKnow` (`:20-25`)
// is called by the resource-pack music failure (`LegacyAudioSystem.cs:118`)
// and the Steam Workshop reporter's notify event
// (`WorkshopSocialModule.cs:42-46`); with neither pipeline the port's
// indicator never shows — the exact vanilla state on a pack-free, no-Steam
// install. The state machine is ported so a future producer (or a test)
// drives the same slide-in / hover / click-to-open flow.

/// `IssueReportsIndicator` (`IssueReportsIndicator.cs:12-18`) — the two
/// private fields; the two `Asset<Texture2D>` requests (`Setup`, `:39-43`)
/// resolve through the atlas Lookups instead.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IssueIndicator {
    /// `_displayUpPercent` (`:12`) — the slide-in/out accumulator.
    pub display_up_percent: f32,
    /// `_shouldBeShowing` (`:14`).
    pub should_be_showing: bool,
}

impl IssueIndicator {
    /// `AttemptLettingPlayerKnow` (`:20-25`): `Setup()` + the show latch.
    /// The `SoundEngine.PlaySound(SoundID.DD2_ExplosiveTrapExplode)` cue is
    /// the caller's (`App::issue_report_notify` — the audio system lives on
    /// the App, not here).
    pub fn attempt_letting_player_know(&mut self) {
        self.should_be_showing = true;
    }

    /// `Hide` (`:27-31`): the latch clears AND the percent snaps to 0 (no
    /// slide-out when explicitly hidden — the Workshop hub's Logs button
    /// and the indicator's own click call this).
    pub fn hide(&mut self) {
        self.should_be_showing = false;
        self.display_up_percent = 0.0;
    }

    /// `Draw`'s first two lines (`:47-48`): the percent walks ±1 per DRAWN
    /// frame (`shouldBeShowing.ToDirectionInt()` — +1 showing, −1 hiding,
    /// `Utils.cs:2010-2017`), clamped 0..1. Returns whether the button draws
    /// this frame (`:49-52`'s zero early-out).
    pub fn tick_draw(&mut self) -> bool {
        let dir = if self.should_be_showing { 1.0 } else { -1.0 };
        self.display_up_percent = (self.display_up_percent + dir).clamp(0.0, 1.0);
        self.display_up_percent != 0.0
    }
}

/// The button's centre (`Draw`, `:54-55`): `ScreenSize + (40, -80)` lerped
/// to `+ (-80, 0)` by the display percent — parked 40 px off the right edge,
/// slid in to `screenWidth - 40, screenHeight - 80`.
pub fn indicator_center(screen: Vec2, percent: f32) -> Vec2 {
    let parked = screen + Vec2::new(40.0, -80.0);
    parked.lerp(parked + Vec2::new(-80.0, 0.0), percent)
}

/// The hover/click box (`Draw`, `:59`): `Utils.CenteredRectangle(center,
/// size)` (`Utils.cs:947-950`) — the int-truncated top-left, the size as-is.
/// `ContainsPoint` is `Rectangle.Contains` on the truncated mouse point
/// (`Main.MouseScreen.ToPoint()`).
pub fn indicator_hit(center: Vec2, size: Vec2, mouse: Vec2) -> bool {
    let x = (center.x - size.x * 0.5) as i32;
    let y = (center.y - size.y * 0.5) as i32;
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    mx >= x && mx < x + size.x as i32 && my >= y && my < y + size.y as i32
}

/// `Draw` (`:45-79`): the button at the lerped centre (origin = half the
/// frame, scale 1, white), the outline over it while hovered, and the
/// `UI.IssueReporterHasThingsToShow` mouse text (`:62-63`). The click arm
/// (`:64-68` — `OpenUI` + `Hide`) is the App's (`issue_indicator_click`):
/// this draw only reports the hover. Returns the hover flag.
pub fn draw_indicator(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    percent: f32,
    mouse: Vec2,
    pulse: super::UiPulse,
) -> bool {
    let Some(sheet) = lookups.ui_issue_button else {
        return false;
    };
    let size = Vec2::new(sheet.width as f32, sheet.height as f32);
    let center = indicator_center(screen, percent);
    let hovered = indicator_hit(center, size, mouse);
    super::push_whole(
        r,
        lookups,
        &sheet,
        [center.x - size.x * 0.5, center.y - size.y * 0.5, size.x, size.y],
        [1.0; 4],
    );
    if hovered {
        if let Some(outline) = lookups.ui_issue_button_outline {
            let os = Vec2::new(outline.width as f32, outline.height as f32);
            super::push_whole(
                r,
                lookups,
                &outline,
                [center.x - os.x * 0.5, center.y - os.y * 0.5, os.x, os.y],
                [1.0; 4],
            );
        }
        super::tooltip::draw_mouse_text(
            r,
            lookups,
            mouse,
            &lang::text("UI.IssueReporterHasThingsToShow"),
            screen,
            pulse,
        );
    }
    hovered
}

// --- Hits --------------------------------------------------------------------

/// The Back panel under the pointer (`GoBackClick`, `:210-215`).
pub fn back_hit(screen: Vec2, mouse: Vec2) -> bool {
    in_rect(mouse, back_rect(&container_rect(screen)))
}

/// The wheel target: the list rect (the `UIInnerList.ContainsPoint`
/// always-true, `UIList.cs:16-19`), EXCLUDING the attached scrollbar. The
/// `UIScrollbar` is a separate element with no `ScrollWheel` override
/// (`UIScrollbar.cs`), so a notch over the bar never reaches the list
/// (`char_select.rs::wheel_target`'s shape).
pub fn wheel_target(screen: Vec2, mouse: Vec2, view_h: f32, content_h: f32) -> bool {
    wheel_target_latched(screen, mouse, view_h, content_h, false)
}

/// [`wheel_target`] with the sticky attach latch (c1191).
pub fn wheel_target_latched(
    screen: Vec2,
    mouse: Vec2,
    view_h: f32,
    content_h: f32,
    ever_attached: bool,
) -> bool {
    let container = container_rect(screen);
    let panel = panel_rect(&container);
    let log = log_rect(&panel);
    let attached = scrollbar_attaches(view_h, content_h);
    let list = list_rect_latched(&log, attached, ever_attached);
    in_rect(mouse, list) && !(attached && in_rect(mouse, scrollbar_rect(&log)))
}

// --- Draw --------------------------------------------------------------------

/// The panel background — `new Color(33, 43, 79) * 0.8f` (`:62`).
const PANEL_BG: [u8; 4] = [26, 34, 63, 204];
/// The log highlight — `Color.LightGray * 0.5f` (`:102`).
const LOG_HIGHLIGHT: [u8; 4] = [105, 105, 105, 127];
/// The empty-log message tint — `Color.Gray` (`:158`), XNA
/// `new Color(128, 128, 128, 255)` (128/255 = 0.50196, not 0.5).
const GRAY: [f32; 4] = [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0];

/// `UIText.DrawSelf`'s block origin (`UIText.cs:154`):
/// `position.X += (innerDimensions.Width - textSize.X) * TextOriginX`, with
/// `textSize.X` the widest line (`ChatManager.GetStringSize`,
/// `ChatManager.cs:191-200`). The empty message is `TextOriginX = 0.5`
/// (`UIReportsPage.cs:158`), so every wrapped line starts at one block x;
/// the report rows are `TextOriginX = 0` (`:173`).
pub fn block_origin_x(list: &[f32; 4], empty: bool, block_w: f32) -> f32 {
    if empty {
        list[0] + (empty_wrap_w(list) - block_w) * 0.5
    } else {
        list[0]
    }
}

/// `UIScrollbar.DrawSelf`'s handle alpha (`UIScrollbar.cs:114-123`):
/// `Color.White * ((_isDragging || _isHoveringOverHandle) ? 1f : 0.85f)`.
/// The hover half is recomputed from the pointer every frame
/// (`_isHoveringOverHandle = handleRectangle.Contains((int)mouse)`, `:117`).
/// The reports bar is `new UIScrollbar()` — the default **Blue** theme
/// (`Images/UI/Scrollbar`, `:56-66`; `UIReportsPage.cs:119`).
fn scrollbar_handle_alpha(
    bar: [f32; 4],
    view: f32,
    max_view: f32,
    scroll: f32,
    mouse: Vec2,
    dragging: bool,
) -> f32 {
    let (hovering, _) = panel::scrollbar_hover_tick(bar, view, max_view, scroll, mouse, false);
    if dragging || hovering {
        1.0
    } else {
        0.85
    }
}

/// `UIReportsPage.Draw` (the port draws over the front-end backdrop —
/// the state is a `Main.MenuUI` screen, `Main.cs:53805-53806`).
pub fn draw_screen(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    reports: &[Report],
    scroll: f32,
    back_faded: &mut bool,
    ever_attached: &mut bool,
    mouse: Vec2,
    scroll_drag: bool,
) {
    let container = container_rect(screen);
    let panel = panel_rect(&container);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, panel, color::tint(PANEL_BG));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );

    // The header: `UIText("UI.ReportsPage", 0.7, large)`, HAlign 0.5
    // (`:77-80`) — centred in the 28 px strip, lifted 10*0.7 (large). A
    // large `UIText`'s shadow is `ChatManager.DrawColorCodedStringShadow`
    // at spread 1.5 (`UIText.cs:158`): four ±1.5 px passes along the axes
    // (`ChatManager.ShadowDirections`, `ChatManager.cs:30-36`), not one
    // `(+1,+1)` corner.
    let header = header_rect(&panel);
    let label = lang::text("UI.ReportsPage");
    let w = match &lookups.death_font {
        Some(f) => text::font_width(f, &label, 0.7),
        None => r.text_width(&label, 0.7),
    };
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Death,
        header[0] + (header[2] - w) * 0.5,
        header[1] - 10.0 * 0.7,
        0.7,
        &text::BORDER_STRING_SHADOW,
        [1.0; 4],
        &label,
    );

    let log = log_rect(&panel);
    // The `CategoryPanelHighlight` slice behind the log (`:92-103`):
    // `Top 2`, full width/height, `LightGray * 0.5`.
    let highlight = [log[0], log[1] + 2.0, log[2], log[3]];
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_highlight,
        highlight,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(LOG_HIGHLIGHT),
    );

    // The rows: wrap each report at the UIText width. The UIList's inner
    // width is `list.w - 20` (PaddingRight, `:110`); each report UIText is
    // another `(-10, 1)` narrower (`:163-172`), so it wraps at
    // `list.w - 30`. The empty-log message is `Width (0, 1)` of the inner
    // list (`:147-160`), i.e. `list.w - 20`. `Recalculate` resolves the
    // attach two-pass: the detached list decides, then the attached list
    // re-wraps 15 px narrower (`:194`/`:200`).
    let rows: Vec<&Report> = reports.iter().collect();
    let (attached, _, _) = log_content_latched(&log, &rows, lookups, *ever_attached);
    if attached {
        *ever_attached = true;
    }
    let list = list_rect_latched(&log, attached, *ever_attached);
    let wrapped: Vec<Vec<String>> = if rows.is_empty() {
        vec![wrap_lines(
            lookups,
            &lang::text("Workshop.ReportLogsInitialMessage"),
            empty_wrap_w(&list),
        )]
    } else {
        rows.iter()
            .map(|rep| wrap_lines(lookups, &rep.text, report_wrap_w(&list)))
            .collect()
    };
    let heights: Vec<f32> = wrapped.iter().map(|lines| row_height(lines.len(), lookups)).collect();
    let content = content_height(&heights);
    // `UIScrollbar.SetView` clamps the view into `[0, maxViewSize]`
    // (`UIScrollbar.cs:74`); the resolve pass writes the clamp back into
    // `ReportsState.scroll` (`FrontScreenBehaviours::draw` in `flow.rs`), so
    // this draw clamps the same value the hit/press paths read.
    let scroll = scroll.clamp(0.0, (content - list[3]).max(0.0));

    r.push_clip(uistate::inner(list, [0.0, 0.0, 20.0, 0.0]));
    // The lattice: the leading empty element (0 + 40), then the rows.
    let mut y = list[1] + LIST_PADDING - scroll;
    for (i, lines) in wrapped.iter().enumerate() {
        let h = heights[i];
        if y + h >= list[1] && y <= list[1] + list[3] {
            let tint = if rows.is_empty() { GRAY } else { [1.0; 4] };
            // `TextOriginX = 0.5` for the empty message (`:158`), 0 for
            // the reports (`:173`); the small-font draw lifts 2*scale
            // (`UIText.cs:138`). `textSize.X` is the widest line
            // (`ChatManager.GetStringSize`, `ChatManager.cs:191-200`), so
            // the block origin is computed once and every wrapped line
            // draws from it (`UIText.cs:154`).
            let x = if rows.is_empty() {
                let block_w = lines
                    .iter()
                    .map(|line| text::hud_text_width(r, lookups, line, 1.0))
                    .fold(0.0_f32, f32::max);
                block_origin_x(&list, true, block_w)
            } else {
                block_origin_x(&list, false, 0.0)
            };
            let mut line_y = y;
            for line in lines {
                text::border_string(r, lookups, x, line_y - 2.0, tint, line);
                line_y += text::line_height(lookups);
            }
            // The divider child (`UIImage`, VAlign 1, ScaleToFit,
            // `:176-183`) — at the row's bottom, the UIText's own width
            // (`list.w - 30`).
            if !rows.is_empty() {
                if let Some(sheet) = lookups.ui_divider {
                    super::push_whole(
                        r,
                        lookups,
                        &sheet,
                        super::resource_packs::trunc_rect([
                            list[0],
                            y + h - sheet.height as f32,
                            report_wrap_w(&list),
                            sheet.height as f32,
                        ]),
                        [1.0; 4],
                    );
                }
            }
        }
        y += h + LIST_PADDING;
    }
    r.pop_clip();

    // The attached `UIScrollbar` (`UIReportsPage.cs:119-124`): the ctor
    // default is the **Blue** theme (`Images/UI/Scrollbar`,
    // `UIScrollbar.cs:56-66`) and `DrawSelf` brightens the handle to
    // `Color.White * 1f` while hovered or dragged, else 0.85 (`:122-123`).
    if attached {
        let bar = scrollbar_rect(&log);
        panel::draw_scrollbar_themed(
            r,
            lookups,
            bar,
            log[3],
            content,
            scroll,
            false,
            lookups.ui_scrollbar_blue,
            scrollbar_handle_alpha(bar, log[3], content, scroll, mouse, scroll_drag),
        );
    }

    // The Back panel (`UI.Back`, 0.7 large, the faded pair, `:125-134`).
    // The C# panel starts at the ctor 0.7 and settles at 0.8 after the
    // first mouse-out (`:224-228`).
    let back = back_rect(&container);
    let label = lang::text("UI.Back");
    let style = super::cards::fat_button_style();
    // `UITextPanel`'s `large` label measures with the Death font UNSCALED
    // (`_textSize.X = MeasureString(text).X`, `UITextPanel.cs:126-131`);
    // `uistate::draw_text_panel` applies the single `text_scale` itself
    // (`uistate.rs:575`) — measuring at 0.7 here would scale twice.
    let w = text::large_text_width(r, lookups, &label);
    uistate::draw_faded_text_panel(
        r,
        lookups,
        back,
        &style,
        &label,
        w,
        back_faded,
        mouse,
    );
}

/// The renderer-free line count of [`wrap_lines`] — the attach/height path's
/// content read. Both this and the drawn rows come from the one shared
/// [`super::text_wrap::create_wrapped_text`] port (`WrappedTextBuilder.Build`,
/// `WrappedTextBuilder.cs:151-170`), so the measured height and the drawn
/// rows cannot disagree.
pub(crate) fn wrap_line_count(text_in: &str, max_w: f32, lookups: &Lookups) -> usize {
    wrap_lines(lookups, text_in, max_w).len()
}

/// `UIText.IsWrapped`'s wrap: `DynamicSpriteFont.CreateWrappedText(text,
/// maxWidth, culture)` (`DynamicSpriteFont.cs:329-341`) — the shared
/// [`super::text_wrap::create_wrapped_text`] port of
/// `WrappedTextBuilder.Build` (`WrappedTextBuilder.cs:151-170`): explicit
/// `\n` is a hard break (`:155-167`), an over-wide word is hyphen-broken
/// (`AppendWithHardBreaks`, `:117-149`), and the Chinese cultures may break
/// between most glyphs (`StringReaderWrapExtension.cs:44-51`). Trailing
/// empty paragraphs produce no positioned snippet
/// (`ChatManager.LayoutSnippets`, `ChatManager.cs:151-172`), so the tail
/// empty rows are dropped.
fn wrap_lines(lookups: &Lookups, text_in: &str, max_w: f32) -> Vec<String> {
    let wrapped = super::text_wrap::create_wrapped_text(
        lookups.ui_font.as_ref(),
        text_in,
        max_w,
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
        let c = container_rect(screen);
        // 0.8 * 1600 = 1280 clamped to MaxWidth 500; centred.
        assert_eq!(c, [550.0, 230.0, 500.0, 670.0]);
        let p = panel_rect(&c);
        assert_eq!(p, [550.0, 230.0, 500.0, 560.0]);
        assert_eq!(header_rect(&p), [562.0, 242.0, 476.0, 28.0]);
        // The log: VAlign 1 of the 536 inner, Height -40, Top -2:
        // y = 242 + 536 - 496 - 2 = 280.
        assert_eq!(log_rect(&p), [562.0, 280.0, 476.0, 496.0]);
        // The HAlign-0.5 list: -10 wide (centred +5) detached, -25 (+12.5)
        // attached (`UIElement.cs:319`).
        assert_eq!(list_rect(&log_rect(&p), false), [567.0, 280.0, 466.0, 496.0]);
        assert_eq!(list_rect(&log_rect(&p), true), [574.5, 280.0, 451.0, 496.0]);
        assert_eq!(scrollbar_rect(&log_rect(&p)), [1018.0, 280.0, 20.0, 496.0]);
        // Back: W 240 centred; y = 230 + 670 - 95 = 805.
        assert_eq!(back_rect(&c), [680.0, 805.0, 240.0, 50.0]);
        // MinWidth 300 on a narrow screen.
        assert_eq!(container_rect(Vec2::new(320.0, 480.0))[2], 300.0);
    }

    /// The content lattice: two empty spacer elements + the rows, each
    /// followed by the 40 px padding (`UIList.cs:118-130`).
    #[test]
    fn the_content_height_counts_the_spacers() {
        // No reports: the initial-message row (one wrapped line, the
        // bitmap fallback's 8 px) between the two empties.
        let lookups = Lookups::default();
        let h = row_height(1, &lookups);
        assert_eq!(h, 8.0);
        // items = [0, 8, 0], N=3 → 3*40 + 8 = 128.
        assert_eq!(content_height(&[h]), 128.0);
        // Two 2-line reports: [0, 16, 16, 0] → 4*40 + 32 = 192.
        assert_eq!(content_height(&[16.0, 16.0]), 192.0);
    }

    /// K9-10: the report `UIText` wraps at the list inner width less its own
    /// `(-10, 1)` (`list.w - 30`); the attached list is 15 px narrower
    /// (`(-25, 1)` re-lay), so the wrap and divider follow the attached
    /// width (`UIReportsPage.cs:163-181`; `UIText.cs:179`).
    #[test]
    fn the_report_wrap_and_divider_follow_the_attached_list() {
        let log = log_rect(&panel_rect(&container_rect(Vec2::new(1600.0, 900.0))));
        let detached = list_rect(&log, false);
        let attached = list_rect(&log, true);
        assert_eq!(report_wrap_w(&detached), log[2] - 40.0);
        assert_eq!(report_wrap_w(&attached), log[2] - 55.0);
        assert_eq!(empty_wrap_w(&attached), log[2] - 45.0);
        // 436 vs 421 at 1600x900 — the 15 px the review flagged.
        assert_eq!(report_wrap_w(&detached), 436.0);
        assert_eq!(report_wrap_w(&attached), 421.0);
    }

    /// K9-10 (two-pass `Recalculate`): the detached list decides the attach,
    /// then the attached list re-wraps 15 px narrower, so the content is
    /// re-measured at the attached width.
    #[test]
    fn the_attached_pass_re_wraps_the_report_rows() {
        let log = log_rect(&panel_rect(&container_rect(Vec2::new(1600.0, 900.0))));
        let lookups = Lookups::default();
        // 52 chars + " b" = 432 px at the fallback's 8 px advance: one line
        // at the detached 436, two at the attached 421.
        let text = format!("{} b", "a".repeat(52));
        let one = vec![Report::new(text.clone())];
        let rows: Vec<&Report> = one.iter().collect();
        let (attached, content) = log_content(&log, &rows, &lookups);
        assert!(!attached);
        assert_eq!(content, 128.0); // [0, 8, 0] -> 3*40 + 8

        // Twelve one-line rows overflow the 496 px view (656), so the bar
        // attaches; at the attached width each row wraps to two lines and
        // the second pass measures 752, not the detached 656.
        let many: Vec<Report> = (0..12).map(|_| Report::new(text.clone())).collect();
        let rows: Vec<&Report> = many.iter().collect();
        let (attached, content) = log_content(&log, &rows, &lookups);
        assert!(attached);
        assert_eq!(content, 752.0);
    }

    /// c1187/c1188/c1191 — the attach two-pass and sticky latch: after an
    /// attach→detach the list keeps the `(0, 1)` width (`UIReportsPage.cs:194-204`);
    /// `go_to_bottom` is the post-layout `ViewPosition` formula (`:51-54`).
    #[test]
    fn the_detached_pass_and_sticky_attach_latch_match_the_source() {
        let log = log_rect(&panel_rect(&container_rect(Vec2::new(1600.0, 900.0))));
        let lookups = Lookups::default();
        let text = format!("{} b", "a".repeat(52));
        let many: Vec<Report> = (0..12).map(|_| Report::new(text.clone())).collect();
        let rows: Vec<&Report> = many.iter().collect();
        let (attached, content, detached) =
            log_content_latched(&log, &rows, &lookups, false);
        assert!(attached);
        assert_eq!(detached, 656.0);
        assert_eq!(content, 752.0);
        assert_eq!(go_to_bottom(log[3], detached), 160.0);
        // Attached→detached list width: ctor `(-10, 1)` only until the first
        // attach; after it the width is `(0, 1)` (full log width).
        assert_eq!(
            list_rect_latched(&log, false, false),
            [log[0] + 5.0, log[1], log[2] - 10.0, log[3]]
        );
        assert_eq!(list_rect_latched(&log, false, true), log);
        assert_eq!(
            report_wrap_w(&list_rect_latched(&log, false, true)),
            log[2] - 30.0
        );
    }

    /// `GoToBottom`'s post-layout formula (`UIScrollbar.cs:51-54`) and the
    /// attach rule (`Recalculate`, `:190-208`). `open_reports` starts the view
    /// at the detached content's bottom (A08-0053); a short log stays at 0.
    #[test]
    fn the_go_to_bottom_formula_and_attach_rule() {
        assert_eq!(go_to_bottom(496.0, 1000.0), 504.0);
        assert_eq!(go_to_bottom(496.0, 128.0), 0.0);
        assert!(!scrollbar_attaches(496.0, 496.0));
        assert!(scrollbar_attaches(496.0, 1000.0));
        // A short log does not attach — the list keeps the -10 width.
        assert!(!scrollbar_attaches(496.0, 128.0));
    }

    /// The Back hit and the wheel target.
    #[test]
    fn the_back_and_wheel_hits() {
        let screen = Vec2::new(1600.0, 900.0);
        assert!(back_hit(screen, Vec2::new(800.0, 820.0)));
        assert!(!back_hit(screen, Vec2::new(800.0, 700.0)));
        // A short log: the list rect scrolls, the bar is detached.
        assert!(wheel_target(screen, Vec2::new(700.0, 400.0), 496.0, 128.0));
        assert!(!wheel_target(screen, Vec2::new(1040.0, 400.0), 496.0, 128.0));
        // Overflowing: the bar attaches, and a notch over it is the bar's
        // (no `ScrollWheel` override, `UIScrollbar.cs`) — the list body
        // still scrolls.
        assert!(wheel_target(screen, Vec2::new(700.0, 400.0), 496.0, 1000.0));
        assert!(!wheel_target(screen, Vec2::new(1030.0, 400.0), 496.0, 1000.0));
        // The bar band inside the list rect (1018..1025.5) is excluded too.
        assert!(!wheel_target(screen, Vec2::new(1020.0, 400.0), 496.0, 1000.0));
    }

    /// `GeneralIssueReporter.AddReport`/`GetReports`
    /// (`GeneralIssueReporter.cs:9-17`): the unbounded append log;
    /// `OpenReportsMenu`'s merge passes the general rows first, the
    /// Workshop rows after (`Main.cs:53798-53803`).
    #[test]
    fn the_general_reporter_appends_and_merges() {
        let mut r = GeneralIssueReporter::default();
        assert!(r.get_reports().is_empty());
        r.add_report("A resource pack failed to load Music\\Music_1.ogg!".into());
        r.add_report("second".into());
        assert_eq!(r.get_reports().len(), 2);
        assert_eq!(r.get_reports()[0].text, "A resource pack failed to load Music\\Music_1.ogg!");
        // The merge: general first, workshop after; the null-Steam arm
        // passes only the general log.
        let workshop = vec![Report::new("w1".into())];
        let merged = merged_reports(r.get_reports(), Some(&workshop));
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[2].text, "w1");
        assert_eq!(merged_reports(r.get_reports(), None), r.get_reports());
    }

    /// `PopulateLogs` (`UIReportsPage.cs:145-147`): the merged reporters
    /// are re-ordered by `timeReported`, so the two logs interleave by
    /// creation order rather than concatenating general-then-Workshop
    /// (K9-15).
    #[test]
    fn the_merge_interleaves_by_time_reported() {
        let w1 = Report::new("w1".into());
        let mut general = GeneralIssueReporter::default();
        general.add_report("g1".into());
        let w2 = Report::new("w2".into());
        general.add_report("g2".into());
        let merged = merged_reports(general.get_reports(), Some(&[w1, w2]));
        let texts: Vec<&str> = merged.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["w1", "g1", "w2", "g2"]);
    }

    /// `IssueReportsIndicator`'s state machine (`IssueReportsIndicator.cs:
    /// 20-31/:47-55`): the notify latches the show, the percent walks ±1 per
    /// drawn frame clamped 0..1, `Hide` snaps to 0, and the centre lerps
    /// from the parked off-screen point to the slid-in one.
    #[test]
    fn the_indicator_slides_in_and_out_per_drawn_frame() {
        let mut ind = IssueIndicator::default();
        // Hidden: the percent walks −1, clamps at 0, nothing draws.
        assert!(!ind.tick_draw());
        assert_eq!(ind.display_up_percent, 0.0);
        // Notify: the latch sets, the percent climbs +1 per frame, clamped.
        ind.attempt_letting_player_know();
        assert!(ind.should_be_showing);
        assert!(ind.tick_draw());
        assert_eq!(ind.display_up_percent, 1.0);
        assert!(ind.tick_draw(), "clamped at 1, still draws");
        // The centre: parked at screen + (40, -80), slid to + (-40, -80).
        let screen = Vec2::new(1600.0, 900.0);
        assert_eq!(indicator_center(screen, 0.0), Vec2::new(1640.0, 820.0));
        assert_eq!(indicator_center(screen, 1.0), Vec2::new(1560.0, 820.0));
        assert_eq!(indicator_center(screen, 0.5), Vec2::new(1600.0, 820.0));
        // Hide: the latch clears AND the percent snaps (no slide-out).
        ind.hide();
        assert!(!ind.should_be_showing);
        assert_eq!(ind.display_up_percent, 0.0);
        assert!(!ind.tick_draw());
        // A notify after a hide re-shows; a plain latch-clear slides OUT
        // one percent per frame (the C# has no other clear path): 1 → 0.
        ind.attempt_letting_player_know();
        ind.tick_draw();
        assert_eq!(ind.display_up_percent, 1.0);
        ind.should_be_showing = false;
        assert!(!ind.tick_draw(), "the −1 step lands at 0 — nothing draws");
        assert_eq!(ind.display_up_percent, 0.0);
    }

    /// The indicator's hover box (`Draw`, `:59` — `Utils.CenteredRectangle`
    /// + `Rectangle.Contains` on the truncated mouse point).
    #[test]
    fn the_indicator_hit_is_the_centered_int_rect() {
        let center = Vec2::new(1560.0, 820.0);
        let size = Vec2::new(34.0, 34.0);
        // The box: (1543, 803)..(1577, 837) — int-truncated top-left.
        assert!(indicator_hit(center, size, Vec2::new(1560.0, 820.0)));
        assert!(indicator_hit(center, size, Vec2::new(1543.0, 803.0)), "the left/top edge is inclusive");
        assert!(!indicator_hit(center, size, Vec2::new(1577.0, 820.0)), "the right edge is exclusive");
        assert!(!indicator_hit(center, size, Vec2::new(1560.0, 837.0)), "the bottom edge is exclusive");
        // The mouse point truncates (`Main.MouseScreen.ToPoint()`).
        assert!(indicator_hit(center, size, Vec2::new(1543.9, 803.9)));
        assert!(!indicator_hit(center, size, Vec2::new(1542.9, 803.0)));
    }

    /// `WorkshopIssueReporter.AddReport`'s 1000-entry ring
    /// (`WorkshopIssueReporter.cs:10/:18-26`): the append drops from the
    /// front while over the cap.
    #[test]
    fn the_workshop_ring_caps_at_1000() {
        let mut reports = Vec::new();
        for i in 0..WORKSHOP_MAX_REPORTS {
            workshop_add_report(&mut reports, format!("r{i}"));
        }
        assert_eq!(reports.len(), 1000);
        assert_eq!(reports[0].text, "r0");
        workshop_add_report(&mut reports, "overflow".into());
        assert_eq!(reports.len(), 1000, "the cap holds");
        assert_eq!(reports[0].text, "r1", "the front dropped");
        assert_eq!(reports[999].text, "overflow");
    }

    /// c2558 — `TextColor = Color.Gray` (`UIReportsPage.cs:159`) is XNA
    /// `new Color(128, 128, 128, 255)` = 128/255 per channel, not 0.5
    /// (siblings encode 128.0/255.0, `achievements.rs:188-190`).
    #[test]
    fn the_initial_message_tint_is_xna_color_gray() {
        assert_eq!(GRAY[0], 128.0 / 255.0);
        assert_eq!(GRAY[1], 128.0 / 255.0);
        assert_eq!(GRAY[2], 128.0 / 255.0);
        assert_eq!(GRAY[3], 1.0);
        assert_ne!(GRAY[0], 0.5);
    }

    /// c2559 — `UIText.DrawSelf` (`UIText.cs:154`) offsets ONE block x by
    /// `(innerDimensions.Width - textSize.X) * TextOriginX` where
    /// `textSize.X` is the widest line (`ChatManager.GetStringSize`,
    /// `ChatManager.cs:191-200`); every wrapped line draws from that x.
    #[test]
    fn the_initial_message_centres_the_block_not_each_line() {
        let list = [567.0, 280.0, 466.0, 496.0];
        // inner width = empty_wrap_w = 446; a 100 px widest line centres
        // the whole block: 567 + (446 - 100) * 0.5 = 740.
        assert_eq!(block_origin_x(&list, true, 100.0), 740.0);
        // A full-width line pins the block to the inner left edge.
        assert_eq!(block_origin_x(&list, true, 446.0), 567.0);
        // The reports' `TextOriginX = 0` (`:173`) never shifts.
        assert_eq!(block_origin_x(&list, false, 100.0), 567.0);
    }

    /// c2560 — the attached reports bar is the default Blue `UIScrollbar`
    /// (`UIReportsPage.cs:119`; `UIScrollbar.cs:56-66`) whose handle alpha is
    /// `White * ((_isDragging || _isHoveringOverHandle) ? 1 : 0.85)`
    /// (`:122-123`); the hover latch is `handleRectangle.Contains((int)mouse)`
    /// (`:117`).
    #[test]
    fn the_reports_scrollbar_handle_brightens_on_hover() {
        let log = log_rect(&panel_rect(&container_rect(Vec2::new(1600.0, 900.0))));
        let bar = scrollbar_rect(&log);
        // view 496 / max 1000 at pos 0: handle y = (285 - 3) = 282,
        // h = (int)(486 * 496 / 1000) + 7 = 248 -> [282, 530).
        let handle = panel::scrollbar_handle_at(bar, log[3], 1000.0, 0.0);
        assert_eq!(handle, [1018.0, 282.0, 20.0, 248.0]);
        assert_eq!(
            scrollbar_handle_alpha(bar, log[3], 1000.0, 0.0, Vec2::new(1030.0, 300.0), false),
            1.0
        );
        assert_eq!(
            scrollbar_handle_alpha(bar, log[3], 1000.0, 0.0, Vec2::new(1030.0, 600.0), false),
            0.85
        );
        assert_eq!(
            scrollbar_handle_alpha(bar, log[3], 1000.0, 0.0, Vec2::new(700.0, 300.0), false),
            0.85
        );
        // `_isDragging` (`UIScrollbar.cs:122`): the handle is full white even
        // with the pointer off it.
        assert_eq!(
            scrollbar_handle_alpha(bar, log[3], 1000.0, 0.0, Vec2::new(700.0, 300.0), true),
            1.0
        );
    }

    /// c23015 — `ChatManager.LayoutSnippets` (`ChatManager.cs:151-172`)
    /// yields no snippet for an empty or trailing empty paragraph, so
    /// `GetStringSize` is (0, 0) and a `WrappedTextBottomPadding = 0` row
    /// with no lines is 0 px tall; interior empty lines still count.
    #[test]
    fn empty_report_text_has_zero_lines_and_height() {
        let lookups = Lookups::default();
        assert!(wrap_lines(&lookups, "", 400.0).is_empty());
        assert!(wrap_lines(&lookups, "\n\n", 400.0).is_empty());
        assert_eq!(wrap_lines(&lookups, "a\n", 400.0), vec!["a".to_string()]);
        assert_eq!(wrap_lines(&lookups, "a\n\nb", 400.0).len(), 3);
        assert_eq!(row_height(0, &lookups), 0.0);
    }
}
