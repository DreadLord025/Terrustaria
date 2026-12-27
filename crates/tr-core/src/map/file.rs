//! `.map` v329 persistence.
//!
//! Ports `MapHelper.InternalSaveMap` (`MapHelper.cs:3054-3356`) and
//! `MapHelper.LoadMapVersion2` (`:3784-4064`). The file is one contiguous stream:
//! an uncompressed header, the uncompressed option tables, then the row RLE body
//! wrapped in a raw deflate stream (`3153`, `3966`). `tr-core` owns every byte-
//! layout primitive; the deflate wrapping and file IO live in `tr-app`, which is
//! the only crate that depends on `flate2`.
//!
//! The legacy read paths are ported here too: `LoadMapVersion1` (pre-92
//! per-column run body, [`decode_tiles_v1`]) and `LoadMapVersionCompressed`
//! (the 64×64 zlib-chunk body, [`decode_tiles_compressed`]); the app side owns
//! the zlib wrapping. The `MapFileMetadata` revision is read back by
//! [`read_map_metadata`] so each save writes `old + 1` (D4-3). Not ported: the
//! cloud save paths and `Main.statusText` progress text. The read-side
//! `WorldFileData.MapFileName` lookup is provided here (`map_file_name` /
//! `vanilla_map_paths`) and now drives the per-player save/load paths.

use std::path::{Path, PathBuf};

use crate::binio::{Reader, Writer};
use crate::mapdata::{TILE_COUNT, WALL_COUNT};
use crate::world::World;

use super::colors::color_table;
use super::MapTile;

/// The `.map` release this port writes and the highest release it accepts
/// (`MapHelper.cs:3078`: `binaryWriter.Write(329)`; `WorldMap.cs:196-197`:
/// `num &= -32769; if (num <= 329)`).
pub const MAP_FORMAT_VERSION: u32 = 329;

/// `WorldFileData.UseGuidAsMapName` (`WorldFileData.cs:105`): worlds whose
/// `WorldGeneratorVersion` is at least this name their `.map` after the
/// `UniqueId` instead of the numeric `WorldId`.
pub const GUID_MAP_NAME_MIN_VERSION: u64 = 777_389_080_577;

/// `Guid.ToString()` for the 16 raw `Guid.ToByteArray()` bytes the world
/// header stores (`WorldFile.cs:230` / `:1990` read them with
/// `new Guid(ReadBytes(16))`; `:1243` writes `ToByteArray()`).
///
/// .NET renders the first three fields big-endian while the stored bytes are
/// little-endian, so they are byte-swapped here; the trailing 8-byte node is
/// emitted verbatim (`WorldFileData.cs:107-117` feeds this through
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

/// `WorldFileData.MapFileName` (`WorldFileData.cs:107-117`): `UniqueId` for
/// worlds at/after [`GUID_MAP_NAME_MIN_VERSION`], else the numeric `WorldId`.
pub fn map_file_name(world_id: i32, generator_version: u64, unique_id: &[u8; 16]) -> String {
    if generator_version >= GUID_MAP_NAME_MIN_VERSION {
        guid_string(unique_id)
    } else {
        world_id.to_string()
    }
}

/// `WorldMap.TryGetMapPath` (`WorldMap.cs:234-243`) as path candidates, in
/// priority order. The per-player folder is the `.plr` path minus its final
/// four characters (`WorldMap.cs:236`: `playerFileData.Path.Substring(0,
/// playerFileData.Path.Length - 4)`, the same blind slice as `MapHelper.cs:3059`)
/// — NOT an extension strip. The GUID-name worlds fall back to the older
/// `<WorldId>.map` name when the GUID file is absent. The caller decides
/// existence (the C# `FileUtilities.Exists` checks), so `tr-core` stays IO-free.
pub fn vanilla_map_paths(
    player_path: &Path,
    world_id: i32,
    generator_version: u64,
    unique_id: &[u8; 16],
) -> Vec<PathBuf> {
    // `WorldMap.cs:236`: strip the last 4 characters, whatever they are. A
    // path shorter than 4 characters (never a `.plr` path) is kept whole
    // instead of throwing `ArgumentOutOfRangeException` like `Substring`.
    let folder = {
        let raw = player_path.to_string_lossy();
        let keep = raw.chars().count().saturating_sub(4);
        PathBuf::from(raw.chars().take(keep).collect::<String>())
    };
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

/// `WorldMap.Load`'s compressed-format bit (`WorldMap.cs:194`).
pub const MAP_VERSION_COMPRESSED_FLAG: u32 = 0x8000;
/// The release mask (`WorldMap.cs:195`'s `num &= -32769`).
pub const MAP_VERSION_RELEASE_MASK: u32 = !MAP_VERSION_COMPRESSED_FLAG;
/// The first release whose map file carries `FileMetadata`
/// (`MapHelper.cs:3382-3389`, `:3788-3795`).
pub const MAP_METADATA_MIN_RELEASE: u32 = 135;

/// `FileMetadata.MAGIC_NUMBER` (`FileMetadata.cs:8`).
const FILE_METADATA_MAGIC: u64 = 0x0063_6967_6F6C_6572;
/// `(1u64 << 56)` mask for the low 7 bytes (56 bits, `FileMetadata.cs:59`).
const FILE_METADATA_MAGIC_MASK: u64 = 0x00FF_FFFF_FFFF_FFFF;
/// `FileType.Map` (`FileMetadata.cs:24`).
const FILE_TYPE_MAP: u64 = 1;

/// Fixed prefix (`InternalSaveMap` 3078-3089).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapHeader {
    pub version: u32,
    /// The world's `WorldId` slot (`MapHelper.cs:3081` writes `Main.worldID`,
    /// `Main.cs:2996` = `ActiveWorldFileData.WorldId`), NOT the worldgen seed.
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

/// The whole uncompressed prefix (`LoadMapVersion2` 3784-3875 /
/// `LoadMapVersionCompressed` 3380-3472). Same field layout for both; the
/// decompression differs (one deflate stream vs one zlib chunk per 64×64).
#[derive(Clone, Debug)]
pub struct MapPrefix {
    pub header: MapHeader,
    /// The file's release, `raw & !0x8000` (`WorldMap.cs:193-196`).
    pub release: u32,
    /// `raw & 0x8000` (`WorldMap.cs:194`): the chunked zlib format.
    pub compressed: bool,
    /// `FileMetadata.Revision` (`FileMetadata.cs:79`); `0` for a pre-135 file.
    pub revision: u32,
    /// `FileMetadata.IsFavorite` (`FileMetadata.cs:81`); `false` for pre-135.
    pub favourite: bool,
    pub world_name: String,
    pub tile_options: Vec<u8>, // `array3`: len == tile_count
    pub wall_options: Vec<u8>, // `array4`: len == wall_count
    /// Where the body starts (the deflate stream or the first chunk length).
    pub body_offset: usize,
}

/// `InternalSaveMap` 3078-3089 — version, `FileMetadata`, name, worldID, sizes, six i16.
/// The default writer emits a fresh metadata (`revision = 1`, not favourite),
/// matching the old deterministic-header contract; `save_map_file` uses
/// [`write_map_header_with_metadata`] so the loaded revision increments (D4-3).
pub fn write_map_header(world: &World) -> Vec<u8> {
    write_map_header_with_metadata(world, 1, false)
}

/// [`write_map_header`] with the C# `Main.MapFileMetadata` fields:
/// `MapHelper.cs:3079` `IncrementAndWrite` writes the old revision + 1 and the
/// favourite bit (`FileMetadata.cs:22-33`).
pub fn write_map_header_with_metadata(world: &World, revision: u32, favourite: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(MAP_FORMAT_VERSION);
    // `Main.MapFileMetadata.IncrementAndWrite` then `FileMetadata.Write`:
    // magic|type, revision, favourite flag.
    w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_MAP << 56));
    w.u32(revision);
    w.u64(u64::from(favourite));
    w.cs_string(&world.name);
    // `MapHelper.cs:3081`: the header's worldID slot is `Main.worldID`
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

/// Reads `FileMetadata`'s `Revision`/`IsFavorite` from an existing `.map`
/// (`MapHelper.cs:3079` writes `old + 1`; D4-3). `None` for a short/foreign
/// header; `(0, false)` for a pre-135 file that carried no metadata
/// (`FromCurrentSettings`, `MapHelper.cs:3388`).
pub fn read_map_metadata(bytes: &[u8]) -> Option<(u32, bool)> {
    let mut r = Reader::new(bytes);
    let raw = r.u32()?;
    let release = raw & MAP_VERSION_RELEASE_MASK;
    if release > MAP_FORMAT_VERSION {
        return None;
    }
    if release < MAP_METADATA_MIN_RELEASE {
        return Some((0, false));
    }
    let metadata = r.u64()?;
    if metadata & FILE_METADATA_MAGIC_MASK != FILE_METADATA_MAGIC {
        return None;
    }
    if (metadata >> 56) & 0xFF != FILE_TYPE_MAP {
        return None;
    }
    let revision = r.u32()?;
    let favourite = r.u64()?;
    Some((revision, favourite & 1 == 1))
}

/// `InternalSaveMap` 3090-3137: one LSB-first bitmap, flushed every 8 bits.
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

/// `InternalSaveMap` 3138-3152 — option bitmaps + the non-default option counts.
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

/// `InternalSaveMap` 3153-3346 — the per-row RLE body, before deflate.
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
            let b5 = 0u8; // `3166`: never assigned in the source
            let mut b6 = 0u8;
            let mut ty = 0u16;
            let mut run = 0usize;
            let mut flag = true; // write the type
            let mut flag2 = true; // write the light
            let mut run_start = 0usize;
            let mut run_end = 0usize;
            let category: u8;

            if map_tile.light <= 18 {
                // `3175-3190`: an unrevealed skip-run.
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
                    // `3236-3254`: light != 255 keeps `EqualsWithoutLight` runs.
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
                    // Documented deviation (c3098): the C# writer starts with
                    // `num6 = 0` (`MapHelper.cs:3171`) and sets it only on a
                    // mismatch (`:3241`/`:3251`), so when an
                    // `EqualsWithoutLight` run reaches the last column the
                    // `for (k = num5; k < num6; k++)` light flush (`:3330-3334`)
                    // writes NOTHING — yet the C# reader unconditionally reads
                    // one light byte per run tile (`:4054-4060`). Emitting no
                    // lights here would desync our C#-faithful reader on the
                    // very next row (and break save->load round trips; the
                    // frozen S1_L5 fixture pins the compensating bytes). End the
                    // run at `run_start + run` (exactly the C# `num6` whenever a
                    // mismatch sets it) so the reader stays in sync.
                    run_end = run_start + run;
                } else {
                    // `3255-3266`: light == 255 keeps exact `Equals` runs.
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
            // `3330-3334`: the run tiles' own light values (including the
            // row-end run — the compensating deviation documented above).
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
/// `LoadMapVersion2` 3810-3847: one `count`-bit LSB-first bitmap.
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

/// `LoadMapVersion2` 3848-3875: `array3`/`array4`, one count per set bitmap bit.
fn read_option_counts(r: &mut Reader<'_>, set: &[bool]) -> Option<Vec<u8>> {
    let mut options = Vec::with_capacity(set.len());
    for &is_set in set {
        options.push(if is_set { r.u8()? } else { 1 });
    }
    Some(options)
}

/// Reads the header + option tables for `LoadMapVersion2`/`Compressed`.
/// `Ok(None)` on a short / foreign / wrong-size prefix (never panics).
///
/// `WorldMap.cs:193-208` masks the compressed bit, accepts `release <= 329`,
/// and dispatches `<= 91` to the legacy Version1 body (which has no metadata
/// or option tables — see [`decode_tiles_v1`]); this prefix parser is for the
/// `>= 92` non-compressed and all compressed shapes.
pub fn read_map_prefix(bytes: &[u8]) -> std::io::Result<Option<MapPrefix>> {
    let mut r = Reader::new(bytes);
    let Some(raw) = r.u32() else {
        return Ok(None);
    };
    let compressed = raw & MAP_VERSION_COMPRESSED_FLAG != 0;
    let release = raw & MAP_VERSION_RELEASE_MASK;
    // `WorldMap.cs:194-197` compares the release as a SIGNED `int`
    // (`num &= -32769; if (num <= 329)`): a word with bit 31 set is negative
    // and passes the gate (it reaches a loader; only a positive release > 329
    // is the silent-ignore arm).
    if (release as i32) > MAP_FORMAT_VERSION as i32 {
        return Ok(None);
    }
    // C# `WorldMap.cs:194-201` dispatches on the compressed bit FIRST, so a
    // compressed file whose release word is 0 still loads (its metadata is the
    // synthesized pre-135 `(0, false)`); only the uncompressed legacy <= 91
    // shape is routed away here (signed compare, like the C# `num <= 91`).
    if !compressed && (release as i32) <= 91 {
        return Ok(None);
    }
    let mut revision = 0u32;
    let mut favourite = false;
    if (release as i32) >= MAP_METADATA_MIN_RELEASE as i32 {
        // `MapHelper.cs:3382-3389`/`:3788-3795`: below 135 the metadata is
        // synthesized (`FromCurrentSettings`), not read from the file.
        let Some(metadata) = r.u64() else {
            return Ok(None);
        };
        if metadata & FILE_METADATA_MAGIC_MASK != FILE_METADATA_MAGIC {
            return Ok(None);
        }
        if (metadata >> 56) & 0xFF != FILE_TYPE_MAP {
            return Ok(None);
        }
        let Some(rev) = r.u32() else {
            return Ok(None);
        };
        let Some(fav) = r.u64() else {
            return Ok(None);
        };
        revision = rev;
        favourite = fav & 1 == 1;
    }
    let Some(world_name) = r.cs_string_lossy() else {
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
    // Reject any negative count: `decode_tiles` sizes its offset tables from
    // these, and a negative i16 cast to `usize` would panic in `vec![...]` with
    // a capacity overflow. Older releases legitimately carry SMALLER tile/wall
    // counts (`MapHelper.cs:3881` loops `for (i = 0; i < TileID.Count; i++)`
    // with an `i < num4` guard), so an exact-current-count requirement would
    // reject every pre-1.4.5 map — accept 0..=current (D4-2).
    if counts.iter().any(|&c| c < 0) {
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
            version: release,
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
        release,
        compressed,
        revision,
        favourite,
        world_name,
        tile_options,
        wall_options,
        body_offset: r.pos(),
    }))
}

/// The `array5` remap (`LoadMapVersion2:3876-3965`,
/// `LoadMapVersionCompressed:3473-3559`): file index -> our `colorLookup`
/// index, plus the region starts the body decoder adds. Shared by the raw
/// Version2 body and the compressed chunk decoder so the two cannot drift.
struct MapRemap {
    array: Vec<u16>,
    tile_start: u16,
    wall_start: u16,
    liquid_start: u16,
    sky_start: u16,
    dirt_start: u16,
    rock_start: u16,
    hell: u16,
    /// `LoadMapVersionCompressed:3556`: `bool flag = num13 != num12`. Only the
    /// compressed body gates its remap on this; Version2 always remaps.
    differs: bool,
}

fn build_map_remap(
    header: &MapHeader,
    tile_options: &[u8],
    wall_options: &[u8],
) -> std::io::Result<MapRemap> {
    let table = color_table();
    let n4 = header.tile_count as usize;
    let n5 = header.wall_count as usize;
    let n6 = header.liquid_count as usize;
    let n7 = header.sky_count as usize;
    let n8 = header.dirt_count as usize;
    let n9 = header.rock_count as usize;

    // C# accumulates both option-count sums into a `ushort` (`num10`/`num11`,
    // `MapHelper.cs:3446-3457`/`:3460-3471`, unchecked), so a corrupt header
    // whose option bytes sum past 65535 wraps mod 65536 before sizing `array7`
    // (`:3473`); the fill loops then run past the end (`IndexOutOfRange`). Mirror
    // the wrapping so the remap size and rejection match C#.
    let num10: u16 = tile_options
        .iter()
        .fold(0u16, |acc, &c| acc.wrapping_add(c as u16));
    let num11: u16 = wall_options
        .iter()
        .fold(0u16, |acc, &c| acc.wrapping_add(c as u16));
    let mut array5 = vec![0u16; num10 as usize + num11 as usize + n6 + n7 + n8 + n9 + 2];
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
    // `3484-3556`: after the hell slot, `bool flag = num13 != num12` (both are
    // `ushort` counters in the C#).
    let differs = num13 as u16 != num12;
    Ok(MapRemap {
        array: array5,
        tile_start: num14,
        wall_start: num17,
        liquid_start: num20,
        sky_start: num21,
        dirt_start: num22,
        rock_start: num23,
        hell: num24,
        differs,
    })
}

/// `LoadMapVersion2` 3967-4064 — decodes the already-inflated body.
///
/// `world_surface` / `rock_layer` are `Main.worldSurface` / `Main.rockLayer`,
/// which the source reads as globals in the sky (`4036`) and dirt/rock (`4039`)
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
    let remap = build_map_remap(header, tile_options, wall_options)?;

    let mut reader = Reader::new(body);
    let mut map = vec![MapTile::default(); width * height];
    for l in 0..height {
        let mut m = 0i32;
        let width_i32 = width as i32;
        // The C# `for (m = 0; m < maxTilesX; m++)`; run tiles advance `m` inside
        // the body and the loop increment adds the final `+ 1` (kept as a
        // `while`). `m` stays SIGNED because the category-0 arm adds the signed
        // `i16` run verbatim (`4015`: `m += num27`), rewinding on a negative run.
        while m < width_i32 {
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
            // `4005-4011`: `(byte)((b3 & 0xC0) >> 6)` switch — value 3 is the
            // `_ => 0` arm (reads no bytes), and value 2 is a *signed*
            // `ReadInt16`. Category 0 adds it signed (`4015`); the run-repeat
            // loops below test `num27 > 0`, so they repeat nothing when negative.
            let run_raw: i32 = match (b3 & 0xC0) >> 6 {
                0 => 0,
                1 => i32::from(reader.u8().ok_or_else(eof)?),
                2 => i32::from(reader.i16().ok_or_else(eof)?),
                _ => 0,
            };
            let run = run_raw.max(0) as usize;

            match category {
                0 => {
                    // `4014-4016`: light <= 18 skip-run, left unrevealed.
                    // C# `m += num27; continue;` then the `for` increment adds
                    // the final `+ 1`; a negative run moves `m` backwards (and
                    // `-1` re-processes the same column).
                    m = m.wrapping_add(run_raw).wrapping_add(1);
                    continue;
                }
                // `4018`/`:4021`: the C# `num26` is a `ushort` and these `+=`
                // wrap silently; a corrupt type word only fails later at
                // `array5[num26]` (an `IndexOutOfRange` the app turns into
                // `.bad` + `Clear`), never with an arithmetic-overflow panic.
                1 => ty = ty.wrapping_add(remap.tile_start),
                2 => ty = ty.wrapping_add(remap.wall_start),
                3 | 4 | 5 => {
                    let mut liquid = (category - 3) as u16;
                    if b4 & 0x40 == 0x40 {
                        liquid = 3;
                    }
                    ty = remap.liquid_start + liquid;
                }
                6 => {
                    if (l as f64) < world_surface {
                        // `CalcSkyGradient` (`2079-2083`): `int num = (byte)((maxSkyGradients - 1)
                        // * ((double)j / worldSurface))` truncates the double to `int` and keeps its
                        // low byte (wrap mod 256, not saturation), then `(ushort)(skyPosition + num)`.
                        let n7 = header.sky_count as i32;
                        let raw = ((n7 - 1) as f64 * (l as f64 / world_surface)) as i32;
                        let gradient = (raw as u8) as u16;
                        ty = remap.sky_start.wrapping_add(gradient);
                    } else {
                        ty = remap.hell;
                    }
                }
                7 => {
                    // `4039`: the same unchecked `ushort` addition as `4018`.
                    ty = ty.wrapping_add(if (l as f64) < rock_layer {
                        remap.dirt_start
                    } else {
                        remap.rock_start
                    });
                }
                _ => {}
            }

            let tile = MapTile::create(
                *remap.array.get(ty as usize).ok_or_else(eof)?,
                light,
                (b4 >> 1) & 0x1F,
            );
            // `4043`: `Main.Map.SetTile(m, l, ...)` — a rewound negative `m`
            // indexes the rectangular array out of range in C# (`IndexOutOfRange`
            // -> the app's `.bad` + `Clear`), so reject it here.
            let col = usize::try_from(m).map_err(|_| eof())?;
            *map.get_mut(l * width + col).ok_or_else(eof)? = tile;
            if light == 255 {
                // `4044-4052`: a 255-light run repeats the same tile.
                let mut remaining = run;
                while remaining > 0 {
                    m += 1;
                    // `4048-4049`: the C# `SetTile(m, l, ...)` indexes the
                    // rectangular array, so a run that walks past the row throws
                    // `IndexOutOfRange` (the app's `.bad` + `Clear`) instead of
                    // spilling into row `l+1` through the flat `l * width + m`.
                    if m >= width_i32 {
                        return Err(eof());
                    }
                    *map.get_mut(l * width + m as usize).ok_or_else(eof)? = tile;
                    remaining -= 1;
                }
            } else {
                // `4053-4060`: an `EqualsWithoutLight` run reads each light.
                let mut remaining = run;
                while remaining > 0 {
                    m += 1;
                    // `4056-4058`: the same per-row `SetTile` as the 255 arm.
                    if m >= width_i32 {
                        return Err(eof());
                    }
                    let run_tile = tile.with_light(reader.u8().ok_or_else(eof)?);
                    *map.get_mut(l * width + m as usize).ok_or_else(eof)? = run_tile;
                    remaining -= 1;
                }
            }
            m += 1; // the `for` increment
        }
    }
    Ok(map)
}

/// `LoadMapVersion1` (`MapHelper.cs:3621-3782`): the pre-release-92 map body.
/// No metadata and no option tables — a per-column run stream of
/// `(present, type, light, misc, misc2)` records with `i16` run lengths. The
/// caller has already dispatched on the raw version; `body` starts at the
/// world-name string (right after the version i32).
#[allow(clippy::too_many_arguments)]
pub fn decode_tiles_v1(
    body: &[u8],
    release: u32,
    world_name: &str,
    world_id: i32,
    width: i32,
    height: i32,
    world_surface: f64,
    rock_layer: f64,
) -> std::io::Result<Option<Vec<MapTile>>> {
    if width <= 0 || height <= 0 || width > 20_000 || height > 20_000 {
        return Ok(None);
    }
    let mut r = Reader::new(body);
    let Some(name) = r.cs_string_lossy() else {
        return Ok(None);
    };
    let (Some(id), Some(h), Some(w)) = (r.i32(), r.i32(), r.i32()) else {
        return Ok(None);
    };
    // `MapHelper.cs:3627`: name, world id, height and width must all match.
    if name != world_name || id != world_id || w != width || h != height {
        return Ok(None);
    }
    // `MapHelper.cs:3640,3643`: the C# `release` is a signed `int`, so a
    // version word with bit 31 set is negative — `release <= 77` holds (byte
    // type) and `release >= 50` does not (no `misc2`).
    let release = release as i32;
    let table = color_table();
    let underworld = height - 200; // `Main.UnderworldLayer` (`Main.cs:3000`)
    let mut map = vec![MapTile::default(); width as usize * height as usize];
    for i in 0..width {
        let mut j = 0i32;
        // The C# `for (int j = 0; j < maxTilesY; j++)`; the run arms advance
        // `j` inside and the loop increment adds the final +1 (kept as `while`).
        while j < height {
            let Some(present) = r.boolean() else {
                return Ok(None);
            };
            if present {
                let num5_opt = if release <= 77 {
                    r.u8().map(|v| u16::from(v))
                } else {
                    r.u16()
                };
                let Some(mut num5) = num5_opt else {
                    return Ok(None);
                };
                let Some(light) = r.u8() else {
                    return Ok(None);
                };
                let Some(misc) = r.u8() else {
                    return Ok(None);
                };
                let misc2 = if release >= 50 {
                    let Some(v) = r.u8() else {
                        return Ok(None);
                    };
                    v
                } else {
                    0
                };
                // `OldMapHelper.option()` (`MapHelper.cs:77-97`): the fourth
                // bit is `misc2 & 1`, the V1 records' option high bit.
                let option = u16::from(misc & 0x20 != 0)
                    + if misc & 0x40 != 0 { 2 } else { 0 }
                    + if misc & 0x80 != 0 { 4 } else { 0 }
                    + if misc2 & 1 != 0 { 8 } else { 0 };
                let mut flag = false;
                let mut num7 = if misc & 1 != 0 {
                    // active — `MapHelper.cs:3656` indexes `tileLookup[num5]`
                    // directly, so an out-of-range id is the C# `IndexOutOfRange`
                    // (reject the file), not a clamp to 0.
                    let Some(&base) = table.tile_lookup.get(num5 as usize) else {
                        return Ok(None);
                    };
                    option + base
                } else if misc & 2 != 0 {
                    table.liquid_position // water
                } else if misc & 4 != 0 {
                    table.liquid_position + 1 // lava
                } else if misc2 & 0x40 == 0x40 {
                    table.liquid_position + 2 // honey
                } else if misc & 0x10 != 0 {
                    // wall — `:3672` indexes `wallLookup[num5]` the same way.
                    let Some(&base) = table.wall_lookup.get(num5 as usize) else {
                        return Ok(None);
                    };
                    option + base
                } else if (j as f64) < world_surface {
                    flag = true;
                    super::colors::calc_sky_gradient(j, world_surface)
                } else if (j as f64) < rock_layer {
                    flag = true;
                    if num5 > 255 {
                        num5 = 255;
                    }
                    table.dirt_position + num5
                } else if j < underworld {
                    flag = true;
                    if num5 > 255 {
                        num5 = 255;
                    }
                    table.rock_position + num5
                } else {
                    table.hell_position
                };
                let mut tile = MapTile::create(num7, light, 0);
                if !set_v1_tile(&mut map, width, height, i, j, tile) {
                    return Ok(None);
                }
                let Some(mut run) = r.i16() else {
                    return Ok(None);
                };
                if light == 255 {
                    // `MapHelper.cs:3704-3737`: a 255-light run repeats the
                    // tile, re-deriving the background type as it crosses the
                    // surface / rock / hell bands.
                    while run > 0 {
                        run -= 1;
                        j += 1;
                        if flag {
                            num7 = v1_background(
                                num5,
                                j,
                                world_surface,
                                rock_layer,
                                underworld,
                                table,
                            );
                            tile.ty = num7;
                        }
                        if !set_v1_tile(&mut map, width, height, i, j, tile) {
                            return Ok(None);
                        }
                    }
                } else {
                    // `MapHelper.cs:3738-3773`: the light run reads one byte
                    // per tile and skips light <= 18 (unrevealed).
                    while run > 0 {
                        j += 1;
                        run -= 1;
                        let Some(b) = r.u8() else {
                            return Ok(None);
                        };
                        if b <= 18 {
                            continue;
                        }
                        tile.light = b;
                        if flag {
                            num7 = v1_background(
                                num5,
                                j,
                                world_surface,
                                rock_layer,
                                underworld,
                                table,
                            );
                            tile.ty = num7;
                        }
                        if !set_v1_tile(&mut map, width, height, i, j, tile) {
                            return Ok(None);
                        }
                    }
                }
            } else {
                // `MapHelper.cs:3775-3779`: an unrevealed skip-run.
                let Some(skip) = r.i16() else {
                    return Ok(None);
                };
                j += i32::from(skip);
            }
            j += 1; // the `for` increment
        }
    }
    Ok(Some(map))
}

/// The `LoadMapVersion1` background band re-derivation (`MapHelper.cs:
/// 3712-3731`): sky gradient, dirt, rock or hell by the current row. Unlike
/// the initial selector, the run path does NOT re-clamp `num5`.
fn v1_background(
    num5: u16,
    j: i32,
    world_surface: f64,
    rock_layer: f64,
    underworld: i32,
    table: &super::MapColorTable,
) -> u16 {
    if (j as f64) < world_surface {
        super::colors::calc_sky_gradient(j, world_surface)
    } else if (j as f64) < rock_layer {
        // C# adds in `int` and truncates at the `(ushort)` store
        // (`3720,3758`), so an unclamped hostile `num5` wraps to the same
        // low 16 bits instead of panicking in debug builds.
        table.dirt_position.wrapping_add(num5)
    } else if j < underworld {
        table.rock_position.wrapping_add(num5)
    } else {
        table.hell_position
    }
}

/// Bounds-checked `WorldMap.SetTile` for the Version1 body; a run that walks
/// past the map edge is the C# `IndexOutOfRange` (reject the file) — `false`.
fn set_v1_tile(
    map: &mut [MapTile],
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    tile: MapTile,
) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    map[y as usize * width as usize + x as usize] = tile;
    true
}

/// `LoadMapVersionCompressed` (`MapHelper.cs:3380-3619`): the chunked zlib
/// body. `chunks[l]` is the already-inflated 64×64 `MapTile` array for chunk
/// `l` (empty for a zero-length chunk); chunk order is row-major over
/// `ceil(width/64) × ceil(height/64)`. The `Type` index is remapped through the
/// same `array7` as Version2 only when `array7` actually permutes
/// (`bool flag = num13 != num12`, `:3556`); otherwise the raw `Type` is stored.
#[allow(clippy::too_many_arguments)]
pub fn decode_tiles_compressed(
    chunks: &[Vec<u8>],
    header: &MapHeader,
    tile_options: &[u8],
    wall_options: &[u8],
    width: usize,
    height: usize,
) -> std::io::Result<Vec<MapTile>> {
    const CHUNK: usize = 64;
    let remap = build_map_remap(header, tile_options, wall_options)?;
    let chunks_x = width.div_ceil(CHUNK);
    let chunks_y = height.div_ceil(CHUNK);
    let total = chunks_x * chunks_y;
    if chunks.len() < total {
        return Err(eof());
    }
    let mut map = vec![MapTile::default(); width * height];
    for l in 0..total {
        decode_compressed_chunk(&mut map, &chunks[l], l, chunks_x, width, height, &remap)?;
    }
    Ok(map)
}

/// Streaming form of [`decode_tiles_compressed`] (A07-0183): instead of
/// holding every inflated 64×64 chunk in a `Vec<Vec<u8>>` (~82 MB for a
/// 8400x2400 world's 5016 chunks), `fill` is called once per chunk in
/// row-major order with ONE reusable 16384-byte scratch buffer and returns the
/// number of valid bytes written (`0` = all-default chunk). Mirrors
/// `LoadMapVersionCompressed`'s single decoded chunk buffer
/// (`MapHelper.cs:3406`, `:3561-3618`).
pub fn decode_tiles_compressed_streaming<F>(
    mut fill: F,
    header: &MapHeader,
    tile_options: &[u8],
    wall_options: &[u8],
    width: usize,
    height: usize,
) -> std::io::Result<Vec<MapTile>>
where
    F: FnMut(usize, &mut [u8]) -> std::io::Result<usize>,
{
    const CHUNK: usize = 64;
    const TILE_BYTES: usize = 4; // `sizeof(MapTile)`: u16 type + light + extra
    let remap = build_map_remap(header, tile_options, wall_options)?;
    let chunks_x = width.div_ceil(CHUNK);
    let chunks_y = height.div_ceil(CHUNK);
    let total = chunks_x * chunks_y;
    let mut map = vec![MapTile::default(); width * height];
    // `MapHelper.cs:3406`: ONE `byte[] array2 = new byte[sizeof(MapTile) * 64 * 64]`.
    let mut scratch = vec![0u8; CHUNK * CHUNK * TILE_BYTES];
    for l in 0..total {
        let valid = fill(l, &mut scratch)?;
        let chunk = &scratch[..valid.min(scratch.len())];
        if chunk.is_empty() {
            continue; // a zero-size/failed chunk is all-default (`DecompressChunk` clears)
        }
        decode_compressed_chunk(&mut map, chunk, l, chunks_x, width, height, &remap)?;
    }
    Ok(map)
}

/// Decodes one already-inflated 64×64 chunk into `map` (`:3582-3604`).
fn decode_compressed_chunk(
    map: &mut [MapTile],
    chunk: &[u8],
    l: usize,
    chunks_x: usize,
    width: usize,
    height: usize,
    remap: &MapRemap,
) -> std::io::Result<()> {
    const CHUNK: usize = 64;
    const TILE_BYTES: usize = 4; // `sizeof(MapTile)`: u16 type + light + extra
    let cx = l % chunks_x;
    let cy = l / chunks_x;
    for n in 0..CHUNK * CHUNK {
        let o = n * TILE_BYTES;
        let ty = if o + 1 < chunk.len() {
            u16::from_le_bytes([chunk[o], chunk[o + 1]])
        } else {
            0
        };
        let light = chunk.get(o + 2).copied().unwrap_or(0);
        let extra = chunk.get(o + 3).copied().unwrap_or(0);
        // `3582-3594`: when `flag` is set the remap runs for ALL 4096 chunk
        // cells BEFORE the in-bounds check (`3588`:
        // `ptr2[n].Type = array7[ptr2[n].Type]`), and the C# index is
        // unguarded — an out-of-range `Type` throws `IndexOutOfRange` (the
        // app's `.bad` + `Clear`). `3596-3604`: without `flag` the raw
        // `Type` is stored with no remap and no bounds check.
        let mapped = if remap.differs {
            *remap.array.get(ty as usize).ok_or_else(eof)?
        } else {
            ty
        };
        let x = n % CHUNK + cx * CHUNK;
        let y = n / CHUNK + cy * CHUNK;
        if x < width && y < height {
            // The remaining bytes are the raw MapTile (light + extra).
            map[y * width + x] = MapTile {
                ty: mapped,
                light,
                extra,
            };
        }
    }
    Ok(())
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

    /// `WorldFileData.cs:105-117` + `WorldFile.cs:230`: the bytes are a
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

    /// `WorldMap.TryGetMapPath` (`WorldMap.cs:234-243`): the map lives in the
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

        // c3097: `WorldMap.cs:236` is a blind `Substring(0, Length - 4)` slice,
        // not an extension strip — any path loses its final four characters.
        let odd = vanilla_map_paths(Path::new("Players/Alice.plrx"), 7, 0, &[0u8; 16]);
        assert_eq!(odd, vec![PathBuf::from("Players/Alice./7.map")]);
        let no_ext = vanilla_map_paths(Path::new("Players/Bobby"), 7, 0, &[0u8; 16]);
        assert_eq!(no_ext, vec![PathBuf::from("Players/B/7.map")]);

        // c28599: C# `Substring(0, Length - 4)` throws `ArgumentOutOfRangeException`
        // below 4 characters; the port's defensive guard keeps a short path whole
        // (never a real `.plr` path).
        let short = vanilla_map_paths(Path::new("ab"), 7, 0, &[0u8; 16]);
        assert_eq!(short, vec![PathBuf::from("7.map")]);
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

    /// `MapHelper.cs:3153-3346` (`InternalSaveMap`) transcribed as LITERAL
    /// bytes: the body layout is pinned by the C# arms, not by the reader, so
    /// the writer and the reader can no longer hide a mirrored bit-layout
    /// mistake (a15-tw07-7). One tile per row keeps the RLE arms out.
    #[test]
    fn the_body_bits_follow_the_csharp_internal_save_map_layout() {
        let t = color_table();
        let rows: [(MapTile, &[u8]); 11] = [
            // `:3195-3199`: tile category 1 rides bits 1..3; `Light == 255`
            // clears `flag2` (`:3232-3235`), so the light arm (`:3285-3288`)
            // does NOT add 0x20 and `:3315-3319` writes no light byte — only
            // the type byte follows.
            (MapTile::create(t.tile_position + 5, 255, 0), &[0x02, 0x05]),
            // `:3200-3204`: wall category 2 + the light byte.
            (MapTile::create(t.wall_position + 9, 100, 0), &[0x24, 0x09, 0x64]),
            // `:3205-3215`: water (`liquidPosition + 0`) turns `flag` off —
            // no type byte, only the category + light.
            (MapTile::create(t.liquid_position, 200, 0), &[0x26, 0xC8]),
            // lava (`+1`) → category 4.
            (MapTile::create(t.liquid_position + 1, 200, 0), &[0x28, 0xC8]),
            // shimmer (`+3`) folds to water with `b4 |= 0x40` (`:3208-3212`).
            (MapTile::create(t.liquid_position + 3, 200, 0), &[0x27, 0x40, 0xC8]),
            // `:3216-3221`: the sky arm writes category 6 and nothing else.
            (MapTile::create(t.sky_position + 7, 255, 0), &[0x0C]),
            // `:3222-3226`: the dirt gradient — category 7, type 2.
            (MapTile::create(t.dirt_position + 2, 255, 0), &[0x0E, 0x02]),
            // the rock gradient — category 7, type 3.
            (MapTile::create(t.rock_position + 3, 255, 0), &[0x0E, 0x03]),
            // `:3227-3231`: hell is category 6 with the light arm still on.
            (MapTile::create(t.hell_position + 1, 50, 0), &[0x2C, 0x32]),
            // `:3175-3190`: an unrevealed (light <= 18) tile is one zero byte.
            (MapTile::create(t.tile_position + 5, 12, 0), &[0x00]),
            // `:3193`/`:3268-3271`: the paint count rides `b4` (`7 << 1`).
            (MapTile::create(t.tile_position + 5, 255, 7), &[0x03, 0x0E, 0x05]),
        ];
        let height = rows.len();
        let map: Vec<MapTile> = rows.iter().map(|(tile, _)| *tile).collect();
        let expected: Vec<u8> = rows.iter().flat_map(|(_, bytes)| bytes.iter().copied()).collect();
        assert_eq!(encode_tiles(&map, 1, height), expected);

        // The same literal stream parses back (the reader's own arm order).
        let world = map_test_world();
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        // Place the bands so the fixture rows 5..=8 actually hit the sky
        // (`l < worldSurface`), dirt (`l < rockLayer`), rock (`l >= rock_layer`)
        // and hell (`l >= worldSurface`) arms (`MapHelper.cs:4036-4039`).
        let world_surface = 6.0;
        let rock_layer = 7.0;
        let decoded = decode_tiles(
            &expected,
            &header,
            &tile_options,
            &wall_options,
            1,
            height,
            world_surface,
            rock_layer,
        )
        .expect("the literal C# body must decode");
        assert_eq!(decoded.len(), height);
        assert_eq!(decoded[0].light, 255);
        assert_eq!(decoded[2].ty, t.liquid_position, "water category 3");
        assert_eq!(decoded[3].ty, t.liquid_position + 1, "lava category 4");
        assert_eq!(decoded[4].ty, t.liquid_position + 3, "the b4 0x40 bit restores shimmer");
        // Row 5 is the sky gradient: `CalcSkyGradient(256 - 1, 5 / 6.0)`.
        let sky = t.sky_position + (255.0 * (5.0 / world_surface)) as u8 as u16;
        assert_eq!(decoded[5].ty, sky, "sky category 6 (l < worldSurface)");
        assert_eq!(decoded[6].ty, t.dirt_position + 2, "dirt category 7 type 2");
        assert_eq!(decoded[7].ty, t.rock_position + 3, "rock category 7 type 3");
        assert_eq!(decoded[8].ty, t.hell_position, "hell category 6 (l >= worldSurface)");
        assert_eq!(decoded[9], MapTile::default(), "the skip byte clears the tile");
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
        // Pin the port's c3098 deviation form for a row-end run: b3 = 0x62
        // (category 1 + flag2 0x20 + run 0x40), type 5, first light 20, run
        // count 5, then the five run lights. The C# 1.4.6.2 writer stops at
        // byte 4 (`num6 = 0`, `MapHelper.cs:3330-3334`; see
        // `vanilla_writer_row_end_variable_light_run_is_four_bytes` and
        // `docs/ANALYSIS.md` "c3098"); the trailing five bytes are this port's
        // documented deviation so the C#-faithful reader's `ReadByte` per run
        // tile (`:4054-4060`) stays in sync.
        assert_eq!(
            body,
            vec![0x62, 0x05, 0x14, 0x05, 0x1E, 0x28, 0x32, 0x3C, 0x46],
            "row-end variable-light run must carry its light bytes"
        );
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

    /// C# 1.4.6.2 `InternalSaveMap` reference for the same row: an
    /// `EqualsWithoutLight` run reaching the row end leaves `num6 = 0`
    /// (`MapHelper.cs:3171`, set only on a mismatch `:3251`), so the light
    /// flush loop (`:3330-3334`) emits nothing — vanilla writes only
    /// `[b3, type, first light, run]` (4 bytes). The port's 5 extra lights are
    /// the documented deviation c3098 (`docs/ANALYSIS.md`) that keeps its
    /// C#-faithful reader (`:4054-4060`) in sync.
    #[test]
    fn vanilla_writer_row_end_variable_light_run_is_four_bytes() {
        let vanilla = [0x62u8, 0x05, 0x14, 0x05];
        let t = color_table();
        let (w, h) = (6usize, 1usize);
        let mut map = vec![MapTile::default(); w * h];
        for (x, light) in [(0usize, 20u8), (1, 30), (2, 40), (3, 50), (4, 60), (5, 70)] {
            put(&mut map, w, x, 0, MapTile::create(t.tile_position + 5, light, 0));
        }
        let body = encode_tiles(&map, w, h);
        assert_eq!(&body[..vanilla.len()], &vanilla[..], "C# 1.4.6.2 writer bytes");
        assert_eq!(
            &body[vanilla.len()..],
            &[0x1E, 0x28, 0x32, 0x3C, 0x46][..],
            "c3098 compensating run lights"
        );
    }

    #[test]
    fn body_bytes_match_the_csharp_field_layout() {
        // A hand-computed reference vector taken from the C#
        // `InternalSaveMap` writer (`MapHelper.cs:3276-3312`), not from this
        // module's own `encode_tiles`: the skip-run, the light==255 form, the
        // 16-bit type + colour byte, a wall and the shimmer bit. A symmetric
        // writer/reader bit error would still be caught here.
        let world = map_test_world();
        let (w, h) = (7usize, 1usize);
        let t = color_table();
        let mut map = vec![MapTile::default(); w * h];
        put(&mut map, w, 2, 0, MapTile::create(t.tile_position + 3, 255, 0));
        put(&mut map, w, 3, 0, MapTile::create(t.tile_position + 2, 255, 0));
        put(&mut map, w, 4, 0, MapTile::create(t.tile_position + 300, 255, 7));
        put(&mut map, w, 5, 0, MapTile::create(t.wall_position, 200, 0));
        put(&mut map, w, 6, 0, MapTile::create(t.liquid_position + 3, 200, 0));
        let expected = [
            0x40, 0x01, // x0..x1: light <= 18 skip-run (category 0, run 1)
            0x02, 0x03, // x2: tile +3, light 255 (category 1, no light byte)
            0x02, 0x02, // x3: tile +2, light 255
            0x13, 0x0E, 0x2C, 0x01, // x4: colour 7 (b4 = 7 << 1), 16-bit type 300
            0x24, 0x00, 200, // x5: wall (category 2), light 200
            0x27, 0x40, 200, // x6: shimmer liquid (category 3 + b4 0x40)
        ];
        assert_eq!(encode_tiles(&map, w, h), expected);
        // The reader must accept the same frozen bytes and rebuild the grid.
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        let decoded = decode_tiles(
            &expected,
            &header,
            &tile_options,
            &wall_options,
            w,
            h,
            world.world_surface,
            world.rock_layer,
        )
        .expect("the reference bytes must decode");
        for x in 2..=6 {
            assert_eq!(decoded[x].ty, map[x].ty, "ty at {x}");
            assert_eq!(decoded[x].light, map[x].light, "light at {x}");
            assert_eq!(decoded[x].color(), map[x].color(), "colour at {x}");
        }
        assert_eq!(decoded[0], MapTile::default());
        assert_eq!(decoded[1], MapTile::default());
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
    fn header_is_version_329_and_world_size() {
        let world = map_test_world();
        let mut bytes = write_map_header(&world);
        bytes.extend_from_slice(&write_option_tables());
        let prefix = read_map_prefix(&bytes)
            .expect("read must not error")
            .expect("prefix must parse");
        // `MapHelper.cs:3078`: `binaryWriter.Write(329)` (1.4.6.2).
        assert_eq!(prefix.header.version, 329);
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
        // `MapHelper.cs:3078-3089` (`InternalSaveMap`), field by field: version,
        // `FileMetadata` (magic|type, revision, favourite), the name, worldID,
        // maxTilesY, maxTilesX, then the six i16 counts. The header is 60 bytes,
        // so the deterministic writer is pinned against the C# layout instead of
        // against itself.
        assert_eq!(
            u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            MAP_FORMAT_VERSION
        );
        assert_eq!(
            u64::from_le_bytes(bytes[4..12].try_into().unwrap()),
            FILE_METADATA_MAGIC | (FILE_TYPE_MAP << 56)
        );
        assert_eq!(u32::from_le_bytes(bytes[12..16].try_into().unwrap()), 1);
        assert_eq!(u64::from_le_bytes(bytes[16..24].try_into().unwrap()), 0);
        assert_eq!(usize::from(bytes[24]), world.name.len());
        assert_eq!(&bytes[25..25 + world.name.len()], world.name.as_bytes());
        assert_eq!(
            i32::from_le_bytes(bytes[36..40].try_into().unwrap()),
            world.world_id
        );
        assert_eq!(
            i32::from_le_bytes(bytes[40..44].try_into().unwrap()),
            world.height
        );
        assert_eq!(
            i32::from_le_bytes(bytes[44..48].try_into().unwrap()),
            world.width
        );
        for (i, count) in [TILE_COUNT as i16, WALL_COUNT as i16, 4, 256, 256, 256]
            .iter()
            .enumerate()
        {
            let off = 48 + i * 2;
            assert_eq!(
                i16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()),
                *count,
                "count {i} (`:3084-3089`)"
            );
        }
        assert_eq!(bytes.len(), 60 + write_option_tables().len());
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
        let world = map_test_world();
        let mut bytes = write_map_header(&world);
        bytes.extend_from_slice(&write_option_tables());
        // Positive control: the untruncated prefix parses.
        assert!(read_map_prefix(&bytes).expect("no error").is_some());
        // Every proper truncation of a *real* prefix must be `Ok(None)`, not a
        // panic: the cut can land in the release word, the `FileMetadata`
        // (`MapHelper.cs:3382-3389`/`:3788-3795`), the name, the size fields or
        // either option table. The release word stays 329, so the early version
        // guard is *not* what rejects these — the reader's length checks are.
        for len in 0..bytes.len() {
            assert!(
                read_map_prefix(&bytes[..len])
                    .expect("a truncated prefix must not error")
                    .is_none(),
                "a prefix truncated to {len} bytes must be rejected"
            );
        }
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

    /// D4-3: the existing `FileMetadata` revision/favourite read back so the
    /// save can write `old + 1` (`MapHelper.cs:3079`, `FileMetadata.cs:22-33`).
    #[test]
    fn read_map_metadata_returns_the_stored_revision() {
        let world = map_test_world();
        let mut bytes = write_map_header_with_metadata(&world, 7, true);
        bytes.extend_from_slice(&write_option_tables());
        assert_eq!(read_map_metadata(&bytes), Some((7, true)));
    }

    /// c3096: `WorldMap.cs:196-197` accepts any release `<= 329` and
    /// `MapHelper.cs:3078` writes 329 in 1.4.6.2, so the metadata reader and
    /// the prefix gate accept 326..=329 (the revision chain is preserved for
    /// every body-less release) and reject 330.
    #[test]
    fn metadata_and_prefix_accept_releases_through_329() {
        let world = map_test_world();
        for release in [326u32, 327, 328, 329] {
            let mut bytes = write_map_header_with_metadata(&world, 7, true);
            bytes[0..4].copy_from_slice(&release.to_le_bytes());
            bytes.extend_from_slice(&write_option_tables());
            assert_eq!(
                read_map_metadata(&bytes),
                Some((7, true)),
                "release {release} must keep the metadata revision"
            );
            let prefix = read_map_prefix(&bytes)
                .expect("no error")
                .expect("prefix must parse");
            assert_eq!(prefix.release, release, "release {release}");
        }
        let mut too_new = write_map_header(&world);
        too_new[0..4].copy_from_slice(&330u32.to_le_bytes());
        too_new.extend_from_slice(&write_option_tables());
        assert_eq!(
            read_map_metadata(&too_new),
            None,
            "330 is past WorldMap.cs:197's `num <= 329`"
        );
        assert!(read_map_prefix(&too_new).expect("no error").is_none());
    }

    /// D4-2: `LoadMapVersion1` (`MapHelper.cs:3621-3782`) — a two-column
    /// `2×2` body: one active record at y=0 per column, then an unrevealed
    /// skip-run at y=1. The type comes from `tileLookup[type]` and the light
    /// from the record.
    #[test]
    fn version1_body_decodes_the_column_runs() {
        let mut b = Writer::new();
        b.cs_string("Legacy");
        b.i32(7); // worldID
        b.i32(2); // maxTilesY
        b.i32(2); // maxTilesX
        for _ in 0..2 {
            // x column: present at y=0...
            b.boolean(true);
            b.u16(1); // type (release 90 > 77 -> u16)
            b.u8(255); // light
            b.u8(1); // misc: active
            b.u8(0); // misc2
            b.i16(0); // run
            // ...and an unrevealed skip-run at y=1.
            b.boolean(false);
            b.i16(0);
        }
        let tiles = decode_tiles_v1(b.into_inner().as_slice(), 90, "Legacy", 7, 2, 2, 10.0, 20.0)
            .expect("no error")
            .expect("the v1 body must decode");
        let ty = color_table().tile_lookup[1];
        assert_eq!(tiles[0].ty, ty);
        assert_eq!(tiles[0].light, 255);
        assert_eq!(tiles[1].ty, ty);
        assert_eq!(tiles[2], MapTile::default());
        assert_eq!(tiles[3], MapTile::default());

        // The name/id/size guard (`MapHelper.cs:3627`).
        let body = {
            let mut b = Writer::new();
            b.cs_string("Other");
            b.i32(7);
            b.i32(2);
            b.i32(2);
            b.into_inner()
        };
        assert!(decode_tiles_v1(&body, 90, "Legacy", 7, 2, 2, 10.0, 20.0)
            .expect("no error")
            .is_none());
    }

    /// The release gates and the two run forms the two-column fixture above
    /// never reaches: `release <= 77` reads the type as ONE byte and `< 50`
    /// drops `misc2` (`MapHelper.cs:3640-3650`); a `light != 255` run reads one
    /// byte per tile and skips `<= 18` (`:3738-3773`); a 255-light run
    /// re-derives the background across the sky/dirt/rock/hell bands
    /// (`:3704-3737`).
    #[test]
    fn version1_body_release_gates_and_light_runs() {
        let t = color_table();
        // (a) release 77: the type is the BYTE form (`:3640`).
        let mut b = Writer::new();
        b.cs_string("Legacy");
        b.i32(7); // worldID
        b.i32(1); // maxTilesY
        b.i32(1); // maxTilesX
        b.boolean(true);
        b.u8(1); // type: the release <= 77 byte form
        b.u8(255); // light
        b.u8(1); // misc: active
        b.u8(0); // misc2 (release >= 50)
        b.i16(0); // run
        let tiles = decode_tiles_v1(b.into_inner().as_slice(), 77, "Legacy", 7, 1, 1, 10.0, 20.0)
            .expect("no error")
            .expect("the release-77 body must decode");
        assert_eq!((tiles[0].ty, tiles[0].light), (t.tile_lookup[1], 255));

        // (b) release 49: NO misc2 byte; the empty class falls to the sky band.
        let mut b = Writer::new();
        b.cs_string("Legacy");
        b.i32(7);
        b.i32(1);
        b.i32(1);
        b.boolean(true);
        b.u8(2); // type (still the byte form, `release <= 77`)
        b.u8(200); // light
        b.u8(0); // misc: no class -> the background ladder
        b.i16(0); // run
        let tiles = decode_tiles_v1(b.into_inner().as_slice(), 49, "Legacy", 7, 1, 1, 10.0, 20.0)
            .expect("no error")
            .expect("the release-49 body must decode");
        assert_eq!(tiles[0].ty, crate::map::colors::calc_sky_gradient(0, 10.0));
        assert_eq!(tiles[0].light, 200);

        // (c) a light run: row 1 takes 150, row 2's 10 is skipped (unrevealed).
        let mut b = Writer::new();
        b.cs_string("Legacy");
        b.i32(7);
        b.i32(3); // maxTilesY
        b.i32(1); // maxTilesX
        b.boolean(true);
        b.u16(2); // type (release 90 -> u16)
        b.u8(100); // light
        b.u8(1); // misc: active
        b.u8(0); // misc2
        b.i16(2); // run of two tiles
        b.u8(150); // row 1
        b.u8(10); // row 2: <= 18 -> skipped entirely
        let tiles = decode_tiles_v1(b.into_inner().as_slice(), 90, "Legacy", 7, 1, 3, 10.0, 20.0)
            .expect("no error")
            .expect("the light-run body must decode");
        assert_eq!((tiles[0].ty, tiles[0].light), (t.tile_lookup[2], 100));
        assert_eq!((tiles[1].ty, tiles[1].light), (t.tile_lookup[2], 150));
        assert_eq!(tiles[2], MapTile::default());

        // (d) a 255-light run across the bands: world_surface 10, rock_layer 20
        // and underworld = 300 - 200 = 100 (`:3712-3731`).
        let mut b = Writer::new();
        b.cs_string("Legacy");
        b.i32(7);
        b.i32(300); // maxTilesY
        b.i32(1); // maxTilesX
        b.boolean(true);
        b.u16(1); // type: the dirty/rock offset source
        b.u8(255); // light
        b.u8(0); // misc: no class -> the background ladder
        b.u8(0); // misc2
        b.i16(100); // run across y=1..=100
        b.boolean(false);
        b.i16(199); // skip y=101..=299 (the `:3775-3779` branch)
        let tiles = decode_tiles_v1(b.into_inner().as_slice(), 90, "Legacy", 7, 1, 300, 10.0, 20.0)
            .expect("no error")
            .expect("the 255-light band run must decode");
        assert_eq!(tiles[5].ty, crate::map::colors::calc_sky_gradient(5, 10.0), "sky");
        assert_eq!(tiles[12].ty, t.dirt_position + 1, "dirt");
        assert_eq!(tiles[50].ty, t.rock_position + 1, "rock");
        assert_eq!(tiles[100].ty, t.hell_position, "hell");
    }

    /// D4-2: `LoadMapVersionCompressed` — a single 64×64 chunk holding one
    /// non-default `MapTile`; the other 4095 entries stay default. With
    /// matching option tables `num13 == num12` (`MapHelper.cs:3556`), so
    /// `flag` is false and the raw `Type` is stored (`:3596-3604`; the array
    /// is the identity anyway).
    #[test]
    fn compressed_chunk_decodes_and_remaps() {
        let world = map_test_world();
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        let t = color_table();
        let mut chunk = vec![0u8; 64 * 64 * 4];
        // Put a revealed tile at chunk-local (3, 2).
        let idx = 2 * 64 + 3;
        let ty = t.tile_lookup[4];
        chunk[idx * 4..idx * 4 + 2].copy_from_slice(&ty.to_le_bytes());
        chunk[idx * 4 + 2] = 200;
        chunk[idx * 4 + 3] = 0x05; // colour 5
        let tiles = decode_tiles_compressed(
            &[chunk],
            &header,
            &tile_options,
            &wall_options,
            64,
            64,
        )
        .expect("the chunk must decode");
        assert_eq!(tiles[idx].ty, ty);
        assert_eq!(tiles[idx].light, 200);
        assert_eq!(tiles[idx].color(), 5);
        assert_eq!(tiles[idx - 1], MapTile::default());
    }

    /// `MapHelper.cs:3556` (`bool flag = num13 != num12`): the permutation is
    /// only meaningful when the file carries *fewer* TileIDs/WallIDs than we do
    /// — with equal counts the remap is the identity, so the round-trip above
    /// cannot tell it apart from a passthrough. A 10-entry tile table leaves the
    /// file index 6 pointing at our entry 7 (TileIDs 4 and 5 each carry two
    /// options, so 1 is skipped for each of them).
    #[test]
    fn compressed_chunk_applies_a_non_identity_remap() {
        let world = map_test_world();
        let mut header = map_test_header(&world);
        header.tile_count = 10;
        let tile_options = vec![1u8; 10];
        let (_, wall_options) = map_test_options();
        let remap = build_map_remap(&header, &tile_options, &wall_options).expect("remap");
        assert!(remap.differs, "a smaller file table sets num13 != num12");
        // The fixture must exercise a shifted region, not the identity.
        assert_eq!(remap.array[6], 7, "tile 4/5 carry two options each");
        assert_ne!(remap.array[6], 6);
        // Index 0 is the unmapped slot (`array7[0]` stays 0).
        assert_eq!(remap.array[0], 0);

        let mut chunk = vec![0u8; 64 * 64 * 4];
        // A revealed tile at chunk-local (3, 2), stored as the *file* index 6.
        let idx = 2 * 64 + 3;
        chunk[idx * 4..idx * 4 + 2].copy_from_slice(&6u16.to_le_bytes());
        chunk[idx * 4 + 2] = 200;
        chunk[idx * 4 + 3] = 0x05; // colour 5
        // ...and the unmapped index 0 next to it (light 100 tells it apart).
        let zero = idx + 1;
        chunk[zero * 4 + 2] = 100;
        let tiles = decode_tiles_compressed(&[chunk], &header, &tile_options, &wall_options, 64, 64)
            .expect("the chunk must decode");
        assert_eq!(tiles[idx].ty, 7, "the remap must shift the file index");
        assert_ne!(tiles[idx].ty, 6, "the raw index must not pass through");
        assert_eq!(tiles[idx].light, 200);
        assert_eq!(tiles[idx].color(), 5);
        assert_eq!(tiles[zero].ty, 0, "an unmapped index stays 0");
        assert_eq!(tiles[zero].light, 100);
        assert_eq!(tiles[idx - 1], MapTile::default());
    }

    /// c3101: `MapHelper.cs:3556`'s gate and `3582-3604`'s two loops.
    /// (a) With `flag == false` (file counts >= ours, so `num13 == num12`) the
    /// raw `Type` is stored with NO remap, even for an index in the zero tail
    /// of `array7`. (b) With `flag == true` the remap is unguarded and runs
    /// for all 4096 chunk cells before the bounds check, so an out-of-range
    /// `Type` is the C# `IndexOutOfRange` (reject) — even in a padding cell of
    /// an edge chunk that is never written to the map.
    #[test]
    fn compressed_chunk_remap_gate_and_unguarded_index() {
        let world = map_test_world();
        // (a) File option tables >= ours: `num13 == num12`, so `flag == false`.
        let mut header = map_test_header(&world);
        header.tile_count = TILE_COUNT as i16;
        header.wall_count = WALL_COUNT as i16;
        let tile_options = vec![255u8; TILE_COUNT];
        let wall_options = vec![255u8; WALL_COUNT];
        let remap = build_map_remap(&header, &tile_options, &wall_options).expect("remap");
        assert!(!remap.differs, "equal counters clear the compressed flag");
        assert!(remap.array.len() > 60_000);
        let mut chunk = vec![0u8; 64 * 64 * 4];
        let idx = 3;
        chunk[idx * 4..idx * 4 + 2].copy_from_slice(&60_000u16.to_le_bytes());
        chunk[idx * 4 + 2] = 90;
        let tiles = decode_tiles_compressed(&[chunk], &header, &tile_options, &wall_options, 64, 64)
            .expect("flag == false stores the raw Type");
        assert_eq!(tiles[idx].ty, 60_000, "no remap when flag is false");
        assert_eq!(tiles[idx].light, 90);

        // (b) A 10-tile file table sets `flag == true`.
        let mut header = map_test_header(&world);
        header.tile_count = 10;
        let tile_options = vec![1u8; 10];
        let (_, wall_options) = map_test_options();
        let mut chunk = vec![0u8; 64 * 64 * 4];
        // An in-bounds tile whose Type is past `array7` -> rejected.
        let idx = 2 * 64 + 3;
        chunk[idx * 4..idx * 4 + 2].copy_from_slice(&60_000u16.to_le_bytes());
        assert!(
            decode_tiles_compressed(&[chunk], &header, &tile_options, &wall_options, 10, 10)
                .is_err()
        );
        // A padding cell (x = 60 >= width 10) with a bad Type is rejected too:
        // the C# remaps all 4096 cells before the coordinate check.
        let mut chunk = vec![0u8; 64 * 64 * 4];
        let pad = 5 * 64 + 60;
        chunk[pad * 4..pad * 4 + 2].copy_from_slice(&60_000u16.to_le_bytes());
        assert!(
            decode_tiles_compressed(&[chunk], &header, &tile_options, &wall_options, 10, 10)
                .is_err()
        );
    }

    /// c3099: `MapHelper.cs:4005-4016` — the category-0 arm adds the signed
    /// `i16` run verbatim (`m += num27`, then the `for` increment adds 1). A
    /// `-1` run therefore leaves the cursor on the SAME column, and a `-2` run
    /// moves it to `-1`, where the next `SetTile(m, l)` is the C#
    /// `IndexOutOfRange` (reject).
    #[test]
    fn negative_i16_run_rewinds_the_category_zero_cursor() {
        let world = map_test_world();
        let header = map_test_header(&world);
        let (tile_options, wall_options) = map_test_options();
        // width 3, height 1:
        //  - 0x80: category 0, run form 2 (i16), run = -1 -> m stays 0
        //  - 0x02 0x05: category 1, type byte 5 (-> tile 6), light 255, at m = 0
        //  - 0x00 0x00: two empty skip records for columns 1 and 2
        let body = [0x80, 0xFF, 0xFF, 0x02, 0x05, 0x00, 0x00];
        let tiles = decode_tiles(
            &body,
            &header,
            &tile_options,
            &wall_options,
            3,
            1,
            world.world_surface,
            world.rock_layer,
        )
        .expect("the -1 rewind body must decode");
        assert_eq!(tiles[0].ty, 6, "the tile after a -1 run lands at column 0");
        assert_eq!(tiles[0].light, 255);
        assert_eq!(tiles[1], MapTile::default());
        assert_eq!(tiles[2], MapTile::default());

        // A -2 run moves m to -1; the next in-row record writes at column -1,
        // the C# `SetTile(-1, l)` `IndexOutOfRange` -> rejected.
        let body = [0x80, 0xFE, 0xFF, 0x02, 0x05];
        assert!(decode_tiles(
            &body,
            &header,
            &tile_options,
            &wall_options,
            3,
            1,
            world.world_surface,
            world.rock_layer,
        )
        .is_err());
    }
}
