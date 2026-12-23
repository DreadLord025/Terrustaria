//! Section 1 (pointer 0) tail + section 2 (pointer 1) head —
//! `SaveFileFormatHeader:1187-1223` (`WorldFile.cs`) and
//! `SaveWorldHeader:1238-1253` (`WorldFile.cs`).
//!
//! The 70-byte prologue itself (version, `FileMetadata`, `short 11`, the 11
//! pointer placeholders) is framing and is assembled by `super::save`
//! (`SaveFileFormatHeader:1187-1197`); what follows it in pointer 0's body is
//! the tile count + importance bitmap, and pointer 1 opens with the world
//! header before [`super::flags::write`] continues the block.

use crate::binio::Writer;
use crate::tiledata::TILE_COUNT;
use crate::world::World;

pub fn implemented() -> bool {
    true
}

/// Writes the `TileID.Count` + importance bitmap that follows the prologue
/// (`WorldFile.cs:1187-1223`): `Main.tileFrameImportant` as one bit per
/// tile type, LSB-first, with the partial trailing byte suppressed only when
/// the count fills whole bytes (`count % 8 == 0`).
pub fn write_bitmap(w: &mut Writer, _world: &World) {
    // `SaveFileFormatHeader:1201-1206`: `if (Main.tileFrameImportant[i])` —
    // the compiled static table, never the per-world mirror. A generated world
    // whose `boot_statics` table is sparse (c3210 / a20-117) must still write
    // the full compiled bitmap, or the reader decodes frame-less records as
    // frame-bearing ones (and vice versa).
    let count = TILE_COUNT;
    w.u16(count as u16);
    let mut byte = 0u8;
    let mut mask = 1u8;
    for kind in 0..count {
        if crate::tileobject::frame_important(kind as u16) {
            byte |= mask;
        }
        if mask == 128 {
            w.u8(byte);
            byte = 0;
            mask = 1;
        } else {
            mask <<= 1;
        }
    }
    if mask != 1 {
        w.u8(byte);
    }
}

/// The world-header head: name, seed text, generator version, GUID, world id,
/// the world bounds and dimensions (`WorldFile.cs:1238-1253`).
pub fn write_world_head(w: &mut Writer, world: &World) {
    w.cs_string(&world.name);
    // `Main.ActiveWorldFileData.SeedText` (`WorldFile.cs:1241`): the text is
    // written verbatim (`SetSeed` stores `_seedText` unchanged,
    // `WorldFileData.cs:384-388`) so a text seed (`getfixedboi`, `12345`)
    // round-trips through a re-save unchanged — including an empty text
    // (`SetSeedToEmpty` in `GetAllMetadata`'s pre-179 arm, `WorldFile.cs:223-227`;
    // `LoadHeader`'s `versionNumber >= 179` branch `:1982-1987` has no else arm and
    // never calls `SetSeedToEmpty`).
    // A world that never came from a `.wld` header has no text
    // (`seed_text_known == false`); its u64 seed's decimal form stands in.
    if world.seed_text_known {
        w.cs_string(&world.seed_text);
    } else {
        w.cs_string(&world.seed.to_string());
    }
    // `Main.ActiveWorldFileData.WorldGeneratorVersion` (`WorldFile.cs:1242`).
    w.u64(world.generator_version);
    // `Main.ActiveWorldFileData.UniqueId.ToByteArray()` (`WorldFile.cs:1243`).
    w.bytes(&world.unique_id);
    // `Main.ActiveWorldFileData.WorldId` (`WorldFile.cs:1244`).
    w.i32(world.world_id);
    // The world bounds (`WorldFile.cs:1245-1248`): the C# writes `(int)` casts
    // of `Main.leftWorld/rightWorld/topWorld/bottomWorld` and reads them back
    // as Int32 (`:1997-2000`), matching `w.i32`. A generated world has
    // no stored bounds — `WorldGen.setWorldSize` derives `right =
    // maxTilesX * 16` and `bottom = maxTilesY * 16` from the dims with
    // left/top `0` (`WorldGen.cs:6497-6503`), the same fallback.
    let [left, right, top, bottom] = world
        .bounds
        .unwrap_or([0, world.width * 16, 0, world.height * 16]);
    w.i32(left);
    w.i32(right);
    w.i32(top);
    w.i32(bottom);
    // Y before X in the file (`SaveWorldHeader:1249-1250`).
    w.i32(world.height);
    w.i32(world.width);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c3210 / a20-117: `SaveFileFormatHeader:1201-1206` tests
    /// `if (Main.tileFrameImportant[i])` — the compiled static table. The
    /// mutable per-world mirror is never consulted, so a sparse generated
    /// world's bitmap still matches `Main.tileFrameImportant`.
    #[test]
    fn c3210_write_bitmap_uses_the_compiled_table_not_the_world_mirror() {
        let mut world = World::new("H".into(), 1, 1);
        world.frame_important = vec![false; TILE_COUNT];
        world.frame_important[2] = true; // contradicts Main.tileFrameImportant[2]
        world.frame_important[3] = false; // contradicts Main.tileFrameImportant[3]
        let mut w = Writer::new();
        write_bitmap(&mut w, &world);
        let bytes = w.into_inner();
        assert_eq!(&bytes[0..2], &(TILE_COUNT as u16).to_le_bytes());
        // Main.cs:7920-7927: tileFrameImportant[3..5] and [10..15] are true,
        // kind 2 is not; byte 0 of the compiled bitmap is 0b0011_1000 = 56.
        assert_eq!(bytes[2], 56, "compiled bitmap byte 0");
        assert_eq!(bytes[2] & (1 << 2), 0, "kind 2 is not important in C#");
        assert_ne!(bytes[2] & (1 << 3), 0, "kind 3 is important in C#");
    }
}
