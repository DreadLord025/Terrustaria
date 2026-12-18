//! The smart-cursor tile-outline overlay — `TileDrawing.GetTileOutlineInfo`
//! (`TileDrawing.cs:4478-4489`) + its draw tail (`:1404-1408`), gated by
//! `TileID.Sets.HasOutlines` (`TileID.cs:551`) and fed by
//! `Main.InSmartCursorHighlightArea` (`Main.cs:3945-3957`).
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
//! * frames — the height-18 group `TileDrawing.cs:4880-4908` is ported at
//!   `tr_core::drawdata::draw_data` (`drawdata.rs:327-347`, the d61/d62
//!   census verdict PORTED); 26 has no `Main.tileFrame` animation (no case
//!   in `AnimateTiles`, no first/second-switch stride) — the static rect is
//!   the whole frame story;
//! * glow — the altar's light is the `TileLightScanner` seed
//!   (`TileLightScanner.cs:2965-2983`), ported at
//!   `tile_light/scanner.rs:1051-1061` (the fx≥54 crimson-lamp arm + the
//!   purple demon arm, one `Next(-5,6)` draw each). There is NO
//!   `tileGlowMask[26]`/`[695]` row (`Main.cs:10024-10068` census) and no
//!   glow-switch case (`TileDrawing.cs:6049-6507`) — the scanner seed IS
//!   the glow;
//! * ambient particles — `DrawTiles_EmitParticles` `:7348-7361` rides the
//!   in-flight W4-d60 `tile_draw_particles` module (keep-one at the merge;
//!   this lane does NOT duplicate it);
//! * hammer damage — the ≥80-power/hardmode gate + the `HitTile` book +
//!   the refusal self-hurt are landed (S1-P-i31, `editing.rs::hammer_tile_hit`,
//!   `Player.cs:45665-45704`); the fail-tick dust type ladder
//!   (`WorldGen.cs:68970-68973`) rides the in-flight W4-g14
//!   `worldgen_dust_tile` module. The altar is NOT `tileSolid`
//!   (`Main.cs` init census — no `tileSolid[26]`), so `DrawTileCracks`
//!   (`Main.cs:61577`) never cracks it: the damage visual is the dust, not
//!   a crack overlay.
//!
//! **The MISSING verbatim piece this lane ports**: the smart-cursor
//! selection outline. 26 IS in `TileID.Sets.HasOutlines` (`TileID.cs:551`,
//! the `…, 16, 17, 18, 26, 77, …` tail); 695 is NOT (replicas never
//! outline). The port had no `GetTileOutlineInfo` counterpart at all
//! (research/09 row "Dangerous-tile outline … MISSING"; the pylon pass
//! feeds `selection_mode = 0` — `pylons.rs:35`). The outline texture
//! `Images/Misc/TileOutlines/Tiles_26` exists in the content dir
//! (`AssetInitializer.cs:356-360`).
//!
//! ## WIRED — the two feed seams (this commit)
//!
//! 1. `Main.SmartInteractTileCoords`/`…Selected` (the highlight-area point
//!    lists, `Main.cs:2035-2037`) are filled by
//!    `world_sim/smart_interact.rs` (`Player.SmartInteractLookup`,
//!    `Player.cs:17374-17398`, the `Player.cs:25447` seam right after the
//!    smart-cursor re-point); [`draw_tile_outlines`] scans the lists and
//!    resolves each cell's framed rect through the same `draw_data` chain
//!    the tile pass uses. The pass rides the always-rebuilt world-effect
//!    range (the `pylons.rs` convention) — the G6 `WorldFrameKey` is
//!    untouched, so the outline tracks the mouse every frame.
//! 2. The `HighlightMask` sheets are packed by `assets.rs`
//!    (`AssetInitializer.cs:356-362`: one `Misc/TileOutlines/Tiles_{kind}`
//!    per `HasOutlines` id, 95 sheets); [`tile_outline_quad`] returns the
//!    sheet name + rect + tint and the pass binds it through `r.uv`.
//!
//! ## Z-ORDER DEVIATION (deliberate, ANALYSIS-grade)
//!
//! The C# draws the outline at the END of `DrawSingleTile`
//! (`TileDrawing.cs:1404-1427`, after the base sprite + flames) with
//! `Main.tileBatch.Draw(highlightTexture, …)` — it does NOT re-arm the
//! layer, so the quad lands on whatever `DrawSingleTile` set at `:889-896`
//! (`Layer_BehindTiles` / `Layer_Tiles` / `Layer_OverTiles`): inside the
//! tile batch and UNDER every later entity draw.
//!
//! The port draws it in the trailing world-effect range
//! (`app/frame/draw.rs`, after the fused tile+entity pass closes with
//! `*world_key = Some(key)`), i.e. ABOVE the NPC/player sprites — the same
//! z-order approximation the pylon and tile-crack passes keep. The outline
//! cannot join the tile batch from this module: `render/tiles.rs` owns that
//! fused range and emits its entity sub-pass in the same buffer, and the G6
//! `WorldFrameKey` cache must not carry per-mouse-frame quads. The
//! behavioural fix (an outline sub-range between the tile and entity
//! submissions) belongs to `render/tiles.rs` + `app/frame/draw.rs`; the
//! deviation is recorded explicitly in `docs/ANALYSIS.md` ("The MISSING
//! verbatim piece — the smart-cursor selection outline", the z-order note).
//!
//! ## RNG census
//!
//! ZERO draws — `GetTileOutlineInfo`, `InSmartCursorHighlightArea` and
//! `GetSelectionGlowColor` are pure reads/integer maths. The outline never
//! touches a stream.

use tr_core::smart_cursor::in_tile_bounds;
use tr_core::tiledata as td;

/// `Main.InSmartCursorHighlightArea`'s state (`Main.cs:3945-3957`): the two
/// smart-interact point lists + the tile-interaction rect + `Main.hideUI`.
/// The lists are `Vec` membership tests in the C# (`List<Point>.Contains`);
/// the port keeps slices (order irrelevant, duplicates harmless).
pub(crate) struct HighlightArea<'a> {
    /// `Main.SmartInteractTileCoords` (`Main.cs:2035`).
    pub coords: &'a [(i32, i32)],
    /// `Main.SmartInteractTileCoordsSelected` (`Main.cs:2037`).
    pub selected: &'a [(i32, i32)],
    /// `Main.hideUI` (`:3948`).
    pub hide_ui: bool,
    /// `Main.TileInteractionLX/LY/HX/HY` (`:3952`).
    pub lx: i32,
    pub ly: i32,
    pub hx: i32,
    pub hy: i32,
}

/// `Main.InSmartCursorHighlightArea` (`Main.cs:3945-3957`) verbatim: the
/// selected-membership out-param is computed FIRST (even when the area
/// test fails), `hideUI` refuses, then the interaction-rect gate + the
/// coords membership. Returns `(in_area, actually_selected)`.
pub(crate) fn in_smart_cursor_highlight_area(
    area: &HighlightArea<'_>,
    x: i32,
    y: i32,
) -> (bool, bool) {
    // `:3947` — the out-param precedes every gate.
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
/// (`TileDrawing.cs:8687-8695` / `:8721-8729`): 0 outside the highlight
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

/// `Colors.GetSelectionGlowColor` (`Colors.cs:89-92`): the integer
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

/// The `GetTileOutlineInfo` result + the `:1404-1408` draw arguments: the
/// `HighlightMask[type]` sheet name, the framed source rect and the tint.
/// Position/centring reuse the tile's own `vector` maths (the `:1407`
/// anchor is the plain `tileTop` anchor, NOT the half-brick-shifted one).
pub(crate) struct OutlineQuad {
    /// `TextureAssets.HighlightMask[typeCache]` —
    /// `Images/Misc/TileOutlines/Tiles_{kind}` (`AssetInitializer.cs:360`).
    pub sheet: String,
    /// `new Rectangle(tileFrameX + addFrX, tileFrameY + addFrY,
    /// tileWidth, tileHeight)` (`:1406`) — the FULL height (no
    /// half-brick cut, unlike the base sprite's `rectangle`).
    pub src: [i32; 4],
    /// `Colors.GetSelectionGlowColor(actuallySelected, num)` (`:4486`).
    pub color: [u8; 4],
}

/// `TileDrawing.GetTileOutlineInfo` (`TileDrawing.cs:4478-4489`) + the
/// `HasOutlines` gate (`:893-896`) + the draw tail (`:1404-1408`), one
/// cell. `light` is `Lighting.GetColor(x, y)` as XNA bytes (the caller's
/// `cell_bytes` convention, `tiles.rs:725-730`); `fx/fy` are the RESOLVED
/// `tileFrameX/Y` and `add_fr_x/y`/`width`/`height` the `TileDrawData`
/// fields. `None` when the kind has no outline set, the cell is outside
/// the highlight area, or the average light is ≤ 10 (`:4483`).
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
    // `:893` — the HasOutlines gate runs BEFORE GetTileOutlineInfo.
    if !td::SET_HAS_OUTLINES.has(kind) {
        return None;
    }
    let (in_area, selected) = in_smart_cursor_highlight_area(area, x, y);
    if !in_area {
        return None;
    }
    // `:4482` — the integer average of the three light bytes.
    let num = (light[0] as i32 + light[1] as i32 + light[2] as i32) / 3;
    if num <= 10 {
        return None;
    }
    Some(OutlineQuad {
        sheet: format!("Misc/TileOutlines/Tiles_{kind}"),
        // `:1406` — the framed rect, full height.
        src: [fx + add_fr_x, fy + add_fr_y, width, height],
        color: selection_glow_color_bytes(selected, num),
    })
}

/// `Main.buffColor` (`Main.cs:38069-38076`): each channel is multiplied by the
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

/// `Main.DrawSmartCursor`'s eight `MagicPixel` quads (`Main.cs:46632-46642`)
/// at the smart-cursor cell's top-left, in world pixels:
///
/// * four 8x8 fill quads at `(0,0)`, `(8,0)`, `(0,8)`, `(8,8)`, colour
///   `buffColor(light, 1, 0.9, 0.1, 1) * 0.6f` (`:46627-46635`) — the
///   translucent yellow fill (alpha 153);
/// * four border strips `(-2,0)`/`(16,0)` 2x16 and `(0,-2)`/`(0,16)` 16x2,
///   colour `buffColor(light, 1, 0.95, 0.3, 1)` (`:46636-46642`) — opaque
///   cyan-ish border (alpha 255).
///
/// `light` is `Lighting.GetColor(smartX, smartY)` (`:46625`) as XNA bytes.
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

/// `Main.DrawSmartCursor`'s world→screen point (`Main.cs:46616-46620`):
/// `(tile*16 + offset - camera) * RenderZoom + screen/2`.
///
/// `zoom` MUST be the RenderZoom the world is drawn at (`Main.cs:61999` =
/// `ForcedMinimumZoom * GameZoomTarget`) — the exact inverse of
/// `Main.MouseWorld` (`Main.cs:2747-2757` + `PlayerInput.SetZoom_MouseInWorld`,
/// `PlayerInput.cs:2528-2542`). Using the bare game zoom here makes the box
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
/// `case_draw_data` → `apply_cases_a`) and push the `:1404-1408` quad into
/// the always-rebuilt world-effect range (screen space, the `pylons.rs`
/// convention — the G6-cached world range and its key stay untouched).
/// Returns the quad count.
///
/// This entry point keeps the caller's (unchanged) argument list: it runs
/// [`draw_tile_outlines_with_chests`] with an empty chest store, so a basic
/// chest still gets the `CacheSpecialDraws_Part2` 18-grid normalisation and
/// bottom-row 18-px clamp (`TileDrawing.cs:4321-4363`), but the open-lid
/// row shift (+38/+76) needs `App.world_chests` threaded from
/// `app/frame/draw.rs`.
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
    weather_vane_bobframe: i32,
    weather: &tr_core::growth::WeatherCtx,
    player_dead: bool,
    hide_ui: bool,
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
        weather_vane_bobframe,
        weather,
        player_dead,
        hide_ui,
        &[],
    )
}

/// [`draw_tile_outlines`] with the live `Main.chest[]` store
/// (`App.world_chests`) for `CacheSpecialDraws_Part2`'s BasicChest block
/// (`TileDrawing.cs:1002`, `:4321-4363`): the lid frame shifts `addFrY` by
/// +38/+76 and the bottom row sets `tileHeight = 18`, feeding the `:1406`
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
    weather_vane_bobframe: i32,
    // The `GetTileDrawData` world corrections' weather inputs (the same
    // `WeatherCtx` the fused tile pass builds from `Main.raining`/cloudAlpha).
    weather: &tr_core::growth::WeatherCtx,
    // `Main.player[Main.myPlayer].dead` — the `DrawSmartCursor` refusal
    // (`Main.cs:46611`).
    player_dead: bool,
    // `Main.hideUI` (`Main.cs:3948`) — the `InSmartCursorHighlightArea`
    // refusal (`Main.cs:4161`, `if (hideUI) return false;`): the outline is
    // suppressed while the UI is hidden (the F11 toggle).
    hide_ui: bool,
    // `Main.chest[]` (`App.world_chests`) — the BasicChest lid-frame input.
    chests: &[crate::chest::WorldChest],
) -> u32 {
    // `Main.DrawSmartCursor` (`Main.cs:46609-46658`, layer 2
    // `DrawInterface_2_SmartCursorTargets` `:46450-46453`): the vanilla
    // translucent selection box at `Main.SmartCursorX/Y` (`:2017-2019`). The
    // gate is `Main.SmartCursorShowing` (`:2015`, written by
    // `SmartCursorHelper.cs:161`) and `!player.dead` (`:46611`).
    //
    // The box draws BEFORE the outline (it is a separate, always-on overlay;
    // the smart-interact ring only exists when a coords list is filled).
    let mut quads = 0u32;
    if state.smart_cursor_showing && !player_dead {
        let tx = state.smart_cursor_x;
        let ty = state.smart_cursor_y;
        // `Lighting.GetColor(Main.SmartCursorX, Main.SmartCursorY)` (`:46625`)
        // as XNA bytes — `GetColor` multiplies by `GlobalBrightness`
        // before the `* 255` trunc (`Lighting.cs:224-239`).
        let cell = light.get(tx, ty);
        let num = tr_core::lighting::GLOBAL_BRIGHTNESS * 255.0;
        let cell_bytes = [
            (cell[0] * num).min(255.0) as u8,
            (cell[1] * num).min(255.0) as u8,
            (cell[2] * num).min(255.0) as u8,
        ];
        // `TextureAssets.MagicPixel` is a 1x1 white texture (`:46626`'s
        // `Rectangle(0, 0, 1, 1)`); the renderer's `white_uv()` is its
        // untextured-quad stand-in.
        let white_uv = r.white_uv();
        for (off, size, color) in smart_cursor_box_quads(cell_bytes) {
            // `:46617-46620`: `vector = new Vector2(SmartCursorX,
            // SmartCursorY) * 16 - Main.screenPosition` in the
            // `GameViewMatrix.ZoomMatrix` transform, then the quad offsets.
            // The port's world→screen map is the tile pass's
            // `(world - camera) * zoom + screen/2`.
            // `:46621-46624`: the `gravDir == -1` Y flip is unreachable — the
            // port's gravDir is always 1 (`player.rs:729`).
            let pos = smart_cursor_box_pos(tx, ty, off, camera, zoom, screen);
            r.push_fx_sprite_rot(
                pos,
                [size[0] * zoom, size[1] * zoom],
                white_uv,
                [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ],
                0.0,
            );
            quads += 1;
        }
    }
    if state.coords.is_empty() {
        return quads;
    }
    let area = HighlightArea {
        coords: &state.coords,
        selected: &state.selected,
        // `Main.hideUI` (`Main.cs:3948`): `InSmartCursorHighlightArea`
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
        if let Some(cased) = crate::drawdata_cases_b::case_draw_data(
            tile.kind,
            x,
            y,
            tile.frame_x,
            tile.frame_y,
            anim_row,
            anim_counter,
            dd,
            &case_env,
        ) {
            dd = cased;
        }
        // `Lighting.GetColor(x, y)` (`TileDrawing.cs:871`) as XNA bytes —
        // the `cell_bytes` convention (`tiles.rs:725-730`), the RAW light
        // with `GlobalBrightness` (`Lighting.cs:224-239`) before the trunc.
        let cell = light.get(x, y);
        let num = tr_core::lighting::GLOBAL_BRIGHTNESS * 255.0;
        let cell_bytes = [
            (cell[0] * num).min(255.0) as u8,
            (cell[1] * num).min(255.0) as u8,
            (cell[2] * num).min(255.0) as u8,
        ];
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
        // (`num2 != 0`) to `tileHeight = 18`; the `:1406` outline rect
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
        // `:1407` — the plain tileTop anchor: `x*16 - (width-16)/2`,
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
        // DEVIATION (see the module doc's z-order section): the fx range
        // draws after the fused tile+entity pass, so this quad sits ABOVE
        // the NPC/player sprites. The C# keeps it on `DrawSingleTile`'s
        // armed layer (`TileDrawing.cs:889-896`, `:1427`) UNDER them.
        r.push_fx_sprite_rot(
            [
                (pos[0] - camera.x) * zoom + screen.x * 0.5,
                (pos[1] - camera.y) * zoom + screen.y * 0.5,
            ],
            [dd.width as f32 * zoom, dd.height as f32 * zoom],
            uv,
            c,
            0.0,
        );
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
    /// set census, `TileID.cs:551`).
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
    /// the resolved frame + addFr (`:1406`), full 18-px height.
    #[test]
    fn w4_g86_the_crimson_columns_outline_with_the_framed_rect() {
        let a = area(&[(5, 5)], &[(5, 5)]);
        let q = tile_outline_quad(26, 54, 18, 0, 0, 16, 18, [120, 120, 120], &a, 5, 5)
            .expect("the crimson column outlines");
        assert_eq!(q.src, [54, 18, 16, 18]);
        // selected: (avg, avg, avg/3, avg), avg = 120.
        assert_eq!(q.color, [120, 120, 40, 120]);
    }

    /// The ≤10 average-light refusal (`:4483`): 10 refuses, 11 passes;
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
        // (`Main.cs:3947`) - computed BEFORE the bounds/`hideUI` gates, so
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
    /// (`TileDrawing.cs:8687-8695`/`:8721-8729`): 0 outside the area, 1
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

    /// The byte tint's integer maths (`Colors.cs:89-92`): the selected
    /// third and the unselected half both truncate; alpha is the raw avg.
    #[test]
    fn w4_g86_the_selection_tint_uses_integer_division() {
        assert_eq!(selection_glow_color_bytes(false, 101), [50, 50, 50, 101]);
        assert_eq!(selection_glow_color_bytes(true, 101), [101, 101, 33, 101]);
        assert_eq!(selection_glow_color_bytes(true, 255), [255, 255, 85, 255]);
    }

    /// `Main.DrawSmartCursor`'s eight quads (`Main.cs:46632-46642`): four 8x8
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
        // `buffColor` truncates each channel (`Main.cs:38069-38076`).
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
    /// (`Colors.cs:89-92`) — the box translucency belongs to `DrawSmartCursor`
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
    /// at the RenderZoom the world is drawn with (`Main.cs:61999`), the cell
    /// rect drawn by `DrawSmartCursor` (`:46616-46620`) contains the cursor.
    /// Using the bare game zoom (the reported ratio bug) moves it away.
    #[test]
    fn bug44_the_smart_cursor_box_inverts_the_mouse_world_transform() {
        use glam::Vec2;
        let camera = Vec2::new(1600.0, 900.0);
        let screen = Vec2::new(1920.0, 1080.0);
        // ForcedMinimumZoom 2 (`Main.cs:61989-61994`) * GameZoomTarget 1.
        let render_zoom = 2.0;
        let raw = Vec2::new(960.0 + 810.0, 540.0 + 243.0);
        // `Main.MouseWorld` (`Main.cs:2747-2757` +
        // `PlayerInput.cs:2528-2542`): divide the offset by RenderZoom.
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
    /// set (`AssetInitializer.cs:356-362`) and the draw hook rides the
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
        let draw = include_str!("../app/frame/draw.rs");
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
        assert!(repoint < feed, "Player.cs:25446-25447 order");
    }
}

#[cfg(test)]
mod audit3_c2231_tests {
    use super::*;
    use tr_core::drawdata::TileDrawData;

    /// c2231 (a16-060): the `CacheSpecialDraws_Part2` BasicChest arm
    /// (`TileDrawing.cs:4321-4363`) adjusts `addFrY` by the lid frame
    /// (+38 for frame 1, +76 for frame 2) and clamps the bottom row
    /// (`num2 != 0`) to `tileHeight = 18`; the `:1406` outline rect reads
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
