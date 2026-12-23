//! The `DungeonControlLine` (`GameContent/Biomes/DungeonControlLine.cs:9-382`)
//! paint/query half now lives in [`super::dither_snake`] — the WIRED
//! `apply_dither_snake_pass` (`pipeline.rs`: `gv.dither_snakes =
//! dither_snake::apply_dither_snake_pass(...)`). This module only carries the
//! [`SnakeStyle`] paint fields that `dungeon_genvars.rs` builds and
//! `dither_snake::SnakeStyle` maps via its `From` impl.
//!
//! The former `ControlLine` port here (CanPaint's tangent/normal blend, the
//! Bayer style-transition + edge dither, Paint's brick+wall+unbreakable
//! stamp, IsSelfIntersecting/AdjustTangents, IsInsideBorder,
//! GetPotentialRoomPosition, `BAYER_DITHER`, `adjust_tangents`) was a second
//! copy of the same C# served by `dither_snake.rs`; it had no non-test caller
//! and had already drifted (a02-DB1-2/DB1-3), so it is dropped here.
//! `SnakeStyle` stays: it is the shared style record `dungeon_genvars.rs:27`
//! fills and `dither_snake.rs:130-159` converts.

/// The style fields `Paint`/`GetStyleWithDitheredTransition`/`SkipPaintForEdge`
/// read (`DungeonGenerationStyleData.cs:11-95`). The full style table (the
/// furniture rows, chests, windows) is c32's lane + B5; this slice carries
/// only what the snake's paint path consumes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SnakeStyle {
    /// `BrickTileType` (`DungeonGenerationStyleData.cs:15`).
    pub brick_tile: u16,
    /// `BrickWallType` (`:21`).
    pub brick_wall: u16,
    /// `UnbreakableWallProgressionTier` (`:13`, default −1).
    pub unbreakable_tier: i32,
    /// `EdgeDither` (`:91`).
    pub edge_dither: bool,
}






