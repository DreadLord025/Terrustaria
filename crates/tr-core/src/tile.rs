//! One world tile, packed into 12 bytes (vs. the managed `Terraria.Tile` object).

pub const FLAG_ACTIVE: u8 = 1 << 0;
pub const FLAG_HALF_BRICK: u8 = 1 << 1;
pub const FLAG_ACTUATOR: u8 = 1 << 2;
pub const FLAG_INACTIVE: u8 = 1 << 3;
pub const FLAG_FULLBRIGHT: u8 = 1 << 4;
// Port-internal liquid-kind encoding, deliberately NOT the managed `bTileHeader`
// packing: the C# stores the kind as `(bTileHeader & 0x60) >> 5` (lava `0x20`, honey
// `0x40`, shimmer `0x60`; `Tile.cs:216-240`, `:345-394`) and uses bit 7 for the yellow
// wire (`wire4()`, `Tile.cs:437-440`). The port gives each kind its own bit (5/6/7) and
// keeps wire4 in `World.wires`, so `flags` is not a valid `bTileHeader`. Serializers must
// map through `liquid_kind()`/`set_liquid_kind()` (the `.wld` codec already does) — never
// copy `flags` straight into a tile header byte.
pub const FLAG_LIQUID_LAVA: u8 = 1 << 5;
pub const FLAG_LIQUID_HONEY: u8 = 1 << 6;
pub const FLAG_LIQUID_SHIMMER: u8 = 1 << 7;

/// Matches `Terraria.Tile` fields used for rendering.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Tile {
    /// `tile.type` (TileID)
    pub kind: u16,
    /// `tile.wall` (WallID)
    pub wall: u16,
    /// Frame X in tileset pixels; `-1` means "must be computed".
    pub frame_x: i16,
    /// Frame Y in tileset pixels; `-1` means "must be computed".
    pub frame_y: i16,
    /// Liquid amount 0..=255.
    pub liquid: u8,
    pub flags: u8,
    /// Packed `slope | paint << 3` (slope 0..=4, paint 0..=31); E1 keeps the tile
    /// at 12 bytes without changing any save field. Use the accessors.
    pub meta: u8,
    /// Packed `wall_col | wall_row << 4` (col 0..=12, row 0..=4). Use the accessors.
    pub wall_frame: u8,
}

impl Tile {
    /// 0 = none, 1..=4 = slope type (`tile.slope()`).
    #[inline]
    pub fn slope(&self) -> u8 {
        self.meta & 0x7
    }

    #[inline]
    pub fn set_slope(&mut self, slope: u8) {
        self.meta = (self.meta & !0x7) | (slope & 0x7);
    }

    /// `Tile.ClearSlope` (`Tile.cs:130-134`): `slope(0)` and `halfBrick(false)`.
    #[inline]
    pub fn clear_slope(&mut self) {
        self.set_slope(0);
        self.flags &= !FLAG_HALF_BRICK;
    }

    #[inline]
    pub fn paint(&self) -> u8 {
        self.meta >> 3
    }

    #[inline]
    pub fn set_paint(&mut self, paint: u8) {
        self.meta = (self.meta & 0x7) | ((paint & 0x1f) << 3);
    }

    /// Wall autotile cell (column) inside the wall sheet, in 36 px cells.
    #[inline]
    pub fn wall_col(&self) -> u8 {
        self.wall_frame & 0xf
    }

    /// Wall autotile cell (row) inside the wall sheet, in 36 px cells.
    #[inline]
    pub fn wall_row(&self) -> u8 {
        self.wall_frame >> 4
    }

    #[inline]
    pub fn set_wall_frame(&mut self, col: u8, row: u8) {
        self.wall_frame = (col & 0xf) | ((row & 0x7) << 4);
    }

    /// `Tile.ClearTile` (`Tile.cs:123-128`): `ClearSlope` (slope 0, halfBrick
    /// off) + `active(false)` + `inActive(false)`. The wall, wall frame,
    /// liquid, liquid kind, paint and the stale kind/frames all survive — this
    /// is deliberately NOT `Tile::default()` (`ClearEverything`, `:108-118`),
    /// which zeroes the wall and the liquid too.
    #[inline]
    pub fn clear_tile(&mut self) {
        self.set_slope(0);
        self.flags &= !(FLAG_HALF_BRICK | FLAG_ACTIVE | FLAG_INACTIVE);
    }

    /// `Tile.active()` (`Tile.cs:589-592`): the raw placed-tile bit. This is
    /// deliberately NOT `Tile.nactive()` (`Tile.cs:240-246`), which is
    /// `(sTileHeader & 0x60) == 32`, i.e. exactly `active() && !inactive()`;
    /// the actuator bit (`0x800`) is independent and never consulted by
    /// `nactive()`. Callers matching C# `nactive()` must write
    /// `active() && !inactive()`.
    #[inline]
    pub fn active(&self) -> bool {
        self.flags & FLAG_ACTIVE != 0
    }

    /// `Tile.inActive` (`Tile.cs:606-609`): the actuator/framed-off bit — a
    /// placed tile that renders and behaves as absent. C# `nactive()` is
    /// `active() && !inactive()` (`Tile.cs:240-246`), not `!active()`.
    #[inline]
    pub fn inactive(&self) -> bool {
        self.flags & FLAG_INACTIVE != 0
    }

    #[inline]
    pub fn half_brick(&self) -> bool {
        self.flags & FLAG_HALF_BRICK != 0
    }

    /// `Tile.fullbrightBlock` (`Tile.cs:562-565`): the Glow-coating bit —
    /// the block ignores the light map. (The wall's Glow bit rides
    /// `World::fullbright_wall`.)
    #[inline]
    pub fn fullbright_block(&self) -> bool {
        self.flags & FLAG_FULLBRIGHT != 0
    }

    /// `Tile.actuator` (`Tile.cs:691-694`): the actuator bit — an actuated
    /// tile renders inert and stops being solid.
    #[inline]
    pub fn actuator(&self) -> bool {
        self.flags & FLAG_ACTUATOR != 0
    }

    /// `Tile.topSlope`: slope 1 or 2.
    #[inline]
    pub fn top_slope(&self) -> bool {
        matches!(self.slope(), 1 | 2)
    }

    /// `Tile.bottomSlope`: slope 3 or 4.
    #[inline]
    pub fn bottom_slope(&self) -> bool {
        matches!(self.slope(), 3 | 4)
    }

    /// `Tile.leftSlope` (`Tile.cs:310-318`): slope 2 or 4.
    #[inline]
    pub fn left_slope(&self) -> bool {
        matches!(self.slope(), 2 | 4)
    }

    /// `Tile.rightSlope` (`Tile.cs:320-328`): slope 1 or 3.
    #[inline]
    pub fn right_slope(&self) -> bool {
        matches!(self.slope(), 1 | 3)
    }

    #[inline]
    pub fn has_any_liquid(&self) -> bool {
        self.liquid > 0
    }

    /// `Tile.anyShimmer` (`Tile.cs:428-435`): liquid present AND shimmer-typed.
    #[inline]
    pub fn any_shimmer(&self) -> bool {
        self.liquid > 0 && self.liquid_kind() == LiquidKind::Shimmer
    }

    #[inline]
    pub fn set_liquid_kind(&mut self, kind: LiquidKind) {
        self.flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
        self.flags |= match kind {
            LiquidKind::Lava => FLAG_LIQUID_LAVA,
            LiquidKind::Honey => FLAG_LIQUID_HONEY,
            LiquidKind::Shimmer => FLAG_LIQUID_SHIMMER,
            LiquidKind::Water => 0,
        };
    }

    #[inline]
    pub fn clear_liquid_kind(&mut self) {
        self.flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
    }

    #[inline]
    pub fn liquid_kind(&self) -> LiquidKind {
        if self.flags & FLAG_LIQUID_SHIMMER != 0 {
            LiquidKind::Shimmer
        } else if self.flags & FLAG_LIQUID_HONEY != 0 {
            LiquidKind::Honey
        } else if self.flags & FLAG_LIQUID_LAVA != 0 {
            LiquidKind::Lava
        } else {
            LiquidKind::Water
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_tile_is_twelve_bytes() {
        assert_eq!(std::mem::size_of::<Tile>(), 12);
        let mut t = Tile::default();
        t.set_slope(4);
        t.set_paint(31);
        t.set_wall_frame(12, 4);
        assert_eq!(t.slope(), 4);
        assert_eq!(t.paint(), 31);
        assert_eq!((t.wall_col(), t.wall_row()), (12, 4));
        assert_eq!(std::mem::size_of::<Tile>(), 12);
    }

    #[test]
    fn clear_tile_keeps_wall_liquid_and_paint() {
        let mut t = Tile::default();
        t.kind = 53;
        t.wall = 2;
        t.liquid = 128;
        t.set_liquid_kind(LiquidKind::Lava);
        t.set_paint(5);
        t.set_slope(3);
        t.flags |= FLAG_ACTIVE | FLAG_INACTIVE | FLAG_HALF_BRICK | FLAG_ACTUATOR;
        t.clear_tile();
        assert_eq!(t.slope(), 0);
        assert!(!t.active());
        assert!(!t.inactive());
        assert!(!t.half_brick());
        assert!(t.actuator());
        assert_eq!((t.kind, t.wall, t.liquid), (53, 2, 128));
        assert_eq!(t.liquid_kind(), LiquidKind::Lava);
        assert_eq!(t.paint(), 5);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LiquidKind {
    Water,
    Lava,
    Honey,
    Shimmer,
}
