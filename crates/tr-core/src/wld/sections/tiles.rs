//! Section 3 (pointer 2): tiles — `SaveWorldTiles` (`WorldFile.cs:1450-1630`),
//! the column-major RLE encoder and the exact inverse of the
//! reader `load_tiles` (`WorldFile.cs:2547-2752`); the batching equality is
//! `Tile.isTheSameAs` (`Tile.cs:155-197`) and its gate is
//! `TileID.Sets.AllowsSaveCompressionBatching` (`TileID.cs:155`).
//!
//! Each column is written top to bottom; one record covers one tile plus the
//! run of identical tiles below it. A record is the four chained header bytes
//! (each present only when the byte below sets bit 0 of the one before it)
//! followed by the payload, with the RLE count last. The four wire colours
//! ride the headers exactly as in the C# — `wire()`/`wire2()`/`wire3()` are
//! `sTileHeader` bits (`Tile.cs:623-672`) and `wire4()` is a `bTileHeader`
//! bit (`Tile.cs:437-452`) — and the port reads them from its sparse
//! `World.wires` table, where the C# keeps them inside the tile.

use crate::binio::Writer;
use crate::tile::{
    Tile, FLAG_ACTIVE, FLAG_ACTUATOR, FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_INACTIVE,
    FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA, FLAG_LIQUID_SHIMMER,
};
use crate::tiledata::SET_ALLOWS_SAVE_COMPRESSION_BATCHING;
use crate::wiring::WireColor;
use crate::world::World;

/// The four wire colours of one tile — `Tile.wire()`/`wire2()`/`wire3()`
/// (`sTileHeader` bits 0x80/0x100/0x200, `Tile.cs:623-672`) and `wire4()`
/// (`bTileHeader` bit 0x80, `Tile.cs:437-452`). In the C# they ride the
/// tile's own headers; the port keeps them in the sparse `World.wires` table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireBits {
    pub red: bool,
    pub blue: bool,
    pub green: bool,
    pub yellow: bool,
}

/// Wire bit masks of the per-tile wire snapshot (`wire_grid`) — the same
/// order as [`crate::wiring::WireState::write_in_bounds`]'s colour passes.
const WIRE_RED: u8 = 1;
const WIRE_BLUE: u8 = 2;
const WIRE_GREEN: u8 = 4;
const WIRE_YELLOW: u8 = 8;

impl WireBits {
    /// The four colours of the tile at (x, y) as the world's wire table holds
    /// them.
    pub fn at(world: &World, x: i32, y: i32) -> Self {
        Self {
            red: world.wires.get(x, y, WireColor::Red),
            blue: world.wires.get(x, y, WireColor::Blue),
            green: world.wires.get(x, y, WireColor::Green),
            yellow: world.wires.get(x, y, WireColor::Yellow),
        }
    }

    /// Writes the colours into the world's wire table at (x, y) — the
    /// reader's half (`LoadWorldTiles:2643-2656`/`:2682`).
    pub fn apply_to(&self, world: &mut World, x: i32, y: i32) {
        for (on, color) in [
            (self.red, WireColor::Red),
            (self.blue, WireColor::Blue),
            (self.green, WireColor::Green),
            (self.yellow, WireColor::Yellow),
        ] {
            if on {
                world.wires.set(x, y, color, true);
            }
        }
    }
}

/// C0650 — per-tile wire bits for the whole save, indexed by [`World::index`]:
/// bit 0 red, bit 1 blue, bit 2 green, bit 3 yellow. The C# reads these bits
/// straight out of `sTileHeader`/`bTileHeader` (`Tile.cs:155-197`, `:437-452`,
/// `:623-672`); the port's sparse `World.wires` sets answer through four
/// `HashSet` probes per tile. Building this dense snapshot once per `write()`
/// from the table's own `write_in_bounds` stream (the shape `WireState::read`
/// consumes, only in-bounds cells) replaces the per-tile/per-RLE-probe hashing
/// with one array read. Empty when the world carries no in-bounds wire, so an
/// unwired world pays no grid allocation at all.
fn wire_grid(world: &World) -> Vec<u8> {
    let mut buf = Writer::new();
    world.wires.write_in_bounds(&mut buf, world.width, world.height);
    let bytes = buf.into_inner();
    let mut r = crate::binio::Reader::new(&bytes);
    let mut cells: Vec<(usize, u8)> = Vec::new();
    for mask in [WIRE_RED, WIRE_BLUE, WIRE_GREEN, WIRE_YELLOW] {
        let Some(count) = r.u32() else {
            break;
        };
        for _ in 0..count {
            let (Some(x), Some(y)) = (r.i32(), r.i32()) else {
                break;
            };
            if x >= 0 && y >= 0 && x < world.width && y < world.height {
                cells.push((world.index(x, y), mask));
            }
        }
    }
    if cells.is_empty() {
        return Vec::new();
    }
    let mut grid = vec![0u8; world.tiles.len()];
    for (idx, mask) in cells {
        if let Some(slot) = grid.get_mut(idx) {
            *slot |= mask;
        }
    }
    grid
}

/// The wire colours of tile `idx` from the [`wire_grid`] snapshot (all false
/// when the snapshot is empty).
#[inline]
fn wire_bits(grid: &[u8], idx: usize) -> WireBits {
    let b = grid.get(idx).copied().unwrap_or(0);
    WireBits {
        red: b & WIRE_RED != 0,
        blue: b & WIRE_BLUE != 0,
        green: b & WIRE_GREEN != 0,
        yellow: b & WIRE_YELLOW != 0,
    }
}

pub fn implemented() -> bool {
    true
}

/// Ports `SaveWorldTiles:1450-1630`: one record per (tile, run) pair, columns
/// in order, RLE counts one or two bytes.
pub fn write(w: &mut Writer, world: &World) {
    let wires = wire_grid(world);
    for x in 0..world.width {
        let mut y = 0;
        while y < world.height {
            let idx = world.index(x, y);
            let tile = world.tiles[idx];
            let extras = world.extras_at(idx);
            y += write_tile_record(w, world, x, y, tile, extras, &wires);
        }
    }
}

/// Writes one tile's record (header chain + payload + RLE count) and returns
/// how many rows it covers: the tile itself plus its identical run below
/// (`SaveWorldTiles:1600-1608`'s `while` loop advancing `num2`).
fn write_tile_record(
    w: &mut Writer,
    world: &World,
    x: i32,
    y: i32,
    tile: Tile,
    extras: u8,
    wire_grid: &[u8],
) -> i32 {
    // `WorldFile.cs:1452-1461`: the C# keeps one `byte[] array = new byte[16]`
    // outside the loops, the payload starts at index 4 (`num3`) and the header
    // chain is filled backwards from index 3 (`num5`). The port reuses one
    // stack record buffer, mirroring that single allocation per call. 24 = 4
    // header bytes + the widest payload (type low+high, four frame bytes,
    // paint, wall, wall paint, liquid, wall high, two RLE count bytes).
    let mut buf = [0u8; 24];
    let mut num3 = 4usize;
    // `b` (writer's first header) / `b2` / `b3` / `b4` follow the C# names; the
    // reader calls them b4/b1/b2/b3 in file order.
    let mut b = 0u8;
    let mut b2 = 0u8;
    let mut b3 = 0u8;
    let mut b4 = 0u8;

    // WorldFile.cs:1467-1499: the active tile — type (16-bit when above
    // 255), the frames when the kind is important, the tile paint.
    if tile.flags & FLAG_ACTIVE != 0 {
        b |= 2;
        buf[num3] = tile.kind as u8;
        num3 += 1;
        if tile.kind > 255 {
            b |= 0x20;
            buf[num3] = (tile.kind >> 8) as u8;
            num3 += 1;
        }
        if frame_important(tile.kind) {
            buf[num3..num3 + 2].copy_from_slice(&tile.frame_x.to_le_bytes());
            num3 += 2;
            buf[num3..num3 + 2].copy_from_slice(&tile.frame_y.to_le_bytes());
            num3 += 2;
        }
        if tile.paint() != 0 {
            b3 |= 8;
            buf[num3] = tile.paint();
            num3 += 1;
        }
    }

    // WorldFile.cs:1500-1511: the wall, plus the wall paint from the sparse
    // extras table.
    if tile.wall != 0 {
        b |= 4;
        buf[num3] = tile.wall as u8;
        num3 += 1;
        let wall_paint = extras & 0x1f;
        if wall_paint != 0 {
            b3 |= 0x10;
            buf[num3] = wall_paint;
            num3 += 1;
        }
    }

    // WorldFile.cs:1512-1532: the liquid amount and its kind. The two liquid
    // bits are a kind code, not independent flags: water is the plain `b |= 8`
    // (code 1), lava `b |= 0x10` (code 2), honey `b |= 0x18` (code 3), and
    // shimmer the water encoding plus `b3 |= 0x80`.
    if tile.liquid != 0 {
        if tile.flags & FLAG_LIQUID_SHIMMER != 0 {
            b3 |= 0x80;
            b |= 8;
        } else if tile.flags & FLAG_LIQUID_LAVA != 0 {
            b |= 0x10;
        } else if tile.flags & FLAG_LIQUID_HONEY != 0 {
            b |= 0x18;
        } else {
            b |= 8;
        }
        buf[num3] = tile.liquid;
        num3 += 1;
    }

    // WorldFile.cs:1533-1544: the three `sTileHeader` wire colours —
    // `wire()` 0x02, `wire2()` 0x04, `wire3()` 0x08.
    let wires = wire_bits(wire_grid, world.index(x, y));
    if wires.red {
        b2 |= 0x02;
    }
    if wires.blue {
        b2 |= 0x04;
    }
    if wires.green {
        b2 |= 0x08;
    }
    // WorldFile.cs:1545-1546: the slope/half-brick field rides b2.
    if tile.flags & FLAG_HALF_BRICK != 0 {
        b2 |= 0x10;
    } else if tile.slope() != 0 {
        // C# is `tile.slope() + 1 << 4` — `(slope + 1) << 4`.
        b2 |= (tile.slope() + 1) << 4;
    }
    // WorldFile.cs:1547-1554: the actuator and the inactive flag ride b3.
    if tile.flags & FLAG_ACTUATOR != 0 {
        b3 |= 2;
    }
    if tile.flags & FLAG_INACTIVE != 0 {
        b3 |= 4;
    }
    // WorldFile.cs:1555-1558: the yellow wire — `wire4()`, a `bTileHeader`
    // bit — rides b3.
    if wires.yellow {
        b3 |= 0x20;
    }
    // WorldFile.cs:1559-1564: the wall's high byte comes **after** the liquid
    // byte — the reader reads it in its `b2 > 1` block, which follows the
    // liquid block.
    if tile.wall > 255 {
        b3 |= 0x40;
        buf[num3] = (tile.wall >> 8) as u8;
        num3 += 1;
    }

    // WorldFile.cs:1565-1580: the four coatings — three from the sparse
    // extras table, the tile fullbright from the packed flags.
    if extras & 0x20 != 0 {
        b4 |= 2; // invisibleBlock
    }
    if extras & 0x40 != 0 {
        b4 |= 4; // invisibleWall
    }
    if tile.flags & FLAG_FULLBRIGHT != 0 {
        b4 |= 8; // fullbrightBlock
    }
    if extras & 0x80 != 0 {
        b4 |= 0x10; // fullbrightWall
    }

    // WorldFile.cs:1600-1608: the run length — the next tiles down the
    // column while they encode identically **and** the kind allows batching,
    // never past the column's end (`num7 > 0`).
    let mut run = 0i32;
    let mut next = y + 1;
    let mut remaining = world.height - y - 1;
    while remaining > 0 && allows_batching(tile.kind) {
        let next_idx = world.index(x, next);
        let next_tile = world.tiles[next_idx];
        let next_extras = world.extras_at(next_idx);
        let next_wires = wire_bits(wire_grid, next_idx);
        if !encoded_same(
            &tile,
            extras,
            &wires,
            &next_tile,
            next_extras,
            &next_wires,
        ) {
            break;
        }
        run += 1;
        remaining -= 1;
        next += 1;
    }

    // WorldFile.cs:1610-1623: the RLE count is the payload's tail — one
    // byte when the run fits, low-then-high bytes when it does not.
    if run > 0 {
        buf[num3] = run as u8;
        num3 += 1;
        if run > 255 {
            b |= 0x80;
            buf[num3] = (run >> 8) as u8;
            num3 += 1;
        } else {
            b |= 0x40;
        }
    }

    // `WorldFile.cs:1581-1599`: the header chain is filled backwards from
    // index 3, so the file order is b, then b2/b3/b4 while each carries the
    // previous one's "present" bit.
    let mut num5 = 3usize;
    if b4 != 0 {
        b3 |= 1;
        buf[num5] = b4;
        num5 -= 1;
    }
    if b3 != 0 {
        b2 |= 1;
        buf[num5] = b3;
        num5 -= 1;
    }
    if b2 != 0 {
        b |= 1;
        buf[num5] = b2;
        num5 -= 1;
    }
    // `WorldFile.cs:1625-1626`: `array[num5] = b; writer.Write(array, num5, num3 - num5)`.
    buf[num5] = b;
    w.bytes(&buf[num5..num3]);

    run + 1
}

/// `Main.tileFrameImportant[tile.type]` (`SaveWorldTiles:1482`,
/// `Tile.cs:171`): always the compiled static table — C# never consults a
/// per-world bitmap when saving (`c3221` / `a20-128`). A kind past the
/// table's end is not important.
fn frame_important(kind: u16) -> bool {
    crate::tileobject::frame_important(kind)
}

/// `TileID.Sets.AllowsSaveCompressionBatching[tile.type]` (`TileID.cs:155`):
/// everything batches except 423/520/723/724.
fn allows_batching(kind: u16) -> bool {
    SET_ALLOWS_SAVE_COMPRESSION_BATCHING.has(kind)
}

/// `Tile.isTheSameAs:155-197` over the fields this writer encodes — the RLE
/// batching equality. The C# compares the packed `sTileHeader` (paint, active,
/// inactive, the three `sTileHeader` wires, half-brick, actuator, slope,
/// fullbright-wall) first and the `bTileHeader` (wall paint, liquid kind, the
/// yellow wire) after it; the port reads the same fields from its own layout.
fn encoded_same(
    a: &Tile,
    a_extras: u8,
    a_wires: &WireBits,
    b: &Tile,
    b_extras: u8,
    b_wires: &WireBits,
) -> bool {
    // `sTileHeader`: paint + slope packed in `meta`, the active/inactive/
    // half-brick/actuator flags, fullbright-wall in the extras.
    if a.meta != b.meta {
        return false;
    }
    const HEADER_FLAGS: u8 = FLAG_ACTIVE | FLAG_INACTIVE | FLAG_HALF_BRICK | FLAG_ACTUATOR;
    if a.flags & HEADER_FLAGS != b.flags & HEADER_FLAGS {
        return false;
    }
    // The three `sTileHeader` wire colours (`Tile.cs:623-672`) ride the same
    // header, so they break the batch just like a slope does.
    if a_wires.red != b_wires.red || a_wires.blue != b_wires.blue || a_wires.green != b_wires.green
    {
        return false;
    }
    if a.flags & FLAG_ACTIVE != 0 {
        if a.kind != b.kind {
            return false;
        }
        if frame_important(a.kind) && (a.frame_x != b.frame_x || a.frame_y != b.frame_y) {
            return false;
        }
    }
    if a.wall != b.wall || a.liquid != b.liquid {
        return false;
    }
    // `bTileHeader` (wall paint + liquid kind + wire4) is compared whole when
    // the tile carries liquid; without liquid only the wall paint is.
    if a.liquid != 0 {
        const LIQUID_KIND: u8 = FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER;
        if a.flags & LIQUID_KIND != b.flags & LIQUID_KIND {
            return false;
        }
    }
    if a_extras & 0x1f != b_extras & 0x1f {
        return false; // wallColor
    }
    // The yellow wire — `wire4()`, a `bTileHeader` bit (`Tile.cs:437-452`) —
    // is compared in both C# branches (`:186` without liquid, `:191` with it).
    if a_wires.yellow != b_wires.yellow {
        return false;
    }
    // The four coatings, unconditional in the C#.
    if a_extras & 0xe0 != b_extras & 0xe0 {
        return false; // invisibleBlock | invisibleWall | fullbrightWall
    }
    if a.flags & FLAG_FULLBRIGHT != b.flags & FLAG_FULLBRIGHT {
        return false; // fullbrightBlock
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c3221 / a20-128: `SaveWorldTiles:1482` and `Tile.isTheSameAs:171`
    /// index `Main.tileFrameImportant` (the compiled static table), never the
    /// per-world mirror. A sparse generated world's table must not hide a
    /// compiled-important kind.
    #[test]
    fn c3221_frame_important_is_the_compiled_table() {
        let mut world = World::new("T".into(), 1, 1);
        world.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        world.frame_important[2] = true; // mirror says yes; C# says no
        world.frame_important[3] = false; // mirror says no; C# says yes
        assert!(!frame_important(2), "Main.tileFrameImportant[2] is false");
        assert!(frame_important(3), "Main.tileFrameImportant[3] is true (Main.cs:7920)");
    }

    /// c3221 / a20-128: `write_tile_record`'s frame payload follows the
    /// compiled table even when the world's mirror is sparse (the generated
    /// world case: `worldgen::pipeline::boot_statics`).
    #[test]
    fn c3221_write_tile_record_emits_frames_for_compiled_important_kinds() {
        let mut world = World::new("T".into(), 1, 1);
        world.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        world.frame_important[3] = false;
        world.frame_important[2] = true;
        let mut t = Tile {
            kind: 3,
            frame_x: 90,
            frame_y: 18,
            ..Default::default()
        };
        t.flags |= FLAG_ACTIVE;
        world.tiles[0] = t;
        let mut w = Writer::new();
        write(&mut w, &world);
        // One record: active header, kind 3, the two frame shorts (`:1482-1492`).
        assert_eq!(w.into_inner(), vec![0x02, 3, 90, 0, 18, 0]);
    }

    /// C0650 — the save encodes the four wire colours from the one-shot
    /// `wire_grid` snapshot (red/blue/green on the second header byte, yellow
    /// on the third) and the RLE probe reads the same snapshot: an identical
    /// run merges, a prop change breaks the run.
    #[test]
    fn a5_c0650_write_wire_grid_matches_wire_bits_and_rle() {
        let mut world = World::new("T".into(), 1, 3);
        for y in 0..3 {
            world.wires.set(0, y, WireColor::Red, true);
        }
        let mut w = Writer::new();
        write(&mut w, &world);
        // One 3-tile run: b = run-in-byte 0x40 | chain bit 0x01, b2 = red
        // 0x02, RLE count 2.
        assert_eq!(w.into_inner(), vec![0x41, 0x02, 0x02]);

        // Middle tile becomes blue only: every row is now its own record and
        // the header follows the snapshot (red 0x02, blue 0x04, red 0x02).
        world.wires.set(0, 1, WireColor::Red, false);
        world.wires.set(0, 1, WireColor::Blue, true);
        let mut w = Writer::new();
        write(&mut w, &world);
        assert_eq!(
            w.into_inner(),
            vec![0x01, 0x02, 0x01, 0x04, 0x01, 0x02],
            "a wire change inside the RLE probe is visible"
        );

        // Yellow rides b3 (header byte 0x20), green b2 byte 0x08, and cells
        // outside the grid never produce a record.
        world.wires.set(0, 2, WireColor::Red, false);
        world.wires.set(0, 2, WireColor::Yellow, true);
        world.wires.set(0, 2, WireColor::Green, true);
        world.wires.set(-1, 0, WireColor::Red, true);
        let mut w = Writer::new();
        write(&mut w, &world);
        let out = w.into_inner();
        assert_eq!(
            &out[out.len() - 3..],
            &[0x01, 0x09, 0x20],
            "b = 0x01, b2 = chain 0x01 | green 0x08, b3 = yellow 0x20"
        );
        assert!(
            WireBits::at(&world, 0, 2).green && WireBits::at(&world, 0, 2).yellow,
            "the table itself still answers"
        );
    }

    /// C0650 — the per-tile save path reads the `wire_grid` snapshot, never
    /// the sparse `HashSet` table (`WireBits::at` has no caller in `write`).
    #[test]
    fn a5_c0650_write_path_has_no_wire_table_probes() {
        let src = include_str!("tiles.rs");
        let needle = ["WireBits::", "at(world"].concat();
        assert!(
            !src.contains(&needle),
            "write/write_tile_record must read wire_grid, not WireBits::at"
        );
    }
}
