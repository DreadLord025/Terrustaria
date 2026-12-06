//! `.map` v326 persistence.
//!
//! Ports `MapHelper.InternalSaveMap` (`MapHelper.cs:3030-3322`) and
//! `MapHelper.LoadMapVersion2` (`:3749-4027`). The file is one contiguous stream:
//! an uncompressed header, the uncompressed option tables, then the row RLE body
//! wrapped in a raw deflate stream (`3124`, `3929`). `tr-core` owns every byte-
//! layout primitive; the deflate wrapping and file IO live in `tr-app`, which is
//! the only crate that depends on `flate2`.
//!
//! Not ported: the cloud save paths, `Main.statusText` progress text, the
//! persistent `MapFileMetadata` revision counter (a fresh metadata is written,
//! so the revision is always `1` and the output is deterministic), and the
//! in-place upgrade of pre-326/compressed maps. The read-side
//! `WorldFileData.MapFileName` lookup IS provided here (`map_file_name` /
//! `vanilla_map_paths`), but today's `.wld`/`.trwld` live sidecar is still the
//! per-world `<name>.map` next to the world file (`tr-app/src/persist.rs`).

use std::path::{Path, PathBuf};

use crate::binio::{Reader, Writer};
use crate::mapdata::{TILE_COUNT, WALL_COUNT};
use crate::world::World;

use super::colors::color_table;
use super::MapTile;

/// `MapHelper` map format version for 1.4.5 (`MapHelper.cs:3050`).
pub const MAP_FORMAT_VERSION: u32 = 326;

/// `WorldFileData.UseGuidAsMapName` (`WorldFileData.cs:95`): worlds whose
/// `WorldGeneratorVersion` is at least this name their `.map` after the
/// `UniqueId` instead of the numeric `WorldId`.
pub const GUID_MAP_NAME_MIN_VERSION: u64 = 777_389_080_577;

/// `Guid.ToString()` for the 16 raw `Guid.ToByteArray()` bytes the world
/// header stores (`WorldFile.cs:228` / `:1964` read them with
/// `new Guid(ReadBytes(16))`; `:1226` writes `ToByteArray()`).
///
/// .NET renders the first three fields big-endian while the stored bytes are
/// little-endian, so they are byte-swapped here; the trailing 8-byte node is
/// emitted verbatim (`WorldFileData.cs:101-106` feeds this through
/// `MapFileName`).
pub fn guid_string(bytes: &[u8; 16]) -> String {
    let data1 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let data2 = u16::from_le_bytes([bytes[4], bytes[5]]);
    let data3 = u16::from_le_bytes([bytes[6], bytes[7]]);
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        data1, data2, data3,
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

/// `WorldFileData.MapFileName` (`WorldFileData.cs:97-106`): `UniqueId` for
/// worlds at/after [`GUID_MAP_NAME_MIN_VERSION`], else the numeric `WorldId`.
pub fn map_file_name(world_id: i32, generator_version: u64, unique_id: &[u8; 16]) -> String {
    if generator_version >= GUID_MAP_NAME_MIN_VERSION {
        guid_string(unique_id)
    } else {
        world_id.to_string()
    }
}

/// `WorldMap.TryGetMapPath` (`WorldMap.cs:233-242`) as path candidates, in
/// priority order. The per-player folder is the `.plr` path minus its
/// extension (`playerFileData.Path.Substring(0, Length - 4)`); the GUID-name
/// worlds fall back to the older `<WorldId>.map` name when the GUID file is
/// absent. The caller decides existence (the C# `FileUtilities.Exists`
/// checks), so `tr-core` stays IO-free.
pub fn vanilla_map_paths(
    player_path: &Path,
    world_id: i32,
    generator_version: u64,
    unique_id: &[u8; 16],
) -> Vec<PathBuf> {
    let folder = player_path.with_extension("");
    let mut paths = Vec::with_capacity(2);
    if generator_version >= GUID_MAP_NAME_MIN_VERSION {
        paths.push(folder.join(format!("{}.map", guid_string(unique_id))));
        // `TryGetMapPath`'s second attempt (only used when the first is absent).
        paths.push(folder.join(format!("{world_id}.map")));
    } else {
        paths.push(folder.join(format!("{world_id}.map")));
    }
    paths
}

/// `FileMetadata.MAGIC_NUMBER` (`FileMetadata.cs:8`).
const FILE_METADATA_MAGIC: u64 = 0x0063_6967_6F6C_6572;
/// `(1u64 << 56)` mask for the low 6 bytes (`FileMetadata.cs:59`).
const FILE_METADATA_MAGIC_MASK: u64 = 0x00FF_FFFF_FFFF_FFFF;
/// `FileType.Map` (`FileMetadata.cs:24`).
const FILE_TYPE_MAP: u64 = 1;

/// Fixed prefix (`InternalSaveMap` 3050-3061).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapHeader {
    pub version: u32,
    /// The world's `WorldId` slot (`MapHelper.cs:3053` writes `Main.worldID`,
    /// `Main.cs:2786` = `ActiveWorldFileData.WorldId`), NOT the worldgen seed.
    pub world_id: i32,
    pub height: i32,
    pub width: i32,
    pub tile_count: i16,   // TileID.Count, written
    pub wall_count: i16,   // WallID.Count
    pub liquid_count: i16, // 4
    pub sky_count: i16,    // 256
    pub dirt_count: i16,   // 256
    pub rock_count: i16,   // 256
}

/// The whole uncompressed prefix (`LoadMapVersion2` 3749-3838).
#[derive(Clone, Debug)]
pub struct MapPrefix {
    pub header: MapHeader,
    pub world_name: String,
    pub tile_options: Vec<u8>, // `array3`: len == tile_count
    pub wall_options: Vec<u8>, // `array4`: len == wall_count
    pub body_offset: usize,    // where the deflate stream starts
}

/// `InternalSaveMap` 3050-3061 — version, `FileMetadata`, name, worldID, sizes, six i16.
pub fn write_map_header(world: &World) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(MAP_FORMAT_VERSION);
    // `Main.MapFileMetadata.IncrementAndWrite` from a fresh metadata (revision 1)
    // then `FileMetadata.Write`: magic|type, revision, favourite flag.
    w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_MAP << 56));
    w.u32(1);
    w.u64(0);
    w.cs_string(&world.name);
    // `MapHelper.cs:3053`: the header's worldID slot is `Main.worldID`
    // (`ActiveWorldFileData.WorldId`), not the worldgen seed (D4-1).
    w.i32(world.world_id);
    w.i32(world.height);
    w.i32(world.width);
    for count in [
        TILE_COUNT as i16,
        WALL_COUNT as i16,
        4,
        256,
        256,
        256,
    ] {
        w.i16(count);
    }
    w.into_inner()
}

/// `InternalSaveMap` 3062-3109: one LSB-first bitmap, flushed every 8 bits.
fn write_option_bitmap(out: &mut Vec<u8>, counts: &[u8]) {
    let mut bit: u8 = 1;
    let mut acc: u8 = 0;
    for &c in counts {
        if c != 1 {
            acc |= bit;
        }
        if bit == 128 {
            out.push(acc);
            acc = 0;
            bit = 1;
        } else {
            bit <<= 1;
        }
    }
    if bit != 1 {
        out.push(acc);
    }
}

/// `InternalSaveMap` 3062-3123 — option bitmaps + the non-default option counts.
pub fn write_option_tables() -> Vec<u8> {
    let table = color_table();
    let mut out = Vec::new();
    write_option_bitmap(&mut out, &table.tile_option_counts);
    write_option_bitmap(&mut out, &table.wall_option_counts);
    for &c in &table.tile_option_counts {
        if c != 1 {
            out.push(c);
        }
    }
    for &c in &table.wall_option_counts {
        if c != 1 {
            out.push(c);
        }
    }
    out
}

/// `InternalSaveMap` 3125-3318 — the per-row RLE body, before deflate.
///
/// The source stages bytes in a 16384-byte `array` flushed to the `DeflateStream`
/// once `num >= 4096`; since every flush is appended to the same stream the
/// concatenated bytes are identical to appending directly here.
pub fn encode_tiles(map: &[MapTile], width: usize, height: usize) -> Vec<u8> {
    let table = color_table();
    let mut out = Vec::new();
    for j in 0..height {
        let mut x = 0usize;
        while x < width {
            let map_tile = map[j * width + x];
            let mut b4 = 0u8;
            let b5 = 0u8; // `3138`: never assigned in the source
            let mut b6 = 0u8;
            let mut ty = 0u16;
            let mut run = 0usize;
            let mut flag = true; // write the type
            let mut flag2 = true; // write the light
            let mut run_start = 0usize;
            let mut run_end = 0usize;
            let category: u8;

            if map_tile.light <= 18 {
                // `3147-3162`: an unrevealed skip-run.
                flag2 = false;
                flag = false;
                category = 0;
                let mut n9 = x + 1;
                let mut remaining = width - x - 1;
                while remaining > 0 && map[j * width + n9].light <= 18 {
                    run += 1;
                    remaining -= 1;
                    n9 += 1;
                }
            } else {
                b6 = map_tile.color();
                ty = map_tile.ty;
                if ty < table.wall_position {
                    category = 1;
                    ty = ty.wrapping_sub(table.tile_position);
                } else if ty < table.liquid_position {
                    category = 2;
                    ty = ty.wrapping_sub(table.wall_position);
                } else if ty < table.sky_position {
                    let mut liquid = ty.wrapping_sub(table.liquid_position);
                    if liquid == 3 {
                        b4 |= 0x40; // shimmer rides the water category
                        liquid = 0;
                    }
                    category = 3 + liquid as u8;
                    flag = false;
                } else if ty < table.dirt_position {
                    category = 6;
                    flag2 = false;
                    flag = false;
                } else if ty < table.hell_position {
                    category = 7;
                    ty = if ty >= table.rock_position {
                        ty.wrapping_sub(table.rock_position)
                    } else {
                        ty.wrapping_sub(table.dirt_position)
                    };
                } else {
                    category = 6;
                    flag = false;
                }
                if map_tile.light == 255 {
                    flag2 = false;
                }
                if flag2 {
                    // `3208-3226`: light != 255 keeps `EqualsWithoutLight` runs.
                    run = 0;
                    let mut n9 = x + 1;
                    let mut remaining = width - x - 1;
                    run_start = n9;
                    while remaining > 0 {
                        if map_tile.equals_without_light(&map[j * width + n9]) {
                            remaining -= 1;
                            run += 1;
                            n9 += 1;
                            continue;
                        }
                        break;
                    }
                    // The decompiled `num6 = 0` default would leave the run end at 0
                    // when the run reaches the last column and drop the run's light
                    // bytes, but `LoadMapVersion2:4017-4023` unconditionally reads
                    // `num27` lights whenever `light != 255`. End the run at
                    // `run_start + run` (exactly the C# `num6` whenever a mismatch
                    // sets it) so the reader stays in sync.
                    run_end = run_start + run;
                } else {
                    // `3227-3238`: light == 255 keeps exact `Equals` runs.
                    run = 0;
                    let mut n9 = x + 1;
                    let mut remaining = width - x - 1;
                    while remaining > 0 && map_tile.equals_all(&map[j * width + n9]) {
                        remaining -= 1;
                        run += 1;
                        n9 += 1;
                    }
                }
            }

            if b6 > 0 {
                b4 |= b6 << 1;
            }
            if b5 != 0 {
                b4 |= 1;
            }
            let mut b3 = 0u8;
            if b4 != 0 {
                b3 |= 1; // bit0: a second header byte follows
            }
            b3 |= category << 1;
            if flag && ty > 255 {
                b3 |= 0x10; // bit4: 16-bit type
            }
            if flag2 {
                b3 |= 0x20; // bit5: a light byte follows
            }
            if run > 0 {
                b3 |= if run <= 255 { 0x40 } else { 0x80 };
            }
            out.push(b3);
            if b4 != 0 {
                out.push(b4);
            }
            if b5 != 0 {
                out.push(b5);
            }
            if flag {
                out.push(ty as u8);
                if ty > 255 {
                    out.push((ty >> 8) as u8);
                }
            }
            if flag2 {
                out.push(map_tile.light);
            }
            if run > 0 {
                out.push(run as u8);
                if run > 255 {
                    out.push((run >> 8) as u8);
                }
            }
            // `3302-3306`: the run tiles' own light values.
            for k in run_start..run_end {
                out.push(map[j * width + k].light);
            }
            x += run + 1;
        }
    }
    out
}

fn eof() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::UnexpectedEof,
        "truncated .map body",
    )
}

/// A cursor over the uncompressed prefix ([`Reader`]; `None` past the end).
///
/// `LoadMapVersion2` 3773-3810: one `count`-bit LSB-first bitmap.
fn read_option_bitmap(r: &mut Reader<'_>, count: usize) -> Option<Vec<bool>> {
    let mut set = vec![false; count];
    let mut b = 0u8;
    let mut bit = 128u8;
    for slot in set.iter_mut() {
        if bit == 128 {
            b = r.u8()?;
            bit = 1;
        } else {
            bit <<= 1;
        }
        if b & bit == bit {
            *slot = true;
        }
    }
    Some(set)
}

/// `LoadMapVersion2` 3811-3838: `array3`/`array4`, one count per set bitmap bit.
fn read_option_counts(r: &mut Reader<'_>, set: &[bool]) -> Option<Vec<u8>> {
    let mut options = Vec::with_capacity(set.len());
    for &is_set in set {
        options.push(if is_set { r.u8()? } else { 1 });
    }
    Some(options)
}

/// Reads the header + option tables. `Ok(None)` on a short / foreign / wrong-size
/// prefix (never panics).
pub fn read_map_prefix(bytes: &[u8]) -> std::io::Result<Option<MapPrefix>> {
    let mut r = Reader::new(bytes);
    let Some(version) = r.u32() else {
        return Ok(None);
    };
    if version != MAP_FORMAT_VERSION {
        return Ok(None);
    }
    let Some(metadata) = r.u64() else {
        return Ok(None);
    };
    if metadata & FILE_METADATA_MAGIC_MASK != FILE_METADATA_MAGIC {
        return Ok(None);
    }
    if (metadata >> 56) & 0xFF != FILE_TYPE_MAP {
        return Ok(None);
    }
    let Some(_revision) = r.u32() else {
        return Ok(None);
    };
    let Some(_favourite) = r.u64() else {
        return Ok(None);
    };
    let Some(world_name) = r.cs_string() else {
        return Ok(None);
    };
    let Some(world_id) = r.i32() else {
        return Ok(None);
    };
    let Some(height) = r.i32() else {
        return Ok(None);
    };
    let Some(width) = r.i32() else {
        return Ok(None);
    };
    let mut counts = [0i16; 6];
    for count in &mut counts {
        let Some(v) = r.i16() else {
            return Ok(None);
        };
        *count = v;
    }
    let [tile_count, wall_count, liquid_count, sky_count, dirt_count, rock_count] = counts;
    // Same-version files always carry 754/367/4/256/256/256. Reject any negative
    // count: `decode_tiles` sizes its offset tables from these, and a negative i16
    // cast to `usize` would panic in `vec![...]` with a capacity overflow.
    if counts.iter().any(|&c| c < 0) {
        return Ok(None);
    }
    if tile_count as usize != TILE_COUNT || wall_count as usize != WALL_COUNT {
        return Ok(None);
    }
    // `LoadMapVersion2` reads *both* bitmaps first, then both count lists.
    let Some(tile_set) = read_option_bitmap(&mut r, tile_count as usize) else {
        return Ok(None);
    };
    let Some(wall_set) = read_option_bitmap(&mut r, wall_count as usize) else {
        return Ok(None);
    };
    let Some(tile_options) = read_option_counts(&mut r, &tile_set) else {
        return Ok(None);
    };
    let Some(wall_options) = read_option_counts(&mut r, &wall_set) else {
        return Ok(None);
    };
    Ok(Some(MapPrefix {
        header: MapHeader {
            version,
            world_id,
            height,
            width,
            tile_count,
            wall_count,
            liquid_count,
            sky_count,
            dirt_count,
            rock_count,
        },
        world_name,
        tile_options,
        wall_options,
        body_offset: r.pos(),
    }))
}

/// `LoadMapVersion2` 3930-4025 — decodes the already-inflated body.
///
/// `world_surface` / `rock_layer` are `Main.worldSurface` / `Main.rockLayer`,
/// which the source reads as globals in the sky (`3999`) and dirt/rock (`4002`)
/// cases; they are passed in so `tr-core` stays engine-agnostic.
#[allow(clippy::too_many_arguments)]
pub fn decode_tiles(
    body: &[u8],
    header: &MapHeader,
    tile_options: &[u8],
    wall_options: &[u8],
    width: usize,
    height: usize,
    world_surface: f64,
    rock_layer: f64,
) -> std::io::Result<Vec<MapTile>> {
    let table = color_table();
    let n4 = header.tile_count as usize;
    let n5 = header.wall_count as usize;
    let n6 = header.liquid_count as usize;
    let n7 = header.sky_count as usize;
    let n8 = header.dirt_count as usize;
    let n9 = header.rock_count as usize;

    // `array5` remap (`3839-3928`): file index -> our `colorLookup` index.
    let num10: usize = tile_options.iter().map(|&c| c as usize).sum();
    let num11: usize = wall_options.iter().map(|&c| c as usize).sum();
    let mut array5 = vec![0u16; num10 + num11 + n6 + n7 + n8 + n9 + 2];
    let mut num12: u16 = 1;
    let mut num13: usize = 1;
    let num14 = num13 as u16; // tile region start
    for i in 0..TILE_COUNT {
        if i < n4 {
            let file_count = tile_options.get(i).copied().unwrap_or(0) as usize;
            let our_count = table.tile_option_counts[i] as usize;
            for j in 0..our_count {
                if j < file_count {
                    *array5.get_mut(num13).ok_or_else(eof)? = num12;
                    num13 += 1;
                }
                num12 += 1;
            }
        } else {
            num12 += table.tile_option_counts.get(i).copied().unwrap_or(0) as u16;
        }
    }
    let num17 = num13 as u16; // wall region start
    for i in 0..WALL_COUNT {
        if i < n5 {
            let file_count = wall_options.get(i).copied().unwrap_or(0) as usize;
            let our_count = table.wall_option_counts[i] as usize;
            for j in 0..our_count {
                if j < file_count {
                    *array5.get_mut(num13).ok_or_else(eof)? = num12;
                    num13 += 1;
                }
                num12 += 1;
            }
        } else {
            num12 += table.wall_option_counts.get(i).copied().unwrap_or(0) as u16;
        }
    }
    let num20 = num13 as u16; // liquid region start
    for i in 0..4 {
        if i < n6 {
            *array5.get_mut(num13).ok_or_else(eof)? = num12;
            num13 += 1;
        }
        num12 += 1;
    }
    let num21 = num13 as u16; // sky region start
    for i in 0..256 {
        if i < n7 {
            *array5.get_mut(num13).ok_or_else(eof)? = num12;
            num13 += 1;
        }
        num12 += 1;
    }
    let num22 = num13 as u16; // dirt region start
    for i in 0..256 {
        if i < n8 {
            *array5.get_mut(num13).ok_or_else(eof)? = num12;
            num13 += 1;
        }
        num12 += 1;
    }
    let num23 = num13 as u16; // rock region start
    for i in 0..256 {
        if i < n9 {
            *array5.get_mut(num13).ok_or_else(eof)? = num12;
            num13 += 1;
        }
        num12 += 1;
    }
    let num24 = num13 as u16; // hell position
    *array5.get_mut(num13).ok_or_else(eof)? = num12;

    let mut reader = Reader::new(body);
    let mut map = vec![MapTile::default(); width * height];
    for l in 0..height {
        let mut m = 0usize;
        // The C# `for (m = 0; m < maxTilesX; m++)`; run tiles advance `m` inside
        // the body and the loop increment adds the final `+ 1` (kept as a `while`).
        while m < width {
            let b3 = reader.u8().ok_or_else(eof)?;
            let mut b4 = 0u8;
            if b3 & 1 == 1 {
                b4 = reader.u8().ok_or_else(eof)?;
            }
            if b4 & 1 == 1 {
                // Legacy format carried a third header byte; never written by us.
                let _ = reader.u8().ok_or_else(eof)?;
            }
            let category = (b3 & 0x0E) >> 1;
            let has_type = matches!(category, 1 | 2 | 7);
            let mut ty: u16 = if has_type {
                if b3 & 0x10 != 0 {
                    reader.u16().ok_or_else(eof)?
                } else {
                    reader.u8().ok_or_else(eof)? as u16
                }
            } else {
                0
            };
            let light = if b3 & 0x20 != 0 {
                reader.u8().ok_or_else(eof)?
            } else {
                255
            };
            let run = match (b3 & 0xC0) >> 6 {
                0 => 0usize,
                1 => reader.u8().ok_or_else(eof)? as usize,
                _ => reader.u16().ok_or_else(eof)? as usize,
            };

            match category {
                0 => {
                    // `3977-3979`: light <= 18 skip-run, left unrevealed.
                    m += run + 1;
                    continue;
                }
                1 => ty += num14,
                2 => ty += num17,
                3 | 4 | 5 => {
                    let mut liquid = (category - 3) as u16;
                    if b4 & 0x40 == 0x40 {
                        liquid = 3;
                    }
                    ty = num20 + liquid;
                }
                6 => {
                    if (l as f64) < world_surface {
                        // `CalcSkyGradient` (`2078-2081`), with the file's counts.
                        let gradient = ((n7.saturating_sub(1)) as f64
                            * (l as f64 / world_surface))
                            as u8 as u16;
                        ty = num21 + gradient;
                    } else {
                        ty = num24;
                    }
                }
                7 => {
                    ty += if (l as f64) < rock_layer { num22 } else { num23 };
                }
                _ => {}
            }

            let tile = MapTile::create(
                *array5.get(ty as usize).ok_or_else(eof)?,
                light,
                (b4 >> 1) & 0x1F,
            );
            *map.get_mut(l * width + m).ok_or_else(eof)? = tile;
            if light == 255 {
                // `4007-4016`: a 255-light run repeats the same tile.
                let mut remaining = run;
                while remaining > 0 {
                    m += 1;
                    *map.get_mut(l * width + m).ok_or_else(eof)? = tile;
                    remaining -= 1;
                }
            } else {
                // `4017-4023`: an `EqualsWithoutLight` run reads each light.
                let mut remaining = run;
                while remaining > 0 {
                    m += 1;
                    let run_tile = tile.with_light(reader.u8().ok_or_else(eof)?);
                    *map.get_mut(l * width + m).ok_or_else(eof)? = run_tile;
                    remaining -= 1;
                }
            }
            m += 1; // the `for` increment
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Task 4: `.map` save/load ----

    fn map_test_world() -> World {
        let mut w = World::new("Terrustaria".into(), 40, 40);
        // D4-1: the `.map` header's worldID slot is the separate `WorldId`,
        // not the worldgen `seed`; set both so the header test can prove the
        // right one is written.
        w.seed = 0x1234_5678_9abc_def0;
        w.world_id = 0x1234_5678;
        w.world_surface = 10.0;
        w.rock_layer = 18.0;
        w
    }

    fn map_test_header(world: &World) -> MapHeader {
        MapHeader {
            version: MAP_FORMAT_VERSION,
            world_id: world.world_id,
            height: world.height,
            width: world.width,
            tile_count: TILE_COUNT as i16,
            wall_count: WALL_COUNT as i16,
            liquid_count: 4,
            sky_count: 256,
            dirt_count: 256,
            rock_count: 256,
        }
    }

    /// The per-entry option counts a file we wrote carries (`array3`/`array4`).
    fn map_test_options() -> (Vec<u8>, Vec<u8>) {
        let t = color_table();
        (t.tile_option_counts.clone(), t.wall_option_counts.clone())
    }

    fn put(map: &mut [MapTile], width: usize, x: usize, y: usize, tile: MapTile) {
        map[y * width + x] = tile;
    }

    /// A 40x40 map exercising every RLE branch: a `Light <= 18` skip-run (default
    /// tiles), a `Light == 255` run, an equal type+colour run with differing light,
    /// a type offset `> 255`, a painted tile, and the wall/liquid regions.
    fn map_test_tiles(width: usize, height: usize) -> Vec<MapTile> {
        let t = color_table();
        let mut map = vec![MapTile::default(); width * height];
        // x0..x3 stay `default` (light 0 <= 18): one skip-run.
        for x in 4..=6 {
            put(&mut map, width, x, 0, MapTile::create(t.tile_position + 2, 255, 0));
        }
        for (x, light) in [(7usize, 30u8), (8, 60), (9, 90)] {
            put(&mut map, width, x, 0, MapTile::create(t.tile_position + 3, light, 0));
        }
        put(&mut map, width, 10, 0, MapTile::create(t.tile_position + 4, 100, 7));
        put(&mut map, width, 11, 0, MapTile::create(t.tile_position + 300, 255, 0));
        put(&mut map, width, 12, 0, MapTile::create(t.wall_position, 200, 0));
        put(&mut map, width, 13, 0, MapTile::create(t.liquid_position, 200, 0));
        put(&mut map, width, 14, 0, MapTile::create(t.liquid_position + 3, 200, 0));
        map
    }

    /// `WorldFileData.cs:95-106` + `WorldFile.cs:228`: the bytes are a
    /// `Guid.ToByteArray()` and the name is `Guid.ToString()`, so the first
    /// three fields render big-endian while the node renders verbatim (D4-A2).
    #[test]
    fn guid_map_name_matches_dotnet_guid_to_string() {
        let bytes = [
            0x78, 0x56, 0x34, 0x12, 0xbc, 0x9a, 0xf0, 0xde, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
            0x77, 0x88,
        ];
        assert_eq!(guid_string(&bytes), "12345678-9abc-def0-1122-334455667788");
        assert_eq!(
            map_file_name(0, GUID_MAP_NAME_MIN_VERSION, &bytes),
            "12345678-9abc-def0-1122-334455667788"
        );
    }

    /// `WorldMap.TryGetMapPath` (`WorldMap.cs:233-242`): the map lives in the
    /// per-player folder named after the `.plr` stem, `<MapFileName>.map`, with
    /// the `<WorldId>.map` fallback only for the GUID-named worlds (D4-A2).
    #[test]
    fn vanilla_map_paths_follow_the_csharp_name_rules() {
        let player = Path::new("Players/Alice.plr");
        let old = vanilla_map_paths(player, 1234, 0, &[0u8; 16]);
        assert_eq!(old, vec![PathBuf::from("Players/Alice/1234.map")]);

        let new = vanilla_map_paths(player, 42, GUID_MAP_NAME_MIN_VERSION, &[0u8; 16]);
        assert_eq!(
            new,
            vec![
                PathBuf::from("Players/Alice/00000000-0000-0000-0000-000000000000.map"),
                PathBuf::from("Players/Alice/42.map"),
            ]
        );
    }

    #[test]
    fn body_round_trips() {
        let world = map_test_world();
        let (w, h) = (40usize, 40usize);
        let original = map_test_tiles(w, h);
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        let body = encode_tiles(&original, w, h);
        let decoded = decode_tiles(
            &body,
            &header,
            &tile_options,
            &wall_options,
            w,
            h,
            world.world_surface,
            world.rock_layer,
        )
        .expect("body must decode");
        assert_eq!(decoded.len(), original.len());
        for (i, (a, b)) in original.iter().zip(decoded.iter()).enumerate() {
            assert_eq!(a.ty, b.ty, "ty at {i}");
            assert_eq!(a.light, b.light, "light at {i}");
            assert_eq!(a.color(), b.color(), "color at {i}");
            assert_eq!(a.is_changed(), b.is_changed(), "changed at {i}");
        }
        // Light <= 18 tiles are never saved: the skip-run decodes to `default`.
        assert_eq!(decoded[0], MapTile::default());
        assert_eq!(decoded[2], MapTile::default());
    }

    #[test]
    fn variable_light_run_flush_to_row_end_round_trips() {
        let world = map_test_world();
        let (w, h) = (6usize, 1usize);
        let t = color_table();
        // A width-6 row that is one type+colour with distinct lights in 19..=254,
        // so the `EqualsWithoutLight` run ends exactly on the last column (the
        // row-end case where the decompiled `num6` stays 0).
        let mut map = vec![MapTile::default(); w * h];
        for (x, light) in [(0usize, 20u8), (1, 30), (2, 40), (3, 50), (4, 60), (5, 70)] {
            put(&mut map, w, x, 0, MapTile::create(t.tile_position + 5, light, 0));
        }
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        let body = encode_tiles(&map, w, h);
        let decoded = decode_tiles(
            &body,
            &header,
            &tile_options,
            &wall_options,
            w,
            h,
            world.world_surface,
            world.rock_layer,
        )
        .expect("a row-end variable-light run must round-trip");
        assert_eq!(decoded, map);
    }

    #[test]
    fn background_categories_round_trip() {
        let world = map_test_world(); // world_surface 10, rock_layer 18
        let (w, h) = (40usize, 40usize);
        let t = color_table();
        let mut map = vec![MapTile::default(); w * h];
        let sky = t.sky_position + (255.0 * (2.0 / world.world_surface)) as u8 as u16;
        put(&mut map, w, 5, 2, MapTile::create(sky, 255, 0));
        put(&mut map, w, 5, 12, MapTile::create(t.dirt_position + 40, 255, 0));
        put(&mut map, w, 5, 25, MapTile::create(t.rock_position + 40, 255, 0));
        put(&mut map, w, 5, 30, MapTile::create(t.hell_position, 255, 0));

        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        let body = encode_tiles(&map, w, h);
        let decoded = decode_tiles(
            &body,
            &header,
            &tile_options,
            &wall_options,
            w,
            h,
            world.world_surface,
            world.rock_layer,
        )
        .expect("body must decode");
        assert_eq!(decoded[2 * w + 5].ty, sky, "sky row");
        assert_eq!(decoded[12 * w + 5].ty, t.dirt_position + 40, "dirt row");
        assert_eq!(decoded[25 * w + 5].ty, t.rock_position + 40, "rock row");
        assert_eq!(decoded[30 * w + 5].ty, t.hell_position, "hell row");
    }

    #[test]
    fn header_is_version_326_and_world_size() {
        let world = map_test_world();
        let mut bytes = write_map_header(&world);
        bytes.extend_from_slice(&write_option_tables());
        let prefix = read_map_prefix(&bytes)
            .expect("read must not error")
            .expect("prefix must parse");
        assert_eq!(prefix.header.version, 326);
        assert_eq!(prefix.header.world_id, world.world_id);
        assert_ne!(
            prefix.header.world_id,
            world.seed as i32,
            "the worldID slot is not the truncated seed (D4-1)"
        );
        assert_eq!(prefix.header.width, world.width);
        assert_eq!(prefix.header.height, world.height);
        assert_eq!(prefix.world_name, "Terrustaria");
        // The tables are the whole prefix, so the body starts right after them.
        assert_eq!(prefix.body_offset, bytes.len());
        assert_eq!(prefix.tile_options, color_table().tile_option_counts);
        // A fresh metadata revision is always 1, so the header is deterministic.
        assert_eq!(write_map_header(&world), write_map_header(&world));
    }

    #[test]
    fn foreign_version_is_rejected() {
        let world = map_test_world();
        let mut bytes = write_map_header(&world);
        bytes.extend_from_slice(&write_option_tables());
        bytes[0..4].copy_from_slice(&999u32.to_le_bytes());
        assert!(read_map_prefix(&bytes).expect("no error").is_none());
    }

    #[test]
    fn negative_table_count_is_rejected() {
        let world = map_test_world();
        let mut bytes = write_map_header(&world);
        bytes.extend_from_slice(&write_option_tables());
        // `sky_count` is the 4th of the six i16 counts. Its offset is the fixed
        // header layout: version(4) + FileMetadata(8) + revision(4) + favourite(8)
        // + name (7-bit length byte + ASCII) + seed(4) + height(4) + width(4), then
        // the counts. Patch it to -1; a negative i16 cast to `usize` would size
        // `decode_tiles`' `array5` from a huge value and panic on capacity overflow.
        let name_field = 1 + world.name.len();
        let sky_off = 4 + 8 + 4 + 8 + name_field + 4 + 4 + 4 + 3 * 2;
        bytes[sky_off..sky_off + 2].copy_from_slice(&(-1i16).to_le_bytes());

        let parsed = read_map_prefix(&bytes).expect("read must not error");
        assert!(parsed.is_none(), "a negative table count must be rejected");

        // The unpatched prefix still parses, so the test targets the count only.
        let mut ok = write_map_header(&world);
        ok.extend_from_slice(&write_option_tables());
        assert!(read_map_prefix(&ok).expect("no error").is_some());
    }

    #[test]
    fn truncated_prefix_is_rejected() {
        let short = vec![0u8; 39];
        assert!(read_map_prefix(&short).expect("no error").is_none());
    }

    #[test]
    fn truncated_body_is_rejected() {
        let world = map_test_world();
        let (w, h) = (40usize, 40usize);
        let original = map_test_tiles(w, h);
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        let mut body = encode_tiles(&original, w, h);
        body.truncate(body.len() / 2);
        let result = decode_tiles(
            &body,
            &header,
            &tile_options,
            &wall_options,
            w,
            h,
            world.world_surface,
            world.rock_layer,
        );
        assert!(result.is_err(), "a cut body must be rejected");
    }

    #[test]
    #[ignore]
    fn loads_a_real_vanilla_map() {
        // Manual verification: set `TR_VANILLA_MAP` to a vanilla `.map`. `tr-core`
        // can only check the uncompressed prefix (the body is deflate-wrapped and
        // `flate2` is deliberately not a `tr-core` dependency); the full decode is
        // the `#[ignore] loads_a_real_vanilla_map` test in `tr-app`, which counts
        // the revealed tiles.
        let Ok(path) = std::env::var("TR_VANILLA_MAP") else {
            return;
        };
        let bytes = std::fs::read(path).expect("read map");
        let prefix = read_map_prefix(&bytes)
            .expect("no error")
            .expect("vanilla prefix must parse");
        assert_eq!(prefix.header.version, MAP_FORMAT_VERSION);
        assert!(
            prefix.body_offset < bytes.len(),
            "vanilla map has an empty body"
        );
    }
}
