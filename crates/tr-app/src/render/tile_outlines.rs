//! The smart-cursor tile-outline overlay — `TileDrawing.GetTileOutlineInfo`
//! (`TileDrawing.cs:4518-4529`) + its draw tail (`:1422-1428`), gated by
//! `TileID.Sets.HasOutlines` (`TileID.cs:277`) and fed by
//! `Main.InSmartCursorHighlightArea` (`Main.cs:4158-4170`).
//!
//! W4-g86 (the demon/crimson altar draw lane), CODE-ONLY MODE — no compiler
//! invoked; the witnesses below are WRITTEN NOT RUN. The two feed seams
//! landed in the follow-up commits (see "WIRED" below).
//!
//! ## Census (what the altar draw lane verified vs ported)
//!
//! The altar family (26 DemonAltar / 695 DemonAltarReplica; the crimson
//! flavour is tile 26's frame columns 54+, NOT a second id) already draws:
//!
//! * frames — the height-18 group `TileDrawing.cs:4965-4993` is ported at
//!   `tr_core::drawdata::draw_data` (`drawdata.rs:361-385`, the d61/d62
//!   census verdict PORTED); 26 has no `Main.tileFrame` animation (no case
//!   in `AnimateTiles`, no first/second-switch stride) — the static rect is
//!   the whole frame story;
//! * glow — the altar's light is the `TileLightScanner` seed
//!   (`TileLightScanner.cs:2985-3003`), ported at
//!   `tile_light/scanner.rs:1051-1061` (the fx≥54 crimson-lamp arm + the
//!   purple demon arm, one `Next(-5,6)` draw each). There is NO
//!   `tileGlowMask[26]`/`[695]` row (`Main.cs:10310-10354` census) and no
//!   glow-switch case (`TileDrawing.cs:6160-6630`) — the scanner seed IS
//!   the glow;
//! * ambient particles — `DrawTiles_EmitParticles` (`TileDrawing.cs:6814-7695`)
//!   rides the in-flight W4-d60 `tile_draw_particles` module (keep-one at
//!   the merge; this lane does NOT duplicate it);
//! * hammer damage — the ≥80-power/hardmode gate + the `HitTile` book +
//!   the refusal self-hurt are landed (S1-P-i31, `editing.rs::hammer_tile_hit`,
//!   `Player.cs:46134-46178`); the fail-tick dust type ladder
//!   (`WorldGen.cs:69716-69719`) rides the in-flight W4-g14
//!   `worldgen_dust_tile` module. The altar is NOT `tileSolid`
//!   (`Main.cs` init census — no `tileSolid[26]`), so `DrawTileCracks`
//!   (`Main.cs:63218`) never cracks it: the damage visual is the dust, not
//!   a crack overlay.
//!
//! **The MISSING verbatim piece this lane ports**: the smart-cursor
//! selection outline. 26 IS in `TileID.Sets.HasOutlines` (`TileID.cs:277`,
//! the `…, 16, 17, 18, 26, 77, …` tail); 695 is NOT (replicas never
//! outline). The port had no `GetTileOutlineInfo` counterpart at all
//! (research/09 row "Dangerous-tile outline … MISSING"; the pylon pass
//! feeds `selection_mode = 0` — `pylons.rs:35`). The outline texture
//! `Images/Misc/TileOutlines/Tiles_26` exists in the content dir
//! (`AssetInitializer.cs:661-665`).
//!
//! ## WIRED — the two feed seams (this commit)
//!
//! 1. `Main.SmartInteractTileCoords`/`…Selected` (the highlight-area point
//!    lists, `Main.cs:2217-2219`) are filled by
//!    `world_sim/smart_interact.rs` (`Player.SmartInteractLookup`,
//!    `Player.cs:17475-17499`, the `Player.cs:25627-25628` seam right after
//!    the smart-cursor re-point); [`draw_tile_outlines`] scans the lists and
//!    resolves each cell's framed rect through the same `draw_data` chain
//!    the tile pass uses. The pass rides the fused `world` range on the
//!    inter-layer key between the tile passes and the entity tail (z-order
//!    section below) — the G6 `WorldFrameKey` is untouched, so the outline
//!    tracks the mouse every frame.
//! 2. The `HighlightMask` sheets are packed by `assets.rs`
//!    (`AssetInitializer.cs:661-666`: one `Misc/TileOutlines/Tiles_{kind}`
//!    per `HasOutlines` id, 95 sheets); [`tile_outline_quad`] returns the
//!    sheet name + rect + tint and the pass binds it through `r.uv`.
//!
//! ## Z-ORDER (audit-4 c20844-c20848 — outline moved into the tile layer)
//!
//! The C# draws the outline at the END of `DrawSingleTile`
//! (`TileDrawing.cs:1422-1428`, after the base sprite + flames) with
//! `Main.tileBatch.Draw(highlightTexture, …)` — it does NOT re-arm the
//! layer, so the quad lands on whatever layer `DrawSingleTile`'s `:885-896`
//! pick armed for the cell (`Layer_BehindTiles` / `Layer_Tiles` /
//! `Layer_OverTiles`, lifted one stack by the outline texture change at
//! `TileBatch.cs:433-436`): inside the tile batch and UNDER every later
//! entity draw.
//!
//! The port pushes the outline quad into the fused `world` range through
//! [`tr_render::sprite::SpriteRenderer::push_sprite_between_tiles_and_entities`]
//! with the cell's own layer ([`crate::render::tile_draw_pass::single_tile_layer`]
//! on the same `dd.top`/`dd.height` the tile pass arms): its sort key is the
//! last closed tile-batch pass (`epoch - 1`, bits 48..63 — strictly below the
//! `epoch << 48` entity boundary) plus that layer's sort key with the reserved
//! outline stack tag (A07-0248), so `render_world`'s `reorder_layered` places
//! it INSIDE the final tile pass (`TileBatch.End`'s epoch bumps) on the cell's
//! layer and BEFORE the trailing entity pushes (`draw_npcs`/`draw_player`,
//! unlayered `epoch << 48`) — at the cell's layer and under the NPC/player
//! sprites, as in C#. The quads stay per-frame: the
//! G6 `WorldFrameKey` is untouched, and on a cached frame
//! `app/frame/draw.rs` calls `clear_world_between_tiles_and_entities()`
//! (the reserved stack tag) before the pass so stale outline quads never
//! linger in the kept range. The smart-cursor box/arrow stay in the trailing
//! `fx` range (`Main.DrawSmartCursor`'s own `spriteBatch` opened after the
//! world, `Main.cs:47854-47855`), so the box still draws ABOVE the outline.
//! Residual: the pass epoch is the one that just closed (the solid-tile pass
//! in the fused `All` walk), so an outline on a non-solid-pass cell still
//! rides that pass rather than the non-solid pass, and a mounted rotating
//! player's `MOUNTED_SAMPLER_TAG` blend run splits the entity tail (the
//! outline then sits above the entities pushed before that player, still
//! under it).
//!
//! ## RNG census
//!
//! ZERO draws — `GetTileOutlineInfo`, `InSmartCursorHighlightArea` and
//! `GetSelectionGlowColor` are pure reads/integer maths. The outline never
//! touches a stream.
//!
//! ## F587 (audit-16 citation re-anchor + smart-cursor residuals)
//!
//! * c2228: every C# line anchor in this module was re-read against the
//!   1.4.6.2 decompile (`TileDrawing.cs`, `Main.cs`, `NPC.cs`, `TileID.cs`,
//!   `AssetInitializer.cs`, plus the `Colors.cs`/`Lighting.cs`/`Player.cs`/
//!   `PlayerInput.cs`/`WorldGen.cs` references).
//! * c2229: the box/outline light bytes go through [`light_color_bytes`]
//!   with `player[myPlayer].blind` (`Lighting.cs:109-116`) threaded from
//!   `app/frame/draw.rs` — `GlobalBrightness` is 1.0 under Darkness, 1.2
//!   otherwise. The locked-direction
//!   arrow gate + geometry is ported in [`smart_cursor_locked_arrow`]
//!   (`Main.cs:47882-47897`, tested); the draw branch is wired: `draw.rs`
//!   passes `App.smart_cursor.locked_desired_direction` and `assets.rs`
//!   packs `UI/SmartCursorArrow` (`AssetInitializer.cs:557`), so the
//!   `Frame(8, 1, num2)` quad draws right after the eight box quads.
//! * c2230: the outline loop gates on `tr_core::scene::tile_is_visible`
//!   (`DrawSingleTile` `:992-996`/`:1023-1026` before the `:1422-1428` tail).

use tr_core::smart_cursor::in_tile_bounds;
use tr_core::tiledata as td;

/// `Main.InSmartCursorHighlightArea`'s state (`Main.cs:4158-4170`): the two
/// smart-interact point lists + the tile-interaction rect + `Main.hideUI`.
/// The lists are `Vec` membership tests in the C# (`List<Point>.Contains`);
/// the port keeps slices (order irrelevant, duplicates harmless).
pub(crate) struct HighlightArea<'a> {
    /// `Main.SmartInteractTileCoords` (`Main.cs:2217`).
    pub coords: &'a [(i32, i32)],
    /// `Main.SmartInteractTileCoordsSelected` (`Main.cs:2219`).
    pub selected: &'a [(i32, i32)],
    /// `Main.hideUI` (`:4161`).
    pub hide_ui: bool,
    /// `Main.TileInteractionLX/LY/HX/HY` (`:4165`).
    pub lx: i32,
    pub ly: i32,
    pub hx: i32,
    pub hy: i32,
}

/// `Main.InSmartCursorHighlightArea` (`Main.cs:4158-4170`) verbatim: the
/// selected-membership out-param is computed FIRST (even when the area
/// test fails), `hideUI` refuses, then the interaction-rect gate + the
/// coords membership. Returns `(in_area, actually_selected)`.
pub(crate) fn in_smart_cursor_highlight_area(
    area: &HighlightArea<'_>,
    x: i32,
    y: i32,
) -> (bool, bool) {
    // `:4160` — the out-param precedes every gate.
    let actually_selected = area.selected.contains(&(x, y));
    if area.hide_ui {
        return (false, actually_selected);
    }
    if in_tile_bounds(x, y, area.lx, area.ly, area.hx, area.hy) {
        return (area.coords.contains(&(x, y)), actually_selected);
    }
    (false, actually_selected)
}

/// The `selection_mode` the pylon/void-lens passes read
/// (`TileDrawing.cs:8875-8882` / `:8909-8916`): 0 outside the highlight
/// area, 1 inside, 2 when `actuallySelected`. The C# computes it from
/// `InSmartCursorHighlightArea(p.X, p.Y, out actuallySelected)` at the
/// special point's ANCHOR cell — the same gate the outline pass uses.
pub(crate) fn selection_mode(area: &HighlightArea<'_>, x: i32, y: i32) -> u8 {
    let (in_area, selected) = in_smart_cursor_highlight_area(area, x, y);
    if !in_area {
        0
    } else if selected {
        2
    } else {
        1
    }
}

/// `Colors.GetSelectionGlowColor` (`Colors.cs:127-130`): the integer
/// halves/thirds of the average tile lighting, as XNA bytes. The pylon
/// pass carries the f32 form (`pylons.rs:134`); this is the byte form the
/// outline tint needs (the C# `Color` ctor takes ints).
pub(crate) fn selection_glow_color_bytes(selected: bool, avg: i32) -> [u8; 4] {
    let a = avg.clamp(0, 255) as u8;
    if selected {
        [a, a, (avg / 3).clamp(0, 255) as u8, a]
    } else {
        let h = (avg / 2).clamp(0, 255) as u8;
        [h, h, h, a]
    }
}

/// The `GetTileOutlineInfo` result + the `:1422-1428` draw arguments: the
/// `HighlightMask[type]` sheet name, the framed source rect and the tint.
/// Position/centring reuse the tile's own `vector` maths (the `:1427`
/// anchor is the plain `tileTop` anchor, NOT the half-brick-shifted one).
pub(crate) struct OutlineQuad {
    /// `TextureAssets.HighlightMask[typeCache]` —
    /// `Images/Misc/TileOutlines/Tiles_{kind}` (`AssetInitializer.cs:665`).
    pub sheet: String,
    /// `new Rectangle(tileFrameX + addFrX, tileFrameY + addFrY,
    /// tileWidth, tileHeight)` (`:1424`) — the FULL height (no
    /// half-brick cut, unlike the base sprite's `rectangle`).
    pub src: [i32; 4],
    /// `Colors.GetSelectionGlowColor(actuallySelected, num)` (`:4526`).
    pub color: [u8; 4],
}

/// `TileDrawing.GetTileOutlineInfo` (`TileDrawing.cs:4518-4529`) + the
/// `HasOutlines` gate (`:901-904`) + the draw tail (`:1422-1428`), one
/// cell. `light` is `Lighting.GetColor(x, y)` as XNA bytes (the caller's
/// `cell_bytes` convention, `tiles.rs:725-730`); `fx/fy` are the RESOLVED
/// `tileFrameX/Y` and `add_fr_x/y`/`width`/`height` the `TileDrawData`
/// fields. `None` when the kind has no outline set, the cell is outside
/// the highlight area, or the average light is ≤ 10 (`:4523`).
pub(crate) fn tile_outline_quad(
    kind: u16,
    fx: i32,
    fy: i32,
    add_fr_x: i32,
    add_fr_y: i32,
    width: i32,
    height: i32,
    light: [u8; 3],
    area: &HighlightArea<'_>,
    x: i32,
    y: i32,
) -> Option<OutlineQuad> {
    // `:901` — the HasOutlines gate runs BEFORE GetTileOutlineInfo.
    if !td::SET_HAS_OUTLINES.has(kind) {
        return None;
    }
    let (in_area, selected) = in_smart_cursor_highlight_area(area, x, y);
    if !in_area {
        return None;
    }
    // `:4522` — the integer average of the three light bytes.
    let num = (light[0] as i32 + light[1] as i32 + light[2] as i32) / 3;
    if num <= 10 {
        return None;
    }
    Some(OutlineQuad {
        sheet: format!("Misc/TileOutlines/Tiles_{kind}"),
        // `:1424` — the framed rect, full height.
        src: [fx + add_fr_x, fy + add_fr_y, width, height],
        color: selection_glow_color_bytes(selected, num),
    })
}

/// `NPC.buffColor` (`NPC.cs:92244-92251`): each channel is multiplied by the
/// float and truncated back to a byte (`(byte)((float)(int)channel * factor)`).
pub(crate) fn buff_color_bytes(c: [u8; 3], r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    [
        (c[0] as f32 * r) as u8,
        (c[1] as f32 * g) as u8,
        (c[2] as f32 * b) as u8,
        (255.0 * a) as u8,
    ]
}

/// XNA's `Color * float` operator (every channel, alpha included, truncated by
/// the `int` cast then clamped by the `Color(int,int,int,int)` ctor).
pub(crate) fn scale_rgba(c: [u8; 4], scale: f32) -> [u8; 4] {
    [
        (c[0] as f32 * scale) as u8,
        (c[1] as f32 * scale) as u8,
        (c[2] as f32 * scale) as u8,
        (c[3] as f32 * scale) as u8,
    ]
}

/// `Lighting.GlobalBrightness` (`Lighting.cs:109-116`): 1.2, or 1.0 while
/// `Main.player[Main.myPlayer].blind` (the Darkness buff); the outline pass
/// receives it as `player_blind` from `app/frame/draw.rs`.
pub(crate) fn global_brightness(blind: bool) -> f32 {
    if blind {
        1.0
    } else {
        tr_core::lighting::GLOBAL_BRIGHTNESS
    }
}

/// `Lighting.GetColor(x, y)` (`Lighting.cs:222-250`) as XNA bytes: the raw
/// engine cell light multiplied by `GlobalBrightness` (`:230` `float num =
/// GlobalBrightness * 255f`), truncated by the `(int)` cast and clamped at
/// 255 (`:234-244`).
pub(crate) fn light_color_bytes(cell: [f32; 3], blind: bool) -> [u8; 3] {
    let num = global_brightness(blind) * 255.0;
    [
        (cell[0] * num).min(255.0) as u8,
        (cell[1] * num).min(255.0) as u8,
        (cell[2] * num).min(255.0) as u8,
    ]
}

/// `Main.SmartCursorDirectionLocks` (`Main.cs:2603-2613`): the eight
/// quantised lock vectors in `Array.IndexOf` order (index 0 = up, 1 = NE,
/// 2 = right, … clockwise).
pub(crate) const SMART_CURSOR_DIRECTION_LOCKS: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// `Main.DrawSmartCursor`'s locked-direction arrow (`Main.cs:47882-47897`),
/// one quad: the `Frame(8, 1, frame)` column index and the world-pixel
/// offset from the smart-cursor cell's top-left `vector` (`:47894`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SmartCursorArrow {
    /// `num2 = Array.IndexOf(SmartCursorDirectionLocks, value)` (`:47885`).
    /// `-1` only for a direction outside the table (the C# still draws it
    /// when the target is replaceable; the lock sources quantise to the
    /// eight entries).
    pub frame: i32,
    /// `vector2 * (flag ? 16 : 20) + vector2 * num4` (`:47890-47894`).
    pub offset: [f32; 2],
}

/// `Main.DrawSmartCursor`'s locked-direction arrow gate + geometry
/// (`Main.cs:47882-47897`):
///
/// ```csharp
/// Point? lockedDesiredDirection = SmartCursorHelper.LockedDesiredDirection;
/// if (lockedDesiredDirection.HasValue)
/// {
///     int num2 = Array.IndexOf(SmartCursorDirectionLocks, lockedDesiredDirection.Value);
///     Tile tile = Main.tile[SmartCursorX + lockedDesiredDirection.Value.X,
///                             SmartCursorY + lockedDesiredDirection.Value.Y];
///     if ((num2 >= 0 && !tile.active()) || LocalPlayer.PlaceThing_IsReplaceableBlock(tile))
///     {
///         Asset<Texture2D> smartCursorArrow = TextureAssets.SmartCursorArrow;
///         Vector2 vector2 = lockedDesiredDirection.Value.ToVector2();
///         bool flag = num2 % 2 == 1;
///         float num3 = (float)((double)GlobalTimeWrappedHourly / 0.9 % 1.0);
///         float num4 = 2f - 2f * (float)Math.Sin(num3 * (float)Math.PI);
///         Vector2 position = vector + vector2 * (flag ? 16 : 20) + vector2 * num4;
///         spriteBatch.Draw(smartCursorArrow.Value, position,
///             smartCursorArrow.Frame(8, 1, num2), Color.White);
///     }
/// }
/// ```
///
/// `global_time_wrapped_hourly` is the port's `anim_time % 3600.0` f32; the
/// C# reads the double `Main.GlobalTimeWrappedHourly`, so this helper keeps
/// the C# double division/modulo before casting `num3` to f32
/// (`:47892-47893`). Wired by [`draw_tile_outlines_with_chests`]:
/// `app/frame/draw.rs` passes `App.smart_cursor.locked_desired_direction`
/// and `assets.rs` packs `UI/SmartCursorArrow` (`AssetInitializer.cs:557`).
pub(crate) fn smart_cursor_locked_arrow(
    world: &tr_core::World,
    smart_x: i32,
    smart_y: i32,
    locked_direction: Option<(i32, i32)>,
    global_time_wrapped_hourly: f32,
) -> Option<SmartCursorArrow> {
    let (dx, dy) = locked_direction?;
    // `:47885` — Array.IndexOf(SmartCursorDirectionLocks, value).
    let num2 = SMART_CURSOR_DIRECTION_LOCKS
        .iter()
        .position(|&d| d == (dx, dy))
        .map_or(-1, |i| i as i32);
    // `:47886` — the cell one step along the locked direction. The port's
    // `World::tile` returns None outside the world, treated as air
    // (inactive, kind 0); the C# array read sits inside valid bounds.
    let target = world.tile(smart_x + dx, smart_y + dy);
    let target_active = target.is_some_and(|t| t.active());
    let target_kind = target.map_or(0, |t| t.kind);
    // `:47887` — `(num2 >= 0 && !tile.active()) ||
    // LocalPlayer.PlaceThing_IsReplaceableBlock(tile)`.
    if !((num2 >= 0 && !target_active)
        || tr_core::tileobject::is_replaceable_block(target_kind))
    {
        return None;
    }
    // `:47891` — odd indices are the diagonals (the 16 px placement).
    let flag = num2 % 2 == 1;
    // `:47892-47893` — the 0.9 s pulse.
    let num3 = ((global_time_wrapped_hourly as f64) / 0.9 % 1.0) as f32;
    let num4 = 2.0f32 - 2.0f32 * ((num3 * std::f32::consts::PI) as f64).sin() as f32;
    // `:47894` — vector + vector2 * (flag ? 16 : 20) + vector2 * num4.
    let dist = (if flag { 16.0f32 } else { 20.0f32 }) + num4;
    Some(SmartCursorArrow {
        frame: num2,
        offset: [dx as f32 * dist, dy as f32 * dist],
    })
}

/// `Main.DrawSmartCursor`'s eight `MagicPixel` quads (`Main.cs:47871-47881`)
/// at the smart-cursor cell's top-left, in world pixels:
///
/// * four 8x8 fill quads at `(0,0)`, `(8,0)`, `(0,8)`, `(8,8)`, colour
///   `buffColor(light, 1, 0.9, 0.1, 1) * 0.6f` (`:47866-47874`) — the
///   translucent yellow fill (alpha 153);
/// * four border strips `(-2,0)`/`(16,0)` 2x16 and `(0,-2)`/`(0,16)` 16x2,
///   colour `buffColor(light, 1, 0.95, 0.3, 1)` (`:47875-47881`) — opaque
///   cyan-ish border (alpha 255).
///
/// `light` is `Lighting.GetColor(smartX, smartY)` (`:47864`) as XNA bytes.
pub(crate) fn smart_cursor_box_quads(light: [u8; 3]) -> [([f32; 2], [f32; 2], [u8; 4]); 8] {
    let fill = scale_rgba(buff_color_bytes(light, 1.0, 0.9, 0.1, 1.0), 0.6);
    let border = buff_color_bytes(light, 1.0, 0.95, 0.3, 1.0);
    [
        ([0.0, 0.0], [8.0, 8.0], fill),
        ([8.0, 0.0], [8.0, 8.0], fill),
        ([0.0, 8.0], [8.0, 8.0], fill),
        ([8.0, 8.0], [8.0, 8.0], fill),
        ([-2.0, 0.0], [2.0, 16.0], border),
        ([16.0, 0.0], [2.0, 16.0], border),
        ([0.0, -2.0], [16.0, 2.0], border),
        ([0.0, 16.0], [16.0, 2.0], border),
    ]
}

/// `Main.DrawSmartCursor`'s world→screen point (`Main.cs:47856-47859`):
/// `(tile*16 + offset - camera) * RenderZoom + screen/2`.
///
/// `zoom` MUST be the RenderZoom the world is drawn at (`Main.cs:63704` =
/// `ForcedMinimumZoom * GameZoomTarget`) — the exact inverse of
/// `Main.MouseWorld` (`Main.cs:2946-2957` + `PlayerInput.SetZoom_MouseInWorld`,
/// `PlayerInput.cs:2563-2577`). Using the bare game zoom here makes the box
/// leave the cursor on a forced-minimum-zoom view (bug 44); the mouse seam
/// (`world_sim/smart_cursor.rs`) uses the same product.
fn smart_cursor_box_pos(
    tx: i32,
    ty: i32,
    off: [f32; 2],
    camera: glam::Vec2,
    zoom: f32,
    screen: glam::Vec2,
) -> [f32; 2] {
    [
        (tx as f32 * tr_core::TILE_PX + off[0] - camera.x) * zoom + screen.x * 0.5,
        (ty as f32 * tr_core::TILE_PX + off[1] - camera.y) * zoom + screen.y * 0.5,
    ]
}

/// The pass hook (W4-g86 seam 2): walk the smart-interact coords list (the
/// C# gates every drawn tile through `InSmartCursorHighlightArea`, so only
/// listed cells can outline — the list walk is the same set, the pylon
/// pass's scan-instead-of-registry convention), resolve each cell's
/// `TileDrawData` through the same chain the tile pass uses
/// (`tiles.rs:653-734`: `draw_data` → `apply_world_corrections` →
/// `case_draw_data` → `apply_cases_a`) and push the `:1422-1428` quad into
/// the fused `world` range on the inter-layer key between the finished tile
/// passes and the entity tail (`push_sprite_between_tiles_and_entities`),
/// on the cell's own batch layer (A07-0248, `single_tile_layer`), so
/// it draws in the tile layer UNDER the NPC/player sprites while the G6
/// `WorldFrameKey` stays untouched (see the module doc's z-order section).
/// Returns the quad count.
///
/// This entry point keeps its caller's argument list and forwards the live
/// `Main.chest[]` store (`App.world_chests`) + `Main.player[myPlayer].blind`
/// (`Lighting.cs:109-116`) to [`draw_tile_outlines_with_chests`], so a basic
/// chest gets the `CacheSpecialDraws_Part2` 18-grid normalisation, the
/// bottom-row 18-px clamp and the open-lid row shift (+38/+76)
/// (`TileDrawing.cs:4321-4363`, `:4342-4353`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tile_outlines(
    r: &mut tr_render::sprite::SpriteRenderer,
    world: &tr_core::World,
    light: &tr_core::lighting::LightMap,
    camera: glam::Vec2,
    zoom: f32,
    screen: glam::Vec2,
    state: &crate::world_sim::smart_interact::SmartInteractState,
    tile_anim: &tr_core::drawdata_anim::TileAnimator,
    wind: &tr_core::wind::Wind,
    wiring: &tr_core::wiring::Wiring,
    party_is_up: bool,
    show_invisible: bool,
    player_center_x: Option<f32>,
    global_time: f32,
    // `SmartCursorHelper.LockedDesiredDirection` (`Main.cs:47882`) — the
    // locked-direction arrow input (`App.smart_cursor.locked_desired_direction`).
    locked_direction: Option<(i32, i32)>,
    weather_vane_bobframe: i32,
    weather: &tr_core::growth::WeatherCtx,
    player_dead: bool,
    hide_ui: bool,
    player_blind: bool,
    chests: &[crate::chest::WorldChest],
    temporary_animations: &crate::drawdata_cases_b::TemporaryAnimations,
) -> u32 {
    draw_tile_outlines_with_chests(
        r,
        world,
        light,
        camera,
        zoom,
        screen,
        state,
        tile_anim,
        wind,
        wiring,
        party_is_up,
        show_invisible,
        player_center_x,
        global_time,
        locked_direction,
        weather_vane_bobframe,
        weather,
        player_dead,
        hide_ui,
        player_blind,
        chests,
        temporary_animations,
    )
}

/// [`draw_tile_outlines`] with the live `Main.chest[]` store
/// (`App.world_chests`) for `CacheSpecialDraws_Part2`'s BasicChest block
/// (`TileDrawing.cs:1002`, `:4321-4363`): the lid frame shifts `addFrY` by
/// +38/+76 and the bottom row sets `tileHeight = 18`, feeding the `:1424`
/// outline rect (`tileFrameX + addFrX`, `tileFrameY + addFrY`, width,
/// height). The `chest_positions` map is the per-pass `_chestPositions`
/// cache, the `render/tiles.rs:1354` convention.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tile_outlines_with_chests(
    r: &mut tr_render::sprite::SpriteRenderer,
    world: &tr_core::World,
    light: &tr_core::lighting::LightMap,
    camera: glam::Vec2,
    zoom: f32,
    screen: glam::Vec2,
    state: &crate::world_sim::smart_interact::SmartInteractState,
    tile_anim: &tr_core::drawdata_anim::TileAnimator,
    wind: &tr_core::wind::Wind,
    wiring: &tr_core::wiring::Wiring,
    party_is_up: bool,
    show_invisible: bool,
    player_center_x: Option<f32>,
    global_time: f32,
    // `SmartCursorHelper.LockedDesiredDirection` (`Main.cs:47882`) — the
    // locked-direction arrow input (`App.smart_cursor.locked_desired_direction`).
    locked_direction: Option<(i32, i32)>,
    weather_vane_bobframe: i32,
    // The `GetTileDrawData` world corrections' weather inputs (the same
    // `WeatherCtx` the fused tile pass builds from `Main.raining`/cloudAlpha).
    weather: &tr_core::growth::WeatherCtx,
    // `Main.player[Main.myPlayer].dead` — the `DrawSmartCursor` refusal
    // (`Main.cs:47850`).
    player_dead: bool,
    // `Main.hideUI` (`Main.cs:4161`) — the `InSmartCursorHighlightArea`
    // refusal (`Main.cs:4161`, `if (hideUI) return false;`): the outline is
    // suppressed while the UI is hidden (the F11 toggle).
    hide_ui: bool,
    // `Main.player[Main.myPlayer].blind` (`Lighting.cs:109-116`) —
    // `GlobalBrightness` drops to 1.0 under the Darkness debuff.
    player_blind: bool,
    // `Main.chest[]` (`App.world_chests`) — the BasicChest lid-frame input.
    chests: &[crate::chest::WorldChest],
    temporary_animations: &crate::drawdata_cases_b::TemporaryAnimations,
) -> u32 {
    // `Main.DrawSmartCursor` (`Main.cs:47848-47898`, layer 2
    // `DrawInterface_2_SmartCursorTargets` `:45904-45908`): the vanilla
    // translucent selection box at `Main.SmartCursorX/Y` (`:2199-2201`). The
    // gate is `Main.SmartCursorShowing` (`:2197`, written by
    // `SmartCursorHelper.cs:161`) and `!player.dead` (`:47850`).
    //
    // The box is a separate, always-on overlay drawn AFTER the outline
    // (C# `DrawSmartCursor`'s own `spriteBatch` opened after the world;
    // the smart-interact ring only exists when a coords list is filled).
    let mut quads = 0u32;
    // `Main.DrawSmartCursor` opens its own `spriteBatch.Begin(... ZoomMatrix)`
    // AFTER the world (`Main.cs:47854-47855`), so the box draws ABOVE the
    // outline (which stays in the tile batch, `TileDrawing.cs:1427`). The
    // box quads are collected here and pushed AFTER the outline loop.
    // `Main.hideUI` (`Main.cs:64039`): the whole `DrawInterface` call (and
    // with it `DrawInterface_2_SmartCursorTargets` -> `DrawSmartCursor`)
    // sits inside `if (!hideUI)`, so neither the box nor the outline draws
    // while the UI is hidden (F11).
    let mut box_quads: Vec<([f32; 2], [f32; 2], [f32; 4])> = Vec::new();
    // The locked-direction arrow quad (pos, size, uv, tint), pushed right
    // after the eight box quads (`Main.cs:47882-47897`).
    let mut arrow_quad: Option<([f32; 2], [f32; 2], [f32; 4], [f32; 4])> = None;
    if state.smart_cursor_showing && !player_dead && !hide_ui {
        let tx = state.smart_cursor_x;
        let ty = state.smart_cursor_y;
        // `Lighting.GetColor(Main.SmartCursorX, Main.SmartCursorY)` (`:47864`)
        // as XNA bytes — `GetColor` multiplies by `GlobalBrightness`
        // before the `* 255` trunc (`Lighting.cs:222-250`). `GlobalBrightness`
        // drops to 1.0 while `player[myPlayer].blind` (`Lighting.cs:109-116`).
        let cell = light.get(tx, ty);
        let cell_bytes = light_color_bytes(cell, player_blind);
        for (off, size, color) in smart_cursor_box_quads(cell_bytes) {
            // `:47856-47859`: `vector = new Vector2(SmartCursorX,
            // SmartCursorY) * 16 - Main.screenPosition` in the
            // `GameViewMatrix.ZoomMatrix` transform, then the quad offsets.
            // The port's world→screen map is the tile pass's
            // `(world - camera) * zoom + screen/2`.
            // `:47860-47863`: the `gravDir == -1` Y flip is unreachable — the
            // port's gravDir is always 1 (`player.rs:729`).
            let pos = smart_cursor_box_pos(tx, ty, off, camera, zoom, screen);
            box_quads.push((
                pos,
                [size[0] * zoom, size[1] * zoom],
                [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ],
            ));
        }
        // `Main.cs:47882-47897`: the locked-direction arrow (`Frame(8, 1,
        // num2)` at `vector + dir * ((flag ? 16 : 20) + num4)`, Color.White)
        // draws right after the eight box quads when a direction is locked
        // and the target cell passes the gate. `Frame(8, 1, num2)` splits
        // the sheet's width into eight columns at the full sheet height.
        if let Some(arrow) =
            smart_cursor_locked_arrow(world, tx, ty, locked_direction, global_time)
        {
            if let Some((fw, fh)) = r.sheets.get("UI/SmartCursorArrow").map(|rect| {
                (
                    (rect[2] - rect[0]) * r.atlas_size.0 as f32 / 8.0,
                    (rect[3] - rect[1]) * r.atlas_size.1 as f32,
                )
            }) {
                if let Some(uv) =
                    r.uv("UI/SmartCursorArrow", arrow.frame as f32 * fw, 0.0, fw, fh)
                {
                    let pos =
                        smart_cursor_box_pos(tx, ty, arrow.offset, camera, zoom, screen);
                    arrow_quad = Some((
                        pos,
                        [fw * zoom, fh * zoom],
                        uv,
                        [1.0, 1.0, 1.0, 1.0],
                    ));
                }
            }
        }
    }
    if state.coords.is_empty() {
        // `TextureAssets.MagicPixel` is a 1x1 white texture (`:47865`'s
        // `Rectangle(0, 0, 1, 1)`); the renderer's `white_uv()` is its
        // untextured-quad stand-in.
        let white_uv = r.white_uv();
        for (pos, size, color) in box_quads {
            r.push_fx_sprite_rot(pos, size, white_uv, color, 0.0);
            quads += 1;
        }
        if let Some((pos, size, uv, color)) = arrow_quad {
            r.push_fx_sprite_rot(pos, size, uv, color, 0.0);
            quads += 1;
        }
        return quads;
    }
    let area = HighlightArea {
        coords: &state.coords,
        selected: &state.selected,
        // `Main.hideUI` (`Main.cs:4161`): `InSmartCursorHighlightArea`
        // returns false while the UI is hidden (`Main.cs:4161`), so the
        // outline pass draws nothing (a16-to1-2). The caller passes
        // `App::hide_ui` (`app/mod.rs:1331`, the F11 toggle).
        hide_ui,
        lx: state.lx,
        ly: state.ly,
        hx: state.hx,
        hy: state.hy,
    };
    let case_env = crate::drawdata_cases_b::CaseEnv {
        world,
        wind,
        wiring,
        inputs: crate::drawdata_cases_b::CaseInputs {
            weather_vane_bobframe,
            player_center_x,
            show_invisible_blocks: show_invisible,
            party_is_up,
            global_time_wrapped_hourly: global_time,
        },
    };
    let mut chest_positions: std::collections::HashMap<(i32, i32), Option<i32>> =
        std::collections::HashMap::new();
    for &(x, y) in &state.coords {
        let Some(tile) = world.tile(x, y) else { continue };
        if !tile.active() || !td::SET_HAS_OUTLINES.has(tile.kind) {
            continue;
        }
        // `TileDrawing.DrawSingleTile` `:992-996` + `:1023-1026`:
        // `bool flag2 = IsVisible(tile); if (!flag2) flag = false;` then
        // `if (!flag) return;` exits BEFORE the `:1422-1428` outline draw
        // tail, so an Echo-coated / always-invisible cell never outlines
        // (F587 c2230). Same shared gate as the tile pass
        // (`render/tiles.rs:2430-2437`).
        if !tr_core::scene::tile_is_visible(
            tile.kind,
            tile.frame_y,
            world.invisible_block(x, y),
            show_invisible,
        ) {
            continue;
        }
        // The tile pass's drawdata chain (`tiles.rs:653-734`), verbatim
        // inputs: the solid-above probe, the animator row/counter.
        let solid_above = world.tile(x, y - 1).is_some_and(|t| {
            t.active() && td::TILE_SOLID.has(t.kind) && !td::TILE_SOLID_TOP.has(t.kind)
        });
        let anim_row = if (tile.kind as usize) < td::TILE_COUNT {
            tile_anim.animation_row(tile.kind)
        } else {
            0
        };
        let anim_counter = if (tile.kind as usize) < td::TILE_COUNT {
            tile_anim.tile_frame_counter[tile.kind as usize]
        } else {
            0
        };
        let mut dd = tr_core::drawdata::draw_data(
            tile.kind,
            x,
            y,
            tile.frame_x,
            tile.frame_y,
            anim_row,
            solid_above,
        );
        dd.apply_world_corrections(
            world,
            tile.kind,
            x,
            y,
            tile.frame_x,
            tile.frame_y,
            anim_row,
            weather,
        );
        if let Some(cased) =
            crate::drawdata_cases_b::case_draw_data_with_temporary_animations(
                tile.kind,
                x,
                y,
                tile.frame_x,
                tile.frame_y,
                anim_row,
                anim_counter,
                dd,
                &case_env,
                Some(temporary_animations),
            )
        {
            dd = cased;
        }
        // `Lighting.GetColor(x, y)` (`TileDrawing.cs:879`) as XNA bytes —
        // the `cell_bytes` convention (`tiles.rs:725-730`), the RAW light
        // with `GlobalBrightness` (`Lighting.cs:222-250`) before the trunc.
        // The blind fold is the caller's `player[myPlayer].blind`
        // (`Lighting.cs:109-116`).
        let cell = light.get(x, y);
        let cell_bytes = light_color_bytes(cell, player_blind);
        // The glow result is discarded here (the outline pass draws none), so
        // the disco/tile-frame inputs are the neutral/first-frame values.
        let _glow = crate::drawdata_cases_a::apply_cases_a(
            &mut dd,
            world,
            tile,
            x,
            y,
            [cell_bytes[0], cell_bytes[1], cell_bytes[2], 255],
            255,
            0.0,
            [255, 0, 0],
            anim_row,
        );
        // `TileDrawing.cs:1002` — `DrawSingleTile` runs
        // `CacheSpecialDraws_Part2` AFTER `GetTileDrawData` + the switches
        // and BEFORE the source rectangle. The BasicChest block
        // (`:4321-4363`) shifts `addFrY` by +38/+76 for the open lid
        // (`Main.chest[].frame == 1/2`) and clamps the bottom row
        // (`num2 != 0`) to `tileHeight = 18`; the `:1424` outline rect
        // reads `tileFrameY + addFrY` and `tileHeight` after this step.
        // Same block as the tile pass (`render/tiles.rs:1751-1772`).
        if tr_core::drawdata_furniture::is_basic_chest(tile.kind) {
            let lid = crate::chest::chest_draw_frame(
                chests,
                &mut chest_positions,
                x,
                y,
                tile.frame_x,
                tile.frame_y,
            );
            apply_chest_outline_adjust(&mut dd, tile.kind, tile.frame_x, tile.frame_y, lid);
        }
        let fx = dd.frame_x_override.unwrap_or(tile.frame_x) as i32;
        let fy = dd.frame_y_override.unwrap_or(tile.frame_y) as i32;
        let Some(q) = tile_outline_quad(
            tile.kind,
            fx,
            fy,
            dd.add_fr_x as i32,
            dd.add_fr_y as i32,
            dd.width as i32,
            dd.height as i32,
            cell_bytes,
            &area,
            x,
            y,
        ) else {
            continue;
        };
        let Some(uv) = r.uv(
            &q.sheet,
            q.src[0] as f32,
            q.src[1] as f32,
            q.src[2] as f32,
            q.src[3] as f32,
        ) else {
            continue;
        };
        // `:1427` — the plain tileTop anchor: `x*16 - (width-16)/2`,
        // `y*16 + tileTop` (NO half-brick shift, NO draw_dx/dy nudge —
        // the C# tail builds its own vector, not `DrawSingleTile`'s).
        let pos = [
            x as f32 * tr_core::TILE_PX - (dd.width as f32 - 16.0) / 2.0,
            y as f32 * tr_core::TILE_PX + dd.top as f32,
        ];
        let uv = crate::render::player_layers::flip_uv(uv, dd.flip);
        let c = [
            q.color[0] as f32 / 255.0,
            q.color[1] as f32 / 255.0,
            q.color[2] as f32 / 255.0,
            q.color[3] as f32 / 255.0,
        ];
        // A07-0248 / `TileDrawing.cs:885-896` + `:1427`: the outline never
        // re-arms `SetLayer`, so it rides the cell's own `DrawSingleTile`
        // batch layer — the same `single_tile_layer(dd.top, dd.height)` pick
        // the tile pass arms before the cell sprite (`render/tiles.rs`),
        // computed on the same post-chest-adjust `dd`.
        let cell_layer = crate::render::tile_draw_pass::single_tile_layer(
            dd.top as i32,
            dd.height as i32,
        );
        // The outline rides the fused `world` range on the inter-layer key
        // between the finished tile passes and the trailing entity pushes
        // (`push_sprite_between_tiles_and_entities`): `reorder_layered`
        // sorts it inside the closed tile pass on `cell_layer` and UNDER the
        // NPC/player sprites — the C#
        // `Main.tileBatch.Draw(highlightTexture, …)` inside `DrawSingleTile`
        // (`TileDrawing.cs:885-896`, `:1427`).
        r.push_sprite_between_tiles_and_entities(
            pos,
            [dd.width as f32, dd.height as f32],
            uv,
            c,
            cell_layer,
        );
        quads += 1;
    }
    // The smart-cursor box flush (`Main.cs:47854-47855`, a spriteBatch opened
    // after the world): pushed AFTER the outline quads so it draws above them.
    let white_uv = r.white_uv();
    for (pos, size, color) in box_quads {
        r.push_fx_sprite_rot(pos, size, white_uv, color, 0.0);
        quads += 1;
    }
    if let Some((pos, size, uv, color)) = arrow_quad {
        r.push_fx_sprite_rot(pos, size, uv, color, 0.0);
        quads += 1;
    }
    quads
}

/// `CacheSpecialDraws_Part2`'s BasicChest arm (`TileDrawing.cs:4321-4363`)
/// applied to the outline pass's draw data: `addFrX = (frameX / 18) * 18 -
/// frameX`, `addFrY = ((frameY / 18) * 18 + lid 38/76) - frameY`, and the
/// bottom row (`frameY / 18 != 0`) overrides `tileHeight` to 18. `lid` is the
/// `Main.chest[].frame` value (`None` = no chest at the anchor, the C#
/// `_chestPositions[key] == -1` miss).
fn apply_chest_outline_adjust(
    dd: &mut tr_core::drawdata::TileDrawData,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    lid: Option<i32>,
) {
    let adj = tr_render::chest_frame_adjust(
        kind,
        frame_x,
        frame_y,
        dd.width as i16,
        dd.height as i16,
        lid,
    );
    dd.add_fr_x = adj.add_fr_x;
    dd.add_fr_y = adj.add_fr_y;
    if let Some(h) = adj.height_override {
        dd.height = h as u16;
    }
}

#[cfg(test)]
mod w4_g86_tests {
    use super::*;

    fn area<'a>(coords: &'a [(i32, i32)], selected: &'a [(i32, i32)]) -> HighlightArea<'a> {
        HighlightArea { coords, selected, hide_ui: false, lx: 0, ly: 0, hx: 100, hy: 100 }
    }

    /// The altar 26 outlines; the replica 695 never does (the HasOutlines
    /// set census, `TileID.cs:277`).
    #[test]
    fn w4_g86_the_altar_outlines_but_the_replica_does_not() {
        let a = area(&[(5, 5)], &[]);
        let q = tile_outline_quad(26, 0, 0, 0, 0, 16, 18, [90, 90, 90], &a, 5, 5);
        assert!(q.is_some(), "26 is in HasOutlines");
        assert_eq!(q.unwrap().sheet, "Misc/TileOutlines/Tiles_26");
        assert!(
            tile_outline_quad(695, 0, 0, 0, 0, 16, 18, [90, 90, 90], &a, 5, 5).is_none(),
            "695 is NOT in HasOutlines"
        );
    }

    /// The crimson columns (fx 54/72/90) keep the outline; the rect rides
    /// the resolved frame + addFr (`:1424`), full 18-px height.
    #[test]
    fn w4_g86_the_crimson_columns_outline_with_the_framed_rect() {
        let a = area(&[(5, 5)], &[(5, 5)]);
        let q = tile_outline_quad(26, 54, 18, 0, 0, 16, 18, [120, 120, 120], &a, 5, 5)
            .expect("the crimson column outlines");
        assert_eq!(q.src, [54, 18, 16, 18]);
        // selected: (avg, avg, avg/3, avg), avg = 120.
        assert_eq!(q.color, [120, 120, 40, 120]);
    }

    /// The ≤10 average-light refusal (`:4522-4523` in `GetTileOutlineInfo`):
    /// 10 refuses, 11 passes;
    /// the average is the INTEGER third (30+30+31)/3 = 30, not 30.33.
    #[test]
    fn w4_g86_the_dark_cell_refuses_at_ten_and_the_average_truncates() {
        let a = area(&[(5, 5)], &[]);
        assert!(tile_outline_quad(26, 0, 0, 0, 0, 16, 18, [10, 10, 10], &a, 5, 5).is_none());
        let q = tile_outline_quad(26, 0, 0, 0, 0, 16, 18, [11, 11, 11], &a, 5, 5)
            .expect("11 passes");
        // unselected: (avg/2, avg/2, avg/2, avg) = (5,5,5,11).
        assert_eq!(q.color, [5, 5, 5, 11]);
        let q2 = tile_outline_quad(26, 0, 0, 0, 0, 16, 18, [30, 30, 31], &a, 5, 5).unwrap();
        assert_eq!(q2.color, [15, 15, 15, 30], "(91)/3 truncates to 30");
    }

    /// `InSmartCursorHighlightArea`'s gate order: the selected out-param
    /// is computed even outside the area; hideUI refuses; the rect gate
    /// precedes the coords membership.
    #[test]
    fn w4_g86_the_highlight_area_gates_match_the_csharp_order() {
        // `actuallySelected` is `SmartInteractTileCoordsSelected.Contains`
        // (`Main.cs:4160`) - computed BEFORE the bounds/`hideUI` gates, so
        // the probe lists a point outside the interaction rect as selected.
        let mut a = area(&[(5, 5)], &[(5, 5), (200, 200)]);
        assert_eq!(in_smart_cursor_highlight_area(&a, 5, 5), (true, true));
        // Outside the interaction rect: not in area, but STILL selected.
        assert_eq!(in_smart_cursor_highlight_area(&a, 200, 200), (false, true));
        // In the rect but not in coords: not in area.
        assert_eq!(in_smart_cursor_highlight_area(&a, 6, 6), (false, false));
        // hideUI refuses even a listed cell (the selected flag survives).
        a.hide_ui = true;
        assert_eq!(in_smart_cursor_highlight_area(&a, 5, 5), (false, true));
    }

    /// The empty-list feed (the pre-wiring state) draws nothing — the
    /// outline lane is pixel-inert until the smart-cursor lists land.
    #[test]
    fn w4_g86_the_empty_feed_is_pixel_inert() {
        let a = area(&[], &[]);
        assert!(tile_outline_quad(26, 0, 0, 0, 0, 16, 18, [255, 255, 255], &a, 5, 5).is_none());
    }

    /// W4-g86 — the pylon/void-lens `selection_mode`
    /// (`TileDrawing.cs:8875-8882`/`:8909-8916`): 0 outside the area, 1
    /// inside-but-unselected, 2 when actuallySelected.
    #[test]
    fn w4_g86_the_selection_mode_follows_the_highlight_area() {
        // (5,5) in coords AND selected → 2; (6,6) in coords only → 1;
        // (200,200) outside the rect → 0.
        let a = HighlightArea {
            coords: &[(5, 5), (6, 6)],
            selected: &[(5, 5)],
            hide_ui: false,
            lx: 0,
            ly: 0,
            hx: 100,
            hy: 100,
        };
        assert_eq!(selection_mode(&a, 5, 5), 2);
        assert_eq!(selection_mode(&a, 6, 6), 1);
        assert_eq!(selection_mode(&a, 200, 200), 0);
        // hideUI forces 0 even for a listed cell.
        let a2 = HighlightArea { hide_ui: true, ..a };
        assert_eq!(selection_mode(&a2, 5, 5), 0);
    }

    /// The byte tint's integer maths (`Colors.cs:127-130`): the selected
    /// third and the unselected half both truncate; alpha is the raw avg.
    #[test]
    fn w4_g86_the_selection_tint_uses_integer_division() {
        assert_eq!(selection_glow_color_bytes(false, 101), [50, 50, 50, 101]);
        assert_eq!(selection_glow_color_bytes(true, 101), [101, 101, 33, 101]);
        assert_eq!(selection_glow_color_bytes(true, 255), [255, 255, 85, 255]);
    }

    /// `Main.DrawSmartCursor`'s eight quads (`Main.cs:47871-47881`): four 8x8
    /// fill tiles in the 16x16 cell, four 2-px border strips flanking it.
    #[test]
    fn w4_g86_the_smart_cursor_box_geometry_matches_the_csharp() {
        let q = smart_cursor_box_quads([255, 255, 255]);
        // Fill: the four 8x8 quads at (0,0), (8,0), (0,8), (8,8).
        assert_eq!(q[0].0, [0.0, 0.0]);
        assert_eq!(q[1].0, [8.0, 0.0]);
        assert_eq!(q[2].0, [0.0, 8.0]);
        assert_eq!(q[3].0, [8.0, 8.0]);
        for i in 0..4 {
            assert_eq!(q[i].1, [8.0, 8.0], "the fill quad {i} is 8x8");
        }
        // Border: (-2,0)/(16,0) 2x16, (0,-2)/(0,16) 16x2.
        assert_eq!(q[4].0, [-2.0, 0.0]);
        assert_eq!(q[4].1, [2.0, 16.0]);
        assert_eq!(q[5].0, [16.0, 0.0]);
        assert_eq!(q[5].1, [2.0, 16.0]);
        assert_eq!(q[6].0, [0.0, -2.0]);
        assert_eq!(q[6].1, [16.0, 2.0]);
        assert_eq!(q[7].0, [0.0, 16.0]);
        assert_eq!(q[7].1, [16.0, 2.0]);
    }

    /// The two box colours: the fill is `buffColor(light, 1, 0.9, 0.1, 1) *
    /// 0.6f` (translucent yellow, alpha 153); the border is
    /// `buffColor(light, 1, 0.95, 0.3, 1)` (opaque cyan-ish, alpha 255).
    /// At full white light the C# byte chain is
    /// `(255*1)*0.6=153`, `(255*0.9)*0.6=137`, `(255*0.1)*0.6=15` and
    /// `255*0.95=242`, `255*0.3=76`.
    #[test]
    fn w4_g86_the_smart_cursor_box_colours_use_the_fill_and_border_alphas() {
        let q = smart_cursor_box_quads([255, 255, 255]);
        for i in 0..4 {
            assert_eq!(q[i].2, [153, 137, 15, 153], "fill quad {i}");
        }
        for i in 4..8 {
            assert_eq!(q[i].2, [255, 242, 76, 255], "border quad {i}");
        }
        assert_eq!(q[0].2[3], 153, "the fill is the 0.6 alpha");
        assert_eq!(q[4].2[3], 255, "the border is the opaque 1.0 alpha");
        // `buffColor` truncates each channel (`NPC.cs:92244-92251`).
        assert_eq!(
            buff_color_bytes([255, 255, 255], 1.0, 0.9, 0.1, 1.0),
            [255, 229, 25, 255]
        );
        // A black cell keeps the same alphas (the light only scales RGB).
        let black = smart_cursor_box_quads([0, 0, 0]);
        assert_eq!(black[0].2, [0, 0, 0, 153]);
        assert_eq!(black[4].2, [0, 0, 0, 255]);
    }

    /// The ring's own alpha stays the raw `GetSelectionGlowColor` byte
    /// (`Colors.cs:127-130`) — the box translucency belongs to `DrawSmartCursor`
    /// only, never to the `HighlightMask` overlay.
    #[test]
    fn w4_g86_the_outline_ring_keeps_the_raw_light_alpha() {
        assert_eq!(selection_glow_color_bytes(true, 255), [255, 255, 85, 255]);
        assert_eq!(selection_glow_color_bytes(false, 101), [50, 50, 50, 101]);
        // The quad tint conversion is exactly `byte / 255` (no 0.6 factor).
        let q = tile_outline_quad(
            26,
            0,
            0,
            0,
            0,
            16,
            18,
            [255, 255, 255],
            &area(&[(5, 5)], &[(5, 5)]),
            5,
            5,
        )
        .expect("26 outlines");
        assert_eq!(q.color[3], 255);
    }

    /// Bug 44 — the smart-cursor box is the exact inverse of `Main.MouseWorld`:
    /// at the RenderZoom the world is drawn with (`Main.cs:63704`), the cell
    /// rect drawn by `DrawSmartCursor` (`:47856-47863`) contains the cursor.
    /// Using the bare game zoom (the reported ratio bug) moves it away.
    #[test]
    fn bug44_the_smart_cursor_box_inverts_the_mouse_world_transform() {
        use glam::Vec2;
        let camera = Vec2::new(1600.0, 900.0);
        let screen = Vec2::new(1920.0, 1080.0);
        // ForcedMinimumZoom 2 (`Main.cs:63694-63704`) * GameZoomTarget 1.
        let render_zoom = 2.0;
        let raw = Vec2::new(960.0 + 810.0, 540.0 + 243.0);
        // `Main.MouseWorld` (`Main.cs:2946-2957` +
        // `PlayerInput.cs:2563-2577`): divide the offset by RenderZoom.
        let mouse_world = camera + (raw - screen * 0.5) / render_zoom;
        let tx = (mouse_world.x / tr_core::TILE_PX).floor() as i32;
        let ty = (mouse_world.y / tr_core::TILE_PX).floor() as i32;
        let pos = smart_cursor_box_pos(tx, ty, [0.0, 0.0], camera, render_zoom, screen);
        let w = tr_core::TILE_PX * render_zoom;
        assert!(
            pos[0] <= raw.x && raw.x < pos[0] + w,
            "cell x [{}, {}) must contain the cursor x {}",
            pos[0],
            pos[0] + w,
            raw.x
        );
        assert!(
            pos[1] <= raw.y && raw.y < pos[1] + w,
            "cell y [{}, {}) must contain the cursor y {}",
            pos[1],
            pos[1] + w,
            raw.y
        );
        // Negative control: the game-zoom-only transform (the reported ratio
        // bug) puts the same cell far from the cursor.
        let bad = smart_cursor_box_pos(tx, ty, [0.0, 0.0], camera, 1.0, screen);
        assert!(
            (bad[0] - raw.x).abs() > w || (bad[1] - raw.y).abs() > w,
            "the App::zoom-only cell ({}, {}) must miss the cursor ({}, {})",
            bad[0],
            bad[1],
            raw.x,
            raw.y
        );
    }

    /// The wiring witnesses: the atlas pack covers exactly the HasOutlines
    /// set (`AssetInitializer.cs:661-666`) and the draw hook rides the
    /// per-frame range after the cached tile pass (the crack-overlay
    /// convention, `frame/draw.rs`).
    #[test]
    fn w4_g86_the_atlas_pack_and_the_draw_hook_are_wired() {
        let assets = include_str!("../assets.rs");
        assert!(
            assets.contains("Misc/TileOutlines/Tiles_{kind}"),
            "the HighlightMask sheets pack per HasOutlines id"
        );
        assert!(
            assets.contains("SET_HAS_OUTLINES.has(kind)"),
            "the pack gate is the HasOutlines set"
        );
        assert!(
            assets.contains("UI/SmartCursorArrow"),
            "the locked-direction arrow sheet packs (AssetInitializer.cs:557)"
        );
        let draw = include_str!("../app/frame/draw.rs");
        assert!(
            draw.contains("self.smart_cursor.locked_desired_direction"),
            "the locked-direction arrow input reaches the outline pass"
        );
        let src = include_str!("tile_outlines.rs");
        assert!(
            src.contains(
                "smart_cursor_locked_arrow(world, tx, ty, locked_direction, global_time)"
            ),
            "the DrawSmartCursor branch emits the locked-direction arrow"
        );
        let hook = draw
            .find("tile_outlines::draw_tile_outlines")
            .expect("the outline draw hook");
        let cache_close = draw.find("*world_key = Some(key);").unwrap();
        let pylons = draw.find("pylons::draw_pylons_trophies_void").unwrap();
        assert!(cache_close < hook, "the outline draws after the cached range");
        assert!(hook < pylons, "the outline draws before the pylon pass");
        // The feed call site: SmartInteractLookup right after the repoint.
        let editing = include_str!("../world_sim/editing.rs");
        let repoint = editing.find("smart_cursor::repoint").unwrap();
        let feed = editing
            .find("smart_interact::smart_interact_lookup")
            .expect("the feed call");
        assert!(repoint < feed, "Player.cs:25627-25628 order");
    }
}

#[cfg(test)]
mod audit3_c2231_tests {
    use super::*;
    use tr_core::drawdata::TileDrawData;

    /// c2231 (a16-060): the `CacheSpecialDraws_Part2` BasicChest arm
    /// (`TileDrawing.cs:4321-4363`) adjusts `addFrY` by the lid frame
    /// (+38 for frame 1, +76 for frame 2) and clamps the bottom row
    /// (`num2 != 0`) to `tileHeight = 18`; the `:1424` outline rect reads
    /// `tileFrameY + addFrY` and `tileHeight` after this step.
    #[test]
    fn the_basic_chest_outline_adjust_follows_cache_special_draws_part2() {
        // Closed top-left chest (kind 21, frame 0/0, lid 0): no shift, 16 tall.
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 21, 0, 0, Some(0));
        assert_eq!((dd.add_fr_x, dd.add_fr_y, dd.height), (0, 0, 16));
        // Bottom row (frameY 18): addFrY 0, height clamped to 18 (:4355-4358).
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 21, 0, 18, Some(0));
        assert_eq!((dd.add_fr_x, dd.add_fr_y, dd.height), (0, 0, 18));
        // Half-open lid (frame 1) on the bottom row: num5 = 18 + 38,
        // addFrY = 56 - 18 = 38 -> outline rect y = frameY + addFrY = 56.
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 21, 0, 18, Some(1));
        assert_eq!(dd.add_fr_y, 38);
        assert_eq!(18 + dd.add_fr_y as i32, 56);
        assert_eq!(dd.height, 18);
        // Fully open lid (frame 2, kind 467): num5 = 18 + 76 -> addFrY = 76.
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 467, 0, 18, Some(2));
        assert_eq!(dd.add_fr_y, 76);
        assert_eq!(18 + dd.add_fr_y as i32, 94);
        // Top row lid frame 1: num2 = 0, num5 = 38, addFrY = 38; the height
        // stays draw_data's (no bottom-row clamp).
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 21, 0, 0, Some(1));
        assert_eq!((dd.add_fr_y, dd.height), (38, 16));
        // A missing chest (lid None, the -1 miss) still normalises the
        // 18-grid frame: (20, 0) -> addFrX = 18 - 20 = -2.
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 21, 18, 18, None);
        assert_eq!((dd.add_fr_x, dd.add_fr_y, dd.height), (0, 0, 18));
        let mut dd = TileDrawData::default();
        apply_chest_outline_adjust(&mut dd, 21, 20, 0, None);
        assert_eq!(dd.add_fr_x, -2);
    }
}

#[cfg(test)]
mod audit3_f587_tests {
    use super::*;

    fn world_with_tile(w: i32, h: i32) -> tr_core::World {
        tr_core::World::new("t".into(), w, h)
    }

    fn put_active(world: &mut tr_core::World, x: i32, y: i32, kind: u16) {
        let t = world.tile_mut(x, y).expect("in bounds");
        t.kind = kind;
        t.flags |= tr_core::tile::FLAG_ACTIVE;
    }

    /// F587 c2229 (a16-169) — `Lighting.UpdateGlobalBrightness`
    /// (`Lighting.cs:109-116`):
    /// ```csharp
    /// GlobalBrightness = 1.2f;
    /// if (Main.player[Main.myPlayer].blind)
    /// {
    ///     GlobalBrightness = 1f;
    /// }
    /// ```
    /// and `Lighting.GetColor(int x, int y)` (`Lighting.cs:222-250`):
    /// `float num = GlobalBrightness * 255f;` then `(int)(color.X * num)`
    /// clamped at 255 (`:230-244`).
    #[test]
    fn f587_c2229_global_brightness_drops_to_one_when_blind() {
        assert_eq!(global_brightness(false), tr_core::lighting::GLOBAL_BRIGHTNESS);
        assert_eq!(global_brightness(false), 1.2);
        assert_eq!(global_brightness(true), 1.0);
        // Truncation + clamp: 1.2 * 255 = 306 -> clamped, 0.5 -> 153, 0.25 -> 76.
        assert_eq!(light_color_bytes([0.5, 0.25, 1.0], false), [153, 76, 255]);
        // Blind: 1.0 * 255 = 255, 0.5 -> 127, 0.25 -> 63.
        assert_eq!(light_color_bytes([0.5, 0.25, 1.0], true), [127, 63, 255]);
        assert_eq!(light_color_bytes([1.0, 1.0, 1.0], false), [255, 255, 255]);
    }

    /// F587 c2230 — `TileDrawing.IsVisible` (`TileDrawing.cs:1431-1452`):
    /// the Echo coating hides a 26 outline unless sight is granted; 541/631
    /// are always invisible and conveyor row 48 hides kind 19.
    #[test]
    fn f587_c2230_is_visible_hides_echo_and_always_invisible_tiles() {
        // Echo-coated altar 26: hidden without sight, shown with sight.
        assert!(!tr_core::scene::tile_is_visible(26, 0, true, false));
        assert!(tr_core::scene::tile_is_visible(26, 0, true, true));
        assert!(tr_core::scene::tile_is_visible(26, 0, false, false));
        // `case 541: case 631: flag = true;` — invisible regardless of the
        // coating bit.
        assert!(!tr_core::scene::tile_is_visible(541, 0, false, false));
        assert!(!tr_core::scene::tile_is_visible(631, 0, false, false));
        assert!(tr_core::scene::tile_is_visible(541, 0, false, true));
        // `case 19: if (tile.frameY / 18 == 48) flag = true;` (864 = 48*18).
        assert!(!tr_core::scene::tile_is_visible(19, 864, false, false));
        assert!(tr_core::scene::tile_is_visible(19, 846, false, false));
    }

    /// F587 c2230 — `TileDrawing.DrawSingleTile` (`TileDrawing.cs:992-996`,
    /// `:1023-1026`) clears `flag` when `IsVisible` is false and returns
    /// BEFORE the `:1422-1428` outline draw tail; the outline loop therefore
    /// carries the shared `scene::tile_is_visible` gate (source witness).
    #[test]
    fn f587_c2230_the_outline_loop_gates_on_tile_is_visible() {
        let raw = include_str!("tile_outlines.rs");
        let src = raw.replace("\r\n", "\n");
        let start = src.find("pub(crate) fn draw_tile_outlines(").unwrap();
        let body = &src[start..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert_eq!(
            body.matches("tr_core::scene::tile_is_visible(").count(),
            1,
            "the outline loop carries the one IsVisible gate"
        );
        let loop_head = body
            .find("for &(x, y) in &state.coords {")
            .expect("the outline coords loop");
        let gate = body
            .find("tr_core::scene::tile_is_visible(")
            .expect("the IsVisible gate");
        assert!(loop_head < gate, "the gate sits inside the coords loop");
        let end = (gate + 300).min(body.len());
        let gate_block = &body[gate..end];
        assert!(
            gate_block.contains("world.invisible_block(x, y),"),
            "the gate receives the Echo-coating bit"
        );
        assert!(
            gate_block.contains("show_invisible,"),
            "the gate receives the shared sight value"
        );
    }

    /// F587 c2229 (a16-168) — `Main.SmartCursorDirectionLocks`
    /// (`Main.cs:2603-2613`): eight entries in clockwise order from up;
    /// `Array.IndexOf` maps the lock vector to the arrow frame.
    #[test]
    fn f587_c2229_the_direction_lock_table_matches_main() {
        assert_eq!(
            SMART_CURSOR_DIRECTION_LOCKS,
            [
                (0, -1),
                (1, -1),
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
                (-1, -1),
            ]
        );
        // The odd indices are the diagonals (`num2 % 2 == 1` -> 16 px offset).
        for (i, d) in SMART_CURSOR_DIRECTION_LOCKS.iter().enumerate() {
            assert_eq!(i % 2 == 1, d.0 != 0 && d.1 != 0, "index {i} diagonal");
        }
    }

    /// F587 c2229 (a16-168) — `Main.DrawSmartCursor` (`Main.cs:47882-47897`):
    /// the arrow draws at the cell one step along `LockedDesiredDirection`
    /// when `(num2 >= 0 && !tile.active()) || PlaceThing_IsReplaceableBlock
    /// (tile)`, with frame index `num2` and offset
    /// `dir * ((flag ? 16 : 20) + num4)`, `num4 = 2 - 2 sin(num3 * PI)`,
    /// `num3 = GlobalTimeWrappedHourly / 0.9 % 1`.
    #[test]
    fn f587_c2229_the_locked_direction_arrow_matches_draw_smart_cursor() {
        let mut w = world_with_tile(16, 16);
        // No lock -> no arrow.
        assert_eq!(smart_cursor_locked_arrow(&w, 5, 5, None, 0.0), None);

        // Up (index 0, even -> 20 px base): empty cell above; at t = 0
        // num4 = 2 - 2 sin(0) = 2 -> offset (0, -22).
        let up = smart_cursor_locked_arrow(&w, 5, 5, Some((0, -1)), 0.0).unwrap();
        assert_eq!(up.frame, 0);
        assert_eq!(up.offset, [0.0, -22.0]);

        // NE (index 1, odd diagonal -> 16 px base): offset (18, -18).
        let ne = smart_cursor_locked_arrow(&w, 5, 5, Some((1, -1)), 0.0).unwrap();
        assert_eq!(ne.frame, 1);
        assert_eq!(ne.offset, [18.0, -18.0]);

        // Down (index 4, even): offset (0, 22).
        let down = smart_cursor_locked_arrow(&w, 5, 5, Some((0, 1)), 0.0).unwrap();
        assert_eq!(down.frame, 4);
        assert_eq!(down.offset, [0.0, 22.0]);

        // Pulse sample at t = 0.3: num3 = 1/3 -> num4 = 2 - 2 sin(PI/3)
        // ~= 0.26795 -> the even-frame distance is 20.26795.
        let pulse = smart_cursor_locked_arrow(&w, 5, 5, Some((0, 1)), 0.3).unwrap();
        assert!(
            (pulse.offset[1] - 20.26795).abs() < 1e-3,
            "num4 pulse: {}",
            pulse.offset[1]
        );

        // Active non-replaceable tile (stone 1: `!tileCut[1]` and
        // `!BreakableWhenPlacing[1]`) vetoes the arrow.
        put_active(&mut w, 5, 4, 1);
        assert_eq!(smart_cursor_locked_arrow(&w, 5, 5, Some((0, -1)), 0.0), None);

        // `Player.PlaceThing_IsReplaceableBlock` (`Player.cs:40147-40154`):
        // the drip band 373..=375 is always replaceable, and a non-exempt
        // `tileCut` tile (3) is too -> the arrow draws over the active cell.
        put_active(&mut w, 5, 4, 373);
        assert_eq!(
            smart_cursor_locked_arrow(&w, 5, 5, Some((0, -1)), 0.0)
                .unwrap()
                .frame,
            0
        );
        put_active(&mut w, 5, 4, 3);
        assert_eq!(
            smart_cursor_locked_arrow(&w, 5, 5, Some((0, -1)), 0.0)
                .unwrap()
                .frame,
            0
        );

        // A direction outside the 8-entry table: `Array.IndexOf` = -1, so
        // `(num2 >= 0 && !active)` is false; an inactive cell gives None,
        // while a replaceable active cell still enters with frame -1 (the
        // C# `Frame(8, 1, -1)` quirk).
        let mut w2 = world_with_tile(16, 16);
        assert_eq!(smart_cursor_locked_arrow(&w2, 5, 5, Some((2, 0)), 0.0), None);
        put_active(&mut w2, 7, 5, 373);
        let odd = smart_cursor_locked_arrow(&w2, 5, 5, Some((2, 0)), 0.0).unwrap();
        assert_eq!(odd.frame, -1);
        assert_eq!(odd.offset, [44.0, 0.0]);
    }
}

#[cfg(test)]
mod audit4_outline_layer_tests {
    /// Audit-4 c20844-c20848 — the outline quad leaves the trailing `fx`
    /// range and joins the fused `world` range on the inter-layer key
    /// (the last closed tile pass, between the finished tile passes and the
    /// entity tail; A07-0248 adds the cell layer), and the draw hook strips
    /// the previous frame's cached quads before the pass
    /// (`TileDrawing.cs:885-896`/`:1427`).
    #[test]
    fn c20844_the_outline_rides_the_world_range_between_tiles_and_entities() {
        let src = include_str!("tile_outlines.rs");
        assert!(
            src.contains("r.push_sprite_between_tiles_and_entities("),
            "the outline quad rides the world range's inter-layer key"
        );
        let draw = include_str!("../app/frame/draw.rs");
        let hook = draw.find("tile_outlines::draw_tile_outlines").unwrap();
        let clear = draw
            .find("renderer.clear_world_between_tiles_and_entities();")
            .expect("the cached outline layer is stripped each frame");
        let cache_close = draw.find("*world_key = Some(key);").unwrap();
        assert!(cache_close < clear && clear < hook, "clear then push, after the cached range");
    }

    /// A07-0248 — `TileDrawing.cs:885-896` + `:1427`: the outline inherits
    /// the cell's `DrawSingleTile` layer pick (`single_tile_layer`: tileTop < 0
    /// -> OverTiles, tileTop + tileHeight <= 16 -> Tiles, else BehindTiles),
    /// computed from the same post-chest-adjust `dd` the tile pass arms
    /// (`render/tiles.rs`), and hands it to the renderer's inter-layer push.
    #[test]
    fn a07_0248_outline_uses_the_cell_layer() {
        use tr_render::batch::{LAYER_BEHIND_TILES, LAYER_OVER_TILES, LAYER_TILES};
        let pick = crate::render::tile_draw_pass::single_tile_layer;
        assert_eq!(pick(-1, 16), LAYER_OVER_TILES, "tileTop < 0 -> OverTiles");
        assert_eq!(pick(0, 16), LAYER_TILES, "fits the row -> Tiles");
        assert_eq!(
            pick(0, 18),
            LAYER_BEHIND_TILES,
            "tileTop + tileHeight > 16 -> BehindTiles"
        );

        let src = include_str!("tile_outlines.rs");
        let start = src
            .find("pub(crate) fn draw_tile_outlines_with_chests(")
            .unwrap();
        let push = src
            .find("r.push_sprite_between_tiles_and_entities(")
            .unwrap();
        let body = &src[start..push];
        let chest = body
            .rfind("apply_chest_outline_adjust(&mut dd,")
            .expect("the chest adjust precedes the outline push");
        let layer = body
            .rfind("crate::render::tile_draw_pass::single_tile_layer(")
            .expect("the outline computes the cell layer from dd.top/dd.height");
        assert!(
            chest < layer,
            "the layer pick reads the same post-chest-adjust dd as the tile pass"
        );
        let call_end = src[push..]
            .find(");")
            .expect("outline push call closes")
            + push;
        let call = &src[push..call_end];
        assert!(
            call.contains("cell_layer"),
            "the outline push hands the cell layer to the renderer: {call}"
        );
    }
}
