//! The emote draw — `EmoteBubble.Draw` (`:161-186`) and the
//! `UIEmotesMenu` wheel: the seven `EmotesGroupListItem` category lists
//! (`UIEmotesMenu.InitializePage` `:90-97`) stacked in the `UIList` with
//! `ListPadding 14` (`:67`), the pixel `UIScrollbar` (`:70-77`) and the
//! Back panel (`:78-88`). W4-g54 replaces the flat 151-roster stand-in
//! with the C# grouped layout; the rosters + downed gates live in
//! `crate::emotes::build_groups`.

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::push_whole;
use super::uistate::{self, Style};
use super::{color, panel, text};
use crate::assets::Lookups;
use crate::emotes::EmoteGroup;

/// `EmotesGroupListItem.SIZE_PER_EMOTE` (`EmotesGroupListItem.cs:15`) — the
/// `EmoteButton` cell is the sheet's 36x36 frame (`EmoteButton.cs:32-36`), the
/// port's old 44 px stand-in.
pub const CELL: f32 = 36.0;
/// `EmotesGroupListItem._maxEmotesPerRow` (`:21`), hard-overridden to 14 in the
/// ctor (`:25`) — the per-group caps `TryAddingList` passes (10/10/11/8/9/7/8,
/// `UIEmotesMenu.cs:91-97`) are dead.
pub const COLS: usize = 14;
/// `UIList.ListPadding = 14f` (`UIEmotesMenu.cs:67`).
pub const LIST_PADDING: f32 = 14.0;

/// `TITLE_HEIGHT = 20` / `SEPARATOR_HEIGHT = 10` (`EmotesGroupListItem.cs:11-13`)
/// — declared but unused by the ctor, which lays out with 30/36 (`:35`, `:79`).
#[allow(dead_code)] // the C# consts are dead too; kept for the cite
pub const GROUP_TITLE_HEIGHT: f32 = 20.0;
#[allow(dead_code)]
pub const GROUP_SEPARATOR_HEIGHT: f32 = 10.0;

/// `UI.Back` — the Back panel's label key (`UIEmotesMenu.cs:78`'s
/// `UITextPanel<LocalizedText>(Language.GetText("UI.Back"), …)`), the same key
/// the bestiary (`UIBestiaryTest.cs:366`) and achievements panels read.
pub const BACK_KEY: &str = "UI.Back";

/// `UIEmotesMenu.OnActivate`'s outer container (`UIEmotesMenu.cs:30-44`,
/// `:45-52`): a **590 px wide** box — centred, `Top 220 / Height −220` in the
/// menu and `Top 120 / Height −120` in-game (`:39-41`'s else arm). The port
/// reaches the wheel only from the in-game inventory (`clicks.rs`), so the
/// in-game branch is the live one; the menu split stays for parity.
pub fn panel_rect(screen: Vec2, in_game: bool) -> [f32; 4] {
    let (top, height) = if in_game {
        (120.0, Style::new(-120.0, 1.0))
    } else {
        (220.0, Style::new(-220.0, 1.0))
    };
    uistate::resolve(
        super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]), // the `UIState` root (`UIState.cs:9-11`)
        Style::px(0.0),                // `Left` unset
        Style::px(top),                // `_outerContainer.Top` (`:39`/`:41`)
        Style::px(590.0),              // `Width.Set(590f, 0f)` (`:49`)
        height,                        // `Height.Set(-120f/-220f, 1f)` (`:40`/`:42`)
        0.5,                           // `HAlign = 0.5f` (`:52`)
        0.0,
        0.0,
        0.0,
        // A08-0322: `MaxWidth = StyleDimension.Fill` (`UIElement.cs:33,318-321`)
        // — the root's width (screen.x), not a 590 constant, so a logical
        // screen narrower than 590 clamps the panel to the screen.
        screen.x,
        [0.0; 4],
    )
}

/// The `_container` `UIPanel` (`UIEmotesMenu.cs:55-61`): `Width (0, 1)`,
/// `Height (-110, 1)` of the outer container, `BackgroundColor
/// (33, 43, 79) * 0.8`, `PaddingTop = 0` over the `UIPanel`'s 12 px
/// `SetPadding` (`UIPanel.cs:32`).
pub fn container_rect(panel: &[f32; 4]) -> [f32; 4] {
    [panel[0], panel[1], panel[2], panel[3] - 110.0]
}

/// The container's inner rect — the 12 px corner padding with `PaddingTop`
/// zeroed (`UIEmotesMenu.cs:59`, `UIElement.cs:298-302`).
pub fn container_inner(panel: &[f32; 4]) -> [f32; 4] {
    uistate::inner(container_rect(panel), [12.0, 0.0, 12.0, 12.0])
}

/// The `UIList` (`UIEmotesMenu.cs:62-69`): `InitializePage` sets
/// `Width (-25, 1)` unconditionally (`:63`); `Width (0, 1)` is set ONLY by
/// `Recalculate`'s detach branch (`:289-294`), i.e. after an attached
/// scrollbar stops being scrollable. A page that fits never attaches
/// (`SetView` clamps `viewSize` to `maxViewSize`, so `CanScroll` is false on
/// the first `Recalculate`), so `scrollbar_attached == false` keeps `-25`.
/// `Height (-50, 1)`, `Top 50`, `HAlign 0.5` — resolved against the
/// container's INNER rect.
pub fn list_rect(panel: &[f32; 4], _scrollbar_attached: bool) -> [f32; 4] {
    list_rect_detached(panel, false)
}

/// A08-0323 — the same `UIList` rect with `UIEmotesMenu.Recalculate`'s
/// attach->detach latch (`UIEmotesMenu.cs:289-294`): after an attached
/// scrollbar stops being scrollable the list takes `Width(0, 1)` (full inner
/// width, 25 px wider) until a later re-attach restores `Width(-25, 1)`
/// (`:295-300`). A page that never attached keeps `-25` (`:63`), which is
/// the `detached == false` default.
pub fn list_rect_detached(panel: &[f32; 4], detached: bool) -> [f32; 4] {
    let inner = container_inner(panel);
    let width = if detached {
        Style::new(0.0, 1.0)
    } else {
        Style::new(-25.0, 1.0)
    };
    uistate::resolve(
        inner,
        Style::px(0.0),
        Style::px(50.0),
        width,
        Style::new(-50.0, 1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        inner[2],
        [0.0; 4],
    )
}

/// The `UIScrollbar` (`UIEmotesMenu.cs:70-77`): `Width 20`
/// (`UIScrollbar.cs:59`), `Height (-20, 1)`, `HAlign 1`, `VAlign 1`,
/// `Top -5`, a child of the `_container` panel — resolved against the
/// container's inner rect.
pub fn scrollbar_rect(panel: &[f32; 4]) -> [f32; 4] {
    let inner = container_inner(panel);
    uistate::resolve(
        inner,
        Style::px(0.0),
        Style::px(-5.0),
        Style::px(20.0),
        Style::new(-20.0, 1.0),
        1.0,
        1.0,
        0.0,
        0.0,
        20.0, // `MaxWidth.Set(20f, 0f)` (`UIScrollbar.cs:60`)
        [0.0; 4],
    )
}

/// The ctor's row count (`EmotesGroupListItem.cs:30-34`):
/// `emotes.Length / 14`, `+1` when the remainder is non-zero.
pub fn group_row_count(emote_count: usize) -> usize {
    let mut rows = emote_count / COLS;
    if emote_count % COLS != 0 {
        rows += 1;
    }
    rows
}

/// The group item's height (`EmotesGroupListItem.cs:35`):
/// `Height.Set(30 + 36 * rows, 0f)` — the 30 px header band plus the rows.
pub fn group_height(emote_count: usize) -> f32 {
    30.0 + CELL * group_row_count(emote_count) as f32
}

/// `UIList.RecalculateChildren` (`UIList.cs:116-128`): the items stack at
/// cumulative `Top`s with `ListPadding` after EACH item — including the
/// last — when there is more than one (`num2 = count == 1 ? 0 : ListPadding`,
/// `:122`); `_innerListHeight` is the running total (`:127`).
pub fn list_content_height(groups: &[EmoteGroup]) -> f32 {
    let pad = if groups.len() == 1 { 0.0 } else { LIST_PADDING };
    groups
        .iter()
        .map(|g| group_height(g.emotes.len()) + pad)
        .sum()
}

/// Group `i`'s `Top` inside the inner list (the `RecalculateChildren`
/// accumulation, `UIList.cs:119-126`).
pub fn group_top(groups: &[EmoteGroup], i: usize) -> f32 {
    let pad = if groups.len() == 1 { 0.0 } else { LIST_PADDING };
    groups[..i]
        .iter()
        .map(|g| group_height(g.emotes.len()) + pad)
        .sum()
}

/// The scroll range — `UIScrollbar.ViewPosition`'s clamp
/// (`UIScrollbar.cs:45`: `maxViewSize - viewSize`), with `SetView`'s
/// `viewSize = Clamp(viewSize, 0, maxViewSize)` (`:74`) folding a
/// shorter-than-viewport list to 0.
pub fn max_scroll(groups: &[EmoteGroup], list: &[f32; 4]) -> f32 {
    (list_content_height(groups) - list[3]).max(0.0)
}

/// `UIEmotesMenu.Recalculate`'s attach machine (`UIEmotesMenu.cs:285-303`):
/// the scrollbar attaches iff `CanScroll` (`UIScrollbar.cs:49`:
/// `_maxViewSize != _viewSize` — after `SetView`'s clamp that is
/// `content > viewport`), and the list width follows.
pub fn scrollbar_attaches(groups: &[EmoteGroup], panel: &[f32; 4]) -> bool {
    let full = list_rect(panel, false);
    list_content_height(groups) > full[3]
}

/// Group `i`'s rect on screen — the inner-list `Top` lifted by the
/// scrollbar (`UIList.DrawSelf` `:179-182`: `_innerList.Top = -GetValue()`),
/// `Width (0, 1)` of the list (`EmotesGroupListItem.cs:36`).
pub fn group_rect(list: &[f32; 4], groups: &[EmoteGroup], i: usize, scroll: f32) -> [f32; 4] {
    [
        list[0],
        list[1] + group_top(groups, i) - scroll,
        list[2],
        group_height(groups[i].emotes.len()),
    ]
}

/// The header container (`EmotesGroupListItem.cs:37-42`): `Height 30`,
/// `Width (-20, 1)`, `HAlign 0.5` — 10 px in from each side of the group item.
/// The separator (`VAlign 1`, `:45-51`) and the title (`VAlign 1`, `Top -6`,
/// `:52-57`) hang off its bottom edge.
pub fn group_header_rect(group: &[f32; 4]) -> [f32; 4] {
    [group[0] + 10.0, group[1], group[2] - 20.0, 30.0]
}

/// The header separator's tint (`EmotesGroupListItem.cs:50`):
/// `Color.Lerp(Color.White, new Color(63, 65, 151), 0.85f) * 0.9f` — the
/// creation screens' separator colour (`uistate::CREATION_SEPARATOR_COLOR`).
pub fn group_separator_color() -> [u8; 4] {
    let lerped = super::char_creation::lerp_rgb([255, 255, 255, 255], [63, 65, 151, 255], 0.85);
    color::mul(lerped, 0.9)
}

/// Emote `i`'s button offset inside the group item
/// (`EmotesGroupListItem.cs:58-81`): `Top = 30 + row*36 + 6` (`num2 = 6f`,
/// `:58`/`:79`), `Left = 36*col - num6` with `num6` hard-overwritten to `-16f`
/// (`:74`) — the `num5` centring computation (`:64-73`) is dead code in the
/// C#, every row starts 16 px in. Returns `[top, left]`.
pub fn group_button_top_left(i: usize) -> [f32; 2] {
    let row = (i / COLS) as f32; // `num3` (`:62`)
    let col = (i % COLS) as f32; // `num4` (`:63`)
    [30.0 + row * CELL + 6.0, col * CELL + 16.0]
}

/// The `EmoteButton`'s own rect — `Width/Height = GetFrame().Width/Height`
/// (`EmoteButton.cs:27-29`): the 34x28 `Extra_48` frame at the group-relative
/// offset, `HAlign/VAlign 0` (`EmotesGroupListItem.cs:77-78`).
pub fn button_rect(group: &[f32; 4], i: usize) -> [f32; 4] {
    let [top, left] = group_button_top_left(i);
    [group[0] + left, group[1] + top, 34.0, 28.0]
}

/// `CompareTo` (`EmotesGroupListItem.cs:87-94`): groups sort by `_groupIndex`
/// (`UIList.UpdateOrder`'s `Sort`, `UIList.cs:145-156`). `build_groups`
/// already emits them in index order; the comparator is the pin.
pub fn compare_group_order(a: i32, b: i32) -> std::cmp::Ordering {
    a.cmp(&b)
}

/// The wheel element latched by a left press (`LastDown`): the card's
/// `EmoteButton` or the Back panel. `UserInterface.HandleClick` fires their
/// `OnLeftClick` only on the release while the pointer is still inside the
/// element (`UserInterface.cs:247-255`; A08-0033).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelClick {
    Back,
    Card(i32),
}

/// The emote id under the cursor — the `GetElementAt` walk
/// (`UIElement.cs:324-352`): the point must be inside the `UIList`'s own
/// rect to descend (the parent chain gates), then inside a group item, then
/// inside the 34x28 `EmoteButton` rect (`ContainsPoint` `:354-357`, the
/// truncated `Rectangle.Contains`). A button straddling the list's edge is
/// hittable in its visible part — the scissor clips the DRAW, not the hit.
/// The fix/emote-hover-and-spawn centred-lattice helper `pub fn grid_origin`
/// (the draw and hit test used to share one origin) folded into the grouped
/// `EmotesGroupListItem` lattice at W4-g54: `group_button_top_left` is now
/// the single origin — no second grid is kept here.
///
/// c2479 — every gate is `UIElement.ContainsPoint` (`UIElement.cs:360-363`):
/// `_dimensions.ToRectangle().Contains(point.ToPoint())` truncates BOTH the
/// rect (`CalculatedStyle.ToRectangle`, `:15-18`) and the point to ints, so
/// the list, the group item and the button all go through the shared
/// truncating [`super::in_rect`] (not float edge compares; the half-pixel
/// centred list at 1280x720 is x = 369.5, C# covers x in 369..910).
pub fn card_at(screen: Vec2, mouse: Vec2, groups: &[EmoteGroup], scroll: f32) -> Option<i32> {
    card_at_detached(screen, mouse, groups, scroll, false)
}

/// A08-0323 — [`card_at`] with the per-open scrollbar detach latch: after an
/// attached scrollbar detaches, `UIEmotesMenu.Recalculate` sets the list
/// `Width(0, 1)` (`UIEmotesMenu.cs:289-294`), moving the centred list 12.5 px
/// left and widening its hit rect (and the group lattice inside it).
pub fn card_at_detached(
    screen: Vec2,
    mouse: Vec2,
    groups: &[EmoteGroup],
    scroll: f32,
    detached: bool,
) -> Option<i32> {
    let panel = panel_rect(screen, true);
    let list = list_rect_detached(&panel, detached);
    // A08-0121: `UIList.DrawSelf` -> `Recalculate` -> `SetView` clamps
    // `_viewPosition` to the live `[0, maxViewSize - viewSize]`
    // (`UIList.cs:132-138,179-186`, `UIScrollbar.cs:72-78`); the hit walk
    // reads the clamped value, so a shrunk range cannot shift the lattice.
    let scroll = scroll.clamp(0.0, max_scroll(groups, &list));
    if !super::in_rect(mouse, list) {
        return None;
    }
    for (i, g) in groups.iter().enumerate() {
        let gr = group_rect(&list, groups, i, scroll);
        if !super::in_rect(mouse, gr) {
            continue;
        }
        for (j, &id) in g.emotes.iter().enumerate() {
            let br = button_rect(&gr, j);
            if super::in_rect(mouse, br) {
                return Some(id);
            }
        }
    }
    None
}

/// The wheel's Back panel — `UIEmotesMenu.cs:78-84`: `Width(-10, 0.5)`,
/// `Height(50, 0)`, `VAlign 1`, `HAlign 0.5`, `Top(-45)`. `StyleDimension`
/// is `Pixels + Percent*parent` (`uistate.rs:20-23`), so the width is
/// `-10 + 0.5*panelW`, not `(panelW - 10)*0.5` (5 px narrower than the box
/// would be otherwise). The bestiary's `back_rect` is the same box with
/// `Top(-25)` (`UIBestiaryTest.cs:371`), so the wheel keeps its own — reusing
/// the bestiary's put the label 20 px low.
pub fn back_rect(panel: &[f32; 4]) -> [f32; 4] {
    let w = panel[2] * 0.5 - 10.0;
    [
        panel[0] + (panel[2] - w) * 0.5,
        panel[1] + panel[3] - 45.0 - 50.0,
        w,
        50.0,
    ]
}

/// `back_hit` against *this* panel (`UIEmotesMenu.cs:78-86`'s Back) — the
/// bestiary twin reads the bestiary container, so the wheel keeps its own.
pub fn back_hit(panel: &[f32; 4], mouse: Vec2) -> bool {
    // `UITextPanel` is a plain `UIElement`, so the hit test is
    // `UIElement.ContainsPoint` (`UIElement.cs:354-357`): the int-truncated,
    // half-open `Rectangle.Contains` shared `in_rect` — not a float/inclusive
    // four-edge compare.
    super::in_rect(mouse, back_rect(panel))
}

// --- EmotesGroupListItem (W4-d81 census row 3) ----------------------------------
//
// The port's wheel draws the flat emote roster on the shared 14x36 lattice
// (`draw` below; the group titles/separators are a documented deviation, the
// flat-roster note in the tests). These helpers port the C# group item's
// geometry so the grouped layout can be adopted without re-deriving it.
// Row 2 (`EmoteButton`) is fully landed already: the 20-tick blink counter
// (`crate::emotes::EmoteSystem::button_frame`, `EmoteButton.cs:38-44`), the
// frame pick (`:32-36`, `draw` below), the hover sound-12 edge
// (`app/loop.rs:600-619`, `:77-88`), the border tint + `MouseText` name
// (`:52-75`, `draw` below) and the click's emote+close (`:90-95`,
// `app/clicks.rs:1170-1197`).

// (W4-d81's census copy of the group geometry helpers — `GROUP_TITLE_HEIGHT`,
// `GROUP_SEPARATOR_HEIGHT`, `group_row_count`, `group_height`,
// `group_header_rect`, `group_separator_color`, `group_button_top_left`,
// `compare_group_order` — deduped into the g54 definitions above; the bodies
// were term-identical.)

/// `EmoteBubble.GetPosition`'s entity arm (`EmoteBubble.cs:192-194`):
/// `(entity.Top.X, VisualPosition.Y) + (-direction*width*0.75, 2)` in world
/// px — `Top.X` is the hitbox's horizontal centre. Returns the anchor and
/// the `SpriteEffects.FlipHorizontally` flag (`direction != -1`, `:193`).
/// `VisualPosition.Y` (`position.Y + gfxOffY`, `Player.cs:3362`) is passed
/// in by the caller (`draw` adds `p.gfx_off_y` for the local player);
/// `VisualPosition`'s net offset stays out (PlayerNet carries no gfxOffY).
/// The reverse-gravity arm (`:170-175`) is applied by `draw` after this
/// anchor (`bubble_screen_anchor_grav`).
pub fn bubble_anchor(
    player_x: f32,
    player_y: f32,
    width: f32,
    facing: i32,
) -> ([f32; 2], bool) {
    (
        [
            player_x + width * 0.5 - facing as f32 * width * 0.75,
            player_y + 2.0,
        ],
        facing != -1,
    )
}

/// A08-0346 — the wheel (`UIEmotesMenu`) draws only when the caller allows it
/// AND the menu is open; the layer-1_1-only F11 arm passes `false` (the wheel
/// is layer 12, after the layer-8 hide stop: `Main.cs:47381-47390`,
/// `:47408-47416`).
pub(super) fn wheel_draws(draw_wheel: bool, menu_open: bool) -> bool {
    draw_wheel && menu_open
}

/// The full wheel + bubble draw (`EmoteBubble.DrawAll` + the menu state).
/// The bubbles ride the world→UI transform (`Main.GameViewMatrix.ZoomMatrix`,
/// `DrawInterface_1_1_DrawEmoteBubblesInWorld` `Main.cs:46455-46459`) — the
/// same `(world - camera) * zoom + screen/2` the breath bubbles use
/// (`ui::resources::draw_breath`); before the fix the raw world coordinates
/// went straight into the UI batch, putting every bubble thousands of px
/// offscreen.
///
/// W4-g50: the `91`-synced bubbles anchor on peer players / NPCs /
/// projectiles (`DeserializeNetAnchor`, `EmoteBubble.cs:100-109`) — the
/// resolver walks the three stores by the wire's (kind, index) pair.
/// (`ui::resources::draw_breath`).
///
/// A08-0346: `draw_wheel` is false on the layer-1_1-only F11 arm — the wheel
/// (`UIEmotesMenu`) is drawn by layer 12 (`DrawInterface_12_IngameFancyUI`,
/// `Main.cs:47381-47390`), after the layer-8 hide stop (`:47408-47416`), while
/// the bubbles are layer 1_1 and keep drawing.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    emotes: &crate::emotes::EmoteSystem,
    player: Option<&crate::player::Player>,
    camera: Vec2,
    zoom: f32,
    mouse: Vec2,
    pulse: super::UiPulse,
    local_id: u32,
    remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    npcs: &[crate::npc::Npc],
    projectiles: &crate::projectile::ProjectilePool,
    draw_wheel: bool,
) {
    // The bubbles (`EmoteBubble.Draw`, `EmoteBubble.cs:161-186`).
    if let Some(sheet) = lookups.ui_emote_sheet {
        // A08-0124: `Main.player[Main.myPlayer].gravDir == -1f`
        // (`EmoteBubble.cs:170-175`) flips every bubble vertically, hangs it
        // from a top origin (`origin.Y = 0`) and mirrors its Y about
        // `Main.screenHeight` (`Main.ReverseGravitySupport`, `Main.cs:3358-3366`).
        let reverse_gravity = player.is_some_and(|p| p.grav_dir == -1.0);
        let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
        // `value.Frame(8, EMOTE_SHEET_VERTICAL_FRAMES, …)` — integer division
        // (`Utils.Frame`): 272/8 = 34 wide, 1092/39 = 28 tall.
        let sw = (sheet.width / 8) as f32;
        let sh = (sheet.height / crate::emotes::SHEET_ROWS as u32) as f32;
        // `origin = (frame.Width/2, frame.Height)` (`:169`): the bubble
        // hangs from its bottom centre; under reverse gravity `origin.Y = 0`
        // (`:172`) and the sprite is flipped vertically (`:173`).
        let mut draw_frame = |col: i32, row: i32, anchor: [f32; 2], flip: bool| {
            let x0 = sheet.x as f32 + sw * col as f32;
            let y0 = sheet.y as f32 + sh * row as f32;
            let mut uv = [x0 / aw, y0 / ah, (x0 + sw) / aw, (y0 + sh) / ah];
            if flip {
                uv = crate::render::player_layers::flip_uv(uv, true);
            }
            if reverse_gravity {
                uv = crate::render::player_layers::flip_uv_v(uv, true);
            }
            let pos = [
                anchor[0] - sw * zoom * 0.5,
                if reverse_gravity {
                    anchor[1]
                } else {
                    anchor[1] - sh * zoom
                },
            ];
            r.push_ui_sprite(pos, [sw * zoom, sh * zoom], uv, [1.0; 4]);
        };
        for b in &emotes.bubbles {
            // `GetPosition`'s entity arm (`:192-194`) on the resolved
            // anchor: the local player, a peer snapshot, an NPC or a
            // projectile. An unresolved kind-2 key falls back to the dummy
            // `Main.projectile[1000]` and every unknown kind to the screen
            // centre (A08-0324/A08-0325); only an unresolved kind 0/1 skips.
            let resolved: Option<(f32, f32, f32, i32)> = match b.anchor_kind {
                1 if b.anchor_index == local_id => {
                    // `Player.VisualPosition.Y = position.Y + gfxOffY`
                    // (`Player.cs:3362`): the bubble rides the step lift.
                    // A08-0122: the anchor width is the live `anchor.entity.width`
                    // (`EmoteBubble.cs:194`) — `Player.width` (8 on the Pixie
                    // mount, 14 on the Rat), not the 20 px `WIDTH` constant.
                    player.map(|p| (p.x, p.y + p.gfx_off_y, p.width, p.facing))
                }
                1 => remote_players
                    .get(&b.anchor_index)
                    .map(|p| (p.x, p.y, p.hitbox().2 as f32, p.facing)),
                // A08-0123: the bubble anchors on the NPC entity
                // (`EmoteBubble.cs:194`), not on a list slot — resolve the
                // stable `Npc.uid` so a death-compaction cannot re-target it.
                0 => npc_bubble_anchor(npcs, b.anchor_index),
                // The live `anchor.entity.width` is `Projectile.w` (the
                // per-kind box from the base row, `projectile.rs:1486`): it
                // feeds both `Top.X`'s centre and the `-direction*w*0.75`
                // shift, so no 16 px stand-in is needed.
                // The facing is `Projectile.direction` (`EmoteBubble.cs:193-194`
                // reads `anchor.entity.direction`), not a velocity sign: 0
                // keeps the 0.75*w shift at zero and still flips (`0 != -1`).
                // The anchor is the full 32-bit `ProjectileKey`: resolve it like
                // C# `((ProjectileKey)reader.ReadInt32()).TryGetActive(out proj)`
                // (`MessageBuffer.cs:3506-3508`) — unpack spawner/index/generation
                // and require the active slot to match, not a raw slot index.
                2 => projectiles
                    .resolve_active_key(b.anchor_index as i32)
                    .and_then(|slot| projectiles.slots().get(slot))
                    .map(|p| (p.pos.x, p.pos.y, p.w, p.direction)),
                _ => None,
            };
            let (mut anchor, flip0) = if let Some((ex, ey, ew, ef)) = resolved {
                let (world0, flip0) = bubble_anchor(ex, ey, ew, ef);
                // `GetPosition` already subtracts `Main.screenPosition`
                // (`EmoteBubble.cs:188-205`, the entity arm `:192-194`), then
                // `Draw` floors the SCREEN-space position before the ZoomMatrix:
                // `position = position.Floor()` (`EmoteBubble.cs:165-166`).
                (
                    bubble_screen_anchor_grav(world0, camera, zoom, screen, reverse_gravity),
                    flip0,
                )
            } else if b.anchor_kind == 2 {
                // A08-0325: a stale/inactive kind-2 `ProjectileKey` anchors on
                // the dummy `Main.projectile[1000]` (`MessageBuffer.cs:3506-3508`),
                // the default-constructed `Projectile` (`Entity.cs:20-24`:
                // position 0,0, width 0, direction 1). The port's pool has no
                // slot 1000 (`MAX_PROJECTILES = 1000`), so the tuple is a const.
                let (ex, ey, ew, ef) = DUMMY_PROJECTILE_ANCHOR;
                let (world0, flip0) = bubble_anchor(ex, ey, ew, ef);
                (
                    bubble_screen_anchor_grav(world0, camera, zoom, screen, reverse_gravity),
                    flip0,
                )
            } else if b.anchor_kind >= 3 {
                // A08-0324: `MessageBuffer.cs:3511-3513`'s default arm builds
                // `new WorldUIAnchor()` (`AnchorType.None`), whose `GetPosition`
                // (`EmoteBubble.cs:201-204`) is the screen centre with
                // `SpriteEffects.None`.
                (screen_centre_anchor(screen, reverse_gravity), false)
            } else {
                continue;
            };
            // The pop gate: the first/last 6 ticks draw the closed shell
            // (`:167`, `EmoteBubble::popping`/`shell_column`). The shell
            // draws FIRST with the original flip at the unshifted anchor
            // (`:176`), and the pop frames skip the second draw (`:177-185`)
            // before the 87/89 adjustment.
            let popping = b.popping();
            draw_frame(b.shell_column(), 0, anchor, flip0);
            if popping {
                continue;
            }
            // `if (!flag && emote >= 0)` (`EmoteBubble.cs:177`): the second
            // (emote-sprite) draw is skipped for a negative emote id — the old
            // unconditional path fed `emote_frame()` a negative column/row
            // (`(emote*2)%8+frame`, `1+emote/4`). The `-1` NPC-head arm
            // (`:227-240`) is not ported.
            if b.emote < 0 {
                continue;
            }
            // The 87/89 un-flip (`:179-183`, `crate::emotes::bubble_unflips`):
            // the confused/sleep emotes keep their orientation and shift
            // 4 px right instead — applied AFTER the shell and AFTER the
            // Floor, on the pre-zoom position (`position.X += 4f`,
            // `EmoteBubble.cs:182`), so 4*zoom in the port's post-zoom anchor.
            let mut flip = flip0;
            if crate::emotes::bubble_unflips(b.emote, flip) {
                flip = false;
                anchor[0] += 4.0 * zoom;
            }
            // The emote sprite: column `emote*2%8 + frame`, row `1 + emote/4`
            // (`:184`, `EmoteBubble::emote_frame`).
            let (col, row) = b.emote_frame();
            draw_frame(col, row, anchor, flip);
        }
    }
    // The wheel (`UIEmotesMenu`): the container panel + the grouped list.
    // A08-0346 — layer 12 (`IngameFancyUI`), skipped by the layer-8 F11 stop.
    if !wheel_draws(draw_wheel, emotes.menu_open) {
        return;
    }
    let panel = panel_rect(screen, true);
    let container = container_rect(&panel);
    // `UIPanel.DrawSelf` (`UIPanel.cs:68-77`): the 9-slice background then
    // border; `BackgroundColor = new Color(33, 43, 79) * 0.8f`
    // (`UIEmotesMenu.cs:58`), border the `UIPanel` default black.
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_bg,
        container,
        color::tint(color::mul([33, 43, 79, 255], 0.8)),
    );
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        container,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );
    let groups = &emotes.groups;
    let attached = scrollbar_attaches(groups, &panel);
    // A08-0323: `UIEmotesMenu.Recalculate`'s detach latch widens the list to
    // `Width(0, 1)` after an attached scrollbar stops scrolling.
    let list = list_rect_detached(&panel, emotes.scrollbar_state.detached());
    // A08-0121: `UIList.DrawSelf` calls `Recalculate` -> `SetView` every
    // frame (`UIList.cs:132-138,179-186`, `UIScrollbar.cs:72-78`), clamping
    // `_viewPosition` to the live range; the list draw and hit-test read
    // that clamped value (`_scrollbar.GetValue()`), not a stale scroll.
    let scroll = emotes.scroll.clamp(0.0, max_scroll(groups, &list));
    let hovered = card_at_detached(
        screen,
        mouse,
        groups,
        scroll,
        emotes.scrollbar_state.detached(),
    );
    // The `UIList`'s `OverflowHidden` scissor (`UIList.cs:59`,
    // `UIElement.cs:222-237`): the groups draw shifted by the scrollbar and
    // clip at the list's edges.
    r.push_clip(list);
    for (i, g) in groups.iter().enumerate() {
        let gr = group_rect(&list, groups, i, scroll);
        // `UIInnerList.DrawChildren`'s AABB gate (`UIList.cs:27`): a group
        // fully off the list draws nothing.
        if gr[1] + gr[3] <= list[1] || gr[1] >= list[1] + list[3] {
            continue;
        }
        draw_group(r, lookups, &gr, g, emotes, hovered);
    }
    r.pop_clip();
    // The scrollbar (`UIEmotesMenu.Recalculate`'s attach, `:285-303`):
    // `SetView(listInnerHeight, innerListHeight)` (`UIList.cs:130-136`),
    // drawn at the live `_viewPosition`. `UIEmotesMenu.cs:70-76` builds
    // `new UIScrollbar()` — the default **Blue** theme (`Images/UI/Scrollbar`,
    // `UIScrollbar.cs:103-124`), not the cyan `Scrollbar2`. The handle is
    // `White * ((_isDragging || _isHoveringOverHandle) ? 1f : 0.85f)`
    // (`UIScrollbar.cs:114-123`): both flags ride `EmoteSystem`, updated by
    // the App's hover tick (`UIScrollbar.DrawSelf`'s `_isHoveringOverHandle`
    // update + sound-12 enter edge, `:116-121`, and `emote_scroll_drag`).
    if attached {
        let sb = scrollbar_rect(&panel);
        let view = list[3];
        let max_view = list_content_height(groups);
        panel::draw_scrollbar_themed(
            r,
            lookups,
            sb,
            view,
            max_view,
            scroll,
            false,
            lookups.ui_scrollbar_blue,
            panel::scrollbar_handle_tint(emotes.scroll_dragging, emotes.scroll_handle_hover)[0],
        );
    }
    // The Back panel (`UIEmotesMenu.cs:78-87`): `UITextPanel<LocalizedText>(
    // Language.GetText("UI.Back"), 0.7f, large: true)` with
    // `Width(-10, 0.5)`, `Height(50, 0)`, `VAlign 1`, `HAlign 0.5` and
    // **`Top(-45)`** — the wheel's own -45, not the bestiary's -25. The label
    // goes through `lang::text` like the bestiary's and the achievements'
    // panels do, never a literal. `large: true` measures the DeathText font
    // (`UITextPanel.cs:80-90`, `:126-133`) unscaled — the same measurement
    // `text::large_text_width` gives the bestiary's Back (`bestiary.rs:1431`);
    // `draw_text_panel` applies the 0.7 `text_scale` exactly once.
    let back = back_rect(&panel);
    // `FadedMouseOut` (`UIEmotesMenu.cs:318-322`) stores
    // `new Color(63, 82, 151) * 0.8f` on the panel, so after the first
    // hover-out the Back panel keeps that restore (`fat_button_style_after_hover_out`)
    // for the rest of the state's life; the ctor's `*0.7` draws only before it.
    let style = if emotes.back_faded {
        super::cards::fat_button_style_after_hover_out()
    } else {
        super::cards::fat_button_style()
    };
    let label = crate::lang::text(BACK_KEY);
    let text_w = text::large_text_width(r, lookups, &label);
    super::uistate::draw_text_panel(
        r,
        lookups,
        back,
        &style,
        &label,
        text_w,
        back_hit(&panel, mouse),
    );
    // The hovered emote's name (`EmoteButton.DrawSelf` `:70-74`):
    // `"/" + Language.GetTextValue("EmojiName." + EmoteID.Search.GetName(id))`
    // through `Main.instance.MouseText(...)`, which only queues the text:
    // `Main.DrawPendingMouseText` (`Main.cs:46185-46198`) paints it AFTER the
    // whole interface, so the port draws it last here (after the Back panel).
    if let Some(id) = hovered {
        if let Some((_, name)) = crate::emotes::EMOTE_NAMES.iter().find(|(i, _)| *i == id) {
            let label = format!("/{}", crate::lang::text(&format!("EmojiName.{name}")));
            super::tooltip::draw_mouse_text(r, lookups, mouse, &label, screen, pulse);
        }
    }
}

/// `EmoteBubble.Draw`'s screen anchor: `GetPosition` returns
/// `world - Main.screenPosition` (`EmoteBubble.cs:194`), `Draw` floors that
/// screen-space position (`:165-166`) and the SpriteBatch's ZoomMatrix scales
/// it around the screen centre — `floor(w - camera) * zoom + screen/2`.
fn bubble_screen_anchor(world: [f32; 2], camera: Vec2, zoom: f32, screen: Vec2) -> [f32; 2] {
    [
        (world[0] - camera.x).floor() * zoom + screen.x * 0.5,
        (world[1] - camera.y).floor() * zoom + screen.y * 0.5,
    ]
}

/// A08-0124 — `EmoteBubble.Draw`'s reverse-gravity arm (`EmoteBubble.cs:170-175`):
/// `Main.ReverseGravitySupport(position)` (`Main.cs:3358-3366`) mirrors the
/// pre-zoom screen Y about `Main.screenHeight`. In the port's screen-centred
/// anchor (`floor(w - camera) * zoom + screen/2` = `(w - camera) * zoom + H/2`)
/// reflecting `H/2 + dy` about `H` negates the centre offset, so the anchor
/// is `screen.y - anchor.y` for any zoom (same as `combat_text::screen_base_y`
/// / the health-bar mirror at UI scale 1).
fn bubble_screen_anchor_grav(
    world: [f32; 2],
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    reverse_gravity: bool,
) -> [f32; 2] {
    let mut a = bubble_screen_anchor(world, camera, zoom, screen);
    if reverse_gravity {
        a[1] = screen.y - a[1];
    }
    a
}

/// A08-0325 — `MessageBuffer.cs:3506-3508`'s fallback anchor
/// `Main.projectile[1000]`: the default-constructed `Projectile` (`Entity.cs:20-24`
/// gives `position = (0, 0)`, `width = 0`, `direction = 1`; `Projectile` adds
/// no ctor overrides). Tuple `(x, y, width, direction)` for `bubble_anchor`.
const DUMMY_PROJECTILE_ANCHOR: (f32, f32, f32, i32) = (0.0, 0.0, 0.0, 1);

/// A08-0324 — `EmoteBubble.GetPosition`'s default arm (`EmoteBubble.cs:201-204`):
/// `(Main.screenWidth, Main.screenHeight) / 2f` with `SpriteEffects.None`.
/// `Draw` floors it (`:165-166`) and runs the reverse-gravity mirror after
/// (`:170-175`, `Main.cs:3358-3366`); the screen centre is fixed under the
/// ZoomMatrix, so the result is the final screen-space anchor.
fn screen_centre_anchor(screen: Vec2, reverse_gravity: bool) -> [f32; 2] {
    let mut a = [(screen.x * 0.5).floor(), (screen.y * 0.5).floor()];
    if reverse_gravity {
        a[1] = screen.y - a[1];
    }
    a
}

/// A08-0123 — the NPC a kind-0 bubble anchors on (`EmoteBubble.cs:194` keeps
/// the entity object, not a list slot). Local bubbles carry the stable
/// `Npc.uid` (`NPC.whoAmI` stand-in), so the death-compaction `retain` cannot
/// re-target the bubble. A net-synced client roster carries no uids (all
/// zero), so it still resolves the wire index as before.
fn npc_bubble_anchor(npcs: &[crate::npc::Npc], anchor: u32) -> Option<(f32, f32, f32, i32)> {
    let n = npcs
        .iter()
        .find(|n| n.uid != 0 && n.uid == anchor)
        .or_else(|| {
            npcs.iter()
                .all(|n| n.uid == 0)
                .then(|| npcs.get(anchor as usize))
                .flatten()
        })?;
    let (w, _) = n.size();
    Some((n.x, n.y, w, n.facing))
}

/// `EmoteButton.DrawSelf`'s border destination (`EmoteButton.cs:60`, `:69`):
/// the border texture draws at `vector - Vector2.One * 2f` with
/// `origin = frame.Size() / 2f` (the 34x28 EMOTE frame → (17,14), not the
/// 36x30 border's own half-size), so the top-left is
/// `centre - 2 - frame/2 = centre - (19,16)` and the size is the border's.
fn border_dst(centre: [f32; 2], frame: [f32; 2], size: [f32; 2]) -> [f32; 4] {
    [
        centre[0] - 2.0 - frame[0] * 0.5,
        centre[1] - 2.0 - frame[1] * 0.5,
        size[0],
        size[1],
    ]
}

/// One `EmotesGroupListItem`: the header separator + localized title, then
/// the `EmoteButton` lattice (`EmotesGroupListItem.cs:37-84`).
fn draw_group(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    gr: &[f32; 4],
    g: &EmoteGroup,
    emotes: &crate::emotes::EmoteSystem,
    hovered: Option<i32>,
) {
    let header = group_header_rect(gr);
    // The separator (`:45-51`): `Width (0, 1)`, `VAlign 1`, `HAlign 0.5` —
    // the header's bottom edge, the sheet's own 4 px height
    // (`UIHorizontalSeparator.cs:28`).
    panel::draw_horizontal_separator(
        r,
        lookups,
        header[0],
        header[1] + header[3] - 4.0,
        header[2],
        color::tint(group_separator_color()),
    );
    // The title (`:53-58`): `UIText(groupTitle)` — scale 1, small
    // (`UIText.cs:82`), `VAlign 1`, `HAlign 0.5`, `Top -6`; `MinWidth =
    // textSize.X`, `MinHeight = textSize.Y = 16` (`UIText.cs:186-189`).
    // `DrawSelf` (`:126-159`): `position.Y -= 2*scale`, `TextOriginX 0.5`
    // centres against the (text-width) box, `TextOriginY 0`.
    let title = crate::lang::text(g.title_key);
    let tw = text::hud_text_width(r, lookups, &title, 1.0);
    let tx = header[0] + (header[2] - tw) * 0.5;
    let ty = header[1] + header[3] - 6.0 - 16.0 - 2.0;
    text::border_string(r, lookups, tx, ty, [1.0; 4], &title);
    // The buttons.
    let Some(sheet) = lookups.ui_emote_sheet else {
        return;
    };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    // The button's true frame size (`EmoteButton`'s ctor `:27-29` reads
    // `GetFrame().Width/Height` — 34x28).
    let sw = (sheet.width / 8) as f32;
    let sh = (sheet.height / crate::emotes::SHEET_ROWS as u32) as f32;
    for (j, &id) in g.emotes.iter().enumerate() {
        let br = button_rect(gr, j);
        // `DrawSelf` (`EmoteButton.cs:52-75`): `vector = Position + Size/2`.
        let cx = br[0] + br[2] * 0.5;
        let cy = br[1] + br[3] * 0.5;
        let hover = hovered == Some(id);
        // The shell frame (column 1, row 0 — `:58-59`), the emote frame,
        // then the border — black idle, `Main.OurFavoriteColor` (255,231,69,
        // `Main.cs:892`) hovered, at `vector - One*2` (`:69`).
        let shell_x0 = sheet.x as f32 + sw;
        let shell_y0 = sheet.y as f32;
        let shell_uv = [
            shell_x0 / aw,
            shell_y0 / ah,
            (shell_x0 + sw) / aw,
            (shell_y0 + sh) / ah,
        ];
        r.push_ui_sprite(
            [cx - sw * 0.5, cy - sh * 0.5],
            [sw, sh],
            shell_uv,
            [1.0; 4],
        );
        // `GetFrame` (`:32-36`): `emote%4*2 + (frameCounter >= 10)`,
        // row `emote/4 + 1` — the second frame is the idle blink,
        // not the hover pick.
        let fcol = (id % 4) * 2 + emotes.button_frame();
        let frow = 1 + id / 4;
        let x0 = sheet.x as f32 + sw * fcol as f32;
        let y0 = sheet.y as f32 + sh * frow as f32;
        let uv = [x0 / aw, y0 / ah, (x0 + sw) / aw, (y0 + sh) / ah];
        r.push_ui_sprite(
            [cx - sw * 0.5, cy - sh * 0.5],
            [sw, sh],
            uv,
            [1.0; 4],
        );
        // The border (`Images/UI/EmoteBubbleBorder`, 36x30,
        // `EmoteButton.cs:25`/`:69`).
        if let Some(border) = lookups.ui_emote_border {
            let tint = if hover {
                [255.0 / 255.0, 231.0 / 255.0, 69.0 / 255.0, 1.0]
            } else {
                [0.0, 0.0, 0.0, 1.0]
            };
            // The border origin is the EMOTE FRAME's half-size (17,14), not
            // the border's own (18,15): `EmoteButton.cs:60`
            // `origin = frame.Size()/2`, drawn at `vector - One*2` (`:69`)
            // -> top-left = center - (19,16).
            push_whole(
                r,
                lookups,
                &border,
                border_dst(
                    [cx, cy],
                    [sw, sh],
                    [border.width as f32, border.height as f32],
                ),
                tint,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emotes::{EmoteGates, EmoteSystem};

    /// The fresh-world page: 6 groups (Bosses empty), the C# rosters.
    fn fresh_groups() -> Vec<EmoteGroup> {
        crate::emotes::build_groups(&EmoteGates::default())
    }

    #[test]
    fn the_group_item_geometry_follows_the_ctor() {
        // `EmotesGroupListItem.cs:30-35`: ceil(count/14) rows, Height 30+36*n.
        assert_eq!(group_row_count(0), 0);
        assert_eq!(group_row_count(14), 1);
        assert_eq!(group_row_count(15), 2);
        assert_eq!(group_height(14), 66.0);
        assert_eq!(group_height(15), 102.0);
        assert_eq!(group_height(0), 30.0);
        // The header container (`:37-42`): Width (-20, 1), HAlign 0.5.
        let group = [100.0, 50.0, 590.0, 102.0];
        assert_eq!(group_header_rect(&group), [110.0, 50.0, 570.0, 30.0]);
        // The buttons (`:60-87`): Top 30 + row*36 + 6, Left 36*col + 16 —
        // `num6` is hard-overwritten to -16 (`:77`), the centring walk dead.
        assert_eq!(group_button_top_left(0), [36.0, 16.0]);
        assert_eq!(group_button_top_left(13), [36.0, 13.0 * 36.0 + 16.0]);
        assert_eq!(group_button_top_left(14), [72.0, 16.0]);
        // `CompareTo` (`:90-97`) sorts by group index.
        assert_eq!(compare_group_order(1, 2), std::cmp::Ordering::Less);
        assert_eq!(compare_group_order(2, 2), std::cmp::Ordering::Equal);
    }

    #[test]
    fn the_group_separator_tint_is_the_white_to_inventory_lerp() {
        // `EmotesGroupListItem.cs:50`: Lerp(White, (63,65,151), 0.85) * 0.9.
        // Lerp: 255 + (63-255)*0.85 = 91.8 -> 91; 255 + (65-255)*0.85 = 93.5
        // -> 93 (f32 truncation); 255 + (151-255)*0.85 = 166.6 -> 166.
        // *0.9: (81, 83, 149, 229).
        assert_eq!(group_separator_color(), [81, 83, 149, 229]);
    }

    #[test]
    fn g54_the_in_game_container_is_the_c_sharp_split() {
        // `UIEmotesMenu.cs:38-42`'s in-game arm: Top 120, Height -120, and
        // `InitializePage`'s 590-wide box (`:49`) — centred at 1600: x = 505.
        let p = panel_rect(Vec2::new(1600.0, 900.0), true);
        assert_eq!(p, [505.0, 120.0, 590.0, 780.0]);
        // 1280x720: the same box, height 720 - 120 = 600.
        let p = panel_rect(Vec2::new(1280.0, 720.0), true);
        assert_eq!(p, [345.0, 120.0, 590.0, 600.0]);
        // The menu arm (`:35-36`): Top 220 / Height -220.
        let p = panel_rect(Vec2::new(1280.0, 720.0), false);
        assert_eq!(p, [345.0, 220.0, 590.0, 500.0]);
        // The container drops 110 (`:57`), the inner rect keeps the 12 px
        // sides/bottom with PaddingTop 0 (`:59`).
        let c = container_rect(&p);
        assert_eq!(c, [345.0, 220.0, 590.0, 390.0]);
        assert_eq!(container_inner(&p), [357.0, 220.0, 566.0, 378.0]);
    }

    #[test]
    fn g54_the_group_geometry_is_the_ctor_lattice() {
        // `EmotesGroupListItem.cs:30-35`: 29 emotes → 3 rows → 30 + 108 = 138;
        // 6 → 1 row → 66; 14 → exactly 1 row (no remainder bump).
        assert_eq!(group_row_count(29), 3);
        assert_eq!(group_height(29), 138.0);
        assert_eq!(group_row_count(6), 1);
        assert_eq!(group_height(6), 66.0);
        assert_eq!(group_row_count(14), 1);
        assert_eq!(group_height(14), 66.0);
        assert_eq!(group_row_count(15), 2);
        // The button offsets (`:60-87`): i=0 → (36, 16); i=14 wraps to
        // row 1 → (72, 16); i=17 → (72, 124). The dead num6 walk pins -16.
        assert_eq!(group_button_top_left(0), [36.0, 16.0]);
        assert_eq!(group_button_top_left(14), [72.0, 16.0]);
        assert_eq!(group_button_top_left(17), [72.0, 124.0]);
        // The header band: 10 px in, 30 tall (`:37-42`).
        let gr = [100.0, 200.0, 541.0, 138.0];
        assert_eq!(group_header_rect(&gr), [110.0, 200.0, 521.0, 30.0]);
        // The separator tint is the creation screens' Lerp*0.9 pair.
        assert_eq!(group_separator_color(), uistate::CREATION_SEPARATOR_COLOR);
        // CompareTo sorts by group index (`:90-97`).
        assert_eq!(compare_group_order(0, 1), std::cmp::Ordering::Less);
        assert_eq!(compare_group_order(2, 2), std::cmp::Ordering::Equal);
    }

    #[test]
    fn g54_the_list_stacks_with_padding_14_and_a_trailing_pad() {
        // `UIList.RecalculateChildren` (`UIList.cs:118-130`): the fresh page
        // is General 138 / RPS 66 / Items 102 / Biomes 102 / Town 138 /
        // Critters 66 — tops 0, 152, 232, 348, 464, 616; the running total
        // keeps the LAST item's 14 px pad: 696.
        let groups = fresh_groups();
        assert_eq!(groups.len(), 6);
        let heights: Vec<f32> = groups.iter().map(|g| group_height(g.emotes.len())).collect();
        assert_eq!(heights, vec![138.0, 66.0, 102.0, 102.0, 138.0, 66.0]);
        let tops: Vec<f32> = (0..groups.len()).map(|i| group_top(&groups, i)).collect();
        assert_eq!(tops, vec![0.0, 152.0, 232.0, 348.0, 464.0, 616.0]);
        assert_eq!(list_content_height(&groups), 696.0);
        // A single group carries NO padding (`num2 = count == 1 ? 0`,
        // `UIList.cs:124`).
        let one = vec![groups[1].clone()];
        assert_eq!(list_content_height(&one), 66.0);
    }

    #[test]
    fn g54_the_scrollbar_attach_machine_and_pixel_range() {
        // At 1280x720: container inner (357, 120, 566, 478); 696 > 428 →
        // the scrollbar attaches and the list `Width(-25, 1)` is 541 wide,
        // centred: x = 369.5.
        let screen = Vec2::new(1280.0, 720.0);
        let panel = panel_rect(screen, true);
        let groups = fresh_groups();
        assert!(scrollbar_attaches(&groups, &panel));
        let list = list_rect(&panel, true);
        assert_eq!(list, [369.5, 170.0, 541.0, 428.0]);
        // `ViewPosition` clamps to maxView - view (`UIScrollbar.cs:45`).
        assert_eq!(max_scroll(&groups, &list), 268.0);
        // The scrollbar box: HAlign 1 / VAlign 1 / Top -5 of the inner rect
        // (`UIEmotesMenu.cs:72-75`): x = 357 + 566 - 20 = 903,
        // y = 120 + 478 - 5 - 458 = 135, h = 478 - 20 = 458.
        assert_eq!(scrollbar_rect(&panel), [903.0, 135.0, 20.0, 458.0]);
        // A page that fits never attaches and keeps `InitializePage`'s
        // Width(-25, 1) = 541 at x = 369.5 (`UIEmotesMenu.cs:63`): the
        // Width(0, 1) is only the attach->detach branch (`:289-294`).
        let one = vec![groups[1].clone()]; // RPS, 66 tall
        assert!(!scrollbar_attaches(&one, &panel));
        assert_eq!(list_rect(&panel, false), [369.5, 170.0, 541.0, 428.0]);
        assert_eq!(max_scroll(&one, &list_rect(&panel, false)), 0.0);
    }

    #[test]
    fn g54_every_roster_emote_is_hittable_at_its_drawn_rect() {
        // The draw and the hit share the group lattice: walk every button
        // of the fresh page at scroll 0 and at the bottom clamp, and pin
        // the centre of each drawn rect back to its id.
        let screen = Vec2::new(1280.0, 720.0);
        let panel = panel_rect(screen, true);
        let groups = fresh_groups();
        let list = list_rect(&panel, true);
        for scroll in [0.0, max_scroll(&groups, &list)] {
            for (i, g) in groups.iter().enumerate() {
                let gr = group_rect(&list, &groups, i, scroll);
                for (j, &id) in g.emotes.iter().enumerate() {
                    let br = button_rect(&gr, j);
                    let centre = Vec2::new(br[0] + br[2] * 0.5, br[1] + br[3] * 0.5);
                    // Only the part inside the list scissor is reachable
                    // (the `GetElementAt` parent-chain gate).
                    if centre.y < list[1] || centre.y >= list[1] + list[3] {
                        continue;
                    }
                    assert_eq!(
                        card_at(screen, centre, &groups, scroll),
                        Some(id),
                        "id {id} group {i} cell {j} scroll {scroll}"
                    );
                }
            }
        }
    }

    #[test]
    fn g54_the_hit_walk_gates_on_the_list_and_the_button_rect() {
        let screen = Vec2::new(1280.0, 720.0);
        let groups = fresh_groups();
        let panel = panel_rect(screen, true);
        let list = list_rect(&panel, true);
        // General's first button (id 0): group 0 at (369.5, 170), offset
        // (16, 36) → rect (385.5, 206, 34, 28).
        let br = button_rect(&group_rect(&list, &groups, 0, 0.0), 0);
        assert_eq!(br, [385.5, 206.0, 34.0, 28.0]);
        assert_eq!(card_at(screen, Vec2::new(386.0, 207.0), &groups, 0.0), Some(0));
        // Just outside the truncated rect (x 385..419 — `ToRectangle()`
        // truncates 385.5 to 385, so 385 itself is INSIDE) hits nothing.
        assert_eq!(card_at(screen, Vec2::new(384.0, 207.0), &groups, 0.0), None);
        assert_eq!(card_at(screen, Vec2::new(420.0, 207.0), &groups, 0.0), None);
        // The header band is not a button.
        assert_eq!(card_at(screen, Vec2::new(400.0, 180.0), &groups, 0.0), None);
        // Outside the list rect nothing descends (`GetElementAt`'s chain).
        assert_eq!(card_at(screen, Vec2::new(360.0, 207.0), &groups, 0.0), None);
        assert_eq!(card_at(screen, Vec2::new(400.0, 160.0), &groups, 0.0), None);
        // Scroll lifts the lattice: at scroll 36 the first button's rect
        // moves up 36 and the point that was its centre now reads the row
        // below's first cell (General row 1 col 0 = roster index 14 = id 87).
        assert_eq!(card_at(screen, Vec2::new(400.0, 220.0), &groups, 36.0), Some(87));
    }

    #[test]
    fn g54_the_scroll_clamps_in_pixels_and_resets_on_open() {
        // `UIList.ScrollWheel` (`:109-116`): ViewPosition -= delta; the
        // setter clamps to [0, maxView - view] (`UIScrollbar.cs:45`).
        let screen = Vec2::new(1280.0, 720.0);
        let panel = panel_rect(screen, true);
        let mut e = EmoteSystem::default();
        e.open();
        assert_eq!(e.scroll, 0.0);
        let max = max_scroll(&e.groups, &list_rect(&panel, true));
        assert_eq!(max, 268.0);
        // Wheel-up (XNA delta +120) at the top stays 0 (`-=` walks back).
        e.scroll_by(120.0, max);
        assert_eq!(e.scroll, 0.0);
        // One notch DOWN (delta −120) scrolls 120 px, then past the end
        // clamps at 268 (`UIScrollbar.cs:45`).
        e.scroll_by(-120.0, max);
        assert_eq!(e.scroll, 120.0);
        e.scroll_by(-1000.0, max);
        assert_eq!(e.scroll, 268.0);
        // Each open rebuilds the page at scroll 0 (`OnActivate`).
        e.open();
        assert_eq!(e.scroll, 0.0);
        e.close();
        assert!(!e.menu_open);
        assert_eq!(e.scroll, 0.0);
        // The track jump shares the clamp (`scroll_to`).
        e.scroll_to(9999.0, max);
        assert_eq!(e.scroll, 268.0);
        e.scroll_to(-5.0, max);
        assert_eq!(e.scroll, 0.0);
    }

    #[test]
    fn g54_the_back_row_hangs_off_the_wheel_container() {
        // The wheel's Back is `-10 + 0.5*` the *wheel* container's width and
        // hangs at its own `Top(-45)` (`UIEmotesMenu.cs:83`) — not the
        // bestiary's -25 (`UIBestiaryTest.cs:371`).
        let panel = panel_rect(Vec2::new(1600.0, 900.0), true);
        let back = back_rect(&panel);
        // `Width(-10, 0.5)` = `-10 + 0.5*590` (`StyleDimension`), not
        // `(590 - 10)*0.5`.
        assert_eq!(back[2], 590.0 * 0.5 - 10.0);
        assert_eq!(back[3], 50.0);
        assert_eq!(back[1], panel[1] + panel[3] - 95.0); // -45 top, 50 tall
        assert_eq!(back[0], panel[0] + 152.5); // (590 - 285) * 0.5, 657.5
        assert_eq!(back[0] + back[2] * 0.5, panel[0] + panel[2] * 0.5);
        assert!(back_hit(&panel, Vec2::new(back[0] + 10.0, back[1] + 10.0)));
        assert!(!back_hit(&panel, Vec2::new(back[0] - 10.0, back[1] + 10.0)));
        let bestiary = crate::ui::bestiary::back_rect(&panel);
        assert_eq!(bestiary[1] - back[1], 20.0);
    }

    #[test]
    fn the_bubble_anchor_is_the_c_sharp_entity_arm() {
        // `GetPosition` (`EmoteBubble.cs:192-194`).
        let (pos, flip) = bubble_anchor(1000.0, 2000.0, 20.0, 1);
        assert_eq!(pos, [1000.0 + 10.0 - 15.0, 2002.0]);
        assert!(flip);
        let (pos, flip) = bubble_anchor(1000.0, 2000.0, 20.0, -1);
        assert_eq!(pos, [1000.0 + 10.0 + 15.0, 2002.0]);
        assert!(!flip);
    }

    #[test]
    fn bug_18_the_back_label_is_the_ui_back_localized_text() {
        assert_eq!(BACK_KEY, "UI.Back");
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        let ru = crate::lang::text(BACK_KEY);
        if ru == BACK_KEY {
            eprintln!("skipping the localization half: no sources");
            crate::lang::init(tr_core::localization::GameCulture::English);
            return;
        }
        assert_ne!(ru, "Back", "ru-RU must not read the English literal");
        assert_eq!(ru, "Назад", "the ru-RU `UI.Back` row");
        crate::lang::init(tr_core::localization::GameCulture::English);
        let en = crate::lang::text(BACK_KEY);
        assert_eq!(en, "Back", "the en-US `UI.Back` row");
    }

    #[test]
    fn the_border_origin_is_the_emote_frame_half_size() {
        // `EmoteButton.DrawSelf` (`:60`, `:69`): origin = frame.Size()/2
        // (34x28 → (17,14)), drawn at `vector - One*2` → centre − (19,16).
        // Exercises the production `border_dst` `draw_group` calls.
        assert_eq!(
            border_dst([100.0, 200.0], [34.0, 28.0], [36.0, 30.0]),
            [81.0, 184.0, 36.0, 30.0],
            "centre − (19,16), border 36x30"
        );
        // The origin is the FRAME's half-size, not the border's: a 36x30
        // origin would put the top-left at (80,183).
        assert_ne!(
            border_dst([100.0, 200.0], [34.0, 28.0], [36.0, 30.0])[0],
            100.0 - 2.0 - 18.0
        );
    }

    #[test]
    fn c22445_the_bubble_anchor_floors_after_the_camera_subtraction() {
        // `GetPosition` subtracts `Main.screenPosition` (`EmoteBubble.cs:194`),
        // `Draw` floors the SCREEN position (`:165-166`) BEFORE the ZoomMatrix:
        // floor(world - camera), not floor(world) - camera.
        let a = bubble_screen_anchor(
            [1000.7, 2000.7],
            Vec2::new(0.5, 0.5),
            1.0,
            Vec2::new(1280.0, 720.0),
        );
        assert_eq!(a, [1000.0 + 640.0, 2000.0 + 360.0]);
        // The floor happens before the zoom: floor(w - c) * zoom + screen/2.
        let b = bubble_screen_anchor(
            [100.9, 50.2],
            Vec2::new(0.4, 0.7),
            1.5,
            Vec2::new(800.0, 600.0),
        );
        assert_eq!(b, [100.0 * 1.5 + 400.0, 49.0 * 1.5 + 300.0]);
    }

    #[test]
    fn g54_the_wheel_opens_picks_and_closes() {
        // The full flow: the button click opens the wheel (`OnActivate`
        // rebuild, scroll 0), a cell pick fires `EmoteButton.LeftClick`
        // (`:90-95`) → `MakeLocalPlayerEmote` (the 360-tick bubble) +
        // `IngameFancyUI.Close`, Back just closes (`GoBackClick` `:305-309`).
        let screen = Vec2::new(1280.0, 720.0);
        let mut sys = EmoteSystem::default();
        assert!(!sys.menu_open);
        sys.open();
        assert!(sys.menu_open);
        assert_eq!(sys.scroll, 0.0);
        // General's cell (row 1, col 3) = roster index 17 = id 91 (EmoteRun).
        let panel = panel_rect(screen, true);
        let list = list_rect(&panel, true);
        let gr = group_rect(&list, &sys.groups, 0, 0.0);
        let br = button_rect(&gr, 17);
        let id = card_at(screen, Vec2::new(br[0] + 17.0, br[1] + 14.0), &sys.groups, 0.0).unwrap();
        assert_eq!(id, 91);
        sys.new_bubble(id);
        sys.close();
        assert!(!sys.menu_open);
        assert_eq!(sys.bubbles.len(), 1);
        assert_eq!(sys.bubbles[0].emote, 91);
        assert_eq!(sys.bubbles[0].life_time, 360);
        // Back closes without spawning.
        sys.open();
        let back = back_rect(&panel);
        assert!(back_hit(&panel, Vec2::new(back[0] + 5.0, back[1] + 5.0)));
        sys.close();
        assert_eq!(sys.bubbles.len(), 1, "Back spawns nothing");
    }

    #[test]
    fn g54_the_downed_gates_grow_the_critters_and_bosses_lists() {
        // `GetEmotesCritters` (`:153-176`) / `GetEmotesBosses` (`:178-283`).
        let fresh = fresh_groups();
        assert_eq!(fresh.len(), 6, "no bosses downed → the Bosses list is skipped");
        assert_eq!(fresh[5].emotes, vec![12, 13, 61, 62, 63, 67, 68, 69, 70, 72]);
        let mut gates = EmoteGates {
            goblins: true,
            frost: true,
            pirates: true,
            martians: true,
            ..Default::default()
        };
        let g = crate::emotes::build_groups(&gates);
        assert_eq!(g[5].emotes, vec![12, 13, 61, 62, 63, 67, 68, 69, 70, 72, 64, 66, 65, 71]);
        // Pirates + martians also feed the Bosses tail (59, 60).
        assert_eq!(g[6].emotes, vec![59, 60]);
        assert_eq!(g[6].index, 6);
        // The full ladder in the C# if-order.
        gates = EmoteGates {
            boss1: true,
            boss2: true,
            slime_king: true,
            deerclops: true,
            queen_bee: true,
            boss3: true,
            hard_mode: true,
            queen_slime: true,
            mech1: true,
            mech3: true,
            mech2: true,
            plant: true,
            golem: true,
            fishron: true,
            empress: true,
            cultist: true,
            moonlord: true,
            halloween_tree: true,
            halloween_king: true,
            christmas_tree: true,
            christmas_ice_queen: true,
            christmas_santank: true,
            pirates: true,
            martians: true,
            dd2_any: true,
            ..Default::default()
        };
        let g = crate::emotes::build_groups(&gates);
        assert_eq!(
            g[6].emotes,
            vec![
                39, 40, 41, 51, 150, 42, 43, 44, 144, 45, 46, 47, 48, 49, 50, 143, 52, 53,
                54, 55, 56, 57, 58, 59, 60, 133,
            ]
        );
        // Every id the seven lists can show is a valid emote; the five
        // ungated lists are 29+6+23+23+30 = 111 ids.
        let fixed: usize = g[..5].iter().map(|x| x.emotes.len()).sum();
        assert_eq!(fixed, 111);
        for group in &g {
            for &id in &group.emotes {
                assert!((0..crate::emotes::EMOTE_COUNT).contains(&id));
            }
        }
    }

    /// c2479 — `UIElement.ContainsPoint` (`UIElement.cs:360-363`) is the
    /// truncated `_dimensions.ToRectangle().Contains(point.ToPoint())` at
    /// every ancestor level (list, group, button); `card_at` routes all three
    /// gates through the shared truncating `super::in_rect` (`ui/mod.rs:124-136`)
    /// instead of float edges. At 1280x720 the attached list is
    /// [369.5, 170, 541, 428] → C# covers x in 369..910, y in 170..598.
    #[test]
    fn c2479_card_at_truncates_the_list_group_and_button_rects() {
        let screen = Vec2::new(1280.0, 720.0);
        let groups = fresh_groups();
        let panel = panel_rect(screen, true);
        let list = list_rect(&panel, true);
        assert_eq!(list, [369.5, 170.0, 541.0, 428.0]);
        // `ToRectangle()`: x = (int)369.5 = 369, width 541 → [369, 910).
        assert!(crate::ui::in_rect(Vec2::new(369.0, 207.0), list), "floored left edge is inside");
        assert!(!crate::ui::in_rect(Vec2::new(368.99, 207.0), list), "368 is outside");
        assert!(crate::ui::in_rect(Vec2::new(909.99, 207.0), list));
        assert!(!crate::ui::in_rect(Vec2::new(910.0, 207.0), list), "910 is the exclusive right edge");
        // The button rect (385.5, 206, 34, 28) truncates to [385, 419) x [206, 234).
        assert_eq!(card_at(screen, Vec2::new(385.0, 206.0), &groups, 0.0), Some(0));
        assert_eq!(card_at(screen, Vec2::new(418.999, 233.999), &groups, 0.0), Some(0));
        assert_eq!(card_at(screen, Vec2::new(419.0, 207.0), &groups, 0.0), None);
        assert_eq!(card_at(screen, Vec2::new(386.0, 205.999), &groups, 0.0), None);
        // The list/group gates carry the same trunc semantic (no raw float
        // edge compares left in card_at).
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("emotes.rs");
        let body = slice(src, "pub fn card_at(", "/// The wheel's Back panel");
        assert_eq!(
            body.matches("super::in_rect(").count(),
            3,
            "list, group and button all use the truncating ContainsPoint"
        );
        assert!(!body.contains("mouse.x < list[0]"));
        assert!(!body.contains("mouse.y < gr[1]"));
    }

    /// c2480 — `EmoteBubble.Draw` guards the second (emote-sprite) draw with
    /// `if (!flag && emote >= 0)` (`EmoteBubble.cs:177-185`): a negative emote
    /// id still paints the shell but never reaches `emote_frame()` (which
    /// would yield a negative column for `emote < 0`).
    #[test]
    fn c2480_a_negative_emote_skips_only_the_emote_sprite_draw() {
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("emotes.rs");
        // The shell draw (`EmoteBubble.cs:176`) runs before both gates.
        let before = slice(
            src,
            "let popping = b.popping();",
            "if popping {",
        );
        assert!(before.contains("draw_frame(b.shell_column(), 0, anchor, flip0);"));
        let body = slice(
            src,
            "let popping = b.popping();",
            "let (col, row) = b.emote_frame();",
        );
        let popping = body.find("if popping {").expect("the pop gate");
        let gate = body.find("if b.emote < 0 {").expect("the emote >= 0 gate");
        let unflip = body.find("bubble_unflips").expect("the 87/89 un-flip");
        assert!(
            popping < gate && gate < unflip,
            "the emote gate sits after popping and before the 87/89 arm"
        );
        assert!(body.contains("continue;"), "the gate skips the second draw");
        // The maths still computes an out-of-sheet negative column for an
        // un-gated negative id — the gate is what prevents the draw.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(91);
        sys.bubbles[0].emote = -1;
        let (c, _) = sys.bubbles[0].emote_frame();
        assert!(c < 0, "negative emote gives an invalid frame column: {c}");
    }

    #[test]
    fn a08_0121_scroll_clamps_to_the_live_viewport_on_resize() {
        // A08-0121 / `UIList.cs:132-138`, `UIScrollbar.cs:72-78`: every draw
        // re-runs `SetView`, clamping the view to the live range. At 1280x720
        // the fresh page scrolls to 268; growing the window so the 696 px
        // content fits (1600x1000 → list viewport 708) shrinks max_scroll to 0
        // and a stale 268 must not shift the lattice / hit-test.
        let small = Vec2::new(1280.0, 720.0);
        let groups = fresh_groups();
        let list_small = list_rect(&panel_rect(small, true), true);
        assert_eq!(max_scroll(&groups, &list_small), 268.0);
        let big = Vec2::new(1600.0, 1000.0);
        let panel = panel_rect(big, true);
        let list_big = list_rect(&panel, false);
        assert_eq!(max_scroll(&groups, &list_big), 0.0);
        // General's first button centre at scroll 0.
        let br = button_rect(&group_rect(&list_big, &groups, 0, 0.0), 0);
        let centre = Vec2::new(br[0] + br[2] * 0.5, br[1] + br[3] * 0.5);
        assert_eq!(card_at(big, centre, &groups, 0.0), Some(0));
        assert_eq!(card_at(big, centre, &groups, 268.0), Some(0));
    }

    #[test]
    fn a08_0122_player_bubble_anchor_uses_the_live_width() {
        // A08-0122 / `EmoteBubble.cs:194`: the anchor width is the live
        // `anchor.entity.width` (`Player.width`: Pixie 8, Rat 14), not 20.
        let (pos, flip) = bubble_anchor(1000.0, 2000.0, 8.0, -1);
        assert_eq!(pos, [1010.0, 2002.0]);
        assert!(!flip);
        let (pos, flip) = bubble_anchor(1000.0, 2000.0, 14.0, 1);
        assert_eq!(pos, [996.5, 2002.0]);
        assert!(flip);
        // Source pin: the draw resolves the local player's live `p.width` and
        // the peer's mount-aware hitbox width, never the 20 px constant.
        let src = include_str!("emotes.rs");
        let start = src
            .find("let resolved: Option<(f32, f32, f32, i32)>")
            .expect("resolved");
        let end = src[start..]
            .find("let Some((ex, ey, ew, ef)) = resolved")
            .expect("resolved tail")
            + start;
        let body = &src[start..end];
        assert!(body.contains("player.map(|p| (p.x, p.y + p.gfx_off_y, p.width, p.facing))"));
        assert!(body.contains("p.hitbox().2 as f32"));
        assert!(!body.contains("crate::player::WIDTH"));
    }

    #[test]
    fn a08_0123_npc_bubble_anchor_survives_npc_compaction() {
        use crate::npc::{Npc, NpcKind};
        // A08-0123 / `EmoteBubble.cs:194`: the kind-0 anchor is the stable
        // `Npc.uid`, not a Vec index, so the death-compaction `retain` cannot
        // re-target the bubble to a neighbour or drop it.
        let mut a = Npc::new(NpcKind::Guide, 100.0, 200.0, 1, 0.0);
        a.uid = 10;
        let mut b = Npc::new(NpcKind::Merchant, 300.0, 400.0, -1, 0.0);
        b.uid = 11;
        let (bw, _) = b.size();
        let mut npcs = vec![a, b];
        assert_eq!(npc_bubble_anchor(&npcs, 11), Some((300.0, 400.0, bw, -1)));
        npcs.remove(0); // `retain(|n| n.hp > 0)` compaction
        assert_eq!(npc_bubble_anchor(&npcs, 11), Some((300.0, 400.0, bw, -1)));
        // A dead uid resolves to nothing (no index fallback on a uid roster).
        assert_eq!(npc_bubble_anchor(&npcs, 10), None);
        // A net-synced client roster carries no uids (all zero): the wire
        // index fallback still resolves it.
        let net = vec![Npc::new(NpcKind::Guide, 50.0, 60.0, 1, 0.0)];
        let (nw, _) = net[0].size();
        assert_eq!(npc_bubble_anchor(&net, 0), Some((50.0, 60.0, nw, 1)));
        // Source pin: the sim producers store the stable uid, not the index.
        let sim = include_str!("../world_sim/npcs.rs");
        assert!(sim.contains("app.emotes.new_bubble_npc(emote, npcs[i].uid, life_time);"));
        assert!(sim.contains("npcs.get(anchor as usize).map_or(anchor, |n| n.uid)"));
    }

    #[test]
    fn a08_0124_bubble_anchor_mirrors_y_under_reverse_gravity() {
        // A08-0124 / `EmoteBubble.cs:170-175`: `Main.ReverseGravitySupport`
        // (`Main.cs:3358-3366`) mirrors the PRE-zoom screen Y about
        // `Main.screenHeight`; the sprite gets FlipVertically and origin.Y = 0.
        let screen = Vec2::new(1280.0, 720.0);
        let world = [1000.7, 2000.7];
        let cam = Vec2::new(0.5, 0.5);
        assert_eq!(
            bubble_screen_anchor(world, cam, 1.0, screen),
            [1640.0, 2360.0]
        );
        // Pre-zoom Y 2000 + 360 mirrors about 720: final Y = 360 - 2000.
        assert_eq!(
            bubble_screen_anchor_grav(world, cam, 1.0, screen, true),
            [1640.0, -1640.0]
        );
        assert_eq!(
            bubble_screen_anchor_grav(world, cam, 1.0, screen, false),
            [1640.0, 2360.0]
        );
        // Zoomed: normal y = 49 * 1.5 + 300 = 373.5; mirrored about 600
        // (reflection of 300 + 49*1.5 about 600 -> 300 - 73.5 = 226.5).
        assert_eq!(
            bubble_screen_anchor_grav(
                [100.9, 50.2],
                Vec2::new(0.4, 0.7),
                1.5,
                Vec2::new(800.0, 600.0),
                true
            ),
            [550.0, 226.5]
        );
        // Source pin: the draw reads gravDir, V-flips the UV and hangs the
        // sprite from the top edge (`origin.Y = 0`).
        let src = include_str!("emotes.rs");
        assert!(src.contains("player.is_some_and(|p| p.grav_dir == -1.0)"));
        let start = src.find("let mut draw_frame =").expect("draw_frame");
        let end = src[start..].find("for b in &emotes.bubbles").expect("loop") + start;
        let body = &src[start..end];
        assert!(body.contains("flip_uv_v(uv, true)"));
        assert!(body.contains("reverse_gravity"));
    }

    #[test]
    fn a08_0322_panel_max_width_is_the_root_fill() {
        // A08-0322 / `UIElement.cs:33,318-321`: `MaxWidth = StyleDimension.Fill`
        // clamps the 590-wide panel to the root width when the logical screen
        // is narrower than 590 (centred at x = 0).
        let p = panel_rect(Vec2::new(500.0, 720.0), true);
        assert_eq!(p, [0.0, 120.0, 500.0, 600.0]);
        let p = panel_rect(Vec2::new(500.0, 720.0), false);
        assert_eq!(p, [0.0, 220.0, 500.0, 500.0]);
        // >= 590 stays the `Width.Set(590f, 0f)` box (`UIEmotesMenu.cs:49`).
        let p = panel_rect(Vec2::new(1280.0, 720.0), true);
        assert_eq!(p, [345.0, 120.0, 590.0, 600.0]);
    }

    #[test]
    fn a08_0323_list_widens_once_the_attached_scrollbar_detaches() {
        use crate::emotes::ScrollbarState;
        // `UIEmotesMenu.Recalculate` (`UIEmotesMenu.cs:285-303`): attach when
        // the scrollbar can scroll, detach on the attached -> !CanScroll edge
        // (`_list.Width.Set(0f, 1f)`); a page that never attaches keeps
        // `InitializePage`'s `Width(-25, 1)` (`:63`). Re-attach restores -25.
        let s0 = ScrollbarState::default();
        assert_eq!(s0, ScrollbarState::NeverAttached);
        assert!(!s0.detached());
        let s_fit = s0.recalc(false);
        assert_eq!(s_fit, ScrollbarState::NeverAttached, "a fitting page never attaches");
        let small = panel_rect(Vec2::new(1280.0, 720.0), true);
        let groups = fresh_groups();
        let s_att = s0.recalc(scrollbar_attaches(&groups, &small));
        assert_eq!(s_att, ScrollbarState::Attached);
        assert_eq!(
            list_rect_detached(&small, s_att.detached()),
            list_rect(&small, true),
            "attached list keeps Width(-25, 1)"
        );
        // Window grows to 1600x1000 (content 696 <= viewport 708): detach and
        // widen the list to Width(0, 1) = 566 (inner x 517, HAlign 0.5).
        let big = Vec2::new(1600.0, 1000.0);
        let big_panel = panel_rect(big, true);
        assert!(!scrollbar_attaches(&groups, &big_panel));
        let s_det = s_att.recalc(scrollbar_attaches(&groups, &big_panel));
        assert_eq!(s_det, ScrollbarState::Detached);
        let list = list_rect_detached(&big_panel, s_det.detached());
        assert_eq!(list, [517.0, 170.0, 566.0, 708.0]);
        let old = list_rect(&big_panel, false);
        assert_eq!(old, [529.5, 170.0, 541.0, 708.0]);
        // The widened left margin is inside the detached list, not the old.
        assert!(crate::ui::in_rect(Vec2::new(520.0, 220.0), list));
        assert!(!crate::ui::in_rect(Vec2::new(520.0, 220.0), old));
        // General cell 0 (button rect 533..567 x 206..234 detached vs
        // 545.5..579.5 attached): x = 535 hits the cell only after detach.
        let br = button_rect(&group_rect(&list, &groups, 0, 0.0), 0);
        assert_eq!(br, [533.0, 206.0, 34.0, 28.0]);
        assert_eq!(card_at_detached(big, Vec2::new(550.0, 220.0), &groups, 0.0, true), Some(0));
        assert_eq!(card_at_detached(big, Vec2::new(535.0, 220.0), &groups, 0.0, true), Some(0));
        assert_eq!(card_at(big, Vec2::new(535.0, 220.0), &groups, 0.0), None);
        // Shrinking back re-attaches (`!attached && CanScroll`) and restores -25.
        let s_re = s_det.recalc(scrollbar_attaches(&groups, &small));
        assert_eq!(s_re, ScrollbarState::Attached);
        assert_eq!(
            list_rect_detached(&small, s_re.detached()),
            list_rect(&small, true)
        );
        // Every open starts a fresh UIEmotesMenu (un-attached latch).
        let mut sys = EmoteSystem::default();
        sys.scrollbar_state = ScrollbarState::Detached;
        sys.open();
        assert_eq!(sys.scrollbar_state, ScrollbarState::NeverAttached);
        // Source pin: the tick advances the latch and the draw/hit read it.
        let src = include_str!("emotes.rs");
        assert!(src.contains("emotes.scrollbar_state.detached()"));
        assert!(src.contains("list_rect_detached(&panel, emotes.scrollbar_state.detached())"));
        let lp = include_str!("../app/loop.rs");
        assert!(lp.contains("self.emotes.scrollbar_state = self.emotes.scrollbar_state.recalc(can_scroll);"));
        assert!(lp.contains("card_at_detached("));
        let cl = include_str!("../app/clicks.rs");
        assert!(cl.contains("ui::emotes::card_at_detached("));
    }

    #[test]
    fn a08_0324_unknown_anchor_kind_uses_the_screen_centre_default_arm() {
        // `MessageBuffer.cs:3511-3513` default -> `new WorldUIAnchor()`
        // (AnchorType.None); `EmoteBubble.cs:201-204` GetPosition default:
        // `(screenWidth, screenHeight) / 2f`, effect None; `Draw` floors it
        // (`:165-166`) and the reverse-gravity mirror runs after (`:170-175`).
        assert_eq!(screen_centre_anchor(Vec2::new(1280.0, 720.0), false), [640.0, 360.0]);
        assert_eq!(screen_centre_anchor(Vec2::new(1281.0, 721.0), false), [640.0, 360.0]);
        assert_eq!(screen_centre_anchor(Vec2::new(1281.0, 721.0), true), [640.0, 361.0]);
        // Source pin: kind 3+ reaches the default arm instead of skipping.
        let src = include_str!("emotes.rs");
        let start = src.find("let resolved: Option<(f32, f32, f32, i32)>").unwrap();
        let end = src[start..].find("// The pop gate:").unwrap() + start;
        let body = &src[start..end];
        assert!(body.contains("else if b.anchor_kind >= 3 {"));
        assert!(body.contains("(screen_centre_anchor(screen, reverse_gravity), false)"));
        assert!(body.contains("_ => None,"), "kind 0/1 unresolved still skip");
    }

    #[test]
    fn a08_0325_stale_projectile_key_falls_back_to_the_dummy_projectile() {
        // `MessageBuffer.cs:3506-3508`: a stale/inactive `ProjectileKey`
        // anchors on `Main.projectile[1000]`, the default-constructed Entity
        // (`Entity.cs:20-24`: position (0,0), width 0, direction 1).
        assert_eq!(DUMMY_PROJECTILE_ANCHOR, (0.0, 0.0, 0.0, 1));
        let (ex, ey, ew, ef) = DUMMY_PROJECTILE_ANCHOR;
        let (pos, flip) = bubble_anchor(ex, ey, ew, ef);
        assert_eq!(pos, [0.0, 2.0], "Top.X 0 + (0, 2)");
        assert!(flip, "direction 1 != -1 -> FlipHorizontally");
        let src = include_str!("emotes.rs");
        let start = src.find("else if b.anchor_kind == 2 {").unwrap();
        let end = src[start..].find("else if b.anchor_kind >= 3 {").unwrap() + start;
        let body = &src[start..end];
        assert!(body.contains("let (ex, ey, ew, ef) = DUMMY_PROJECTILE_ANCHOR;"));
        assert!(!body.contains("continue;"), "unresolved kind-2 draws the dummy");
    }
}
