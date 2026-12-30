//! The worldgen-debug screen's nested element halves — W4-f23 (census lane 4,
//! research/18e): `UIWorldGenDebug.TooltipElement`
//! (`GameContent/UI/States/UIWorldGenDebug.cs:29-57`),
//! `UIWorldGenDebug.UIImageButtonWithExtraIcon` (`:87-164`) and
//! `UIWorldGenDebug.GenPassElement` (`:166-727`). The screen itself is the
//! d86 scope-out (dev-only, `UIWorldLoad.cs:50-52` F5); its nested
//! `UIElement` subclasses were in no element census row — this ports their
//! pure state/geometry halves so the scope-out loses no element behaviour.
//! The controller/manifest/snapshot plumbing stays the screen's seam
//! (inputs below stand in for `UIWorldGenDebug.Controller`/`WorldGen.Manifest`).
//!
//! Wiring census (W4-f23 wiring pass): the read-only pass-list overlay driver
//! is WIRED — `ui/worldgen_debug.rs` feeds `PassState` from the live job and
//! calls the colour/title/description helpers below, and `app/flow.rs` (the F5
//! arm, `UIWorldLoad.cs:50-53`) draws it over the loading screen (research/18e
//! WIRED). Only the controller/snapshot action helpers stay parked until the
//! full screen (d86) lands: the F3 developer workbench (`debug_panel.rs`) has
//! no pass-list surface, and the loading screen draws only the progress bar +
//! message (`UIWorldLoad`, not the debug screen).
#![allow(dead_code)] // dev-only screen (d86 scope-out); action helpers parked for it

use super::color;

// --- TooltipElement (UIWorldGenDebug.cs:29-57) --------------------------------

/// `TooltipElement` (`:29-57`): a mouse-transparent child (`:38`
/// `IgnoresMouseInteraction = true`) that, while the PARENT is hovered,
/// publishes a fake item's name/description tooltip (`:44-54`). The two
/// `Func<string>` providers are the caller's; the port takes their outputs.
pub const TOOLTIP_IGNORES_MOUSE: bool = true; // `:38`

/// `TooltipElement.DrawSelf` (`:41-56`): nothing unless
/// `base.Parent.IsMouseHovering` (`:43`); then `nameOverride = _getTitle()`
/// (`:46`) — the provider may return null — the description is
/// `provider?.Invoke() ?? string.Empty` (`:46-51` — a null description
/// becomes "", never stays null), and the fake item is rarity
/// `ItemRarityColor.StrongRed10` (= 10, `Enums/ItemRarityColor.cs:17`) via
/// `Main.DisplayAndGetFakeItem` (`:52`, fake item type 1 `Main.cs:20426`).
/// `item.SetNameOverride(nameOverride)` (`:53`) stores the raw title, and
/// `Item.Name` is `_nameOverride ?? Lang.GetItemNameValue(type)`
/// (`Item.cs:331`): a null title therefore resolves to item 1's name.
/// Returns `(item_name, tooltip_text)` when the tooltip publishes.
pub fn tooltip_publish(
    parent_hovering: bool,
    title: Option<&str>,
    description: Option<&str>,
) -> Option<(String, String)> {
    if !parent_hovering {
        return None; // `:43`
    }
    // `Item.Name => _nameOverride ?? Lang.GetItemNameValue(type)`
    // (`Item.cs:331`) with the fake item type 1 (`Main.cs:20426`).
    let name = title
        .map(str::to_string)
        .unwrap_or_else(|| crate::lang::item_name(FAKE_ITEM_TYPE));
    Some((name, description.unwrap_or("").to_string()))
}

/// The fake item's type (`Main.cs:20426`: `_mouseTextFakeItem.type = 1`), the
/// `Lang.GetItemNameValue` fallback when the title provider returns null.
pub const FAKE_ITEM_TYPE: u16 = 1;

/// The fake item's rarity (`:52`, `ItemRarityColor.StrongRed10`).
pub const TOOLTIP_ITEM_RARITY: i32 = 10;

// --- UIImageButtonWithExtraIcon (UIWorldGenDebug.cs:87-164) -------------------

/// `UIImageButtonWithExtraIcon.DrawSelf`'s icon half (`:107-146`): after the
/// base button draw, the icon rides the element rect truncated to ints
/// (`ToRectangle`, `CalculatedStyle.cs:15-18`), `Inflate(-2, -2)` (`:115` —
/// XNA adds the offsets to X/Y and subtracts twice from W/H), then the
/// non-square aspect fit (`:128-144`): the SHORT side's ratio shrinks the
/// LONG side, the removed pixels split with integer-halved centre shift.
/// `frame` is `_iconFrame` when set, else the whole texture (`:118-127`).
/// Returns the destination rect `[x, y, w, h]` (ints).
pub fn extra_icon_rect(rect: [f32; 4], frame: Option<[i32; 4]>, tex_size: [i32; 2]) -> [i32; 4] {
    // `:114-115`: ToRectangle truncates; XNA `Inflate(h, v)` is
    // `X -= h; Y -= v; Width += 2h; Height += 2v`, so (-2,-2) insets 2 px
    // per side (X/Y +2, W/H -4).
    let mut d = [
        rect[0] as i32 - (-2),
        rect[1] as i32 - (-2),
        rect[2] as i32 + (-2) * 2,
        rect[3] as i32 + (-2) * 2,
    ];
    let (width, height) = match frame {
        Some(f) => (f[2], f[3]),            // `:120-121`
        None => (tex_size[0], tex_size[1]), // `:125-126`
    };
    if width != height {
        if width < height {
            // `:132-135`: num = w/h; num2 = W - (int)(W*num); W -= num2; X += num2/2.
            let num = width as f32 / height as f32;
            let num2 = d[2] - (d[2] as f32 * num) as i32;
            d[2] -= num2;
            d[0] += num2 / 2;
        } else {
            // `:139-142`: the mirrored vertical arm.
            let num3 = height as f32 / width as f32;
            let num4 = d[3] - (d[3] as f32 * num3) as i32;
            d[3] -= num4;
            d[1] += num4 / 2;
        }
    }
    d
}

/// The icon's draw tint (`:145`): `IconColor * (hover ? _visibilityActive :
/// _visibilityInactive)` — the base `UIImageButton` visibilities
/// (`UIImageButton.cs:13-15`, 1.0 / 0.4 defaults) with `SetVisibility`'s
/// XNA clamp (`:71-75`, min-wins when min > max). XNA byte-truncates the
/// product (`color::mul`).
pub fn extra_icon_tint(icon_color: [u8; 4], hover: bool, active: f32, inactive: f32) -> [u8; 4] {
    let xna_clamp = |v: f32| v.min(1.0).max(0.0);
    let m = if hover {
        xna_clamp(active)
    } else {
        xna_clamp(inactive)
    };
    color::mul(icon_color, m)
}

/// `UIWorldGenDebug.SetButtonState` (`:833-845`): `Enabled` →
/// `SetVisibility(1f, 0.4f)`, `NotVisible` → `SetVisibility(0f, 0f)`;
/// `IgnoresMouseInteraction = state != Enabled` (`:844`). Returns
/// `(active, inactive, ignores_mouse)`.
pub fn set_button_state(enabled: bool) -> (f32, f32, bool) {
    if enabled {
        (1.0, 0.4, false) // `:838`
    } else {
        (0.0, 0.0, true) // `:841`, `:844`
    }
}

// --- GenPassElement (UIWorldGenDebug.cs:166-727) ------------------------------

/// `GenPassElement.PassIconEntry` (`:168-229`): the icon sheet name, source
/// region and draw size. The two image factories share the 20 px fit with
/// the 1.2 cap (`:196-201`, `:215-220`): `num = 20f / (region.Width >
/// region.Height ? region.Width : asset.Height())` — NOTE the else branch
/// reads the whole ASSET height (`:196`/`:215`), not the region's own.
#[derive(Clone, Debug, PartialEq)]
pub struct PassIconEntry {
    pub icon: String,
    pub region: [i32; 4],
    pub width: i32,
    pub height: i32,
}

/// `Utils.Frame` (`Utils.cs:1344-1349`): integer cell sizes, no padding.
fn frame_rect(tex: [i32; 2], cols: i32, rows: i32, fx: i32, fy: i32) -> [i32; 4] {
    let w = tex[0] / cols;
    let h = tex[1] / rows;
    [w * fx, h * fy, w, h]
}

/// The shared 20 px fit (`:196-201`): `20 / (regionW > regionH ? regionW :
/// assetH)`, capped at 1.2, then `(int)(region * num)` truncation.
fn fit_size(region: [i32; 4], asset_h: i32) -> (i32, i32) {
    let denom = if region[2] > region[3] {
        region[2]
    } else {
        asset_h
    };
    let mut num = 20.0 / denom as f32;
    if num > 1.2 {
        num = 1.2;
    }
    (
        (region[2] as f32 * num) as i32,
        (region[3] as f32 * num) as i32,
    )
}

impl PassIconEntry {
    /// `FromBestiaryIcon` (`:178-189`): `Icon_Tags_Shadow` framed 16×5 at
    /// `(index % 16, index / 16)`, fixed 26×26 draw size (no fit).
    pub fn from_bestiary_icon(index: i32, tex: [i32; 2]) -> Self {
        Self {
            icon: "Images/UI/Bestiary/Icon_Tags_Shadow".to_string(),
            region: frame_rect(tex, 16, 5, index % 16, index / 16),
            width: 26,
            height: 26,
        }
    }

    /// `FromItem` (`:191-209`): `Images/Item_<index>`, whole-sheet frame,
    /// the 20 px fit (asset height = the sheet's own height here).
    pub fn from_item(index: i32, tex: [i32; 2]) -> Self {
        let region = frame_rect(tex, 1, 1, 0, 0);
        let (width, height) = fit_size(region, tex[1]);
        Self {
            icon: format!("Images/Item_{index}"),
            region,
            width,
            height,
        }
    }

    /// `FromImageFrame` (`:211-228`): the sheet framed `rowCount × lineCount`
    /// at `(index % rowCount, index / rowCount)`, the same 20 px fit against
    /// the WHOLE asset height (`:215`).
    pub fn from_image_frame(
        image: &str,
        index: i32,
        row_count: i32,
        line_count: i32,
        tex: [i32; 2],
    ) -> Self {
        let region = frame_rect(
            tex,
            row_count,
            line_count,
            index % row_count,
            index / row_count,
        );
        let (width, height) = fit_size(region, tex[1]);
        Self {
            icon: image.to_string(),
            region,
            width,
            height,
        }
    }
}

/// `GenPassElement.AddIcon` (`:427-439`): the `UIImage` child centred in the
/// 26 px box with INTEGER halving — `Top = (26 - Height) / 2`,
/// `Left = (26 - Width) / 2` (`:434-435`), `ScaleToFit = true`. Returns the
/// child's `(left, top)` offsets.
pub fn icon_child_offsets(entry: &PassIconEntry) -> (i32, i32) {
    ((26 - entry.width) / 2, (26 - entry.height) / 2)
}

/// `GenPassElement`'s ctor pins (`:445-446`): `SetPadding(2f)`,
/// `Height.Set(96f, 0f)`.
pub const PASS_ELEMENT_PADDING: f32 = 2.0;
pub const PASS_ELEMENT_HEIGHT: f32 = 96.0;

/// The pass row's state inputs — the C# reads them off
/// `UIWorldGenDebug.Controller` / `WorldGen.Manifest` (`:241-271`); the port
/// takes them as data (the controller is the screen's unported seam).
#[derive(Clone, Copy, Debug, Default)]
pub struct PassState {
    /// `IsRunning` (`:241`): `Controller.CurrentPass == Pass`.
    pub running: bool,
    /// `HasCompleted` (`:243`): `GenPassResults.Count > Index`.
    pub completed: bool,
    /// `Skipped` (`:245-255`): the result's flag, false before completion.
    pub skipped: bool,
    /// `Pass.Enabled`.
    pub enabled: bool,
    /// `IsHighlighted` (`:271`): the config's name set.
    pub highlighted: bool,
    /// `CurrentTargetPass == Pass` (`:577`, `:597`).
    pub is_target: bool,
    /// `parent.MatchesSearch(pass)` (`:467`, `:1370-1377`).
    pub matches_search: bool,
}

/// `MatchesSearch` (`:1370-1377`): an all-whitespace search matches
/// everything; otherwise `pass.Name.ToLowerInvariant().Contains(
/// searchText.Trim().ToLowerInvariant())`.
pub fn matches_search(pass_name: &str, search_text: &str) -> bool {
    if search_text.trim().is_empty() {
        return true;
    }
    let needle = search_text.trim();
    lower_invariant(pass_name).contains(&lower_invariant(needle))
}

/// `ToLowerInvariant` (`:1374`) is a 1:1 simple case map: every scalar maps to
/// exactly one char. Rust's `str::to_lowercase` is the FULL map and expands some
/// scalars to several chars (U+0130 → 'i' + U+0307), so it cannot be used here;
/// take the first char of each scalar's `char::to_lowercase` instead. .NET
/// Framework (net40, NLS) invariant leaves the special-cased U+0130/U+1E9E/
/// U+212A unchanged (verified on CLR 4.0), while Rust's map lowercases them —
/// exempt those three scalars so the two agree.
pub(crate) fn lower_invariant(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{0130}' | '\u{1E9E}' | '\u{212A}' => c,
            _ => c.to_lowercase().next().unwrap_or(c),
        })
        .collect()
}

/// The name/index text colour (`:466-468`): running → Yellow, skipped →
/// DarkGreen, completed → (0,230,0), disabled → DarkGray, else White; then
/// `*= matchesSearch ? 1f : 0.6f` (XNA truncation, alpha rides).
pub fn pass_text_color(s: &PassState) -> [u8; 4] {
    let base = if s.running {
        [255, 255, 0, 255] // Color.Yellow
    } else if s.completed && s.skipped {
        [0, 100, 0, 255] // Color.DarkGreen (`Skipped` is gated on `HasCompleted`, `:245-255`)
    } else if s.completed {
        [0, 230, 0, 255] // `new Color(0, 230, 0)`
    } else if !s.enabled {
        [169, 169, 169, 255] // Color.DarkGray
    } else {
        [255, 255, 255, 255] // Color.White
    };
    color::mul(base, if s.matches_search { 1.0 } else { 0.6 })
}

/// `SetColorsToHovered` (`:568-586`) / `SetColorsToNotHovered` (`:588-606`):
/// the panel pair with the highlight/target/disabled overrides in the C#'s
/// order — target border wins over highlight, disabled lerps the CURRENT
/// background toward grey and re-multiplies. Returns `(background, border)`.
pub fn pass_panel_colors(s: &PassState, hovered: bool) -> ([u8; 4], [u8; 4]) {
    let (mut bg, mut border) = if hovered {
        ([73, 94, 171, 255], [89, 116, 213, 255]) // `:570-571`
    } else {
        (
            color::mul([63, 82, 151, 255], 0.7),  // `:590`
            color::mul([89, 116, 213, 255], 0.7), // `:591`
        )
    };
    if s.highlighted {
        if hovered {
            bg = [110, 30, 150, 255]; // `:574`
            border = [171, 53, 255, 255]; // `:575`
        } else {
            bg = color::mul([110, 30, 150, 255], 0.7); // `:594`
            border = color::mul([171, 53, 255, 255], 0.7); // `:595`
        }
    }
    if s.is_target {
        border = [255, 231, 69, 255]; // `:579`/`:599` — NOT dimmed
    }
    if !s.enabled {
        if hovered {
            border = color::mul([150, 150, 150, 255], 1.0); // `:583`
            bg = color::mul(color::lerp(bg, [120, 120, 120, 255], 0.5), 1.0); // `:584`
        } else {
            border = color::mul([127, 127, 127, 255], 0.7); // `:603`
            bg = color::mul(color::lerp(bg, [80, 80, 80, 255], 0.5), 0.7); // `:604`
        }
    }
    (bg, border)
}

/// `GetTitle` (`:622-633`): "Skipped: name" / "Disabled: name" /
/// "Run to name" (not completed) / "Rerun to name".
pub fn pass_title(name: &str, s: &PassState) -> String {
    if s.completed && s.skipped {
        format!("Skipped: {name}")
    } else if !s.enabled {
        format!("Disabled: {name}")
    } else {
        format!("{} to {name}", if s.completed { "Rerun" } else { "Run" })
    }
}

/// `GetDescription` (`:635-652`): the enabled block ("Hold shift…", the
/// orange must-be-paused line when actions are locked AND (completed OR
/// shift held)), then the not-completed-and-not-skipped right/left-click
/// line + "Shift to edit ranges", then the always-on highlight line.
/// `can_submit_actions` = `UIWorldGenDebug.CanSubmitActions` (`:798`).
pub fn pass_description(s: &PassState, can_submit_actions: bool, shift_held: bool) -> String {
    let mut text = String::new();
    if s.enabled {
        text += "Hold shift to ignore snapshots\n"; // `:640`
        if !can_submit_actions && (s.completed || shift_held) {
            text += "[c/FFA500:Must be paused to rerun or load snapshots]\n"; // `:643`
        }
    }
    if !s.completed { // `!HasCompleted && !Skipped`; Skipped implies HasCompleted (`:245-255`)
        // `:646-650`: string.Concat(text + click-line, "Shift to edit ranges\n").
        text += if s.enabled {
            "Right click to disable\n"
        } else {
            "Left click to enable\n"
        };
        text += "Shift to edit ranges\n";
    }
    text + "Alt click to toggle highlight\n" // `:651`
}

// --- GenPassElement snapshot button + ctor state machine ----------------------

/// The snapshot button's placement (`:472`): `AddButton(..., 72f, 3f, ...)` sets
/// `Left/Top = FromPixelsAndPercent(72/3, 0)` (`AddButton` `:277-278`), and its
/// size is the `ButtonBacking` texture's own size (base `UIImageButton` ctor,
/// `UIImageButton.cs:31-32`, no frame). The `Left` is then re-anchored at `:515`
/// to `StyleDimension(-28f, 1f)` — right edge minus 28 px — so the final x
/// ignores the initial 72.
pub const SNAPSHOT_BUTTON_X: f32 = 72.0; // `:472` — superseded by `:515`
pub const SNAPSHOT_BUTTON_Y: f32 = 3.0; // `:472`
pub const SNAPSHOT_BUTTON_RIGHT_INSET: f32 = -28.0; // `:515` StyleDimension(-28f, 1f)

/// The snapshot button's hit rect `[x, y, w, h]` in the row's inner space.
/// `row` is the `GenPassElement`'s inner rect (`SetPadding(2f)` already
/// removed): x = the row's right edge + `SNAPSHOT_BUTTON_RIGHT_INSET`
/// (`:515`), y = the row top + `SNAPSHOT_BUTTON_Y` (`:472`), and w/h = the
/// `ButtonBacking` texture size (`UIImageButton.cs:31-32`).
pub fn snapshot_icon_rect(row: [f32; 4], backing_tex_size: [i32; 2]) -> [f32; 4] {
    [
        row[0] + row[2] + SNAPSHOT_BUTTON_RIGHT_INSET, // `:515`: -28 px from the right edge
        row[1] + SNAPSHOT_BUTTON_Y,                    // `:472`: top 3 px
        backing_tex_size[0] as f32,                    // `UIImageButton.cs:31`
        backing_tex_size[1] as f32,                    // `UIImageButton.cs:32`
    ]
}

/// The slice of `WorldGenSnapshot` the element reads (`:261`): `Some` is
/// `Controller.GetSnapshot(pass) != null`; `Outdated` drives the icon tint and
/// the long title (`:659-661`, `:501`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotState {
    /// `WorldGenSnapshot.Outdated` (`:659`, `:501`).
    pub outdated: bool,
}

/// `GetSnapshotButtonTitle` (`:657-672`): an outdated snapshot gets the long
/// comparison warning, any other snapshot "Reset to snapshot", and with no
/// snapshot "Take snapshot" only when this pass was the last completed one;
/// otherwise `None` (the C# returns null, so the tooltip has no title).
pub fn snapshot_button_title(
    snapshot: Option<SnapshotState>,
    last_completed_pass: bool,
) -> Option<String> {
    match snapshot {
        Some(s) if s.outdated => Some(
            "Snapshot is outdated and will only be used for comparison when the pass is run again"
                .to_string(),
        ),
        Some(_) => Some("Reset to snapshot".to_string()),
        None if last_completed_pass => Some("Take snapshot".to_string()),
        None => None,
    }
}

/// `GetSnapshotButtonDescription` (`:674-690`): with a snapshot, the load and
/// delete lines plus the orange pause line when actions cannot be submitted
/// (`CanSubmitActions == false`); without one, the take line only on the
/// last-completed pass; otherwise `None`.
pub fn snapshot_button_description(
    snapshot: Option<SnapshotState>,
    last_completed_pass: bool,
    can_submit_actions: bool,
) -> Option<String> {
    if snapshot.is_some() {
        let mut text = "Left click to load snapshot\nRight click to delete snapshot\n".to_string();
        if !can_submit_actions {
            text += "[c/FFA500:Must be paused to load a snapshot]"; // `:681`
        }
        return Some(text);
    }
    if last_completed_pass {
        return Some("Left click to take snapshot\n".to_string()); // `:687`
    }
    None
}

/// The snapshot icon's `OnUpdate` icon arm (`:490-499`): a live snapshot shows
/// `Camera_4`, no snapshot on the last-completed pass shows `Camera_7`, and
/// otherwise the icon is left as it was (`None`).
pub fn snapshot_button_icon(
    snapshot: Option<SnapshotState>,
    last_completed_pass: bool,
) -> Option<&'static str> {
    if snapshot.is_some() {
        Some("Images/UI/Camera_4")
    } else if last_completed_pass {
        Some("Images/UI/Camera_7")
    } else {
        None
    }
}

/// The snapshot button's `SetButtonState` gate (`:500`): `Enabled` iff the pass
/// is enabled and either a snapshot exists or this was the last completed pass
/// with no pass running and the generator paused; otherwise `NotVisible`.
pub fn snapshot_button_enabled(
    pass_enabled: bool,
    snapshot: Option<SnapshotState>,
    last_completed_pass: bool,
    current_pass_active: bool,
    paused: bool,
) -> bool {
    pass_enabled && (snapshot.is_some() || (last_completed_pass && !current_pass_active && paused))
}

/// The snapshot icon tint (`:501-508`): `Color.PaleVioletRed` while the
/// snapshot is outdated, `Color.White` otherwise.
pub fn snapshot_icon_color(snapshot: Option<SnapshotState>) -> [u8; 4] {
    if snapshot.is_some_and(|s| s.outdated) {
        [219, 112, 147, 255] // Color.PaleVioletRed
    } else {
        [255, 255, 255, 255] // Color.White
    }
}

/// The snapshot icon's left click (`:476-489`): Alt is inert; with no snapshot
/// it creates one; a non-outdated snapshot resets to it; an outdated snapshot
/// does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotLeftClick {
    Ignore,
    Create,
    Reset,
}

pub fn snapshot_left_click(
    snapshot: Option<SnapshotState>,
    alt_pressed: bool,
) -> SnapshotLeftClick {
    if alt_pressed {
        return SnapshotLeftClick::Ignore;
    }
    match snapshot {
        None => SnapshotLeftClick::Create,
        Some(s) if s.outdated => SnapshotLeftClick::Ignore,
        Some(_) => SnapshotLeftClick::Reset,
    }
}

/// The snapshot icon's right click (`:510-518`): with a snapshot it deletes it,
/// clears the UI pointers and sets `SuppressPassRightClick`; returns whether
/// that path ran (the caller performs the delete + pointer clear).
pub fn snapshot_right_click(snapshot: Option<SnapshotState>) -> bool {
    snapshot.is_some()
}

/// `Enable` (`:690-700`): `Utils.TryOperateInLock(Pass, ...)` around the
/// `!HasCompleted` body (`Pass.Enable()` + `ForceUpdateProgress()`). The lock
/// arm matters: `TryOperateInLock` (`Utils.cs:2966-2971`) is a NO-OP — returns
/// false without running the body — while the pass's own monitor is held, i.e.
/// while this pass is executing on the generation thread (`Controller.CurrentPass
/// == Pass`, the `running` proxy), even if `!HasCompleted`. Returns whether the
/// guard let the state change through; the caller runs the progress refresh (the
/// controller is the screen's seam).
pub fn enable_pass(s: &mut PassState) -> bool {
    if s.completed || s.running {
        return false; // `Utils.cs:2968` no-op; `:694` !HasCompleted
    }
    s.enabled = true; // `:696` Pass.Enable()
    true
}

/// `Disable` (`:702-713`): the same `TryOperateInLock`/`!HasCompleted` guard,
/// then `Pass.Disable()` + `ForceUpdateProgress()` + `Controller.DeleteSnapshot`
/// (`:708-710`). Returns whether it acted; the caller also drops the pass's
/// snapshot state (the element does not own it).
pub fn disable_pass(s: &mut PassState) -> bool {
    if s.completed || s.running {
        return false; // `Utils.cs:2968` no-op; `:706` !HasCompleted
    }
    s.enabled = false; // `:708` Pass.Disable()
    true
}

/// `ToggleHighlight` (`:717-728`): flips the pass name in
/// `Config.HighlightedPassNames` and saves the config. Returns the new bit;
/// the caller persists the config (the element does not own the name set).
pub fn toggle_highlight(s: &mut PassState) -> bool {
    s.highlighted = !s.highlighted;
    s.highlighted
}

/// The pass row's left-click dispatch (`:520-542`): only the element itself
/// (not a bubbling child) and not while space is held; Alt toggles the
/// highlight (then re-applies the hover colours), a disabled pass enables via
/// the range-click event, and an enabled pass runs to the end of the pass with
/// `Controller.TryRunToEndOfPass(pass, !PressingShift())` where the second
/// argument is `bool useSnapshots = true` (`WorldGenerator.cs:318`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassLeftClick {
    /// `evt.Target != this` or `spaceWasPressed` (`:522`).
    Ignore,
    /// Alt held: `ToggleHighlight` + `SetColorsToHovered()` (`:524-528`).
    ToggleHighlight,
    /// Disabled: `RangePassClickEvent(x => x.Enable())` (`:529-536`).
    Enable,
    /// Enabled: `Controller.TryRunToEndOfPass(pass, useSnapshots = !shift)`
    /// (`:535-540`; `WorldGenerator.cs:318`). NOTE: the bool holds C#'s
    /// `useSnapshots` (true = USE snapshots, reset to the last snapshot at
    /// `:329`), despite its legacy field name.
    RunToEnd { ignore_snapshots: bool },
}

pub fn pass_left_click(
    s: &PassState,
    target_is_self: bool,
    space_pressed: bool,
    alt_pressed: bool,
    shift_pressed: bool,
) -> PassLeftClick {
    if !target_is_self || space_pressed {
        return PassLeftClick::Ignore;
    }
    if alt_pressed {
        return PassLeftClick::ToggleHighlight;
    }
    if !s.enabled {
        return PassLeftClick::Enable;
    }
    PassLeftClick::RunToEnd {
        ignore_snapshots: !shift_pressed,
    }
}

/// The pass row's right-click dispatch (`:543-557`): a right-click following
/// the snapshot icon's delete only clears `SuppressPassRightClick`; otherwise
/// an enabled pass is disabled through the range-click event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassRightClick {
    /// `SuppressPassRightClick` was set: clear it and act no further (`:545-548`).
    ConsumeSuppress,
    /// Enabled pass: `RangePassClickEvent(x => x.Disable())` (`:549-555`).
    Disable,
    /// Disabled pass: nothing (`:549` fails).
    Ignore,
}

pub fn pass_right_click(s: &PassState, suppress: bool) -> PassRightClick {
    if suppress {
        PassRightClick::ConsumeSuppress
    } else if s.enabled {
        PassRightClick::Disable
    } else {
        PassRightClick::Ignore
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TooltipElement.DrawSelf` (`:41-56`): parent-hover gate, null
    /// description → empty string, null title → item 1's name
    /// (`Item.cs:331`), StrongRed10 rarity pin.
    #[test]
    fn the_tooltip_publishes_only_under_the_parent_hover() {
        assert_eq!(tooltip_publish(false, Some("T"), Some("D")), None);
        assert_eq!(
            tooltip_publish(true, Some("T"), Some("D")),
            Some(("T".to_string(), "D".to_string()))
        );
        assert_eq!(
            tooltip_publish(true, Some("T"), None),
            Some(("T".to_string(), String::new())),
            "null description becomes \"\" (`:48-51`)"
        );
        // c2638: a null nameOverride keeps `Item.Name = _nameOverride ??
        // Lang.GetItemNameValue(type)` (`Item.cs:331`) with the fake item
        // type 1 (`Main.cs:20426`).
        assert_eq!(
            tooltip_publish(true, None, None),
            Some((crate::lang::item_name(FAKE_ITEM_TYPE), String::new())),
            "null nameOverride falls back to item 1's name (`Item.cs:331`)"
        );
        assert_eq!(FAKE_ITEM_TYPE, 1);
        assert!(TOOLTIP_IGNORES_MOUSE);
        assert_eq!(TOOLTIP_ITEM_RARITY, 10);
    }

    /// `UIImageButtonWithExtraIcon.DrawSelf` (`:114-144`): ToRectangle
    /// truncation + Inflate(-2,-2), the non-square fit's int truncation and
    /// integer-halved centre shift, square icons untouched.
    #[test]
    fn the_extra_icon_insets_and_aspect_fits_in_ints() {
        // Square icon: only the inset (10.9→10, +2; 40→40-4=36).
        assert_eq!(
            extra_icon_rect([10.9, 20.9, 40.0, 40.0], None, [32, 32]),
            [12, 22, 36, 36]
        );
        // Wide icon 2:1 in a 36x36 box: num3 = 0.5, num4 = 36-18 = 18,
        // H -= 18 → 18, Y += 18/2 = 9 (`:139-142`).
        assert_eq!(
            extra_icon_rect([0.0, 0.0, 40.0, 40.0], None, [64, 32]),
            [2, 11, 36, 18]
        );
        // Tall icon 1:2: num = 0.5, num2 = 18, W → 18, X += 9 (`:132-135`).
        assert_eq!(
            extra_icon_rect([0.0, 0.0, 40.0, 40.0], None, [32, 64]),
            [11, 2, 18, 36]
        );
        // The frame's own size drives the fit, not the texture (`:118-121`).
        assert_eq!(
            extra_icon_rect([0.0, 0.0, 40.0, 40.0], Some([0, 0, 20, 20]), [64, 32]),
            [2, 2, 36, 36]
        );
    }

    /// The icon tint + `SetButtonState` (`:145`, `:833-845`): XNA
    /// truncation on the visibility product, NotVisible zeroes both
    /// visibilities and ignores the mouse.
    #[test]
    fn button_states_and_icon_tints_truncate() {
        assert_eq!(set_button_state(true), (1.0, 0.4, false));
        assert_eq!(set_button_state(false), (0.0, 0.0, true));
        // White * 0.4 = 102 exactly; PaleVioletRed (219,112,147) * 0.4
        // truncates 87.6→87, 44.8→44, 58.8→58.
        assert_eq!(
            extra_icon_tint([255, 255, 255, 255], false, 1.0, 0.4),
            [102, 102, 102, 102]
        );
        assert_eq!(
            extra_icon_tint([219, 112, 147, 255], false, 1.0, 0.4),
            [87, 44, 58, 102]
        );
        assert_eq!(
            extra_icon_tint([219, 112, 147, 255], true, 1.0, 0.4),
            [219, 112, 147, 255]
        );
        // NotVisible: zero tint either way.
        assert_eq!(
            extra_icon_tint([255, 255, 255, 255], true, 0.0, 0.0),
            [0, 0, 0, 0]
        );
    }

    /// `PassIconEntry`'s factories (`:178-228`): the 16×5 bestiary grid,
    /// the 20 px fit's region-width/ASSET-height denominator + 1.2 cap,
    /// and `AddIcon`'s integer-halved centring (`:434-435`).
    #[test]
    fn pass_icons_frame_and_fit_like_the_source() {
        // Icon_Tags_Shadow is 16 cols × 5 rows of 26 px cells (416×130).
        let e = PassIconEntry::from_bestiary_icon(26, [416, 130]);
        assert_eq!(e.region, [260, 26, 26, 26], "26 = col 10, row 1");
        assert_eq!((e.width, e.height), (26, 26));
        assert_eq!(icon_child_offsets(&e), (0, 0));
        // FromItem: a 40×40 sheet fits at 20/40 = 0.5 → 20×20.
        let i = PassIconEntry::from_item(169, [40, 40]);
        assert_eq!((i.width, i.height), (20, 20));
        assert_eq!(icon_child_offsets(&i), (3, 3));
        // The 1.2 cap: a 10×10 region would fit at 2.0 → capped 1.2 → 12.
        let small = PassIconEntry::from_item(1, [10, 10]);
        assert_eq!((small.width, small.height), (12, 12));
        // FromImageFrame("Images/Tiles_3", 5, 45, 1) (`:321`): Frame(45, 1,
        // 5, 0) — the region is 18 wide but the FULL 810 tall, and the fit's
        // else branch divides by the whole asset height (`:215`): num =
        // 20/810, so width truncates to 0 while height stays 20. The quirk
        // is the port.
        let g = PassIconEntry::from_image_frame("Images/Tiles_3", 5, 45, 1, [810, 810]);
        assert_eq!(g.region, [90, 0, 18, 810]);
        assert_eq!(
            (g.width, g.height),
            (0, 20),
            "the asset-height denominator quirk"
        );
        // Odd sizes halve toward zero: (26-21)/2 = 2, not 2.5.
        let odd = PassIconEntry {
            icon: String::new(),
            region: [0; 4],
            width: 21,
            height: 25,
        };
        assert_eq!(icon_child_offsets(&odd), (2, 0));
    }

    /// The colour machine (`:466-468`, `:568-606`): state precedence
    /// running > skipped > completed > disabled > white, the 0.6 search
    /// dim, target border over highlight, disabled lerp+re-multiply order.
    #[test]
    fn pass_colors_follow_the_override_order() {
        let mut s = PassState {
            enabled: true,
            matches_search: true,
            ..Default::default()
        };
        assert_eq!(pass_text_color(&s), [255, 255, 255, 255]);
        s.running = true;
        s.completed = true;
        s.skipped = true; // running wins (`:466`)
        assert_eq!(pass_text_color(&s), [255, 255, 0, 255]);
        s.running = false;
        assert_eq!(pass_text_color(&s), [0, 100, 0, 255]);
        // Skipped is gated on HasCompleted in C# (`:245-255`): without
        // completion the flag is ignored and the pass stays plain white.
        s.completed = false;
        assert_eq!(pass_text_color(&s), [255, 255, 255, 255]);
        s.completed = true;
        s.matches_search = false;
        assert_eq!(
            pass_text_color(&s),
            [0, 60, 0, 153],
            "0.6 truncation incl alpha"
        );
        // Rest pair: (63,82,151)*0.7 = (44,57,105), border (62,81,149).
        let plain = PassState {
            enabled: true,
            matches_search: true,
            ..Default::default()
        };
        let (bg, border) = pass_panel_colors(&plain, false);
        assert_eq!(bg, [44, 57, 105, 178]);
        assert_eq!(border, [62, 81, 149, 178]);
        // Hover + highlight + target: border is the UNdimmed target gold.
        let ht = PassState {
            highlighted: true,
            is_target: true,
            ..plain
        };
        let (bg, border) = pass_panel_colors(&ht, true);
        assert_eq!(bg, [110, 30, 150, 255]);
        assert_eq!(border, [255, 231, 69, 255]);
        // Disabled rest: bg = Lerp(restBg → (80,80,80), 0.5) * 0.7 in that
        // ORDER (`:604`) — XNA byte-space Color.Lerp rides the already-dimmed
        // pair, alpha included. Independent C# bytes: Lerp byte
        // [62,68,92,216] * 0.7 → [43,47,64,151]; border (127)*0.7 = 88.9 → 88.
        let dis = PassState {
            enabled: false,
            ..plain
        };
        let (bg, border) = pass_panel_colors(&dis, false);
        assert_eq!(bg, [43, 47, 64, 151]);
        assert_eq!(border, [88, 88, 88, 178]);
        // Hover disabled: border (150,150,150)*1, bg Lerp(hover bg, (120,)*, 0.5)*1.
        let (hbg, hborder) = pass_panel_colors(&dis, true);
        assert_eq!(hborder, [150, 150, 150, 255]);
        assert_eq!(hbg, [96, 107, 145, 255]);
    }

    /// `MatchesSearch` (`:1370-1377`) + the title/description builders
    /// (`:622-652`): whitespace search matches all, case-insensitive
    /// substring; the description's line order and gates.
    #[test]
    fn search_titles_and_descriptions_match_the_source_strings() {
        assert!(matches_search("Generate Ice Biome", "  "));
        assert!(matches_search("Generate Ice Biome", " ICE "));
        assert!(!matches_search("Generate Ice Biome", "lava"));
        // .NET Framework invariant leaves these three scalars unchanged.
        assert_eq!(lower_invariant("\u{0130}\u{1E9E}\u{212A}"), "\u{0130}\u{1E9E}\u{212A}");
        assert_eq!(lower_invariant("ABC"), "abc");
        assert!(!matches_search("Generate Ice Biome", "\u{212A}"));
        let run = PassState {
            enabled: true,
            matches_search: true,
            ..Default::default()
        };
        assert_eq!(pass_title("Terrain", &run), "Run to Terrain");
        let done = PassState {
            completed: true,
            ..run
        };
        assert_eq!(pass_title("Terrain", &done), "Rerun to Terrain");
        let skip = PassState {
            completed: true,
            skipped: true,
            ..run
        };
        assert_eq!(pass_title("Terrain", &skip), "Skipped: Terrain");
        // Skipped without completion is unreachable in C# (`:245-255`).
        let skip_unfinished = PassState {
            skipped: true,
            ..run
        };
        assert_eq!(pass_title("Terrain", &skip_unfinished), "Run to Terrain");
        assert_eq!(
            pass_description(&skip_unfinished, true, false),
            "Hold shift to ignore snapshots\nRight click to disable\nShift to edit ranges\nAlt click to toggle highlight\n"
        );
        let off = PassState {
            enabled: false,
            ..run
        };
        assert_eq!(pass_title("Terrain", &off), "Disabled: Terrain");
        // Fresh enabled pass, actions allowed: shift line + right-click +
        // ranges + highlight (`:640`, `:646-651`).
        assert_eq!(
            pass_description(&run, true, false),
            "Hold shift to ignore snapshots\nRight click to disable\nShift to edit ranges\nAlt click to toggle highlight\n"
        );
        // Completed + locked: the orange pause line, no click line (`:647`).
        assert_eq!(
            pass_description(&done, false, false),
            "Hold shift to ignore snapshots\n[c/FFA500:Must be paused to rerun or load snapshots]\nAlt click to toggle highlight\n"
        );
        // Disabled fresh pass: left-click-to-enable, no shift line (`:652`).
        assert_eq!(
            pass_description(&off, true, false),
            "Left click to enable\nShift to edit ranges\nAlt click to toggle highlight\n"
        );
    }

    /// The snapshot button's hit rect (`:472`, `:515`, `UIImageButton.cs:31-32`):
    /// right-edge minus 28 px, top 3 px, size from the backing texture.
    #[test]
    fn snapshot_icon_rect_anchors_to_the_right_edge() {
        // x = 10 + 100 - 28 = 82, y = 20 + 3 = 23, size 24×24.
        assert_eq!(
            snapshot_icon_rect([10.0, 20.0, 100.0, 96.0], [24, 24]),
            [82.0, 23.0, 24.0, 24.0]
        );
    }

    /// `Enable`/`Disable` (`:690-713`) sit in `Utils.TryOperateInLock`
    /// (`Utils.cs:2966-2971`): a busy pass monitor is a no-op, and the
    /// `!HasCompleted` guard still blocks a completed pass.
    #[test]
    fn enable_disable_no_op_while_the_pass_runs_or_completed() {
        let mut s = PassState {
            enabled: false,
            ..Default::default()
        };
        // Lock busy (the pass is executing): no-op even though !completed.
        s.running = true;
        assert!(!enable_pass(&mut s), "lock busy → no-op (`Utils.cs:2968`)");
        assert!(!s.enabled);
        // Idle again: the enable lands.
        s.running = false;
        assert!(enable_pass(&mut s));
        assert!(s.enabled);
        // Completed pass: both directions stay blocked.
        s.completed = true;
        assert!(!disable_pass(&mut s), "`!HasCompleted` guard (`:706`)");
        assert!(s.enabled);
        assert!(!enable_pass(&mut s), "`!HasCompleted` guard (`:694`)");
    }
}
