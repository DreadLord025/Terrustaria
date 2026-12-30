//! The tile-crack overlay — `Main.DrawTileCracks` (`Main.cs:63218-63311`):
//! the mining-progress crack drawn on damaged tiles from the local player's
//! `HitTile` books. The solid-layer draw sites are
//! `TileDrawing.cs:737-738` (`hitReplace` first, then `hitTile`, crack type
//! 1); the wall sites are `WallDrawing.cs:206-207` (crack type 2).
//!
//! S1-G-1 wave C; W4-g77 re-armed onto the i29 `HitTile` book. The draw
//! pass is the verbatim `DrawTileCracks` walk over the REAL per-player
//! book (`App.hit_tile`, `tr_core::hit_tile::HitTile` — the S1-P-i29
//! mining hit-buffer): every one of the 501 `data` slots in index order
//! (`Main.cs:63226`), so abandoned hits keep drawing their crack stage
//! while the 60-tick TTL decay (`HitTile.cs:283-331`) drains the damage
//! back under the 20 floor. Recorded deviations (ANALYSIS "The tile-crack
//! overlay (S1-G-1 wave C)" — the W4-g77 book re-arm supersedes its
//! single-accumulator paragraph; the list below is current):
//! - both `hitReplace` and `hitTile` books are drawn (a16-tc1-1): the
//!   `hitReplace` book (`App.hit_replace`, fed by
//!   `world_sim/editing/block_swap.rs`) rides its own style column
//!   ([`CrackStyles::replace_styles`] — slot indices are per-book) chained
//!   through the one `HitTile.lastCrack` static (`HitTile.cs:80`); the
//!   wall-layer sites
//!   (`WallDrawing.cs:206-207`,
//!   crack type 2) run BEFORE the tile-layer sites (`TileDrawing.cs:737-738`)
//!   and `hitReplace` runs before `hitTile` in each pair. The port's fused
//!   cached range
//!   paints walls and tiles together, so the hook runs both pairs after it;
//!   to keep the C# z-order result (the active block draws over the wall
//!   crack) `crack_draw_plan` skips a wall-kind record whose cell holds a
//!   drawing active block (`WallDrawing.cs:206-207` precedes
//!   `TileDrawing.cs:737-738`);
//! - `HitTileObject.Clear`'s `crackStyle` roll (`HitTile.cs:29-44`, a static
//!   `UnifiedRandom` + the no-repeat-of-`lastCrack` loop) is seeded from the
//!   world seed instead of `DateTime.Now.Ticks` (the port's determinism
//!   rule, same deviation class as `NamedRngs::global`). The sim book is
//!   RNG-free (i29), so [`CrackStyles`] keeps the per-slot styles render-
//!   side and rolls when the slot's `clear_generation` advances — the C#
//!   rolls on `Clear`, so a slot cleared and re-prepared inside one frame
//!   still rerolls (the generation, not the `kind == 0` draw edge, is the
//!   reuse detector; a clear that is never reused still draws no roll in
//!   the port's lazy seam);
//! - `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:59650-59657`) reads
//!   the echo monolith / `CanSeeInvisibleBlocks` — the port stands it in
//!   with the `TR_SHOW_INVISIBLE` pin (`env::show_invisible`, the pylons
//!   pass's convention); the echo-coating bits are real
//!   (`World::invisible_block`/`invisible_wall`, `Tile.cs:528`/`:545`);
//! - the draw rides the per-frame world range right after the cached tile
//!   pass (`frame/draw.rs`), the port's stand-in for the solid-layer site —
//!   the crack must redraw every frame while the damage decays, so it
//!   cannot live inside the G6-cached range (the `WorldFrameKey` is
//!   untouched).

use std::fmt::Write as _;

use glam::Vec2;

use crate::render::special_points::is_tile_draw_layer_solid;
use tr_core::hit_tile::{HitTile, MAX_HITTILES};
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::tiledata::{SET_IS_A_TREE_TRUNK, TILE_SOLID, TILE_SOLID_TOP};
use tr_core::{TILE_PX, UnifiedRandom, World};
use tr_render::sprite::SpriteRenderer;
use tr_render::tile_visibility::is_visible;

/// `HitTile.TILE` (`HitTile.cs:70`).
pub(crate) const CRACK_TILE: i32 = 1;
/// `HitTile.WALL` (`HitTile.cs:72`).
pub(crate) const CRACK_WALL: i32 = 2;

/// `HitTile.HitTileObject`'s draw inputs (`HitTile.cs:11-27`): the cell, the
/// accumulated damage, the book's hit type and the crack-style column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CrackRecord {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) damage: i32,
    /// `HitTileObject.type` — 1 = tile book, 2 = wall book.
    pub(crate) kind: i32,
    pub(crate) crack_style: i32,
}

/// `HitTileObject.Clear`'s style roll (`HitTile.cs:40-43`): `rand.Next(4)`
/// re-rolled while it equals `lastCrack`. The port seeds the stream from the
/// world seed (see the module deviations) and keeps the last style per book.
pub(crate) fn roll_crack_style(rng: &mut UnifiedRandom, last_crack: &mut i32) -> i32 {
    let mut style = rng.next_max(4);
    while style == *last_crack {
        style = rng.next_max(4);
    }
    *last_crack = style;
    style
}

/// The `flag3`/`flag4` tile-shape classification (`Main.cs:63258-63283`):
/// does the crack draw on this tile, and does it use the tree columns?
/// Returns `(draw, tree_style)`.
pub(crate) fn crack_tile_shape(kind: u16, frame_x: i32, frame_y: i32) -> (bool, bool) {
    let mut flag3 = false;
    let mut flag4 = false;
    if kind == 10 {
        // The door never cracks (`:63258-63261`).
        flag3 = false;
    } else if TILE_SOLID.has(kind) && !TILE_SOLID_TOP.has(kind) {
        flag3 = true;
    } else if SET_IS_A_TREE_TRUNK.has(kind) {
        // `WorldGen.IsTreeType` (`WorldGen.cs`, `TileID.Sets.IsATreeTrunk`):
        // the trunk cells crack, the branch/root cells do not — the 22 px
        // frame-grid exclusion windows (`:63269-63274`).
        flag4 = true;
        let num = frame_x / 22;
        let num2 = frame_y / 22;
        if num2 < 9 {
            flag3 = ((num != 1 && num != 2) || num2 < 6 || num2 > 8)
                && (num != 3 || num2 > 2)
                && (num != 4 || num2 < 3 || num2 > 5)
                && (num != 5 || num2 < 6 || num2 > 8);
        }
    } else if kind == 72 {
        // The giant glowing mushroom's stem (`:63276-63283`). Kept verbatim
        // even though 72 is in `IsATreeTrunk` (bits 71-77), so the tree arm
        // above claims it first and this arm is unreachable in 1.4.6.2.
        flag4 = true;
        if frame_x <= 34 {
            flag3 = true;
        }
    }
    (flag3, flag4)
}

/// The damage → crack row ladder (`Main.cs:63286-63302`): <20 draws nothing
/// (checked by the caller), 20..39 row 0, 40..59 row 1, 60..79 row 2, 80+
/// row 3.
pub(crate) fn crack_row(damage: i32) -> i32 {
    if damage >= 80 {
        3
    } else if damage >= 60 {
        2
    } else if damage >= 40 {
        1
    } else {
        0
    }
}

/// The crack source rect (`Main.cs:63303-63307`): `crackStyle * 18` column
/// on the `row * 18` row of the 16 px `TileCrack` sheet; the tree arm
/// shifts to column `4 + crackStyle / 2`.
pub(crate) fn crack_source_rect(crack_style: i32, row: i32, tree_style: bool) -> [f32; 4] {
    let mut x = crack_style * 18;
    if tree_style {
        x = (4 + crack_style / 2) * 18;
    }
    [x as f32, (row * 18) as f32, 16.0, 16.0]
}

/// One record's draw decision — every `continue` arm of
/// `Main.DrawTileCracks` (`Main.cs:63226-63307`) plus the source rect, so
/// the whole pass is unit-testable without a renderer. `None` = the record
/// draws nothing; `Some((sx, sy, sw, sh))` = the `TileCrack` source rect.
/// `show_invisible` stands in for `Main.ShouldShowInvisibleBlocksAndWalls`
/// (`Main.cs:59650-59657`, the `TR_SHOW_INVISIBLE` pin — module deviations).
pub(crate) fn crack_draw_plan(
    world: &World,
    hit: &CrackRecord,
    crack_type: i32,
    show_invisible: bool,
) -> Option<[f32; 4]> {
    // `:63228-63236`: the book-type filter and the <20 damage skip.
    if hit.kind != crack_type {
        return None;
    }
    let damage = hit.damage;
    if damage < 20 {
        return None;
    }
    let (x, y) = (hit.x, hit.y);
    // `WorldGen.InWorld(x, y)` (`WorldGen.cs:9640-9648`, fluff 0).
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        return None;
    }
    let tile = world.tile(x, y)?;
    // `:63243-63251`: the tile arm needs an active block that is not
    // echo-hidden (`flag || !invisibleBlock()`), the wall arm a wall
    // that is not echo-hidden (`flag || !invisibleWall()`).
    let visible = match crack_type {
        CRACK_TILE => tile.active() && (show_invisible || !world.invisible_block(x, y)),
        // C# draws the wall cracks at the end of the wall pass
        // (`WallDrawing.cs:206-207`), BEFORE the tile pass draws the blocks
        // (`TileDrawing.cs:737-738`), so only a tile that pass really draws
        // as a full block over the cell hides the wall crack (A07-0114):
        // active, solid draw layer (`IsTileDrawLayerSolid`,
        // `TileDrawing.cs:4509-4516`), not sloped/half-brick (`:63284`) and
        // visible (`IsVisible`, `:1431-1452` — echo coating + the
        // always-hidden 541/631 and platform row 48). This port runs both
        // crack pairs after the fused cached wall+tile pass, so a tree trunk,
        // torch/furniture or echo-hidden block still leaves the wall crack
        // drawn instead of dropping it for ANY active tile.
        CRACK_WALL => {
            let covered = tile.active()
                && is_tile_draw_layer_solid(tile.kind)
                && tile.slope() == 0
                && !tile.half_brick()
                && is_visible(
                    tile.kind,
                    tile.frame_y,
                    world.invisible_block(x, y),
                    show_invisible,
                );
            tile.wall != 0
                && (show_invisible || !world.invisible_wall(x, y))
                && !covered
        }
        _ => false,
    };
    if !visible {
        return None;
    }
    let (flag3, flag4) = crack_tile_shape(tile.kind, tile.frame_x as i32, tile.frame_y as i32);
    // `:63284`: slopes and half-bricks never crack.
    if flag3 && tile.slope() == 0 && !tile.half_brick() {
        let row = crack_row(damage);
        Some(crack_source_rect(hit.crack_style, row, flag4))
    } else {
        None
    }
}

/// One emitted crack sprite — the C#'s `spriteBatch.Draw` arguments
/// (`Main.cs:63308`) minus the texture handle: the world position
/// (`x*16, y*16`; the C# `- (int)screenPosition` is the renderer's camera
/// transform and the `offScreenRange` padding is the layer-target composite,
/// `:63220-63224` — the batch consumes world pixels), the `TileCrack` source
/// rect (`:63303-63307`) and the `Lighting.GetColor` tint at alpha 1
/// (`Color` is opaque). The quad list is the sprite-draw witness seam
/// (W4-g77): the emit is testable without a renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CrackQuad {
    pub(crate) pos: [f32; 2],
    pub(crate) src: [f32; 4],
    pub(crate) tint: [f32; 4],
}

/// The per-record sprite quads of one `DrawTileCracks` call
/// (`Main.cs:63218-63311`): the plan walk in `hitter.data` index order,
/// then the `:63308` draw arguments per drawing record. `pos` is the cell's
/// WORLD origin (`x*16, y*16`): this pass pushes into the world sprite batch,
/// whose vertex shader subtracts the camera (`sprite.wgsl`), and the
/// non-`drawToScreen` `offScreenRange` padding (`:63220-63224`) is the
/// padded layer-target composite — so the C#'s screen-space arithmetic is
/// already applied downstream, not per sprite. The `camera` argument is kept
/// only for the call-site/test shape.
pub(crate) fn crack_quads(
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    _camera: Vec2,
    anim_time: f32,
    crack_type: i32,
    hitter: &[CrackRecord],
    show_invisible: bool,
) -> Vec<CrackQuad> {
    let mut out = Vec::new();
    for hit in hitter {
        let Some(src) = crack_draw_plan(world, hit, crack_type, show_invisible) else {
            continue;
        };
        // `Lighting.GetColor(x, y)` tint (`:63308`) — the port's light
        // style shade, the same seam every tile pass uses.
        let c = style.shade(light.get(hit.x, hit.y), hit.x, hit.y, anim_time);
        out.push(CrackQuad {
            pos: [hit.x as f32 * TILE_PX, hit.y as f32 * TILE_PX],
            src,
            tint: [c[0], c[1], c[2], 1.0],
        });
    }
    out
}

/// `Main.DrawTileCracks` (`Main.cs:63218-63311`) over one record list —
/// one 16×16 quad per drawing record, rotation 0, scale 1,
/// `SpriteEffects.None`, layer 0 (`:63308`), paint 0 (the crack is never
/// painted — the C# draws the raw sheet). C0951: pushes directly instead of
/// materialising a per-call `Vec<CrackQuad>`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tile_cracks(
    r: &mut SpriteRenderer,
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    _camera: Vec2,
    anim_time: f32,
    crack_type: i32,
    hitter: &[CrackRecord],
    show_invisible: bool,
) {
    for hit in hitter {
        let Some(src) = crack_draw_plan(world, hit, crack_type, show_invisible) else {
            continue;
        };
        let c = style.shade(light.get(hit.x, hit.y), hit.x, hit.y, anim_time);
        let Some(uv) = r.uv("TileCracks", src[0], src[1], src[2], src[3]) else {
            continue;
        };
        r.push_sprite_paint(
            [hit.x as f32 * TILE_PX, hit.y as f32 * TILE_PX],
            [TILE_PX, TILE_PX],
            uv,
            [c[0], c[1], c[2], 1.0],
            0.0,
            0,
        );
    }
}

/// The render-side per-slot `crackStyle` memory (`HitTile.cs:23`): the sim
/// book (`tr_core::hit_tile`) is RNG-free (i29), so the style rolls here
/// against the slot's `clear_generation` — the C# rolls on
/// `HitTileObject.Clear` (`HitTile.cs:40-43`), and every `clear()` site
/// (ctor `:120`, `SortSlots` `:213`, the TTL/gone-tile prune
/// `:283-331`) bumps that counter, so a same-frame clear + reuse rerolls
/// too. A clear that is never reused still draws no roll in the port (the
/// lazy seam deviation). The style HOLDS through `AddDamage`, the TTL
/// decay and `UpdatePosition` (the mannequin/weapon-rack redirects call
/// `SetPosition` only, `:179-185` — no Clear, no bump). `styles[i] == -1`
/// = the slot is/was unoccupied.
#[derive(Clone, Debug)]
pub(crate) struct CrackStyles {
    pub(crate) styles: [i32; MAX_HITTILES + 1],
    /// The `HitTileObject.clear_generation` each `styles[i]` was rolled
    /// against. A bump rerolls before the next draw, even when the slot is
    /// cleared and re-prepared inside one frame.
    pub(crate) generations: [u32; MAX_HITTILES + 1],
    /// `HitTile.lastCrack` (`HitTile.cs:80`, field initialiser `= -1`).
    pub(crate) last_crack: i32,
    /// The `hitReplace` book's per-slot `crackStyle` (`HitTile.cs:23`) and
    /// `clear_generation` — one column per book (slot indices are per-book).
    pub(crate) replace_styles: [i32; MAX_HITTILES + 1],
    pub(crate) replace_generations: [u32; MAX_HITTILES + 1],
    /// `HitTileObject.animationTimeElapsed` (`HitTile.cs:25`) per book: the
    /// clock `DrawFreshAnimations` (`:333-470`) advances. Both books wobble
    /// (`Main.cs:65066-65067`), each with its own per-slot counter.
    pub(crate) wobble: FreshWobble,
    pub(crate) replace_wobble: FreshWobble,
    /// C0951 — per-frame record scratch for `draw_mining_cracks`: the two
    /// books' walks refill these instead of allocating fresh `Vec`s.
    pub(crate) scratch_tile: Vec<CrackRecord>,
    pub(crate) scratch_replace: Vec<CrackRecord>,
    /// C0952 — reusable output buffers for the miner's-wobble pass (quads
    /// and the `Tiles_<kind>` sheet name).
    pub(crate) scratch_wobble: Vec<WobbleQuad>,
    pub(crate) sheet_buf: String,
}

impl Default for CrackStyles {
    fn default() -> Self {
        Self::new()
    }
}

impl CrackStyles {
    pub(crate) fn new() -> Self {
        Self {
            styles: [-1; MAX_HITTILES + 1],
            generations: [0; MAX_HITTILES + 1],
            last_crack: -1,
            replace_styles: [-1; MAX_HITTILES + 1],
            replace_generations: [0; MAX_HITTILES + 1],
            wobble: FreshWobble::new(),
            replace_wobble: FreshWobble::new(),
            scratch_tile: Vec::new(),
            scratch_replace: Vec::new(),
            scratch_wobble: Vec::new(),
            sheet_buf: String::new(),
        }
    }

    /// Refresh the per-slot styles against the book and return the draw
    /// records in the C#'s `hitter.data` INDEX order (`Main.cs:63226` —
    /// NOT the LRU order walk; the draw is index-order and the overlap of
    /// two records on one cell paints in slot order). A slot rerolls when
    /// its `clear_generation` advances (the C#'s `Clear` roll,
    /// `HitTile.cs:40-43`) — including a clear + reuse between two calls,
    /// which the old `kind == 0` edge missed.
    pub(crate) fn records(&mut self, book: &HitTile, rng: &mut UnifiedRandom) -> Vec<CrackRecord> {
        let mut out = Vec::new();
        self.fill_records(book, rng, &mut out);
        out
    }

    /// [`records`](Self::records) into a caller-supplied buffer (C0951): the
    /// per-frame draw hook reuses a persistent scratch `Vec` instead of
    /// allocating one each frame.
    pub(crate) fn fill_records(
        &mut self,
        book: &HitTile,
        rng: &mut UnifiedRandom,
        out: &mut Vec<CrackRecord>,
    ) {
        let mut last = self.last_crack;
        self.records_into(book, rng, &mut last, false, out);
        self.last_crack = last;
    }

    /// [`records`](Self::records) with the `HitTile.lastCrack` chain passed
    /// in. The C#'s `lastCrack` is a single static (`HitTile.cs:80`) shared
    /// by the `hitTile` and `hitReplace` books, so both columns
    /// ([`styles`](Self::styles) and
    /// [`replace_styles`](Self::replace_styles)) chain through that one
    /// cell.
    pub(crate) fn records_shared(
        &mut self,
        book: &HitTile,
        rng: &mut UnifiedRandom,
        last_crack: &mut i32,
    ) -> Vec<CrackRecord> {
        let mut out = Vec::new();
        self.records_into(book, rng, last_crack, false, &mut out);
        out
    }

    /// The `hitReplace` book's records (`a16-tc1-1`): rolls into the
    /// [`replace_styles`](Self::replace_styles) column while chaining the
    /// same `HitTile.lastCrack` static as the `hitTile` column, exactly like
    /// the two books in `Main.DrawTileCracks` (`TileDrawing.cs:737-738`).
    pub(crate) fn records_replace(
        &mut self,
        book: &HitTile,
        rng: &mut UnifiedRandom,
    ) -> Vec<CrackRecord> {
        let mut out = Vec::new();
        self.fill_replace_records(book, rng, &mut out);
        out
    }

    /// [`records_replace`](Self::records_replace) into a caller-supplied
    /// buffer (C0951).
    pub(crate) fn fill_replace_records(
        &mut self,
        book: &HitTile,
        rng: &mut UnifiedRandom,
        out: &mut Vec<CrackRecord>,
    ) {
        let mut last = self.last_crack;
        self.records_into(book, rng, &mut last, true, out);
        self.last_crack = last;
    }

    fn records_into(
        &mut self,
        book: &HitTile,
        rng: &mut UnifiedRandom,
        last_crack: &mut i32,
        replace: bool,
        out: &mut Vec<CrackRecord>,
    ) {
        out.clear();
        for i in 0..=MAX_HITTILES {
            let obj = &book.data[i];
            let styles = if replace {
                &mut self.replace_styles
            } else {
                &mut self.styles
            };
            let generations = if replace {
                &mut self.replace_generations
            } else {
                &mut self.generations
            };
            if obj.kind == 0 {
                // `HitTileObject.Clear` zeroed the slot. Sync the
                // generation so the re-Prepare (which does not bump) is
                // seen as the same clear, not a second one.
                styles[i] = -1;
                generations[i] = obj.clear_generation;
                continue;
            }
            if styles[i] < 0 || generations[i] != obj.clear_generation {
                styles[i] = roll_crack_style(rng, last_crack);
                generations[i] = obj.clear_generation;
            }
            out.push(CrackRecord {
                x: obj.x,
                y: obj.y,
                damage: obj.damage,
                kind: obj.kind,
                crack_style: styles[i],
            });
        }
    }
}

/// The frame hook: run all four draw sites in the C# layer order — the
/// wall layer first (`WallDrawing.cs:206-207`, crack type 2, `hitReplace`
/// then `hitTile`), then the solid tile layer (`TileDrawing.cs:737-738`,
/// crack type 1, same pair) — over the local player's two real `HitTile`
/// books (i29; each book holds both `TILE` and `WALL` kinds). The
/// `hitReplace` book's styles ride [`CrackStyles::replace_styles`], chained
/// through the shared `lastCrack`, so each book refreshes ONCE per frame
/// (the C# rolls per Clear, not per site).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_mining_cracks(
    r: &mut SpriteRenderer,
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    camera: Vec2,
    anim_time: f32,
    book: &HitTile,
    replace: &HitTile,
    crack_styles: &mut CrackStyles,
    rng: &mut UnifiedRandom,
    show_invisible: bool,
) {
    // C0951: refill persistent scratch buffers instead of allocating two
    // record Vecs (and the four quad Vecs `draw_tile_cracks` no longer makes)
    // every frame.
    let mut records = std::mem::take(&mut crack_styles.scratch_tile);
    crack_styles.fill_records(book, rng, &mut records);
    // The replace book's roll chain runs AFTER the tile book's, so the
    // `hitTile` column keeps the stream it had before the wiring.
    let mut replace_records = std::mem::take(&mut crack_styles.scratch_replace);
    crack_styles.fill_replace_records(replace, rng, &mut replace_records);
    // The wall layer's pair first (`WallDrawing.cs:206-207`):
    // `DrawTileCracks(2, hitReplace)` then `DrawTileCracks(2, hitTile)`
    // (the WALL-kind slots of each book).
    draw_tile_cracks(
        r,
        world,
        light,
        style,
        camera,
        anim_time,
        CRACK_WALL,
        &replace_records,
        show_invisible,
    );
    draw_tile_cracks(
        r,
        world,
        light,
        style,
        camera,
        anim_time,
        CRACK_WALL,
        &records,
        show_invisible,
    );
    // The solid tile layer's pair (`TileDrawing.cs:737-738`):
    // `DrawTileCracks(1, hitReplace)` then `DrawTileCracks(1, hitTile)`
    // (the TILE-kind slots of each book).
    draw_tile_cracks(
        r,
        world,
        light,
        style,
        camera,
        anim_time,
        CRACK_TILE,
        &replace_records,
        show_invisible,
    );
    draw_tile_cracks(
        r,
        world,
        light,
        style,
        camera,
        anim_time,
        CRACK_TILE,
        &records,
        show_invisible,
    );
    crack_styles.scratch_tile = records;
    crack_styles.scratch_replace = replace_records;
}

/// `HitTile.data[i].animationTimeElapsed` (`HitTile.cs:25`) as the render
/// layer keeps it. The port's sim book (`tr_core::hit_tile`) takes no frame
/// clock, so the counter lives beside the book. The C# resets it in
/// `HitTileObject.AddDamage` (`HitTile.cs:59-65`: `animationTimeElapsed =
/// 0;` at `:63` — on EVERY `AddDamage`, not only on a damage increase) and
/// increments EVERY slot on each `DrawFreshAnimations` call (`:337`, even
/// with the wobble setting off).
///
/// The reset edge is the sim book's `HitTileObject.hit_generation`, bumped
/// in `tr_core::hit_tile::HitTileObject::add_damage` on every real
/// `HitTile.AddDamage` call (the `updateAmount: true` path, after the C#
/// buffer+0 / preview early-outs, `HitTile.cs:193-200`) — including a
/// zero-damage hit (`Player.cs:46145-46155`, `:46199`), an `AddDamage(0)`
/// at TTL 60, and an `AddDamage`+`Prune` in one frame. A change in the
/// counter resets `elapsed[i] = 0` exactly where C# resets the clock;
/// `Clear`/`Prepare`/`SetPosition` do not bump it and do not reset the
/// clock (`:29-44`, `:46-59`).
///
/// One instance per book ([`CrackStyles::wobble`] /
/// [`CrackStyles::replace_wobble`]): `data[i].animationTimeElapsed` is per
/// slot, not static, so the `hitReplace` book keeps its own counters.
#[derive(Clone, Debug)]
pub(crate) struct FreshWobble {
    /// `HitTileObject.animationTimeElapsed` per slot.
    pub(crate) elapsed: [i32; MAX_HITTILES + 1],
    /// The `HitTileObject.hit_generation` the previous call saw — the exact
    /// `AddDamage` reset edge (`HitTile.cs:59-65`).
    pub(crate) hit_generations: [u32; MAX_HITTILES + 1],
}

impl Default for FreshWobble {
    fn default() -> Self {
        Self::new()
    }
}

impl FreshWobble {
    pub(crate) fn new() -> Self {
        Self {
            elapsed: [0; MAX_HITTILES + 1],
            hit_generations: [0; MAX_HITTILES + 1],
        }
    }
}

/// One `DrawFreshAnimations` sprite (`HitTile.cs:451-467`): the wobbling
/// tile itself or its `-2`-inflated crack rect, both at the pulsing scale
/// about the cell centre. `pos` is the XNA origin-scaled top-left
/// `centre - 8*scale` (`:463-466`) — fractional, not floored. `kind` names
/// the tile sheet (`Tiles_<kind>`); `crack` selects the `TileCracks` sheet
/// instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WobbleQuad {
    pub(crate) kind: u16,
    pub(crate) crack: bool,
    pub(crate) pos: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) src: [f32; 4],
    pub(crate) tint: [f32; 4],
    pub(crate) paint: u8,
}

/// `HitTile.DrawFreshAnimations` (`HitTile.cs:333-470`) — the miner's
/// wobble overlay: for the ten frames after a hit the tile and its crack
/// pulse at `num7 * 0.2 + 1` (`:458`), tinted `Lighting.GetColor * 0.8`
/// with the crack at alpha 180 (`:461`/`:465`). Gated on
/// `Main.SettingsEnabled_MinersWobble` (`:339`) — but the clock advances
/// even when the setting is off (`:335-342`), so the increment stays ahead
/// of the gate. Only TILE-kind slots wobble (`num = 1`, `:343`); the
/// wall-kind slots get no wobble sprite on either book.
///
/// The crack column rides [`CrackStyles`] (the port's render-side
/// `crackStyle` memory), read AFTER that frame's
/// [`CrackStyles::records`] refresh. `replace` selects the `hitReplace`
/// book's columns ([`CrackStyles::replace_styles`] /
/// [`CrackStyles::replace_wobble`]) — both books get the pass
/// (`Main.cs:65066-65067`), each with its own per-slot clock.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fresh_wobble_quads(
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    book: &HitTile,
    crack_styles: &mut CrackStyles,
    replace: bool,
    show_invisible: bool,
    miners_wobble: bool,
) -> Vec<WobbleQuad> {
    let mut out = Vec::new();
    fresh_wobble_quads_into(
        world,
        light,
        style,
        anim_time,
        book,
        crack_styles,
        replace,
        show_invisible,
        miners_wobble,
        &mut out,
    );
    out
}

/// [`fresh_wobble_quads`] into a reused buffer (C0952): the per-frame draw
/// hook passes its persistent scratch `Vec` so no quad list is allocated per
/// book per frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fresh_wobble_quads_into(
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    book: &HitTile,
    crack_styles: &mut CrackStyles,
    replace: bool,
    show_invisible: bool,
    miners_wobble: bool,
    out: &mut Vec<WobbleQuad>,
) {
    out.clear();
    // `:335-338`: every slot's clock advances first, wobble setting or not.
    {
        let wobble = if replace {
            &mut crack_styles.replace_wobble
        } else {
            &mut crack_styles.wobble
        };
        for i in 0..=MAX_HITTILES {
            let obj = &book.data[i];
            // `HitTileObject.AddDamage` (`HitTile.cs:59-65`) resets the clock
            // on every call (`:63`). The sim book bumps `hit_generation` on
            // every real `HitTile.AddDamage` (`:193-203`), zero-damage hits
            // included, so a change in the counter is the exact reset edge.
            // `Clear` (`:29-44`) leaves the clock alone; the slot just keeps
            // advancing.
            if obj.hit_generation != wobble.hit_generations[i] {
                wobble.elapsed[i] = 0;
                wobble.hit_generations[i] = obj.hit_generation;
            }
            wobble.elapsed[i] = wobble.elapsed[i].saturating_add(1);
        }
    }
    if !miners_wobble {
        // `:339-342`.
        return;
    }
    let wobble = if replace {
        &crack_styles.replace_wobble
    } else {
        &crack_styles.wobble
    };
    let styles = if replace {
        &crack_styles.replace_styles
    } else {
        &crack_styles.styles
    };
    for i in 0..=MAX_HITTILES {
        let obj = &book.data[i];
        // `:343-356`: the book-type filter (`num = 1`).
        if obj.kind != CRACK_TILE {
            continue;
        }
        // `:357-361`: the <20 damage floor.
        if obj.damage < 20 {
            continue;
        }
        let (x, y) = (obj.x, obj.y);
        // `:364-367`: `WorldGen.InWorld`.
        if x < 0 || x >= world.width || y < 0 || y >= world.height {
            continue;
        }
        let Some(tile) = world.tile(x, y) else {
            continue;
        };
        // `:369-381`: the `flag2` gate — active solid, not echo-hidden
        // (`!tile.invisibleBlock() | flag`).
        if !(tile.active()
            && TILE_SOLID.has(tile.kind)
            && (show_invisible || !world.invisible_block(x, y)))
        {
            continue;
        }
        let (flag3, flag4) = crack_tile_shape(tile.kind, tile.frame_x as i32, tile.frame_y as i32);
        // `:410-413`: slopes and half-bricks never wobble.
        if !flag3 || tile.slope() != 0 || tile.half_brick() {
            continue;
        }
        let elapsed = wobble.elapsed[i];
        // `:437-439`: the pulse only runs while the clock is under 10.
        if elapsed >= 10 {
            continue;
        }
        // `:440-450`: the triangular pulse — `num5 = t/10`, `num7 =
        // (num5 % 0.5)/0.5`, mirrored on the odd half-second.
        let num5 = elapsed as f32 / 10.0;
        let mut num7 = (num5 % 0.5) / 0.5;
        if ((num5 / 0.5) as i32) % 2 == 1 {
            num7 = 1.0 - num7;
        }
        // `:456-462`: `num8 = num7*0.2 + 1`, and `num9` is forced to 1
        // (`:460`), so the tint is `Lighting.GetColor * 0.8`.
        let scale = num7 * 0.2 + 1.0;
        let c = style.shade(light.get(x, y), x, y, anim_time);
        let tint = [c[0] * 0.8, c[1] * 0.8, c[2] * 0.8, 0.8];
        let size = [TILE_PX * scale, TILE_PX * scale];
        // `HitTile.cs:456-466`: `vector2` is the origin `(8,8)` and
        // `position` is the FLOORED cell centre `(x*16, y*16) + vector(0) +
        // (8,8) + zero(0)` (`:463`, the camera is downstream); the draw then
        // scales about `(8,8)` (`:464`/`:466`), so the top-left is
        // `x*16 + 8 - 8*num8` — fractional, NOT floored.
        let pos = [
            x as f32 * TILE_PX + 8.0 - 8.0 * scale,
            y as f32 * TILE_PX + 8.0 - 8.0 * scale,
        ];
        let row = crack_row(obj.damage);
        let style_id = styles[i].max(0);
        // `:431-436`: the crack rect is inflated -2 on every side, and the
        // tree arm then overwrites X with the UN-inflated column.
        let (sx, sy) = if flag4 {
            ((4 + style_id / 2) * 18, row * 18 + 2)
        } else {
            (style_id * 18 + 2, row * 18 + 2)
        };
        // `:464-466`: the tile first, then the crack at alpha 180. Both use
        // the same origin `(8,8)` and `scale` (`:462`), so XNA sizes the
        // draws as source*scale: the 16x16 tile at 16*scale and the
        // `Inflate(-2)` 12x12 crack rect at 12*scale (`:431-432`).
        out.push(WobbleQuad {
            kind: tile.kind,
            crack: false,
            pos,
            size,
            src: [
                tile.frame_x.max(0) as f32,
                tile.frame_y.max(0) as f32,
                TILE_PX,
                TILE_PX,
            ],
            tint,
            paint: tile.paint(),
        });
        out.push(WobbleQuad {
            kind: tile.kind,
            crack: true,
            pos,
            size: [12.0 * scale, 12.0 * scale],
            src: [sx as f32, sy as f32, 12.0, 12.0],
            tint: [tint[0], tint[1], tint[2], 180.0 / 255.0],
            paint: 0,
        });
    }
}

/// Writes `Tiles_<kind>` into a reused buffer (C0952) instead of
/// `image_name_for_tile`'s per-call `format!` heap allocation.
fn write_tile_sheet_name(buf: &mut String, kind: u16) {
    buf.clear();
    buf.push_str("Tiles_");
    let _ = write!(buf, "{kind}");
}

/// [`fresh_wobble_quads`]'s sprite push: the tile through its own
/// `Tiles_<kind>` sheet (the C#'s `TilePaintSystem` lookup, `:453`) and the
/// crack through `TileCracks` (`:466`). `replace` selects the `hitReplace`
/// book's style/wobble columns; called once per book.
///
/// `HitTile.cs:453-467`: both draws sit inside the single `if (texture2D !=
/// null)` guard after the tile-sheet lookup, so a missing/unavailable tile
/// sheet (`r.uv` returns `None`) skips the slot's crack quad too.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_fresh_animations(
    r: &mut SpriteRenderer,
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    book: &HitTile,
    crack_styles: &mut CrackStyles,
    replace: bool,
    show_invisible: bool,
    miners_wobble: bool,
) {
    let mut tile_ready = false;
    // C0952: reuse the persistent quad buffer and sheet-name String instead
    // of allocating a Vec + two Strings per wobbling tile every frame.
    let mut quads = std::mem::take(&mut crack_styles.scratch_wobble);
    fresh_wobble_quads_into(
        world,
        light,
        style,
        anim_time,
        book,
        crack_styles,
        replace,
        show_invisible,
        miners_wobble,
        &mut quads,
    );
    for q in quads.iter().copied() {
        if q.crack {
            // Paired crack of the slot's tile quad: only drawn when the
            // tile sheet resolved and its sprite was pushed (`texture2D != null`).
            if !tile_ready {
                continue;
            }
        } else {
            tile_ready = false;
        }
        let sheet: &str = if q.crack {
            "TileCracks"
        } else {
            write_tile_sheet_name(&mut crack_styles.sheet_buf, q.kind);
            crack_styles.sheet_buf.as_str()
        };
        let Some(uv) = r.uv(sheet, q.src[0], q.src[1], q.src[2], q.src[3]) else {
            continue;
        };
        if !q.crack {
            tile_ready = true;
        }
        r.push_sprite_paint(q.pos, q.size, uv, q.tint, 0.0, q.paint);
    }
    quads.clear();
    crack_styles.scratch_wobble = quads;
}

/// [`draw_mining_cracks`]'s quad-list twin — the `hitTile` book's two sites'
/// quads in push order (the wall site, then the tile site), so the frame
/// hook is witnessable without a renderer (W4-g77). Test-only: the
/// production hook pushes straight through [`draw_tile_cracks`].
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn mining_crack_quads(
    world: &World,
    light: &LightMap,
    style: &LightStyle,
    camera: Vec2,
    anim_time: f32,
    book: &HitTile,
    crack_styles: &mut CrackStyles,
    rng: &mut UnifiedRandom,
    show_invisible: bool,
) -> Vec<CrackQuad> {
    let records = crack_styles.records(book, rng);
    let mut out = crack_quads(
        world,
        light,
        style,
        camera,
        anim_time,
        CRACK_WALL,
        &records,
        show_invisible,
    );
    out.extend(crack_quads(
        world,
        light,
        style,
        camera,
        anim_time,
        CRACK_TILE,
        &records,
        show_invisible,
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::lighting::{LightMode, LightParams};
    use tr_core::tile::{FLAG_ACTIVE, FLAG_HALF_BRICK};

    fn world_with(kind: u16, x: i32, y: i32) -> World {
        let mut w = World::new("cracks".into(), 40, 40);
        let t = w.tile_mut(x, y).unwrap();
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        w
    }

    fn rec(x: i32, y: i32, damage: i32, kind: i32, style: i32) -> CrackRecord {
        CrackRecord {
            x,
            y,
            damage,
            kind,
            crack_style: style,
        }
    }

    /// `Main.cs:63286-63302`: the four damage bands and the <20 skip.
    #[test]
    fn s1_g_1c_the_damage_ladder_picks_the_four_rows() {
        assert_eq!(crack_row(20), 0);
        assert_eq!(crack_row(39), 0);
        assert_eq!(crack_row(40), 1);
        assert_eq!(crack_row(59), 1);
        assert_eq!(crack_row(60), 2);
        assert_eq!(crack_row(79), 2);
        assert_eq!(crack_row(80), 3);
        assert_eq!(crack_row(100), 3);
    }

    /// `Main.cs:63303-63307`: the 18 px grid rects and the tree column shift.
    #[test]
    fn s1_g_1c_the_source_rects_ride_the_18px_grid() {
        assert_eq!(crack_source_rect(0, 0, false), [0.0, 0.0, 16.0, 16.0]);
        assert_eq!(crack_source_rect(3, 3, false), [54.0, 54.0, 16.0, 16.0]);
        // The tree arm: column 4 + style/2 (styles 0/1 share column 4,
        // styles 2/3 column 5).
        assert_eq!(crack_source_rect(0, 1, true), [72.0, 18.0, 16.0, 16.0]);
        assert_eq!(crack_source_rect(1, 1, true), [72.0, 18.0, 16.0, 16.0]);
        assert_eq!(crack_source_rect(2, 1, true), [90.0, 18.0, 16.0, 16.0]);
        assert_eq!(crack_source_rect(3, 1, true), [90.0, 18.0, 16.0, 16.0]);
    }

    /// `Main.cs:63258-63283`: the door skip, the solid/solid-top split, the
    /// tree frame windows and the glowing-mushroom stem.
    #[test]
    fn s1_g_1c_the_tile_shape_classification_is_verbatim() {
        // Door (10): never.
        assert_eq!(crack_tile_shape(10, 0, 0), (false, false));
        // Dirt (0) / stone (1): solid, not solid-top.
        assert_eq!(crack_tile_shape(0, 0, 0), (true, false));
        assert_eq!(crack_tile_shape(1, 0, 0), (true, false));
        // Platform (19): solid-top — no crack.
        assert_eq!(crack_tile_shape(19, 0, 0), (false, false));
        // Tree trunk (5): the trunk cells crack with the tree columns.
        assert_eq!(crack_tile_shape(5, 0, 0), (true, true));
        assert_eq!(crack_tile_shape(5, 66, 66), (true, true)); // col 3 row 3
        // The branch/root exclusion windows (`:63273`).
        assert_eq!(crack_tile_shape(5, 66, 0), (false, true)); // col 3 row 0
        assert_eq!(crack_tile_shape(5, 22, 132), (false, true)); // col 1 row 6
        assert_eq!(crack_tile_shape(5, 44, 176), (false, true)); // col 2 row 8
        assert_eq!(crack_tile_shape(5, 66, 44), (false, true)); // col 3 row 2
        assert_eq!(crack_tile_shape(5, 88, 66), (false, true)); // col 4 row 3
        assert_eq!(crack_tile_shape(5, 88, 110), (false, true)); // col 4 row 5
        assert_eq!(crack_tile_shape(5, 110, 132), (false, true)); // col 5 row 6
        assert_eq!(crack_tile_shape(5, 110, 176), (false, true)); // col 5 row 8
        // Outside the windows the same columns crack.
        assert_eq!(crack_tile_shape(5, 22, 110), (true, true)); // col 1 row 5
        assert_eq!(crack_tile_shape(5, 88, 132), (true, true)); // col 4 row 6
        // row >= 9: the C# leaves flag3 false.
        assert_eq!(crack_tile_shape(5, 0, 198), (false, true));
        // Giant glowing mushroom (72): it is in `TileID.Sets.IsATreeTrunk`
        // (bits 71-77), so the tree arm claims it BEFORE the C#'s
        // `type == 72` arm (`Main.cs:63276`, unreachable in 1.4.6.2 — the
        // port keeps the arm verbatim). The tree windows apply.
        assert_eq!(crack_tile_shape(72, 0, 0), (true, true));
        assert_eq!(crack_tile_shape(72, 36, 0), (true, true)); // col 1 row 0
        assert_eq!(crack_tile_shape(72, 22, 132), (false, true)); // col 1 row 6
        // A non-solid furniture tile (torch 4): no crack.
        assert_eq!(crack_tile_shape(4, 0, 0), (false, false));
    }

    /// `HitTile.cs:40-43`: the style is 0..3 and never repeats the last one.
    #[test]
    fn s1_g_1c_the_style_roll_never_repeats_the_last_crack() {
        let mut rng = UnifiedRandom::new(42);
        let mut last = -1;
        for _ in 0..200 {
            let prev = last;
            let style = roll_crack_style(&mut rng, &mut last);
            assert!((0..4).contains(&style));
            assert_ne!(style, prev, "the no-repeat loop must reroll");
            assert_eq!(style, last);
        }
        // Deterministic for the seed (the world-seeded deviation).
        let mut a = UnifiedRandom::new(7);
        let mut b = UnifiedRandom::new(7);
        let (mut la, mut lb) = (-1, -1);
        for _ in 0..20 {
            assert_eq!(
                roll_crack_style(&mut a, &mut la),
                roll_crack_style(&mut b, &mut lb)
            );
        }
    }

    /// W4-g77 — the book-driven records: every occupied slot draws a
    /// record in `data` INDEX order (`Main.cs:63226`), the style holds
    /// across the damage climb, and the WALL book keeps its own slot.
    #[test]
    fn w4_g77_the_records_walk_the_book_in_index_order() {
        let mut book = HitTile::new();
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(3);
        // Two tile hits + one wall hit (i29's accumulation).
        let a = book.hit_object(5, 6, CRACK_TILE);
        book.add_damage(a, 40, true);
        let b = book.hit_object(7, 6, CRACK_TILE);
        book.add_damage(b, 85, true);
        let wid = book.hit_object(2, 2, CRACK_WALL);
        book.add_damage(wid, 60, true);
        let recs = styles.records(&book, &mut rng);
        assert_eq!(recs.len(), 3);
        // INDEX order (`Main.cs:63226`), NOT the LRU order: the i29
        // SortSlots rotations put the three occupancies at data slots
        // 0 (first hit), 500 (second), 499 (third) — the LRU order is
        // [499(buffer), wid, b, a] but the draw walks 0, 499, 500.
        assert_eq!(a, 0);
        assert_eq!(b, 500);
        assert_eq!(wid, 499);
        assert_eq!((recs[0].x, recs[0].y), (5, 6));
        assert_eq!(recs[0].damage, 40);
        assert_eq!(recs[0].kind, CRACK_TILE);
        assert_eq!(recs[1].kind, CRACK_WALL);
        assert_eq!(recs[1].damage, 60);
        assert_eq!((recs[2].x, recs[2].y), (7, 6));
        assert_eq!(recs[2].damage, 85);
        // Every style is distinct from its predecessor (the no-repeat
        // chain) and stable across frames of the same occupancy. The
        // rolls fire in index order (0, 499, 500), not hit order.
        let s0 = recs[0].crack_style;
        let s1 = recs[1].crack_style;
        let s2 = recs[2].crack_style;
        assert_ne!(s0, s1);
        assert_ne!(s1, s2);
        book.add_damage(a, 45, true); // 85 now — the ladder climbs
        let recs2 = styles.records(&book, &mut rng);
        assert_eq!(recs2[0].crack_style, s0, "the style holds through AddDamage");
        assert_eq!(recs2[0].damage, 85);
        assert_eq!(recs2[1].crack_style, s1);
        assert_eq!(recs2[2].crack_style, s2);
        // UpdatePosition (the mannequin redirect, `HitTile.cs:179-185`)
        // moves the cell WITHOUT a Clear — the style holds.
        book.update_position(a, 9, 6);
        let recs3 = styles.records(&book, &mut rng);
        assert_eq!(recs3[0].crack_style, s0);
        assert_eq!((recs3[0].x, recs3[0].y), (9, 6));
    }

    /// W4-g77 — the TTL decay keeps drawing: an abandoned hit's damage
    /// drains through the ladder (`HitTile.cs:296-311`) and the record
    /// still draws every stage until the <20 floor, then vanishes when
    /// the slot clears — the multi-tile decay the single-accumulator
    /// projection could never show.
    #[test]
    fn w4_g77_the_abandoned_hit_decays_through_the_crack_stages() {
        let mut book = HitTile::new();
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(9);
        let id = book.hit_object(4, 4, CRACK_TILE);
        book.add_damage(id, 95, true);
        let mut seen_rows = Vec::new();
        for _ in 0..60 {
            let recs = styles.records(&book, &mut rng);
            if let Some(r) = recs.first() {
                if r.damage >= 20 {
                    seen_rows.push(crack_row(r.damage));
                }
                assert_eq!(r.crack_style, styles.styles[id], "one style for the decay");
            }
            book.prune(|_, _| true, |_, _| 0);
        }
        // 95 damage: rows 3 (95..80), 2 (78..60), 1 (58..40), 0 (38..20)
        // as the 2/5/7/10 ladder drains it — all four stages drew.
        assert!(seen_rows.contains(&3));
        assert!(seen_rows.contains(&2));
        assert!(seen_rows.contains(&1));
        assert!(seen_rows.contains(&0));
        // The slot cleared: no records left.
        assert!(styles.records(&book, &mut rng).is_empty());
        // A re-Prepare rolls a FRESH style (the C#'s Clear roll,
        // `HitTile.cs:40-43`) — never the immediately-previous roll (the
        // no-repeat loop), and the old slot's memory reset to -1.
        assert_eq!(styles.styles[id], -1, "the cleared slot forgot its style");
        let last = styles.last_crack;
        let id2 = book.hit_object(4, 4, CRACK_TILE);
        book.add_damage(id2, 50, true);
        let recs = styles.records(&book, &mut rng);
        assert_eq!(recs[0].damage, 50);
        assert!((0..4).contains(&recs[0].crack_style));
        assert_ne!(recs[0].crack_style, last, "the reuse rerolls");
    }

    /// The per-pass draw decision — every `continue` arm of
    /// `Main.DrawTileCracks` (`Main.cs:63226-63307`) in order, plus the
    /// emitted source rect for the drawing arm.
    #[test]
    fn s1_g_1c_the_draw_pass_gates_match_the_csharp_continues() {
        let mut w = world_with(1, 3, 3); // stone, active
        // The drawing arm: damage 80+, style 2 → row 3, column 36.
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 2), CRACK_TILE, false),
            Some([36.0, 54.0, 16.0, 16.0])
        );
        // The wall book draws on the same cell only via crack type 2 when
        // a wall exists (`:63248-63251`).
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 2), CRACK_WALL, false),
            None,
            "no wall in the cell"
        );
        w.tile_mut(3, 3).unwrap().wall = 4;
        // The drawing active block covers the wall crack (the C# wall pass
        // draws the wall crack before the solid tiles).
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 2), CRACK_WALL, false),
            None,
            "the covering active block hides the wall crack"
        );
        w.tile_mut(3, 3).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 2), CRACK_WALL, false),
            Some([36.0, 54.0, 16.0, 16.0])
        );
        w.tile_mut(3, 3).unwrap().flags |= FLAG_ACTIVE;
        // `:63228`: the book-type filter.
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 2), CRACK_TILE, false),
            None
        );
        // `:63233`: the <20 damage floor (19 skips, 20 draws row 0).
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 19, CRACK_TILE, 0), CRACK_TILE, false),
            None
        );
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 20, CRACK_TILE, 0), CRACK_TILE, false),
            Some([0.0, 0.0, 16.0, 16.0])
        );
        // `:63239` InWorld (fluff 0): every out-of-bounds cell skips.
        for (x, y) in [(-1, 3), (40, 3), (3, -1), (3, 40)] {
            assert_eq!(
                crack_draw_plan(&w, &rec(x, y, 85, CRACK_TILE, 0), CRACK_TILE, false),
                None
            );
        }
        // `:63246`: an inactive block skips the tile arm.
        w.tile_mut(3, 3).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, false),
            None
        );
        // …but the wall arm still draws (the wall survives).
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 0), CRACK_WALL, false),
            Some([0.0, 54.0, 16.0, 16.0])
        );
        w.tile_mut(3, 3).unwrap().flags |= FLAG_ACTIVE;
        // `:63284`: slope 1 skips…
        w.tile_mut(3, 3).unwrap().meta = 1;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, false),
            None
        );
        // …and so does a half-brick.
        w.tile_mut(3, 3).unwrap().meta = 0;
        w.tile_mut(3, 3).unwrap().flags |= FLAG_HALF_BRICK;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, false),
            None
        );
        w.tile_mut(3, 3).unwrap().flags &= !FLAG_HALF_BRICK;
        // `:63258`: the door never cracks; `:63262`: solid-top never cracks.
        w.tile_mut(3, 3).unwrap().kind = 10;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, false),
            None
        );
        w.tile_mut(3, 3).unwrap().kind = 19; // platform
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, false),
            None
        );
        // The tree arm shifts the column (`:63304-63307`): trunk 5, style 3
        // → column (4 + 3/2) * 18 = 90.
        w.tile_mut(3, 3).unwrap().kind = 5;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 3), CRACK_TILE, false),
            Some([90.0, 54.0, 16.0, 16.0])
        );
    }

    /// W4-g77 — the echo-coating gates (`Main.cs:63246`/`:63250`): an
    /// invisible block/wall skips its crack unless
    /// `ShouldShowInvisibleBlocksAndWalls` (the `TR_SHOW_INVISIBLE` pin
    /// stand-in) is on. The bits are real now (`Tile.cs:528`/`:545`).
    #[test]
    fn w4_g77_the_echo_coating_gates_the_crack() {
        let mut w = world_with(1, 3, 3);
        w.tile_mut(3, 3).unwrap().wall = 4;
        w.set_invisible_block(3, 3, true);
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, false),
            None,
            "the echo block hides its crack"
        );
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_TILE, 0), CRACK_TILE, true),
            Some([0.0, 54.0, 16.0, 16.0]),
            "show-invisible reveals it"
        );
        // The wall gate is independent (`:63250`): with the block inactive
        // the wall arm draws and gates only on its own echo coating.
        w.tile_mut(3, 3).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 0), CRACK_WALL, false),
            Some([0.0, 54.0, 16.0, 16.0]),
            "the wall is not echo-coated"
        );
        w.set_invisible_wall(3, 3, true);
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 0), CRACK_WALL, false),
            None
        );
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 0), CRACK_WALL, true),
            Some([0.0, 54.0, 16.0, 16.0])
        );
        // An active block covers the wall crack even when the wall itself is
        // visible (`invisible_block` is still set from above: an echo-coated
        // block does not draw, so it must be cleared to test the covering
        // case).
        w.set_invisible_wall(3, 3, false);
        w.set_invisible_block(3, 3, false);
        w.tile_mut(3, 3).unwrap().flags |= FLAG_ACTIVE;
        assert_eq!(
            crack_draw_plan(&w, &rec(3, 3, 85, CRACK_WALL, 0), CRACK_WALL, false),
            None,
            "the active block draws over the wall crack"
        );
    }

    /// The hook's book walk (`TileDrawing.cs:737-738`): `hitReplace` first
    /// (empty in the port), then `hitTile` — one dig's hits climb the
    /// damage ladder through the book without rerolling the style, and
    /// the determinism holds for the world-seeded stream.
    #[test]
    fn s1_g_1c_the_hook_walks_one_digs_damage_ladder() {
        let w = world_with(1, 5, 6);
        let mut book = HitTile::new();
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(11);
        let id = book.hit_object(5, 6, CRACK_TILE);
        // Hit 1: damage 10, below the floor → the plan skips.
        book.add_damage(id, 10, true);
        let r = styles.records(&book, &mut rng)[0];
        assert_eq!(crack_draw_plan(&w, &r, CRACK_TILE, false), None);
        let prev_style = r.crack_style;
        // Later hits climb the ladder without rerolling the style
        // (25 → row 0, 50 → row 1, 70 → row 2, 90 → row 3).
        for (add, row) in [(15, 0.0), (25, 18.0), (20, 36.0), (20, 54.0)] {
            book.add_damage(id, add, true);
            let r = styles.records(&book, &mut rng)[0];
            assert_eq!(r.crack_style, prev_style);
            let plan = crack_draw_plan(&w, &r, CRACK_TILE, false).expect("draws");
            assert_eq!(plan[1], row, "the damage ladder's row at {}", r.damage);
            assert_eq!(plan[0], (r.crack_style * 18) as f32);
        }
        // Determinism: the same seed + the same hit sequence roll the
        // same styles (the world-seeded deviation).
        let mut book2 = HitTile::new();
        let mut styles2 = CrackStyles::new();
        let mut rng2 = UnifiedRandom::new(11);
        let id2 = book2.hit_object(5, 6, CRACK_TILE);
        book2.add_damage(id2, 10, true);
        assert_eq!(
            styles2.records(&book2, &mut rng2)[0].crack_style,
            prev_style
        );
    }

    /// A lit fixture map over the whole 40×40 world (the sunlit surface
    /// defaults; the exact values ride `style.shade` like the real pass).
    fn lit_map(w: &World) -> LightMap {
        let mut lm = LightMap::new();
        lm.compute_into(w, 0, 0, w.width - 1, w.height - 1, &LightParams::default());
        lm
    }

    /// W4-g77 — the SPRITE draw (`Main.cs:63308`): one quad per drawing
    /// record at the cell's WORLD origin `x*16, y*16` (the C# `- screenPosition`
    /// is the renderer's camera transform, applied by the world batch's
    /// `sprite.wgsl` vertex shader), the plan's source rect, the light tint at
    /// alpha 1 — and the skipped records emit nothing. (c1192: the old pin
    /// subtracted the float camera here, double-offsetting the overlay.)
    #[test]
    fn w4_g77_the_sprite_quad_rides_the_csharp_draw_arguments() {
        let mut w = world_with(1, 5, 6); // stone, active
        w.tile_mut(7, 6).unwrap().kind = 1;
        w.tile_mut(7, 6).unwrap().flags |= FLAG_ACTIVE;
        let lm = lit_map(&w);
        let style = LightStyle::for_mode(LightMode::Color);
        let cam = Vec2::new(13.0, 29.0);
        let recs = [rec(5, 6, 85, CRACK_TILE, 2), rec(7, 6, 19, CRACK_TILE, 0)];
        let quads = crack_quads(&w, &lm, &style, cam, 0.0, CRACK_TILE, &recs, false);
        // The <20 record draws nothing (`:63233`); the 85 one draws row 3.
        assert_eq!(quads.len(), 1);
        let q = quads[0];
        assert_eq!(q.pos, [5.0 * TILE_PX, 6.0 * TILE_PX]);
        assert_eq!(q.src, [36.0, 54.0, 16.0, 16.0]);
        let c = style.shade(lm.get(5, 6), 5, 6, 0.0);
        assert_eq!(q.tint, [c[0], c[1], c[2], 1.0], "the opaque light tint");
        // The wall type emits nothing from TILE records (`:63228`).
        assert!(crack_quads(&w, &lm, &style, cam, 0.0, CRACK_WALL, &recs, false).is_empty());
        // The tree column shift reaches the quad (`:63304-63307`).
        w.tile_mut(5, 6).unwrap().kind = 5; // tree trunk
        let quads = crack_quads(
            &w,
            &lm,
            &style,
            cam,
            0.0,
            CRACK_TILE,
            &[rec(5, 6, 85, CRACK_TILE, 3)],
            false,
        );
        assert_eq!(quads[0].src, [90.0, 54.0, 16.0, 16.0]);
    }

    /// W4-g77 — the wall-layer sites (`WallDrawing.cs:206-207`) draw the
    /// WALL-kind slots through the SAME hook, and the wall pair's quads
    /// push BEFORE the tile pair's (the C#'s wall layer draws first).
    #[test]
    fn w4_g77_the_wall_pair_draws_before_the_tile_pair() {
        let mut w = world_with(1, 5, 6);
        w.tile_mut(2, 2).unwrap().wall = 4; // an exposed wall cell
        let lm = lit_map(&w);
        let style = LightStyle::for_mode(LightMode::Color);
        let mut book = HitTile::new();
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(5);
        // The tile hit lands first (slot 0), the wall hit second (slot
        // 500) — the index-order walk interleaves the kinds.
        let t = book.hit_object(5, 6, CRACK_TILE);
        book.add_damage(t, 85, true);
        let wl = book.hit_object(2, 2, CRACK_WALL);
        book.add_damage(wl, 60, true);
        let quads = mining_crack_quads(
            &w,
            &lm,
            &style,
            Vec2::ZERO,
            0.0,
            &book,
            &mut styles,
            &mut rng,
            false,
        );
        assert_eq!(quads.len(), 2);
        // The WALL quad first even though its slot index (500) is AFTER
        // the tile's (0): the site order, not the book order, groups them.
        assert_eq!(quads[0].pos, [2.0 * TILE_PX, 2.0 * TILE_PX]);
        assert_eq!(quads[0].src[1], 36.0, "the wall hit's 60 damage → row 2");
        assert_eq!(quads[1].pos, [5.0 * TILE_PX, 6.0 * TILE_PX]);
        assert_eq!(quads[1].src[1], 54.0, "the tile hit's 85 damage → row 3");
        // One style roll per occupancy, shared by both sites' records.
        assert_eq!(styles.styles[t], quads[1].src[0] as i32 / 18);
        assert_eq!(styles.styles[wl], quads[0].src[0] as i32 / 18);
        assert_ne!(styles.styles[t], styles.styles[wl]);
    }

    /// W4-g77 — the wall crack gates ride the wall visibility arm
    /// (`Main.cs:63248-63251`): a gone wall or an echo-coated wall draws
    /// nothing, and the tile book never feeds the wall site.
    #[test]
    fn w4_g77_the_wall_quads_gate_on_the_wall_not_the_block() {
        let mut w = world_with(1, 3, 3);
        w.tile_mut(3, 3).unwrap().wall = 4;
        // Inactive block: the wall crack is uncovered (an active block draws
        // over it, below).
        w.tile_mut(3, 3).unwrap().flags &= !FLAG_ACTIVE;
        let lm = lit_map(&w);
        let style = LightStyle::for_mode(LightMode::Color);
        let recs = [rec(3, 3, 85, CRACK_WALL, 1), rec(3, 3, 85, CRACK_TILE, 1)];
        let quads = crack_quads(&w, &lm, &style, Vec2::ZERO, 0.0, CRACK_WALL, &recs, false);
        assert_eq!(quads.len(), 1, "only the WALL record draws");
        assert_eq!(quads[0].src, [18.0, 54.0, 16.0, 16.0]);
        // The echo coating hides it; show-invisible reveals it.
        w.set_invisible_wall(3, 3, true);
        assert!(crack_quads(&w, &lm, &style, Vec2::ZERO, 0.0, CRACK_WALL, &recs, false).is_empty());
        assert_eq!(
            crack_quads(&w, &lm, &style, Vec2::ZERO, 0.0, CRACK_WALL, &recs, true).len(),
            1
        );
        // An active block hides the wall crack (C# wall cracks sit below the
        // solid tile pass).
        w.set_invisible_wall(3, 3, false);
        w.tile_mut(3, 3).unwrap().flags |= FLAG_ACTIVE;
        assert!(crack_quads(&w, &lm, &style, Vec2::ZERO, 0.0, CRACK_WALL, &recs, false).is_empty());
        // The wall breaks: the wall site draws nothing, the TILE record
        // still draws through the tile site (the block stands).
        w.tile_mut(3, 3).unwrap().wall = 0;
        assert!(crack_quads(&w, &lm, &style, Vec2::ZERO, 0.0, CRACK_WALL, &recs, false).is_empty());
        assert_eq!(
            crack_quads(&w, &lm, &style, Vec2::ZERO, 0.0, CRACK_TILE, &recs, false).len(),
            1
        );
    }

    /// A07-0114 — `Main.cs:63248-63251`/`:63284` + `WallDrawing.cs:206-207`:
    /// C# draws wall cracks at the end of the wall pass, BEFORE the tile pass,
    /// so only a tile the tile pass actually draws as a full block over the
    /// cell hides the wall crack. A tree trunk, an echo-hidden block or the
    /// always-invisible 541 EchoBlock leaves it visible.
    #[test]
    fn a07_0114_wall_crack_hidden_only_by_a_full_visible_block() {
        let wall_rec = rec(3, 3, 85, CRACK_WALL, 1);
        // Full stone block (solid draw layer, flat, visible) covers the crack.
        let mut w = world_with(1, 3, 3);
        w.tile_mut(3, 3).unwrap().wall = 4;
        assert_eq!(crack_draw_plan(&w, &wall_rec, CRACK_WALL, false), None);
        assert_eq!(crack_draw_plan(&w, &wall_rec, CRACK_WALL, true), None);
        // Echo-coated stone: hidden without sight (`IsVisible` false) → it
        // does not draw, so the wall crack stays; with sight it covers.
        w.set_invisible_block(3, 3, true);
        assert!(
            crack_draw_plan(&w, &wall_rec, CRACK_WALL, false).is_some(),
            "an echo-hidden block does not cover the wall crack"
        );
        assert_eq!(crack_draw_plan(&w, &wall_rec, CRACK_WALL, true), None);
        w.set_invisible_block(3, 3, false);
        // 541 EchoBlock is solid (`TILE_SOLID`, not `TILE_SOLID_TOP`) but
        // `IsVisible` gates it on the sight flag regardless of coating.
        w.tile_mut(3, 3).unwrap().kind = 541;
        assert!(
            crack_draw_plan(&w, &wall_rec, CRACK_WALL, false).is_some(),
            "541 EchoBlock is not drawn without sight, so the wall crack shows"
        );
        assert_eq!(
            crack_draw_plan(&w, &wall_rec, CRACK_WALL, true),
            None,
            "with sight the 541 block is drawn and covers the wall crack"
        );
        // A tree trunk (kind 5, frame 0/0) cracks its wall cell in C#, but it
        // is not a solid draw-layer block: the wall crack stays visible.
        w.tile_mut(3, 3).unwrap().kind = 5;
        assert!(
            crack_draw_plan(&w, &wall_rec, CRACK_WALL, false).is_some(),
            "a tree trunk does not cover the wall crack"
        );
        // A torch (non-solid kind): no wall crack in C# either — `flag3`
        // (`:63284`) is false for the cell's tile type.
        w.tile_mut(3, 3).unwrap().kind = 4;
        assert_eq!(crack_draw_plan(&w, &wall_rec, CRACK_WALL, false), None);
        // A sloped stone block: `:63284` rejects the wall crack for slopes
        // as well (so it is not drawn before the tile either).
        w.tile_mut(3, 3).unwrap().kind = 1;
        w.tile_mut(3, 3).unwrap().meta = 1;
        assert_eq!(crack_draw_plan(&w, &wall_rec, CRACK_WALL, false), None);
        // An inactive solid still cracks its wall (`:63250` has no active
        // gate) — sanity for the uncovered arm.
        w.tile_mut(3, 3).unwrap().meta = 0;
        w.tile_mut(3, 3).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(
            crack_draw_plan(&w, &wall_rec, CRACK_WALL, false),
            Some([18.0, 54.0, 16.0, 16.0])
        );
    }

    /// a16-tc1-2 — the miner's wobble (`HitTile.cs:333-470`): the clock
    /// advances even with the setting off, the ten-frame pulse scales the
    /// tile and the `-2`-inflated crack rect about the cell centre, an
    /// `AddDamage` restarts it, and the wall book never wobbles.
    #[test]
    fn a16_tc1_2_the_fresh_wobble_pulses_for_ten_frames() {
        let w = world_with(1, 5, 6);
        let lm = lit_map(&w);
        let style = LightStyle::for_mode(LightMode::Color);
        let mut book = HitTile::new();
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(13);
        let id = book.hit_object(5, 6, CRACK_TILE);
        book.add_damage(id, 85, true);
        let _ = styles.records(&book, &mut rng);
        // `:339-342`: setting off → no quads, but the clock still runs.
        assert!(fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, false
        )
        .is_empty());
        assert_eq!(styles.wobble.elapsed[id], 1);
        // Second frame: `num5 = 0.2`, `num7 = 0.4` → scale 1.08 (`:445-458`).
        let q = fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
        );
        assert_eq!(q.len(), 2, "the tile and its crack");
        assert!(!q[0].crack);
        assert_eq!(q[0].kind, 1);
        assert!((q[0].size[0] - TILE_PX * 1.08).abs() < 1e-4, "the pulse scale");
        assert_eq!(q[0].size, [q[0].size[0], q[0].size[0]]);
        // `HitTile.cs:463-466`: `position` is the FLOORED cell centre
        // `(x*16 + 8, y*16 + 8)` and the draw origin is `(8,8)` (`vector2`),
        // so the scaled top-left is `x*16 + 8 - 8*num8` — fractional, NOT
        // floored (c2215).
        let expect_x = 5.0 * TILE_PX + 8.0 - q[0].size[0] * 0.5;
        assert!((q[0].pos[0] - expect_x).abs() < 1e-4);
        assert!(
            (q[0].pos[0] - expect_x.floor()).abs() > 0.3,
            "the origin-scaled top-left must stay fractional"
        );
        let expect_y = 6.0 * TILE_PX + 8.0 - q[0].size[1] * 0.5;
        assert!((q[0].pos[1] - expect_y).abs() < 1e-4);
        // The crack rect is inflated -2 on every side (`:432`), so its 12x12
        // source is drawn at 12*scale (`:466`) — not the tile's 16*scale.
        assert!(q[1].crack);
        assert_eq!(q[1].src, [(styles.styles[id] * 18 + 2) as f32, 56.0, 12.0, 12.0]);
        assert_eq!(q[1].pos, q[0].pos);
        let pulse = q[0].size[0] / TILE_PX;
        assert_eq!(q[0].kind, q[1].kind);
        assert_eq!(q[1].size, [12.0 * pulse, 12.0 * pulse]);
        assert!((q[1].size[0] - 12.0 * 1.08).abs() < 1e-4, "crack at 12*scale");
        assert!((q[1].tint[3] - 180.0 / 255.0).abs() < 1e-6, "crack alpha 180");
        // Eight more frames reach the tenth, then the pulse stops (`:437`).
        for _ in 0..8 {
            let _ = fresh_wobble_quads(
                &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
            );
        }
        assert_eq!(styles.wobble.elapsed[id], 10);
        assert!(fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true
        )
        .is_empty());
        // `AddDamage` (`HitTile.cs:63`) restarts the pulse.
        book.add_damage(id, 5, true);
        let q = fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
        );
        assert_eq!(styles.wobble.elapsed[id], 1);
        assert_eq!(q.len(), 2);
        // Only the TILE-kind slots wobble (`num = 1`, `:343`).
        let w2 = world_with(1, 5, 6);
        let mut book2 = HitTile::new();
        let mut styles2 = CrackStyles::new();
        let mut rng2 = UnifiedRandom::new(17);
        let wall = book2.hit_object(2, 2, CRACK_WALL);
        book2.add_damage(wall, 60, true);
        let _ = styles2.records(&book2, &mut rng2);
        assert!(fresh_wobble_quads(
            &w2,
            &lit_map(&w2),
            &style,
            0.0,
            &book2,
            &mut styles2,
            false,
            false,
            true
        )
        .is_empty());
    }

    /// The `AddDamage` reset edge (`HitTile.cs:59-65`, `animationTimeElapsed
    /// = 0;` at `:63`): the sim `hit_generation` bumps on every real
    /// `HitTile.AddDamage` call, so a hit whose added damage lands at or
    /// below the last drawn damage, a same-slot `Clear` + re-`Prepare` +
    /// `AddDamage` with the same damage/TTL, a zero-damage hit at TTL 60
    /// and an `AddDamage` + `Prune` between draws all restart the pulse.
    #[test]
    fn a16_tc1_2_the_wobble_restarts_on_a_ttl_reset_and_a_clear_reuse() {
        let w = world_with(1, 5, 6);
        let lm = lit_map(&w);
        let style = LightStyle::for_mode(LightMode::Color);
        let mut book = HitTile::new();
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(19);
        let id = book.hit_object(5, 6, CRACK_TILE);
        book.add_damage(id, 85, true);
        let _ = styles.records(&book, &mut rng);
        // Run the clock past the ten-frame pulse (`:437-439`).
        for _ in 0..12 {
            let _ = fresh_wobble_quads(
                &w, &lm, &style, 0.0, &book, &mut styles, false, false, false,
            );
        }
        assert_eq!(styles.wobble.elapsed[id], 12);
        // `Prune` (`HitTile.cs:283-331`): 24 prunes take TTL 60 -> 36 and
        // decay damage 85 -> 61 (12 * -2 at `:308-311`).
        for _ in 0..24 {
            book.prune(|_, _| true, |_, _| 0);
        }
        assert_eq!(book.data[id].time_to_live, 36);
        assert_eq!(book.data[id].damage, 61);
        // A hit adding 10 lands at 71 — BELOW the last drawn 85, so the old
        // damage-only detector missed it; the TTL reset 36 -> 60 is the edge.
        book.add_damage(id, 10, true);
        assert_eq!(book.data[id].damage, 71);
        let q = fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
        );
        assert_eq!(styles.wobble.elapsed[id], 1, "the TTL reset restarted the pulse");
        assert_eq!(q.len(), 2);
        // Push the clock past the pulse again, keeping the last observed
        // damage (71) and TTL (60).
        for _ in 0..12 {
            let _ = fresh_wobble_quads(
                &w, &lm, &style, 0.0, &book, &mut styles, false, false, false,
            );
        }
        assert_eq!(styles.wobble.elapsed[id], 13);
        // `Clear` (`HitTile.cs:29-44`) leaves `animationTimeElapsed` alone;
        // the same-slot `Prepare` (`:46-51`) + `AddDamage` (`:59-65`) with
        // the SAME damage/TTL resets it — only `clear_generation` moved.
        let dmg = book.data[id].damage;
        book.data[id].clear();
        book.data[id].prepare(5, 6, CRACK_TILE);
        book.data[id].add_damage(dmg);
        assert_eq!(book.data[id].damage, 71);
        assert_eq!(book.data[id].time_to_live, 60);
        let q = fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
        );
        assert_eq!(
            styles.wobble.elapsed[id], 1,
            "the clear+reuse AddDamage restarted the pulse"
        );
        assert_eq!(q.len(), 2);
        // c20749-c20756: a zero-damage `AddDamage` (`Player.cs:46145-46155`,
        // `:46199`) at TTL already 60 with unchanged damage/generation still
        // restarts the clock — `HitTile.cs:63` runs on EVERY call; the edge
        // is the sim `hit_generation`.
        for _ in 0..12 {
            let _ = fresh_wobble_quads(
                &w, &lm, &style, 0.0, &book, &mut styles, false, false, false,
            );
        }
        assert_eq!(styles.wobble.elapsed[id], 13);
        let dmg = book.data[id].damage;
        book.add_damage(id, 0, true);
        assert_eq!(book.data[id].damage, dmg);
        assert_eq!(book.data[id].time_to_live, 60);
        let q = fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
        );
        assert_eq!(
            styles.wobble.elapsed[id], 1,
            "a zero-damage AddDamage restarts the pulse"
        );
        assert_eq!(q.len(), 2);
        // c20755: an `AddDamage` + `Prune` between two draws (TTL 60 -> 59,
        // same damage) also restarts — the hit counter, not TTL/damage.
        for _ in 0..12 {
            let _ = fresh_wobble_quads(
                &w, &lm, &style, 0.0, &book, &mut styles, false, false, false,
            );
        }
        book.add_damage(id, 0, true);
        book.prune(|_, _| true, |_, _| 0);
        assert_eq!(book.data[id].time_to_live, 59);
        assert_eq!(book.data[id].damage, dmg);
        let q = fresh_wobble_quads(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true,
        );
        assert_eq!(
            styles.wobble.elapsed[id], 1,
            "an AddDamage + Prune restarts the pulse"
        );
        assert_eq!(q.len(), 2);
    }

    /// C0951 — the mining-crack hook reuses its record/quad scratch buffers
    /// (C# iterates the fixed arrays and draws inline).
    #[test]
    fn a5_c0951_mining_cracks_reuse_scratch_buffers() {
        let mut book = HitTile::new();
        let id = book.hit_object(5, 6, CRACK_TILE);
        book.add_damage(id, 85, true);
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(23);
        let mut records = Vec::with_capacity(16);
        styles.fill_records(&book, &mut rng, &mut records);
        assert_eq!(records.len(), 1);
        let ptr = records.as_ptr();
        let cap = records.capacity();
        styles.fill_records(&book, &mut rng, &mut records);
        assert_eq!(records.as_ptr(), ptr, "the record buffer is reused");
        assert_eq!(records.capacity(), cap);
        assert_eq!(records.len(), 1);
        assert_eq!((records[0].x, records[0].y, records[0].damage), (5, 6, 85));
        let mut replace = Vec::with_capacity(4);
        styles.fill_replace_records(&book, &mut rng, &mut replace);
        let rptr = replace.as_ptr();
        styles.fill_replace_records(&book, &mut rng, &mut replace);
        assert_eq!(replace.as_ptr(), rptr, "the replace buffer is reused");
        // Source scan: the per-frame hook refills the scratch fields and
        // draw_tile_cracks pushes straight into the renderer (no quad Vec).
        let src = include_str!("tile_cracks.rs").replace("\r\n", "\n");
        let hook = src
            .split("pub(crate) fn draw_mining_cracks(")
            .nth(1)
            .expect("draw_mining_cracks");
        let hook = &hook[..hook.find("\n/// ").expect("end of hook")];
        assert!(hook.contains("scratch_tile"));
        assert!(hook.contains("scratch_replace"));
        assert!(!hook.contains(".records("));
        assert!(!hook.contains("records_replace("));
        let draw = src
            .split("pub(crate) fn draw_tile_cracks(")
            .nth(1)
            .expect("draw_tile_cracks");
        let draw = &draw[..draw.find("\n/// ").expect("end of draw")];
        assert!(!draw.contains("crack_quads("), "no per-call quad Vec");
    }

    /// C0952 — the miner's-wobble pass reuses its quad buffer and the
    /// `Tiles_<kind>` sheet-name String (no per-quad String/Vec allocations).
    #[test]
    fn a5_c0952_wobble_quads_and_sheet_names_reuse_buffers() {
        let w = world_with(1, 5, 6);
        let lm = lit_map(&w);
        let style = LightStyle::for_mode(LightMode::Color);
        let mut book = HitTile::new();
        let id = book.hit_object(5, 6, CRACK_TILE);
        book.add_damage(id, 85, true);
        let mut styles = CrackStyles::new();
        let mut rng = UnifiedRandom::new(29);
        let _ = styles.records(&book, &mut rng);
        let mut quads = Vec::with_capacity(8);
        fresh_wobble_quads_into(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true, &mut quads,
        );
        assert_eq!(quads.len(), 2);
        let ptr = quads.as_ptr();
        let cap = quads.capacity();
        fresh_wobble_quads_into(
            &w, &lm, &style, 0.0, &book, &mut styles, false, false, true, &mut quads,
        );
        assert_eq!(quads.as_ptr(), ptr, "the wobble-quad buffer is reused");
        assert_eq!(quads.capacity(), cap);
        assert_eq!(quads.len(), 2);
        // The sheet-name scratch writes `Tiles_<kind>` without reallocating.
        let mut buf = String::new();
        write_tile_sheet_name(&mut buf, 123);
        assert_eq!(buf, "Tiles_123");
        let (sptr, scap) = (buf.as_ptr(), buf.capacity());
        write_tile_sheet_name(&mut buf, 4);
        assert_eq!(buf, "Tiles_4");
        assert_eq!(buf.as_ptr(), sptr, "the sheet-name buffer is reused");
        assert_eq!(buf.capacity(), scap);
        // Source scan: draw_fresh_animations uses the scratch buffer and the
        // literal crack sheet (no per-quad String allocation).
        let src = include_str!("tile_cracks.rs").replace("\r\n", "\n");
        let draw = src
            .split("pub(crate) fn draw_fresh_animations(")
            .nth(1)
            .expect("draw_fresh_animations");
        let draw = &draw[..draw.find("\n/// ").expect("end of draw")];
        assert!(draw.contains("scratch_wobble"));
        assert!(draw.contains("\"TileCracks\""));
        assert!(draw.contains("write_tile_sheet_name("));
        assert!(!draw.contains(".to_string()"));
        assert!(!draw.contains("image_name_for_tile("));
    }
}
