//! `TileDrawing.DrawMultiTileGrass` / `DrawMultiTileGrassInWind` — the
//! Plantera-bulb (238) slice (W4-g84). C# never draws a bulb cell through
//! `DrawSingleTile`: the draw-area switch registers the object's top-left
//! cell as a `TileCounterType.MultiTileGrass` special point
//! (`TileDrawing.cs:611-618` — `236/238/702`, `frameX % 36 == 0 &&
//! frameY == 0`), and `PostDrawTiles` draws the 2×2 object
//! (`DrawMultiTileGrass` `:8925-8992`, size arm `:8947-8951`;
//! `DrawMultiTileGrassInWind` `:9107-9223`) about its bottom-centre anchor.
//!
//! The port keeps the fused row-major tile pass and draws each bulb cell
//! inline with the special pass's per-cell transform — the sunflower
//! precedent (`render/tiles.rs::sunflower_sway`, the documented z-order
//! approximation, ANALYSIS "The Plantera bulb wind draw"). The animator row
//! (`Main.tileFrame[238]`, `Main.cs:18709-18718`, period 21 ticks / 4 rows)
//! and the case-238 metrics (`drawdata.rs` — top 2, `addFrY = row * 36`,
//! `TileDrawing.cs:5548-5551`) are already landed and feed the source rect
//! through the normal `resolve_tile_frame` path; this module adds the wind
//! transform that was missing.
//!
//! Scope: the full MultiTileGrass roster — the bulb family 236/238/702 (the
//! shared `TileDrawing.cs:611-618` / `:8947-8951` arms), the 2×2 default-arm
//! tiles 485/490/652, the frozen dragonfly jars 521-527 (`:9131-9140`), the
//! 3×2 oasis/echo plants 530/651/705 (`:8956-8961`), the 2×3 pinwheel 489
//! (`:8975-8978`), the 1×2 golf flag 493 with its wind-sign flip + ∓6 px
//! shift (`:8979-8982`, `:9174-9188`), the split-width 233 detritus
//! (`:8952-8955`) and the climbing 519 cattail (`:8983-8987`, `ClimbCatTail`
//! `:8994-9014`). The 27 sunflower is landed per-cell in `tiles.rs`. Only
//! 238 animates a row among the bulb family; 236/702 have no
//! `GetTileDrawData` case (`tileTop = 0`).
//!
//! Deviations (ANALYSIS "The Plantera bulb wind draw (W4-g84)"):
//! - the deferred special-point ordering is approximated inline (the
//!   sunflower precedent);
//! - the `DrawAnimatedTile_AdjustForVisionChangers` /
//!   `DrawTiles_GetLightOverride` chain (`:9167-9168`) is the d56 unwired
//!   lane — for 238 both are identity outside the unported vision potions
//!   and the Glow coating (the vine strip's recorded deviation);
//! - the `_rand.Next(4)` flag3 roll (`:9165`) runs in the inline special
//!   chain (`render/tiles.rs`), while the 238 dust-168 sparkle
//!   (`DrawTiles_EmitParticles` `:7090-7092`) stays the d60 unwired lane —
//!   adding the roll here would change the `_rand` stream order;
//! - the `SideFlags` seams (`:9198-9214`) feed only the unported LitNature
//!   shader (the vine strip's deviation).

use tr_core::wind::Wind;
use tr_core::World;

/// The Plantera bulb's 2×2 MultiTileGrass size (`TileDrawing.cs:8947-8951`:
/// `case 236: case 238: case 702: sizeX = (num4 = 2)`).
const SIZE: i32 = 2;

/// The frame-X window in which the draw-area switch registers a 530/705 cell
/// as a `MultiTileGrass` special. `case 530` requires `frameX < 270`
/// (`TileDrawing.cs:641-650`); `case 705` requires `frameX % 486 < 270`
/// (`:651-660`). A cell past that window `break`s out of the switch and falls
/// through to `DrawSingleTile` (`:729`) — the static single-cell draw — so the
/// 3×2 sway transform must not run on it. Every other kind in the roster
/// registers (or skips) through a test on the cell's own frame with no window
/// (that per-cell tuple is `registers_multi_tile_grass` /
/// `multi_tile_grass_registered`), so the window test is always `true` here.
pub(crate) fn in_multi_tile_grass_window(kind: u16, frame_x: i16) -> bool {
    match kind {
        // `frameX < 270` (`:642`).
        530 => frame_x < 270,
        // `frameX % 486 < 270` (`:652`) — keep the C# sign-of-dividend `%`
        // (`(int)frameX % 486`), not a Euclidean remainder.
        705 => (frame_x as i32) % 486 < 270,
        _ => true,
    }
}

/// The MultiTileGrass roster (`TileDrawing.cs:611-692` — every switch arm
/// that adds a `TileCounterType.MultiTileGrass` special point; 27 is the
/// sunflower, handled per-cell in `tiles.rs`).
pub(crate) fn is_multi_tile_grass_kind(kind: u16) -> bool {
    matches!(
        kind,
        236 | 238 | 702 | 233 | 652 | 651 | 530 | 705 | 485 | 489 | 490 | 521..=527 | 493 | 519
    )
}

/// The pre-`DrawSingleTile` switch's per-cell `MultiTileGrass` registration
/// test (`TileDrawing.cs:611-692`): a cell adds a `MultiTileGrass` special
/// point only when its OWN frame satisfies its kind's tuple. Every one of
/// these switch arms ends with `continue`, so a cell that fails the tuple is
/// not drawn by `DrawSingleTile` either; it draws only when it is covered by
/// a registered origin (see [`multi_tile_grass_registered`]).
fn registers_multi_tile_grass(kind: u16, frame_x: i16, frame_y: i16) -> bool {
    match kind {
        // `case 236: case 238: case 702:` `frameX % 36 == 0 && frameY == 0`
        // (`:611-618`).
        236 | 238 | 702 => frame_x % 36 == 0 && frame_y == 0,
        // `case 233:` `(frameY == 0 && frameX % 54 == 0) || (frameY == 36 &&
        // frameX % 36 == 0)` (`:619-628`).
        233 => (frame_y == 0 && frame_x % 54 == 0) || (frame_y == 36 && frame_x % 36 == 0),
        // `case 652:` `frameX % 36 == 0` — no `frameY` test (`:629-634`).
        652 => frame_x % 36 == 0,
        // `case 651:` `frameX % 54 == 0` — no `frameY` test (`:635-640`).
        651 => frame_x % 54 == 0,
        // `case 530:` `frameX < 270` then `frameX % 54 == 0 && frameY == 0`
        // (`:641-650`).
        530 => frame_x < 270 && frame_x % 54 == 0 && frame_y == 0,
        // `case 705:` `frameX % 486 < 270` then `frameX % 54 == 0 &&
        // frameY % 36 == 0` (`:651-660`).
        705 => (frame_x as i32) % 486 < 270 && frame_x % 54 == 0 && frame_y % 36 == 0,
        // `case 485: case 489: case 490:` and `case 521..527:`
        // `frameY == 0 && frameX % 36 == 0` (`:661-680`).
        485 | 489 | 490 | 521..=527 => frame_y == 0 && frame_x % 36 == 0,
        // `case 493:` `frameY == 0 && frameX % 18 == 0` (`:681-686`).
        493 => frame_y == 0 && frame_x % 18 == 0,
        // `case 519:` `frameX / 18 <= 4` (`:687-692`) — the registered base;
        // the stem/height test is `cattail_should_draw`.
        519 => frame_x / 18 <= 4,
        _ => false,
    }
}

/// Whether C# draws the cell `(tx, ty)` of a MultiTileGrass kind: either the
/// cell itself registers (`registers_multi_tile_grass` on its own frame), or
/// the object's top-left reconstructed from the cell's frame is an active
/// same-kind cell that registers. Because every switch arm
/// (`TileDrawing.cs:611-692`) ends with `continue`, an unregistered/orphan
/// cell (e.g. the bottom row of a 236/238/702 or 530/705 object whose
/// top-left was mined) never reaches `DrawSingleTile` and has no special
/// point, so C# draws nothing for it.
pub(crate) fn multi_tile_grass_registered(
    world: &World,
    kind: u16,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
) -> bool {
    if registers_multi_tile_grass(kind, frame_x, frame_y) {
        return true;
    }
    // Reconstruct the object's top-left on the same grid the sway transforms
    // use (`grass_sway_2x2` / `_3x2` / `_2x3` / `detritus_sway` /
    // `golf_flag_sway`).
    let (col, row) = match kind {
        // `Style2x2`: `frameX = 36*style + 18*col`, `frameY = 36*band + 18*row`.
        236 | 238 | 702 | 485 | 490 | 521..=527 | 652 => (
            (frame_x.rem_euclid(36) / 18) as i32,
            ((frame_y % 36) / 18) as i32,
        ),
        // `Style3x2`: `frameX = 54*style + 18*col`, `frameY = 36*band + 18*row`.
        530 | 651 | 705 => (
            (frame_x.rem_euclid(54) / 18) as i32,
            ((frame_y % 36) / 18) as i32,
        ),
        // `Style2xX` (489): `frameY = 18*row`.
        489 => ((frame_x.rem_euclid(36) / 18) as i32, (frame_y / 18) as i32),
        // 493 golf flag: 1 wide, `frameY = 18*row`.
        493 => (0, (frame_y / 18) as i32),
        // 233: split 3×2 (frameY 0/18, 54 px stride) / 2×2 (frameY 36/54, 36 px).
        233 => {
            let wide = frame_y == 0 || frame_y == 18;
            let stride = if wide { 54 } else { 36 };
            (
                (frame_x.rem_euclid(stride) / 18) as i32,
                ((frame_y / 18) % 2) as i32,
            )
        }
        _ => return false,
    };
    let Some(origin) = world.tile(tx - col, ty - row) else {
        return false;
    };
    origin.active()
        && origin.kind == kind
        && registers_multi_tile_grass(kind, origin.frame_x, origin.frame_y)
}

/// One bulb cell's wind transform — the `DrawNature` call's rotation and
/// vertical offset (`TileDrawing.cs:9189-9215`). Pure world/wind state, so
/// the maths is unit-testable without a GPU (the `VineSegment` shape).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BulbSway {
    /// `vector3.Y = |windCycle| * 2 * num3` (`:9189`) — the draw position's
    /// vertical offset; the horizontal lean comes from the rotation about
    /// the object's bottom-centre anchor.
    pub dy: f32,
    /// `rotation = windCycle * num * num3` with the default-arm factor
    /// `num = 0.15` (`:9128-9130`, `:9215`).
    pub rot: f32,
    /// `origin = vector - vector2` (`:9190`, `:9173`) — the rotation pivot
    /// relative to the cell sprite's top-left: the object's bottom-centre
    /// `(topLeftX*16 + sizeX*8, topLeftY*16 + 16*sizeY)` minus the cell's
    /// `(i*16, j*16 + tileTop)` (case 238's `tileTop = 2`).
    pub pivot: [f32; 2],
}

/// The bulb-family (236/238/702) specialization of [`grass_sway_2x2`] —
/// the default 0.15 factor, no freeze. Kept as the witness-facing entry
/// point for the original bulb tests; the dispatch calls the general
/// function directly.
#[cfg(test)]
pub(crate) fn bulb_sway(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    tile_top: i16,
    sunflower_wind_counter: f64,
) -> BulbSway {
    grass_sway_2x2(
        wind, world, tx, ty, frame_x, frame_y, tile_top,
        sunflower_wind_counter, 0.15, false,
    )
}

/// The general `DrawMultiTileGrassInWind` per-cell transform for the 2×2
/// default-arm family (`TileDrawing.cs:9107-9223`): the bulb family
/// 236/238/702, the antlion larva 485, the weather vane 490, the echo
/// detritus 652 and the dragonfly jars 521-527. The object's top-left is
/// reconstructed from the `Style2x2` frame grid (`frameX = 36*style +
/// 18*col`, `frameY = 18*row`); `num` is the type's sway factor (the
/// default arm's 0.15, `:9128-9130`) and `freeze` the 521-527 arm
/// (`num = 0`, `flag = false`, `:9131-9140`) that pins the jars static.
/// The 493 golf flag's wind-sign flip + ±6 px shift (`:9174-9188`) is NOT
/// here — it lives in the dedicated 1×2 arm.
pub(crate) fn grass_sway_2x2(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    tile_top: i16,
    sunflower_wind_counter: f64,
    num: f32,
    freeze: bool,
) -> BulbSway {
    let col = (frame_x.rem_euclid(36) / 18) as i32;
    // Object-relative row: the 2-row family's sheet band is 36 px
    // (`frameY = 18*row + 36*band`; 652 registers at any `frameX % 36 == 0`
    // with no frameY test, `TileDrawing.cs:629-634`, and its framing wraps
    // frameY by 36 — `WorldGen.cs:48888-48905`). For the kinds whose
    // registration pins `frameY == 0` (236/238/702, 485/490, 521-527) only
    // frameY 0/18 exist, so the modulo is a no-op there.
    let row = ((frame_y % 36) / 18) as i32;
    let top_left_x = tx - col;
    let top_left_y = ty - row;
    // `GetWindCycle(topLeftX, topLeftY, _sunflowerWindCounter)` (`:9109`) —
    // the MultiTileGrass pass rides the sunflower counter; the surface-band
    // and |wind| 0.08..0.18 gates live inside `Wind::cycle`.
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    // `flag = InAPlaceWithWind(topLeftX, topLeftY, sizeX, sizeY)` (`:9115`)
    // with the 2×2 window; the 521-527 arm forces it false (`:9139`).
    let in_wind =
        !freeze && wind.in_a_place_with_wind(world, top_left_x, top_left_y, SIZE, SIZE);
    // `num3 = 1 - (j - topLeftY + 1) / sizeY` (`:9155`), the 0-row guard
    // `num3 == 0 -> 0.1` (`:9156-9159`), and `!flag -> 0` (`:9160-9163`).
    let mut num3 = 1.0 - (row + 1) as f32 / SIZE as f32;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    BulbSway {
        dy: cycle.abs() * 2.0 * num3,
        rot: cycle * num * num3,
        pivot: [
            (top_left_x * 16 + SIZE * 8 - tx * 16) as f32,
            (top_left_y * 16 + 16 * SIZE - ty * 16 - tile_top as i32) as f32,
        ],
    }
}

/// The 3×2 MultiTileGrass transform (`TileDrawing.cs:8956-8961`: 530 oasis
/// plants, 651 echo detritus, 705 echo oasis — `sizeX = 3, sizeY = 2`). The
/// frame grid is `Style3x2` (`frameX = 54*style + 18*col`, `frameY = 18*row`
/// within the object — 705 additionally carries 36-px bands, so the object's
/// row is `(frameY % 36)/18`, `WorldGen.cs:69275`); the bottom-centre anchor is
/// `(topLeftX*16 + 24, topLeftY*16 + 32)`. All three take the default 0.15
/// factor. The 530 biome-row shift rides `GetTileDrawData` (already landed).
/// The dispatcher must gate the call with [`in_multi_tile_grass_window`]:
/// C# only registers the 530/705 frames in the first 270 px of the sheet
/// (`:641-660`) and draws the rest as static single cells (`DrawSingleTile`,
/// `:729`).
pub(crate) fn grass_sway_3x2(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    tile_top: i16,
    sunflower_wind_counter: f64,
) -> BulbSway {
    let col = (frame_x.rem_euclid(54) / 18) as i32;
    // The object's row is object-relative, not `frameY/18`: 705 registers at
    // `frameY % 36 == 0` (`TileDrawing.cs:651-660`) so frameY 0/36/72 are all
    // legal object tops, and the sheet really carries 36-px bands
    // (`frameX / 54 + frameY / 36 * 10`, `WorldGen.cs:69275`; the drawdata
    // idiom is `y - tileFrameY % 36 / 18 + 2`, `TileDrawing.cs:4764`). The
    // row inside the object is the band offset; 530 (`frameY == 0`, `:641-650`)
    // is unaffected (its frameY is only 0/18).
    let row = ((frame_y % 36) / 18) as i32;
    let top_left_x = tx - col;
    let top_left_y = ty - row;
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    let in_wind = wind.in_a_place_with_wind(world, top_left_x, top_left_y, 3, SIZE);
    let mut num3 = 1.0 - (row + 1) as f32 / SIZE as f32;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    BulbSway {
        dy: cycle.abs() * 2.0 * num3,
        rot: cycle * 0.15 * num3,
        pivot: [
            (top_left_x * 16 + 24 - tx * 16) as f32,
            (top_left_y * 16 + 16 * SIZE - ty * 16 - tile_top as i32) as f32,
        ],
    }
}

/// The 489 pinwheel's 2×3 MultiTileGrass transform
/// (`TileDrawing.cs:8975-8978`: `sizeX = 2, sizeY = 3`). The frame grid is
/// `Style2xX` (`frameX = 36*style + 18*col`, `frameY = 18*row`); the
/// bottom-centre anchor is `(topLeftX*16 + 16, topLeftY*16 + 48)`. The
/// default 0.15 factor applies; the spin animation rides the landed
/// `drawdata_cases_b` case 489 (`InAPlaceWithWind` + counter, `:4797-4811`).
pub(crate) fn grass_sway_2x3(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    tile_top: i16,
    sunflower_wind_counter: f64,
) -> BulbSway {
    let col = (frame_x.rem_euclid(36) / 18) as i32;
    let row = (frame_y / 18) as i32;
    let top_left_x = tx - col;
    let top_left_y = ty - row;
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    let in_wind = wind.in_a_place_with_wind(world, top_left_x, top_left_y, SIZE, 3);
    let mut num3 = 1.0 - (row + 1) as f32 / 3.0;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    BulbSway {
        dy: cycle.abs() * 2.0 * num3,
        rot: cycle * 0.15 * num3,
        pivot: [
            (top_left_x * 16 + SIZE * 8 - tx * 16) as f32,
            (top_left_y * 16 + 16 * 3 - ty * 16 - tile_top as i32) as f32,
        ],
    }
}

/// The 493 golf flag's wind transform PLUS its sprite flip / horizontal
/// shift (`TileDrawing.cs:9174-9190`). The 1×2 object (`:8979-8982`) sways
/// like the default family, but on frame row 0 the flag flips horizontally
/// when the wind blows right (`Main.WindForVisuals >= 0`) and shifts ∓6 px
/// so the pole stays put. Returns `(sway, flip_xor, dx)`: `flip_xor` toggles
/// the cell's `dd.flip`, `dx` shifts the draw X. Only frame row 0 carries
/// the flip/shift; the bottom row keeps the plain transform.
///
/// The pivot mirrors `Vector2 origin = vector - vector2;` (`:9190`), which
/// C# computes AFTER the `vector2.X` shift (`:9182`/`:9186`): the
/// cell-relative pivot is reduced by `dx`, while the draw position still
/// carries `dx`, so the pivot texel lands on `vector` (`DrawNature` at
/// `vector + (0, vector3.Y)`, `:9215`).
pub(crate) fn golf_flag_sway(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    tile_top: i16,
    sunflower_wind_counter: f64,
    base_flip: bool,
) -> (BulbSway, bool, f32) {
    let col = (frame_x.rem_euclid(18) / 18) as i32; // 1-wide: col always 0
    let row = (frame_y / 18) as i32;
    let top_left_x = tx - col;
    let top_left_y = ty - row;
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    let in_wind = wind.in_a_place_with_wind(world, top_left_x, top_left_y, 1, SIZE);
    let mut num3 = 1.0 - (row + 1) as f32 / SIZE as f32;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    let mut sway = BulbSway {
        dy: cycle.abs() * 2.0 * num3,
        rot: cycle * 0.15 * num3,
        pivot: [
            (top_left_x * 16 + 8 - tx * 16) as f32,
            (top_left_y * 16 + 16 * SIZE - ty * 16 - tile_top as i32) as f32,
        ],
    };
    // `if (tile.type == 493 && tile.frameY == 0)` (`:9174`).
    if frame_y != 0 {
        return (sway, false, 0.0);
    }
    // `tileSpriteEffect ^= FlipHorizontally` when `WindForVisuals >= 0`
    // (`:9176-9179`); the shift keys off the RESULTING flip (`:9180-9187`).
    let mut flip = base_flip;
    if wind.speed_current >= 0.0 {
        flip = !flip;
    }
    let dx = if !flip { -6.0 } else { 6.0 };
    // `vector2.X -=/+ 6f` happens BEFORE `Vector2 origin = vector - vector2;`
    // (`:9190`), so the cell-relative origin is `vector - (vector2 + dx)`.
    sway.pivot[0] -= dx;
    (sway, flip != base_flip, dx)
}

/// The 233 plant detritus's split-width MultiTileGrass transform
/// (`TileDrawing.cs:8952-8955`: `sizeX = frameY != 0 ? 2 : 3`, `sizeY = 2`).
/// Two shapes share the kind (`WorldGen.PlaceJunglePlant`,
/// `WorldGen.cs:47865-47943` / `:47781-47864`, the port's
/// `place_jungle_plant_detritus`): the 3×2 at frameY 0/18 (`frameX =
/// 54*style + 18*col`) and the 2×2 at frameY 36/54 (`frameX = 36*style +
/// 18*col`). The row within the object is `frameY/18 % 2`; the bottom-centre
/// anchor is `(topLeftX*16 + sizeX*8, topLeftY*16 + 32)`. Default 0.15.
pub(crate) fn detritus_sway(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    tile_top: i16,
    sunflower_wind_counter: f64,
) -> BulbSway {
    let wide = frame_y == 0 || frame_y == 18; // the 3×2 shape
    let size_x = if wide { 3 } else { 2 };
    let stride = if wide { 54 } else { 36 };
    let col = (frame_x.rem_euclid(stride) / 18) as i32;
    let row = (frame_y / 18 % 2) as i32;
    let top_left_x = tx - col;
    let top_left_y = ty - row;
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    let in_wind = wind.in_a_place_with_wind(world, top_left_x, top_left_y, size_x, SIZE);
    let mut num3 = 1.0 - (row + 1) as f32 / SIZE as f32;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    BulbSway {
        dy: cycle.abs() * 2.0 * num3,
        rot: cycle * 0.15 * num3,
        pivot: [
            (top_left_x * 16 + size_x * 8 - tx * 16) as f32,
            (top_left_y * 16 + 16 * SIZE - ty * 16 - tile_top as i32) as f32,
        ],
    }
}

/// `TileDrawing.ClimbCatTail` (`TileDrawing.cs:8994-9014`): walk up from the
/// cattail's registered cell counting active 519 cells until a non-519 /
/// inactive cell, a `frameX >= 180` flame-top, or row 10. Returns the height
/// (the object's `sizeY`); the driver shifts the anchor up by `height - 1`
/// (`:8985-8986`). The `while (num2 > 10)` head means a registered base at
/// tile row <= 10 returns 0 (`sizeY = 0` → the cell loop `:9144` draws
/// nothing).
pub(crate) fn climb_cat_tail(world: &World, origin_x: i32, origin_y: i32) -> i32 {
    let mut num = 0;
    let mut num2 = origin_y;
    while num2 > 10 {
        let Some(tile) = world.tile(origin_x, num2) else {
            break;
        };
        if !tile.active() || tile.kind != 519 {
            break;
        }
        if tile.frame_x >= 180 {
            num += 1;
            break;
        }
        num2 -= 1;
        num += 1;
    }
    num
}

/// The cattail stem base the inline pass reconstructs for the cell
/// `(tx, ty)`: walk down while the cell below is an active 519 that is not
/// the `frameX >= 180` flame top. C# registers the `MultiTileGrass` special
/// point ONLY at a 519 cell with `frameX / 18 <= 4` (`TileDrawing.cs:687-692`);
/// the upper stem frames (`90..162`) are drawn only as part of that object.
fn cattail_base_y(world: &World, tx: i32, ty: i32) -> i32 {
    let mut base_y = ty;
    while let Some(below) = world.tile(tx, base_y + 1) {
        if !below.active() || below.kind != 519 || below.frame_x >= 180 {
            break;
        }
        base_y += 1;
    }
    base_y
}

/// Whether the inline row-major pass may draw the 519 cell at `(tx, ty)`.
///
/// C# registers a `MultiTileGrass` special point ONLY at a 519 cell whose
/// `frameX / 18 <= 4` (`TileDrawing.cs:687-692`), and `DrawMultiTileGrass`
/// then draws nothing when `ClimbCatTail` returns 0 (`sizeY = 0`: the
/// `for (int j = topLeftY; j < topLeftY + sizeY; j++)` loop at `:9144` has
/// zero iterations, `topLeftY = base_y + 1`). The registration's `continue`
/// also skips `DrawSingleTile` for EVERY 519 cell, so a detached upper stem
/// cell (`frameX 90..162`, `frameX / 18 > 4`, no registered base below) is
/// not drawn at all in C#.
///
/// The port draws each 519 cell from its own loop iteration, so it must
/// gate the draw on: a registered base at/under the cell
/// (`frameX / 18 <= 4`, C# truncating integer division) AND a positive
/// `ClimbCatTail` height. `render/tiles.rs`'s 519 arm wires this gate (it
/// calls `cattail_should_draw` and skips the cell), and [`cattail_sway`]
/// keeps a finite fallback for the skipped case.
pub(crate) fn cattail_should_draw(world: &World, tx: i32, ty: i32) -> bool {
    let base_y = cattail_base_y(world, tx, ty);
    let Some(base) = world.tile(tx, base_y) else {
        return false;
    };
    base.active()
        && base.kind == 519
        && base.frame_x / 18 <= 4
        && climb_cat_tail(world, tx, base_y) > 0
}

/// The 519 cattail's MultiTileGrass transform (`TileDrawing.cs:8983-8987`,
/// `:9125-9127`): a 1-wide stem whose height is [`climb_cat_tail`]; the
/// registered cell is the stem BASE (`frameX / 18 <= 4`, `:687-692`), the
/// object's top-left shifts up by `height - 1` (`:8986`). The wind-place gate
/// probes only the TOP row
/// (`InAPlaceWithWind(topLeftX, topLeftY, sizeX, 1)`, `:9126`), not the full
/// stem. The bottom-centre anchor is `(topLeftX*16 + 8, topLeftY*16 +
/// 16*height)`; the 519 arm KEEPS `num = 0.07f` (`:9111`) — it never enters
/// the `default: num = 0.15f` arm (`:9128-9130`). `frameY` is the biome row
/// (constant down the stem), so the row within the object comes from the
/// cell's Y offset.
pub(crate) fn cattail_sway(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    tile_top: i16,
    sunflower_wind_counter: f64,
) -> BulbSway {
    // `ClimbCatTail(x, num3)` runs from the REGISTERED special point
    // (`TileDrawing.cs:8983-8986`), and only the base cell (`frameX / 18 <= 4`,
    // `:687-692`) is registered; the flame top alternates its frameX as it
    // animates, so the height must come from the stem's base, not from
    // whichever cell is being drawn. Walk down to that base first.
    let base_y = cattail_base_y(world, tx, ty);
    let height = climb_cat_tail(world, tx, base_y);
    // C#: `num4 = ClimbCatTail(x, num3); num3 -= num4 - 1;` (`:8985-8986`).
    // With height == 0 (base at tile row <= 10) topLeftY becomes
    // `base_y + 1` and the cell loop `for j < topLeftY + sizeY` (`:9144`)
    // draws NOTHING. The inline caller gates on [`cattail_should_draw`]
    // (wired in `render/tiles.rs`); return a finite neutral value instead of
    // the old `.max(1)` clamp that drew a cell C# skips.
    if height == 0 {
        return BulbSway {
            dy: 0.0,
            rot: 0.0,
            pivot: [0.0, 0.0],
        };
    }
    let top_left_x = tx;
    // `num3 -= num4 - 1` (`:8986`).
    let top_left_y = base_y - (height - 1);
    // `num3 = 1f - (j - topLeftY + 1) / sizeY` (`:9155`) uses the ONE
    // object-wide top-left, so the row is the drawn cell's offset into it.
    let row = ty - top_left_y;
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    // `flag = InAPlaceWithWind(topLeftX, topLeftY, sizeX, 1)` (`:9126`).
    let in_wind = wind.in_a_place_with_wind(world, top_left_x, top_left_y, 1, 1);
    let mut num3 = 1.0 - (row + 1) as f32 / height as f32;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    BulbSway {
        dy: cycle.abs() * 2.0 * num3,
        // `float num = 0.07f` (`:9111`) — the 519 arm only overrides the
        // wind-place flag (`:9125-9127`), not the default 0.15.
        rot: cycle * 0.07 * num3,
        pivot: [
            (top_left_x * 16 + 8 - tx * 16) as f32,
            (top_left_y * 16 + 16 * height - ty * 16 - tile_top as i32) as f32,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;

    fn empty_world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// A wind above the 0.08..0.18 gate under an infinite surface (the
    /// sunflower test's `windy` shape).
    fn windy() -> Wind {
        let mut wind = Wind::new(7);
        wind.speed_current = 0.5;
        wind.world_surface = f64::INFINITY;
        wind
    }

    /// A bulb object with its top-left at `(tlx, tly)`: the four cells carry
    /// frameX 0/18 (+36 per style) and frameY 0/18
    /// (`WorldGen.cs:47840-47855`).
    fn bulb_world(tlx: i32, tly: i32, style: i16) -> World {
        family_world(tlx, tly, style, 238)
    }

    /// A 2×2 default-arm object of any kind. The 485 antlion larva, the 490
    /// weather vane and the 652 echo detritus share the bulb's `Style2x2` grid
    /// (`WorldGen.cs:47840-47855`) and only differ in their `tileTop = 2`
    /// drawdata case (`TileDrawing.cs:4750-4752`, `:4785-4787`, `:4812-4814`).
    fn family_world(tlx: i32, tly: i32, style: i16, kind: u16) -> World {
        let mut w = empty_world();
        for row in 0..2 {
            for col in 0..2 {
                let i = w.index(tlx + col, tly + row);
                w.tiles[i].kind = kind;
                w.tiles[i].flags = FLAG_ACTIVE;
                w.tiles[i].frame_x = 36 * style + 18 * col as i16;
                w.tiles[i].frame_y = 18 * row as i16;
            }
        }
        w.compute_chunks();
        w
    }

    // W4-g84 witness 1 — the per-cell transform of `DrawMultiTileGrassInWind`
    // for the 2×2 bulb: the pivot reconstructs the SAME bottom-centre anchor
    // `(tlx*16 + 16, tly*16 + 32 - 2)` from every cell (the case-238
    // `tileTop = 2` rides `vector2`, `:9173`), the top row's num3 is 0.5 and
    // the bottom row's is the 0-guard 0.1 (`:9155-9159`), so dy/rot scale
    // exactly 5:1 between the rows, and rot = cycle * 0.15 * num3.
    #[test]
    fn w4_g84_bulb_sway_transform_per_cell() {
        let wind = windy();
        let world = bulb_world(10, 20, 0);
        let cycle = wind.cycle(10, 20, 0.0);
        assert!(cycle != 0.0, "the fixture wind must produce a live cycle");
        let mut top = None;
        let mut bottom = None;
        for row in 0..2_i32 {
            for col in 0..2_i32 {
                let (tx, ty) = (10 + col, 20 + row);
                let sw = bulb_sway(
                    &wind,
                    &world,
                    tx,
                    ty,
                    (18 * col) as i16,
                    (18 * row) as i16,
                    2,
                    0.0,
                );
                assert_eq!(
                    sw.pivot,
                    [(16 - 16 * col) as f32, (30 - 16 * row) as f32],
                    "pivot of cell ({tx}, {ty})"
                );
                if row == 0 {
                    assert_eq!(sw.dy, cycle.abs() * 2.0 * 0.5);
                    assert_eq!(sw.rot, cycle * 0.15 * 0.5);
                    top = Some(sw);
                } else {
                    // The bottom row's num3 hits the 0-guard 0.1.
                    assert_eq!(sw.dy, cycle.abs() * 2.0 * 0.1);
                    assert_eq!(sw.rot, cycle * 0.15 * 0.1);
                    bottom = Some(sw);
                }
            }
        }
        let (top, bottom) = (top.unwrap(), bottom.unwrap());
        // f32: the 0.1 factor is not a binary fraction, so the 5:1 row
        // ratio is checked with an ulp-scale tolerance, not bit-equality.
        assert!((top.dy - bottom.dy * 5.0).abs() < 1e-6);
        assert!((top.rot - bottom.rot * 5.0).abs() < 1e-6);
    }

    // W4-g84 witness 2 — the style column: a style-2 bulb's frameX 72/90
    // still reconstructs the same top-left (the `% 36` grid), and the two
    // columns of one object share the cycle (the anchor is the object's,
    // not the cell's).
    #[test]
    fn w4_g84_bulb_sway_reconstructs_the_style_grid() {
        let wind = windy();
        let world = bulb_world(12, 8, 2);
        let a = bulb_sway(&wind, &world, 12, 8, 72, 0, 2, 0.0);
        let b = bulb_sway(&wind, &world, 13, 9, 90, 18, 2, 0.0);
        assert_eq!(a.pivot, [16.0, 30.0]);
        assert_eq!(b.pivot, [0.0, 14.0]);
        // Same object → same cycle → the row ratio holds across columns
        // (ulp-scale tolerance: the 0.1 factor is not a binary fraction).
        assert!((a.rot - b.rot * 5.0).abs() < 1e-6);
        assert!((a.dy - b.dy * 5.0).abs() < 1e-6);
    }

    // W4-g84 witness 3 — the gates freeze the bulb: `!InAPlaceWithWind`
    // (a blocking wall inside the 2×2 window) zeroes num3 (`:9160-9163`),
    // `sway_enabled = false` zeroes the cycle (`GetWindCycle :7827-7832`),
    // and a calm wind (|wind| < 0.08) zeroes the lerp (`:7851`). The pivot
    // survives — the static draw keeps the anchor geometry.
    #[test]
    fn w4_g84_bulb_sway_gates_freeze_the_object() {
        let mut world = bulb_world(10, 20, 0);
        // Wall 1 (stone) does not allow wind (`WallID.Sets.AllowsWind`).
        let i = world.index(11, 21);
        world.tiles[i].wall = 1;
        let wind = windy();
        let sw = bulb_sway(&wind, &world, 10, 20, 0, 0, 2, 0.0);
        assert_eq!((sw.dy, sw.rot), (0.0, 0.0));
        assert_eq!(sw.pivot, [16.0, 30.0]);

        let world = bulb_world(10, 20, 0);
        let mut off = windy();
        off.sway_enabled = false;
        let sw = bulb_sway(&off, &world, 10, 20, 0, 0, 2, 0.0);
        assert_eq!((sw.dy, sw.rot), (0.0, 0.0));

        let mut calm = windy();
        calm.speed_current = 0.05;
        let sw = bulb_sway(&calm, &world, 10, 20, 0, 0, 2, 0.0);
        assert_eq!((sw.dy, sw.rot), (0.0, 0.0));
    }

    // W4-g84 witness 4 — the surface band: a bulb BELOW `Main.worldSurface`
    // (the jungle underground, where bulbs actually grow) gets cycle 0 from
    // `GetWindCycle`'s `y < worldSurface` gate (`:7845-7848`) — the object
    // draws static there, exactly like the C# special pass. The remix
    // world flips the band (`:7835-7842`).
    #[test]
    fn w4_g84_bulb_sway_surface_band() {
        let world = bulb_world(10, 20, 0);
        let mut wind = windy();
        wind.world_surface = 15.0; // the object at y=20 is underground
        let sw = bulb_sway(&wind, &world, 10, 20, 0, 0, 2, 0.0);
        assert_eq!((sw.dy, sw.rot), (0.0, 0.0));
        wind.remix_world = true; // remix: below-surface sways
        let sw = bulb_sway(&wind, &world, 10, 20, 0, 0, 2, 0.0);
        assert!(sw.rot != 0.0);
    }

    // W4-g84 follow-up witness 5 — the Life Fruit siblings 236/702 share the
    // bulb's 2×2 grid and 0.15 factor but carry NO `GetTileDrawData` case, so
    // `tileTop = 0` (vs 238's 2): the bottom-centre anchor is the same
    // `(tlx*16+16, tly*16+32)` but the pivot's Y is 2 px LARGER (the cell's
    // `vector2` has no +2). The shared registration `:611-618` and size arm
    // `:8947-8951` cover all three; only 238 animates (`:5548-5551`).
    #[test]
    fn w4_g84_life_fruit_siblings_use_top_zero() {
        let wind = windy();
        let world = bulb_world(10, 20, 0);
        // 238 (tileTop 2) vs 236/702 (tileTop 0), same cell, same object.
        let bulb = bulb_sway(&wind, &world, 10, 20, 0, 0, 2, 0.0);
        let fruit = bulb_sway(&wind, &world, 10, 20, 0, 0, 0, 0.0);
        assert_eq!(bulb.pivot, [16.0, 30.0]);
        assert_eq!(fruit.pivot, [16.0, 32.0]);
        // dy/rot are tileTop-independent (they ride num3 + the cycle only).
        assert_eq!(bulb.dy, fruit.dy);
        assert_eq!(bulb.rot, fruit.rot);
        // The bottom row's pivot: 238 → 14, fruit → 16.
        let bulb_b = bulb_sway(&wind, &world, 10, 21, 0, 18, 2, 0.0);
        let fruit_b = bulb_sway(&wind, &world, 10, 21, 0, 18, 0, 0.0);
        assert_eq!(bulb_b.pivot, [16.0, 14.0]);
        assert_eq!(fruit_b.pivot, [16.0, 16.0]);
    }

    // W4-g84 follow-up witness 6 — the 2×2 default-arm family (485 antlion
    // larva, 490 weather vane, 652 echo detritus) shares the bulb's grid and
    // 0.15 factor; all carry `tileTop = 2` (the GetTileDrawData cases
    // `:4750-4752`, `:4785-4787`, `:4812-4814`), so the top cell's anchor is
    // the literal `(tx*16+16, ty*16+32-2)` = `[16, 30]`, exactly like the 238
    // bulb. The fixture is a real kind-485 object (not 238), so this pins the
    // family's pivot from the C# constants instead of comparing a function to
    // itself.
    #[test]
    fn w4_g84_two_by_two_family_matches_the_bulb_pivot() {
        let wind = windy();
        let cycle = wind.cycle(10, 20, 0.0);
        assert!(cycle != 0.0, "the fixture wind must produce a live cycle");
        let world = family_world(10, 20, 0, 485);
        assert_eq!(world.tile(10, 20).unwrap().kind, 485);
        let larva = grass_sway_2x2(&wind, &world, 10, 20, 0, 0, 2, 0.0, 0.15, false);
        // Literal C# anchor: bottom-centre `(tlx*16+16, tly*16+32)`, tileTop 2.
        assert_eq!(larva.pivot, [16.0, 30.0]);
        // Top-row num3 = 0.5 (`:9155`: 1 - (0+1)/2), 0.15 factor (`:9129`).
        assert_eq!(larva.dy, cycle.abs() * 2.0 * 0.5);
        assert_eq!(larva.rot, cycle * 0.15 * 0.5);
        // Same object, bottom cell: row-1 num3 hits the 0-guard 0.1
        // (`:9156-9159`), so dy/rot scale 5:1 with the top cell — pinning that
        // the same tileTop 2 rides every row.
        let larva_b = grass_sway_2x2(&wind, &world, 10, 21, 0, 18, 2, 0.0, 0.15, false);
        assert_eq!(larva_b.pivot, [16.0, 14.0]);
        assert!((larva.dy - larva_b.dy * 5.0).abs() < 1e-6);
        assert!((larva.rot - larva_b.rot * 5.0).abs() < 1e-6);
    }

    // W4-g84 follow-up witness 7 — the dragonfly jars 521-527 freeze: the
    // `num = 0`, `flag = false` arm (`:9131-9140`) zeroes num3 regardless of
    // wind, so dy AND rot are 0 even in a live wind; the pivot survives (the
    // static draw keeps the anchor geometry).
    #[test]
    fn w4_g84_dragonfly_jars_freeze() {
        let wind = windy();
        let world = bulb_world(10, 20, 0);
        let cycle = wind.cycle(10, 20, 0.0);
        assert!(cycle != 0.0, "the fixture wind must produce a live cycle");
        let frozen = grass_sway_2x2(&wind, &world, 10, 20, 0, 0, 2, 0.0, 0.0, true);
        assert_eq!((frozen.dy, frozen.rot), (0.0, 0.0));
        assert_eq!(frozen.pivot, [16.0, 30.0]);
        // Even with the 0.15 factor passed, `freeze` still forces num3 = 0.
        let frozen2 = grass_sway_2x2(&wind, &world, 10, 20, 0, 0, 2, 0.0, 0.15, true);
        assert_eq!((frozen2.dy, frozen2.rot), (0.0, 0.0));
    }

    // W4-g84 follow-up witness 8 — the 3×2 oasis/echo plants (530/651/705):
    // the Style3x2 grid (`frameX = 54*style + 18*col`) reconstructs the same
    // top-left from all three columns, and the bottom-centre anchor is
    // `(tlx*16 + 24, tly*16 + 32)` — 8 px wider than the 2×2 family. The
    // per-row num3 ladder (0.5 top, 0.1 bottom) and 0.15 factor match.
    #[test]
    fn w4_g84_three_by_two_anchor_is_wider() {
        let wind = windy();
        let mut w = empty_world();
        for row in 0..2 {
            for col in 0..3 {
                let i = w.index(10 + col, 20 + row);
                w.tiles[i].kind = 530;
                w.tiles[i].flags = FLAG_ACTIVE;
                w.tiles[i].frame_x = (18 * col) as i16;
                w.tiles[i].frame_y = (18 * row) as i16;
            }
        }
        w.compute_chunks();
        let cycle = wind.cycle(10, 20, 0.0);
        assert!(cycle != 0.0);
        for col in 0..3_i32 {
            let sw = grass_sway_3x2(&wind, &w, 10 + col, 20, (18 * col) as i16, 0, 2, 0.0);
            assert_eq!(sw.pivot, [(24 - 16 * col) as f32, 30.0], "col {col}");
            assert_eq!(sw.dy, cycle.abs() * 2.0 * 0.5);
            assert_eq!(sw.rot, cycle * 0.15 * 0.5);
        }
        // A style-1 plant (frameX 54/72/90) still reconstructs the top-left.
        let a = grass_sway_3x2(&wind, &w, 10, 20, 54, 0, 2, 0.0);
        assert_eq!(a.pivot, [24.0, 30.0]);
    }

    // W4-g84 follow-up witness 9 — the 489 pinwheel's 2×3 anchor: the
    // bottom-centre is `(tlx*16+16, tly*16+48)` (sizeY 3, `:8788-8791`), the
    // num3 ladder is 2/3, 1/3, 0.1 across the three rows, and the 0.15
    // factor matches the default family.
    #[test]
    fn w4_g84_pinwheel_two_by_three_anchor() {
        let wind = windy();
        let mut w = empty_world();
        for row in 0..3 {
            for col in 0..2 {
                let i = w.index(10 + col, 20 + row);
                w.tiles[i].kind = 489;
                w.tiles[i].flags = FLAG_ACTIVE;
                w.tiles[i].frame_x = (18 * col) as i16;
                w.tiles[i].frame_y = (18 * row) as i16;
            }
        }
        w.compute_chunks();
        let cycle = wind.cycle(10, 20, 0.0);
        assert!(cycle != 0.0);
        let top = grass_sway_2x3(&wind, &w, 10, 20, 0, 0, 2, 0.0);
        let mid = grass_sway_2x3(&wind, &w, 10, 21, 0, 18, 2, 0.0);
        let bot = grass_sway_2x3(&wind, &w, 10, 22, 0, 36, 2, 0.0);
        assert_eq!(top.pivot, [16.0, 46.0]);
        assert_eq!(mid.pivot, [16.0, 30.0]);
        assert_eq!(bot.pivot, [16.0, 14.0]);
        // The ladder is the C# `1f - (row + 1) / 3f` evaluated in f32
        // (`TileDrawing.cs:9155-9163`), NOT the algebraically equal `2/3`
        // (the two round to different f32 values at row 1).
        let n3 = |row: i32| {
            let mut v = 1.0f32 - (row as f32 + 1.0) / 3.0;
            if v == 0.0 {
                v = 0.1;
            }
            v
        };
        assert_eq!(top.rot, cycle * 0.15 * n3(0));
        assert_eq!(mid.rot, cycle * 0.15 * n3(1));
        assert_eq!(bot.rot, cycle * 0.15 * 0.1);
    }

    // W4-g84 follow-up witness 10 — the 493 golf flag's wind-sign flip +
    // ∓6 px shift (`:9174-9188`): on frame row 0 a right-blowing wind
    // (speed >= 0) flips the sprite and shifts +6; a left wind keeps the
    // base flip and shifts -6. The bottom row (frameY 18) never flips or
    // shifts. The 1×2 anchor is `(tlx*16+8, tly*16+32)`.
    #[test]
    fn w4_g84_golf_flag_flip_and_shift() {
        let mut w = empty_world();
        for row in 0..2 {
            let i = w.index(10, 20 + row);
            w.tiles[i].kind = 493;
            w.tiles[i].flags = FLAG_ACTIVE;
            w.tiles[i].frame_x = 0;
            w.tiles[i].frame_y = (18 * row) as i16;
        }
        w.compute_chunks();
        let mut right = windy();
        right.speed_current = 0.5;
        let (sw, xor, dx) = golf_flag_sway(&right, &w, 10, 20, 0, 0, 2, 0.0, false);
        // `origin = vector - vector2` (`TileDrawing.cs:9190`) is computed
        // AFTER `vector2.X += 6f` (`:9186`), so the cell-relative pivot is
        // the 8 px anchor minus dx.
        assert_eq!(sw.pivot, [2.0, 30.0]);
        assert!(xor, "right wind flips the flag");
        assert_eq!(dx, 6.0);
        let mut left = windy();
        left.speed_current = -0.5;
        let (sw_l, xor_l, dx_l) = golf_flag_sway(&left, &w, 10, 20, 0, 0, 2, 0.0, false);
        // `vector2.X -= 6f` (`:9182`): pivot 8 - (-6) = 14.
        assert_eq!(sw_l.pivot, [14.0, 30.0]);
        assert!(!xor_l, "left wind keeps the base flip");
        assert_eq!(dx_l, -6.0);
        // The bottom row never flips/shifts regardless of wind.
        let (sw_b, xor_b, dx_b) = golf_flag_sway(&right, &w, 10, 21, 0, 18, 2, 0.0, false);
        assert_eq!(sw_b.pivot, [8.0, 14.0]);
        assert!(!xor_b);
        assert_eq!(dx_b, 0.0);
    }

    // W4-g84 follow-up witness 11 — the 233 detritus split width: the 3×2
    // shape (frameY 0/18, 54px stride) anchors at +24, the 2×2 shape
    // (frameY 36/54, 36px stride) at +16; both reconstruct the top-left from
    // their column and use the 2-row num3 ladder (0.5 / 0.1).
    #[test]
    fn w4_g84_detritus_split_width() {
        let wind = windy();
        let mut w = empty_world();
        // 3×2 shape: frameY 0/18, frameX 0/18/36.
        for row in 0..2 {
            for col in 0..3 {
                let i = w.index(10 + col, 20 + row);
                w.tiles[i].kind = 233;
                w.tiles[i].flags = FLAG_ACTIVE;
                w.tiles[i].frame_x = (18 * col) as i16;
                w.tiles[i].frame_y = (18 * row) as i16;
            }
        }
        // 2×2 shape: frameY 36/54, frameX 0/18.
        for row in 0..2 {
            for col in 0..2 {
                let i = w.index(20 + col, 20 + row);
                w.tiles[i].kind = 233;
                w.tiles[i].flags = FLAG_ACTIVE;
                w.tiles[i].frame_x = (18 * col) as i16;
                w.tiles[i].frame_y = (36 + 18 * row) as i16;
            }
        }
        w.compute_chunks();
        let wide_top = detritus_sway(&wind, &w, 10, 20, 0, 0, 2, 0.0);
        let wide_right = detritus_sway(&wind, &w, 12, 20, 36, 0, 2, 0.0);
        assert_eq!(wide_top.pivot, [24.0, 30.0]);
        assert_eq!(wide_right.pivot, [-8.0, 30.0]); // col 2: 24 - 32
        let narrow_top = detritus_sway(&wind, &w, 20, 20, 0, 36, 2, 0.0);
        let narrow_bot = detritus_sway(&wind, &w, 20, 21, 0, 54, 2, 0.0);
        assert_eq!(narrow_top.pivot, [16.0, 30.0]);
        assert_eq!(narrow_bot.pivot, [16.0, 14.0]);
        // The bottom row hits the 0.1 guard in both shapes.
        let cycle = wind.cycle(20, 20, 0.0);
        assert_eq!(narrow_bot.rot, cycle * 0.15 * 0.1);
    }

    // W4-g84 follow-up witness 12 — ClimbCatTail + the cattail transform: a
    // 3-cell stem (flame-top frameX 180 at the registered cell, two stem
    // cells below) climbs to height 3, the anchor shifts up 2 rows, and the
    // wind gate probes only the top row. The num3 ladder is 2/3, 1/3, 0.1.
    #[test]
    fn w4_g84_cattail_climb_and_top_row_gate() {
        let wind = windy();
        let mut w = empty_world();
        // Stem at x=10: rows 20 (flame-top), 21, 22 (base). frameY 0 biome.
        for (row, fx) in [(20, 180), (21, 126), (22, 0)] {
            let i = w.index(10, row);
            w.tiles[i].kind = 519;
            w.tiles[i].flags = FLAG_ACTIVE;
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = 0;
        }
        w.compute_chunks();
        // The registered special point is the BASE cell (frameX / 18 <= 4,
        // `TileDrawing.cs:687-692`): row 22 here. `ClimbCatTail` walks UP
        // from it (`:8994-9014`), counting the flame top at row 20.
        assert_eq!(climb_cat_tail(&w, 10, 22), 3);
        // topLeftY = 22 - (3 - 1) = 20; the base cell's own row index is 2,
        // so num3 = 1 - 3/3 = 0 -> 0.1 (`:9155-9163`).
        // Anchor Y = top_left_y*16 + 16*height = 20*16 + 48 = 368; the cell's
        // vector2 Y = 22*16 + tileTop 2 = 354; pivot Y = 368 - 354 = 14.
        let top = cattail_sway(&wind, &w, 10, 22, 2, 0.0);
        assert_eq!(top.pivot, [8.0, 14.0]);
        let cycle = wind.cycle(10, 20, 0.0);
        // The 519 arm keeps `num = 0.07f` (`TileDrawing.cs:9111`); case 519
        // (`:9125-9127`) overrides only the wind-place flag, never the 0.15
        // default. num3 = 1 - 3/3 -> 0.1 (`:9155-9163`).
        assert_eq!(top.rot, cycle * 0.07 * 0.1);
        // The height and the top-left are the OBJECT's, not the drawn cell's:
        // every cell of the stem rides the same `topLeftY = 20` / `sizeY = 3`,
        // so the pivot walks the ladder 46 / 30 / 14 (`vector2 = j*16 +
        // tileTop`, `vector.y = topLeftY*16 + 16*sizeY`, `:9173-9215`) and
        // num3 the ladder 2/3, 1/3, 0.1.
        let mid = cattail_sway(&wind, &w, 10, 21, 2, 0.0);
        assert_eq!(mid.pivot, [8.0, 30.0]);
        let flame = cattail_sway(&wind, &w, 10, 20, 2, 0.0);
        assert_eq!(flame.pivot, [8.0, 46.0]);
        let n3 = |row: i32| {
            let mut v = 1.0f32 - (row as f32 + 1.0) / 3.0;
            if v == 0.0 {
                v = 0.1;
            }
            v
        };
        assert_eq!(flame.rot, cycle * 0.07 * n3(0));
        assert_eq!(mid.rot, cycle * 0.07 * n3(1));
        // A wall blocking ONLY the top row (20) freezes the whole stem.
        let i = w.index(10, 20);
        w.tiles[i].wall = 1;
        let frozen = cattail_sway(&wind, &w, 10, 22, 2, 0.0);
        assert_eq!((frozen.dy, frozen.rot), (0.0, 0.0));
    }

    // F557 c2141 — `DrawMultiTileGrass` draws NOTHING when `ClimbCatTail`
    // returns 0 (`num4 = 0` -> `num3 -= -1` -> `topLeftY = base_y + 1`,
    // `sizeY = 0`: the cell loop `TileDrawing.cs:9144` is empty) and the
    // registration at `:687-692` only admits 519 cells with
    // `frameX / 18 <= 4`, with `continue` skipping `DrawSingleTile` for
    // every other 519 cell. The inline pass must gate on
    // `cattail_should_draw`; `cattail_sway` must not clamp height 0 to 1.
    #[test]
    fn f557_cattail_zero_height_and_unregistered_upper_stem_skip() {
        let wind = windy();
        // Base at tile row 10: `while (num2 > 10)` (`:8998`) runs zero
        // times -> height 0 -> sizeY 0 -> nothing drawn.
        let mut w = empty_world();
        let i = w.index(10, 10);
        w.tiles[i].kind = 519;
        w.tiles[i].flags = FLAG_ACTIVE;
        w.tiles[i].frame_x = 0;
        w.tiles[i].frame_y = 0;
        w.compute_chunks();
        assert_eq!(climb_cat_tail(&w, 10, 10), 0);
        assert!(!cattail_should_draw(&w, 10, 10));
        // height == 0 must stay finite (no div-by-zero); the neutral value
        // is a fallback for the case where `render/tiles.rs` skips the cell
        // via `cattail_should_draw`.
        let s = cattail_sway(&wind, &w, 10, 10, 2, 0.0);
        assert_eq!((s.dy, s.rot, s.pivot), (0.0, 0.0, [0.0, 0.0]));

        // Detached upper stem: frameX 126 (`frameX / 18 == 7 > 4`) with no
        // base below is not a registered special point -> C# skips it.
        let mut w2 = empty_world();
        let i = w2.index(10, 21);
        w2.tiles[i].kind = 519;
        w2.tiles[i].flags = FLAG_ACTIVE;
        w2.tiles[i].frame_x = 126;
        w2.tiles[i].frame_y = 0;
        w2.compute_chunks();
        assert!(!cattail_should_draw(&w2, 10, 21));

        // A registered stem (base frameX 0 at row 22): every cell of the
        // object draws, including the flame top and the upper stem cells.
        let mut w3 = empty_world();
        for (row, fx) in [(20, 180), (21, 126), (22, 0)] {
            let i = w3.index(10, row);
            w3.tiles[i].kind = 519;
            w3.tiles[i].flags = FLAG_ACTIVE;
            w3.tiles[i].frame_x = fx;
            w3.tiles[i].frame_y = 0;
        }
        w3.compute_chunks();
        for row in 20..=22 {
            assert!(cattail_should_draw(&w3, 10, row), "row {row}");
        }
        // Non-519 cell: false.
        assert!(!cattail_should_draw(&w3, 11, 21));
    }

    // A07-0207 (c20103/c20104, documented deviation — ANALYSIS "The
    // MultiTileGrass / MultiTileVines roster"): C# registers 652 at
    // `frameX % 36 == 0` and 651 at `frameX % 54 == 0` with NO `frameY`
    // gate (`TileDrawing.cs:629-640`), so the object's bottom-left cell is a
    // second `MultiTileGrass` special point and C# redraws the bottom row
    // from it as row 0 (`num3 = 0.5`, anchor one row lower). The port's
    // inline pass reconstructs the true top-left from `(frameX, frameY)`
    // and draws the bottom-left cell ONCE as row 1 (`num3 = 0.1`, anchor at
    // the object's real top-left) — this pins that normalised behaviour.
    #[test]
    fn a07_0207_651_652_bottom_left_cell_keeps_the_true_origin() {
        let wind = windy();
        let cycle = wind.cycle(10, 20, 0.0);
        assert!(cycle != 0.0, "the fixture wind must produce a live cycle");

        // 652 2×2, style 1 (frameX 36/54, frameY 0/18): the bottom-left cell
        // (frameX 36, frameY 18) passes the C# no-frameY registration tuple.
        let w652 = family_world(10, 20, 1, 652);
        assert!(multi_tile_grass_registered(&w652, 652, 10, 21, 36, 18));
        let top652 = grass_sway_2x2(&wind, &w652, 10, 20, 36, 0, 2, 0.0, 0.15, false);
        let bot652 = grass_sway_2x2(&wind, &w652, 10, 21, 36, 18, 2, 0.0, 0.15, false);
        assert_eq!(top652.pivot, [16.0, 30.0]);
        // True origin reconstructed: pivot [16, 14], row 1 → num3 0.1, NOT
        // the C# quirk origin at the cell itself ([16, 30], num3 0.5).
        assert_eq!(bot652.pivot, [16.0, 14.0]);
        assert_eq!(bot652.rot, cycle * 0.15 * 0.1);
        assert_eq!(bot652.dy, cycle.abs() * 2.0 * 0.1);
        assert_eq!(top652.rot, cycle * 0.15 * 0.5);

        // 651 3×2, style 1 (frameX 54/72/90, frameY 0/18): bottom-left
        // (frameX 54, frameY 18) is admitted as registered, and the sway
        // still reconstructs top-left (10, 20) → pivot [24, 14], num3 0.1.
        let mut w651 = empty_world();
        for row in 0..2 {
            for col in 0..3 {
                let i = w651.index(10 + col, 20 + row);
                w651.tiles[i].kind = 651;
                w651.tiles[i].flags = FLAG_ACTIVE;
                w651.tiles[i].frame_x = 54 + 18 * col as i16;
                w651.tiles[i].frame_y = 18 * row as i16;
            }
        }
        w651.compute_chunks();
        assert!(multi_tile_grass_registered(&w651, 651, 10, 21, 54, 18));
        let top651 = grass_sway_3x2(&wind, &w651, 10, 20, 54, 0, 2, 0.0);
        let bot651 = grass_sway_3x2(&wind, &w651, 10, 21, 54, 18, 2, 0.0);
        assert_eq!(top651.pivot, [24.0, 30.0]);
        assert_eq!(bot651.pivot, [24.0, 14.0]);
        assert_eq!(bot651.rot, cycle * 0.15 * 0.1);
        assert_eq!(top651.rot, cycle * 0.15 * 0.5);
    }
}
