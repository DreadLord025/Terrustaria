//! Parser + writer for Terraria `.wld` files.
//!
//! The modern sections-based v2 format (version 88+, `LoadWorld_Version2`) and
//! the legacy sequential pre-release-88 format (`LoadWorld_Version1_Old_BeforeRelease88`,
//! `WorldFile.cs:3485-4018`) are both read; the writer always emits 1.4.6.2's
//! v329 v2 shape. The header+flags and tile sections are decoded in full;
//! the eight remaining sections live in [`sections`], whose registry drives both
//! the pointer verification on load and the prologue/sections/footer assembly
//! on save (`SaveWorld_Version2:1167`).

use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};

use crate::binio::{Reader as BinReader, Writer};
use crate::tiledata::WALL_COUNT;
use crate::tile::*;
use crate::world::World;

use sections::SectionData;

pub mod sections;

const FILE_METADATA_SIZE: usize = 20;
/// `SaveFileFormatHeader:1191` / `SaveHeaderPointers:1228`: the version the
/// target release (1.4.6.2) writes. `WorldFile.cs:721` (`num2 > 329`),
/// `GetAllMetadata:198` (`num > 329`) and `ValidateWorld:3048` accept up to
/// 329 inclusive; 1.4.5.8's 326 is obsolete (c3180 / a20-082).
const FORMAT_VERSION: i32 = 329;
/// `SaveWorld_Version2:1169`: eleven section end-offsets.
const SECTION_COUNT: usize = 11;
/// Offset of the pointer table inside the prologue: 4 (version) + 20
/// (metadata) + 2 (count) (`SaveHeaderPointers:1225-1236`).
const POINTER_TABLE_OFFSET: usize = 26;
/// `FileType.World` (`IO/FileType.cs`): the value stored in the metadata head.
const FILE_TYPE_WORLD: u8 = 2;
/// `FileMetadata.MAGIC_NUMBER` (`IO/FileMetadata.cs:8`).
const FILE_METADATA_MAGIC: u64 = 27981915666277746;

/// Ceiling on the tile count a loaded `.wld` may allocate: Terraria's Large
/// world (`8400 x 2400 = 20 160 000` tiles). The C# has no per-axis check, but
/// `WorldGen.clearWorld()` runs inside `LoadWorld`'s try/catch
/// (`WorldFile.cs:708-807`), so a crafted header fails the load instead of
/// aborting the process; rejecting before `World::new`'s eager allocation
/// keeps that contract.
const MAX_WORLD_TILES: i64 = 8400 * 2400;

fn check_world_size(width: i32, height: i32) -> Result<()> {
    if width <= 0 || height <= 0 {
        bail!("implausible world size {width}x{height}");
    }
    let tiles = i64::from(width) * i64::from(height);
    if tiles > MAX_WORLD_TILES {
        bail!("implausible world size {width}x{height} ({tiles} tiles exceeds {MAX_WORLD_TILES})");
    }
    Ok(())
}

/// `WorldFile.CreateMetadata`'s `WorldGeneratorVersion` literal
/// (`IO/WorldFile.cs:607`; `Main.WorldGeneratorVersion` `Main.cs:230`). The
/// reference decompile (1.4.6.2) writes `1413044240385uL`; the port now stamps
/// that exact value (a15-tw04-1 — the old `1400159338497` was 1.4.5.8 drift and
/// `1400159338497` appears nowhere in the reference tree). A world the port
/// *generates* stamps it; a loaded file keeps its own (`LoadHeader:1986`).
pub const WORLD_GENERATOR_VERSION: u64 = 1_413_044_240_385;

/// The created world's identity stamp — `WorldFile.CreateMetadata`
/// (`WorldFile.cs:604-608`): `CreationTime = DateTime.Now` (`:604`, Local-kind
/// `ToBinary`, bit 63 — `clock::local_now_binary`), `WorldGeneratorVersion =
/// 1413044240385uL` (`:607`), `UniqueId = Guid.NewGuid()` (`:608`).
///
/// `WorldId` is NOT stamped here: the C# rolls it mid-generation from
/// `genRand.Next(int.MaxValue)` (`WorldGen.cs:11364`), and the pipeline
/// replays that seeded draw at its C# position (`reset_genvars`, published
/// onto `World.world_id` in the world tail; c3751/c3754).
///
/// The GUID is the port's stand-in for `Guid.NewGuid`: a v4-shaped GUID
/// (version nibble 4, RFC-4122 variant bits) drawn from one clock-seeded
/// `UnifiedRandom` — `Guid.NewGuid` is cryptographic in .NET, which a
/// deterministic port cannot reproduce; the shape and uniqueness-per-save
/// contract are what the file format needs.
pub fn stamp_created_identity(world: &mut World, rng: &mut crate::unified_random::UnifiedRandom) {
    // `:604` `DateTime.Now.ToBinary()`: Local-kind (bit 63) UTC ticks, unlike
    // `LastPlayed`'s `DateTime.UtcNow` (`:1268`, bit 62).
    world.creation_time = crate::clock::local_now_binary();
    world.generator_version = WORLD_GENERATOR_VERSION; // `:603`
    world.unique_id = new_identity_guid(rng); // `:604`
}

/// The port's `Guid.NewGuid` stand-in (see [`stamp_created_identity`]): a
/// v4-shaped GUID drawn from the supplied RNG. Also used for a pre-181
/// `.wld`, whose `LoadHeader` synthesises a fresh GUID (`WorldFile.cs:1988-1995`).
fn new_identity_guid(rng: &mut crate::unified_random::UnifiedRandom) -> [u8; 16] {
    let mut guid = [0u8; 16];
    rng.next_bytes(&mut guid);
    guid[7] = (guid[7] & 0x0F) | 0x40; // version 4
    guid[8] = (guid[8] & 0x3F) | 0x80; // RFC-4122 variant
    guid
}

/// A fresh clock-seeded `UnifiedRandom` — the `new UnifiedRandom()`
/// parameterless ctor's stand-in (`UnifiedRandom.cs:18-21` seeds from
/// `Environment.TickCount`; the port seeds from the Unix clock's low 31
/// bits). Used only for identity rolls, never inside the frozen worldgen
/// contract streams.
pub fn identity_rng() -> crate::unified_random::UnifiedRandom {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seed = (now.as_nanos() & 0x7FFF_FFFF) as i32;
    crate::unified_random::UnifiedRandom::new(seed)
}


pub fn load(path: &Path) -> Result<World> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let created = crate::clock::file_created_binary(path);
    parse_with_created(&data, created)
        .map(|loaded| loaded.world)
        .with_context(|| format!("parsing {}", path.display()))
}

/// `WorldFile.ConvertOldTileEntities`'s re-created tile entity
/// (`WorldFile.cs:1130-1163`): the mannequin `TEDisplayDoll` (with the armour
/// restored from the legacy frames) or the `TEWeaponsRack` (item-less, or the
/// parser's placeholder item). The parser places these in `world.tile_entities`,
/// but the app's `.wld` load applies the file's TileEntities section afterwards
/// (`tile_entities::apply_loaded` replaces the books), so the converted records
/// ride this list to be re-placed by [`apply_old_tile_entities`] (A09-0014).
#[derive(Clone, Debug, PartialEq)]
pub struct OldTileEntity {
    pub kind: crate::tile_entities::TeKind,
    pub x: i16,
    pub y: i16,
    pub data: crate::tile_entities::TeData,
}

/// Re-places `ConvertOldTileEntities`'s converted tile entities
/// (`WorldFile.cs:1130-1163`) after `tile_entities::apply_loaded` rebuilt the
/// books from the file's section records — the C# runs the conversion
/// (`WorldFile.cs:747`) AFTER `LoadWorld_Version2` → `LoadTileEntities`
/// (`:1834`), so a converted mannequin/rack must land in the loaded books
/// alongside the section's entities (A09-0014). A different-kind entity
/// already at the position is kept; the same kind takes the converted payload.
pub fn apply_old_tile_entities(world: &mut World, entities: &[OldTileEntity]) {
    for e in entities {
        match world.tile_entities.get_at(e.x, e.y).map(|t| t.kind) {
            Some(kind) if kind == e.kind => {}
            Some(_) => continue,
            None => {
                world.tile_entities.place_unchecked(e.kind, e.x, e.y);
            }
        }
        if let Some(entity) = world.tile_entities.get_at_mut(e.x, e.y) {
            entity.data = e.data.clone();
        }
    }
}

/// A loaded `.wld` with every section the file carries beside its world —
/// `LoadWorld_Version2`'s two halves in one read.
#[derive(Clone, Debug)]
pub struct LoadedWorld {
    pub world: World,
    /// The eight sections past the tiles (`load_sections`'s output). Empty
    /// when the file's pointer table stops before them.
    pub sections: SectionData,
    /// `WorldFile._versionNumber` (`LoadFileFormatHeader:1932`): the format
    /// version the load-side fix-ups gate on (the chests' `< 115` dresser
    /// pass, `LoadChests:2801-2804`).
    pub version: i32,
    /// `WorldFile.ConvertOldTileEntities`'s old weapons-rack arms
    /// (`WorldFile.cs:1137-1164`) whose item still needs the app-side
    /// `Item.SetDefaults`/`Item.Prefix` pass: `(x, y, raw item type, raw
    /// prefix)` from the legacy frameX rows. The parser stores a non-RNG
    /// placeholder on the entity; the app load runs the exact registry +
    /// `Main.rand` prefix roll over this list.
    pub old_rack_items: Vec<(i16, i16, i32, i32)>,
    /// `ConvertOldTileEntities`'s re-created mannequin dolls and weapon racks
    /// (`WorldFile.cs:1130-1163`, every converted entity — item-less racks
    /// included). Re-placed after the app's `tile_entities::apply_loaded` via
    /// [`apply_old_tile_entities`] (A09-0014).
    pub old_tile_entities: Vec<OldTileEntity>,
}

/// [`load`] plus [`load_sections`] over the one read — the app's load entry
/// for a retail `.wld` (the native `.trwld` carries these states elsewhere).
pub fn load_with_sections(path: &Path) -> Result<LoadedWorld> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let created = crate::clock::file_created_binary(path);
    parse_with_created(&data, created)
        .with_context(|| format!("parsing {}", path.display()))
}

/// The 20-byte `Re-Logic` file header (`IO/FileMetadata.cs:22-27`): magic +
/// file type, revision counter, flags (bit 0 = favorite).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileMetadata {
    pub ty: u8,
    pub revision: u32,
    pub favorite: bool,
}

impl FileMetadata {
    fn world(revision: u32) -> Self {
        Self::world_with_favorite(revision, false)
    }

    fn world_with_favorite(revision: u32, favorite: bool) -> Self {
        Self {
            ty: FILE_TYPE_WORLD,
            revision,
            favorite,
        }
    }

    /// `FileMetadata.Write` (`IO/FileMetadata.cs:22-27`).
    fn to_bytes(self) -> [u8; FILE_METADATA_SIZE] {
        let mut b = [0u8; FILE_METADATA_SIZE];
        b[0..8].copy_from_slice(&(FILE_METADATA_MAGIC | (u64::from(self.ty) << 56)).to_le_bytes());
        b[8..12].copy_from_slice(&self.revision.to_le_bytes());
        b[12..20].copy_from_slice(&u64::from(self.favorite).to_le_bytes());
        b
    }
}

/// The `.wld` prologue: version, metadata, the section table (end offsets) and
/// the importance bitmap — everything a reader needs before the sections
/// (`LoadFileFormatHeader:1928`).
pub struct SectionTable<'a> {
    data: &'a [u8],
    version: i32,
    /// Section end offsets (`LoadFileFormatHeader:1949-1954`): `pointers[i]` is
    /// where section i ends (= where section i+1 starts).
    pointers: Vec<usize>,
    /// `Main.tileFrameImportant` (`LoadFileFormatHeader:1955-1974`).
    importance: Vec<bool>,
    metadata: FileMetadata,
}

impl<'a> SectionTable<'a> {
    /// Reads the prologue. Behavior-identical to the inline header parsing this
    /// replaced: same reads, same bails.
    pub fn open(data: &'a [u8]) -> Result<Self> {
        let mut r = Reader::new(data);

        // --- file format header ---------------------------------------------
        let version = r.i32()?;
        // `WorldFile.cs:715-727`: the loader dispatches on the version —
        // `num2 <= 0 -> StatusID.UnknownError`, `num2 > 329 ->
        // StatusID.LaterVersion`, `num2 > 87 -> LoadWorld_Version2`, else
        // `LoadWorld_Version1_Old_BeforeRelease88` (the pre-88 stream has no
        // metadata block and no section table, so `parse_with_created` routes
        // it to `load_old_world` BEFORE this v2 prologue reader). A direct
        // caller of `SectionTable::open` on an old-format stream is refused.
        if version <= 0 {
            bail!("unsupported world format {version} (UnknownError)");
        }
        if version <= 87 {
            bail!("world format {version} is pre-release-88 (no v2 section table)");
        }
        // `WorldFile.cs:721`: a later-version file is rejected outright
        // (`num2 > 329` -> `StatusID.LaterVersion`; `GetAllMetadata:198` and
        // `ValidateWorld:3048` carry the same 329 ceiling). `FORMAT_VERSION`
        // is 329 (1.4.6.2's `SaveFileFormatHeader:1191`), so v327..329 load
        // and v330+ is refused instead of being walked with a shifted tail.
        if version > FORMAT_VERSION {
            bail!("world format {version} is from a later version (max {FORMAT_VERSION})");
        }
        // A pre-135 file has no metadata block; the C# stamps the current
        // settings instead of leaving the type unset (`LoadFileFormatHeader:1945-1948`
        // `FileMetadata.FromCurrentSettings(FileType.World)` = World/0/not favorite).
        let mut metadata = FileMetadata::world(0);
        if version >= 135 {
            let at = r.0.pos();
            r.skip(FILE_METADATA_SIZE)?;
            // `FileMetadata.Read` (`FileMetadata.cs:56-81`): the low 56 bits
            // must be the Re-Logic magic and the top byte a known FileType.
            // `LoadFileFormatHeader:1934-1943` turns a FormatException into a
            // failed load, so a foreign/spliced header is a hard reject (D1-10).
            let raw = &data[at..at + FILE_METADATA_SIZE];
            let word = u64::from_le_bytes(raw[0..8].try_into().unwrap());
            if (word & 0x00FF_FFFF_FFFF_FFFF) != FILE_METADATA_MAGIC {
                bail!("not a Re-Logic file format");
            }
            let ty = (word >> 56) as u8;
            if ty != FILE_TYPE_WORLD {
                bail!("expected world file type {FILE_TYPE_WORLD}, found {ty}");
            }
            metadata = FileMetadata {
                ty,
                revision: u32::from_le_bytes(raw[8..12].try_into().unwrap()),
                favorite: u64::from_le_bytes(raw[12..20].try_into().unwrap()) & 1 == 1,
            };
        }

        let section_count = r.i16()?;
        if section_count < 0 {
            // A crafted file can put a negative count here; `as usize` would
            // turn it into a huge capacity and panic.
            bail!("implausible section count {section_count}");
        }
        let mut pointers = Vec::with_capacity(section_count as usize);
        for _ in 0..section_count {
            pointers.push(r.i32()? as usize);
        }

        let tile_type_count = r.u16()? as usize;
        let mut importance = vec![false; tile_type_count];
        let mut bit: u8 = 0;
        let mut mask: u8 = 128;
        for i in 0..tile_type_count {
            if mask == 128 {
                bit = r.u8()?;
                mask = 1;
            } else {
                mask <<= 1;
            }
            importance[i] = bit & mask == mask;
        }

        // `LoadWorld_Version2:1793-1796`: the file-format header must end
        // exactly at pointer 0 (an empty table still bails in `parse`).
        if let Some(want) = pointers.first() {
            if *want != r.0.pos() {
                bail!(
                    "bad section pointer 0: header ends at {}, table says {want}",
                    r.0.pos()
                );
            }
        }

        Ok(Self {
            data,
            version,
            pointers,
            importance,
            metadata,
        })
    }

    /// The format version the file was written with (`_versionNumber`).
    pub fn version(&self) -> i32 {
        self.version
    }

    /// The file's `FileMetadata` (`Main.WorldFileMetadata`,
    /// `WorldFile.cs:1936`).
    pub fn metadata(&self) -> FileMetadata {
        self.metadata
    }
}

pub fn parse(data: &[u8]) -> Result<World> {
    parse_with_created(data, None).map(|loaded| loaded.world)
}

/// [`parse`] plus every section the file carries
/// (`LoadWorld_Version2:1786-1879`): the world first, then the section codecs
/// over the same bytes — one file read, in the C#'s order.
pub fn parse_with_sections(data: &[u8]) -> Result<LoadedWorld> {
    parse_with_created(data, None)
}

fn parse_with_created(data: &[u8], created: Option<i64>) -> Result<LoadedWorld> {
    if data.len() < 4 {
        bail!("unexpected end of file at offset 0");
    }
    let version = i32::from_le_bytes(data[0..4].try_into().unwrap());
    // `WorldFile.LoadWorld:715-728`: the version dispatch.
    //   num2 <= 0  -> StatusID.UnknownError
    //   num2 > 329 -> StatusID.LaterVersion
    //   num2 > 87  -> LoadWorld_Version2
    //   else       -> LoadWorld_Version1_Old_BeforeRelease88 (`:3485`)
    if version <= 0 {
        bail!("unsupported world format {version} (UnknownError)");
    }
    if version > FORMAT_VERSION {
        bail!("world format {version} is from a later version (max {FORMAT_VERSION})");
    }
    if version <= 87 {
        return load_old_world(data, version, created);
    }
    let mut table = SectionTable::open(data)?;
    parse_table(&mut table, created)
}

/// The shared body of [`parse`]/[`parse_with_sections`]: the world sections
/// (header, tiles), the pointer sanity walk, then the load side of the
/// section table. `table.importance` (the file's own bitmap) keys the tile
/// decoder only; the persistent `World.frame_important` mirror is seeded from
/// the compiled table (`Main.tileFrameImportant`, B3).
fn parse_table(table: &mut SectionTable<'_>, created: Option<i64>) -> Result<LoadedWorld> {
    let data = table.data;
    let version = table.version;

    // --- header section ----------------------------------------------------
    if table.pointers.is_empty() {
        bail!("world has no section table");
    }
    let mut r = Reader::new(data);
    r.seek(table.pointers[0])?;
    let name = r.string()?;
    let mut seed = 0u64;
    let mut seed_text = String::new();
    let mut generator_version = 0u64;
    let mut unique_id = [0u8; 16];
    if version >= 179 {
        // `Main.ActiveWorldFileData.SeedText` (`WorldFileData.cs:83`; read at
        // `WorldFile.cs:1984`): the
        // v179 arm stored an i32, every later arm a string. The raw text is
        // kept verbatim on `World.seed_text` (D1-2, via `set_seed_text` below)
        // and `seed` derives from it through `TranslateSeed` (the next block);
        // the text also feeds `FixEndlessRainWorlds`'s `ParseSecretSeedCodes`
        // walk (W4-f45 final).
        seed_text = if version == 179 {
            // v179 stored the seed as an i32 (`LoadHeader:1984`).
            r.i32()?.to_string()
        } else {
            r.string()?
        };
        // D1-2: `WorldFileData.SetSeed`/`TranslateSeed` (`WorldFileData.cs:
        // 380-397`) is `int.TryParse` + `Math.Abs` (`int.MinValue` ->
        // `int.MaxValue`), else `Crc32(text)`. `seeds::translate_seed` is that
        // exact function (it trims the `NumberStyles.Integer` whitespace and
        // hashes the raw text on failure), so a numeric string outside the i32
        // range is CRC-32 here just as in C# — never the bare u64 value. The
        // raw text stays verbatim on `World.seed_text` (assigned below).
        seed = crate::seeds::translate_seed(&seed_text) as u32 as u64;
        generator_version = r.u64()?;
    }
    if version >= 181 {
        for b in &mut unique_id {
            *b = r.u8()?;
        }
    } else {
        // `LoadHeader:1988-1995`: a pre-181 file has no stored GUID; the C#
        // synthesises `Guid.NewGuid()` (D1-12). Two old worlds otherwise
        // share the all-zero id.
        unique_id = new_identity_guid(&mut identity_rng());
    }
    let world_id = r.i32()?;
    // `WorldFile.cs:1997-2003`: the four bounds are read off the header, then
    // `WorldGen.clearWorld()` calls `setWorldSize` (`WorldGen.cs:6497-6503`),
    // which overwrites right/bottom with `maxTilesX * 16` / `maxTilesY * 16`.
    // Left/top stay verbatim (A05-0199).
    let left = r.i32()?;
    let _right = r.i32()?;
    let top = r.i32()?;
    let _bottom = r.i32()?;
    let height = r.i32()?;
    let width = r.i32()?; // yes: Y before X in the file
    // `LoadHeader:2001-2003`: the C# stores `Main.maxTilesY`/`Main.maxTilesX`
    // verbatim and calls `WorldGen.clearWorld()`. The tile count is bounded
    // (`MAX_WORLD_TILES`) before `World::new`'s eager allocation; a crafted
    // header then returns Err like the C# catchable load failure instead of
    // panicking/aborting.
    check_world_size(width, height)?;

    let mut world = World::new(name, width, height);
    // `WorldGen.clearWorld` (`WorldGen.cs:6980-6983`): `LoadHeader` resets the
    // four pre-hardmode tiers to -1 before `LoadWorldFlags`; a pre-140 file's
    // flags reader returns before its own reset arm (`flags.rs`), so seed the
    // quartet here and let `check_saved_ore_tiers` re-derive it.
    world.ore_tiers.copper = -1;
    world.ore_tiers.iron = -1;
    world.ore_tiers.silver = -1;
    world.ore_tiers.gold = -1;
    world.bounds = Some([left, width * 16, top, height * 16]);
    // `LoadFileFormatHeader:1936/1947`: `Main.WorldFileMetadata` is the
    // file's metadata (or `FromCurrentSettings` for a pre-135 file) and is
    // kept in memory across saves (A05-0201).
    world.wld_metadata = Some(table.metadata());
    world.seed = seed;
    // `LoadWorld:729-739`: a pre-141 file carries no CreationTime in its
    // header — the loader stamps the file's OS creation time (the port's Utc
    // stand-in); with no path (in-memory parse) the C# cloud arm's
    // `DateTime.Now` stand-in applies (D1-13).
    if version < 141 {
        world.creation_time = created.unwrap_or_else(crate::clock::local_now_binary);
    }
    // D1-2: the seed text rides the header verbatim, so a text seed survives a
    // `.wld` re-save (`WorldFile.cs:1241` writes it back unchanged). The text
    // is authoritative even when empty: pre-179 headers load `SetSeedToEmpty`
    // (`WorldFileData.cs:357/378`), so the writer must emit `""`, not `"0"`.
    world.set_seed_text(seed_text.clone());
    world.generator_version = generator_version;
    world.unique_id = unique_id;
    world.world_id = world_id;
    load_header_flags(&mut r, &mut world, version)?;
    // `WorldFile.FixEndlessRainWorlds` (`WorldFile.cs:3332-3340`, called from
    // `LoadWorldFlags:2156` right after the rain triple): a v<=317 file whose
    // saved rain time ran a year or more (5184000 ticks) and whose seed text
    // does NOT carry the rainsForAYear secret gets its rain snapshot cleared —
    // the endless-rain bug worlds saved before the fix. The C# runs it on the
    // `_temp*` fields before anything else reads them; the port's flags walk
    // lands the triple in `World`, and nothing between `:2156` and the end of
    // the walk touches it, so the post-walk position is byte-equivalent.
    fix_endless_rain_worlds(&mut world, version, &seed_text);
    // `LoadWorld_Version2:1798-1801`: the header must end exactly at pointer 1.
    expect_section_end(&r, &table.pointers, 1)?;

    // --- tile section ------------------------------------------------------
    if table.pointers.len() < 2 {
        bail!("world has no tile section");
    }
    r.seek(table.pointers[1])?;
    load_tiles(&mut r, &mut world, &table.importance, version)?;
    expect_section_end(&r, &table.pointers, 2)?;
    // The sections past the tiles: pointer sanity (a pointer past EOF or going
    // backwards is a hard reject); `load_sections` re-checks each pointer it
    // walks below (`LoadWorld_Version2:1793-1878`'s end-offset assertions).
    skip_sections(&r, &table)?;

    // --- the eight sections past the tiles (`LoadWorld_Version2:1802-1878`) --
    let sections = load_sections_checked(table, &world.name, world.world_id)?;

    // `Main.tileFrameImportant` (`Main.cs:1429`, filled at `:7232+`) is the
    // persistent truth: `LoadFileFormatHeader` reads the file's bitmap into a
    // LOCAL array that only keys the tile decoder (`WorldFile.cs:1955-1974`,
    // passed to `LoadWorldTiles(reader, importance)` at `:1802`), while
    // `SaveFileFormatHeader` writes the compiled table (`:1187-1223`). Mirror the
    // compiled table, not the file's per-version bitmap — otherwise a stale
    // bitmap would drive the next save and every runtime `frame_important`
    // test (B3).
    world.frame_important = (0..crate::tiledata::TILE_COUNT)
        .map(|kind| crate::tileobject::frame_important(kind as u16))
        .collect();
    // `WorldFile.LoadWorld_LastMinuteFixes` (`WorldFile.cs:1881-1888`): a
    // pre-258 file still stores Illuminant as paint id 31 — the load converts
    // it to the Glow-coating bits before anything draws or lights the world
    // (W4-g79; the tile pass reads `fullbright_block`, not paint 31).
    if version < 258 {
        convert_illuminant_paint_to_new_field(&mut world);
    }
    // `WorldFile.cs:746`: `CheckSavedOreTiers` runs after a successful load —
    // a pre-216 file (or a -1 quartet) re-derives the four metals from the
    // tiles. `spawnTileY` keeps the file's value (`LoadWorldFlags:2095`); the
    // old `compute_spawn_y` override was a deviation, removed with S1-J-3b.
    check_saved_ore_tiers(&mut world);
    // `WorldFile.cs:747-748` (inside `LoadWorld`, not `LastMinuteFixes`): the
    // old-tile-entity conversion, then the transient-tile cleanup
    // (D1-18/D1-17), in the C# order.
    let mut old_rack_items = Vec::new();
    let old_tile_entities = convert_old_tile_entities(&mut world, &mut old_rack_items);
    clear_temp_tiles(&mut world);
    Ok(LoadedWorld {
        world,
        sections,
        version,
        old_rack_items,
        old_tile_entities,
    })
}

/// `WorldFile.LoadWorld_Version1_Old_BeforeRelease88` (`WorldFile.cs:3485-4018`):
/// the pre-release-88 serial format — one sequential stream with no metadata
/// block and no section table (header, flags, raw column-major tiles, chests,
/// signs, NPCs, the v31..83 legacy NPC-name strings and the v7+ footer
/// confirmation). The C# dispatches here when `1 <= version <= 87` (`:727`).
/// The port returns the same `World` plus the chest/sign/NPC records in
/// `SectionData`; the old format has no tile-entity, pressure-plate,
/// town-room, bestiary or creative-powers sections.
///
/// RNG stand-in: the pre-63 moon roll, pre-60 cave rolls, pre-60 cloud
/// countdown, pre-62 weather roll and pre-67 sunflower frame roll come from
/// the process-global `WorldGen.genRand` in C# (not reproducible run to run;
/// the old format stores no seed). The port feeds one deterministic
/// `UnifiedRandom::new(0)` through those branches in the same C# order.
///
/// Legacy approximations (none changes the stream cursor):
/// - the v31..83 `NPC.setNPCName` strings are stored on `WldNpcs::legacy_names`
///   and applied by the app glue (`tr_app::npc::from_wld`).
/// (`WorldGen.tileCounts` / `AddUpAlignmentCounts` ARE accumulated here, per
/// `WorldFile.cs:3846-3876`, seeding the runtime census — A06-0004.)
fn load_old_world(data: &[u8], version: i32, created: Option<i64>) -> Result<LoadedWorld> {
    let mut r = Reader::new(data);
    r.seek(4)?; // the dispatcher already read the version i32

    // `:3493-3500`: the world head.
    let world_name = r.string()?;
    let world_id = r.i32()?;
    let left = r.i32()?;
    let _right = r.i32()?;
    let top = r.i32()?;
    let _bottom = r.i32()?;
    let height = r.i32()?; // maxTilesY
    let width = r.i32()?; // maxTilesX
    // `:3499-3500`: stored verbatim, then `WorldGen.clearWorld()` — same
    // `MAX_WORLD_TILES` guard as `LoadHeader:2001-2003`.
    check_world_size(width, height)?;
    // `:3501-3508`: GameMode bool from 112 (expert = 1, else classic).
    let game_mode = if version >= 112 {
        i32::from(r.bool()?)
    } else {
        0
    };
    // The process-global `WorldGen.genRand` stand-in (see the doc comment).
    let mut gen_rand = crate::unified_random::UnifiedRandom::new(0);
    // `:3509-3516`: moonType byte from 63, else RandomizeMoonState (Next(9)).
    let moon_type = if version >= 63 {
        r.u8()?
    } else {
        gen_rand.next_max(9) as u8
    };

    let mut world = World::new(world_name.clone(), width, height);
    // `WorldGen.clearWorld` (`WorldGen.cs:6980-6983`, called at
    // `WorldFile.cs:3517`): the quartet starts at -1 so the post-load
    // `check_saved_ore_tiers` re-derives it from the tile counts.
    world.ore_tiers.copper = -1;
    world.ore_tiers.iron = -1;
    world.ore_tiers.silver = -1;
    world.ore_tiers.gold = -1;
    world.world_id = world_id;
    // `WorldGen.clearWorld` → `setWorldSize` (`WorldGen.cs:6497-6503`, called
    // at `WorldFile.cs:3517`) normalizes right/bottom; left/top stay as read
    // (A05-0199).
    world.bounds = Some([left, width * 16, top, height * 16]);
    world.game_mode = game_mode;
    world.moon_type = moon_type;
    // `WorldFile.cs:729-739`: a pre-141 file takes the OS creation time (Utc
    // stand-in); old-format files store no seed/GUID/generator version, and
    // `GetAllMetadata:223-235` leaves them `SetSeedToEmpty` + `Guid.Empty` +
    // 0 (the old loader does not run `LoadHeader`'s `Guid.NewGuid`).
    world.creation_time = created.unwrap_or_else(crate::clock::local_now_binary);
    world.set_seed_text("");

    // `:3518-3527`: treeX/treeStyle from 44 (WorldGen.clearWorld runs before).
    if version >= 44 {
        for slot in &mut world.tree_x {
            *slot = r.i32()?;
        }
        for slot in &mut world.tree_style {
            *slot = r.i32()?;
        }
    }
    // `:3528-3547`: cave backgrounds from 60 (jungle/hell from 61), else
    // WorldGen.RandomizeCaveBackgrounds().
    if version >= 60 {
        for slot in &mut world.cave_back_x[..3] {
            *slot = r.i32()?;
        }
        for slot in &mut world.cave_back_style {
            *slot = r.i32()?;
        }
        world.ice_back_style = r.i32()?;
        if version >= 61 {
            world.jungle_back_style = r.i32()?;
            world.hell_back_style = r.i32()?;
        }
    } else {
        let rolled = crate::worldgen::cave_bg::randomize_cave_backgrounds(
            &mut gen_rand,
            width,
            world.cave_back_style,
        );
        world.cave_back_x = rolled.cave_back_x;
        world.cave_back_style = rolled.cave_back_style;
        world.ice_back_style = i32::from(rolled.ice_back_style);
        world.jungle_back_style = i32::from(rolled.jungle_back_style);
        world.hell_back_style = i32::from(rolled.hell_back_style);
    }

    // `:3548-3560`: spawn/layers/time/moon snapshot; eclipse from 70.
    world.spawn_x = r.i32()?;
    world.spawn_y = r.i32()?;
    world.world_surface = r.f64()?;
    world.rock_layer = r.f64()?;
    world.time = r.f64()?;
    world.day_time = r.bool()?;
    world.moon_phase = r.i32()?;
    world.blood_moon = r.bool()?;
    if version >= 70 {
        world.eclipse = r.bool()?;
    }
    // `:3561-3570`: dungeon anchor; crimson from 56.
    world.dungeon_x = r.i32()?;
    world.dungeon_y = r.i32()?;
    world.crimson = if version >= 56 { r.bool()? } else { false };

    // `:3571-3623`: the downed/saved flag block, each gate as the C# reads it.
    world.downed_eoc = r.bool()?; // downedBoss1
    world.downed_eow = r.bool()?; // downedBoss2
    world.downed_skeletron = r.bool()?; // downedBoss3
    if version >= 66 {
        world.downed_queen_bee = r.bool()?;
    }
    if version >= 44 {
        world.downed_mech_boss1 = r.bool()?;
        world.downed_mech_boss2 = r.bool()?;
        world.downed_mech_boss3 = r.bool()?;
        world.downed_mech_boss_any = r.bool()?;
    }
    if version >= 64 {
        world.downed_plant_boss = r.bool()?;
        world.downed_golem = r.bool()?;
    }
    if version >= 29 {
        world.saved_goblin = r.bool()?;
        world.saved_wizard = r.bool()?;
        if version >= 34 {
            world.saved_mech = r.bool()?;
            if version >= 80 {
                world.saved_stylist = r.bool()?;
            }
        }
        if version >= 129 {
            world.saved_tax_collector = r.bool()?;
        }
        if version >= 201 {
            world.saved_golfer = r.bool()?;
        }
        world.downed_goblins = r.bool()?;
    }
    if version >= 32 {
        world.downed_clown = r.bool()?;
    }
    if version >= 37 {
        world.downed_frost = r.bool()?;
    }
    if version >= 56 {
        world.downed_pirates = r.bool()?;
    }

    // `:3624-3635`: orbs/meteor/count; altar + hardMode from 23; invasion.
    world.shadow_orb_smashed = r.bool()?;
    world.spawn_meteor = r.bool()?;
    world.shadow_orb_count = r.u8()? as i32;
    if version >= 23 {
        world.altars_smashed = r.i32()?;
        world.hard_mode = r.bool()?;
    }
    world.invasion_delay = r.i32()?;
    world.invasion_size = r.i32()?;
    world.invasion_type = r.i32()?;
    world.invasion_goblins = world.invasion_type == 1;
    world.invasion_x = r.f64()?;
    // `:3636-3645`: sundial from 113; rain triple from 53.
    if version >= 113 {
        world.sundial_cooldown = r.u8()?;
    }
    if version >= 53 {
        world.raining = r.bool()?;
        world.rain_time = r.i32()?;
        world.max_raining = r.f32()?;
    }
    // `:3646-3663`: the hardmode ore trio (>=54), or the legacy fallbacks.
    if version >= 54 {
        world.ore_tiers.cobalt = r.i32()?;
        world.ore_tiers.mythril = r.i32()?;
        world.ore_tiers.adamantite = r.i32()?;
    } else if version >= 23 && world.altars_smashed == 0 {
        world.ore_tiers.cobalt = -1;
        world.ore_tiers.mythril = -1;
        world.ore_tiers.adamantite = -1;
    } else {
        world.ore_tiers.cobalt = 107;
        world.ore_tiers.mythril = 108;
        world.ore_tiers.adamantite = 111;
    }

    // `:3664-3700`: the legacy style bytes (>=55: style..style3, >=60:
    // style4..style8) then the thirteen setBG assignments.
    let mut style = 0i32;
    let mut style2 = 0i32;
    let mut style3 = 0i32;
    let mut style4 = 0i32;
    let mut style5 = 0i32;
    let mut style6 = 0i32;
    let mut style7 = 0i32;
    let mut style8 = 0i32;
    let style9 = 0i32;
    let style10 = 0i32;
    if version >= 55 {
        style = r.u8()? as i32;
        style2 = r.u8()? as i32;
        style3 = r.u8()? as i32;
    }
    if version >= 60 {
        style4 = r.u8()? as i32;
        style5 = r.u8()? as i32;
        style6 = r.u8()? as i32;
        style7 = r.u8()? as i32;
        style8 = r.u8()? as i32;
    }
    // setBG(0, style), setBG(1, style2) .. setBG(9, style10), then
    // setBG(10..12, style) — treeBG1..4 all take `style`.
    world.forest_bg_styles = [style as u8; 4];
    world.corrupt_bg_style = style2 as u8;
    world.jungle_bg_style = style3 as u8;
    world.snow_bg_style = style4 as u8;
    world.hallow_bg_style = style5 as u8;
    world.crimson_bg_style = style6 as u8;
    world.desert_bg_style = style7 as u8;
    world.ocean_bg_style = style8 as u8;
    world.mushroom_bg_style = style9 as u8;
    world.underworld_bg_style = style10 as u8;

    // `:3701-3726`: cloud countdown (>=60, else -genRand.Next(8640, 86400)),
    // clouds/wind (>=62, else RandomizeWeather()).
    if version >= 60 {
        world.cloud_bg_active = r.i32()?;
    } else {
        world.cloud_bg_active = -gen_rand.next_range(8640, 86400);
    }
    if version >= 62 {
        world.num_clouds = r.i16()? as i32;
        world.wind_speed_target = r.f32()?;
    } else {
        let (num_clouds, wind) = crate::worldgen::randomize_weather(&mut gen_rand);
        world.num_clouds = num_clouds;
        world.wind_speed_target = wind;
    }

    // `:3727-3875`: the raw column-major tile stream. Every record is a full
    // tile description (not the v2 header chain), followed — from 25 — by an
    // i16 run count whose rows copy the origin tile (`Tile.CopyFrom`).
    let tile_count = crate::tiledata::TILE_COUNT;
    for x in 0..width {
        let mut y = 0;
        while y < height {
            let mut tile = Tile::default();
            let mut extras = 0u8;
            let mut wires = sections::tiles::WireBits::default();
            // `:3734`: `int num2 = -1` — the active kind folded into
            // `WorldGen.tileCounts` (`:3846-3865`, A06-0004).
            let mut num2: i32 = -1;

            // `:3735-3785`: the active block.
            if r.bool()? {
                tile.flags |= FLAG_ACTIVE;
                let kind = if version <= 77 { r.u8()? as u16 } else { r.u16()? };
                tile.kind = kind;
                num2 = kind as i32;
                if tile.kind == 127 || tile.kind == 504 {
                    tile.flags &= !FLAG_ACTIVE;
                }
                if version < 72 && matches!(tile.kind, 35 | 36 | 170 | 171 | 172) {
                    tile.frame_x = r.i16()?;
                    tile.frame_y = r.i16()?;
                } else {
                    if kind as usize >= tile_count {
                        bail!("tile {kind} outside the frame-important table at ({x}, {y})");
                    }
                    if crate::tileobject::frame_important(kind) {
                        if version < 28 && kind == 4 {
                            tile.frame_x = 0;
                            tile.frame_y = 0;
                        } else if version < 40 && kind == 19 {
                            tile.frame_x = 0;
                            tile.frame_y = 0;
                        } else if version < 195 && kind == 49 {
                            tile.frame_x = 0;
                            tile.frame_y = 0;
                        } else {
                            tile.frame_x = r.i16()?;
                            tile.frame_y = r.i16()?;
                            if tile.kind == 144 {
                                tile.frame_y = 0;
                            }
                        }
                    } else {
                        tile.frame_x = -1;
                        tile.frame_y = -1;
                    }
                }
                if version >= 48 && r.bool()? {
                    // `:3781-3784`: `tile.color(fileIO.ReadByte())` — the raw
                    // byte's high bits land in `sTileHeader` (`Tile.cs:584-587`),
                    // same as the v2 loader.
                    let paint = r.u8()?;
                    apply_tile_color(&mut tile, &mut wires, paint);
                }
            }
            if version <= 25 {
                let _ = r.bool()?; // `:3786-3789`: an unused legacy bool
            }
            // `:3790-3801`: the wall + wall paint.
            if r.bool()? {
                tile.wall = r.u8()? as u16;
                if tile.wall as usize >= WALL_COUNT {
                    tile.wall = 0;
                }
                if version >= 48 && r.bool()? {
                    // `:3797-3800`: `tile.wallColor(fileIO.ReadByte())` — low
                    // 5 bits wall paint, bits 5..6 liquid kind, bit 7 wire4
                    // (`Tile.cs:335-343`), not the coatings (c3184).
                    let wall_paint = r.u8()?;
                    apply_wall_color(&mut tile, &mut extras, &mut wires, wall_paint);
                }
            }
            // `:3802-3810`: liquid amount + lava/honey booleans
            // (`Tile.lava(bool)`/`Tile.honey(bool)`, `Tile.cs:345-394`: the
            // true arm sets the 2-bit kind, the false arm clears only its bit).
            if r.bool()? {
                tile.liquid = r.u8()?;
                let lava = r.bool()?;
                let code = liquid_code(&tile);
                set_liquid_code(&mut tile, if lava { 1 } else { code & !1 });
                if version >= 51 {
                    let honey = r.bool()?;
                    let code = liquid_code(&tile);
                    set_liquid_code(&mut tile, if honey { 2 } else { code & !2 });
                }
            }
            // `:3811-3819`: wires (`Tile.wire(bool)`/`wire2(bool)`/`wire3(bool)`:
            // the bool sets OR clears the bit; `Tile.cs:623-672`).
            if version >= 33 {
                wires.red = r.bool()?;
            }
            if version >= 43 {
                wires.blue = r.bool()?;
                wires.green = r.bool()?;
            }
            // `:3820-3835`: half brick (>=41) + slope (>=49), both only kept
            // for `TileID.Sets.SaveSlopes[type]`.
            if version >= 41 {
                let half_brick = r.bool()?;
                if half_brick && crate::worldgen::save_slopes(tile.kind as i32) {
                    tile.flags |= FLAG_HALF_BRICK;
                }
                if version >= 49 {
                    let slope = r.u8()?;
                    if crate::worldgen::save_slopes(tile.kind as i32) {
                        tile.set_slope(slope);
                    }
                }
            }
            // `:3836-3840`: actuator + inactive. `Tile.actuator(bool)`/
            // `Tile.inActive(bool)` (`Tile.cs:611-621`, `:696-706`) SET or
            // CLEAR the bit, so a raw color byte's 0x40 bit is cleared again
            // when the following bool is false.
            if version >= 42 {
                if r.bool()? {
                    tile.flags |= FLAG_ACTUATOR;
                } else {
                    tile.flags &= !FLAG_ACTUATOR;
                }
                if r.bool()? {
                    tile.flags |= FLAG_INACTIVE;
                } else {
                    tile.flags &= !FLAG_INACTIVE;
                }
            }
            // `:3841-3845`: the run count (zero before 25).
            let num3 = if version >= 25 {
                r.i16()? as i32
            } else {
                0
            };
            // `:3846-3865` folds the record into `WorldGen.tileCounts`
            // (`num2` is the active kind even when 127/504 cleared the active
            // flag above, matching the C# — A06-0004).
            world.count_tile_run(if num2 < 0 { u16::MAX } else { num2 as u16 }, y, num3);
            let copies = if num3 > 0 {
                if y + num3 >= height {
                    bail!("tile run at ({x}, {y}) overflows the column (height {height})");
                }
                num3
            } else {
                0
            };
            // `:3866-3873`: the origin tile and its CopyFrom run (the port's
            // extras byte and wire table travel with the copy, like
            // `load_tiles` does for the v2 run).
            for k in 0..=copies {
                let idx = world.index(x, y + k);
                world.tiles[idx] = tile;
                if extras != 0 {
                    world.set_extras_at(idx, extras);
                }
                wires.apply_to(&mut world, x, y + k);
            }
            y += copies + 1;
        }
    }
    // `:3876`: `WorldGen.AddUpAlignmentCounts(clearCounts: true)` — seeds the
    // runtime census totals from the loaded grid (A06-0004).
    world.add_up_alignment_counts(true);
    // `:3876-3884`: the legacy tile fix-ups.
    if version < 67 {
        fix_old_sunflowers(&mut world, &mut gen_rand);
    }
    if version < 72 {
        fix_old_chands(&mut world);
    }

    // `:3885-3930`: 1000 chest slots. C# reads only the first 20 items below
    // v58 (`num6`); the rest of the 40-slot chest stays air.
    //
    // A05-0200: `Chest.CreateWorldChest(l, x, y)` writes `Main.chest[l]`
    // (`:3899`), so the record index IS the array slot. Absent records below a
    // present one materialize as the app's tombstone shape (`(i32::MIN,
    // i32::MIN)`, `max_items == 0`) — `chest::from_wld_v1_with_rng` maps them
    // to `WorldChest` removed slots, and `to_wld` compacts on save like
    // `SaveChests`. Trailing tombstones are never pushed (no slot exists).
    let chest_cap = sections::chests::DEFAULT_MAX_ITEMS as usize;
    let mut chests: Vec<sections::WldChest> = Vec::new();
    for slot in 0..1000usize {
        if !r.bool()? {
            continue;
        }
        let x = r.i32()?;
        let y = r.i32()?;
        let name = if version >= 85 {
            trim_user_string(&r.string()?, 20)
        } else {
            String::new()
        };
        let read_slots = if version < 58 { 20usize } else { chest_cap };
        let mut slots = vec![sections::WldChestSlot::default(); chest_cap];
        for m in 0..read_slots {
            let stack = if version < 59 {
                r.u8()? as i16
            } else {
                r.i16()?
            };
            if stack <= 0 {
                continue;
            }
            let mut kind = 0i32;
            if version >= 38 {
                kind = r.i32()?;
            } else {
                // `ItemID.FromLegacyName` (`ID/ItemID.cs:14654-14718`): resolve
                // the legacy name to its item type; unknown names load as air.
                let legacy_name = r.string()?;
                kind = sections::chests::legacy_item_kind(&legacy_name, version);
            }
            let prefix = if version >= 36 { r.u8()? } else { 0 };
            slots[m] = sections::WldChestSlot {
                stack,
                kind,
                prefix,
            };
        }
        while chests.len() < slot {
            chests.push(sections::WldChest {
                x: i32::MIN,
                y: i32::MIN,
                max_items: 0,
                ..Default::default()
            });
        }
        chests.push(sections::WldChest {
            x,
            y,
            name,
            max_items: sections::chests::DEFAULT_MAX_ITEMS,
            slots,
        });
    }

    // `:3931-3946`: 1000 sign slots; a record survives only on an active
    // 55/85 tile (the C# writes `Main.sign[n]` only in that arm).
    //
    // A05-0200: `Main.sign[n]` (`:3940-3943`) keeps the record index `n`;
    // skipped records and invalid-tile records leave null holes. Fill the
    // lower silent slots with an out-of-world sentinel (`x = y = i32::MIN`)
    // so `signs::apply_loaded` rebuilds the same slot-for-slot store (it
    // drops the sentinel to `None`). Trailing holes are never pushed.
    let mut signs: Vec<sections::WldSign> = Vec::new();
    for slot in 0..1000usize {
        if !r.bool()? {
            continue;
        }
        let text = r.string()?;
        let x = r.i32()?;
        let y = r.i32()?;
        let is_sign = match world.tile(x, y) {
            Some(t) => t.active() && (t.kind == 55 || t.kind == 85),
            // `:3938` indexes `Main.tile[num9, num10]` directly: an out-of-range
            // coordinate throws and fails the load, it does not drop the sign.
            None => bail!("old-format sign at ({x}, {y}) is outside the world"),
        };
        if is_sign {
            while signs.len() < slot {
                signs.push(sections::WldSign {
                    text: String::new(),
                    x: i32::MIN,
                    y: i32::MIN,
                });
            }
            signs.push(sections::WldSign { text, x, y });
        }
    }

    // `:3947-3970`: the terminator-delimited NPC list. Below 190 the id is a
    // legacy name; `GivenName` exists from 83; all other fields are
    // unconditional. `Main.npc` has 201 slots (the C# throws past them).
    let mut npcs = sections::WldNpcs::default();
    let mut flag = r.bool()?;
    while flag {
        if npcs.town.len() >= sections::npcs::MAX_NPC_SLOTS {
            bail!("too many NPCs in the old-format world");
        }
        let (net_id, legacy_name) = if version >= 190 {
            (r.i32()?, None)
        } else {
            (0, Some(r.string()?))
        };
        let given_name = if version >= 83 {
            r.string()?
        } else {
            String::new()
        };
        let x = r.f32()?;
        let y = r.f32()?;
        let homeless = r.bool()?;
        let home_x = r.i32()?;
        let home_y = r.i32()?;
        flag = r.bool()?;
        npcs.town.push(sections::WldTownNpc {
            net_id,
            legacy_name,
            given_name,
            x,
            y,
            homeless,
            home_x,
            home_y,
            // The old stream folds every live NPC into one list; the modern
            // wire shape's town bit is always set by the write side.
            town_npc: true,
            variation_index: 0,
            homeless_despawn: false,
        });
    }
    // `:3971-4001`: the v31..83 legacy `NPC.setNPCName` strings, in the C#
    // call order (17, 18, 19, 20, 22, 54, 38, 107, 108; >=35: 124; >=65: 160,
    // 178, 207, 208, 209, 227, 228, 229; >=79: 353). They are stored on the
    // section and applied to the loaded NPCs by the app glue.
    if (31..=83).contains(&version) {
        let mut ids: Vec<i32> = vec![17, 18, 19, 20, 22, 54, 38, 107, 108];
        if version >= 35 {
            ids.push(124);
            if version >= 65 {
                ids.extend([160, 178, 207, 208, 209, 227, 228, 229]);
                if version >= 79 {
                    ids.push(353);
                }
            }
        }
        for npc_type in ids {
            let name = r.string()?;
            npcs.legacy_names.push((npc_type, name));
        }
    }
    // `:4002-4005`: a live invasion re-derives `invasionSizeStart`.
    if world.invasion_type > 0 && world.invasion_size > 0 {
        fake_load_invasion_start(&mut world);
    }
    // `:4006-4017`: the v7+ footer confirmation.
    if version >= 7 {
        let flag2 = r.bool()?;
        let text2 = r.string()?;
        let num12 = r.i32()?;
        if !(flag2 && (text2 == world_name || num12 == world_id)) {
            bail!("world load failed with status: UnknownError");
        }
    }

    // Port bookkeeping mirrored from `parse_table`: the compiled frame table,
    // then the post-load fix-ups `LoadWorld` runs for both loaders
    // (`CheckSavedOreTiers`, `ConvertOldTileEntities`, `ClearTempTiles`,
    // `WorldFile.cs:746-748`). `LoadWorld_LastMinuteFixes` (the <258
    // illuminant paint conversion) is called only by Version2 (`:1877`).
    world.frame_important = (0..crate::tiledata::TILE_COUNT)
        .map(|kind| crate::tileobject::frame_important(kind as u16))
        .collect();
    check_saved_ore_tiers(&mut world);
    let mut old_rack_items = Vec::new();
    let old_tile_entities = convert_old_tile_entities(&mut world, &mut old_rack_items);
    clear_temp_tiles(&mut world);

    let mut sections = SectionData::default();
    sections.chests = chests;
    sections.signs = signs;
    sections.npcs = npcs;
    Ok(LoadedWorld {
        world,
        sections,
        version,
        old_rack_items,
        old_tile_entities,
    })
}

/// `Utils.TrimUserString` (`Utils.cs:3002-3013`): cut to `max` UTF-16 code
/// units, dropping a trailing lone high surrogate at the cut.
fn trim_user_string(s: &str, max: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= max {
        return s.to_string();
    }
    let mut n = max;
    if n > 0 && (0xD800..=0xDBFF).contains(&units[n - 1]) {
        n -= 1;
    }
    String::from_utf16_lossy(&units[..n])
}

/// `Main.FakeLoadInvasionStart` (`Main.cs:66307-66333`): re-derive the
/// pre-107 `invasionSizeStart` from the live invasion pair.
fn fake_load_invasion_start(world: &mut World) {
    let (base, step) = match world.invasion_type {
        1 | 2 => (80i32, 40i32),
        3 => (120, 60),
        4 => (160, 40),
        _ => (0, 0),
    };
    world.invasion_size_start = base;
    if step > 0 {
        let n = ((world.invasion_size - base) as f32 / step as f32).ceil() as i32;
        if n > 0 {
            world.invasion_size_start += n * step;
        }
    }
}

/// `WorldGen.FixSunflowers` / `FixSunflower` (`WorldGen.cs:54228-54268`): a
/// pre-67 world's sunflowers (type 27) are re-framed in 2x4 blocks with one
/// `genRand.Next(3) * 36` style roll per sunflower.
fn fix_old_sunflowers(world: &mut World, gen_rand: &mut crate::unified_random::UnifiedRandom) {
    let width = world.width;
    let height = world.height;
    let surface = world.world_surface;
    for i in 5..width - 5 {
        let mut j = 5;
        while (j as f64) < surface && j < height {
            let idx = world.index(i, j);
            let t = world.tiles[idx];
            if t.active() && t.kind == 27 {
                fix_old_sunflower(world, i, j, gen_rand);
            }
            j += 1;
        }
    }
}

fn fix_old_sunflower(
    world: &mut World,
    i: i32,
    j: i32,
    gen_rand: &mut crate::unified_random::UnifiedRandom,
) {
    let idx = world.index(i, j);
    let t = world.tiles[idx];
    if t.kind != 27 {
        return;
    }
    let mut num = i32::from(t.frame_x) / 18;
    let num2 = j - i32::from(t.frame_y) / 18;
    while num > 1 {
        num -= 2;
    }
    num *= -1;
    let start_x = i + num;
    let style = gen_rand.next_max(3) * 36;
    let width = world.width;
    let height = world.height;
    let mut frame = style;
    for k in start_x..start_x + 2 {
        for l in num2..num2 + 4 {
            if k >= 0 && l >= 0 && k < width && l < height {
                let idx = world.index(k, l);
                world.tiles[idx].frame_x = frame as i16;
            }
        }
        frame += 18;
    }
}

/// `WorldGen.FixChands` / `FixChand` (`WorldGen.cs:53183-53258`): a pre-72
/// world's legacy chandeliers (35, 36, 170, 171, 172) become type 34 in their
/// 3x3 block, shifting `frameY` by `style * 54`.
fn fix_old_chands(world: &mut World) {
    let width = world.width;
    let height = world.height;
    for i in 5..width - 5 {
        for j in 5..height - 5 {
            let idx = world.index(i, j);
            let t = world.tiles[idx];
            if !t.active() {
                continue;
            }
            let style = match t.kind {
                35 => 1i32,
                36 => 2,
                170 => 3,
                171 => 4,
                172 => 5,
                _ => continue,
            };
            let mut rem = i32::from(t.frame_x) / 18;
            while rem >= 3 {
                rem -= 3;
            }
            let start_x = i - rem;
            let start_y = j - i32::from(t.frame_y) / 18;
            for k in start_x..start_x + 3 {
                for l in start_y..start_y + 3 {
                    if k < 0 || l < 0 || k >= width || l >= height {
                        continue;
                    }
                    let idx = world.index(k, l);
                    let mut target = world.tiles[idx];
                    if target.active() && target.kind == t.kind {
                        target.kind = 34;
                        target.frame_y =
                            (i32::from(target.frame_y) + style * 54) as i16;
                        world.tiles[idx] = target;
                    }
                }
            }
        }
    }
}

/// `WorldFile.ConvertIlluminantPaintToNewField` (`WorldFile.cs:2841-2860`):
/// the pre-258 Illuminant paint (id 31) becomes the Glow coating —
/// `if (tile.active() && tile.color() == 31) { tile.color(0);
/// tile.fullbrightBlock(true); }` and the wall arm WITHOUT the active gate
/// (`if (tile.wallColor() == 31) { tile.wallColor(0); tile.fullbrightWall(true); }`).
/// The walk is column-major like the C#'s `for i in maxTilesX { for j in
/// maxTilesY }`; the port's row-major grid makes the visit order irrelevant
/// (every tile is independent). The tile paint lives in `Tile.meta`, the wall
/// paint + Glow-wall bit in the sparse `World.extras` byte (`0x80`).
fn convert_illuminant_paint_to_new_field(world: &mut World) {
    for idx in 0..world.tiles.len() {
        let tile = &mut world.tiles[idx];
        if tile.active() && tile.paint() == 31 {
            tile.set_paint(0);
            tile.flags |= FLAG_FULLBRIGHT;
        }
        let extras = world.extras_at(idx);
        if extras & 0x1f == 31 {
            // wallColor(0) keeps the coating bits, fullbrightWall(true) adds 0x80.
            world.set_extras_at(idx, (extras & !0x1f) | 0x80);
        }
    }
}

/// `WorldFile.CheckSavedOreTiers` (`WorldFile.cs:810-865`): when any of the
/// four pre-hardmode tiers is -1, count the ore tiles
/// (`WorldGen.CountTileTypesInWorld(7, 166, 6, 167, 9, 168, 8, 169)`,
/// `WorldGen.cs:86885-86907` — active tiles only, first matching kind wins)
/// and pick per pair: the classic metal when its count is strictly greater,
/// the alternate otherwise. All four pairs are re-derived together, as the
/// C# does.
pub(crate) fn check_saved_ore_tiers(world: &mut World) {
    {
        let t = &world.ore_tiers;
        if t.copper != -1 && t.iron != -1 && t.silver != -1 && t.gold != -1 {
            return;
        }
    }
    const KINDS: [u16; 8] = [7, 166, 6, 167, 9, 168, 8, 169];
    let mut counts = [0i32; 8];
    for tile in &world.tiles {
        if !tile.active() {
            continue;
        }
        for (k, &kind) in KINDS.iter().enumerate() {
            if tile.kind == kind {
                counts[k] += 1;
                break;
            }
        }
    }
    let t = &mut world.ore_tiers;
    t.copper = if counts[0] > counts[1] { 7 } else { 166 };
    t.iron = if counts[2] > counts[3] { 6 } else { 167 };
    t.silver = if counts[4] > counts[5] { 9 } else { 168 };
    t.gold = if counts[6] > counts[7] { 8 } else { 169 };
}

/// `WorldFile.ConvertOldTileEntities` (`WorldFile.cs:1084-1165`): pre-1.4
/// mannequin (128/269) and weapon-rack (334) tiles become the modern 470/471
/// framed tiles, and their inspectable tile entities are re-created — a
/// legacy `.wld` would otherwise keep the old tile ids with no entity
/// (D1-18). The mannequin's armour rides the three legacy `frameX` rows
/// (`WorldFile.cs:1114-1116`) through `set_inventory_from_mannequin`; the
/// slot→item tables live in [`crate::armor_slots`] (they are generated from
/// the port's item table, `Main.cs:7018-7035`).
fn convert_old_tile_entities(
    world: &mut World,
    old_rack_items: &mut Vec<(i16, i16, i32, i32)>,
) -> Vec<OldTileEntity> {
    use crate::tile_entities::{TeData, TeItem, TeKind};
    let mut old_entities: Vec<OldTileEntity> = Vec::new();
    let mut mannequins = Vec::new();
    let mut racks = Vec::new();
    for x in 0..world.width {
        for y in 0..world.height {
            let idx = world.index(x, y);
            let t = world.tiles[idx];
            if (t.kind == 128 || t.kind == 269)
                && t.frame_y == 0
                && (t.frame_x % 100 == 0 || t.frame_x % 100 == 36)
            {
                mannequins.push((x, y));
            }
            if t.kind == 334 && t.frame_y == 0 && t.frame_x % 54 == 0 {
                racks.push((x, y));
            }
            if t.kind == 49 && (t.frame_x == -1 || t.frame_y == -1) {
                world.tiles[idx].frame_x = 0;
                world.tiles[idx].frame_y = 0;
            }
        }
    }
    let in_world = |world: &World, x: i32, y: i32| {
        x >= 5 && y >= 5 && x < world.width - 5 && y < world.height - 5
    };
    for (x, y) in mannequins {
        if !in_world(world, x, y) {
            continue;
        }
        // `WorldFile.cs:1114-1116`: the three legacy frame rows are read
        // BEFORE the tiles are rewritten (the rewrite normalises frameX to the
        // modern layout, which would lose the `style * 100 + row` encoding).
        let head_frame = i32::from(world.tiles[world.index(x, y)].frame_x);
        let shirt_frame = i32::from(world.tiles[world.index(x, y + 1)].frame_x);
        let leg_frame = i32::from(world.tiles[world.index(x, y + 2)].frame_x);
        for k in 0..2 {
            for l in 0..3 {
                let idx = world.index(x + k, y + l);
                let mut t = world.tiles[idx];
                t.frame_x %= 100;
                if t.kind == 269 {
                    t.frame_x += 72;
                }
                t.kind = 470;
                world.tiles[idx] = t;
            }
        }
        world
            .tile_entities
            .place_unchecked(TeKind::DisplayDoll, x as i16, y as i16);
        // `WorldFile.cs:1130-1135` → `TEDisplayDoll.SetInventoryFromMannequin`
        // (`TEDisplayDoll.cs:872-889`): each legacy frame divides by 100 and
        // selects the item from the slot table; an empty slot stays air (the
        // C# `SetDefaults(0)`), and an out-of-range frame is skipped by the
        // `frame < Length` guard.
        let slots = [
            (
                0usize,
                head_frame,
                crate::armor_slots::head_type as fn(i32) -> Option<u16>,
            ),
            (1usize, shirt_frame, crate::armor_slots::body_type),
            (2usize, leg_frame, crate::armor_slots::leg_type),
        ];
        if let Some(e) = world.tile_entities.get_at_mut(x as i16, y as i16) {
            if let TeData::DisplayDoll { equip, .. } = &mut e.data {
                for (slot, frame, lookup) in slots {
                    if let Some(kind) = lookup(frame / 100) {
                        equip[slot] = Some(TeItem {
                            kind,
                            prefix: 0,
                            stack: 1,
                        });
                    }
                }
            }
        }
        // A09-0014: carry the converted doll (armour included) out of the
        // parser so the app's `apply_loaded` rebuild cannot drop it.
        if let Some(e) = world.tile_entities.get_at(x as i16, y as i16) {
            old_entities.push(OldTileEntity {
                kind: e.kind,
                x: x as i16,
                y: y as i16,
                data: e.data.clone(),
            });
        }
    }
    for (x, y) in racks {
        if !in_world(world, x, y) {
            continue;
        }
        let flag = world.tiles[world.index(x, y)].frame_x >= 54;
        let row = world.index(x, y + 1);
        let right = world.index(x + 1, y + 1);
        // `WorldFile.cs:1143-1149`: `frameX4` is a `short` promoted to `int`
        // for the `%`/`- 100`, and `frameX5` is already an `int`, so neither
        // derivation can overflow; do the maths in `i32`, not `i16`
        // (`num-overflow-explicit`).
        let f0 = i32::from(world.tiles[row].frame_x);
        let f1 = i32::from(world.tiles[right].frame_x);
        let has_item = f0 >= 5000;
        let item_type = (f0 % 5000) - 100;
        let prefix = f1 - if f1 >= 25000 { 25000 } else { 10000 };
        for m in 0..3 {
            for n in 0..3 {
                let idx = world.index(x + m, y + n);
                let mut t = world.tiles[idx];
                t.kind = 471;
                t.frame_x = (if flag { 54 } else { 0 }) + (m as i16) * 18;
                t.frame_y = (n as i16) * 18;
                world.tiles[idx] = t;
            }
        }
        world
            .tile_entities
            .place_unchecked(TeKind::WeaponsRack, x as i16, y as i16);
        // `WorldFile.cs:1160-1162`: the only gates are `Place(...) != -1` (the
        // unconditional `place_unchecked` above) and `flag2` = `has_item`.
        // `TEWeaponsRack.TryPlacing` (`TEWeaponsRack.cs:148-151`) runs
        // `item.SetDefaults(type)` (`Item.cs:40853-40864` → `netDefaults`
        // `:1206-1362`, so -1..-48 map to their legacy items) then
        // `item.Prefix(prefix)` (`Item.cs:498-613`, which validates/re-rolls
        // and stores `(byte)rolledPrefix`) and `item.stack = 1`. The item
        // tables and load-time `Main.rand` live in `tr-app`, so the parser
        // folds the type through `netDefaults` and stores a non-RNG prefix
        // placeholder; the raw `(type, prefix)` pair rides `old_rack_items`
        // for the app's exact `Item.Prefix` roll.
        if has_item {
            old_rack_items.push((x as i16, y as i16, item_type, prefix));
            if let Some(e) = world.tile_entities.get_at_mut(x as i16, y as i16) {
                let kind = crate::tile_entities::net_defaults_kind_i32(item_type);
                let prefix = if kind == 0 || prefix <= 0 {
                    0
                } else {
                    prefix as u8
                };
                e.data = TeData::Item(Some(TeItem {
                    kind,
                    prefix,
                    stack: 1,
                }));
            }
        }
        // A09-0014: every converted rack (item-less included) is carried out
        // and re-placed after `tile_entities::apply_loaded` (the item with a
        // placeholder payload; `apply_old_rack_items` completes it).
        if let Some(e) = world.tile_entities.get_at(x as i16, y as i16) {
            old_entities.push(OldTileEntity {
                kind: e.kind,
                x: x as i16,
                y: y as i16,
                data: e.data.clone(),
            });
        }
    }
    old_entities
}

/// `WorldGen.KillTile`'s reset tail (`WorldGen.cs:64514-64548`): clear the
/// BLOCK state only — type, both frames, half-brick, block paint, block
/// coating/glow (`ClearBlockPaintAndCoating`, `Tile.cs:904-909`), the variant
/// row (`frameNumber(0)`) and the slope (`SquareTileFrame` -> `TileFrame`'s
/// inactive-cell `tile.slope(0)`, `WorldGen.cs:82837-82852`, which the 5-tile
/// border guard at `:82839` skips, so a border break keeps the slope). The
/// background wall, `wall_frame`, the liquid with its kind bits, the wires,
/// the actuator bit (KillTile never calls `actuator(false)`) and the wall
/// paint/coatings are never assigned by KillTile and survive
/// (`WorldGen.cs:64514-64548`). Frame X/Y stay `-1`, the port's "recompute"
/// sentinel.
fn kill_tile_reset(world: &mut World, idx: usize) {
    let width = world.width as usize;
    let x = (idx % width) as i32;
    let y = (idx / width) as i32;
    // `KillTile`'s entry gate (`WorldGen.cs:64165-64173`): `num == 2` returns
    // before any mutation, so a tile a `CheckTileBreakability` arm protects
    // (e.g. a locked door directly below, `:62999-63002`) stays untouched.
    if crate::edit::check_tile_breakability(world, x, y) == 2 {
        return;
    }
    let t = world.tiles[idx];
    let mut cleared = Tile {
        wall: t.wall,
        wall_frame: t.wall_frame,
        liquid: t.liquid,
        flags: t.flags
            & (FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER | FLAG_ACTUATOR),
        ..Default::default()
    };
    cleared.frame_x = -1;
    cleared.frame_y = -1;
    // `KillTile`'s tail calls `SquareTileFrame(i, j)` (`WorldGen.cs:64548`)
    // -> `TileFrame(i, j)` (`WorldGen.cs:81696-81705`), which returns at the
    // 5-tile border guard (`WorldGen.cs:82839`) BEFORE the inactive cell's
    // `tile.slope(0)` (`:82851`): an interior break clears the slope, a border
    // break keeps it.
    if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
        cleared.set_slope(t.slope());
    }
    world.tiles[idx] = cleared;
    // `tile.frameNumber(0)` (`WorldGen.cs:64514-64548`): KillTile's tail resets
    // the variant row; there is no `actuator(false)` in KillTile, so the
    // actuator bit survives the break (see the preserved flag above).
    world.set_frame_number(idx, 0);
    // `ClearBlockPaintAndCoating` clears the block's Echo coat (extras `0x20`)
    // but not `invisibleWall` (`0x40`) / `fullbrightWall` (`0x80`), which belong
    // to the wall that survives (`Tile.cs:904-916`).
    let extras = world.extras_at(idx);
    world.set_extras_at(idx, extras & !0x20);
    // `KillTile`'s tail calls `SquareTileFrame(i, j)` (`WorldGen.cs:64548`)
    // -> the 3x3 `TileFrame` walk (`WorldGen.cs:81694-81705`): neighbours
    // re-frame (and unsupported ones break) after the clear, with the centre's
    // `resetFrame` default true.
    let _ = crate::framing::reframe_tiles_area(world, x, y, 1, true);
}

/// `WorldFile.ClearTempTiles` (`WorldFile.cs:633-645`): the transient
/// `MagicalIceBlock` (127) and `MysticSnakeRope` (504) tiles are killed after a
/// load (D1-17). `WorldGen.KillTile` removes only the block — the wall, the
/// liquid and the wall paint/coatings behind it stay (`WorldGen.cs:64514-64548`).
pub(crate) fn clear_temp_tiles(world: &mut World) {
    for i in 0..world.tiles.len() {
        let t = world.tiles[i];
        if t.active() && (t.kind == 127 || t.kind == 504) {
            kill_tile_reset(world, i);
        }
    }
}

/// `WorldGen.FixHearts` (`WorldGen.cs:53096-53109`): a pre-105 world saved
/// heart crystals with `frameX/Y == 0` (the old renderer never framed them).
/// Every such origin is re-checked against the 2x2 support beneath it; a
/// heart whose base is gone is destroyed, a supported one gets its 0,0 frames.
fn fix_hearts(world: &mut World) {
    let width = world.width;
    let height = world.height;
    for x in 0..width {
        for y in 0..height {
            let t = world.tiles[world.index(x, y)];
            if t.active() && t.kind == 12 && t.frame_x == 0 && t.frame_y == 0 {
                fix_heart(world, x, y);
            }
        }
    }
}

/// `WorldGen.FixHeart` (`WorldGen.cs:53131-53181`) — the per-heart repair.
fn fix_heart(world: &mut World, x: i32, y: i32) {
    // `Main.offLimitBorderTiles = 40` (`Main.cs:463`).
    const BORDER: i32 = 40;
    if x < BORDER || x >= world.width - BORDER || y < BORDER || y >= world.height - BORDER {
        destroy_heart(world, x, y);
        return;
    }
    // The support row is two below the 2x2 heart origin. `FixHeart` indexes it
    // without a world-edge check, but the border arm above keeps it in range.
    let below = world.index(x, y + 2);
    let below2 = world.index(x + 1, y + 2);
    // `!Main.tileSolid[t] && Main.tileCut[t]` -> `KillTile` (the little
    // plants growing over the heart's base).
    for idx in [below, below2] {
        let t = world.tiles[idx];
        if t.active()
            && !crate::tiledata::TILE_SOLID.has(t.kind)
            && crate::tileobject::tile_cut(t.kind)
        {
            kill_tile_reset(world, idx);
        }
    }
    let mut a = world.tiles[below];
    let mut b = world.tiles[below2];
    if !a.active() {
        if !b.active() {
            destroy_heart(world, x, y);
            return;
        }
        if crate::tiledata::TILE_SOLID.has(b.kind) {
            a.kind = b.kind;
            a.flags |= FLAG_ACTIVE;
        }
    }
    if !b.active() && crate::tiledata::TILE_SOLID.has(a.kind) {
        b.kind = a.kind;
        b.flags |= FLAG_ACTIVE;
    }
    // The C# holds `Main.tile` references (`WorldGen.cs:53138-53139`), so the
    // heal above lands in the world before the support gate can run
    // `DestroyHeart` (`:53168`, which only kills the 2x2 heart cells,
    // `:53111-53129`) — the healed support block survives the destroy path.
    world.tiles[below] = a;
    world.tiles[below2] = b;
    // `tile.nactive()` is active && !inactive.
    let nactive = |t: &Tile| t.active() && !t.inactive();
    if !nactive(&a)
        || !crate::tiledata::TILE_SOLID.has(a.kind)
        || !nactive(&b)
        || !crate::tiledata::TILE_SOLID.has(b.kind)
    {
        destroy_heart(world, x, y);
        return;
    }
    // `blockType() != 0`: a slope or half-brick under the heart is flattened.
    for t in [&mut a, &mut b] {
        if t.slope() != 0 || t.half_brick() {
            t.set_slope(0);
            t.flags &= !FLAG_HALF_BRICK;
        }
    }
    world.tiles[below] = a;
    world.tiles[below2] = b;
}

/// `WorldGen.DestroyHeart` (`WorldGen.cs:53111-53129`): kills every active
/// type-12 tile in the 2x2 heart block. `KillTile` keeps the wall/liquid, so
/// the reset is [`kill_tile_reset`], not a whole-`Tile` wipe.
fn destroy_heart(world: &mut World, x: i32, y: i32) {
    for k in x..x + 2 {
        for l in y..y + 2 {
            if k < world.width && l < world.height {
                let idx = world.index(k, l);
                if world.tiles[idx].active() && world.tiles[idx].kind == 12 {
                    kill_tile_reset(world, idx);
                }
            }
        }
    }
}

/// C#'s `Position != positions[i]` check (`LoadWorld_Version2:1767-1780`):
/// the section just read must end exactly at its recorded end offset.
fn expect_section_end(r: &Reader, pointers: &[usize], idx: usize) -> Result<()> {
    let want = pointers.get(idx).copied().unwrap_or(usize::MAX);
    let got = r.0.pos();
    if got != want {
        bail!("bad section pointer {idx}: section ends at {got}, table says {want}");
    }
    Ok(())
}

/// Walks the present pointers 3..min(count, 11) in order, rejecting one that
/// goes backwards or past EOF. Only the slots the current version's gates
/// actually consume are validated (`LoadWorld_Version2:1760-1852`); a stale
/// pointer in a gated-out slot is ignored like the C# does. Unimplemented
/// sections are skip-read — the pointer table is their length — which is what
/// the port has always done with them; a section phase turns its entry into a
/// real read + end-offset check.
fn skip_sections(r: &Reader, table: &SectionTable<'_>) -> Result<()> {
    let version = table.version;
    let mut cursor = r.0.pos();
    for idx in 3..table.pointers.len().min(SECTION_COUNT) {
        // `LoadWorld_Version2:1760-1852` only inspects `positions[i]` for the
        // section its version gate lets it read: chests/signs/NPCs are
        // unconditional, tile entities need >= 116, pressure plates >= 170,
        // town rooms >= 189, bestiary >= 210 and creative powers >= 220. A
        // stale pointer in a gated-out slot is never looked at by C#, so do
        // not reject the file for it (B11).
        let consumed = match idx {
            3 | 4 | 5 => true,
            6 => version >= 116,
            7 => version >= 170,
            8 => version >= 189,
            9 => version >= 210,
            10 => version >= 220,
            _ => false,
        };
        if !consumed {
            continue;
        }
        let end = table.pointers[idx];
        if end < cursor {
            bail!("bad section pointer {idx}: {end} is before the cursor {cursor}");
        }
        if end > table.data.len() {
            bail!("bad section pointer {idx}: {end} beyond EOF");
        }
        cursor = end;
    }
    Ok(())
}

/// Writes a `.wld` (`SaveWorld_Version2:1167-1185`): the 70-byte prologue, the
/// eleven sections in C# order, the footer, then the pointer backfill inside
/// the assembled buffer (`SaveHeaderPointers:1208` — no stream seeking).
/// Sections whose codec has not landed yet write their empty encoding; a
/// section that carries data without a codec is refused rather than written
/// corrupt.
pub fn save(path: &Path, world: &mut World, data: &SectionData) -> Result<()> {
    // `FileMetadata.IncrementAndWrite` (`IO/FileMetadata.cs:29-33`,
    // `WorldFile.cs:1192`): bumps the IN-MEMORY `Main.WorldFileMetadata` and
    // writes it back. `None` is the `FromCurrentSettings` state (revision 0,
    // not favourite: a generated world or an old-format/pre-135 load, so the
    // first save is 1); a v2 load stored the file's metadata on the world.
    // The C# `uint++` is unchecked, so `u32::MAX` wraps to 0
    // (`num-overflow-explicit`); the favourite bit rides along (D1-11).
    // A05-0201: the previous file on disk is never consulted (a new world
    // saved over an old path starts at 1 / not favourite, like the C#).
    let current = world.wld_metadata.unwrap_or_else(|| FileMetadata::world(0));
    let metadata = FileMetadata::world_with_favorite(
        current.revision.wrapping_add(1),
        current.favorite,
    );
    world.wld_metadata = Some(metadata);
    let buf = to_bytes_with_metadata(world, data, metadata.revision, metadata.favorite)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let tmp = path.with_extension("wld.tmp");
    std::fs::write(&tmp, &buf).with_context(|| format!("writing {}", tmp.display()))?;
    // A09-0158 / `FileUtilities.cs:145-146`: `FileUtilities.Write` clears the
    // destination's ReadOnly attribute before `File.Open(FileMode.Create)`;
    // Windows refuses the rename over a read-only target.
    crate::save::remove_read_only(path);
    std::fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(())
}

/// The save side of one of the eleven sections.
/// `SaveWorld_Version2`'s caller contract: a section that claims records it
/// has no writer for would emit a section whose pointer cannot be honoured,
/// so it is refused rather than written corrupt. Extracted from [`to_bytes`]
/// so the guard stays exercisable when the frozen [`sections::SAVE_DEFS`]
/// registry has no unimplemented lane left to trip it — a future section
/// phase (or a registry test) passes its own def list here.
fn refuse_unwritten(defs: &[sections::SaveDef], data: &SectionData) -> Result<()> {
    for def in defs {
        if !(def.implemented)() && !(def.empty)(data) {
            bail!(
                "section {} (pointer {}) has data but no writer yet",
                def.name,
                def.pointer
            );
        }
    }
    Ok(())
}

/// The in-memory half of [`save`]: assemble the prologue, walk the writer
/// table, append the footer, backfill the pointer table.
pub fn to_bytes(world: &World, data: &SectionData, revision: u32) -> Result<Vec<u8>> {
    to_bytes_with_metadata(world, data, revision, false)
}

/// [`to_bytes`] with the favourite bit the previous file carried — the
/// `save()` path preserves `Main.WorldFileMetadata.IsFavorite`
/// (`FileMetadata.cs:22-33`, D1-11); the in-memory/wire callers keep false.
pub fn to_bytes_with_metadata(
    world: &World,
    data: &SectionData,
    revision: u32,
    favorite: bool,
) -> Result<Vec<u8>> {
    let version = FORMAT_VERSION;

    // --- prologue (`SaveFileFormatHeader:1170-1180`) ------------------------
    let mut prologue = Vec::with_capacity(70);
    prologue.extend_from_slice(&version.to_le_bytes());
    prologue.extend_from_slice(&FileMetadata::world_with_favorite(revision, favorite).to_bytes());
    prologue.extend_from_slice(&(SECTION_COUNT as i16).to_le_bytes());
    prologue.extend_from_slice(&[0u8; 4 * SECTION_COUNT]); // backfilled below

    // --- sections (`SaveWorld_Version2:1152-1165`) --------------------------
    refuse_unwritten(sections::SAVE_DEFS, data)?;
    let mut bodies: Vec<Vec<u8>> = Vec::with_capacity(SECTION_COUNT);
    for def in sections::SAVE_DEFS {
        let mut w = Writer::new();
        (def.write)(&mut w, world, data, version);
        bodies.push(w.into_inner());
    }

    // --- footer (`SaveFooter:1778-1784`) ------------------------------------
    let mut footer = Writer::new();
    footer.boolean(true);
    footer.cs_string(&world.name);
    footer.i32(world.world_id); // `Main.ActiveWorldFileData.WorldId` (`WorldFile.cs:1782`)

    // --- assemble + backfill (`SaveHeaderPointers:1208-1218`) ---------------
    let mut pointers = [0usize; SECTION_COUNT];
    let mut offset = prologue.len();
    for (i, body) in bodies.iter().enumerate() {
        offset += body.len();
        pointers[i] = offset;
    }
    let mut file = prologue;
    for body in bodies {
        file.extend_from_slice(&body);
    }
    file.extend_from_slice(&footer.into_inner());
    for (i, p) in pointers.iter().enumerate() {
        let at = POINTER_TABLE_OFFSET + 4 * i;
        file[at..at + 4].copy_from_slice(&(*p as i32).to_le_bytes());
    }
    Ok(file)
}

/// Runs the load side of the section table: each section whose codec has landed
/// is read and must end exactly at its recorded offset
/// (`LoadWorld_Version2:1802-1878`); the rest are skip-read. Ends with the
/// footer triple (`LoadFooter:3024`).
pub fn load_sections(table: &SectionTable<'_>) -> Result<SectionData> {
    load_sections_impl(table, None)
}

/// [`load_sections`] with `LoadFooter`'s self-description check
/// (`WorldFile.cs:3024-3039`): the footer name/id must equal the header's or
/// the C# returns `BadFooter` (D1-14).
fn load_sections_checked(
    table: &SectionTable<'_>,
    name: &str,
    world_id: i32,
) -> Result<SectionData> {
    load_sections_impl(table, Some((name, world_id)))
}

fn load_sections_impl(
    table: &SectionTable<'_>,
    expected: Option<(&str, i32)>,
) -> Result<SectionData> {
    let mut data = SectionData::default();
    let mut r = BinReader::new(table.data);
    let mut cursor = table.pointers.get(2).copied().unwrap_or(0);
    for def in sections::DEFS {
        if !(def.gate)(table.version) {
            continue;
        }
        // `LoadWorld_Version2:1822-1876` dereferences `positions[6..11]` behind
        // exactly these gates, so a table shorter than the gate requires is an
        // IndexOutOfRangeException the C# catches into a failed load
        // (`:789`/`loadFailed`) — it is never a lenient walk of the pointers
        // that happen to exist.
        if def.pointer >= table.pointers.len() {
            bail!(
                "section table has {} pointers; version {} requires pointer {} ({})",
                table.pointers.len(),
                table.version,
                def.pointer,
                def.name
            );
        }
        let end = table.pointers[def.pointer];
        if end < cursor || end > table.data.len() {
            bail!(
                "bad section pointer {} ({}): {} is out of order or beyond EOF",
                def.pointer,
                def.name,
                end
            );
        }
        if (def.implemented)() {
            r.seek(cursor).ok_or_else(|| eof(cursor))?;
            let payload = (def.read)(&mut r, table.version)
                .ok_or_else(|| anyhow!("section {}: unexpected end of file", def.name))?;
            if r.pos() != end {
                bail!(
                    "bad section pointer {} ({}): section ends at {}, table says {end}",
                    def.pointer,
                    def.name,
                    r.pos()
                );
            }
            data.apply(payload);
        }
        cursor = end;
    }

    // --- footer (`LoadFooter:3024-3039`) ------------------------------------
    r.seek(cursor).ok_or_else(|| eof(cursor))?;
    if !r.boolean().ok_or_else(|| eof(r.pos()))? {
        bail!("bad footer");
    }
    // The name and id are C#'s self-description check (`LoadFooter:3024-3039`):
    // a spliced/foreign footer returns `BadFooter` and the load fails (D1-14).
    // The public shape-only entry keeps the old parse-for-shape behaviour.
    let footer_name = r.cs_string_lossy().ok_or_else(|| eof(r.pos()))?;
    let footer_id = r.i32().ok_or_else(|| eof(r.pos()))?;
    if let Some((name, world_id)) = expected {
        if footer_name != name || footer_id != world_id {
            bail!(
                "bad footer: expected ({name:?}, {world_id}), found ({footer_name:?}, {footer_id})"
            );
        }
    }
    Ok(data)
}

/// The world-header + flags block's read half — `LoadWorldFlags:2007`. The
/// full C#-order walk lives in [`sections::flags::read`] beside its write half
/// (the phase's stub lane); the parser keeps only this seam.
fn load_header_flags(r: &mut Reader, world: &mut World, version: i32) -> Result<()> {
    sections::flags::read(r, world, version)
}

/// `WorldFile.FixEndlessRainWorlds` (`WorldFile.cs:3332-3340`): the endless-
/// rain bug fix-up the load runs on the rain snapshot (`LoadWorldFlags:2156`).
/// A v>317 file, or one whose saved rain time is under a year (5184000 ticks =
/// 24h * 3600 * 60), keeps its rain; a v<=317 year-long-rain file keeps it only
/// when its seed text carries the rainsForAYear secret (`ParseSecretSeedCodes`,
/// `WorldFile.cs:3320-3330`, splits on '|'; each code goes through
/// `SecretSeed.TryGet`'s normalise+hash match, `WorldGen.cs:473-496` — the
/// port's `check_input_for_secret_seed`). Otherwise the triple clears.
fn fix_endless_rain_worlds(world: &mut World, version: i32, seed_text: &str) {
    if version > 317 || world.rain_time < 5_184_000 {
        return;
    }
    for code in seed_text.split('|') {
        if crate::seeds::check_input_for_secret_seed(code) == Some("rainsForAYear") {
            return;
        }
    }
    world.raining = false;
    world.rain_time = 0;
    world.max_raining = 0.0;
}

/// C# `bTileHeader` bits 5..6 encode the liquid kind (`liquidType()`,
/// `Tile.cs:235-238`: 0 water/none, 1 lava, 2 honey, 3 shimmer; `:345-394`).
/// The port's `Tile` stores each kind as its own flag, so the raw-header arms
/// translate through this code.
fn liquid_code(tile: &Tile) -> u8 {
    match tile.liquid_kind() {
        LiquidKind::Water => 0,
        LiquidKind::Lava => 1,
        LiquidKind::Honey => 2,
        LiquidKind::Shimmer => 3,
    }
}

fn set_liquid_code(tile: &mut Tile, code: u8) {
    match code & 0x3 {
        1 => tile.set_liquid_kind(LiquidKind::Lava),
        2 => tile.set_liquid_kind(LiquidKind::Honey),
        3 => tile.set_liquid_kind(LiquidKind::Shimmer),
        _ => tile.clear_liquid_kind(),
    }
}

/// `Tile.color(byte)` (`Tile.cs:579-587`): `sTileHeader = (sTileHeader &
/// 0xFFE0) | color`. Bits 0..4 are the paint; bits 5/6/7 OR into
/// `active()`/`inActive()`/`wire()` (`Tile.cs:589-638`).
fn apply_tile_color(tile: &mut Tile, wires: &mut sections::tiles::WireBits, color: u8) {
    tile.set_paint(color);
    if color & 0x20 != 0 {
        tile.flags |= FLAG_ACTIVE;
    }
    if color & 0x40 != 0 {
        tile.flags |= FLAG_INACTIVE;
    }
    if color & 0x80 != 0 {
        wires.red = true;
    }
}

/// `Tile.wallColor(byte)` (`Tile.cs:335-343`): `bTileHeader = (bTileHeader &
/// 0xE0) | wallColor`. The low 5 bits are the wall paint (`World.extras`);
/// bits 5..6 are OR'd into the liquid-kind code (`Tile.cs:235-238`, `:345-394`)
/// and bit 7 sets `wire4()` (`Tile.cs:437-452`). The coatings live in
/// `bTileHeader3`/`sTileHeader` (`:528-577`, `:718-733`) and are untouched.
fn apply_wall_color(
    tile: &mut Tile,
    extras: &mut u8,
    wires: &mut sections::tiles::WireBits,
    wall_color: u8,
) {
    *extras = (*extras & !0x1f) | (wall_color & 0x1f);
    let code = (liquid_code(tile) | ((wall_color & 0x60) >> 5)) & 0x3;
    set_liquid_code(tile, code);
    if wall_color & 0x80 != 0 {
        wires.yellow = true;
    }
}

pub(crate) fn load_tiles(
    r: &mut Reader,
    world: &mut World,
    importance: &[bool],
    version: i32,
) -> Result<()> {
    let width = world.width;
    let height = world.height;

    for x in 0..width {
        let mut y = 0;
        while y < height {
            // `LoadHeader` seeds the grid from `WorldGen.clearWorld()`
            // (`WorldFile.cs:2003`), whose `Tile.ClearEverything` leaves the
            // frames at 0 (`Tile.cs:110-121`). Only the ACTIVE non-important
            // arm below sets -1 (`WorldFile.cs:2603-2604`); an inactive record
            // never touches the frame fields, so it must come back 0 (B4).
            let mut tile = Tile::default();
            // The record's sparse `World.extras` byte, composed from the wall
            // paint and the coating bits (the coatings themselves are read in
            // the b3 block below, not from `Tile.wallColor`). C#'s
            // `Tile.CopyFrom` carries the headers (`Tile.cs:142-153`), so the
            // RLE-filled rows below get the same byte the record's origin does
            // (`LoadWorldTiles:2739-2744`).
            let mut extras = 0u8;
            // `WorldFile.cs:2555`: `int num2 = -1` per record — the active
            // kind folded into `WorldGen.tileCounts` (`:2719-2738`), `-1` for
            // an inactive record (A06-0004).
            let mut count_kind: i32 = -1;
            // The four wire colours the record carries — `CopyFrom`
            // (`LoadWorldTiles:2742`) copies them into every row of the run.
            let mut wires = sections::tiles::WireBits::default();

            let b4 = r.u8()?;
            let mut b1 = 0u8;
            let mut b2 = 0u8;
            let mut b3 = 0u8;

            if b4 & 1 != 0 {
                b1 = r.u8()?;
            }
            if b1 & 1 != 0 {
                b2 = r.u8()?;
            }
            if b2 & 1 != 0 {
                b3 = r.u8()?;
            }

            if b4 & 2 != 0 {
                tile.flags |= FLAG_ACTIVE;
                let kind = if b4 & 0x20 != 0 {
                    let lo = r.u8()? as i32;
                    let hi = r.u8()? as i32;
                    (hi << 8) | lo
                } else {
                    r.u8()? as i32
                };
                tile.kind = kind as u16;
                count_kind = kind;

                let important = importance.get(kind as usize).copied().ok_or_else(|| {
                    anyhow!("tile {kind} outside the importance table at ({x}, {y})")
                })?;
                // `WorldFile.cs:2592` indexes the header bitmap with the raw
                // kind, but `TileID.Sets.SaveSlopes[tile.type]` (`:2658`) and
                // `WorldGen.tileCounts[num2]` (`:2725`) index the compiled
                // `TileID.Count` (754) tables: in C# an active kind at or above
                // `TileID.Count` throws IndexOutOfRange (c3184 / a20-086).
                if kind as usize >= crate::tiledata::TILE_COUNT {
                    bail!("tile {kind} outside the tile table at ({x}, {y})");
                }
                if important {
                    tile.frame_x = r.i16()?;
                    tile.frame_y = r.i16()?;
                    if tile.kind == 144 {
                        tile.frame_y = 0;
                    }
                } else {
                    // `WorldFile.cs:2601-2605`: an active non-important kind has
                    // no frame bytes and loads with the -1 "recompute" sentinel.
                    tile.frame_x = -1;
                    tile.frame_y = -1;
                }
                if b2 & 8 != 0 {
                    // `WorldFile.cs:2606-2609`: `tile.color(reader.ReadByte())`.
                    // `Tile.color` ORs the raw byte into `sTileHeader`
                    // (`Tile.cs:584-587`): low 5 bits paint, bit 5 active
                    // (already set), bit 6 inActive, bit 7 wire (red). The
                    // pre-fix port masked the byte to 5 bits and dropped those
                    // header bits (c3184 / a20-087).
                    let paint = r.u8()?;
                    apply_tile_color(&mut tile, &mut wires, paint);
                }
            }

            if b4 & 4 != 0 {
                tile.wall = r.u8()? as u16;
                // `WorldFile.cs:2613-2617`: a wall id at/above `WallID.Count`
                // is clamped to 0 before the high byte may re-raise it.
                if tile.wall as usize >= WALL_COUNT {
                    tile.wall = 0;
                }
                if b2 & 0x10 != 0 {
                    // `WorldFile.cs:2618-2621`: `tile.wallColor(reader.ReadByte())`
                    // (`Tile.cs:340-343`) ORs the raw byte into `bTileHeader`:
                    // bits 0..4 are the wall paint (`World.extras` low bits),
                    // bits 5..6 the 2-bit liquid kind (0x20 lava / 0x40 honey /
                    // 0x60 shimmer, `Tile.cs:235-238`, `:345-394`) and bit 7
                    // `wire4()` (`Tile.cs:437-452`). The coatings live in
                    // `bTileHeader3`/`sTileHeader` (`:528-577`, `:718-733`) and
                    // are NOT part of `bTileHeader`; writing the raw byte into
                    // `extras` put the high bits into the port's coating bits
                    // (c3184 / a20-087, replacing the wrong a15-wld05-7 note).
                    let wall_paint = r.u8()?;
                    apply_wall_color(&mut tile, &mut extras, &mut wires, wall_paint);
                }
            }

            let liquid_kind = (b4 & 0x18) >> 3;
            if liquid_kind != 0 {
                tile.liquid = r.u8()?;
                // `WorldFile.cs:2623-2642`: shimmer is the FIRST arm — it
                // suppresses lava/honey; only a non-shimmer `b5 > 1` picks the
                // liquid kind (D1-5). `shimmer(true)`/`lava(true)`/`honey(true)`
                // overwrite `bTileHeader` bits 5..6 (`Tile.cs:345-394`), so the
                // port overwrites the kind a raw `wallColor` may have set
                // (c3184 / a20-087).
                if b2 & 0x80 != 0 {
                    tile.set_liquid_kind(LiquidKind::Shimmer);
                } else if liquid_kind > 1 {
                    if liquid_kind == 2 {
                        tile.set_liquid_kind(LiquidKind::Lava);
                    } else {
                        tile.set_liquid_kind(LiquidKind::Honey);
                    }
                }
            }

            if b1 > 1 {
                // `WorldFile.cs:2643-2669`: the three `sTileHeader` wire
                // colours (`wire()`/`wire2()`/`wire3()`) and the slope.
                if b1 & 2 != 0 {
                    wires.red = true;
                }
                if b1 & 4 != 0 {
                    wires.blue = true;
                }
                if b1 & 8 != 0 {
                    wires.green = true;
                }
                let slope = (b1 & 0x70) >> 4;
                // `WorldFile.cs:2658`: the slope/half-brick bits only apply to
                // `TileID.Sets.SaveSlopes[tile.type]` (D1-6) — the runtime-filled
                // `tileSolid || NonSolidSaveSlopes` set (the generated
                // `SET_SAVE_SLOPES` bitset is empty; see `worldgen::save_slopes`).
                if slope != 0 && crate::worldgen::save_slopes(tile.kind as i32) {
                    if slope == 1 {
                        tile.flags |= FLAG_HALF_BRICK;
                    } else {
                        tile.set_slope(slope - 1);
                    }
                }
            }

            if b2 > 1 {
                if b2 & 2 != 0 {
                    tile.flags |= FLAG_ACTUATOR;
                }
                if b2 & 4 != 0 {
                    tile.flags |= FLAG_INACTIVE;
                }
                // `WorldFile.cs:2680-2683`: `wire4()` — the yellow wire, a
                // `bTileHeader` bit.
                if b2 & 0x20 != 0 {
                    wires.yellow = true;
                }
                if b2 & 0x40 != 0 {
                    let hi = r.u8()? as u16;
                    tile.wall |= hi << 8;
                    // `WorldFile.cs:2684-2692`: clamp again after the high byte.
                    if tile.wall as usize >= WALL_COUNT {
                        tile.wall = 0;
                    }
                }
            }

            if b3 > 1 {
                if b3 & 8 != 0 {
                    tile.flags |= FLAG_FULLBRIGHT;
                }
                // `WorldFile.cs:2694-2712`: the Echo/Glow wall coatings.
                if b3 & 2 != 0 {
                    extras |= 0x20; // invisibleBlock
                }
                if b3 & 4 != 0 {
                    extras |= 0x40; // invisibleWall
                }
                if b3 & 0x10 != 0 {
                    extras |= 0x80; // fullbrightWall
                }
            }

            let repeat = (b4 & 0xC0) >> 6;
            let raw_extra = match repeat {
                0 => 0,
                1 => r.u8()? as i32,
                _ => r.i16()? as i32,
            };
            // `WorldFile.cs:2719-2738`: the record folds into
            // `WorldGen.tileCounts` (weight 5 above `worldSurface`, 1 below,
            // the boundary row split) BEFORE the RLE fill walk (A06-0004).
            world.count_tile_run(
                if count_kind < 0 { u16::MAX } else { count_kind as u16 },
                y,
                raw_extra,
            );
            // `WorldFile.cs:2739-2744`: `while (num3 > 0)` — a NEGATIVE count
            // is zero extra copies (D1-8), not a parse failure.
            let extra = raw_extra.max(0);
            // The C# indexes `Main.tile[i, j + num3]` without a bound (the
            // load throws); silently clamping would hide a corrupt run (D1-9).
            if y + extra >= height {
                bail!("RLE run at ({x}, {y}) overflows the column (height {height})");
            }

            let end = y + extra;
            while y <= end {
                let i = world.index(x, y);
                world.tiles[i] = tile;
                if extras != 0 {
                    world.set_extras_at(i, extras);
                }
                // `WorldFile.cs:2742`: `Main.tile[i, j].CopyFrom(tile)` — the
                // wire colours travel with the copied header into every row
                // of the RLE run.
                wires.apply_to(world, x, y);
                y += 1;
            }
        }
    }

    // `WorldFile.cs:2747`: `WorldGen.AddUpAlignmentCounts(clearCounts: true)` —
    // the load-time `tileCounts` fold seeds `totalGood2/totalEvil2/
    // totalBlood2/totalSolid2` for the runtime census (`WorldGen.CountTiles`,
    // A06-0004) and clears the per-tile table. (The scene metrics still
    // recompute their own counts on demand, `scene_scan.rs`.)
    // `WorldFile.cs:2748-2751`: after the tile walk a pre-105 world runs
    // `WorldGen.FixHearts` (D1-15).
    world.add_up_alignment_counts(true);
    if version < 105 {
        fix_hearts(world);
    }
    Ok(())
}

/// Reads the tile record stream starting at `pos` from a standalone buffer and
/// returns the first offset past it — the `.trwld` v24 body's entry point. The
/// `.wld` loader keeps its own cursor; this seam lets the other container
/// reuse the exact `load_tiles` walk without duplicating it.
pub(crate) fn load_tiles_at(
    data: &[u8],
    pos: usize,
    world: &mut World,
    importance: &[bool],
    version: i32,
) -> Result<usize> {
    let mut r = Reader::new(data);
    r.seek(pos)?;
    load_tiles(&mut r, world, importance, version)?;
    Ok(r.position())
}

/// Thin `anyhow` adapter over `crate::binio::Reader`: a short read becomes the
/// parser's original `unexpected end of file at offset N` bail. All decoding
/// lives in `crate::binio`. `pub(crate)` so the section codecs (the flags
/// reader) can share it instead of re-wrapping.
pub(crate) struct Reader<'a>(crate::binio::Reader<'a>);

fn eof(pos: usize) -> anyhow::Error {
    anyhow!("unexpected end of file at offset {pos}")
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self(crate::binio::Reader::new(data))
    }

    /// Offset of the next byte (the `.trwld` reader resumes after the body).
    pub(crate) fn position(&self) -> usize {
        self.0.pos()
    }

    pub(crate) fn seek(&mut self, pos: usize) -> Result<()> {
        self.0
            .seek(pos)
            .ok_or_else(|| anyhow!("section pointer {pos} beyond EOF"))
    }

    pub(crate) fn skip(&mut self, n: usize) -> Result<()> {
        self.0.skip(n).ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        self.0.u8().ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn bool(&mut self) -> Result<bool> {
        self.0.boolean().ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn i16(&mut self) -> Result<i16> {
        self.0.i16().ok_or_else(|| eof(self.0.pos()))
    }

    fn u16(&mut self) -> Result<u16> {
        self.0.u16().ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn i32(&mut self) -> Result<i32> {
        self.0.i32().ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn u64(&mut self) -> Result<u64> {
        self.0.u64().ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn f64(&mut self) -> Result<f64> {
        self.0.f64().ok_or_else(|| eof(self.0.pos()))
    }

    pub(crate) fn f32(&mut self) -> Result<f32> {
        self.0.f32().ok_or_else(|| eof(self.0.pos()))
    }

    /// .NET `BinaryReader.ReadString`: 7-bit length prefix + UTF-8 payload,
    /// decoded lossily as before.
    pub(crate) fn string(&mut self) -> Result<String> {
        self.0.cs_string_lossy().ok_or_else(|| eof(self.0.pos()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture version: the shared synthetic files model the 1.4.5.8-era v326
    /// shape (the stale C# golden harness `tools/WldFixtureHarness/Program.cs`
    /// stamps 326; c3193). The port's writer stamps `FORMAT_VERSION` = 329
    /// (`SaveFileFormatHeader:1191`); the v329 parity fixture is
    /// `c3185_v329_fixture_carries_the_no_spiders_seed_byte`.
    const VER: i32 = 326;

    /// A `.NET`-style string: 7-bit length prefix + UTF-8 payload.
    fn cs_string(s: &str) -> Vec<u8> {
        let mut v = vec![s.len() as u8];
        v.extend_from_slice(s.as_bytes());
        v
    }

    /// A valid 20-byte `FileMetadata` (`FileMetadata.cs:22-27`): the Re-Logic
    /// magic, `FileType.World` (2), revision 1, favourite false. The synthetic
    /// files now pass the D1-10 validation.
    fn file_metadata() -> Vec<u8> {
        let mut v = Vec::with_capacity(20);
        v.extend_from_slice(&(FILE_METADATA_MAGIC | ((FILE_TYPE_WORLD as u64) << 56)).to_le_bytes());
        v.extend_from_slice(&1u32.to_le_bytes());
        v.extend_from_slice(&0u64.to_le_bytes());
        v
    }

    /// The importance bitmap in C# bit order (`SaveFileFormatHeader:1182-1204`):
    /// LSB-first, `ceil(count / 8)` bytes.
    fn importance_bitmap(types: &[usize], count: usize) -> Vec<u8> {
        let mut v = vec![0u8; count.div_ceil(8)];
        for &t in types {
            v[t / 8] |= 1 << (t % 8);
        }
        v
    }

    /// The world-header + flags block, mirroring `SaveWorldHeader:1238` /
    /// `SaveWorldFlags:1255` field-by-field with the load gates from
    /// `load_header_flags`.
    fn header_section(version: i32) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(cs_string("TileFixture"));
        if version == 179 {
            // exactly v179 stored the seed as an Int32 (`LoadHeader`: `versionNumber
            // != 179 ? ReadString() : ReadInt32().ToString()`, WorldFile.cs:1984).
            b.extend_from_slice(&12345i32.to_le_bytes());
            b.extend_from_slice(&7u64.to_le_bytes()); // generator version
        } else if version >= 179 {
            b.extend(cs_string("12345")); // seed text
            b.extend_from_slice(&7u64.to_le_bytes()); // generator version
        }
        if version >= 181 {
            b.extend_from_slice(&[0x22; 16]); // GUID
        }
        b.extend_from_slice(&3i32.to_le_bytes()); // world id
        b.extend_from_slice(&(-10i32).to_le_bytes()); // left
        b.extend_from_slice(&1000i32.to_le_bytes()); // right
        b.extend_from_slice(&(-20i32).to_le_bytes()); // top
        b.extend_from_slice(&900i32.to_le_bytes()); // bottom
        b.extend_from_slice(&6i32.to_le_bytes()); // maxTilesY
        b.extend_from_slice(&8i32.to_le_bytes()); // maxTilesX
        // flags: GameMode (i32 from 209) + the nine seed bools, EACH gated on
        // its own introduction version (`LoadWorldFlags:2007-2052`: 222/227/
        // 238/239/241/249/266/267/302 — not all nine from 209), creation
        // time, last played.
        if version >= 209 {
            b.extend_from_slice(&[0u8; 4]); // GameMode i32
            for min_version in [222, 227, 238, 239, 241, 249, 266, 267, 302] {
                if version >= min_version {
                    b.push(0);
                }
            }
        } else {
            if version >= 112 {
                b.push(0); // GameMode as bool (absent below 112 — C#-faithful)
            }
            if version == 208 {
                b.push(0);
            }
        }
        if version >= 141 {
            b.extend_from_slice(&[0u8; 8]);
        }
        if version >= 284 {
            b.extend_from_slice(&[0u8; 8]);
        }
        b.push(3); // moon type
        b.extend_from_slice(&[0u8; 4 * 17]); // treeX/treeStyle/caveBackX/caveBackStyle/back styles
        b.extend_from_slice(&4i32.to_le_bytes()); // spawn x
        b.extend_from_slice(&5i32.to_le_bytes()); // spawn y
        b.extend_from_slice(&4.0f64.to_le_bytes()); // world surface
        b.extend_from_slice(&100.0f64.to_le_bytes()); // rock layer
        b.extend_from_slice(&1234.0f64.to_le_bytes()); // time
        b.push(0); // day time
        b.extend_from_slice(&5i32.to_le_bytes()); // moon phase
        b.extend(flags_tail(version));
        b
    }

    /// The flags block after `_tempMoonPhase`, in C# order
    /// (`LoadWorldFlags:2076-2545`), every value the C# default (zero / false)
    /// and the counted lists at their C# lengths — the exact byte shape
    /// `sections::flags::read` walks. This is the table the reader is
    /// characterized against; the writer must produce the identical shape for
    /// an all-default world.
    fn flags_tail(version: i32) -> Vec<u8> {
        let mut b = Vec::new();
        // A run of `n` zero bytes.
        let z = |b: &mut Vec<u8>, n: usize| b.resize(b.len() + n, 0);

        z(&mut b, 2); // _tempBloodMoon, _tempEclipse
        z(&mut b, 8); // dungeonX, dungeonY
        z(&mut b, 1); // WorldGen.crimson
        z(&mut b, if version >= 118 { 11 } else { 10 }); // downedBoss1..downedSlimeKing
        z(&mut b, 7); // savedGoblin..downedPirates
        z(&mut b, 8); // shadowOrbSmashed, spawnMeteor, shadowOrbCount, altarCount, hardMode
        if version >= 257 {
            z(&mut b, 1); // afterPartyOfDoom
        }
        z(&mut b, 20); // invasionDelay, invasionSize, invasionType, invasionX
        if version >= 118 {
            z(&mut b, 8); // slimeRainTime
        }
        if version >= 113 {
            z(&mut b, 1); // sundialCooldown
        }
        z(&mut b, 9); // _tempRaining, _tempRainTime, _tempMaxRain
        z(&mut b, 12); // SavedOreTiers Cobalt/Mythril/Adamantite
        z(&mut b, 8); // setBG 0..7
        z(&mut b, 10); // cloudBGActive, numClouds, windSpeedTarget
        if version < 95 {
            return b;
        }
        z(&mut b, 4); // anglerWhoFinishedToday.Count — empty
        if version < 99 {
            return b;
        }
        z(&mut b, 1); // savedAngler
        if version < 101 {
            return b;
        }
        z(&mut b, 4); // anglerQuest
        if version < 104 {
            return b;
        }
        z(&mut b, 1); // savedStylist
        if version >= 129 {
            z(&mut b, 1); // savedTaxCollector
        }
        if version >= 201 {
            z(&mut b, 1); // savedGolfer
        }
        // W4-f45: the C# read gates the S1-J-3b walk flattened — below 107
        // `invasionSizeStart` is absent (`FakeLoadInvasionStart` re-derives
        // it), below 108 the cultist delay is absent (defaults to 86400),
        // below 109 the block ends, below 128 the dawn byte is absent
        // (`LoadWorldFlags:2174-2228`).
        if version >= 107 {
            z(&mut b, 4); // invasionSizeStart
        }
        if version >= 108 {
            z(&mut b, 4); // _tempCultistDelay
        }
        if version < 109 {
            return b;
        }
        // BannerSystem.Load: the kill counts (the second array only from 289).
        b.extend_from_slice(&293i16.to_le_bytes()); // killCount.Length
        z(&mut b, 293 * 4);
        if version >= 289 {
            b.extend_from_slice(&293i16.to_le_bytes()); // claimableBanners.Length
            z(&mut b, 293 * 2);
        }
        if version < 128 {
            return b;
        }
        z(&mut b, 1); // fastForwardTimeToDawn
        if version < 131 {
            return b;
        }
        z(&mut b, 9); // downedFishron..downedChristmasTree
        if version < 140 {
            return b;
        }
        z(&mut b, 9); // the four tower downeds, the four actives, LunarApocalypseIsUp
        if version >= 170 {
            z(&mut b, 10); // party manual/genuine/cooldown + celebrant count
        }
        if version >= 174 {
            z(&mut b, 13); // sandstorm happening/timeLeft/severity/intended
        }
        if version >= 178 {
            z(&mut b, 4); // savedBartender, DownedInvasionT1..T3
        }
        if version > 194 {
            z(&mut b, 1); // setBG(8) mushroomBG
        }
        if version >= 215 {
            z(&mut b, 1); // setBG(9) underworldBG
        }
        if version > 195 {
            z(&mut b, 3); // setBG(10..12) treeBG2..4
        }
        if version >= 204 {
            z(&mut b, 1); // combatBookWasUsed
        }
        if version >= 207 {
            z(&mut b, 7); // the lantern night snapshot
        }
        if version >= 211 {
            b.extend_from_slice(&13i32.to_le_bytes()); // TreeTops.Load: _variations.Length
            z(&mut b, 13 * 4);
        }
        if version >= 212 {
            z(&mut b, 2); // forceHalloweenForToday, forceXMasForToday
        }
        if version >= 216 {
            z(&mut b, 16); // Copper/Iron/Silver/Gold
        }
        if version >= 217 {
            z(&mut b, 3); // boughtCat/Dog/Bunny
        }
        if version >= 223 {
            z(&mut b, 2); // downedEmpressOfLight, downedQueenSlime
        }
        if version >= 240 {
            z(&mut b, 1); // downedDeerclops
        }
        if version >= 250 {
            z(&mut b, 1); // unlockedSlimeBlueSpawn
        }
        if version >= 251 {
            z(&mut b, 8); // unlockedMerchantSpawn..unlockedPrincessSpawn
        }
        if version >= 259 {
            z(&mut b, 1); // combatBookVolumeTwoWasUsed
        }
        if version >= 260 {
            z(&mut b, 1); // peddlersSatchelWasUsed
        }
        if version >= 261 {
            z(&mut b, 7); // unlockedSlimeGreen/Old/Purple/Rainbow/Red/Yellow/Copper
        }
        if version >= 264 {
            z(&mut b, 2); // fastForwardTimeToDusk, moondialCooldown
        }
        if version >= 287 {
            z(&mut b, 2); // forceHalloweenForever, forceXMasForever
        }
        if version >= 288 {
            z(&mut b, 1); // vampireSeed
        }
        if version >= 296 {
            z(&mut b, 1); // infectedSeed
        }
        if version >= 291 {
            z(&mut b, 8); // _tempMeteorShowerCount, _tempCoinRain
        }
        if version >= 297 {
            z(&mut b, 2); // teamBasedSpawnsSeed, extraSpawnPoints.Length
        }
        if version >= 304 {
            z(&mut b, 1); // dualDungeonsSeed
        }
        if version >= 323 {
            z(&mut b, 2); // moreLightningSeed, noLightningSeed
        }
        if version >= 328 {
            z(&mut b, 1); // noSpidersSeed (`LoadWorldFlags:2537`, `:3344`)
        }
        // W4-f45 final census: the legacy u32 only 299..312 read
        // (`LoadWorldFlags:2540-2543`, the reader's `(299..313)` skip). The
        // table must carry it or a v299..312 synthetic file mis-aligns at the
        // manifest string (the reader would eat the manifest + 3 section bytes
        // as the u32).
        if (299..313).contains(&version) {
            z(&mut b, 4); // the legacy u32 (`:2540-2542`)
        }
        if version >= 299 {
            // WorldGen.Manifest (`WorldFile.cs:1447`, `WorldManifest.cs:50-53`):
            // the serialized default JSON as a .NET string — a 7-bit length
            // prefix (67) plus the 67 UTF-8 bytes, never an empty string.
            b.push(67);
            b.extend_from_slice(
                b"{\"GenPassResults\":[],\"Version\":null,\"GitSHA\":null,\"FinalHash\":null}",
            );
        }
        b
    }

    /// The tile section for the 8x6 fixture world, hand-encoded as the inverse
    /// of `load_tiles` (column-major, chained b1/b2/b3 headers, RLE tail).
    /// Frame bytes follow an active tile only for important kinds.
    fn tile_section(importance: &[usize]) -> Vec<u8> {
        let mut b = Vec::new();
        let mut active = |b: &mut Vec<u8>, kind: i32, fx: i16, fy: i16| {
            b.push(0x02);
            b.push(kind as u8);
            if importance.contains(&(kind as usize)) {
                b.extend_from_slice(&fx.to_le_bytes());
                b.extend_from_slice(&fy.to_le_bytes());
            }
        };
        // Column 0: RLE 1-byte run, active tiles 2 + 144 (frame fix-up), a
        // painted wall, shimmered water.
        b.extend_from_slice(&[0x40, 0x01]); // air x2 (y 0..1)
        active(&mut b, 2, 90, 18);
        active(&mut b, 144, 10, 200);
        b.extend_from_slice(&[0x05, 0x01, 0x10, 5, 9]); // wall 5 painted 9
        b.extend_from_slice(&[0x09, 0x01, 0x80, 128]); // water 128, shimmer
                                                       // Column 1: painted tile, RLE 16-bit run, wall > 255 with coat, honey.
        b.extend_from_slice(&[0x03, 0x01, 0x08]); // active header with paint
        b.push(2);
        if importance.contains(&2) {
            b.extend_from_slice(&90i16.to_le_bytes());
            b.extend_from_slice(&18i16.to_le_bytes());
        }
        b.push(7); // tile paint
        b.extend_from_slice(&[0x80, 2, 0]); // air x2 (16-bit run, y 1..3)
        b.extend_from_slice(&[0x05, 0x01, 0x41, 0x02, 0x34, 0x01]); // wall 308, invisible block
        b.extend_from_slice(&[0x19, 0x01, 0x80, 200]); // honey 200, shimmer
                                                       // Columns 2..7: one 16-bit RLE run covering the whole column.
        for _ in 2..8 {
            b.extend_from_slice(&[0x80, 5, 0]);
        }
        b
    }

    /// The empty encodings of the sections a file carries (C# `Save*` of an
    /// empty store), one chunk per section so the fixture records each pointer.
    /// Version-gated exactly as the load side reads them.
    fn empty_section_chunks(version: i32, present: usize) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = vec![
            vec![0, 0], // 3 chests: i16 count
            vec![0, 0], // 4 signs: i16 count
            // 5 npcs: shimmer count (>= 268), town + tower terminators (>= 140)
            [
                if version >= 268 {
                    vec![0; 4]
                } else {
                    Vec::new()
                },
                vec![0],
                if version >= 140 { vec![0] } else { Vec::new() },
            ]
            .concat(),
            0i32.to_le_bytes().to_vec(), // 6 tile entities: i32 count
            0i32.to_le_bytes().to_vec(), // 7 pressure plates: i32 count
            0i32.to_le_bytes().to_vec(), // 8 town rooms: i32 count
            vec![0u8; 12],               // 9 bestiary: 3 x i32 count
            vec![0],                     // 10 creative powers: terminator
        ];
        // Pre-294 files carry the shared slot count; pre-210/220 lack the last
        // two sections entirely — the caller says how many pointers exist.
        if version < 294 && !v.is_empty() {
            v[0].extend_from_slice(&[0, 0]);
        }
        v.truncate(present.saturating_sub(3));
        v
    }

    /// Builds a full synthetic file: prologue + sections 0..`present`-1 +
    /// footer.
    fn synthetic_file(
        version: i32,
        importance_types: &[usize],
        importance_count: usize,
        present: usize,
    ) -> Vec<u8> {
        synthetic_file_with_tiles(version, importance_types, importance_count, present, None)
    }

    /// [`synthetic_file`] with an optional caller-supplied tile-section body
    /// (pointer 1). `None` uses the shared [`tile_section`].
    fn synthetic_file_with_tiles(
        version: i32,
        importance_types: &[usize],
        importance_count: usize,
        present: usize,
        tile_body: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend_from_slice(&version.to_le_bytes());
        if version >= 135 {
            file.extend(file_metadata()); // FileMetadata
        }
        file.extend_from_slice(&(present as i16).to_le_bytes());
        let ptr_at = file.len();
        file.extend_from_slice(&vec![0u8; 4 * present]); // pointer placeholders
        file.extend_from_slice(&(importance_count as u16).to_le_bytes());
        file.extend(importance_bitmap(importance_types, importance_count));

        let mut pointers = [0usize; 11];
        pointers[0] = file.len();
        file.extend(header_section(version));
        pointers[1] = file.len();
        match tile_body {
            Some(body) => file.extend_from_slice(body),
            None => file.extend(tile_section(importance_types)),
        }
        pointers[2] = file.len();
        for (i, chunk) in empty_section_chunks(version, present)
            .into_iter()
            .enumerate()
        {
            file.extend(chunk);
            pointers[3 + i] = file.len();
        }
        for (i, p) in pointers.iter().take(present).enumerate() {
            file[ptr_at + 4 * i..ptr_at + 4 * i + 4].copy_from_slice(&(*p as i32).to_le_bytes());
        }
        file.push(1); // footer bool
        file.extend(cs_string("TileFixture"));
        file.extend_from_slice(&3i32.to_le_bytes());
        file
    }

    /// [`synthetic_file`] with a caller-supplied pointer-6 section body: the
    /// legacy dummies fixtures need bytes the shared empty chunk cannot express.
    fn synthetic_file_with_tile_entities(
        version: i32,
        importance_types: &[usize],
        importance_count: usize,
        present: usize,
        te_section: Vec<u8>,
    ) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend_from_slice(&version.to_le_bytes());
        if version >= 135 {
            file.extend(file_metadata());
        }
        file.extend_from_slice(&(present as i16).to_le_bytes());
        let ptr_at = file.len();
        file.extend_from_slice(&vec![0u8; 4 * present]);
        file.extend_from_slice(&(importance_count as u16).to_le_bytes());
        file.extend(importance_bitmap(importance_types, importance_count));

        let mut pointers = [0usize; 11];
        pointers[0] = file.len();
        file.extend(header_section(version));
        pointers[1] = file.len();
        file.extend(tile_section(importance_types));
        pointers[2] = file.len();
        for (i, mut chunk) in empty_section_chunks(version, present)
            .into_iter()
            .enumerate()
        {
            if i == 3 {
                chunk = te_section.clone(); // pointer 6: tile entities / dummies
            }
            file.extend(chunk);
            pointers[3 + i] = file.len();
        }
        for (i, p) in pointers.iter().take(present).enumerate() {
            file[ptr_at + 4 * i..ptr_at + 4 * i + 4].copy_from_slice(&(*p as i32).to_le_bytes());
        }
        file.push(1);
        file.extend(cs_string("TileFixture"));
        file.extend_from_slice(&3i32.to_le_bytes());
        file
    }

    /// The default fixture: v326, 11 pointers.
    fn fixture() -> Vec<u8> {
        synthetic_file(VER, &[2, 144], 160, 11)
    }

    /// D1-3 / D2-1 — a 116..121 world's pointer-6 section is the dummies list
    /// (`LoadDummies:2908-2916`). One dummy must consume exactly, or the
    /// mandatory `Position == positions[6]` check (`WorldFile.cs:1827-1830`) rejects
    /// the whole world; the pre-fix port always ran the modern reader here.
    #[test]
    fn d1_3_a_v116_world_with_dummies_loads() {
        let dummies = [
            &1i32.to_le_bytes()[..],
            &17i16.to_le_bytes()[..],
            &23i16.to_le_bytes()[..],
        ]
        .concat();
        let data = synthetic_file_with_tile_entities(116, &[2, 144], 160, 7, dummies);
        let world = parse(&data).expect("a v116 world with one dummy loads");
        assert_eq!((world.width, world.height), (8, 6));
        assert!(
            world.tile_entities.live_entities().next().is_none(),
            "legacy dummies are discarded, as in C#"
        );
    }

    #[test]
    fn parses_the_synthetic_world_header() {
        let data = fixture();
        let world = parse(&data).expect("synthetic world parses");
        assert_eq!(world.name, "TileFixture");
        assert_eq!((world.width, world.height), (8, 6));
        assert_eq!((world.spawn_x, world.spawn_y), (4, 5));
        assert_eq!(world.world_surface, 4.0);
        assert_eq!(world.rock_layer, 100.0);
        assert_eq!(world.time, 1234.0);
        assert!(!world.day_time);
        assert_eq!(world.moon_type, 3);
        assert_eq!(world.moon_phase, 5);
    }

    /// The tile `load_tiles` builds for an empty cell: `Tile::default()`.
    /// `LoadHeader` seeds the grid from `WorldGen.clearWorld()` whose
    /// `Tile.ClearEverything` leaves the frames at 0; only the ACTIVE
    /// non-important arm writes -1 (`WorldFile.cs:2601-2605`), so an inactive
    /// record never touches them (B4).
    fn air_tile() -> Tile {
        Tile::default()
    }

    #[test]
    fn parses_the_tile_section_column_major() {
        let data = fixture();
        let world = parse(&data).expect("synthetic world parses");
        let at = |x, y| world.tiles[world.index(x, y)];

        // RLE 1-byte run fills two air tiles.
        assert_eq!(at(0, 0), air_tile());
        assert_eq!(at(0, 1), air_tile());
        // An important active tile carries its frames.
        let t = at(0, 2);
        assert_eq!(t.kind, 2);
        assert_ne!(t.flags & FLAG_ACTIVE, 0);
        assert_eq!((t.frame_x, t.frame_y), (90, 18));
        // kind 144 has its frameY forced to 0 on load.
        let t = at(0, 3);
        assert_eq!(t.kind, 144);
        assert_eq!((t.frame_x, t.frame_y), (10, 0));
        // Wall paint rides the sparse extras table.
        assert_eq!(at(0, 4).wall, 5);
        assert_eq!(world.wall_paint(0, 4), 9);
        // Water + shimmer.
        assert_eq!(at(0, 5).liquid, 128);
        assert_ne!(at(0, 5).flags & FLAG_LIQUID_SHIMMER, 0);
        // Tile paint is packed into meta.
        let t = at(1, 0);
        assert_eq!(t.paint(), 7);
        assert_eq!((t.frame_x, t.frame_y), (90, 18));
        // A 16-bit wall id and the invisible-block coat.
        assert_eq!(at(1, 4).wall, 308);
        assert!(world.invisible_block(1, 4));
        // Honey + shimmer: the C# shimmer arm SUPPRESSES honey (D1-5).
        assert_eq!(at(1, 5).liquid, 200);
        assert_eq!(at(1, 5).flags & FLAG_LIQUID_HONEY, 0);
        assert_ne!(at(1, 5).flags & FLAG_LIQUID_SHIMMER, 0);
        // The last RLE tile of a column also fills the run.
        assert_eq!(at(3, 3), air_tile());
    }

    /// c3184 / a20-087: C# `Tile.color` ORs the raw paint byte into
    /// `sTileHeader` (`Tile.cs:584-587`) and `Tile.wallColor` into `bTileHeader`
    /// (`Tile.cs:340-343`). The high bits are header bits — active/inActive/wire
    /// and the liquid-kind code/wire4 — never coatings.
    #[test]
    fn c3184_high_bits_of_paint_and_wall_color_follow_the_csharp_headers() {
        let mut tiles = Vec::new();
        // Col 0 row 0: active kind 2 (important -> frames), paint 0xC5 = low 5
        // bits 5 + inActive 0x40 + wire 0x80 (`Tile.cs:584-592`, `:623-638`).
        tiles.extend_from_slice(&[0x03, 0x01, 0x08, 2, 90, 0, 18, 0, 0xC5]);
        // Col 0 row 1: empty cell, wall 5, wallColor 0xE9 = paint 9 +
        // shimmer code 0x60 + wire4 0x80 (`Tile.cs:335-343`, `:345-452`).
        tiles.extend_from_slice(&[0x05, 0x01, 0x10, 5, 0xE9]);
        // Col 0 row 2: wall 5 with wallColor 0x49 (honey code 0x40 + paint 9)
        // and water liquid (b4 liquid code 1): C# leaves the wall-derived
        // bTileHeader bits alone in the `b5 == 1` arm (`WorldFile.cs:2631-2641`).
        tiles.extend_from_slice(&[0x0D, 0x01, 0x10, 5, 0x49, 128]);
        tiles.extend_from_slice(&[0x40, 2]); // col 0 y3..5 air
        for _ in 1..8 {
            tiles.extend_from_slice(&[0x80, 5, 0]); // cols 1..7 air
        }
        let data = synthetic_file_tiles(VER, &[2, 144], 160, 11, &tiles);
        let world = parse(&data).expect("the header-bit fixture parses");

        let t0 = world.tiles[world.index(0, 0)];
        assert_eq!(t0.kind, 2);
        assert!(t0.active(), "active stays set");
        assert!(t0.inactive(), "paint bit6 lands in inActive() (sTileHeader 0x40)");
        assert_eq!(t0.paint(), 5, "low 5 bits are the paint");
        assert!(world.wires.get(0, 0, WireColor::Red), "paint bit7 lands in wire()");

        let t1 = world.tiles[world.index(0, 1)];
        assert!(!t1.active() && !t1.inactive());
        assert_eq!(t1.kind, 0);
        assert_eq!(world.wall_paint(0, 1), 9, "low 5 bits are the wall paint");
        assert_eq!(
            t1.liquid_kind(),
            LiquidKind::Shimmer,
            "wallColor bits 5..6 are the liquid-kind code"
        );
        assert!(world.wires.get(0, 1, WireColor::Yellow), "wallColor bit7 is wire4()");
        assert!(!world.invisible_block(0, 1), "no Echo coating from wallColor bit5");
        assert!(!world.invisible_wall(0, 1), "no Echo-wall coating from bit6");
        assert!(!world.fullbright_wall(0, 1), "no Glow coating from bit7");
        assert_eq!(world.extras_at(world.index(0, 1)), 9, "only the wall paint in extras");

        let t2 = world.tiles[world.index(0, 2)];
        assert_eq!(t2.liquid, 128);
        assert_eq!(t2.liquid_kind(), LiquidKind::Honey, "water leaves the wall-derived code");
    }

    /// c3184 / a20-086: the file bitmap (`importance[]`) can be longer than
    /// `TileID.Count`, but `TileID.Sets.SaveSlopes[tile.type]` (`WorldFile.cs:2658`)
    /// and `WorldGen.tileCounts[num2]` (`:2725`) index the compiled 754-entry
    /// tables, so C# throws IndexOutOfRange for any active kind >= 754.
    #[test]
    fn c3184_a_tile_kind_at_or_above_tile_count_is_rejected() {
        let head = |kind: u16| {
            let mut tiles = Vec::new();
            tiles.push(0x22); // active (0x02) + 16-bit type (0x20)
            tiles.push(kind as u8);
            tiles.push((kind >> 8) as u8);
            tiles.extend_from_slice(&[0x40, 4]); // col 0: y1..5 air
            for _ in 1..8 {
                tiles.extend_from_slice(&[0x80, 5, 0]); // cols 1..7 air
            }
            tiles
        };
        // 760-bit all-false bitmap: `importance[754]` is in range, but C# still
        // throws at `tileCounts[754]` after the tile pass.
        let data = synthetic_file_tiles(VER, &[], 760, 11, &head(754));
        assert!(
            parse(&data).is_err(),
            "kind 754 is at TileID.Count and C# rejects it (tileCounts[754])"
        );
        // 753, the last valid id, still loads.
        let data = synthetic_file_tiles(VER, &[], 760, 11, &head(753));
        let world = parse(&data).expect("kind 753 (the last id) loads");
        assert_eq!(world.tiles[world.index(0, 0)].kind, 753);
    }

    #[test]
    fn the_importance_bitmap_round_trips_lsb_first() {
        let data = fixture();
        // The file's own bitmap keys the tile decoder and is only 160 bits
        // (`LoadFileFormatHeader:1955-1974`). `world.frame_important` mirrors
        // the compiled `Main.tileFrameImportant` table (B3), so the parsed
        // bitmap has to be read off the section table.
        let table = SectionTable::open(&data).expect("opens");
        let imp = &table.importance;
        assert_eq!(imp.len(), 160);
        assert!(imp[2] && imp[144]);
        assert!(!imp[0] && !imp[159]);
        // The world still decodes through that bitmap: kind 2 and 144 carry
        // their frames.
        let world = parse(&data).expect("synthetic world parses");
        assert_eq!(
            (world.tiles[world.index(0, 2)].frame_x, world.tiles[world.index(0, 2)].frame_y),
            (90, 18)
        );
    }

    /// The 754-bit bitmap (`TileID.Count`, `TileID.cs:1945`) is 94 full bytes
    /// plus a 2-bit partial trailing byte (754 = 94 * 8 + 2): `SaveFileFormatHeader`
    /// writes the full bytes in the loop and the partial 95th byte in the
    /// trailing `if (b2 != 1) writer.Write(b);` arm (`WorldFile.cs:1201-1221`).
    #[test]
    fn the_754_bit_partial_tail_bitmap_parses() {
        let data = synthetic_file(VER, &[0, 7, 753], 754, 11);
        // `world.frame_important` mirrors the compiled table; the file's
        // bitmap (what the tile decoder consumes) is the section-table copy.
        let table = SectionTable::open(&data).expect("opens");
        assert_eq!(table.importance.len(), 754);
        assert!(table.importance[0]);
        assert!(table.importance[7]);
        assert!(table.importance[753]);
        assert!(!table.importance[8]);
        let _world = parse(&data).expect("synthetic world parses");
        // 754 bits take 94 full bytes + 1 partial: 70-byte prologue + count + 95 bytes.
        let header_at = 70 + 2 + 95;
        assert_eq!(data[header_at], 11); // first byte of "TileFixture"
    }

    /// The genuine `% 8 == 0` corner (`SaveFileFormatHeader:1201-1221`): a
    /// 752-bit table is exactly 94 bytes and the trailing `b2 != 1` arm is not
    /// taken, so the header starts right after the 94th byte.
    #[test]
    fn the_752_bit_full_byte_bitmap_parses() {
        let data = synthetic_file(VER, &[0, 7, 751], 752, 11);
        let table = SectionTable::open(&data).expect("opens");
        assert_eq!(table.importance.len(), 752);
        assert!(table.importance[0]);
        assert!(table.importance[7]);
        assert!(table.importance[751]);
        assert!(!table.importance[8]);
        let _world = parse(&data).expect("synthetic world parses");
        let header_at = 70 + 2 + 94;
        assert_eq!(data[header_at], 11); // first byte of "TileFixture"
    }

    /// c3182 / a20-084: `LoadHeader:2001-2003` stores `Main.maxTilesY`/
    /// `Main.maxTilesX` straight from the header and calls
    /// `WorldGen.clearWorld()`; the C# has no upper-bound refusal. A 20 001 x 1
    /// grid is the smallest world over the old port-only 20 000 cap.
    #[test]
    fn c3182_a_world_wider_than_20000_is_not_refused() {
        let width = 20_001i32;
        let tiles = vec![0u8; width as usize]; // one air record per 1-row column
        let mut data = synthetic_file_with_tiles(VER, &[2, 144], 160, 11, Some(&tiles));
        let header_at = 70 + 2 + 20; // prologue + u16 160 + ceil(160/8) bitmap
        assert_eq!(
            &data[header_at + 62..header_at + 66],
            &6i32.to_le_bytes(),
            "maxTilesY slot"
        );
        assert_eq!(
            &data[header_at + 66..header_at + 70],
            &8i32.to_le_bytes(),
            "maxTilesX slot"
        );
        data[header_at + 62..header_at + 66].copy_from_slice(&1i32.to_le_bytes());
        data[header_at + 66..header_at + 70].copy_from_slice(&width.to_le_bytes());
        let world = parse(&data).expect("width > 20000 is accepted as in C#");
        assert_eq!((world.width, world.height), (width, 1));
    }

    /// c29648: a crafted width x height past `MAX_WORLD_TILES` is a clean Err
    /// (the C# fails inside LoadWorld's try/catch), never a panic/abort in
    /// `World::new`'s eager allocation.
    #[test]
    fn c29648_an_oversized_world_header_is_refused() {
        let mut data = synthetic_file_with_tiles(VER, &[2, 144], 160, 11, None);
        let header_at = 70 + 2 + 20;
        data[header_at + 62..header_at + 66].copy_from_slice(&100_000i32.to_le_bytes());
        data[header_at + 66..header_at + 70].copy_from_slice(&100_000i32.to_le_bytes());
        let err = parse(&data).expect_err("oversized header is refused");
        assert!(err.to_string().contains("implausible world size"), "{err}");
    }

    #[test]
    fn rejects_old_versions_and_broken_reads() {
        // `WorldFile.LoadWorld:715-728`: `num2 <= 0 -> StatusID.UnknownError`;
        // the old-format range 1..=87 is NO LONGER rejected — it dispatches to
        // `load_old_world` (`LoadWorld_Version1_Old_BeforeRelease88`, `:727`),
        // covered by `old_before_release_88_worlds_dispatch_to_the_old_loader`.
        let mut data = fixture();
        data[0..4].copy_from_slice(&0i32.to_le_bytes());
        assert!(parse(&data).is_err(), "v0 is UnknownError");
        let mut data = fixture();
        data[0..4].copy_from_slice(&(-7i32).to_le_bytes());
        assert!(parse(&data).is_err(), "a negative version is UnknownError");
        // A truncated file never panics: it bails on the short read.
        let data = fixture();
        assert!(parse(&data[..80]).is_err());
        // A negative RLE run is zero extra copies (D1-8): the C# loop is
        // `while (num3 > 0)`, so a record whose 16-bit run decodes negative
        // still loads, covering just its origin tile. Build the tile section
        // byte-consistently (an 8x6 air grid) with a negative first record so
        // the reader's run/clamp is what is under test, not an out-of-range
        // in-place patch (the old offset pointed at the header section).
        let mut tiles = Vec::new();
        tiles.extend_from_slice(&[0x80, 0xFF, 0xFF]); // y0: 16-bit run -1 -> 0 copies
        tiles.extend_from_slice(&[0x40, 0x04]); // y1..5: 1-byte run 4
        for _ in 1..8 {
            tiles.extend_from_slice(&[0x40, 0x05]); // each remaining column: run 5
        }
        let data = synthetic_file_with_tiles(VER, &[2, 144], 160, 11, Some(&tiles));
        let world = parse(&data).expect("a negative run is valid (0 copies)");
        assert_eq!((world.width, world.height), (8, 6));
        assert_eq!(world.tiles.len(), 8 * 6, "every column still fills");
    }

    /// A pre-release-88 old-format world (`LoadWorld_Version1_Old_BeforeRelease88`,
    /// `WorldFile.cs:3485-4018`): a 2x2 air grid, no chests, no signs, no NPCs,
    /// every header/flags gate written for `version` (v87 or v1).
    fn old_world_fixture(version: i32) -> Vec<u8> {
        old_world_fixture_custom(version, false, None, None)
    }

    /// [`old_world_fixture`] (v87) with a sign tile 55 at (0, 0) and
    /// caller-supplied 1000-slot chest/sign record blocks (A05-0200 test).
    fn old_world_fixture_custom(
        version: i32,
        sign_tile_at_origin: bool,
        chest_block: Option<&[u8]>,
        sign_block: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&version.to_le_bytes());
        b.extend_from_slice(&cs_string("OldWorld"));
        // worldId, left/right/top/bottom, maxTilesY, maxTilesX (`:3494-3500`)
        for v in [424242i32, -10, 100, -20, 80, 2, 2] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        if version >= 112 {
            b.push(0); // GameMode bool (`:3503`)
        }
        if version >= 63 {
            b.push(2); // moonType (`:3511`)
        }
        if version >= 44 {
            // treeX[3] + treeStyle[4] (`:3520-3526`)
            for v in [1i32, 2, 3, 4, 5, 6, 7] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        if version >= 60 {
            // caveBackX[3], caveBackStyle[4], iceBackStyle (`:3530-3537`)
            for v in [11i32, 22, 33, 1, 2, 3, 4, 1] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            if version >= 61 {
                for v in [2i32, 3] {
                    b.extend_from_slice(&v.to_le_bytes()); // jungle, hell
                }
            }
        }
        // spawn, surface, rock, time, dayTime, moonPhase, bloodMoon (`:3548-3555`)
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&12i32.to_le_bytes());
        b.extend_from_slice(&50.5f64.to_le_bytes());
        b.extend_from_slice(&100.25f64.to_le_bytes());
        b.extend_from_slice(&1234.5f64.to_le_bytes());
        b.push(1);
        b.extend_from_slice(&3i32.to_le_bytes());
        b.push(1);
        if version >= 70 {
            b.push(0); // eclipse (`:3558`)
        }
        b.extend_from_slice(&77i32.to_le_bytes()); // dungeonX (`:3561`)
        b.extend_from_slice(&88i32.to_le_bytes()); // dungeonY
        if version >= 56 {
            b.push(1); // crimson (`:3565`)
        }
        // downed/saved block (`:3571-3623`)
        b.extend_from_slice(&[1, 0, 1]); // downedBoss1..3
        if version >= 66 {
            b.push(0); // downedQueenBee
        }
        if version >= 44 {
            b.extend_from_slice(&[1, 0, 1, 0]); // mech1/2/3/any
        }
        if version >= 64 {
            b.extend_from_slice(&[1, 0]); // plant, golem
        }
        if version >= 29 {
            b.extend_from_slice(&[1, 0]); // savedGoblin, savedWizard
            if version >= 34 {
                b.push(0); // savedMech
                if version >= 80 {
                    b.push(1); // savedStylist
                }
            }
            if version >= 129 {
                b.push(0); // savedTaxCollector
            }
            if version >= 201 {
                b.push(0); // savedGolfer
            }
            b.push(1); // downedGoblins
        }
        if version >= 32 {
            b.push(0); // downedClown
        }
        if version >= 37 {
            b.push(1); // downedFrost
        }
        if version >= 56 {
            b.push(0); // downedPirates
        }
        // orbs/meteor/count (`:3624-3626`), altar/hardMode (`:3627-3631`), invasion
        b.extend_from_slice(&[1, 0, 2]);
        if version >= 23 {
            b.extend_from_slice(&3i32.to_le_bytes());
            b.push(1);
        }
        b.extend_from_slice(&4i32.to_le_bytes());
        b.extend_from_slice(&60i32.to_le_bytes());
        b.extend_from_slice(&1i32.to_le_bytes());
        b.extend_from_slice(&99.5f64.to_le_bytes());
        if version >= 113 {
            b.push(7); // sundialCooldown (`:3638`)
        }
        if version >= 53 {
            b.push(1); // raining
            b.extend_from_slice(&500i32.to_le_bytes());
            b.extend_from_slice(&0.5f32.to_le_bytes());
        }
        if version >= 54 {
            for v in [221i32, 222, 223] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        if version >= 55 {
            b.extend_from_slice(&[1, 2, 3]);
        }
        if version >= 60 {
            b.extend_from_slice(&[4, 5, 6, 7, 8]);
            b.extend_from_slice(&1234i32.to_le_bytes()); // cloudBGActive
        }
        if version >= 62 {
            b.extend_from_slice(&150i16.to_le_bytes());
            b.extend_from_slice(&0.4f32.to_le_bytes());
        }
        // 4 air tiles (2x2): active, the <=25 spare bool, wall, liquid, and the
        // version-gated wire/slope/actuator/run bytes (`:3727-3875`).
        for k in 0..4 {
            if k == 0 && sign_tile_at_origin {
                debug_assert_eq!(version, 87);
                // Active sign tile (kind 55, frame-important): kind u16, the
                // frameX/frameY pair, no color/wall/liquid/wire, zero run.
                b.push(1);
                b.extend_from_slice(&55u16.to_le_bytes());
                b.extend_from_slice(&0i16.to_le_bytes()); // frameX
                b.extend_from_slice(&0i16.to_le_bytes()); // frameY
                b.push(0); // color bool
                b.push(0); // wall
                b.push(0); // liquid
                b.push(0); // wire red
                b.extend_from_slice(&[0, 0]); // wire2, wire3
                b.push(0); // halfBrick
                b.push(0); // slope
                b.extend_from_slice(&[0, 0]); // actuator, inActive
                b.extend_from_slice(&0i16.to_le_bytes()); // run
                continue;
            }
            b.push(0); // active
            if version <= 25 {
                b.push(0);
            }
            b.push(0); // wall
            b.push(0); // liquid
            if version >= 33 {
                b.push(0); // wire
            }
            if version >= 43 {
                b.extend_from_slice(&[0, 0]); // wire2, wire3
            }
            if version >= 41 {
                b.push(0); // halfBrick
                if version >= 49 {
                    b.push(0); // slope
                }
            }
            if version >= 42 {
                b.extend_from_slice(&[0, 0]); // actuator, inActive
            }
            if version >= 25 {
                b.extend_from_slice(&0i16.to_le_bytes()); // run
            }
        }
        match chest_block {
            Some(block) => b.extend_from_slice(block),
            None => b.extend_from_slice(&vec![0u8; 1000]), // 1000 chest slots, absent
        }
        match sign_block {
            Some(block) => b.extend_from_slice(block),
            None => b.extend_from_slice(&vec![0u8; 1000]), // 1000 sign slots, absent
        }
        b.push(0); // NPC list terminator
        if (31..=83).contains(&version) {
            let mut names = 9usize;
            if version >= 35 {
                names += 1;
                if version >= 65 {
                    names += 8;
                    if version >= 79 {
                        names += 1;
                    }
                }
            }
            for _ in 0..names {
                b.extend_from_slice(&cs_string("")); // v31..83 NPC names
            }
        }
        if version >= 7 {
            b.push(1); // footer confirmation (`:4006-4017`)
            b.extend_from_slice(&cs_string("OldWorld"));
            b.extend_from_slice(&424242i32.to_le_bytes());
        }
        b
    }

    /// c3181 / a20-083 — `WorldFile.cs:727`:
    /// `num2 > 87 ? LoadWorld_Version2 : LoadWorld_Version1_Old_BeforeRelease88`.
    /// v87 is the boundary (old loader), v1 the earliest serial format. Both
    /// parse through the ported legacy loader with the C# field order/gates;
    /// version <= 0 stays UnknownError (pinned in
    /// `rejects_old_versions_and_broken_reads`).
    #[test]
    fn old_before_release_88_worlds_dispatch_to_the_old_loader() {
        let loaded = parse_with_sections(&old_world_fixture(87))
            .expect("a v87 old-format world loads");
        let w = &loaded.world;
        assert_eq!(loaded.version, 87);
        assert_eq!(w.name, "OldWorld");
        assert_eq!(w.world_id, 424242);
        // A05-0199: the stored right/bottom (100/80) are overwritten by
        // `setWorldSize` (2*16); left/top stay as read.
        assert_eq!(w.bounds, Some([-10, 32, -20, 32]));
        assert_eq!((w.width, w.height), (2, 2));
        assert_eq!(w.game_mode, 0, "v87 < 112: GameMode is classic");
        assert_eq!(w.moon_type, 2);
        assert_eq!(w.tree_x, [1, 2, 3]);
        assert_eq!(w.tree_style, [4, 5, 6, 7]);
        assert_eq!(w.cave_back_x, [11, 22, 33, 0]);
        assert_eq!(w.cave_back_style, [1, 2, 3, 4]);
        assert_eq!(w.ice_back_style, 1);
        assert_eq!(w.jungle_back_style, 2);
        assert_eq!(w.hell_back_style, 3);
        assert_eq!((w.spawn_x, w.spawn_y), (10, 12));
        assert_eq!(w.world_surface, 50.5);
        assert_eq!(w.rock_layer, 100.25);
        assert_eq!(w.time, 1234.5);
        assert!(w.day_time);
        assert_eq!(w.moon_phase, 3);
        assert!(w.blood_moon);
        assert!(!w.eclipse);
        assert_eq!((w.dungeon_x, w.dungeon_y), (77, 88));
        assert!(w.crimson);
        assert!(w.downed_eoc && !w.downed_eow && w.downed_skeletron);
        assert!(!w.downed_queen_bee);
        assert!(
            w.downed_mech_boss1
                && !w.downed_mech_boss2
                && w.downed_mech_boss3
                && !w.downed_mech_boss_any
        );
        assert!(w.downed_plant_boss && !w.downed_golem);
        assert!(w.saved_goblin && !w.saved_wizard && !w.saved_mech && w.saved_stylist);
        assert!(w.downed_goblins && !w.downed_clown && w.downed_frost && !w.downed_pirates);
        assert!(w.shadow_orb_smashed && !w.spawn_meteor);
        assert_eq!(w.shadow_orb_count, 2);
        assert_eq!(w.altars_smashed, 3);
        assert!(w.hard_mode);
        assert_eq!(
            (w.invasion_delay, w.invasion_size, w.invasion_type),
            (4, 60, 1)
        );
        assert_eq!(w.invasion_x, 99.5);
        assert_eq!(
            w.invasion_size_start, 80,
            "FakeLoadInvasionStart: 80 + ceil((60-80)/40)*40"
        );
        assert!(w.raining);
        assert_eq!(w.rain_time, 500);
        assert_eq!(w.max_raining, 0.5);
        assert_eq!(w.ore_tiers.cobalt, 221);
        assert_eq!(w.ore_tiers.mythril, 222);
        assert_eq!(w.ore_tiers.adamantite, 223);
        assert_eq!(
            w.ore_tiers.copper, 166,
            "clearWorld resets the quartet to -1; zero ore tiles tie to tin"
        );
        assert_eq!(w.forest_bg_styles, [1, 1, 1, 1], "setBG(0) and setBG(10..12) share style");
        assert_eq!(w.corrupt_bg_style, 2);
        assert_eq!(w.jungle_bg_style, 3);
        assert_eq!(w.snow_bg_style, 4);
        assert_eq!(w.hallow_bg_style, 5);
        assert_eq!(w.crimson_bg_style, 6);
        assert_eq!(w.desert_bg_style, 7);
        assert_eq!(w.ocean_bg_style, 8);
        assert_eq!(w.cloud_bg_active, 1234);
        assert_eq!(w.num_clouds, 150);
        assert_eq!(w.wind_speed_target, 0.4);
        assert!(w.tiles.iter().all(|t| !t.active()));
        assert_eq!(w.frame_important.len(), crate::tiledata::TILE_COUNT);
        assert!(w.seed_text.is_empty() && w.seed_text_known);
        assert_eq!(w.unique_id, [0u8; 16], "a pre-181 old world has Guid.Empty");
        assert_eq!(w.generator_version, 0);
        assert!(loaded.sections.chests.is_empty());
        assert!(loaded.sections.signs.is_empty());
        assert!(loaded.sections.npcs.town.is_empty());

        // v1: the earliest serial format (no game mode/moon/tree/cave styles/
        // ore tiers/rain/eclipse/crimson gates, no footer). The deterministic
        // genRand stand-ins fill the RNG-gated fields; the rest follows C#.
        let loaded = parse_with_sections(&old_world_fixture(1))
            .expect("a v1 old-format world loads");
        let w = &loaded.world;
        assert_eq!(loaded.version, 1);
        assert_eq!(w.name, "OldWorld");
        assert_eq!((w.width, w.height), (2, 2));
        assert_eq!(w.game_mode, 0);
        assert!(!w.crimson);
        assert_eq!(w.ore_tiers.cobalt, 107);
        assert_eq!(w.ore_tiers.mythril, 108);
        assert_eq!(w.ore_tiers.adamantite, 111);
        assert_eq!(w.ore_tiers.copper, 166);
        assert_eq!((w.spawn_x, w.spawn_y), (10, 12));
        assert_eq!(w.moon_phase, 3);
        assert!(w.blood_moon);
        assert!(w.tiles.iter().all(|t| !t.active()));
    }

    /// A05-0200 — the pre-88 loader keeps the 0..999 record index for chests
    /// (`Chest.CreateWorldChest(l, x, y)` → `Main.chest[l]`) and signs
    /// (`Main.sign[n] = new Sign()`); skipped/invalid records leave holes.
    #[test]
    fn a05_0200_old_format_loader_keeps_chest_and_sign_record_slots() {
        // Chest block: slot 0 absent, slot 1 present with one item, 2..999
        // absent. Sign block: slot 0 present but on an air tile (dropped by
        // the C#), slot 1 absent, slot 2 present on the sign tile (0, 0).
        let mut chest_block = vec![0u8, 1];
        chest_block.extend_from_slice(&0i32.to_le_bytes()); // x
        chest_block.extend_from_slice(&0i32.to_le_bytes()); // y
        chest_block.extend_from_slice(&cs_string("Slot")); // name (>= 85)
        chest_block.extend_from_slice(&5i16.to_le_bytes()); // slot 0 stack
        chest_block.extend_from_slice(&2i32.to_le_bytes()); // slot 0 type
        chest_block.push(0); // slot 0 prefix
        for _ in 1..40 {
            chest_block.extend_from_slice(&0i16.to_le_bytes()); // empty air
        }
        chest_block.extend_from_slice(&vec![0u8; 998]); // slots 2..999 absent

        let mut sign_block = vec![1u8];
        sign_block.extend_from_slice(&cs_string("gone"));
        sign_block.extend_from_slice(&1i32.to_le_bytes()); // x
        sign_block.extend_from_slice(&1i32.to_le_bytes()); // y (air tile)
        sign_block.push(0); // slot 1 absent
        sign_block.push(1); // slot 2 present
        sign_block.extend_from_slice(&cs_string("here"));
        sign_block.extend_from_slice(&0i32.to_le_bytes());
        sign_block.extend_from_slice(&0i32.to_le_bytes());
        sign_block.extend_from_slice(&vec![0u8; 997]); // slots 3..999 absent

        let data = old_world_fixture_custom(
            87,
            true,
            Some(&chest_block),
            Some(&sign_block),
        );
        let loaded = parse_with_sections(&data).expect("v87 world loads");
        // Chest record 1 rides slot 1; slot 0 is the tombstone sentinel.
        assert_eq!(loaded.sections.chests.len(), 2);
        assert_eq!(
            (loaded.sections.chests[0].x, loaded.sections.chests[0].y),
            (i32::MIN, i32::MIN)
        );
        assert_eq!(loaded.sections.chests[0].max_items, 0);
        assert_eq!(
            (loaded.sections.chests[1].x, loaded.sections.chests[1].y),
            (0, 0)
        );
        assert_eq!(loaded.sections.chests[1].name, "Slot");
        assert_eq!(loaded.sections.chests[1].slots[0].stack, 5);
        // Signs: the invalid slot 0 and the absent slot 1 are sentinels; the
        // valid record stays at index 2.
        let sentinel = sections::WldSign {
            text: String::new(),
            x: i32::MIN,
            y: i32::MIN,
        };
        assert_eq!(loaded.sections.signs.len(), 3);
        assert_eq!(loaded.sections.signs[0], sentinel);
        assert_eq!(loaded.sections.signs[1], sentinel);
        assert_eq!(
            loaded.sections.signs[2],
            sections::WldSign {
                text: "here".into(),
                x: 0,
                y: 0
            }
        );
        // `apply_loaded` turns the sentinels into `None` holes at the same
        // slot ids (`Main.sign[2]` lives, `Main.sign[0..2]` stay null).
        let mut world = loaded.world;
        sections::signs::apply_loaded(&mut world, &loaded.sections.signs);
        assert_eq!(world.signs.len(), 3);
        assert!(world.signs[0].is_none());
        assert!(world.signs[1].is_none());
        assert_eq!(
            world.signs[2].as_ref().map(|s| s.text.as_str()),
            Some("here")
        );
    }

    // --- DW-1.1: the split changed no behavior ------------------------------

    /// A per-test scratch dir under the system temp dir (tr-core has no
    /// tempfile dev-dependency).
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tr-wld-p1-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn at(world: &World, x: i32, y: i32) -> Tile {
        world.tiles[world.index(x, y)]
    }

    #[test]
    fn test_DW_1_1_load_keeps_its_signature_and_reads_a_file() {
        let path = scratch("load-fixture").join("fixture.wld");
        std::fs::write(&path, fixture()).expect("write fixture");
        let world = load(&path).expect("load reads the synthetic file");
        assert_eq!(world.name, "TileFixture");
        assert_eq!((world.width, world.height), (8, 6));
        assert_eq!((world.spawn_x, world.spawn_y), (4, 5));
        assert_eq!(at(&world, 0, 2).kind, 2);
        let _ = std::fs::remove_dir_all(scratch("load-fixture"));
    }

    // --- DW-1.3: pointer verification ---------------------------------------

    #[test]
    fn test_DW_1_3_rejects_a_misaligned_header_pointer() {
        // pointers[1] shifted 3 bytes later: the header does not end there.
        let mut data = fixture();
        let at = 26 + 4;
        let bad = i32::from_le_bytes(data[at..at + 4].try_into().unwrap()) + 3;
        data[at..at + 4].copy_from_slice(&bad.to_le_bytes());
        assert!(parse(&data).is_err());
    }

    #[test]
    fn test_DW_1_3_rejects_a_misaligned_file_format_header() {
        // pointers[0] shifted: the file-format header ends mid-bitmap.
        let mut data = fixture();
        let at = 26;
        let bad = i32::from_le_bytes(data[at..at + 4].try_into().unwrap()) + 1;
        data[at..at + 4].copy_from_slice(&bad.to_le_bytes());
        assert!(parse(&data).is_err());
    }

    #[test]
    fn test_DW_1_3_rejects_a_tile_pointer_past_eof() {
        let mut data = fixture();
        let at = 26 + 8; // pointers[2]
        let past = data.len() as i32 + 10;
        data[at..at + 4].copy_from_slice(&past.to_le_bytes());
        assert!(parse(&data).is_err());
    }

    #[test]
    fn test_DW_1_3_rejects_a_backwards_section_pointer() {
        let mut data = fixture();
        let at = 26 + 12; // pointers[3], before the tile section's end
        data[at..at + 4].copy_from_slice(&0i32.to_le_bytes());
        assert!(parse(&data).is_err());
    }

    #[test]
    fn test_DW_1_3_rejects_a_section_pointer_past_eof() {
        let mut data = fixture();
        let at = 26 + 20; // pointers[5]
        data[at..at + 4].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(parse(&data).is_err());
    }

    #[test]
    fn test_DW_1_3_walks_a_v200_pointer_table() {
        // A v200 file carries the nine pointers its gates dereference: the
        // town-room section is `>= 189` (`WorldFile.cs:1849-1855`), so sections
        // 0..8 exist and the footer sits right behind them.
        let data = synthetic_file(200, &[2, 144], 160, 9);
        let world = parse(&data).expect("the v200 table loads");
        assert_eq!(world.name, "TileFixture");
        assert_eq!((world.width, world.height), (8, 6));
        assert_eq!(at(&world, 0, 2).kind, 2);
    }

    #[test]
    fn test_DW_1_3_rejects_a_v200_table_short_of_its_gated_pointers() {
        // `LoadWorld_Version2:1849-1855` dereferences `positions[8]` at v200, so
        // a six-pointer table is an IndexOutOfRangeException in C# (caught at
        // `:789` into a failed load) — never a lenient walk of the pointers the
        // table happens to have.
        let data = synthetic_file(200, &[2, 144], 160, 6);
        assert!(parse(&data).is_err());
    }

    // --- DW-1.4: the save framing -------------------------------------------

    /// `Main.tileFrameImportant` as the C# `SaveFileFormatHeader:1201-1217`
    /// packs it (LSB-first, one bit per kind): a literal oracle derived from the
    /// C# table, so a regressed `frame_important` table cannot pass by feeding
    /// both the writer and its expectation.
    const CSHARP_IMPORTANCE_BITMAP: [u8; 95] = [
        56, 252, 63, 189, 30, 4, 134, 32, 128, 231, 254, 255, 255, 71, 6, 96,
        243, 239, 33, 0, 32, 120, 4, 15, 0, 130, 150, 31, 152, 250, 255, 64,
        0, 224, 248, 239, 255, 255, 127, 244, 25, 192, 14, 32, 220, 31, 240, 23,
        252, 15, 96, 124, 152, 59, 248, 63, 240, 227, 255, 24, 241, 111, 10, 230,
        192, 255, 62, 196, 251, 223, 177, 63, 248, 255, 255, 255, 255, 251, 225, 165,
        253, 127, 151, 3, 0, 0, 224, 253, 239, 31, 123, 32, 0, 128, 3,
    ];

    #[test]
    fn test_DW_1_4_the_prologue_and_pointers_are_hand_computed() {
        let world = World::new("SaveFixture".into(), 8, 6);
        // The all-default C# world still saves the six persistent creative
        // powers (`CreativePowerManager.SaveToWorld:125-137`, registered by
        // `Initialize:86-105`): ids 0/8/9/10/12/13 at their `Reset` defaults
        // (toggles false, slider caches 0.0) = 4+7+4+4+7+4 bytes + the
        // `false` terminator = 31 bytes.
        let data = SectionData {
            creative_powers: sections::WldCreativePowers {
                records: vec![
                    (0, sections::WldCreativeValue::Bool(false)),
                    (8, sections::WldCreativeValue::F32(0.0)),
                    (9, sections::WldCreativeValue::Bool(false)),
                    (10, sections::WldCreativeValue::Bool(false)),
                    (12, sections::WldCreativeValue::F32(0.0)),
                    (13, sections::WldCreativeValue::Bool(false)),
                ],
            },
            ..Default::default()
        };
        let buf = to_bytes(&world, &data, 1).expect("framing writes");

        // Hand-computed from the C# 1.4.6.2 table (all-default world, seed
        // text "0"): 70-byte prologue + 97 (u16 754 + the 95-byte importance
        // bitmap) + 66 (world head: name 12 + seed 2 + generator 8 + GUID 16
        // + world id 4 + bounds 16 + maxTilesY 4 + maxTilesX 4) + 2268 (the
        // flags block: 2201 - 1 empty manifest string + 68 for the 67-byte
        // default manifest JSON string, including the 1.4.6 `noSpidersSeed`
        // byte at `SaveWorldFlags:1446`) + 16 tiles
        // (8 columns x one air record [0x40, 5]) + 65 (the eight sections:
        // 2+2+6+4+4+4+12+31) + footer (1 + 12 + 4).
        assert_eq!(buf.len(), 2599);
        // Prologue: i32 329 (`SaveFileFormatHeader:1191`), 20-byte metadata,
        // i16 11, 11 x i32.
        assert_eq!(&buf[0..4], &329i32.to_le_bytes());
        assert_eq!(
            &buf[4..12],
            &(27981915666277746u64 | (2u64 << 56)).to_le_bytes(),
            "magic | FileType.World"
        );
        assert_eq!(&buf[12..16], &1u32.to_le_bytes(), "revision");
        assert_eq!(&buf[16..24], &[0u8; 8], "favorite bit clear");
        assert_eq!(&buf[24..26], &11i16.to_le_bytes(), "section count");
        // Pointers are the section END offsets: the bitmap ends at 167, the
        // header+flags at 2501, the tiles at 2517 (each tile record is
        // [0x40, 5] — air, RLE 1-byte run of 5), then the eight stubs.
        let want: [i32; 11] = [
            167, 2501, 2517, 2519, 2521, 2527, 2531, 2535, 2539, 2551, 2582,
        ];
        for (i, p) in want.iter().enumerate() {
            let at = 26 + 4 * i;
            assert_eq!(&buf[at..at + 4], &p.to_le_bytes(), "pointer {i}");
        }
        // The file-format header tail: 754 tile types and the compiled
        // `Main.tileFrameImportant` bitmap. A fresh `World::new` carries the
        // empty table, and the writer emits the compiled one (the C#
        // `SaveFileFormatHeader` writes its fixed array), so this is the same
        // bitmap a real save has.
        assert_eq!(&buf[70..72], &754u16.to_le_bytes());
        assert_eq!(
            &buf[72..167],
            &CSHARP_IMPORTANCE_BITMAP,
            "importance bitmap (C# Main.tileFrameImportant)"
        );
        // The world head: name, the seed text "0", the generator version, the
        // zero GUID, world id 0, the derived bounds and the dims.
        assert_eq!(&buf[167..168], &[11], "name length");
        assert_eq!(&buf[168..179], b"SaveFixture");
        assert_eq!(&buf[179..181], &[1, b'0'], "seed text \"0\"");
        assert_eq!(&buf[181..189], &0u64.to_le_bytes(), "generator version");
        assert_eq!(&buf[189..205], &[0u8; 16], "empty GUID");
        assert_eq!(&buf[205..209], &0i32.to_le_bytes(), "world id");
        assert_eq!(&buf[209..213], &0i32.to_le_bytes(), "leftWorld");
        assert_eq!(&buf[213..217], &(8 * 16i32).to_le_bytes(), "rightWorld");
        assert_eq!(&buf[217..221], &0i32.to_le_bytes(), "topWorld");
        assert_eq!(&buf[221..225], &(6 * 16i32).to_le_bytes(), "bottomWorld");
        assert_eq!(&buf[225..229], &6i32.to_le_bytes(), "maxTilesY");
        assert_eq!(&buf[229..233], &8i32.to_le_bytes(), "maxTilesX");
        // The flags block opens with the classic GameMode, the nine flavour
        // bools and the two creation-time longs (all defaults).
        assert_eq!(&buf[233..237], &0i32.to_le_bytes(), "GameMode");
        assert_eq!(&buf[237..246], &[0u8; 9], "flavour bools");
        assert_eq!(&buf[246..254], &[0u8; 8], "CreationTime");
        assert_eq!(&buf[254..262], &[0u8; 8], "LastPlayed");
        // The tile section: one [0x40, 5] record per column (b with the 1-byte
        // RLE bit, run 5). `pointers[1] = 2501` is the section's end, and the
        // header it ends is 66 + 2268 bytes, so the tiles start at 167 + that.
        let tiles_at = 2501;
        for col in 0..8 {
            assert_eq!(
                &buf[tiles_at + 2 * col..tiles_at + 2 * col + 2],
                &[0x40, 5],
                "column {col}"
            );
        }
        // The empty section encodings themselves.
        assert_eq!(&buf[2517..2519], &[0, 0], "chests count");
        assert_eq!(&buf[2519..2521], &[0, 0], "signs count");
        assert_eq!(&buf[2521..2525], &0i32.to_le_bytes(), "shimmered count");
        assert_eq!(&buf[2525..2526], &[0], "town terminator");
        assert_eq!(&buf[2526..2527], &[0], "tower terminator");
        assert_eq!(&buf[2527..2539], &[0u8; 12], "te + plates + rooms counts");
        assert_eq!(&buf[2539..2551], &[0u8; 12], "bestiary 3 counts");
        // The creative powers at 2551..2582: the six default persistent
        // records (`SaveToWorld:125-137`) and the `false` terminator.
        assert_eq!(
            &buf[2551..2582],
            &[
                1, 0, 0, 0, // 0 FreezeTime: true, id 0, Enabled false
                1, 8, 0, 0, 0, 0, 0, // 8 ModifyTimeRate: f32 cache 0.0
                1, 9, 0, 0, // 9 FreezeRainPower: false
                1, 10, 0, 0, // 10 FreezeWindDirectionAndStrength: false
                1, 12, 0, 0, 0, 0, 0, // 12 DifficultySliderPower: f32 cache 0.0
                1, 13, 0, 0, // 13 StopBiomeSpreadPower: false
                0, // the list terminator (`:137`)
            ],
            "creative powers: the six default persistent records"
        );
        // The footer triple `(true, worldName, worldId)`.
        assert_eq!(&buf[2582..2583], &[1]);
        assert_eq!(buf[2583], 11, "name length prefix");
        assert_eq!(&buf[2584..2595], b"SaveFixture");
        assert_eq!(&buf[2595..2599], &0i32.to_le_bytes());
    }

    #[test]
    fn test_DW_1_4_the_revision_reads_the_previous_file() {
        // A05-0201: the revision now lives on the world (`wld_metadata`) and
        // increments per save like `Main.WorldFileMetadata.IncrementAndWrite`;
        // a fresh world starts at `FromCurrentSettings` (rev 0), so save 1
        // writes 1 and save 2 writes 2.
        let dir = scratch("revision");
        let path = dir.join("rev.wld");
        let mut world = World::new("R".into(), 8, 6);
        save(&path, &mut world, &SectionData::default()).expect("first save");
        let saved = std::fs::read(&path).unwrap();
        let table = SectionTable::open(&saved).unwrap();
        assert_eq!(
            table.metadata().revision,
            1,
            "FromCurrentSettings(0) + IncrementAndWrite"
        );
        assert_eq!(table.metadata().ty, 2);
        assert!(!table.metadata().favorite);
        save(&path, &mut world, &SectionData::default()).expect("second save");
        let saved = std::fs::read(&path).unwrap();
        let table = SectionTable::open(&saved).unwrap();
        assert_eq!(table.metadata().revision, 2, "increments per save");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // --- DW-1.5: the stub contract ------------------------------------------

    #[test]
    fn test_DW_1_5_every_section_stub_round_trips_its_empty_encoding() {
        let world = World::new("t".into(), 8, 6);
        let data = SectionData::default();
        for save_def in sections::SAVE_DEFS.iter().filter(|d| d.pointer >= 3) {
            let load_def = sections::DEFS
                .iter()
                .find(|d| d.pointer == save_def.pointer)
                .expect("symmetric registry");
            let mut w = Writer::new();
            (save_def.write)(&mut w, &world, &data, VER);
            let bytes = w.into_inner();
            let mut r = BinReader::new(&bytes);
            assert!(
                (load_def.read)(&mut r, VER).is_some(),
                "{} stub reads its empty encoding back",
                save_def.name
            );
            assert_eq!(
                r.pos(),
                bytes.len(),
                "{} stub consumes its bytes",
                save_def.name
            );
        }
    }

    #[test]
    fn truncated_section_payloads_return_none() {
        // All three codecs are implemented (`the_stub_readers_refuse_non_empty_sections`
        // used to guard the Phase-1 stubs): a payload cut mid-record returns
        // None from the EOF instead of silently dropping the records —
        // chests count 1 needs a full chest record, bestiary count 2 needs the
        // credit-id strings, creative powers `true` needs the u16 id.
        assert!(sections::chests::read(&mut BinReader::new(&[1, 0]), VER).is_none());
        assert!(sections::bestiary::read(&mut BinReader::new(&2i32.to_le_bytes()), VER).is_none());
        assert!(sections::creative_powers::read(&mut BinReader::new(&[1]), VER).is_none());
    }

    #[test]
    fn load_sections_round_trips_the_framed_file() {
        let world = World::new("RoundTrip".into(), 8, 6);
        let buf = to_bytes(&world, &SectionData::default(), 1).unwrap();
        let table = SectionTable::open(&buf).unwrap();
        let data = load_sections(&table).expect("the framed file walks its sections");
        assert_eq!(data, SectionData::default());
    }

    #[test]
    fn save_writes_every_section_that_has_a_writer() {
        // Phase 6 landed the last two stub lanes (bestiary, creative powers),
        // so all eleven sections now have writers and `to_bytes`'s "data but no
        // writer" bail cannot trigger through the registry any more — this test
        // is the flip's record: the bag below used to be refused, one section
        // at a time.
        let world = World::new("t".into(), 8, 6);
        let mut data = SectionData::default();
        data.creative_powers
            .records
            .push((0, sections::WldCreativeValue::Bool(true)));
        data.bestiary.kills.push(("Slime".into(), 1));
        data.bestiary.sights.push("Slime".into());
        let file = to_bytes(&world, &data, 1).expect("every section has a writer now");
        let table = SectionTable::open(&file).expect("opens");
        let loaded = load_sections(&table).expect("walks its sections");
        assert_eq!(loaded.bestiary.kills, data.bestiary.kills);
        assert_eq!(loaded.bestiary.sights, data.bestiary.sights);
        assert_eq!(loaded.creative_powers.records, data.creative_powers.records);
    }

    /// F5 (Phase-6 review N5): the "section has data but no writer" guard,
    /// restored as a direct test. `SAVE_DEFS` is frozen and fully implemented,
    /// so the guard is exercised through the function `to_bytes` calls with a
    /// synthetic def list — exactly what a future section phase (a new stub
    /// lane, or a codec temporarily flipped off) hits.
    #[test]
    fn test_DW_7_5_a_section_with_data_and_no_writer_is_refused() {
        // A lane over the chests bag: `implemented` and the message's name are
        // the only knobs, so one builder covers both arms (the struct is not
        // `Copy`, hence a function rather than a value).
        fn lane(implemented: fn() -> bool) -> sections::SaveDef {
            sections::SaveDef {
                pointer: 3,
                name: "future section",
                write: |_, _, _, _| {},
                implemented,
                empty: |d: &SectionData| d.chests.is_empty(),
            }
        }
        // Empty: the lane is allowed to stay unwritten (the empty encoding).
        assert!(
            refuse_unwritten(&[lane(|| false)], &SectionData::default()).is_ok(),
            "an empty section needs no writer"
        );
        // One chest record: the save must refuse rather than emit a section
        // whose pointer cannot be honoured.
        let mut data = SectionData::default();
        data.chests.push(sections::WldChest::default());
        let err = refuse_unwritten(&[lane(|| false)], &data)
            .expect_err("a data-carrying section without a writer is refused");
        let text = format!("{err:#}");
        assert!(
            text.contains("future section") && text.contains("pointer 3"),
            "the message names the section: {text}"
        );
        // A written lane with the same data is fine (the implemented check is
        // what makes the guard one-sided).
        assert!(refuse_unwritten(&[lane(sections::chests::implemented)], &data).is_ok());
        // And the real registry — every lane implemented — writes the same bag
        // through `to_bytes` without the guard firing.
        let world = World::new("t".into(), 8, 6);
        let file = to_bytes(&world, &data, 1).expect("every real lane has a writer");
        let table = SectionTable::open(&file).expect("opens");
        let loaded = load_sections(&table).expect("walks its sections");
        assert_eq!(loaded.chests.len(), 1, "the chest record rides the file");
    }

    // --- the Phase 1 review's carried probes ---------------------------------

    #[test]
    fn load_sections_walks_a_v200_pointer_table() {
        // A v>189 table must carry pointer 8 (the town rooms); the walk reads
        // the five gated payload sections and stops at the footer.
        let data = synthetic_file(200, &[2, 144], 160, 9);
        let table = SectionTable::open(&data).expect("opens");
        let sections = load_sections(&table).expect("a v200 table walks");
        assert_eq!(sections, SectionData::default());
    }

    #[test]
    fn load_sections_rejects_a_table_short_of_a_gated_pointer() {
        // `LoadWorld_Version2:1822-1830` dereferences `positions[6]` at v150
        // (the `LoadDummies` arm checks it at `:1827`; the `>= 122` arm at
        // `:1835`); `positions[7]` is gated `>= 170` (`:1841-1848`) and is not
        // reached at v150. A six-pointer table cannot be read by the C#, so it
        // is an error here.
        let data = synthetic_file(150, &[2, 144], 160, 6);
        let table = SectionTable::open(&data).expect("opens");
        assert!(load_sections(&table).is_err());
    }

    #[test]
    fn save_over_a_pre_135_file_starts_the_revision_at_one() {
        // `FileMetadata` only exists from version 135, so a previous file
        // without one grants no revision: `FromCurrentSettings(0)` +
        // `IncrementAndWrite` = 1.
        let dir = scratch("pre-135");
        let path = dir.join("old.wld");
        let data = synthetic_file(100, &[2, 144], 160, 11);
        std::fs::write(&path, data).expect("write the old file");
        let mut world = World::new("O".into(), 8, 6);
        save(&path, &mut world, &SectionData::default()).expect("save over an old file");
        let saved = std::fs::read(&path).expect("read back");
        let table = SectionTable::open(&saved).expect("opens");
        assert_eq!(table.metadata().revision, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A09-0158 / `FileUtilities.cs:145-146`: `FileUtilities.Write` clears the
    /// destination's ReadOnly attribute before overwriting; `wld::save`'s
    /// tmp+rename must clear it too or Windows rejects the rename.
    #[test]
    fn a09_0158_wld_save_clears_read_only_on_the_target() {
        let dir = scratch("readonly-target");
        let path = dir.join("world.wld");
        std::fs::write(&path, b"old bytes").expect("seed file");
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&path, perms).unwrap();
        let mut world = World::new("ReadOnly".into(), 8, 6);
        save(&path, &mut world, &SectionData::default()).expect("save replaces a read-only target");
        assert!(
            !std::fs::metadata(&path).unwrap().permissions().readonly(),
            "the replaced .wld is writable again"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A05-0199 — `WorldFile.LoadHeader:2001-2003` calls `WorldGen.clearWorld`
    /// → `setWorldSize` (`WorldGen.cs:6497-6503`): the stored right/bottom are
    /// overwritten with `maxTilesX * 16` / `maxTilesY * 16`; left/top stay.
    #[test]
    fn a05_0199_loaded_bounds_normalize_right_bottom_to_world_size() {
        // The synthetic v326 header stores right=1000, bottom=900 for an 8x6
        // world.
        let world = parse(&fixture()).expect("synthetic world parses");
        assert_eq!(world.bounds, Some([-10, 8 * 16, -20, 6 * 16]));
        // Save → reload keeps the normalized values (the writer emits the
        // world's bounds, not the stale header ints).
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let reparsed = parse(&buf).expect("re-parses");
        assert_eq!(reparsed.bounds, Some([-10, 128, -20, 96]));
    }

    /// A05-0201 — `Main.WorldFileMetadata.IncrementAndWrite` (`WorldFile.cs:1192`)
    /// increments the in-memory metadata (loaded at `:1936`, `FromCurrentSettings`
    /// for generated / pre-135 / pre-88 worlds); `save()` must not re-read the
    /// stale file on disk.
    #[test]
    fn a05_0201_save_uses_in_memory_metadata_not_the_previous_file() {
        let dir = scratch("in-memory-metadata");
        let path = dir.join("existing.wld");
        let seed_world = World::new("Old".into(), 8, 6);
        std::fs::write(
            &path,
            to_bytes_with_metadata(&seed_world, &SectionData::default(), 7, true).unwrap(),
        )
        .unwrap();
        // A new world (in-memory FromCurrentSettings: rev 0, not favourite)
        // saved over that revision-7 favourite file writes rev 1 / false.
        let mut world = World::new("New".into(), 8, 6);
        save(&path, &mut world, &SectionData::default()).expect("save new");
        let path_bytes = std::fs::read(&path).unwrap();
        let table = SectionTable::open(&path_bytes).unwrap();
        assert_eq!(table.metadata().revision, 1);
        assert!(!table.metadata().favorite);

        // A loaded v2 world carries the file's metadata in memory and bumps it
        // in place; the destination file's previous state is irrelevant.
        let bytes =
            to_bytes_with_metadata(&seed_world, &SectionData::default(), 7, true).unwrap();
        let mut loaded = parse(&bytes).expect("metadata fixture parses");
        assert_eq!(
            loaded.wld_metadata,
            Some(FileMetadata {
                ty: FILE_TYPE_WORLD,
                revision: 7,
                favorite: true
            })
        );
        let other = dir.join("loaded-copy.wld");
        save(&other, &mut loaded, &SectionData::default()).expect("first save");
        let other_bytes = std::fs::read(&other).unwrap();
        let table = SectionTable::open(&other_bytes).unwrap();
        assert_eq!(table.metadata().revision, 8, "loaded revision + 1");
        assert!(table.metadata().favorite, "favourite bit rides in memory");
        save(&other, &mut loaded, &SectionData::default()).expect("second save");
        let other_bytes2 = std::fs::read(&other).unwrap();
        let table = SectionTable::open(&other_bytes2).unwrap();
        assert_eq!(table.metadata().revision, 9, "in-memory revision bumps again");

        // Old-format loads are `FromCurrentSettings`: no stored metadata.
        let old = parse_with_sections(&old_world_fixture(87)).expect("old loads");
        assert_eq!(old.world.wld_metadata, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // --- the carried Phase 1 note: the negative section count ---------------

    #[test]
    fn the_negative_section_count_is_rejected_not_a_capacity_overflow() {
        // A crafted `i16 -1` count used to reach `Vec::with_capacity` and panic
        // with a capacity overflow; it is a clean bail now.
        let mut data = fixture();
        data[24..26].copy_from_slice(&(-1i16).to_le_bytes());
        assert!(parse(&data).is_err());
        assert!(SectionTable::open(&data).is_err());
    }

    // --- DW-2.1: the file-format header bytes -------------------------------

    #[test]
    fn test_DW_2_1_the_file_format_header_bytes_are_hand_computed() {
        let mut world = World::new("H".into(), 8, 6);
        // The world mirror is deliberately sparse/contradictory: the writer
        // must ignore it and emit the compiled `Main.tileFrameImportant`
        // (`SaveFileFormatHeader:1201-1206`; c3210).
        world.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for kind in [2usize, 5, 753] {
            world.frame_important[kind] = true;
        }
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");

        // `SaveFileFormatHeader:1189-1193`: i32 329, the 20-byte metadata,
        // `i16 11` and the 44 pointer placeholder bytes — 70 bytes of prologue.
        assert_eq!(&buf[0..4], &FORMAT_VERSION.to_le_bytes());
        assert_eq!(
            &buf[4..12],
            &(27981915666277746u64 | (2u64 << 56)).to_le_bytes(),
            "magic | FileType.World"
        );
        assert_eq!(&buf[24..26], &11i16.to_le_bytes(), "section count");
        // `SaveFileFormatHeader:1181-1204`: `TileID.Count` = 754 and the
        // 95-byte compiled bitmap — LSB-first, one bit per kind.
        assert_eq!(&buf[70..72], &754u16.to_le_bytes());
        let bitmap = &buf[72..167];
        assert_eq!(bitmap.len(), 95, "ceil(754 / 8)");
        assert_eq!(
            bitmap,
            &CSHARP_IMPORTANCE_BITMAP,
            "the compiled Main.tileFrameImportant, not the world mirror"
        );
        // The header section is exactly the bitmap: pointer 0 is its end.
        let ptr0 = i32::from_le_bytes(buf[26..30].try_into().unwrap());
        assert_eq!(ptr0 as usize, 167);
        // The reader recovers the same table.
        let table = SectionTable::open(&buf).expect("opens");
        assert_eq!(table.importance.len(), 754);
        assert!(table.importance[3] && table.importance[5] && table.importance[753]);
        assert!(!table.importance[0] && !table.importance[2] && !table.importance[6]);
    }

    #[test]
    fn test_DW_2_1_the_importance_bitmap_falls_back_to_the_compiled_table() {
        // A `World::new` world carries no frame table; the writer emits the
        // compiled `Main.tileFrameImportant` (the C# writer's fixed array), so
        // the body's frame-bearing records and the header bitmap agree.
        let world = World::new("H".into(), 8, 6);
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        assert_eq!(&buf[70..72], &754u16.to_le_bytes());
        assert_eq!(
            &buf[72..167],
            &CSHARP_IMPORTANCE_BITMAP,
            "the compiled table matches the C# literal"
        );
    }

    /// c3210 / a20-117: a generated world's `worldgen::pipeline::boot_statics`
    /// fills `frame_important` from the compiled `Main.tileFrameImportant`
    /// table (the door kind 10 included), matching C# `Main.cs:7923`. The
    /// writer emits that same compiled table, so the saved bitmap is
    /// byte-identical to the C# literal.
    #[test]
    fn c3210_a_generated_worlds_saved_bitmap_is_the_compiled_table() {
        let mut world = World::new("Generated".into(), 8, 6);
        crate::worldgen::pipeline::boot_statics(&mut world);
        assert!(
            world.frame_important[10],
            "boot_statics fills the door kind from the compiled table"
        );
        assert_eq!(
            world.frame_important,
            (0..crate::tiledata::TILE_COUNT)
                .map(|kind| crate::tileobject::frame_important(kind as u16))
                .collect::<Vec<bool>>(),
            "the mirror equals the compiled Main.tileFrameImportant"
        );
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        assert_eq!(&buf[70..72], &754u16.to_le_bytes());
        assert_eq!(
            &buf[72..167],
            &CSHARP_IMPORTANCE_BITMAP,
            "the saved bitmap is the compiled Main.tileFrameImportant"
        );
    }

    // --- DW-2.2: the header + flags round-trip ------------------------------

    /// Every owned header/flags field at a distinct value.
    fn owned_world() -> World {
        let mut world = World::new("OwnedFields".into(), 300, 200);
        // Within the C# `int` range: the `.wld` header stores the seed as
        // *text* and `TranslateSeed` is `int.TryParse` (D1-2), so a value
        // above `i32::MAX` would legitimately come back as its CRC-32.
        world.seed = 0x1234_5678;
        // W4-f45: the game mode (Master) round-trips through the i32 head.
        world.game_mode = 2;
        // W4-f45: the tree zone tables, each non-zero (the cave arrays ride
        // the g72 block below — the merged `[i32; 4]` shape).
        world.tree_x = [100, 200, 300];
        world.tree_style = [1, 2, 3, 4];
        world.spawn_x = 71;
        world.spawn_y = 62;
        world.world_surface = 123.5;
        world.rock_layer = 205.25;
        world.time = 4321.0;
        world.day_time = false;
        world.moon_type = 5;
        world.moon_phase = 3;
        // W4-g72: the cave-background roll rides the round-trip at distinct
        // non-default values (arm-C-shaped: three bands, four styles).
        world.cave_back_x = [120, 240, 290, 0];
        world.cave_back_style = [3, 1, 7, 5];
        world.ice_back_style = 2;
        world.jungle_back_style = 1;
        world.hell_back_style = 2;
        world.blood_moon = true;
        world.eclipse = true;
        // W4-g69: the world evil type rides the flags block (tail 10).
        world.crimson = true;
        world.downed_eoc = true;
        world.downed_eow = true;
        world.downed_skeletron = true;
        world.downed_queen_bee = true;
        world.downed_mech_boss1 = true;
        world.downed_mech_boss2 = true;
        world.downed_mech_boss3 = true;
        world.downed_mech_boss_any = true;
        world.downed_plant_boss = true;
        world.downed_golem = true;
        world.downed_slime_king = true;
        world.saved_goblin = true;
        world.downed_goblins = true;
        world.downed_frost = true;
        world.downed_pirates = true;
        world.downed_martians = true;
        world.downed_deerclops = true;
        // S1-D-3 W-9: the fishron flag round-trips too.
        world.downed_fishron = true;
        // W4-f45: the downed-flag census — each at a distinct non-default.
        world.downed_clown = true;
        world.downed_empress_of_light = true;
        world.downed_halloween_king = true;
        world.downed_halloween_tree = true;
        world.downed_christmas_ice_queen = true;
        world.downed_christmas_santank = true;
        world.downed_christmas_tree = true;
        world.shadow_orb_smashed = true;
        world.spawn_meteor = true;
        // W4-f45: the starfall pair (the meteor shower + coin rain).
        world.meteor_shower_count = 2800;
        world.coin_rain = 1_200_000;
        world.shadow_orb_count = 7;
        world.altars_smashed = 3;
        world.hard_mode = true;
        world.after_party_of_doom = true;
        world.invasion_delay = 5;
        world.invasion_size = 60;
        world.invasion_type = 1;
        world.invasion_x = 1234.5;
        world.invasion_size_start = 60;
        world.slime_rain_time = 123.0;
        world.sundial_cooldown = 4;
        world.moondial_cooldown = 2;
        world.fast_forward_to_dawn = true;
        world.fast_forward_to_dusk = true;
        world.unlocked_slime_rainbow_spawn = false;
        // S1-J-3b: the creation clock and a non-default tier sweep.
        world.creation_time = 5250991586427387904i64;
        world.last_played = 5250991586427387905i64;
        world.ore_tiers = crate::ores::SavedOreTiers {
            copper: 166,
            iron: 167,
            silver: 168,
            gold: 169,
            cobalt: 221,
            mythril: 222,
            adamantite: 223,
        };
        // S1-J-3b: the newly-owned saved-NPC / quest / event / tower / unlock
        // flags, each at a distinct non-default value.
        world.saved_wizard = true;
        world.saved_mech = true;
        world.saved_angler = true;
        world.angler_quest = 17;
        world.saved_stylist = true;
        world.saved_tax_collector = true;
        world.saved_golfer = true;
        world.downed_ancient_cultist = true;
        world.downed_moon_lord = true;
        world.downed_queen_slime = true;
        // W4-f45: the four tower downeds and the four actives ride the
        // round-trip in an ALTERNATING pattern. A run of identical values
        // cannot see an adjacent-byte swap inside it, so each pair is
        // (true, false, true, false) — the values themselves pin the offsets.
        world.downed_tower_solar = true;
        world.downed_tower_vortex = false;
        world.downed_tower_nebula = true;
        world.downed_tower_stardust = false;
        world.tower_active_solar = true;
        world.tower_active_vortex = false;
        world.tower_active_nebula = true;
        world.tower_active_stardust = false;
        world.lunar_apocalypse_is_up = true;
        world.unlocked_party_girl = true;
        world.unlocked_princess = true;
        // Gate V3 (S1-P-i35): the two newly-owned flag bytes — the combat
        // book (WorldFile.cs:1397, v204) and the red slime unlock
        // (`:1430`, v261) — ride the round-trip at non-default values.
        world.combat_book_was_used = true;
        world.unlocked_slime_red_spawn = true;
        // W4-a6: the combat book vol.2 byte (WorldFile.cs:1424, v259) and
        // the peddler's satchel byte (WorldFile.cs:1425, v260).
        world.combat_book_volume_two_was_used = true;
        world.peddlers_satchel_was_used = true;
        // W4-a6: the three bought-pet bytes (WorldFile.cs:1409-1411, v217).
        // W4-g87: the three town-pet license flags (WorldFile.cs:1409-1411,
        // v217) ride the round-trip at non-default values.
        world.bought_cat = true;
        world.bought_dog = true;
        world.bought_bunny = true;
        // W4-d124: the DD2 tier flags (`DD2Event.Save`, `DD2Event.cs:152-157`)
        // ride the round-trip in an ALTERNATING pattern — an adjacent byte
        // swap (T1/T2 or T2/T3) breaks the assert, so the offsets are pinned.
        world.dd2_downed_t1 = true;
        world.dd2_downed_t2 = false;
        world.dd2_downed_t3 = true;
        // W4-g15 lane 5: the copper slime unlock (`WorldFile.cs:1432`, v261)
        // rides the round-trip too, in the alternating run below.
        world.unlocked_slime_old_spawn = false;
        // W4-f43b: the seven-flag slime widening (WorldFile.cs:1415 + :1426-
        // 1432, v250/v261) — green/old/purple/rainbow/red/yellow/copper ride
        // the round-trip as an ALTERNATING run (1,0,1,0,1,0,1): a run of
        // identical bytes cannot see an adjacent swap inside it.
        world.unlocked_slime_blue_spawn = true;
        world.unlocked_slime_green_spawn = true;
        world.unlocked_slime_purple_spawn = true;
        world.unlocked_slime_yellow_spawn = false;
        world.unlocked_slime_copper_spawn = true;
        // W4-f39: the force-today pair round-trips at non-default values (the
        // five seasonal moon-boss downeds are set in the census above).
        world.force_halloween_for_today = true;
        world.force_xmas_for_today = true;
        // W4-g71: the three new setBG style bytes at non-default values.
        world.snow_bg_style = 7;
        world.desert_bg_style = 51;
        world.ocean_bg_style = 6;
        // W4-g71 wiring: the tree/cave arrays + back styles + the forest/
        // underworld setBG bytes at non-default values (the wired tail rolls
        // them; the round-trip must carry them).
        world.tree_x = [17, 33, 49];
        world.tree_style = [2, 3, 0, 5];
        world.cave_back_x = [11, 22, 33, 0];
        world.cave_back_style = [1, 4, 3, 0];
        world.ice_back_style = 3;
        world.jungle_back_style = 1;
        world.forest_bg_styles = [1, 11, 12, 13];
        world.underworld_bg_style = 2;
        // W4-f45: the eight secret-seed bytes round-trip through micro_seeds.
        // ALTERNATING set/unset: a run of eight identical `true` bytes cannot
        // detect an adjacent-seed swap, so the pattern itself pins the order.
        world.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN
                | crate::seeds::MicroSeedFlags::VAMPIRISM
                | crate::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS
                | crate::seeds::MicroSeedFlags::MORE_LIGHTNING,
        );
        // The nine world-flavour seeds (`SaveWorldFlags:1258-1266`) ride the
        // same alternating pattern (drunk/get-good/tenth/dont-starve/bees/
        // remix/no-traps/zenith/skyblock = 1,0,1,0,1,0,1,0,1). REMIX stays
        // clear so the pre-267 drunk+remix zenith inference
        // (`LoadWorldFlags:2040-2047`) cannot fire.
        world.seeds = crate::seeds::SeedFlags::none();
        for flag in [
            crate::seeds::SeedFlags::DRUNK,
            crate::seeds::SeedFlags::TENTH_ANNIVERSARY,
            crate::seeds::SeedFlags::NOT_THE_BEES,
            crate::seeds::SeedFlags::NO_TRAPS,
            crate::seeds::SeedFlags::SKYBLOCK,
        ] {
            world.seeds.insert(flag);
        }
        // W4-f45 Ph3: the event snapshots + flavour, each non-default.
        world.cultist_delay = 4321;
        world.party_manual = true;
        world.party_genuine = true;
        world.party_cooldown = 7;
        world.party_celebrants = vec![3, 17];
        world.lantern_night_cooldown = 5;
        world.lantern_night_genuine = true;
        world.lantern_night_manual = true;
        world.lantern_night_next_night_is_genuine = true;
        world.wind_speed_target = 0.4;
        // W4-f45: the cloud pair (the g69 CloudField lane's mirrors).
        world.cloud_bg_active = -12345;
        world.num_clouds = 150;
        world.saved_bartender = true;
        world.dungeon_x = 123;
        world.dungeon_y = 456;
        // W4-f45 Ph4: the banner tally (two non-zero entries at their dense
        // indices), the seven spawn unlocks. The angler name list stays empty
        // here (its variable-length round-trip has its own witness below).
        world.banner_kill_counts[1] = 50;
        world.banner_kill_counts[69] = 7;
        // D5-4/W4-c44: the claimable array and the 13-entry tree-top variations
        // need non-zero witnesses too (they used to stay all-zero, so a broken
        // writer for either slot passed the round-trip).
        world.banner_claimable[1] = 3;
        world.banner_claimable[69] = 2;
        world.tree_tops = std::array::from_fn(|i| i as i32 + 1);
        world.unlocked_merchant_spawn = true;
        world.unlocked_demolitionist_spawn = true;
        world.unlocked_dye_trader_spawn = true;
        world.unlocked_truffle_spawn = true;
        world.unlocked_arms_dealer_spawn = true;
        world.unlocked_nurse_spawn = true;
        // W4-f45: the extra respawn anchors (the c46 lane's list).
        world.extra_spawn_points = vec![(10, 20), (30, 40)];
        // W4-f45: the five remaining slime-colour unlocks (the town-slime kinds
        // are unported; the latches round-trip) — already in the alternating
        // run above.
        // c3180: the 1.4.6 `noSpidersSeed` byte (`SaveWorldFlags:1446`) rides
        // the round-trip at a non-default value too.
        world.no_spiders_seed = true;
        world
    }

    /// Asserts every owned header/flags field survives the write→read cycle
    /// (the field list is DW-2.2's).
    fn assert_owned_fields(want: &World, got: &World, context: &str) {
        assert_eq!(got.name, want.name, "{context}: name");
        assert_eq!(got.seed, want.seed, "{context}: seed");
        assert_eq!(got.game_mode, want.game_mode, "{context}: GameMode");
        assert_eq!(
            (got.width, got.height),
            (want.width, want.height),
            "{context}: bounds"
        );
        assert_eq!(
            (got.spawn_x, got.spawn_y),
            (want.spawn_x, want.spawn_y),
            "{context}: spawn"
        );
        assert_eq!(
            got.world_surface, want.world_surface,
            "{context}: world surface"
        );
        assert_eq!(got.rock_layer, want.rock_layer, "{context}: rock layer");
        assert_eq!(got.time, want.time, "{context}: time");
        assert_eq!(got.day_time, want.day_time, "{context}: day time");
        assert_eq!(got.moon_type, want.moon_type, "{context}: moon type");
        assert_eq!(got.moon_phase, want.moon_phase, "{context}: moon phase");
        assert_eq!(got.blood_moon, want.blood_moon, "{context}: blood moon");
        assert_eq!(got.eclipse, want.eclipse, "{context}: eclipse");
        assert_eq!(got.crimson, want.crimson, "{context}: WorldGen.crimson");
        assert_eq!(
            (got.dungeon_x, got.dungeon_y),
            (want.dungeon_x, want.dungeon_y),
            "{context}: dungeon anchor"
        );
        assert_eq!(
            got.hell_back_style, want.hell_back_style,
            "{context}: hell back style"
        );
        // W4-g71 wiring: the tree/cave arrays + back styles + forest/underworld
        // setBG bytes round-trip.
        assert_eq!(got.tree_x, want.tree_x, "{context}: treeX");
        assert_eq!(got.tree_style, want.tree_style, "{context}: treeStyle");
        assert_eq!(got.cave_back_x, want.cave_back_x, "{context}: caveBackX");
        assert_eq!(
            got.cave_back_style, want.cave_back_style,
            "{context}: caveBackStyle"
        );
        assert_eq!(got.ice_back_style, want.ice_back_style, "{context}: iceBackStyle");
        assert_eq!(
            got.jungle_back_style, want.jungle_back_style,
            "{context}: jungleBackStyle"
        );
        assert_eq!(
            got.forest_bg_styles, want.forest_bg_styles,
            "{context}: forest_bg_styles"
        );
        assert_eq!(
            got.underworld_bg_style, want.underworld_bg_style,
            "{context}: underworld_bg_style"
        );
        assert_eq!(got.downed_eoc, want.downed_eoc, "{context}: downedBoss1");
        assert_eq!(got.downed_eow, want.downed_eow, "{context}: downedBoss2");
        assert_eq!(
            got.downed_skeletron, want.downed_skeletron,
            "{context}: downedBoss3"
        );
        assert_eq!(
            got.downed_queen_bee, want.downed_queen_bee,
            "{context}: queen bee"
        );
        assert_eq!(
            got.downed_mech_boss1, want.downed_mech_boss1,
            "{context}: mech 1"
        );
        assert_eq!(
            got.downed_mech_boss2, want.downed_mech_boss2,
            "{context}: mech 2"
        );
        assert_eq!(
            got.downed_mech_boss3, want.downed_mech_boss3,
            "{context}: mech 3"
        );
        assert_eq!(
            got.downed_mech_boss_any, want.downed_mech_boss_any,
            "{context}: mech any"
        );
        assert_eq!(
            got.downed_plant_boss, want.downed_plant_boss,
            "{context}: plant boss"
        );
        assert_eq!(got.downed_golem, want.downed_golem, "{context}: golem");
        assert_eq!(got.downed_fishron, want.downed_fishron, "{context}: fishron");
        assert_eq!(
            got.downed_slime_king, want.downed_slime_king,
            "{context}: slime king"
        );
        assert_eq!(
            got.saved_goblin, want.saved_goblin,
            "{context}: saved goblin"
        );
        assert_eq!(
            got.downed_goblins, want.downed_goblins,
            "{context}: goblins"
        );
        assert_eq!(
            got.downed_frost, want.downed_frost,
            "{context}: frost legion"
        );
        assert_eq!(
            got.downed_pirates, want.downed_pirates,
            "{context}: pirates"
        );
        assert_eq!(
            got.downed_martians, want.downed_martians,
            "{context}: martians"
        );
        assert_eq!(
            got.downed_deerclops, want.downed_deerclops,
            "{context}: deerclops"
        );
        // W4-f45: the downed-flag census.
        assert_eq!(got.downed_clown, want.downed_clown, "{context}: downedClown");
        assert_eq!(
            got.downed_empress_of_light, want.downed_empress_of_light,
            "{context}: downedEmpressOfLight"
        );
        assert_eq!(
            got.downed_halloween_king, want.downed_halloween_king,
            "{context}: downedHalloweenKing"
        );
        assert_eq!(
            got.downed_halloween_tree, want.downed_halloween_tree,
            "{context}: downedHalloweenTree"
        );
        assert_eq!(
            got.downed_christmas_ice_queen, want.downed_christmas_ice_queen,
            "{context}: downedChristmasIceQueen"
        );
        assert_eq!(
            got.downed_christmas_santank, want.downed_christmas_santank,
            "{context}: downedChristmasSantank"
        );
        assert_eq!(
            got.downed_christmas_tree, want.downed_christmas_tree,
            "{context}: downedChristmasTree"
        );
        assert_eq!(
            got.shadow_orb_smashed, want.shadow_orb_smashed,
            "{context}: orbs"
        );
        assert_eq!(got.spawn_meteor, want.spawn_meteor, "{context}: meteor");
        assert_eq!(
            got.meteor_shower_count, want.meteor_shower_count,
            "{context}: meteorShowerCount"
        );
        assert_eq!(got.coin_rain, want.coin_rain, "{context}: coinRain");
        assert_eq!(
            got.shadow_orb_count, want.shadow_orb_count,
            "{context}: orb count"
        );
        assert_eq!(got.altars_smashed, want.altars_smashed, "{context}: altars");
        assert_eq!(got.hard_mode, want.hard_mode, "{context}: hard mode");
        assert_eq!(
            got.after_party_of_doom, want.after_party_of_doom,
            "{context}: afterPartyOfDoom"
        );
        assert_eq!(
            got.invasion_delay, want.invasion_delay,
            "{context}: invasion delay"
        );
        assert_eq!(
            got.invasion_size, want.invasion_size,
            "{context}: invasion size"
        );
        assert_eq!(
            got.invasion_type, want.invasion_type,
            "{context}: invasion type"
        );
        assert_eq!(got.invasion_x, want.invasion_x, "{context}: invasion x");
        assert_eq!(
            got.invasion_size_start, want.invasion_size_start,
            "{context}: invasion start"
        );
        assert_eq!(
            got.slime_rain_time, want.slime_rain_time,
            "{context}: slime rain time"
        );
        assert_eq!(
            got.sundial_cooldown, want.sundial_cooldown,
            "{context}: sundial"
        );
        assert_eq!(
            got.moondial_cooldown, want.moondial_cooldown,
            "{context}: moondial"
        );
        assert_eq!(
            got.fast_forward_to_dawn, want.fast_forward_to_dawn,
            "{context}: fast-forward dawn"
        );
        assert_eq!(
            got.fast_forward_to_dusk, want.fast_forward_to_dusk,
            "{context}: fast-forward dusk"
        );
        assert_eq!(
            got.unlocked_slime_rainbow_spawn, want.unlocked_slime_rainbow_spawn,
            "{context}: rainbow slime"
        );
        // S1-J-3b: the newly-closed header fields.
        assert_eq!(got.creation_time, want.creation_time, "{context}: creation");
        assert_eq!(got.last_played, want.last_played, "{context}: last played");
        assert_eq!(got.ore_tiers, want.ore_tiers, "{context}: ore tiers");
        // S1-J-3b: the saved-NPC flags and the quest index.
        assert_eq!(got.saved_wizard, want.saved_wizard, "{context}: savedWizard");
        assert_eq!(got.saved_mech, want.saved_mech, "{context}: savedMech");
        assert_eq!(got.saved_angler, want.saved_angler, "{context}: savedAngler");
        assert_eq!(got.angler_quest, want.angler_quest, "{context}: anglerQuest");
        assert_eq!(
            got.saved_stylist, want.saved_stylist,
            "{context}: savedStylist"
        );
        assert_eq!(
            got.saved_tax_collector, want.saved_tax_collector,
            "{context}: savedTaxCollector"
        );
        assert_eq!(got.saved_golfer, want.saved_golfer, "{context}: savedGolfer");
        // S1-J-3b: the event bosses, the towers and the apocalypse phase.
        assert_eq!(
            got.downed_ancient_cultist, want.downed_ancient_cultist,
            "{context}: downedAncientCultist"
        );
        assert_eq!(
            got.downed_moon_lord, want.downed_moon_lord,
            "{context}: downedMoonlord"
        );
        assert_eq!(
            got.downed_queen_slime, want.downed_queen_slime,
            "{context}: downedQueenSlime"
        );
        assert_eq!(
            got.downed_tower_solar, want.downed_tower_solar,
            "{context}: downedTowerSolar"
        );
        assert_eq!(
            got.downed_tower_vortex, want.downed_tower_vortex,
            "{context}: downedTowerVortex"
        );
        assert_eq!(
            got.downed_tower_nebula, want.downed_tower_nebula,
            "{context}: downedTowerNebula"
        );
        assert_eq!(
            got.downed_tower_stardust, want.downed_tower_stardust,
            "{context}: downedTowerStardust"
        );
        assert_eq!(
            got.tower_active_solar, want.tower_active_solar,
            "{context}: TowerActiveSolar"
        );
        assert_eq!(
            got.tower_active_vortex, want.tower_active_vortex,
            "{context}: TowerActiveVortex"
        );
        assert_eq!(
            got.tower_active_nebula, want.tower_active_nebula,
            "{context}: TowerActiveNebula"
        );
        assert_eq!(
            got.tower_active_stardust, want.tower_active_stardust,
            "{context}: TowerActiveStardust"
        );
        assert_eq!(
            got.lunar_apocalypse_is_up, want.lunar_apocalypse_is_up,
            "{context}: LunarApocalypseIsUp"
        );
        // S1-J-3b: the two owned town-NPC spawn unlocks.
        assert_eq!(
            got.unlocked_party_girl, want.unlocked_party_girl,
            "{context}: unlockedPartyGirlSpawn"
        );
        assert_eq!(
            got.unlocked_princess, want.unlocked_princess,
            "{context}: unlockedPrincessSpawn"
        );
        // Gate V3 (S1-P-i35): the combat book + red slime unlock bytes.
        assert_eq!(
            got.combat_book_was_used, want.combat_book_was_used,
            "{context}: combatBookWasUsed"
        );
        assert_eq!(
            got.combat_book_volume_two_was_used, want.combat_book_volume_two_was_used,
            "{context}: combatBookVolumeTwoWasUsed"
        );
        assert_eq!(
            got.unlocked_slime_red_spawn, want.unlocked_slime_red_spawn,
            "{context}: unlockedSlimeRedSpawn"
        );
        // W4-a6: the peddler's satchel byte.
        assert_eq!(
            got.peddlers_satchel_was_used, want.peddlers_satchel_was_used,
            "{context}: peddlersSatchelWasUsed"
        );
        // W4-a6: the three bought-pet bytes.
        // W4-g87: the three town-pet license flags (WorldFile.cs:1409-1411).
        assert_eq!(got.bought_cat, want.bought_cat, "{context}: boughtCat");
        assert_eq!(got.bought_dog, want.bought_dog, "{context}: boughtDog");
        assert_eq!(got.bought_bunny, want.bought_bunny, "{context}: boughtBunny");
        // W4-d124: `DD2Event.Load` (`DD2Event.cs:159-171`) — the three
        // downed-tier flags (`Save` `:152-157`).
        assert_eq!(got.dd2_downed_t1, want.dd2_downed_t1, "{context}: DownedInvasionT1");
        assert_eq!(got.dd2_downed_t2, want.dd2_downed_t2, "{context}: DownedInvasionT2");
        assert_eq!(got.dd2_downed_t3, want.dd2_downed_t3, "{context}: DownedInvasionT3");
        // W4-g15 lane 5: the copper slime unlock byte.
        // W4-g51 id-140: the old/copper slime unlock bytes.
        // W4-f43b: the seven-flag slime widening (the rainbow/red pair ride
        // the Gate-V3 rows above).
        // W4-g71: the three new setBG style bytes (slots 3/6/7).
        assert_eq!(got.snow_bg_style, want.snow_bg_style, "{context}: snowBG");
        assert_eq!(
            got.desert_bg_style, want.desert_bg_style,
            "{context}: desertBG"
        );
        assert_eq!(got.ocean_bg_style, want.ocean_bg_style, "{context}: oceanBG");
        // W4-f45: the eight secret-seed bytes (the micro_seeds mirrors) — each
        // bit asserted on its own: `.sum()` cannot tell an adjacent-seed swap
        // from the correct order.
        use crate::seeds::MicroSeedFlags as MS;
        for (name, flag) in [
            ("ENDLESS_HALLOWEEN", MS::ENDLESS_HALLOWEEN),
            ("ENDLESS_CHRISTMAS", MS::ENDLESS_CHRISTMAS),
            ("VAMPIRISM", MS::VAMPIRISM),
            ("WORLD_IS_INFECTED", MS::WORLD_IS_INFECTED),
            ("TEAM_BASED_SPAWNS", MS::TEAM_BASED_SPAWNS),
            ("DUAL_DUNGEONS", MS::DUAL_DUNGEONS),
            ("MORE_LIGHTNING", MS::MORE_LIGHTNING),
            ("NO_LIGHTNING", MS::NO_LIGHTNING),
        ] {
            assert_eq!(
                got.micro_seeds.contains(flag),
                want.micro_seeds.contains(flag),
                "{context}: the {name} secret-seed byte"
            );
        }
        // The nine world-flavour seeds (`SaveWorldFlags:1258-1266`): the
        // bitmask itself, so the byte order inside the run is pinned.
        assert_eq!(got.seeds, want.seeds, "{context}: the nine world seeds");
        assert_eq!(
            got.no_spiders_seed, want.no_spiders_seed,
            "{context}: noSpidersSeed (SaveWorldFlags:1446)"
        );
        // W4-f45 Ph3: the event snapshots + flavour.
        assert_eq!(got.cultist_delay, want.cultist_delay, "{context}: cultistDelay");
        assert_eq!(got.party_manual, want.party_manual, "{context}: partyManual");
        assert_eq!(got.party_genuine, want.party_genuine, "{context}: partyGenuine");
        assert_eq!(got.party_cooldown, want.party_cooldown, "{context}: partyCooldown");
        assert_eq!(
            got.party_celebrants, want.party_celebrants,
            "{context}: partyCelebrants"
        );
        assert_eq!(
            got.lantern_night_cooldown, want.lantern_night_cooldown,
            "{context}: lanternCooldown"
        );
        assert_eq!(
            got.lantern_night_genuine, want.lantern_night_genuine,
            "{context}: lanternGenuine"
        );
        assert_eq!(
            got.lantern_night_manual, want.lantern_night_manual,
            "{context}: lanternManual"
        );
        assert_eq!(
            got.lantern_night_next_night_is_genuine, want.lantern_night_next_night_is_genuine,
            "{context}: lanternNextGenuine"
        );
        assert_eq!(
            got.wind_speed_target, want.wind_speed_target,
            "{context}: windSpeedTarget"
        );
        assert_eq!(
            got.cloud_bg_active, want.cloud_bg_active,
            "{context}: cloudBGActive"
        );
        assert_eq!(got.num_clouds, want.num_clouds, "{context}: numClouds");
        assert_eq!(
            got.saved_bartender, want.saved_bartender,
            "{context}: savedBartender"
        );
        // W4-f45 Ph4: the banner tally + the seven spawn unlocks.
        assert_eq!(
            got.banner_kill_counts, want.banner_kill_counts,
            "{context}: bannerKillCounts"
        );
        assert_eq!(
            got.banner_claimable, want.banner_claimable,
            "{context}: bannerClaimable"
        );
        assert_eq!(got.tree_tops, want.tree_tops, "{context}: treeTops");
        assert_eq!(
            got.angler_who_finished_today, want.angler_who_finished_today,
            "{context}: anglerWhoFinishedToday"
        );
        assert_eq!(
            got.unlocked_slime_blue_spawn, want.unlocked_slime_blue_spawn,
            "{context}: unlockedSlimeBlueSpawn"
        );
        assert_eq!(
            got.unlocked_merchant_spawn, want.unlocked_merchant_spawn,
            "{context}: unlockedMerchantSpawn"
        );
        assert_eq!(
            got.unlocked_demolitionist_spawn, want.unlocked_demolitionist_spawn,
            "{context}: unlockedDemolitionistSpawn"
        );
        assert_eq!(
            got.unlocked_dye_trader_spawn, want.unlocked_dye_trader_spawn,
            "{context}: unlockedDyeTraderSpawn"
        );
        assert_eq!(
            got.unlocked_truffle_spawn, want.unlocked_truffle_spawn,
            "{context}: unlockedTruffleSpawn"
        );
        assert_eq!(
            got.unlocked_arms_dealer_spawn, want.unlocked_arms_dealer_spawn,
            "{context}: unlockedArmsDealerSpawn"
        );
        assert_eq!(
            got.unlocked_nurse_spawn, want.unlocked_nurse_spawn,
            "{context}: unlockedNurseSpawn"
        );
        assert_eq!(
            got.extra_spawn_points, want.extra_spawn_points,
            "{context}: extraSpawnPoints"
        );
        assert_eq!(
            got.unlocked_slime_green_spawn, want.unlocked_slime_green_spawn,
            "{context}: unlockedSlimeGreenSpawn"
        );
        assert_eq!(
            got.unlocked_slime_old_spawn, want.unlocked_slime_old_spawn,
            "{context}: unlockedSlimeOldSpawn"
        );
        assert_eq!(
            got.unlocked_slime_purple_spawn, want.unlocked_slime_purple_spawn,
            "{context}: unlockedSlimePurpleSpawn"
        );
        assert_eq!(
            got.unlocked_slime_yellow_spawn, want.unlocked_slime_yellow_spawn,
            "{context}: unlockedSlimeYellowSpawn"
        );
        assert_eq!(
            got.unlocked_slime_copper_spawn, want.unlocked_slime_copper_spawn,
            "{context}: unlockedSlimeCopperSpawn"
        );
        // W4-f39: the force-today pair (the five seasonal moon-boss downeds
        // are asserted above).
        assert_eq!(
            got.force_halloween_for_today, want.force_halloween_for_today,
            "{context}: forceHalloweenForToday"
        );
        assert_eq!(
            got.force_xmas_for_today, want.force_xmas_for_today,
            "{context}: forceXMasForToday"
        );
    }

    #[test]
    fn test_DW_2_2_the_header_and_flags_round_trip_owned_fields() {
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        assert_owned_fields(&world, &back, "cycle");
    }

    /// The v329 flags block straight from the C# table, independent of the
    /// writer: the owned fields from the world, every unowned field its C#
    /// default (zeros / false / the counted lists at their C# lengths).
    fn expected_flags_block(world: &World) -> Vec<u8> {
        let mut b = Vec::new();
        let z = |b: &mut Vec<u8>, n: usize| b.resize(b.len() + n, 0);
        b.extend_from_slice(&(world.game_mode).to_le_bytes()); // GameMode (W4-f45)
        // The nine world-flavour seeds (`SaveWorldFlags:1258-1266`,
        // `WorldFile.cs:2012-2051` read gates) in C# order — `World.seeds`
        // owns them (M5-SEED), so the table must carry the world's values.
        for flag in [
            crate::seeds::SeedFlags::DRUNK,
            crate::seeds::SeedFlags::FOR_THE_WORTHY,
            crate::seeds::SeedFlags::TENTH_ANNIVERSARY,
            crate::seeds::SeedFlags::DONT_STARVE,
            crate::seeds::SeedFlags::NOT_THE_BEES,
            crate::seeds::SeedFlags::REMIX,
            crate::seeds::SeedFlags::NO_TRAPS,
            crate::seeds::SeedFlags::ZENITH,
            crate::seeds::SeedFlags::SKYBLOCK,
        ] {
            b.push(u8::from(world.seeds.contains(flag)));
        }
        b.extend_from_slice(&(world.creation_time as u64).to_le_bytes());
        b.extend_from_slice(&(world.last_played as u64).to_le_bytes());
        b.push(world.moon_type);
        b.extend(flags_tail_prefix(world));
        // The tail opens with the two owned event flags; the fixture table
        // carries their C# defaults, so the world's values go in first.
        let mut tail = flags_tail(FORMAT_VERSION);
        tail[0] = u8::from(world.blood_moon);
        tail[1] = u8::from(world.eclipse);
        // W4-f45: the dungeon anchor + crimson flavour at tail 2..11
        // (`WorldFile.cs:1296-1298`, after bloodMoon/eclipse).
        tail[2..6].copy_from_slice(&world.dungeon_x.to_le_bytes());
        tail[6..10].copy_from_slice(&world.dungeon_y.to_le_bytes());
        tail[10] = u8::from(world.crimson);
        // W4-f45: the party celebrant list is variable-length — the fixture
        // table carries an empty one (a 4-byte count at 1913), the world's
        // list inserts `4 * n` extra bytes there. Every field past the party
        // block shifts by that delta; the fields before it keep their pins.
        let nceleb = world.party_celebrants.len();
        let d = 4 * nceleb;
        // The hardmode trio at tail offset 76 (2+8+1+11+7+8+1+20+8+1+9 bytes
        // of flags before it) — `SaveWorldFlags:1332-1334`.
        let mut at = 76;
        for v in [
            world.ore_tiers.cobalt,
            world.ore_tiers.mythril,
            world.ore_tiers.adamantite,
        ] {
            tail[at..at + 4].copy_from_slice(&v.to_le_bytes());
            at += 4;
        }
        // S1-J-3b: the newly-owned single-byte flags, each at its C# tail
        // offset (the running sum of the field widths in `flags_tail`).
        // savedWizard/savedMech sit in the 7-byte savedGoblin..downedPirates
        // run that starts at 22 (2+8+1+11): goblin@22, wizard@23, mech@24.
        tail[23] = u8::from(world.saved_wizard); // savedWizard (`:1311`)
        tail[24] = u8::from(world.saved_mech); // savedMech (`:1312`)
        // The OLDER owned flags the writer also emits (DW-2.2's set) — the
        // table must carry the world's values for every owned field, not
        // just the S1-J-3b close set.
        // The 11-byte downed run at 11 (`SaveWorldFlags:1299-1309`), incl.
        // the derived downedMechBossAny (`:1306`).
        for (i, v) in [
            world.downed_eoc,
            world.downed_eow,
            world.downed_skeletron,
            world.downed_queen_bee,
            world.downed_mech_boss1,
            world.downed_mech_boss2,
            world.downed_mech_boss3,
            world.downed_mech_boss_any, // the stored byte (`:1306`, D5-8)
            world.downed_plant_boss,
            world.downed_golem,
            world.downed_slime_king,
        ]
        .into_iter()
        .enumerate()
        {
            tail[11 + i] = u8::from(v);
        }
        tail[22] = u8::from(world.saved_goblin); // savedGoblin (`:1310`)
        // W4-g69: `WorldGen.crimson` at tail offset 10 (2+8 — after the
        // event pair and the dungeon anchor, `SaveWorldFlags:1298`).
        tail[10] = u8::from(world.crimson);
        tail[25] = u8::from(world.downed_goblins); // downedGoblins (`:1313`)
        tail[26] = u8::from(world.downed_clown); // downedClown (`:1314`, W4-f45)
        tail[27] = u8::from(world.downed_frost); // downedFrost (`:1315`)
        tail[28] = u8::from(world.downed_pirates); // downedPirates (`:1316`)
        // The orbs/meteor/counts/hardmode block at 29..36 (`:1317-1321`).
        tail[29] = u8::from(world.shadow_orb_smashed);
        tail[30] = u8::from(world.spawn_meteor);
        tail[31] = world.shadow_orb_count as u8; // C# truncates to a byte
        tail[32..36].copy_from_slice(&world.altars_smashed.to_le_bytes());
        tail[36] = u8::from(world.hard_mode);
        // W4-f45: afterPartyOfDoom at tail 37 (`WorldFile.cs:1322`, v257+).
        tail[37] = u8::from(world.after_party_of_doom);
        // The invasion block at 38..57 + slime rain + sundial (`:1323-1328`).
        tail[38..42].copy_from_slice(&world.invasion_delay.to_le_bytes());
        tail[42..46].copy_from_slice(&world.invasion_size.to_le_bytes());
        tail[46..50].copy_from_slice(&world.invasion_type.to_le_bytes());
        tail[50..58].copy_from_slice(&world.invasion_x.to_le_bytes());
        tail[58..66].copy_from_slice(&world.slime_rain_time.to_le_bytes());
        tail[66] = world.sundial_cooldown;
        // The rain snapshot at 67..75 (`SetTempToOngoing:1073-1075`).
        tail[67] = u8::from(world.raining);
        tail[68..72].copy_from_slice(&world.rain_time.to_le_bytes());
        tail[72..76].copy_from_slice(&world.max_raining.to_le_bytes());
        // The owned background styles inside setBG 0..7 at 88..95
        // (`:1335-1342`): W4-g71 wiring — treeBG1@88, corrupt@89, jungle@90,
        // snow@91, hallow@92, crimson@93, desert@94, ocean@95.
        tail[88] = world.forest_bg_styles[0];
        tail[89] = world.corrupt_bg_style;
        tail[90] = world.jungle_bg_style;
        tail[91] = world.snow_bg_style;
        tail[92] = world.hallow_bg_style;
        tail[93] = world.crimson_bg_style;
        tail[94] = world.desert_bg_style;
        tail[95] = world.ocean_bg_style;
        // W4-f45: the cloud pair at 96..102 (cloudBGActive@96 i32, numClouds@100
        // i16) and the wind target at 102..106.
        tail[96..100].copy_from_slice(&world.cloud_bg_active.to_le_bytes());
        tail[100..102].copy_from_slice(&(world.num_clouds as i16).to_le_bytes());
        tail[102..106].copy_from_slice(&world.wind_speed_target.to_le_bytes());
        // savedAngler..savedGolfer follow the angler list (`WorldFile.cs:1346-
        // 1350`): the i32 count at 106..110 (88 trio-end + 8 setBG + 10
        // clouds/wind = 106), then one .NET string per name spliced at 110 at
        // the end of this function (the fixture's template carries zero).
        tail[106..110].copy_from_slice(
            &(world.angler_who_finished_today.len() as i32).to_le_bytes(),
        );
        tail[110] = u8::from(world.saved_angler); // savedAngler (`:1351`)
        tail[111..115].copy_from_slice(&(world.angler_quest as i32).to_le_bytes()); // anglerQuest (`:1352`)
        tail[115] = u8::from(world.saved_stylist); // savedStylist (`:1353`)
        tail[116] = u8::from(world.saved_tax_collector); // savedTaxCollector (`:1354`)
        tail[117] = u8::from(world.saved_golfer); // savedGolfer (`:1355`)
        tail[118..122].copy_from_slice(&world.invasion_size_start.to_le_bytes()); // (`:1356`)
        // W4-f45: the cultist delay at 122..126 (`:1357`).
        tail[122..126].copy_from_slice(&world.cultist_delay.to_le_bytes());
        // W4-f45 Ph4: the banner kill array — the i16 count at 126..128, then
        // 293 i32s at 128..1300 (`BannerSystem.Save`, `:1358`). The dense
        // entries carry the world's tally; the claimable array follows at
        // 1300..1888 (`BannerSystem.Save:172-186`).
        for (i, &kills) in world.banner_kill_counts.iter().enumerate().take(293) {
            let at = 128 + 4 * i;
            tail[at..at + 4].copy_from_slice(&kills.to_le_bytes());
        }
        // W4-c44/D5-4: the claimable array (the i16 count at 1300, then 293 u16
        // at 1302..1888) and the tree-top variations (the count at 1947 + d,
        // then the 13 i32 at 1951 + d..2003 + d) carry the world's values.
        for (i, &claimable) in world.banner_claimable.iter().enumerate().take(293) {
            let at = 1302 + 2 * i;
            tail[at..at + 2].copy_from_slice(&claimable.to_le_bytes());
        }
        // The event bosses past the banner arrays (which end at 1888):
        // dawn@1888, fishron@1889, martians@1890, cultist@1891, moonlord@1892.
        tail[1891] = u8::from(world.downed_ancient_cultist); // downedAncientCultist (`:1362`)
        tail[1892] = u8::from(world.downed_moon_lord); // downedMoonlord (`:1363`)
        tail[1888] = u8::from(world.fast_forward_to_dawn); // fastForwardTimeToDawn (`:1359`)
        // S1-D-3 W-9: downedFishron is World-owned now (`:1360`).
        tail[1889] = u8::from(world.downed_fishron); // downedFishron
        tail[1890] = u8::from(world.downed_martians); // downedMartians (`:1361`)
        // W4-f45: the five seasonal bosses at 1893..1897 (`:1364-1368`).
        tail[1893] = u8::from(world.downed_halloween_king);
        tail[1894] = u8::from(world.downed_halloween_tree);
        tail[1895] = u8::from(world.downed_christmas_ice_queen);
        tail[1896] = u8::from(world.downed_christmas_santank);
        tail[1897] = u8::from(world.downed_christmas_tree);
        // The four tower downeds + four actives + the apocalypse phase, after
        // the five seasonal bosses (1893..1897): 1898..1906.
        // W4-f39: the five seasonal moon-boss downeds are World-owned now
        // (`WorldFile.cs:1364-1368`): king@1893, tree@1894, iceQueen@1895,
        // santank@1896, christmasTree@1897.
        tail[1893] = u8::from(world.downed_halloween_king);
        tail[1894] = u8::from(world.downed_halloween_tree);
        tail[1895] = u8::from(world.downed_christmas_ice_queen);
        tail[1896] = u8::from(world.downed_christmas_santank);
        tail[1897] = u8::from(world.downed_christmas_tree);
        tail[1898] = u8::from(world.downed_tower_solar); // (`:1369`)
        tail[1899] = u8::from(world.downed_tower_vortex); // (`:1370`)
        tail[1900] = u8::from(world.downed_tower_nebula); // (`:1371`)
        tail[1901] = u8::from(world.downed_tower_stardust); // (`:1372`)
        tail[1902] = u8::from(world.tower_active_solar); // (`:1373`)
        tail[1903] = u8::from(world.tower_active_vortex); // (`:1374`)
        tail[1904] = u8::from(world.tower_active_nebula); // (`:1375`)
        tail[1905] = u8::from(world.tower_active_stardust); // (`:1376`)
        tail[1906] = u8::from(world.lunar_apocalypse_is_up); // (`:1377`)
        // W4-f45: the party snapshot at 1907..1917 (manual/genuine/cooldown +
        // the celebrant count), then the counted slot list.
        tail[1907] = u8::from(world.party_manual); // (`:1378`)
        tail[1908] = u8::from(world.party_genuine); // (`:1379`)
        tail[1909..1913].copy_from_slice(&world.party_cooldown.to_le_bytes()); // (`:1380`)
        tail[1913..1917].copy_from_slice(&(nceleb as i32).to_le_bytes()); // (`:1381`)
        // Insert the celebrant slots after the count (the fixture's empty list
        // contributes none); every later field shifts by `d`.
        let mut celeb_bytes = Vec::with_capacity(d);
        for &slot in &world.party_celebrants {
            celeb_bytes.extend_from_slice(&slot.to_le_bytes());
        }
        tail.splice(1917..1917, celeb_bytes);
        // W4-f45: savedBartender is the DD2 block's first byte (`:1390`), at
        // 1930 + d (sandstorm 1917..1930).
        tail[1930 + d] = u8::from(world.saved_bartender);
        // combatBookWasUsed (`WorldFile.cs:1397`) at 1939 + d (gate V3, i35).
        tail[1939 + d] = u8::from(world.combat_book_was_used);
        // W4-f45: the lantern night snapshot at 1940..1946 + d (`:1398-1401`).
        tail[1940 + d..1944 + d].copy_from_slice(&world.lantern_night_cooldown.to_le_bytes());
        tail[1944 + d] = u8::from(world.lantern_night_genuine);
        tail[1945 + d] = u8::from(world.lantern_night_manual);
        tail[1946 + d] = u8::from(world.lantern_night_next_night_is_genuine);
        // W4-c44/D5-4: the 13 tree-top `_variations` i32s at 1951 + d
        // (`TreeTopsInfo.Save:44-48`, right after the i32 count at 1947 + d).
        for (i, &variation) in world.tree_tops.iter().enumerate() {
            let at = 1951 + d + 4 * i;
            tail[at..at + 4].copy_from_slice(&variation.to_le_bytes());
        }
        // The pre-hardmode quartet at 2005 + d (`SaveWorldFlags:1405-1408`).
        let mut at = 2005 + d;
        for v in [
            world.ore_tiers.copper,
            world.ore_tiers.iron,
            world.ore_tiers.silver,
            world.ore_tiers.gold,
        ] {
            tail[at..at + 4].copy_from_slice(&v.to_le_bytes());
            at += 4;
        }
        // W4-f39: the force-today pair at base 2003/2004 (right after the
        // 56-byte tree-top table; `WorldFile.cs:1403-1404`).
        tail[2003 + d] = u8::from(world.force_halloween_for_today);
        tail[2004 + d] = u8::from(world.force_xmas_for_today);
        // W4-f45: the pet-license trio at base 2021..2023 (`:1409-1411`, v217+).
        tail[2021 + d] = u8::from(world.bought_cat);
        tail[2022 + d] = u8::from(world.bought_dog);
        tail[2023 + d] = u8::from(world.bought_bunny);
        // The post-1.4 bosses: empress@2024, queen@2025, deerclops@2026.
        tail[2024 + d] = u8::from(world.downed_empress_of_light); // (`:1412`, W4-d125)
        tail[2025 + d] = u8::from(world.downed_queen_slime); // (`:1413`)
        tail[2026 + d] = u8::from(world.downed_deerclops); // downedDeerclops (`:1414`)
        // The unlocks: slimeBlue@2027, merchant@2028 .. princess@2035.
        tail[2027 + d] = u8::from(world.unlocked_slime_blue_spawn); // (`:1415`)
        tail[2028 + d] = u8::from(world.unlocked_merchant_spawn); // (`:1416`)
        tail[2029 + d] = u8::from(world.unlocked_demolitionist_spawn); // (`:1417`)
        tail[2030 + d] = u8::from(world.unlocked_party_girl); // (`:1418`)
        tail[2031 + d] = u8::from(world.unlocked_dye_trader_spawn); // (`:1419`)
        tail[2032 + d] = u8::from(world.unlocked_truffle_spawn); // (`:1420`)
        tail[2033 + d] = u8::from(world.unlocked_arms_dealer_spawn); // (`:1421`)
        tail[2034 + d] = u8::from(world.unlocked_nurse_spawn); // (`:1422`)
        tail[2035 + d] = u8::from(world.unlocked_princess); // (`:1423`)
        // W4-f45: the booster pair at 2036/2037 (`:1424-1425`, v259/260).
        tail[2036 + d] = u8::from(world.combat_book_volume_two_was_used);
        tail[2037 + d] = u8::from(world.peddlers_satchel_was_used);
        // The seven slime-colour unlocks at 2038..2045 (`:1426-1432`).
        tail[2038 + d] = u8::from(world.unlocked_slime_green_spawn);
        tail[2039 + d] = u8::from(world.unlocked_slime_old_spawn);
        tail[2040 + d] = u8::from(world.unlocked_slime_purple_spawn);
        tail[2041 + d] = u8::from(world.unlocked_slime_rainbow_spawn);
        tail[2042 + d] = u8::from(world.unlocked_slime_red_spawn);
        tail[2043 + d] = u8::from(world.unlocked_slime_yellow_spawn);
        tail[2044 + d] = u8::from(world.unlocked_slime_copper_spawn);
        // W4-g71/W4-d124: the five remaining BG styles at base 1934..1938
        // (`:1392-1396`) and the DD2 tier flags at base 1931..1933
        // (`DD2Event.cs:154-156`), at their `+d` positions. combatBookWasUsed
        // @1939 and the lantern snapshot @1940..1946 are patched above.
        tail[1931 + d] = u8::from(world.dd2_downed_t1); // DownedInvasionT1
        tail[1932 + d] = u8::from(world.dd2_downed_t2); // DownedInvasionT2
        tail[1933 + d] = u8::from(world.dd2_downed_t3); // DownedInvasionT3
        tail[1934 + d] = world.mushroom_bg_style; // setBG(8) (`:1392`)
        tail[1935 + d] = world.underworld_bg_style; // setBG(9) (`:1393`)
        tail[1936 + d] = world.forest_bg_styles[1]; // treeBG2 (`:1394`)
        tail[1937 + d] = world.forest_bg_styles[2]; // treeBG3 (`:1395`)
        tail[1938 + d] = world.forest_bg_styles[3]; // treeBG4 (`:1396`)
        // The moondial pair at base 2045/2046 (`:1433-1434`).
        tail[2045 + d] = u8::from(world.fast_forward_to_dusk); // fastForwardTimeToDusk
        tail[2046 + d] = world.moondial_cooldown; // moondialCooldown
        // The eight secret-seed bytes — the `InitializeSecretSeeds` mirrors of
        // `World.micro_seeds` (`WorldGen.cs:536-574`) — and the starfall pair.
        let ms = world.micro_seeds;
        tail[2047 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN)); // forceHalloweenForever (`:1435`)
        tail[2048 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS)); // forceXMasForever (`:1436`)
        tail[2049 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::VAMPIRISM)); // vampireSeed (`:1437`)
        tail[2050 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::WORLD_IS_INFECTED)); // infectedSeed (`:1438`)
        tail[2051 + d..2055 + d].copy_from_slice(&world.meteor_shower_count.to_le_bytes()); // `:1439`
        tail[2055 + d..2059 + d].copy_from_slice(&world.coin_rain.to_le_bytes()); // `:1440`
        tail[2059 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)); // teamBasedSpawnsSeed (`:1441`)
        // The extra-spawn list: the count byte at base 2060, then `4 * n` pair
        // bytes inserted before the remaining seed bytes (base 2061..2063).
        tail[2061 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)); // dualDungeonsSeed (`:1443`)
        tail[2062 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::MORE_LIGHTNING)); // moreLightningSeed (`:1444`)
        tail[2063 + d] = u8::from(ms.contains(crate::seeds::MicroSeedFlags::NO_LIGHTNING)); // noLightningSeed (`:1445`)
        let nspawn = world.extra_spawn_points.len();
        tail[2060 + d] = nspawn as u8; // extraSpawnPoints.Length (`:1442`)
        let mut spawn_bytes = Vec::with_capacity(4 * nspawn);
        for &(x, y) in &world.extra_spawn_points {
            spawn_bytes.extend_from_slice(&x.to_le_bytes());
            spawn_bytes.extend_from_slice(&y.to_le_bytes());
        }
        tail.splice(2061 + d..2061 + d, spawn_bytes);
        // `SaveWorldFlags:1446` writes `Main.noSpidersSeed` after the seed
        // bytes and before the manifest (`:1447`): the byte right before the
        // tail's trailing manifest .NET string (length byte 67 + 67 JSON
        // bytes = 68). The extra-spawn splice above shifts it by `4 * nspawn`,
        // so address it from the end.
        let tail_len = tail.len();
        tail[tail_len - 69] = u8::from(world.no_spiders_seed);
        // The angler names (`WorldFile.cs:1346-1350`): `BinaryWriter.Write(string)`
        // after the count at 106..110. Splicing them at 110 shifts savedAngler
        // and every later already-patched field by their byte length (and the
        // relative `tail_len - 69` anchor stays on noSpidersSeed).
        let mut angler = Writer::new();
        for name in &world.angler_who_finished_today {
            angler.cs_string(name);
        }
        tail.splice(110..110, angler.into_inner());
        b.extend(tail);
        b
    }

    /// The owned middle of the flags table: the tree/cave arrays + the
    /// ice/jungle/hell back styles (W4-g71/g72 wiring: all owned; the merged
    /// `cave_back_x` is `[i32; 4]` with only `[..3]` persisted, ice/jungle/hell
    /// are `i32` fields written as full i32 like the C#), then the
    /// spawn/layers/time block — written
    /// between the moon-type byte and the `_tempBloodMoon` tail. (The dungeon
    /// anchor + crimson flavour come AFTER bloodMoon/eclipse, so they live in
    /// the tail, patched by `expected_flags_block`.)
    fn flags_tail_prefix(world: &World) -> Vec<u8> {
        let mut b = Vec::new();
        for x in world.tree_x {
            b.extend_from_slice(&x.to_le_bytes()); // treeX
        }
        for s in world.tree_style {
            b.extend_from_slice(&s.to_le_bytes()); // treeStyle
        }
        for x in world.cave_back_x[..3].iter() {
            b.extend_from_slice(&x.to_le_bytes()); // caveBackX ([3] never persisted)
        }
        for s in world.cave_back_style {
            b.extend_from_slice(&s.to_le_bytes()); // caveBackStyle
        }
        b.extend_from_slice(&world.ice_back_style.to_le_bytes());
        b.extend_from_slice(&world.jungle_back_style.to_le_bytes());
        b.extend_from_slice(&world.hell_back_style.to_le_bytes());
        b.extend_from_slice(&world.spawn_x.to_le_bytes());
        b.extend_from_slice(&world.spawn_y.to_le_bytes());
        b.extend_from_slice(&world.world_surface.to_le_bytes());
        b.extend_from_slice(&world.rock_layer.to_le_bytes());
        b.extend_from_slice(&world.time.to_le_bytes());
        b.push(u8::from(world.day_time));
        b.extend_from_slice(&world.moon_phase.to_le_bytes());
        b
    }

    #[test]
    fn test_DW_2_2_the_unowned_flag_fields_are_csharp_defaults() {
        // A world whose owned flag values are all at their fresh-world state:
        // every other byte of the block must be the C# default the table
        // spells. (The owned values themselves are pinned by the round-trip
        // test above.)
        let world = World::new("Defaults".into(), 300, 200);
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");

        // The flags block sits inside pointer 1's section, after the world
        // head: name (1 + 8) + seed text "0" (2) + 8 + 16 + 4 + 16 + 4 + 4.
        let ptr0 = i32::from_le_bytes(buf[26..30].try_into().unwrap()) as usize;
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let head = (1 + 8) + 2 + 8 + 16 + 4 + 16 + 4 + 4;
        let flags_at = ptr0 + head;
        let want = expected_flags_block(&world);
        assert_eq!(want.len(), 2268, "the v329 flags block's size");
        assert_eq!(flags_at + want.len(), ptr1, "the block fills pointer 1");
        assert_eq!(
            &buf[flags_at..ptr1],
            &want[..],
            "the flags block matches the C# table byte for byte"
        );
    }

    #[test]
    fn test_DW_2_2_a_fresh_world_round_trips_through_wld() {
        // The never-loaded world entering `.wld` for the first time: a plain
        // `World::new` with no frame table still writes and reads back every
        // owned field (the derived spawn/layer defaults included).
        let world = World::new("Fresh".into(), 400, 300);
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        assert_owned_fields(&world, &back, "fresh");
    }

    #[test]
    fn test_DW_2_2_the_old_version_gates_walk_the_flags_block() {
        // A v100 file (< 112: no GameMode byte, < 141: no creation time, < 95:
        // the block stops after the wind target) still parses, and the owned
        // fields land. Six pointers — a port-side synthetic shortened table
        // (C# `SaveFileFormatHeader:1190` always writes 11); at v100 every gate
        // past `positions[5]` is false, so the walk never dereferences the
        // missing tail. sections 0..5 (header, tiles, chests, signs, NPCs —
        // the NPC list just its terminator, `SaveNPCs`'s shimmer block and the
        // tower list are `>= 268`/`>= 140`) and the footer right behind, so
        // `load_sections` walks the three gated sections it may and stops.
        let data = synthetic_file(100, &[2, 144], 160, 6);
        let world = parse(&data).expect("v100 loads");
        assert_eq!((world.spawn_x, world.spawn_y), (4, 5));
        assert_eq!(world.moon_type, 3);
        assert_eq!(world.time, 1234.0);
    }

    // --- DW-2.3: the tile section round-trip --------------------------------

    /// A tile at (x, y) with an optional frame: non-important kinds carry
    /// `-1` frames, the form the reader leaves them in (`LoadWorldTiles:2601-2605`'s
    /// `frameX = frameY = -1` branch).
    fn tile(kind: u16, frame_x: i16, frame_y: i16) -> Tile {
        let mut t = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        if kind != 0 {
            t.flags |= FLAG_ACTIVE;
        }
        t
    }

    /// A world whose tile section exercises every payload branch: RLE runs of
    /// one byte, two bytes and none, 16-bit tiles and walls, tile and wall
    /// paints, all four liquid kinds, slopes, the actuator, the coatings and
    /// the non-batchable kinds.
    fn tile_fixture_world() -> World {
        let mut world = World::new("Tiles".into(), 2, 300);
        let set = |w: &mut World, x: i32, y: i32, mut t: Tile| {
            let idx = w.index(x, y);
            // The writer keys on the compiled `Main.tileFrameImportant`
            // (`SaveWorldTiles:1482`, `SaveFileFormatHeader:1201-1221`); the
            // C# reader is keyed by the file header's importance bitmap
            // (`LoadFileFormatHeader:1955-1974` -> `LoadWorld_Version2:1802`
            // -> `LoadWorldTiles:2592`), which this writer emits from that same
            // compiled table. The per-world mirror is not consulted.
            let important = crate::tileobject::frame_important(t.kind);
            if t.flags & FLAG_ACTIVE == 0 {
                // `LoadWorldTiles` never touches an inactive record's frames
                // (`WorldFile.cs:2578-2610`); `clearWorld` leaves them 0.
                t.frame_x = 0;
                t.frame_y = 0;
            } else if !important {
                t.frame_x = -1;
                t.frame_y = -1;
            }
            w.tiles[idx] = t;
        };

        // Column 0.
        set(&mut world, 0, 0, tile(0, -1, -1)); // air
        for y in 1..10 {
            // Kind 3 is frame-important in the compiled Main.tileFrameImportant
            // (`Main.cs:7920`), unlike kind 2 used by the old sparse fixtures.
            let mut t = tile(3, 90, 18);
            t.set_paint(3);
            set(&mut world, 0, y, t);
        }
        // Kind 144: the load fix-up forces its frameY to 0, so the fixture
        // carries 0 there (`LoadWorldTiles:2594-2599`).
        set(&mut world, 0, 10, tile(144, 10, 0));
        for y in 11..14 {
            let mut t = tile(658, 36, 54); // a 16-bit tile id
            t.wall = 308; // a 16-bit wall id
            t.liquid = 128;
            t.flags |= FLAG_LIQUID_SHIMMER;
            set(&mut world, 0, y, t);
            world.set_wall_paint(0, y, 5);
            let idx = world.index(0, y);
            world.tiles[idx].set_paint(12);
        }
        let mut t = tile(2, -1, -1); // non-important: frames -1
        t.flags |= FLAG_ACTUATOR | FLAG_INACTIVE;
        t.set_slope(3);
        set(&mut world, 0, 14, t);
        // A wall with its paint and the invisible-block coating.
        let mut t = tile(0, -1, -1);
        t.wall = 5;
        set(&mut world, 0, 15, t);
        world.set_wall_paint(0, 15, 9);
        world.set_invisible_block(0, 15, true);
        // The three liquid kinds and water.
        let mut t = tile(0, -1, -1);
        t.liquid = 200;
        t.flags |= FLAG_LIQUID_HONEY;
        set(&mut world, 0, 16, t);
        let mut t = tile(0, -1, -1);
        t.liquid = 100;
        t.flags |= FLAG_LIQUID_LAVA;
        set(&mut world, 0, 17, t);
        let mut t = tile(0, -1, -1);
        t.liquid = 77;
        set(&mut world, 0, 18, t);
        let mut t = tile(0, -1, -1);
        t.liquid = 128;
        t.flags |= FLAG_LIQUID_SHIMMER;
        set(&mut world, 0, 19, t);
        // Fullbright + the two wall coatings.
        let mut t = tile(3, 90, 18);
        t.flags |= FLAG_FULLBRIGHT;
        set(&mut world, 0, 20, t);
        world.set_invisible_wall(0, 20, true);
        world.set_fullbright_wall(0, 20, true);
        // Column 0's rows 21..300 stay air: one two-byte RLE run.

        // Column 1: the non-batchable kinds write no run at all.
        for y in 0..6 {
            set(&mut world, 1, y, tile(423, 18 * y as i16, 0));
        }
        // A half brick on a solid kind, then air for the rest of the column.
        let mut t = tile(1, -1, -1); // stone: non-important in the fixture
        t.flags |= FLAG_HALF_BRICK;
        set(&mut world, 1, 6, t);
        // The reader sets -1 only on an ACTIVE non-important record
        // (`WorldFile.cs:2601-2605`); an inactive cell (air) keeps the 0,0
        // `clearWorld` left. Match both arms so the whole-grid round-trip
        // assertion holds.
        for t in &mut world.tiles {
            let important = crate::tileobject::frame_important(t.kind);
            if t.flags & FLAG_ACTIVE == 0 {
                t.frame_x = 0;
                t.frame_y = 0;
            } else if !important {
                t.frame_x = -1;
                t.frame_y = -1;
            }
        }
        world
    }

    #[test]
    fn test_DW_2_3_the_tile_section_round_trips_every_payload_branch() {
        let world = tile_fixture_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        assert_eq!(back.tiles, world.tiles, "the tile array survives the cycle");
        assert_eq!(
            back.extras, world.extras,
            "the sparse extras survive the cycle"
        );
        // The branches the fixture promised, spot-checked on the way back: the
        // 16-bit tile and wall pair, the two water shimmer kinds, the painted
        // wall and the three coatings.
        let rich = world.index(0, 11);
        assert_eq!(back.tiles[rich].kind, 658, "a 16-bit tile id");
        assert_eq!(back.tiles[rich].wall, 308, "a 16-bit wall id");
        assert_ne!(back.tiles[rich].flags & FLAG_LIQUID_SHIMMER, 0);
        assert_ne!(
            back.tiles[world.index(0, 19)].flags & FLAG_LIQUID_SHIMMER,
            0
        );
        assert_eq!(back.wall_paint(0, 15), 9, "the wall paint");
        assert!(back.invisible_block(0, 15));
        assert!(back.invisible_wall(0, 20) && back.fullbright_wall(0, 20));
        // Column 0's tail is one 278-tile run: its members read back identical,
        // and the 2-byte RLE encoding of such a run has its own test.
        assert_eq!(
            back.tiles[world.index(0, 21)],
            back.tiles[world.index(0, 22)]
        );
        assert_eq!(
            back.tiles[world.index(0, 299)],
            back.tiles[world.index(0, 21)]
        );
    }

    #[test]
    fn test_DW_2_3_an_air_column_encodes_as_one_short_rle_record() {
        let world = World::new("a".into(), 1, 8);
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        // One record: b = 0x40 (the 1-byte RLE bit) and the run 7.
        assert_eq!(w.into_inner(), vec![0x40, 7]);
    }

    #[test]
    fn test_DW_2_3_a_long_air_column_encodes_the_two_byte_rle() {
        let world = World::new("a".into(), 1, 300);
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        // b = 0x80 (the 2-byte RLE bit), the run 299 as low-then-high bytes.
        assert_eq!(w.into_inner(), vec![0x80, 43, 1]);
    }

    #[test]
    fn test_DW_2_3_a_non_batchable_kind_writes_no_rle_run() {
        let mut world = World::new("a".into(), 1, 4);
        // All four tiles are identical (frames 0,0), so `isTheSameAs` /
        // `encoded_same` agrees on every field and ONLY the
        // `AllowsSaveCompressionBatching[423] == false` gate
        // (`TileID.cs:155`) can suppress the RLE run.
        for y in 0..4 {
            let idx = world.index(0, y);
            world.tiles[idx] = tile(423, 0, 0);
        }
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        // Four standalone records: b = 0x22 (active + the 16-bit-kind bit,
        // because 423 > 255), the kind in two bytes, the frames (423 is
        // frame-important) — and no RLE count byte.
        let kind_bytes = 423u16.to_le_bytes();
        let mut want = Vec::new();
        for _ in 0..4 {
            want.extend_from_slice(&[0x22, kind_bytes[0], kind_bytes[1]]);
            want.extend_from_slice(&0i16.to_le_bytes());
            want.extend_from_slice(&0i16.to_le_bytes());
        }
        assert_eq!(want.len(), 28, "4 standalone 7-byte records, no RLE");
        assert_eq!(w.into_inner(), want);
    }

    #[test]
    fn test_DW_2_3_the_rle_run_detection_matches_is_the_same_as() {
        let mut world = World::new("a".into(), 1, 4);
        for y in 0..4 {
            let idx = world.index(0, y);
            world.tiles[idx] = tile(3, 90, 18);
        }
        let idx = world.index(0, 3);
        world.tiles[idx].set_slope(1);
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        // Rows 0..2 batch (the slope difference is `sTileHeader`, which
        // `isTheSameAs` compares first); row 3 is its own record with the
        // chained header: b = 3 (active + "b2 follows"), b2 = 0x20 (slope 1).
        // Kind 3 is compiled frame-important (`Main.cs:7920`), so its frames
        // ride the wire (`SaveWorldTiles:1482`).
        let want = vec![0x42, 3, 90, 0, 18, 0, 2, 0x03, 0x20, 3, 90, 0, 18, 0];
        assert_eq!(w.into_inner(), want);
    }

    #[test]
    fn test_DW_2_3_kind_144_frame_y_is_forced_to_zero() {
        // The C# load fix-up (`LoadWorldTiles:2594-2599`) zeroes a kind-144
        // frameY: the bytes round-trip through the reader with 0 there — the
        // documented asymmetry, not a writer bug.
        let mut world = World::new("a".into(), 1, 1);
        world.tiles[0] = tile(144, 10, 200);
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        assert_eq!(
            w.into_inner(),
            vec![0x02, 144, 10, 0, 200, 0],
            "the byte form"
        );
        let back = parse(&buf).expect("parses");
        assert_eq!(back.tiles[0].frame_y, 0);
    }

    #[test]
    fn test_DW_2_3_a_non_important_kind_comes_back_without_frames() {
        // The reader's `frameX = frameY = -1` branch (the C# mirrors it): the
        // writer emits no frame bytes for a non-important kind, so its frames
        // do not survive the cycle. Kind 2 is not in the compiled
        // Main.tileFrameImportant (`Main.cs:7920` lists 3..5, 10..15, ...).
        let mut world = World::new("a".into(), 1, 1);
        world.tiles[0] = tile(2, 90, 18);
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("parses");
        assert_eq!(back.tiles[0].kind, 2);
        assert_eq!((back.tiles[0].frame_x, back.tiles[0].frame_y), (-1, -1));
    }

    #[test]
    fn test_DW_2_3_the_last_row_of_a_column_never_starts_a_run() {
        // A one-tall world: the run scan has nothing below it, so the record
        // carries no RLE bytes at all.
        let world = World::new("a".into(), 1, 1);
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        assert_eq!(
            w.into_inner(),
            vec![0],
            "a single air tile is one zero byte"
        );
    }

    #[test]
    fn a_truncated_tile_section_is_rejected_not_a_panic() {
        let world = tile_fixture_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let tiles_at = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        for cut in [tiles_at, tiles_at + 5, tiles_at + 100] {
            let cut = cut.min(buf.len());
            assert!(parse(&buf[..cut]).is_err(), "truncated at {cut}");
        }
    }

    // --- DW-2.4: the batching set -------------------------------------------

    #[test]
    fn test_DW_2_4_the_batching_set_is_pinned_to_the_csharp_default() {
        use crate::tiledata::SET_ALLOWS_SAVE_COMPRESSION_BATCHING;
        // `TileID.cs:155`: `CreateBoolSet(true, 520, 423, 723, 724)` — the
        // default is true and the four listed kinds are the exceptions.
        for kind in [423u16, 520, 723, 724] {
            assert!(
                !SET_ALLOWS_SAVE_COMPRESSION_BATCHING.has(kind),
                "kind {kind} does not batch"
            );
        }
        for kind in [0u16, 2, 144, 658, 753] {
            assert!(
                SET_ALLOWS_SAVE_COMPRESSION_BATCHING.has(kind),
                "kind {kind} batches"
            );
        }
        assert!(
            !SET_ALLOWS_SAVE_COMPRESSION_BATCHING.has(754),
            "past TileID.Count"
        );
    }

    // --- DW-2.5: citations + the full suite ---------------------------------

    #[test]
    fn s1_j_2_world_header_identity_roundtrips_in_wld() {
        // `IO/WorldFile.cs`: `SaveWorldHeader` writes generator version/UniqueId/
        // WorldId (`:1242-1244`), `SaveWorldFlags` writes LastPlayed
        // (`DateTime.UtcNow.ToBinary`, `:1268`), footer writes WorldId (`:1782`),
        // and `LoadWorld_Version2`/`LoadWorldFlags` read them back.
        let mut world = World::new("HeaderId".into(), 8, 6);
        world.generator_version = WORLD_GENERATOR_VERSION; // `CreateMetadata:607`
        world.unique_id = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        world.world_id = 0x1234_5678;
        world.last_played = 638000000000000000i64; // arbitrary DateTime.ToBinary-like ticks
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");

        // Header bytes: generator version, GUID, world id at fixed offsets for
        // this default-layout world (name "HeaderId" = 8 chars, seed text "0").
        // Prologue 70 + bitmap tail 97 = 167; header starts at 167:
        // [len+name(9)] [len+seed(2)] [gen(8)] [guid(16)] [world id(4)]
        let gen_at = 167 + 9 + 2;
        assert_eq!(
            &buf[gen_at..gen_at + 8],
            &WORLD_GENERATOR_VERSION.to_le_bytes(),
            "generator version"
        );
        assert_eq!(
            &buf[gen_at + 8..gen_at + 24],
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            "unique id"
        );
        assert_eq!(
            &buf[gen_at + 24..gen_at + 28],
            &0x1234_5678i32.to_le_bytes(),
            "world id"
        );

        let loaded = parse(&buf).expect("parses");
        assert_eq!(loaded.generator_version, world.generator_version);
        assert_eq!(loaded.unique_id, world.unique_id);
        assert_eq!(loaded.world_id, world.world_id);
        assert_eq!(loaded.last_played, world.last_played);
    }

    #[test]
    fn test_DW_2_5_every_writer_block_carries_its_citation() {
        let flags = include_str!("sections/flags.rs");
        assert!(flags.contains("WorldFile.cs:1255"), "flags write anchor");
        assert!(flags.contains("WorldFile.cs:2007"), "flags read anchor");
        assert!(
            flags.contains("WorldFile.cs:1056"),
            "the SetTempToOngoing snapshot rule reference"
        );
        let header = include_str!("sections/header.rs");
        assert!(
            header.contains("SaveFileFormatHeader:1187-1223"),
            "bitmap anchor (the loop at 1201-1217)"
        );
        assert!(
            header.contains("SaveWorldHeader:1238-1253"),
            "world head anchor"
        );
        let tiles = include_str!("sections/tiles.rs");
        assert!(tiles.contains("WorldFile.cs:1450"), "tiles write anchor");
        assert!(tiles.contains("WorldFile.cs:2547"), "the reader's anchor");
        assert!(tiles.contains("Tile.cs:155"), "the isTheSameAs anchor");
        assert!(
            tiles.contains("TileID.cs:155"),
            "the batching set anchor"
        );
    }

    // --- S1-J-1: the four wire bits in the `.wld` tile section ---------------

    use crate::wiring::WireColor;

    /// The tile section of [`wire_fixture_world`], byte for byte, as produced
    /// by a `dotnet` run of the decompiled `WorldFile.SaveWorldTiles`
    /// (`WorldFile.cs:1450-1630`) driving the decompiled `Tile` accessors
    /// (`Tile.cs:437-452/528-733`). The oracle's source is the decompile
    /// itself — only the three global lookups (`Main.tile`,
    /// `Main.tileFrameImportant`, `TileID.Sets.AllowsSaveCompressionBatching`)
    /// became parameters. The fixture's solid kind is 3 (frame-important in
    /// the compiled `Main.tileFrameImportant`, `Main.cs:7920`; kind 2 is not).
    const CSHARP_WIRE_TILE_SECTION: [u8; 75] = [
        0x00, 0x43, 0x02, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x01, 0x03, 0x04, 0x03, 0x5a, 0x00, 0x12,
        0x00, 0x03, 0x08, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x03, 0x01, 0x20, 0x03, 0x5a, 0x00, 0x12,
        0x00, 0x03, 0x0f, 0x20, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x03, 0x22, 0x03, 0x5a, 0x00, 0x12,
        0x00, 0x07, 0x01, 0x19, 0x02, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x03, 0x05, 0x09, 0x1a, 0x03,
        0x5a, 0x00, 0x12, 0x00, 0x80, 0x13, 0x01, 0x20, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x64, 0x00,
    ];

    /// The oracle's fixture: one column of twelve rows that covers the four
    /// wire colours (`Tile.wire()`/`wire2()`/`wire3()`/`wire4()`), the RLE
    /// batch boundary, the slope, the tile and wall paint, the coatings and
    /// the liquid kinds. Rows 1 and 2 are identical (the red wire) — the C#'s
    /// `isTheSameAs` batches them into one record.
    fn wire_fixture_world() -> World {
        let mut world = World::new("WireFixture".into(), 1, 12);
        let solid = || {
            let mut t = Tile {
                kind: 3,
                frame_x: 90,
                frame_y: 18,
                ..Default::default()
            };
            t.flags |= FLAG_ACTIVE;
            t
        };
        for y in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
            let idx = world.index(0, y);
            world.tiles[idx] = solid();
        }
        // The four colours: red (`sTileHeader` 0x80), blue (0x100), green
        // (0x200) and yellow (`bTileHeader` 0x80).
        world.wires.set(0, 1, WireColor::Red, true);
        world.wires.set(0, 2, WireColor::Red, true);
        world.wires.set(0, 3, WireColor::Blue, true);
        world.wires.set(0, 4, WireColor::Green, true);
        world.wires.set(0, 5, WireColor::Yellow, true);
        for color in [
            WireColor::Red,
            WireColor::Blue,
            WireColor::Green,
            WireColor::Yellow,
        ] {
            world.wires.set(0, 6, color, true);
        }
        // A slope plus the red wire.
        let idx = world.index(0, 7);
        world.tiles[idx].set_slope(1);
        world.wires.set(0, 7, WireColor::Red, true);
        // The wall, the wall paint, the tile paint and the invisible block.
        let idx = world.index(0, 8);
        world.tiles[idx].set_paint(3);
        world.tiles[idx].wall = 5;
        world.set_wall_paint(0, 8, 9);
        world.set_invisible_block(0, 8, true);
        // Honey, then lava with the yellow wire.
        let idx = world.index(0, 9);
        world.tiles[idx].liquid = 128;
        world.tiles[idx].flags |= FLAG_LIQUID_HONEY;
        let idx = world.index(0, 10);
        world.tiles[idx].liquid = 100;
        world.tiles[idx].flags |= FLAG_LIQUID_LAVA;
        world.wires.set(0, 10, WireColor::Yellow, true);
        world
    }

    #[test]
    fn s1_j_1_the_tile_section_matches_the_csharp_bytes() {
        // The C#'s own encoder (`SaveWorldTiles:1450-1630`) writes the four
        // wire bits: `b2` 0x02/0x04/0x08 for `wire()`/`wire2()`/`wire3()` and
        // `b3` 0x20 for `wire4()`. The port dropped them, so its tile section
        // was never byte-identical.
        let world = wire_fixture_world();
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        assert_eq!(w.into_inner(), CSHARP_WIRE_TILE_SECTION.to_vec());
    }

    #[test]
    fn s1_j_1_the_rle_run_breaks_when_the_wire_state_differs() {
        // `Tile.isTheSameAs:161` compares the whole `sTileHeader`, and the
        // wire bits live in it — so two tiles that differ only by a wire are
        // **not** batched (`WorldFile.cs:1603-1608`).
        let mut world = World::new("a".into(), 1, 3);
        for y in 0..3 {
            let idx = world.index(0, y);
            world.tiles[idx] = tile(3, 90, 18);
        }
        world.wires.set(0, 1, WireColor::Red, true);
        let mut w = Writer::new();
        sections::tiles::write(&mut w, &world);
        // Three standalone records: the middle one carries the chained header
        // (b = 0x03 active + "b2 follows", b2 = 0x02 the red wire). Kind 3 is
        // compiled frame-important, so its frames ride the wire.
        let want = vec![
            0x02, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x03, 0x02, 0x03, 0x5a, 0x00, 0x12, 0x00, 0x02,
            0x03, 0x5a, 0x00, 0x12, 0x00,
        ];
        assert_eq!(w.into_inner(), want);
    }

    #[test]
    fn s1_j_1_the_wire_state_round_trips_through_a_wld() {
        // `LoadWorldTiles:2643-2656` restores the three `sTileHeader` wires
        // and `:2680-2683` the `bTileHeader` one; `CopyFrom` (`:2742`) copies
        // them into every row of the RLE run.
        let world = wire_fixture_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        for (y, red, blue, green, yellow) in [
            (0, false, false, false, false),
            (1, true, false, false, false),
            (2, true, false, false, false),
            (3, false, true, false, false),
            (4, false, false, true, false),
            (5, false, false, false, true),
            (6, true, true, true, true),
            (7, true, false, false, false),
            (8, false, false, false, false),
            (9, false, false, false, false),
            (10, false, false, false, true),
            (11, false, false, false, false),
        ] {
            assert_eq!(
                back.wires.get(0, y, WireColor::Red),
                red,
                "the red wire at row {y}"
            );
            assert_eq!(
                back.wires.get(0, y, WireColor::Blue),
                blue,
                "the blue wire at row {y}"
            );
            assert_eq!(
                back.wires.get(0, y, WireColor::Green),
                green,
                "the green wire at row {y}"
            );
            assert_eq!(
                back.wires.get(0, y, WireColor::Yellow),
                yellow,
                "the yellow wire at row {y}"
            );
        }
    }

    // --- round-trip lane: save -> load keeps everything the port models ------
    //
    // `SaveWorld_Version2:1167-1185` assembles the sections in C# order and
    // `LoadWorld_Version2:1786-1879` walks them back; these four tests are the
    // whole-file contract rather than one section's codec: the tile grid, the
    // header/flags metadata, the eight payload sections, and the weather-event
    // snapshot (the newest slice).

    /// One frame-important solid tile: kind 137 (Traps, `TileID.cs:711`,
    /// `Main.tileFrameImportant[137]` — `Main.cs:7717` — so the frames ride
    /// the wire, `SaveWorldTiles:1482`) that also passes
    /// `TileID.Sets.SaveSlopes[137]` (`TileID.cs:429-433`: `Main.tileSolid[type]
    /// || NonSolidSaveSlopes[type]`, `Main.tileSolid[137]` at `Main.cs:7731`),
    /// so the slope/half-brick bytes survive
    /// `LoadWorldTiles:2658`'s SaveSlopes gate. Kind 3 (Plants) is
    /// frame-important too but not a SaveSlopes kind, so its slope/half-brick
    /// bytes are dropped on load exactly like the C#.
    fn solid(frame_x: i16, frame_y: i16) -> Tile {
        let mut t = Tile {
            kind: 137,
            frame_x,
            frame_y,
            ..Default::default()
        };
        t.flags |= FLAG_ACTIVE;
        t
    }

    /// A 6x5 grid whose cells cover every state `SaveWorldTiles:1450-1630`
    /// writes: the frames, the paint, the wall (8- and 16-bit), the four
    /// liquids, the slope/half-brick pair, the actuator/inactive pair, the two
    /// invisible coats, the block/wall fullbright pair and the four wires.
    fn tile_zoo() -> World {
        let mut world = World::new("TileZoo".into(), 6, 5);
        for y in 0..world.height {
            for x in 0..world.width {
                let idx = world.index(x, y);
                world.tiles[idx] = solid(18 * (x as i16), 18 * (y as i16));
            }
        }
        // Tile paint + wall paint (`b3` 0x08 / 0x10). The wall paint rides the
        // `if (tile.wall != 0)` arm (`SaveWorldTiles:1500-1511`), so the cell
        // needs a wall for it to reach the file.
        let i = world.index(0, 0);
        world.tiles[i].set_paint(7);
        world.tiles[i].wall = 1;
        world.set_wall_paint(0, 0, 9);
        // An 8-bit and a 16-bit wall (`b3` 0x40 carries the high byte).
        let i = world.index(0, 1);
        world.tiles[i].wall = 5;
        let i = world.index(0, 2);
        world.tiles[i].wall = 308;
        // The four liquid kinds and their amount byte.
        let i = world.index(1, 0);
        world.tiles[i].liquid = 128;
        let i = world.index(1, 1);
        world.tiles[i].liquid = 200;
        world.tiles[i].flags |= FLAG_LIQUID_LAVA;
        let i = world.index(1, 2);
        world.tiles[i].liquid = 255;
        world.tiles[i].flags |= FLAG_LIQUID_HONEY;
        let i = world.index(1, 3);
        world.tiles[i].liquid = 64;
        world.tiles[i].flags |= FLAG_LIQUID_SHIMMER;
        // Slopes 1..=4 and the half-brick alternative (`b2` 0x10 / 0x20..).
        let i = world.index(2, 0);
        world.tiles[i].set_slope(1);
        let i = world.index(2, 1);
        world.tiles[i].set_slope(3);
        let i = world.index(2, 3);
        world.tiles[i].set_slope(2);
        let i = world.index(2, 4);
        world.tiles[i].set_slope(4);
        let i = world.index(2, 2);
        world.tiles[i].flags |= FLAG_HALF_BRICK;
        // Actuator + inactive (`b3` 0x02 / 0x04).
        let i = world.index(3, 0);
        world.tiles[i].flags |= FLAG_ACTUATOR;
        let i = world.index(3, 1);
        world.tiles[i].flags |= FLAG_ACTUATOR | FLAG_INACTIVE;
        // The two invisible coats (`b4` 0x02 / 0x04) and the two fullbrights
        // (`b4` 0x08 / 0x10).
        world.set_invisible_block(4, 0, true);
        world.set_invisible_wall(4, 1, true);
        let i = world.index(4, 2);
        world.tiles[i].flags |= FLAG_FULLBRIGHT;
        world.set_fullbright_wall(4, 3, true);
        // The four wire colours (`b2` 0x02/0x04/0x08, `b3` 0x20).
        for (n, color) in [
            WireColor::Red,
            WireColor::Blue,
            WireColor::Green,
            WireColor::Yellow,
        ]
        .into_iter()
        .enumerate()
        {
            world.wires.set(5, n as i32, color, true);
        }
        // Everything at once, to pin the header chain's byte order.
        let i = world.index(5, 4);
        world.tiles[i].wall = 300;
        world.tiles[i].liquid = 100;
        world.tiles[i].flags |= FLAG_LIQUID_LAVA | FLAG_ACTUATOR | FLAG_HALF_BRICK;
        world.tiles[i].set_paint(31);
        world.set_wall_paint(5, 4, 31);
        world.set_invisible_block(5, 4, true);
        world.set_fullbright_wall(5, 4, true);
        world.wires.set(5, 4, WireColor::Red, true);
        world.wires.set(5, 4, WireColor::Green, true);
        world
    }

    #[test]
    fn wld_roundtrip_tiles_identical() {
        // `SaveWorldTiles:1450-1630` writes (chained headers, payload, RLE) and
        // `LoadWorldTiles:2547-2752` reads it back; the grid must come out
        // identical, tile for tile, wire for wire.
        let world = tile_zoo();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        assert_eq!((back.width, back.height), (world.width, world.height));
        // The parse mirrors the compiled `Main.tileFrameImportant` table, not
        // the fixture's hand-built subset (`WorldFile.cs:1955-1974` keys only
        // the decoder; `:1187-1223` writes the compiled table, B3).
        let compiled: Vec<bool> = (0..crate::tiledata::TILE_COUNT)
            .map(|k| crate::tileobject::frame_important(k as u16))
            .collect();
        assert_eq!(back.frame_important, compiled);
        for y in 0..world.height {
            for x in 0..world.width {
                let idx = world.index(x, y);
                assert_eq!(back.tiles[idx], world.tiles[idx], "tile ({x}, {y})");
                assert_eq!(
                    back.wall_paint(x, y),
                    world.wall_paint(x, y),
                    "wall paint ({x}, {y})"
                );
                assert_eq!(
                    back.invisible_block(x, y),
                    world.invisible_block(x, y),
                    "invisible block ({x}, {y})"
                );
                assert_eq!(
                    back.invisible_wall(x, y),
                    world.invisible_wall(x, y),
                    "invisible wall ({x}, {y})"
                );
                assert_eq!(
                    back.fullbright_wall(x, y),
                    world.fullbright_wall(x, y),
                    "fullbright wall ({x}, {y})"
                );
                for color in [
                    WireColor::Red,
                    WireColor::Blue,
                    WireColor::Green,
                    WireColor::Yellow,
                ] {
                    assert_eq!(
                        back.wires.get(x, y, color),
                        world.wires.get(x, y, color),
                        "{color:?} wire ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn wld_roundtrip_metadata() {
        // `SaveWorldHeader:1238` + `SaveWorldFlags:1255`: every header field the
        // port owns, and the footer's name (`SaveFooter:1778-1784`). `spawn_y` is
        // the file's own value since S1-J-3b (`LoadWorldFlags:2095`).
        let mut world = World::new("Metadata — ünïcode".into(), 8, 6);
        world.seed = 424242;
        world.generator_version = WORLD_GENERATOR_VERSION; // 1.4.6.2 `CreateMetadata:607`
        world.unique_id = [0x11; 16];
        world.world_id = 4242;
        world.spawn_x = 3;
        world.time = 1234.0;
        world.day_time = false;
        world.moon_type = 3;
        world.moon_phase = 5;
        world.world_surface = 4.5;
        world.rock_layer = 100.25;
        world.slime_rain_time = 999.0;
        world.sundial_cooldown = 2;
        world.moondial_cooldown = 3;
        world.invasion_delay = 7;
        world.invasion_size = 8;
        world.invasion_type = 9;
        world.invasion_x = 10.5;
        world.corrupt_bg_style = 2;
        world.jungle_bg_style = 3;
        world.hallow_bg_style = 4;
        world.crimson_bg_style = 5;
        world.mushroom_bg_style = 6;
        world.tree_x = [2, 4, 6];
        world.forest_bg_styles = [1, 3, 11, 13];
        world.snow_bg_style = 21;
        world.desert_bg_style = 52;
        world.ocean_bg_style = 5;
        world.hard_mode = true;
        world.downed_eoc = true;
        world.downed_plant_boss = true;
        world.spawn_meteor = true;
        world.altars_smashed = 3;
        world.shadow_orb_smashed = true;
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        assert_eq!(back.name, world.name);
        assert_eq!(back.seed, world.seed);
        assert_eq!(back.generator_version, world.generator_version);
        assert_eq!(back.unique_id, world.unique_id);
        assert_eq!(back.world_id, world.world_id);
        // `SaveWorldFlags:1287-1288`: the spawn column and row (`spawnTileX/Y`).
        assert_eq!(back.spawn_x, world.spawn_x);
        assert_eq!(back.spawn_y, world.spawn_y);
        assert_eq!(back.time, world.time);
        assert_eq!(back.day_time, world.day_time);
        assert_eq!(back.moon_type, world.moon_type);
        assert_eq!(back.moon_phase, world.moon_phase);
        assert_eq!(back.world_surface, world.world_surface);
        assert_eq!(back.rock_layer, world.rock_layer);
        assert_eq!(back.slime_rain_time, world.slime_rain_time);
        assert_eq!(back.sundial_cooldown, world.sundial_cooldown);
        assert_eq!(back.moondial_cooldown, world.moondial_cooldown);
        assert_eq!(back.invasion_delay, world.invasion_delay);
        assert_eq!(back.invasion_size, world.invasion_size);
        assert_eq!(back.invasion_type, world.invasion_type);
        assert_eq!(back.invasion_x, world.invasion_x);
        assert_eq!(back.corrupt_bg_style, world.corrupt_bg_style);
        assert_eq!(back.jungle_bg_style, world.jungle_bg_style);
        assert_eq!(back.hallow_bg_style, world.hallow_bg_style);
        assert_eq!(back.crimson_bg_style, world.crimson_bg_style);
        assert_eq!(back.mushroom_bg_style, world.mushroom_bg_style);
        // W4-g70: the forest-set dividers and the four tree styles.
        assert_eq!(back.tree_x, world.tree_x);
        assert_eq!(back.forest_bg_styles, world.forest_bg_styles);
        assert_eq!(back.snow_bg_style, world.snow_bg_style);
        assert_eq!(back.desert_bg_style, world.desert_bg_style);
        assert_eq!(back.ocean_bg_style, world.ocean_bg_style);
        assert!(back.hard_mode);
        assert!(back.downed_eoc && back.downed_plant_boss);
        assert!(back.spawn_meteor);
        assert_eq!(back.altars_smashed, world.altars_smashed);
        assert_eq!(back.shadow_orb_smashed, world.shadow_orb_smashed);
    }

    /// D1-2: the header's seed text (`WorldFile.cs:1241` write / `:1984`
    /// read) is stored verbatim and `World.seed` derives from it exactly as
    /// `WorldFileData.SetSeed`/`TranslateSeed` does (`WorldFileData.cs:383-400`):
    /// `int.TryParse` + `Math.Abs` (`int.MinValue` -> `int.MaxValue`), else
    /// CRC-32 of the *raw* text. A decimal outside the i32 range is therefore
    /// CRC-32, not its u64 value. A re-save must keep the text — the old port
    /// wrote `"0"` for every non-decimal text and destroyed the secret seed.
    #[test]
    fn d1_2_text_and_numeric_seed_texts_survive_a_wld_roundtrip() {
        // Independently known C# `TranslateSeed` results
        // (`WorldFileData.cs:389-400`): a decimal inside i32 -> `Math.Abs`
        // (`i32::MIN` -> `i32::MAX`), otherwise `Crc32.Calculate` of the raw
        // text. `3000000000`/`9999999999` overflow i32, so they take the CRC
        // arm.
        for (text, expected) in [
            ("getfixedboi", 536_635_823u64),
            ("12345", 12_345),
            ("-123", 123),
            ("pumpkinseason|42", 628_978_171),
            ("3000000000", 3_948_266_485),
            ("9999999999", 719_060_942),
            ("-2147483648", i32::MAX as u64),
        ] {
            let mut world = World::new("Seed".into(), 8, 6);
            world.set_seed_text(text);
            world.seed = expected;
            let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
            let back = parse(&buf).expect("parses");
            assert_eq!(back.seed_text, text, "the seed text stays verbatim");
            assert_eq!(back.seed, expected, "the derived seed matches C#");
            // A second save keeps the text too (the loss the audit found was on
            // the re-save of an already-loaded world).
            let again = to_bytes(&back, &SectionData::default(), 2).expect("re-writes");
            let third = parse(&again).expect("re-parses");
            assert_eq!(third.seed_text, text, "the re-save keeps the text");
            assert_eq!(third.seed, expected, "the derived seed is stable");
        }
        // The text arm is a real hash, not 0: `getfixedboi`'s seed (CRC-32).
        let mut world = World::new("Secret".into(), 8, 6);
        world.set_seed_text("getfixedboi");
        world.seed = 536_635_823;
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let parsed = parse(&buf).unwrap();
        assert_eq!(parsed.seed_text, "getfixedboi");
        assert_eq!(parsed.seed, 536_635_823, "the secret seed is not the old 0");
        // A world that never came from a `.wld` header (no text recorded) still
        // writes its u64 seed's decimal form — the pre-D1-2 behaviour.
        let mut numeric = World::new("Numeric".into(), 8, 6);
        numeric.seed = 424242;
        let buf = to_bytes(&numeric, &SectionData::default(), 1).expect("writes");
        assert_eq!(parse(&buf).unwrap().seed_text, "424242");
        // An *empty* text that really came from a `.wld` (`SetSeedToEmpty`, or
        // the pre-179 load arm `WorldFile.cs:223-227`) is written back as empty,
        // not rewritten to `"0"`.
        let mut empty = World::new("EmptyText".into(), 8, 6);
        empty.set_seed_text("");
        assert_eq!(empty.seed, 0);
        let buf = to_bytes(&empty, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("parses");
        assert_eq!(back.seed_text, "", "the empty text stays empty");
        let again = to_bytes(&back, &SectionData::default(), 2).expect("re-writes");
        assert_eq!(parse(&again).unwrap().seed_text, "", "and survives a re-save");
    }

    /// Every one of the eight sections past the tiles, filled with records the
    /// C# wire shape can carry back (`SaveChests`..`SaveCreativePowers`).
    fn section_zoo() -> SectionData {
        let mut data = SectionData::default();
        data.chests.push(sections::WldChest {
            x: 3,
            y: 4,
            name: "Loot — ünïcode".into(),
            max_items: 2,
            slots: vec![
                sections::WldChestSlot {
                    stack: 5,
                    kind: 22,
                    prefix: 3,
                },
                sections::WldChestSlot {
                    stack: 0,
                    kind: 0,
                    prefix: 0,
                },
            ],
        });
        data.signs.push(sections::WldSign {
            text: "Read me".into(),
            x: 6,
            y: 7,
        });
        data.npcs.shimmered = vec![17, 22];
        data.npcs.town.push(sections::WldTownNpc {
            net_id: 17,
            legacy_name: None,
            given_name: "Hal".into(),
            x: 120.5,
            y: 64.25,
            homeless: false,
            home_x: 3,
            home_y: 4,
            town_npc: true,
            variation_index: 2,
            homeless_despawn: true,
        });
        data.tile_entities.push(sections::WldTileEntity {
            id: 0,
            ty: 0, // `TETrainingDummy`
            x: 5,
            y: 6,
            extra: sections::WldTeExtra::Dummy { npc: 7 },
        });
        data.tile_entities.push(sections::WldTileEntity {
            id: 1,
            ty: 1, // `TEItemFrame`
            x: 7,
            y: 8,
            extra: sections::WldTeExtra::Item {
                item: sections::WldTeItem {
                    kind: 42,
                    prefix: 4,
                    stack: 1,
                },
            },
        });
        data.pressure_plates.push(sections::WldPressurePlate { x: 9, y: 10 });
        data.town_rooms.push(sections::WldTownRoom {
            npc_id: 17,
            x: 3,
            y: 4,
        });
        data.bestiary.kills.push(("BlueSlime".into(), 7));
        data.bestiary.sights.push("GreenSlime".into());
        data.bestiary.chats.push("Pinky".into());
        data.creative_powers
            .records
            .push((0, sections::WldCreativeValue::Bool(true)));
        data.creative_powers
            .records
            .push((13, sections::WldCreativeValue::Bool(false)));
        data
    }

    #[test]
    fn wld_roundtrip_every_section_identical() {
        // The eight payload sections, both directions, in one file:
        // `SaveChests:1632` (3), `SaveSigns:1704` (4), `SaveNPCs:1729` (5),
        // `SaveTileEntities:3364` (6), `SaveWeightedPressurePlates:3421` (7),
        // `SaveTownManager:3447` (8), `SaveBestiary:3458` (9),
        // `SaveCreativePowers:3474` (10).
        let world = World::new("Sections".into(), 8, 6);
        // The writer emits the compiled `Main.tileFrameImportant` bitmap
        // (`SaveFileFormatHeader:1201-1221`; `sections/header.rs`'s
        // `write_bitmap` ignores the per-world mirror), and `parse` mirrors
        // that compiled table back into `World.frame_important` (`:436-446`),
        // so the re-write below is byte-stable without pre-filling the mirror.
        let data = section_zoo();
        let buf = to_bytes(&world, &data, 1).expect("writes");
        let back = parse_with_sections(&buf).expect("the saved world parses");
        assert_eq!(back.sections.chests, data.chests, "chests");
        assert_eq!(back.sections.signs, data.signs, "signs");
        assert_eq!(back.sections.npcs, data.npcs, "npcs");
        assert_eq!(
            back.sections.tile_entities, data.tile_entities,
            "tile entities"
        );
        assert_eq!(
            back.sections.pressure_plates, data.pressure_plates,
            "pressure plates"
        );
        assert_eq!(back.sections.town_rooms, data.town_rooms, "town rooms");
        assert_eq!(back.sections.bestiary, data.bestiary, "bestiary");
        assert_eq!(
            back.sections.creative_powers, data.creative_powers,
            "creative powers"
        );
        // The reload is itself stable: a second save is byte-identical.
        let again = to_bytes(&back.world, &back.sections, 1).expect("re-writes");
        assert_eq!(again, buf, "save -> load -> save is byte-stable");
    }

    #[test]
    fn wld_roundtrip_weather_snapshot() {
        // `SaveWorldFlags:1329-1331` writes the rain snapshot
        // (`_tempRaining`/`_tempRainTime`/`_tempMaxRain`) and `:1386-1389` the
        // sandstorm one (`_tempSandstorm*`); `SetTempToOngoing:1073-1075`
        // snapshots the live state into them before the write and
        // `SetOngoingToTemps:160-162` restores it on load. Both events are
        // ported (`App.rain`, `scene::Sandstorm`), so both must round-trip.
        let mut world = World::new("Weather".into(), 8, 6);
        world.raining = true;
        world.rain_time = 4321;
        world.max_raining = 0.75;
        world.sandstorm_happening = true;
        world.sandstorm_time_left = 1234;
        world.sandstorm_severity = 0.5;
        world.sandstorm_intended_severity = 0.625;
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the saved world parses");
        assert!(back.raining, "the rain event survives the round-trip");
        assert_eq!(back.rain_time, world.rain_time);
        assert_eq!(back.max_raining, world.max_raining);
        assert!(
            back.sandstorm_happening,
            "the sandstorm event survives the round-trip"
        );
        assert_eq!(back.sandstorm_time_left, world.sandstorm_time_left);
        assert_eq!(back.sandstorm_severity, world.sandstorm_severity);
        assert_eq!(
            back.sandstorm_intended_severity,
            world.sandstorm_intended_severity
        );
    }

    // --- S1-J-3: the C#-written golden fixture -------------------------------
    //
    // `assets/test/golden.wld` was written by the `tools/WldFixtureHarness`
    // save path (`WorldFile.SetTempToOngoing` + `SaveWorld_Version2`), whose
    // `Generated/*.cs` are a STALE 1.4.5.8-era extraction — not verbatim
    // current `decompiled/` bodies (c3193 / a20-095): `Generated/WorldFileSave.cs`
    // hardcodes `writer.Write(326);` and its flags tail omits `noSpidersSeed`,
    // while `decompiled/Terraria/IO/WorldFile.cs:1191`/`:1228` write `329` and
    // `:1446` writes `Main.noSpidersSeed`; `Program.cs:65` stamps
    // `WorldGeneratorVersion = 1400159338497UL`, while decompiled `:607` writes
    // `1413044240385uL`. `extract.ps1` only substitutes `DateTime.UtcNow`, so
    // re-running it over the current `decompiled/` produces different
    // `Generated/*.cs` and a different `golden.wld` (v329 + noSpidersSeed +
    // generatorVersion 1413044240385). Refreshing the harness/fixture is a
    // cross-file change outside this file's scope; until then these tests pin
    // the port against that historical v326 artifact and their expectations
    // record the 1.4.5.8-vs-1.4.6.2 skew explicitly instead of calling it
    // "verbatim decompiled".
    //
    // The tile array is a small hand-built deterministic scene (no worldgen
    // RNG); the only substitution in the old extracted bodies was
    // `DateTime.UtcNow` -> a pinned instant, because a reproducible fixture
    // cannot carry the wall clock.

    /// The C#-written `.wld` fixture (`tools/WldFixtureHarness`). STALE v326
    /// 1.4.5.8-era output (see the section comment): regen with
    /// `dotnet run --project tools/WldFixtureHarness -- assets/test` AFTER the
    /// harness's `Generated/*.cs`/`Program.cs` are refreshed from the current
    /// `decompiled/` (c3193 follow-up).
    const GOLDEN_WLD: &[u8] = include_bytes!("../../../../assets/test/golden.wld");

    /// Load the fixture the way the app does (`app/mod.rs:3511-3522`): the
    /// parser plus the three world-state fix-ups, then materialize the save bag
    /// from the loaded state (`saveglue.rs::wld_sections`'s `from_world` halves).
    fn golden_loaded() -> LoadedWorld {
        let mut loaded = parse_with_sections(GOLDEN_WLD).expect("the C# fixture parses");
        sections::signs::apply_loaded(&mut loaded.world, &loaded.sections.signs);
        sections::tile_entities::apply_loaded(&mut loaded.world, &loaded.sections.tile_entities);
        sections::pressure_plates::apply_loaded(&mut loaded.world, &loaded.sections.pressure_plates);
        loaded
    }

    fn golden_bag(loaded: &LoadedWorld) -> SectionData {
        let mut data = loaded.sections.clone();
        data.signs = sections::signs::from_world(&loaded.world);
        data.tile_entities = sections::tile_entities::from_world(&loaded.world);
        data.pressure_plates = sections::pressure_plates::from_world(&loaded.world);
        data
    }

    /// The eleven section bodies of a file, split at its pointer table (the
    /// prologue is `[0..pointers[0]]`, section i is `[pointers[i-1]..pointers[i]]`).
    fn section_bodies(bytes: &[u8]) -> Vec<&[u8]> {
        let table = SectionTable::open(bytes).expect("table");
        let mut out = Vec::with_capacity(11);
        let mut start = 0usize;
        for &end in &table.pointers {
            out.push(&bytes[start..end]);
            start = end;
        }
        out
    }

    #[test]
    fn s1_j_3_the_csharp_fixture_decodes_every_section() {
        let loaded = golden_loaded();
        let w = &loaded.world;
        // The world head (SaveWorldHeader) — the identity fields S1-J-2 owns.
        assert_eq!(w.name, "S1J3Golden");
        assert_eq!(w.seed, 12345);
        // STALE-FIXTURE marker (c3193 / a20-095): the fixture is the
        // 1.4.5.8-era Program.cs:65 value. 1.4.6.2's CreateMetadata
        // (`WorldFile.cs:607`) writes `1413044240385uL`; a refreshed fixture
        // must expect that value instead.
        assert_eq!(w.generator_version, 1400159338497);
        assert_eq!(w.world_id, 123456789);
        assert_eq!(
            w.unique_id,
            [0x67, 0x45, 0x23, 0x01, 0xab, 0x89, 0xef, 0xcd, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
            "Guid.ToByteArray's mixed-endian layout"
        );
        assert_eq!((w.width, w.height), (40, 30));
        assert_eq!(loaded.version, 326);
        // S1-J-3b: the closed header fields — the pinned creation clock, the
        // file's spawn row (`LoadWorldFlags:2095`, no derivation) and the
        // seven ore tiers (`:2157-2159`/`:2370-2373`).
        assert_eq!(w.creation_time, 5250991586427387904);
        assert_eq!(w.last_played, 5250991586427387904);
        assert_eq!(w.spawn_y, 18);
        assert_eq!(
            w.ore_tiers,
            crate::ores::SavedOreTiers {
                copper: 7,
                iron: 6,
                silver: 9,
                gold: 8,
                cobalt: 107,
                mythril: 108,
                adamantite: 111,
            }
        );
        // The flags block's owned scalars (SaveWorldFlags).
        assert_eq!(w.spawn_x, 20);
        assert_eq!(w.world_surface, 12.0);
        assert_eq!(w.rock_layer, 20.0);
        assert_eq!(w.time, 12345.0);
        assert!(w.day_time);
        assert_eq!(w.moon_phase, 3);
        assert_eq!(w.moon_type, 2);
        assert_eq!(w.hell_back_style, 1);
        assert!(w.blood_moon && w.hard_mode);
        assert!(w.downed_eoc && w.downed_slime_king && w.downed_goblins && w.saved_goblin);
        assert!(w.downed_deerclops && w.unlocked_slime_rainbow_spawn);
        assert!(w.shadow_orb_smashed);
        assert_eq!(w.shadow_orb_count, 2);
        assert_eq!(w.altars_smashed, 1);
        assert!(w.raining);
        assert_eq!(w.rain_time, 500);
        assert_eq!(w.max_raining, 0.5);
        assert_eq!(w.sundial_cooldown, 3);
        assert_eq!(w.moondial_cooldown, 2);
        assert!(w.fast_forward_to_dawn);
        assert_eq!(w.corrupt_bg_style, 1);
        assert_eq!(w.jungle_bg_style, 2);
        assert_eq!(w.hallow_bg_style, 3);
        assert_eq!(w.crimson_bg_style, 4);
        assert_eq!(w.mushroom_bg_style, 5);
        // The eight payload sections (LoadChests..LoadCreativePowers).
        let s = &loaded.sections;
        assert_eq!(s.chests.len(), 2);
        assert_eq!(s.chests[0].name, "Golden Chest");
        assert_eq!(s.chests[0].slots[0], sections::WldChestSlot { stack: 50, kind: 2, prefix: 0 });
        assert_eq!(s.chests[0].slots[1], sections::WldChestSlot { stack: 99, kind: 8, prefix: 81 });
        // The banned item (type 58, ItemsThatShouldNotBeInInventory) wrote as air.
        assert_eq!(s.chests[0].slots[2], sections::WldChestSlot::default());
        assert_eq!(s.signs.len(), 2);
        assert_eq!(s.signs[0].text, "Hello golden world");
        assert_eq!(s.npcs.town.len(), 2);
        assert_eq!(s.npcs.town[0].net_id, 22); // Guide
        assert_eq!(s.npcs.town[0].given_name, "Guido");
        assert_eq!(s.npcs.town[0].variation_index, 2);
        assert_eq!(s.npcs.towers.len(), 1);
        assert_eq!(s.npcs.towers[0].net_id, 422); // Vortex tower
        assert_eq!(s.npcs.shimmered, vec![22]);
        assert_eq!(s.tile_entities.len(), 11); // one per TE kind
        assert_eq!(s.pressure_plates.len(), 2);
        assert_eq!(s.town_rooms.len(), 1);
        assert_eq!(s.town_rooms[0], sections::WldTownRoom { npc_id: 22, x: 6, y: 20 });
        assert_eq!(s.bestiary.kills, vec![("BlueSlime".into(), 3), ("Guide".into(), 1)]);
        assert_eq!(s.bestiary.sights, vec!["GreenSlime".to_string(), "Merchant".to_string()]);
        assert_eq!(s.bestiary.chats, vec!["Guide".to_string()]);
        assert_eq!(s.creative_powers.records.len(), 6);
        // The tile grid: the four wire colours, the liquids, the coatings.
        assert!(w.wires.get(16, 24, crate::wiring::WireColor::Red));
        assert!(w.wires.get(17, 24, crate::wiring::WireColor::Blue));
        assert!(w.wires.get(18, 24, crate::wiring::WireColor::Green));
        assert!(w.wires.get(19, 24, crate::wiring::WireColor::Yellow));
        assert_eq!(w.tile(28, 22).unwrap().liquid, 200);
        assert!(w.tile(28, 22).unwrap().flags & crate::tile::FLAG_LIQUID_LAVA != 0);
        assert!(w.tile(30, 22).unwrap().flags & crate::tile::FLAG_LIQUID_SHIMMER != 0);
        assert_eq!(w.tile(23, 23).unwrap().wall, 300); // the >255 wall
    }

    #[test]
    fn s1_j_3_the_modeled_sections_rewrite_byte_identical_to_the_csharp() {
        // The core S1-J-3 contract: the port reads the C#-written golden file
        // (the stale v326 1.4.5.8-era harness output, c3193) and re-writes
        // every section it models byte-for-byte. Sections 2..10 (tiles, chests,
        // signs, NPCs, tile entities, plates, town rooms, bestiary, creative
        // powers) and the footer are byte-identical, and so are the prologue's
        // pointer table and the header/flags block: 0 divergences after
        // D5-4/D5-6 closed the last unowned fields (the next test pins that).
        let loaded = golden_loaded();
        let bag = golden_bag(&loaded);
        let rewritten = to_bytes(&loaded.world, &bag, 1).expect("re-write");
        let f = section_bodies(GOLDEN_WLD);
        let r = section_bodies(&rewritten);
        // Sections 2..10 are byte-identical (the nine payload sections).
        for i in 2..11 {
            assert_eq!(f[i], r[i], "section {i} must re-write byte-identical to the C#");
        }
        // The footer (SaveFooter: bool true, name, WorldId) is byte-identical.
        let ffooter = &GOLDEN_WLD[SectionTable::open(GOLDEN_WLD).unwrap().pointers[10]..];
        let rfooter = &rewritten[SectionTable::open(&rewritten).unwrap().pointers[10]..];
        assert_eq!(ffooter, rfooter, "the footer must re-write byte-identical");
        // The prologue's framing (version, metadata, count, tile-count+bitmap)
        // matches; the version differs by design (the golden fixture is the
        // stale 1.4.5.8-era v326 harness output — `Generated/WorldFileSave.cs`
        // still hardcodes 326, c3193 — while the port writes 1.4.6.2's 329 at
        // `SaveFileFormatHeader:1191`), so it is masked along with the pointer
        // table's backfilled offsets before the framing compare.
        assert_eq!(&f[0][0..4], &326i32.to_le_bytes(), "golden fixture version");
        assert_eq!(&r[0][0..4], &FORMAT_VERSION.to_le_bytes(), "port version");
        let mut fp = f[0].to_vec();
        let mut rp = r[0].to_vec();
        fp[0..4].fill(0);
        rp[0..4].fill(0);
        fp[26..70].fill(0);
        rp[26..70].fill(0);
        assert_eq!(fp, rp, "the prologue framing + importance bitmap match");
    }

    #[test]
    fn s1_j_3_the_header_flags_divergences_are_exactly_the_unowned_fields() {
        // The header/flags block now re-writes byte-identical to the C# golden:
        // every field the port models is owned, so the field-by-field walk in
        // SaveWorldFlags order (below) must report ZERO divergences. The
        // tree-top variations (D5-4) and the world-gen manifest JSON (D5-6)
        // were the last unowned fields; W5-d-save-b persists both, so the two
        // former divergences are gone. The banner kill/claimable arrays were
        // already owned (`World.banner_kill_counts` / `World.banner_claimable`).
        // S1-J-3b closed CreationTime, spawnTileY, the seven ore tiers
        // (`World.creation_time`, the file-faithful spawn read,
        // `World.ore_tiers`), the saved-NPC flags (wizard/mech/angler/stylist/
        // taxCollector/golfer), the angler quest index, the cultist/Moon Lord/
        // Queen Slime kills, the four tower downeds/actives + the apocalypse
        // phase, and the party-girl/princess spawn unlocks. This pin is stronger
        // than the old two-entry divergence list: a future owned-field
        // regression fails loudly.
        let loaded = golden_loaded();
        let bag = golden_bag(&loaded);
        let rewritten = to_bytes(&loaded.world, &bag, 1).expect("re-write");
        let f = section_bodies(GOLDEN_WLD);
        let r = section_bodies(&rewritten);
        let mut fr = crate::binio::Reader::new(f[1]);
        let mut rr = crate::binio::Reader::new(r[1]);
        let mut diffs: Vec<String> = Vec::new();
        macro_rules! cmp {
            ($name:expr, $m:ident) => {{
                let fv = fr.$m();
                let rv = rr.$m();
                if fv != rv { diffs.push($name.to_string()); }
            }};
        }
        // world head — all owned, all identical.
        cmp!("name", cs_string); cmp!("seed", cs_string); cmp!("generatorVersion", u64);
        for _ in 0..16 { cmp!("guid", u8); }
        cmp!("worldId", i32);
        for n in ["left","right","top","bottom","maxTilesY","maxTilesX"] { cmp!(n, i32); }
        // flags
        cmp!("GameMode", i32);
        for n in ["drunk","getGood","tenth","dontStarve","notTheBees","remix","noTraps","zenith","skyblock"] { cmp!(n, boolean); }
        cmp!("CreationTime", u64); cmp!("LastPlayed", u64);
        cmp!("moonType", u8);
        for _ in 0..3 { cmp!("treeX", i32); }
        for _ in 0..4 { cmp!("treeStyle", i32); }
        for _ in 0..3 { cmp!("caveBackX", i32); }
        for _ in 0..4 { cmp!("caveBackStyle", i32); }
        cmp!("iceBackStyle", i32); cmp!("jungleBackStyle", i32); cmp!("hellBackStyle", i32);
        cmp!("spawnTileX", i32); cmp!("spawnTileY", i32);
        cmp!("worldSurface", f64); cmp!("rockLayer", f64); cmp!("time", f64);
        cmp!("dayTime", boolean); cmp!("moonPhase", i32); cmp!("bloodMoon", boolean); cmp!("eclipse", boolean);
        cmp!("dungeonX", i32); cmp!("dungeonY", i32); cmp!("crimson", boolean);
        for n in ["downedBoss1","downedBoss2","downedBoss3","downedQueenBee","downedMech1","downedMech2","downedMech3","downedMechAny","downedPlant","downedGolem","downedSlimeKing","savedGoblin","savedWizard","savedMech","downedGoblins","downedClown","downedFrost","downedPirates"] { cmp!(n, boolean); }
        cmp!("shadowOrbSmashed", boolean); cmp!("spawnMeteor", boolean); cmp!("shadowOrbCount", u8); cmp!("altarCount", i32);
        cmp!("hardMode", boolean); cmp!("afterPartyOfDoom", boolean);
        cmp!("invasionDelay", i32); cmp!("invasionSize", i32); cmp!("invasionType", i32); cmp!("invasionX", f64);
        cmp!("slimeRainTime", f64); cmp!("sundialCooldown", u8);
        cmp!("raining", boolean); cmp!("rainTime", i32); cmp!("maxRain", f32);
        cmp!("Cobalt", i32); cmp!("Mythril", i32); cmp!("Adamantite", i32);
        for n in ["treeBG1","corruptBG","jungleBG","snowBG","hallowBG","crimsonBG","desertBG","oceanBG"] { cmp!(n, u8); }
        cmp!("cloudBGActive", i32); cmp!("numClouds", i16); cmp!("windSpeedTarget", f32);
        let fa = fr.i32().unwrap(); let ra = rr.i32().unwrap();
        assert_eq!(fa, ra, "angler count");
        for i in 0..fa {
            let a = fr.cs_string().unwrap(); let b = rr.cs_string().unwrap();
            if a != b { diffs.push(format!("angler[{i}]")); }
        }
        cmp!("savedAngler", boolean); cmp!("anglerQuest", i32); cmp!("savedStylist", boolean);
        cmp!("savedTaxCollector", boolean); cmp!("savedGolfer", boolean);
        cmp!("invasionSizeStart", i32); cmp!("cultistDelay", i32);
        // BannerSystem.Save: the counts are owned too (the fixture's banner
        // state matches; D5-4/D5-6 closed the last divergences).
        let fkc = fr.i16().unwrap(); let rkc = rr.i16().unwrap();
        assert_eq!(fkc, rkc);
        for i in 0..fkc {
            let a = fr.i32().unwrap(); let b = rr.i32().unwrap();
            if a != b { diffs.push(format!("killCount[{i}]")); }
        }
        let fcc = fr.i16().unwrap(); let rcc = rr.i16().unwrap();
        assert_eq!(fcc, rcc);
        for i in 0..fcc {
            let a = fr.u16().unwrap(); let b = rr.u16().unwrap();
            if a != b { diffs.push(format!("claimable[{i}]")); }
        }
        cmp!("fastForwardDawn", boolean);
        for n in ["downedFishron","downedMartians","downedCultist","downedMoonlord","downedHalloweenKing","downedHalloweenTree","downedChristmasIceQueen","downedChristmasSantank","downedChristmasTree","downedTowerSolar","downedTowerVortex","downedTowerNebula","downedTowerStardust","TowerActiveSolar","TowerActiveVortex","TowerActiveNebula","TowerActiveStardust","LunarApocalypse"] { cmp!(n, boolean); }
        cmp!("partyManual", boolean); cmp!("partyGenuine", boolean); cmp!("partyCooldown", i32);
        let fp = fr.i32().unwrap(); let rp = rr.i32().unwrap();
        assert_eq!(fp, rp);
        for i in 0..fp {
            let a = fr.i32().unwrap(); let b = rr.i32().unwrap();
            if a != b { diffs.push(format!("celebrant[{i}]")); }
        }
        cmp!("sandstormHappening", boolean); cmp!("sandstormTimeLeft", i32); cmp!("sandstormSeverity", f32); cmp!("sandstormIntended", f32);
        cmp!("savedBartender", boolean); cmp!("DD2T1", boolean); cmp!("DD2T2", boolean); cmp!("DD2T3", boolean);
        for n in ["mushroomBG","underworldBG","treeBG2","treeBG3","treeBG4"] { cmp!(n, u8); }
        cmp!("combatBook", boolean);
        cmp!("lanternCooldown", i32); cmp!("lanternGenuine", boolean); cmp!("lanternManual", boolean); cmp!("lanternNextGenuine", boolean);
        let ft = fr.i32().unwrap(); let rt = rr.i32().unwrap();
        assert_eq!(ft, rt);
        for i in 0..ft {
            let a = fr.i32().unwrap(); let b = rr.i32().unwrap();
            if a != b { diffs.push(format!("treeTop[{i}]")); }
        }
        cmp!("forceHalloweenToday", boolean); cmp!("forceXMasToday", boolean);
        cmp!("Copper", i32); cmp!("Iron", i32); cmp!("Silver", i32); cmp!("Gold", i32);
        cmp!("boughtCat", boolean); cmp!("boughtDog", boolean); cmp!("boughtBunny", boolean);
        cmp!("downedEmpress", boolean); cmp!("downedQueenSlime", boolean); cmp!("downedDeerclops", boolean);
        for n in ["unlockedSlimeBlue","unlockedMerchant","unlockedDemo","unlockedPartyGirl","unlockedDyeTrader","unlockedTruffle","unlockedArmsDealer","unlockedNurse","unlockedPrincess"] { cmp!(n, boolean); }
        cmp!("combatBookTwo", boolean); cmp!("peddlersSatchel", boolean);
        for n in ["unlockedSlimeGreen","unlockedSlimeOld","unlockedSlimePurple","unlockedSlimeRainbow","unlockedSlimeRed","unlockedSlimeYellow","unlockedSlimeCopper"] { cmp!(n, boolean); }
        cmp!("fastForwardDusk", boolean); cmp!("moondialCooldown", u8);
        cmp!("forceHalloweenForever", boolean); cmp!("forceXMasForever", boolean);
        cmp!("vampireSeed", boolean); cmp!("infectedSeed", boolean);
        cmp!("meteorShowerCount", i32); cmp!("coinRain", i32);
        cmp!("teamBasedSpawns", boolean);
        let fe = fr.u8().unwrap(); let re = rr.u8().unwrap();
        assert_eq!(fe, re);
        for i in 0..fe {
            let a = (fr.i16().unwrap(), fr.i16().unwrap());
            let b = (rr.i16().unwrap(), rr.i16().unwrap());
            if a != b { diffs.push(format!("extraSpawn[{i}]")); }
        }
        cmp!("dualDungeons", boolean); cmp!("moreLightning", boolean); cmp!("noLightning", boolean);
        // The port writes v329 (`SaveFileFormatHeader:1191`), so its flags
        // block carries the `noSpidersSeed` byte between noLightningSeed and
        // the manifest (`SaveWorldFlags:1446`; read gated `>= 328` at
        // `LoadWorldFlags:2537`). The golden fixture is the stale v326 harness
        // output (`tools/WldFixtureHarness/Generated/WorldFileSave.cs` still
        // writes 326 and omits noSpidersSeed; `Program.cs:359`; c3193) and has
        // no such byte, so it is read on the rewritten side only.
        assert!(
            !rr.boolean().unwrap(),
            "noSpidersSeed is false for the golden world"
        );
        cmp!("manifest", cs_string);
        // Both walks consume their whole section.
        assert_eq!(fr.pos(), f[1].len());
        assert_eq!(rr.pos(), r[1].len());
        // The exact divergence set — now EMPTY: every field re-writes
        // byte-identical. The tree-top variations (D5-4) and the world-gen
        // manifest JSON (D5-6) are owned since W5-d-save-b, so the two former
        // divergences are gone. An empty set is a stronger pin than the old
        // two-entry list: any future owned-field regression fails loudly.
        assert!(
            diffs.is_empty(),
            "the header/flags block must re-write byte-identical; diverged: {diffs:?}"
        );
    }

    #[test]
    fn w4_c44_the_fixture_banner_treetop_manifest_state_matches_the_csharp_bodies() {
        // W4-c44: the fixture's four unowned fields are produced by the REAL
        // C# bodies, not shim setters — 50 `BannerSystem.AddNPCKillBy(102, 0)`
        // kills (BannerSystem.cs:231-278: NPCtoBanner(102)=1, the milestone
        // divisor KillsToBanner[BannerToItem(1)=1615]=50), the TreeTopsInfo
        // Save->Load round-trip (TreeTopsInfo.cs:42-63) and the real
        // WorldManifest.Serialize JSON. This test walks the fixture's flags
        // block in SaveWorldFlags order and pins those four payloads against
        // the port's own banner tables (tr_core::bestiary) and the C# shapes.
        let banner = crate::bestiary::npc_to_banner(102);
        assert_eq!(banner, 1, "NPCtoBanner(AnglerFish) — BannerSystem.cs:407-408");
        assert_eq!(crate::bestiary::banner_to_npc(banner), 102);
        let needed = crate::bestiary::kills_needed_for(102);
        assert_eq!(needed, 50, "the default KillsToBanner — ItemID.cs:1072");
        let f = section_bodies(GOLDEN_WLD);
        let mut r = crate::binio::Reader::new(f[1]);
        // world head (SaveWorldHeader)
        r.cs_string(); r.cs_string(); r.u64();
        for _ in 0..16 { r.u8(); }
        r.i32();
        for _ in 0..6 { r.i32(); }
        // flags up to BannerSystem.Save (WorldFile.cs:1255-1358)
        r.i32(); // GameMode
        for _ in 0..9 { r.boolean(); } // the secret-seed flags
        r.u64(); r.u64(); // CreationTime, LastPlayed
        r.u8(); // moonType
        for _ in 0..3 { r.i32(); } for _ in 0..4 { r.i32(); } // treeX/treeStyle
        for _ in 0..3 { r.i32(); } for _ in 0..4 { r.i32(); } // caveBackX/Style
        r.i32(); r.i32(); r.i32(); // ice/jungle/hell back styles
        r.i32(); r.i32(); // spawn
        r.f64(); r.f64(); r.f64(); // surface/rock/time
        r.boolean(); r.i32(); r.boolean(); r.boolean(); // dayTime/moonPhase/bloodMoon/eclipse
        r.i32(); r.i32(); r.boolean(); // dungeonX/Y, crimson
        for _ in 0..18 { r.boolean(); } // the downed/saved block
        r.boolean(); r.boolean(); r.u8(); r.i32(); // orbs/meteor/altars
        r.boolean(); r.boolean(); // hardMode, afterPartyOfDoom
        r.i32(); r.i32(); r.i32(); r.f64(); r.f64(); r.u8(); // invasion + sundial
        r.boolean(); r.i32(); r.f32(); // rain
        r.i32(); r.i32(); r.i32(); // the hardmode ore trio
        for _ in 0..8 { r.u8(); } // the BG styles
        r.i32(); r.i16(); r.f32(); // clouds/wind
        let anglers = r.i32().unwrap();
        for _ in 0..anglers { r.cs_string(); }
        r.boolean(); r.i32(); // savedAngler, anglerQuest
        r.boolean(); r.boolean(); r.boolean(); // stylist/taxCollector/golfer
        r.i32(); r.i32(); // invasionSizeStart, cultistDelay
        // BannerSystem.Save: killCount[293] then claimableBanners[293].
        // 50 kills of banner 1: the count is the kill tally, the claimable
        // is one per milestone (50 / needed == 1), every other banner zero.
        assert_eq!(r.i16().unwrap(), 293, "killCount.Length — BannerSystem.cs:174");
        for i in 0..293 {
            let expected = if i == banner { needed } else { 0 };
            assert_eq!(r.i32().unwrap(), expected, "killCount[{i}]");
        }
        assert_eq!(r.i16().unwrap(), 293, "claimableBanners.Length — :180");
        for i in 0..293 {
            // exactly `needed` kills -> one milestone -> one claimable banner
            let expected = if i == banner { 1u16 } else { 0 };
            assert_eq!(r.u16().unwrap(), expected, "claimable[{i}]");
        }
        // flags between the banners and TreeTops.Save (WorldFile.cs:1359-1401)
        r.boolean(); // fastForwardTimeToDawn
        for _ in 0..18 { r.boolean(); } // event bosses + towers + apocalypse
        r.boolean(); r.boolean(); r.i32(); // party manual/genuine/cooldown
        let celebrants = r.i32().unwrap();
        for _ in 0..celebrants { r.i32(); }
        r.boolean(); r.i32(); r.f32(); r.f32(); // sandstorm
        r.boolean(); // savedBartender
        r.boolean(); r.boolean(); r.boolean(); // DD2 tiers
        for _ in 0..5 { r.u8(); } // mushroom/underworld/treeBG2-4
        r.boolean(); // combatBook
        r.i32(); r.boolean(); r.boolean(); r.boolean(); // lantern night
        // TreeTopsInfo.Save: 13 variations, only area 0 set (the fixture's
        // Save->Load round-trip kept variation 2).
        assert_eq!(r.i32().unwrap(), 13, "_variations.Length — TreeTopsInfo.cs:44");
        for i in 0..13 {
            let expected = if i == 0 { 2 } else { 0 };
            assert_eq!(r.i32().unwrap(), expected, "treeTop[{i}]");
        }
        // the tail (WorldFile.cs:1403-1447)
        r.boolean(); r.boolean(); // forceHalloween/XMasToday
        r.i32(); r.i32(); r.i32(); r.i32(); // the classic ore quartet
        for _ in 0..3 { r.boolean(); } // bought pets
        for _ in 0..3 { r.boolean(); } // empress/queenSlime/deerclops
        for _ in 0..9 { r.boolean(); } // the town unlocks
        r.boolean(); r.boolean(); // combatBookTwo, peddlersSatchel
        for _ in 0..7 { r.boolean(); } // the slime unlocks
        r.boolean(); r.u8(); // fastForwardDusk, moondialCooldown
        r.boolean(); r.boolean(); // forceHalloween/XMasForever
        r.boolean(); r.boolean(); // vampire/infected seed
        r.i32(); r.i32(); // meteorShowerCount, coinRain
        r.boolean(); // teamBasedSpawns
        let spawns = r.u8().unwrap();
        for _ in 0..spawns { r.i16(); r.i16(); }
        r.boolean(); r.boolean(); r.boolean(); // dualDungeons/lightning seeds
        // WorldGen.Manifest.Serialize — the REAL Newtonsoft JSON of an empty
        // manifest (WorldManifest.cs:50-53; the null-field shape).
        assert_eq!(
            r.cs_string().unwrap(),
            "{\"GenPassResults\":[],\"Version\":null,\"GitSHA\":null,\"FinalHash\":null}",
            "the empty-manifest JSON"
        );
        assert_eq!(r.pos(), f[1].len(), "the walk consumes the whole flags section");
    }

    #[test]
    fn s1_j_3b_check_saved_ore_tiers_rederives_the_quartet_from_the_tiles() {
        // `WorldFile.cs:810-865`: any -1 quartet member triggers the tile
        // count; per pair the classic metal wins only on a STRICTLY greater
        // count (`num > num2`), a tie lands the alternate. All four pairs
        // re-derive together even when only one member was -1.
        let mut world = World::new("OreCheck".into(), 4, 8);
        world.ore_tiers = crate::ores::SavedOreTiers {
            copper: -1,
            iron: 6,
            silver: 9,
            gold: 8,
            cobalt: 107,
            mythril: 108,
            adamantite: 111,
        };
        // Two copper (7) vs one tin (166); one iron (6) vs one lead (167) —
        // the tie; no silver/gold tiles at all (0 vs 0 — also ties).
        for (x, y, kind) in [(0, 4, 7u16), (1, 4, 7), (2, 4, 166), (0, 5, 6), (1, 5, 167)] {
            let i = world.index(x, y);
            world.tiles[i].kind = kind;
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        // An INACTIVE copper tile does not count (`CountTileTypesInWorld`'s
        // `!tile.active()` continue, `WorldGen.cs:88489-88491`).
        let inactive = world.index(3, 4);
        world.tiles[inactive].kind = 7;
        check_saved_ore_tiers(&mut world);
        assert_eq!(world.ore_tiers.copper, 7, "2 > 1 keeps the classic");
        assert_eq!(world.ore_tiers.iron, 167, "the tie lands the alternate");
        assert_eq!(world.ore_tiers.silver, 168, "0 vs 0 lands the alternate");
        assert_eq!(world.ore_tiers.gold, 169);
        // The hardmode trio is untouched by the check.
        assert_eq!(world.ore_tiers.cobalt, 107);
        assert_eq!(world.ore_tiers.mythril, 108);
        assert_eq!(world.ore_tiers.adamantite, 111);
        // A fully-set quartet is a no-op (`:812-815`'s early return) even when
        // the tiles would say otherwise.
        world.ore_tiers.copper = 166;
        check_saved_ore_tiers(&mut world);
        assert_eq!(world.ore_tiers.copper, 166, "no -1: the check returns");
    }

    #[test]
    fn s1_j_3b_a_pre_216_wld_resets_and_rederives_the_ore_tiers() {
        // `LoadWorldFlags:2368-2381`: below 216 the quartet is not in the file
        // and resets to -1; the post-load `CheckSavedOreTiers`
        // (`WorldFile.cs:746`) then re-derives it from the tiles. The v150
        // synthetic fixture carries no ore tiles, so every pair ties and all
        // four alternates land. v150 carries seven sections (tile entities
        // exist from 116; pressure plates only from 170).
        let data = synthetic_file(150, &[2, 144], 160, 7);
        let world = parse(&data).expect("v150 loads");
        assert_eq!(world.ore_tiers.copper, 166);
        assert_eq!(world.ore_tiers.iron, 167);
        assert_eq!(world.ore_tiers.silver, 168);
        assert_eq!(world.ore_tiers.gold, 169);
        // The trio came from the file's zeros (the synthetic flags table).
        assert_eq!(world.ore_tiers.cobalt, 0);
        assert_eq!(world.ore_tiers.mythril, 0);
        assert_eq!(world.ore_tiers.adamantite, 0);
    }

    /// W4-g79: a synthetic file whose tile section is the caller's bytes —
    /// the `synthetic_file` shape with a hand-built tile payload (the
    /// Illuminant fixtures need paint-31 records the shared fixture lacks).
    fn synthetic_file_tiles(
        version: i32,
        importance: &[usize],
        count: usize,
        present: usize,
        tiles: &[u8],
    ) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend_from_slice(&version.to_le_bytes());
        if version >= 135 {
            file.extend(file_metadata());
        }
        file.extend_from_slice(&(present as i16).to_le_bytes());
        let ptr_at = file.len();
        file.extend_from_slice(&vec![0u8; 4 * present]);
        file.extend_from_slice(&(count as u16).to_le_bytes());
        file.extend(importance_bitmap(importance, count));
        let mut pointers = [0usize; 11];
        pointers[0] = file.len();
        file.extend(header_section(version));
        pointers[1] = file.len();
        file.extend_from_slice(tiles);
        pointers[2] = file.len();
        for (i, chunk) in empty_section_chunks(version, present)
            .into_iter()
            .enumerate()
        {
            file.extend(chunk);
            pointers[3 + i] = file.len();
        }
        for (i, p) in pointers.iter().take(present).enumerate() {
            file[ptr_at + 4 * i..ptr_at + 4 * i + 4].copy_from_slice(&(*p as i32).to_le_bytes());
        }
        file.push(1);
        file.extend(cs_string("TileFixture"));
        file.extend_from_slice(&3i32.to_le_bytes());
        file
    }

    #[test]
    fn w4_g79_pre_258_illuminant_paint_converts_to_the_glow_coatings() {
        // `WorldFile.cs:2841-2860` via `LoadWorld_LastMinuteFixes`
        // (`:1883-1886`, `version < 258`): tile paint 31 on an ACTIVE tile
        // becomes paint 0 + fullbrightBlock; wall paint 31 becomes 0 +
        // fullbrightWall with NO active gate. Records (the `tile_section`
        // encoding): col 0 = active stone painted 31, wall 5 painted 31
        // behind an active stone, wall 5 painted 31 on an empty cell, a
        // normal paint-9 wall; cols 1..7 air.
        let mut tiles = Vec::new();
        tiles.extend_from_slice(&[0x03, 0x01, 0x08, 1, 31]); // active stone, paint 31
        // Active stone painted 31 + wall 5 painted 31: b4 = 0x07 (b1 +
        // active + wall), b1 = 0x01, b2 = 0x18 (tile paint | wall paint);
        // payload order kind, tile paint, wall, wall paint
        // (`LoadWorldTiles:2578-2622`).
        tiles.extend_from_slice(&[0x07, 0x01, 0x18, 1, 31, 5, 31]);
        tiles.extend_from_slice(&[0x05, 0x01, 0x10, 5, 31]); // empty cell, wall paint 31
        tiles.extend_from_slice(&[0x05, 0x01, 0x10, 5, 9]); // wall paint 9 stays
        tiles.extend_from_slice(&[0x40, 0x01]); // air x2 (y 4..5)
        for _ in 1..8 {
            tiles.extend_from_slice(&[0x80, 5, 0]);
        }
        let data = synthetic_file_tiles(250, &[2, 144], 160, 11, &tiles);
        let world = parse(&data).expect("v250 loads");
        let t0 = world.tiles[world.index(0, 0)];
        assert_eq!(t0.paint(), 0, "tile.color(0)");
        assert!(t0.fullbright_block(), "tile.fullbrightBlock(true)");
        // The wall arm runs even when the cell's tile is active (`:2853`
        // has no `tile.active()` conjunct).
        assert_eq!(world.wall_paint(0, 1), 0);
        assert!(world.fullbright_wall(0, 1));
        assert!(world.tiles[world.index(0, 1)].active());
        // The empty cell's wall converts too.
        assert_eq!(world.wall_paint(0, 2), 0);
        assert!(world.fullbright_wall(0, 2));
        // A non-31 paint is untouched.
        assert_eq!(world.wall_paint(0, 3), 9);
        assert!(!world.fullbright_wall(0, 3));
    }

    #[test]
    fn w4_g79_the_conversion_keeps_the_other_coating_bits_and_skips_inactive_tiles() {
        // The direct body (`WorldFile.cs:2841-2860`): the tile arm's
        // `tile.active()` gate and the wall arm's bit-preserving writes.
        let mut world = World::new("Illuminant".into(), 4, 4);
        let i = world.index(0, 0);
        world.tiles[i].kind = 1;
        world.tiles[i].flags |= FLAG_ACTIVE;
        world.tiles[i].set_paint(31);
        // An INACTIVE tile keeps its paint 31 (the C# never writes it).
        let j = world.index(1, 0);
        world.tiles[j].set_paint(31);
        // Wall paint 31 with the Echo-wall bit already set: the conversion
        // clears only the 5 paint bits and adds 0x80.
        world.set_wall_paint(2, 0, 31);
        world.set_invisible_wall(2, 0, true);
        convert_illuminant_paint_to_new_field(&mut world);
        assert_eq!(world.tiles[i].paint(), 0);
        assert!(world.tiles[i].fullbright_block());
        assert_eq!(world.tiles[j].paint(), 31, "inactive: no conversion");
        assert!(!world.tiles[j].fullbright_block());
        assert_eq!(world.wall_paint(2, 0), 0);
        assert!(world.fullbright_wall(2, 0));
        assert!(world.invisible_wall(2, 0), "the Echo bit survives");
    }

    #[test]
    fn w4_g79_a_258_plus_file_does_not_convert_paint_31() {
        // The gate is `WorldFile._versionNumber < 258` (`:1883`): a modern
        // file's records load verbatim even if a foreign writer stored 31.
        let mut tiles = Vec::new();
        tiles.extend_from_slice(&[0x03, 0x01, 0x08, 1, 31]);
        tiles.extend_from_slice(&[0x05, 0x01, 0x10, 5, 31]);
        tiles.extend_from_slice(&[0x80, 3, 0]); // air x4 (y 2..5)
        for _ in 1..8 {
            tiles.extend_from_slice(&[0x80, 5, 0]);
        }
        let data = synthetic_file_tiles(VER, &[2, 144], 160, 11, &tiles);
        let world = parse(&data).expect("v326 loads");
        assert_eq!(world.tiles[world.index(0, 0)].paint(), 31);
        assert!(!world.tiles[world.index(0, 0)].fullbright_block());
        assert_eq!(world.wall_paint(0, 1), 31);
        assert!(!world.fullbright_wall(0, 1));
    }

    #[test]
    fn s1_j_3b_the_closed_header_fields_rewrite_byte_identical_to_the_fixture() {
        // The S1-J-3b contract slice: the fixture's world head plus the flags
        // block UP TO the first remaining unowned field (the banner kill
        // counts) re-writes byte-for-byte — CreationTime, spawnTileY and the
        // Cobalt/Mythril/Adamantite trio included. (The quartet after the tree
        // tops is pinned by the divergence walk above: Copper..Gold no longer
        // appear in its diff list.)
        let loaded = golden_loaded();
        let bag = golden_bag(&loaded);
        let rewritten = to_bytes(&loaded.world, &bag, 1).expect("re-write");
        let f = section_bodies(GOLDEN_WLD);
        let r = section_bodies(&rewritten);
        // The same field walk as the divergence test, stopping after
        // `_tempCultistDelay` — the last owned field before `BannerSystem.Save`.
        let mut fr = crate::binio::Reader::new(f[1]);
        let mut rr = crate::binio::Reader::new(r[1]);
        macro_rules! both {
            ($m:ident) => {{
                assert_eq!(fr.$m(), rr.$m());
            }};
        }
        both!(cs_string); both!(cs_string); both!(u64); // name, seed, genVer
        for _ in 0..16 { both!(u8); } // GUID
        for _ in 0..7 { both!(i32); } // worldId + bounds + dims
        both!(i32); // GameMode
        for _ in 0..9 { both!(boolean); } // flavour bools
        both!(u64); both!(u64); // CreationTime, LastPlayed
        both!(u8); // moonType
        for _ in 0..17 { both!(i32); } // tree/cave arrays + back styles
        both!(i32); both!(i32); // spawnTileX/Y
        both!(f64); both!(f64); both!(f64); // surface, rock, time
        both!(boolean); both!(i32); // dayTime, moonPhase
        for _ in 0..2 { both!(boolean); } // bloodMoon, eclipse
        both!(i32); both!(i32); both!(boolean); // dungeonX/Y, crimson
        for _ in 0..18 { both!(boolean); } // downed/saved flags
        both!(boolean); both!(boolean); both!(u8); both!(i32); // orbs..altars
        both!(boolean); both!(boolean); // hardMode, afterPartyOfDoom
        for _ in 0..3 { both!(i32); } // invasion delay/size/type
        both!(f64); both!(f64); both!(u8); // invasionX, slimeRain, sundial
        both!(boolean); both!(i32); both!(f32); // the rain triple
        for _ in 0..3 { both!(i32); } // the ore trio — now owned
        for _ in 0..8 { both!(u8); } // setBG 0..7
        both!(i32); both!(i16); both!(f32); // clouds + wind
        let n = fr.i32().unwrap();
        assert_eq!(n, rr.i32().unwrap());
        for _ in 0..n { both!(cs_string); } // angler list
        both!(boolean); both!(i32); // savedAngler, anglerQuest
        for _ in 0..3 { both!(boolean); } // savedStylist..savedGolfer
        both!(i32); both!(i32); // invasionSizeStart, _tempCultistDelay
        let cut = fr.pos();
        assert_eq!(cut, rr.pos());
        assert_eq!(
            &f[1][..cut],
            &r[1][..cut],
            "the header through the ore trio must re-write byte-identical"
        );
    }

    /// Locates the flags tail inside a synthetic file's pointer-1 section:
    /// the block ends the section, so the tail is its last `flags_tail(v)`
    /// bytes — independent of the world-head width.
    fn tail_offset_in_synthetic(data: &[u8], version: i32) -> usize {
        // The pointer table starts after the version i32 (+ the 20-byte
        // FileMetadata from v135) + the i16 section count; pointer 1 is the
        // second entry (`SaveFileFormatHeader:1189-1197`).
        let ptr_at = 4 + if version >= 135 { 20 } else { 0 } + 2;
        let ptr1 = i32::from_le_bytes(data[ptr_at + 4..ptr_at + 8].try_into().unwrap()) as usize;
        ptr1 - flags_tail(version).len()
    }

    /// The flags block's START inside a synthetic file: the tail offset minus
    /// the owned prefix (the tree/cave/back-style + spawn/layers/time block)
    /// minus the world head (name/seed/genVer/GUID/worldId/bounds). The head's
    /// width is version-gated exactly like `header_section`.
    fn flags_start_in_synthetic(data: &[u8], version: i32) -> usize {
        let world = World::new("x".into(), 8, 6);
        // The bytes between the world head and `_tempBloodMoon`: GameMode and
        // the seed bools (each gated), creation/last-played, and the moon-type
        // byte. `flags_tail_prefix` then covers treeX..moonPhase.
        let flavour = if version >= 209 {
            4 + [222, 227, 238, 239, 241, 249, 266, 267, 302]
                .iter()
                .filter(|&&v| version >= v)
                .count()
        } else if version >= 112 {
            1 + usize::from(version == 208)
        } else {
            0
        };
        let times = usize::from(version >= 141) * 8 + usize::from(version >= 284) * 8;
        let moon = 1;
        tail_offset_in_synthetic(data, version)
            - flags_tail_prefix(&world).len()
            - flavour
            - times
            - moon
    }

    #[test]
    fn s1_j_3b_the_newly_owned_flags_land_at_their_csharp_byte_offsets() {
        // The byte-layout contract for the S1-J-3b close set: patch each
        // newly-owned flag into the independent `flags_tail` table at its C#
        // offset (`SaveWorldFlags:1311-1423`), then the reader must land every
        // value in its World field. The offsets are the running sum of the
        // field widths — the same ones `expected_flags_block` pins for the
        // writer, here checked against the reader.
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        let patch = |data: &mut Vec<u8>, off: usize, v: u8| data[tail_at + off] = v;
        // W4-g69: WorldGen.crimson at tail 10 (`LoadWorldFlags:2106`).
        patch(&mut data, 10, 1);
        patch(&mut data, 23, 1); // savedWizard (`:1311`)
        patch(&mut data, 24, 1); // savedMech (`:1312`)
        patch(&mut data, 110, 1); // savedAngler (`:1351`)
        data[tail_at + 111..tail_at + 115].copy_from_slice(&17i32.to_le_bytes()); // anglerQuest (`:1352`)
        patch(&mut data, 115, 1); // savedStylist (`:1353`)
        patch(&mut data, 116, 1); // savedTaxCollector (`:1354`)
        patch(&mut data, 117, 1); // savedGolfer (`:1355`)
        patch(&mut data, 1891, 1); // downedAncientCultist (`:1362`)
        patch(&mut data, 1892, 1); // downedMoonlord (`:1363`)
        for off in 1898..=1901 {
            patch(&mut data, off, 1); // downedTower{Solar,Vortex,Nebula,Stardust} (`:1369-1372`)
        }
        for off in 1902..=1905 {
            patch(&mut data, off, 1); // TowerActive{Solar,Vortex,Nebula,Stardust} (`:1373-1376`)
        }
        patch(&mut data, 1906, 1); // LunarApocalypseIsUp (`:1377`)
        patch(&mut data, 2024, 1); // downedEmpressOfLight (`:1412`, W4-d125)
        patch(&mut data, 2025, 1); // downedQueenSlime (`:1413`)
        patch(&mut data, 2030, 1); // unlockedPartyGirlSpawn (`:1418`)
        patch(&mut data, 2035, 1); // unlockedPrincessSpawn (`:1423`)
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.crimson, "WorldGen.crimson at tail 10");
        assert!(w.saved_wizard, "savedWizard at tail 23");
        assert!(w.saved_mech, "savedMech at tail 24");
        assert!(w.saved_angler, "savedAngler at tail 110");
        assert_eq!(w.angler_quest, 17, "anglerQuest at tail 111 (i32)");
        assert!(w.saved_stylist, "savedStylist at tail 115");
        assert!(w.saved_tax_collector, "savedTaxCollector at tail 116");
        assert!(w.saved_golfer, "savedGolfer at tail 117");
        assert!(w.downed_ancient_cultist, "downedAncientCultist at tail 1891");
        assert!(w.downed_moon_lord, "downedMoonlord at tail 1892");
        assert!(w.downed_tower_solar && w.downed_tower_vortex);
        assert!(w.downed_tower_nebula && w.downed_tower_stardust);
        assert!(w.tower_active_solar && w.tower_active_vortex);
        assert!(w.tower_active_nebula && w.tower_active_stardust);
        assert!(w.lunar_apocalypse_is_up, "LunarApocalypseIsUp at tail 1906");
        assert!(w.downed_empress_of_light, "downedEmpressOfLight at tail 2024");
        assert!(w.downed_queen_slime, "downedQueenSlime at tail 2025");
        assert!(w.unlocked_party_girl, "unlockedPartyGirlSpawn at tail 2030");
        assert!(w.unlocked_princess, "unlockedPrincessSpawn at tail 2035");
        // a15-tw03-3: the C# field is a plain `int` (`WorldFile.cs:2192`), so
        // a value above 255 must survive; the old `u8` reader truncated it.
        let mut wide = data.clone();
        wide[tail_at + 111..tail_at + 115].copy_from_slice(&300i32.to_le_bytes());
        let ww = parse(&wide).expect("the 300 patch parses");
        assert_eq!(ww.angler_quest, 300, "anglerQuest crosses the u8 boundary");
        // The writer's own block carries the same values at the same offsets
        // (`expected_flags_block` is the independent table): the owned-world
        // sweep round-trips through the whole block, not just the fields.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let want = expected_flags_block(&world);
        // The block ends pointer 1's section; anchor from its end so the
        // world-head width (name/seed text lengths) does not matter.
        let flags_at = ptr1 - want.len();
        assert_eq!(
            &buf[flags_at..ptr1],
            &want[..],
            "the owned flags block matches the C# table byte for byte"
        );
    }

    #[test]
    fn w4_d124_the_dd2_tier_flags_land_at_their_csharp_byte_offsets() {
        // `DD2Event.Load` (`DD2Event.cs:159-171`): savedBartender first
        // (`:167`, owned — `world.saved_bartender`, `flags.rs:668`), then
        // DownedInvasionT1/T2/T3 (`:168-170`). The reader must land each tier
        // byte in its World
        // field at tail 1931/1932/1933 — the writer's offsets pinned by
        // `expected_flags_block` (the owned-world sweep above).
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 1931] = 1; // DownedInvasionT1 (`:168`)
        data[tail_at + 1933] = 1; // DownedInvasionT3 (`:170`)
        let w = parse(&data).expect("the DD2 fixture parses");
        assert!(w.dd2_downed_t1, "DownedInvasionT1 at tail 1931");
        assert!(!w.dd2_downed_t2, "T2 untouched at tail 1932");
        assert!(w.dd2_downed_t3, "DownedInvasionT3 at tail 1933");
        // The savedBartender byte at 1930 is stored into `world.saved_bartender`.
        data[tail_at + 1930] = 1; // savedBartender (`:167`, stored, `flags.rs:668`)
        let w = parse(&data).expect("the bartender byte parses");
        assert!(w.saved_bartender, "savedBartender at tail 1930");
        assert!(w.dd2_downed_t1 && w.dd2_downed_t3, "the skip keeps alignment");
        // The minimum gate version: at v178 the DD2 quartet ENDS the tail
        // (`flags_tail`'s >194+ gates are all absent) — the reader's last
        // four bytes are savedBartender + the three tiers. v178 carries the
        // eight pointers its gates dereference (tile entities `>= 116`, the
        // pressure plates `>= 170`; `WorldFile.cs:1822-1848`).
        let mut data = synthetic_file(178, &[2, 144], 160, 8);
        let tail_at = tail_offset_in_synthetic(&data, 178);
        let end = tail_at + flags_tail(178).len();
        data[end - 3] = 1; // DownedInvasionT1
        data[end - 1] = 1; // DownedInvasionT3
        let w = parse(&data).expect("v178 loads");
        assert!(w.dd2_downed_t1, "the v178 gate reads T1");
        assert!(!w.dd2_downed_t2, "T2 stays false");
        assert!(w.dd2_downed_t3, "the v178 gate reads T3");
        // Below 178 nothing is read (`DD2Event.cs:160-165` clears the tiers
        // via `ResetProgressEntirely`; the World defaults are already false).
        // v177 carries the EIGHT pointers its gates dereference: tile
        // entities `>= 116` (`positions[6]`) and the weighted pressure plates
        // `>= 170` (`positions[7]`, `WorldFile.cs:1841-1848`) — a seven-entry
        // table would throw IndexOutOfRange in the C# just like here.
        let w = parse(&synthetic_file(177, &[2, 144], 160, 8)).expect("v177 loads");
        assert!(
            !w.dd2_downed_t1 && !w.dd2_downed_t2 && !w.dd2_downed_t3,
            "below 178 the tiers stay at their fresh-world defaults"
        );
    }

    #[test]
    fn s1_j_3b_active_towers_restore_their_shields_on_load() {
        // `LoadWorldFlags:2261-2276`: an active tower comes back at
        // `ShieldStrengthTowerMax` (`NPC.cs:6826-6837` — the normal power,
        // halved once the Moon Lord is downed). The `.wld` does not serialize
        // the shield strengths, so the restore is the only source.
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        // Solar + nebula active, vortex + stardust downed but inactive; the
        // Moon Lord still up -> the full normal power (100, the World default).
        data[tail_at + 1902] = 1; // TowerActiveSolar
        data[tail_at + 1904] = 1; // TowerActiveNebula
        data[tail_at + 1899] = 1; // downedTowerVortex (inactive)
        data[tail_at + 1901] = 1; // downedTowerStardust (inactive)
        let w = parse(&data).expect("the tower fixture parses");
        assert_eq!(w.tower_shield_solar, 100, "active solar: full shield");
        assert_eq!(w.tower_shield_nebula, 100, "active nebula: full shield");
        assert_eq!(w.tower_shield_vortex, 0, "inactive vortex keeps 0");
        assert_eq!(w.tower_shield_stardust, 0, "inactive stardust keeps 0");
        // With the Moon Lord downed the max halves (100 / 2 = 50).
        data[tail_at + 1892] = 1; // downedMoonlord
        let w = parse(&data).expect("the post-Moon-Lord fixture parses");
        assert!(w.downed_moon_lord);
        assert_eq!(w.tower_shield_solar, 50, "the halved max");
        assert_eq!(w.tower_shield_nebula, 50, "the halved max");
    }

    #[test]
    fn s1_j_3b_the_saved_npc_and_unlock_gates_follow_the_csharp() {
        // The C# read gates (`LoadWorldFlags`): savedAngler @99 (`:2187`),
        // anglerQuest @101 (`:2192`), savedStylist @104 (`:2197`),
        // savedTaxCollector @129 (`:2200`), savedGolfer @201 (`:2204`),
        // downedQueenSlime @223 (`:2396-2397`), the eight unlocks @251 (`:2422-2429`).
        // Below a gate the field keeps its fresh-world default.
        // v98: the block ends at the angler-list count (`flags_tail` < 99).
        let w = parse(&synthetic_file(98, &[2, 144], 160, 6)).expect("v98 loads");
        assert!(!w.saved_angler, "below 99: savedAngler stays false");
        // v100: savedAngler lands, the quest index does not exist yet. The
        // pre-118 tail lacks the slimeKing byte, afterPartyOfDoom, the slime
        // rain double and the sundial byte (11 bytes), so savedAngler sits at
        // 110 - 11 = 99.
        let mut data = synthetic_file(100, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 100);
        data[tail_at + 99] = 1; // savedAngler
        let w = parse(&data).expect("v100 loads");
        assert!(w.saved_angler, "savedAngler reads from 99");
        assert_eq!(w.angler_quest, 0, "below 101: the quest index stays 0");
        // v102: the quest index lands (i32), the stylist does not exist yet.
        let mut data = synthetic_file(102, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 102);
        data[tail_at + 99] = 1; // savedAngler
        data[tail_at + 100..tail_at + 104].copy_from_slice(&23i32.to_le_bytes());
        let w = parse(&data).expect("v102 loads");
        assert!(w.saved_angler);
        assert_eq!(w.angler_quest, 23, "anglerQuest reads from 101");
        assert!(!w.saved_stylist, "below 104: savedStylist stays false");
        // v104: the stylist lands; the tax collector needs 129.
        let mut data = synthetic_file(104, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 104);
        data[tail_at + 104] = 1; // savedStylist
        let w = parse(&data).expect("v104 loads");
        assert!(w.saved_stylist, "savedStylist reads from 104");
        assert!(!w.saved_tax_collector, "below 129: stays false");
        // v250: the slime-blue byte exists (250) but the eight unlocks need
        // 251 — the party girl/princess stay false. Eleven pointers: bestiary
        // (210) and creative powers (220) both exist by now.
        let w = parse(&synthetic_file(250, &[2, 144], 160, 11)).expect("v250 loads");
        assert!(!w.unlocked_party_girl, "below 251: the unlocks stay false");
        assert!(!w.unlocked_princess);
        // v251: the unlock block lands — party girl (3rd) and princess (8th).
        let mut data = synthetic_file(251, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 251);
        // The v251 tail lacks the 257 afterPartyOfDoom byte and the 289
        // claimable array (2 + 586) relative to v326 — 589 bytes before the
        // unlocks: partyGirl@2030-589=1441, princess@2035-589=1446.
        data[tail_at + 1441] = 1; // unlockedPartyGirlSpawn
        data[tail_at + 1446] = 1; // unlockedPrincessSpawn
        let w = parse(&data).expect("v251 loads");
        assert!(w.unlocked_party_girl, "unlockedPartyGirlSpawn reads from 251");
        assert!(w.unlocked_princess, "unlockedPrincessSpawn reads from 251");
    }

    /// Gate V3 (S1-P-i35) — the two newly-owned flag bytes follow their C#
    /// version gates (`WorldFile.LoadWorldFlags`): `combatBookWasUsed` reads
    /// from v204 (`:2339-2342`), `unlockedSlimeRedSpawn` from v261 (`:2458-2467`).
    /// Below a gate the field keeps its fresh-world false; at/above it the
    /// byte lands. Offsets derive from `flags_tail(version)`'s own width, so
    /// the check is independent of the v326 layout.
    #[test]
    fn gate_v3_i35_the_combat_book_and_red_slime_flags_follow_their_version_gates() {
        // v203: the combat book byte does not exist yet.
        let w = parse(&synthetic_file(203, &[2, 144], 160, 9)).expect("v203 loads");
        assert!(!w.combat_book_was_used, "below 204: combatBookWasUsed stays false");
        // v204: it lands. The book is the LAST byte of the v204 tail (the
        // lantern snapshot needs 207, tree tops 211).
        let mut data = synthetic_file(204, &[2, 144], 160, 9);
        let tail_at = tail_offset_in_synthetic(&data, 204);
        let book_at = flags_tail(204).len() - 1;
        data[tail_at + book_at] = 1;
        let w = parse(&data).expect("v204 loads");
        assert!(w.combat_book_was_used, "combatBookWasUsed reads from 204");
        assert!(!w.unlocked_slime_red_spawn, "below 261: the red slime stays false");
        // v260: the slime block does not exist yet (the satchel byte is last).
        let mut data = synthetic_file(260, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 260);
        data[tail_at + flags_tail(260).len() - 1] = 1; // peddlersSatchelWasUsed (W4-a6: owned)
        let w = parse(&data).expect("v260 loads");
        assert!(!w.unlocked_slime_red_spawn, "below 261: red slime stays false");
        assert!(w.peddlers_satchel_was_used, "peddlersSatchelWasUsed reads from 260 (W4-a6)");
        let w = parse(&synthetic_file(259, &[2, 144], 160, 11)).expect("v259 loads");
        assert!(!w.peddlers_satchel_was_used, "below 260: the satchel stays false");
        // W4-a6: the bought-pet trio reads from v217 (WorldFile.cs:2382-
        // 2393) — the LAST three tail bytes at 217 (the post-1.4 bosses
        // need 223). Below the gate they stay false.
        let w = parse(&synthetic_file(216, &[2, 144], 160, 10)).expect("v216 loads");
        assert!(!w.bought_cat, "below 217: boughtCat stays false");
        let mut data = synthetic_file(217, &[2, 144], 160, 10);
        let tail_at = tail_offset_in_synthetic(&data, 217);
        let end = flags_tail(217).len();
        data[tail_at + end - 3] = 1; // boughtCat
        data[tail_at + end - 2] = 1; // boughtDog
        data[tail_at + end - 1] = 1; // boughtBunny
        let w = parse(&data).expect("v217 loads");
        assert!(w.bought_cat, "boughtCat reads from 217");
        assert!(w.bought_dog, "boughtDog reads from 217");
        assert!(w.bought_bunny, "boughtBunny reads from 217");
        // W4-a6: combatBookVolumeTwoWasUsed reads from v259 — below the gate
        // it stays false; at 259 it is the LAST tail byte (the satchel needs
        // 260, the slime run 261). Build a fresh v260 file for the satchel
        // check (the v217 `data` above is not a v260 layout).
        let w = parse(&synthetic_file(258, &[2, 144], 160, 11)).expect("v258 loads");
        assert!(!w.combat_book_volume_two_was_used, "below 259: book2 stays false");
        let mut data260 = synthetic_file(260, &[2, 144], 160, 11);
        let tail_at260 = tail_offset_in_synthetic(&data260, 260);
        data260[tail_at260 + flags_tail(260).len() - 1] = 1; // peddlersSatchelWasUsed
        let w = parse(&data260).expect("v260 loads");
        assert!(!w.unlocked_slime_red_spawn, "below 261: red slime stays false");
        // W4-g90 lane 7: the satchel byte now LANDS (v260, `:2450`); the
        // book-two byte ahead of it stays 0.
        assert!(w.peddlers_satchel_was_used, "peddlersSatchelWasUsed reads from 260");
        assert!(!w.combat_book_volume_two_was_used, "the book-two byte stays 0");
        // v258: the book-two byte does not exist yet (the princess byte is
        // last) — below 259 the flag stays false.
        let w = parse(&synthetic_file(258, &[2, 144], 160, 11)).expect("v258 loads");
        assert!(!w.combat_book_volume_two_was_used, "below 259: book two stays false");
        // v259: it lands — the LAST byte of the v259 tail.
        let mut data = synthetic_file(259, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 259);
        data[tail_at + flags_tail(259).len() - 1] = 1; // combatBookVolumeTwoWasUsed
        let w = parse(&data).expect("v259 loads");
        assert!(w.combat_book_volume_two_was_used, "combatBookVolumeTwoWasUsed reads from 259");
        assert!(!w.peddlers_satchel_was_used, "below 260: the satchel stays false");
        // v261: green/old/purple(3) rainbow(1) red(1) yellow/copper(2) — the
        // red byte sits 3 from the tail end (2 skip + 1 red).
        let mut data = synthetic_file(261, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 261);
        let red_at = flags_tail(261).len() - 3;
        data[tail_at + red_at] = 1;
        let w = parse(&data).expect("v261 loads");
        assert!(w.unlocked_slime_red_spawn, "unlockedSlimeRedSpawn reads from 261");
        assert!(!w.unlocked_slime_rainbow_spawn, "the rainbow byte before it stays 0");
        // W4-g15 lane 5: the copper byte is LAST in the v261 slime block
        // (green/old/purple(3) rainbow(1) red(1) yellow(1) copper(1)).
        // W4-g51 id-140: the old byte (2nd of the 7) and the copper byte
        // (last) read from the same v261 block.
        let mut data = synthetic_file(261, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 261);
        let old_at = flags_tail(261).len() - 6; // green, OLD, purple, rainbow, red, yellow, copper
        data[tail_at + old_at] = 1;
        let w = parse(&data).expect("v261 loads");
        assert!(w.unlocked_slime_old_spawn, "unlockedSlimeOldSpawn reads from 261");
        assert!(!w.unlocked_slime_copper_spawn, "the copper byte stays 0");
        let mut data = synthetic_file(261, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 261);
        let copper_at = flags_tail(261).len() - 1;
        data[tail_at + copper_at] = 1;
        let w = parse(&data).expect("v261 loads (copper)");
        assert!(w.unlocked_slime_copper_spawn, "unlockedSlimeCopperSpawn reads from 261");
        assert!(!w.unlocked_slime_red_spawn, "the red byte before it stays 0");
        let w = parse(&data).expect("v261 loads");
        assert!(w.unlocked_slime_copper_spawn, "unlockedSlimeCopperSpawn reads from 261");
        assert!(!w.unlocked_slime_old_spawn, "the old byte stays 0");
        // W4-f43b: the seven-flag widening — green leads the v261 run (7 from
        // the tail end), copper closes it (the LAST byte); the blue byte
        // reads from its own v250 gate (the LAST tail byte at 250).
        let end = flags_tail(261).len();
        data[tail_at + end - 7] = 1; // unlockedSlimeGreenSpawn
        data[tail_at + end - 1] = 1; // unlockedSlimeCopperSpawn
        let w = parse(&data).expect("v261 loads (green/copper)");
        assert!(w.unlocked_slime_green_spawn, "green reads from 261 (W4-f43b)");
        assert!(w.unlocked_slime_copper_spawn, "copper reads from 261 (W4-f43b)");
        assert!(!w.unlocked_slime_old_spawn, "the untouched bytes stay 0");
        // v249/v250 carry all eleven pointers (the creative-powers section is
        // `>= 220`, `WorldFile.cs:1869-1876`).
        let w = parse(&synthetic_file(249, &[2, 144], 160, 11)).expect("v249 loads");
        assert!(!w.unlocked_slime_blue_spawn, "below 250: blue stays false");
        let mut data = synthetic_file(250, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 250);
        data[tail_at + flags_tail(250).len() - 1] = 1; // unlockedSlimeBlueSpawn
        let w = parse(&data).expect("v250 loads");
        assert!(w.unlocked_slime_blue_spawn, "blue reads from 250 (W4-f43b)");
        // v329 (the writer's version): both round-trip at their pinned tail
        // offsets — the DW-2.2 owned-fields sweep covers the values; here the
        // raw bytes prove the offsets (book@1939, red@2042). The owned world
        // carries a 2-slot celebrant list, so every field past the party
        // block shifts by `d = 8`; anchor from the block START.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let block = expected_flags_block(&world);
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        // Every field below sits past the party block, so add the `d` shift.
        assert_eq!(buf[tail_at + 1939 + d], 1, "combatBookWasUsed at tail 1939+d");
        assert_eq!(buf[tail_at + 2036 + d], 1, "combatBookVolumeTwoWasUsed at tail 2036+d");
        assert_eq!(buf[tail_at + 2037 + d], 1, "peddlersSatchelWasUsed at tail 2037+d");
        assert_eq!(buf[tail_at + 2021 + d], 1, "boughtCat at tail 2021+d");
        assert_eq!(buf[tail_at + 2022 + d], 1, "boughtDog at tail 2022+d");
        assert_eq!(buf[tail_at + 2023 + d], 1, "boughtBunny at tail 2023+d");
        // W4-f43b: the seven slime bytes at their pinned offsets. The owned
        // world's run alternates (green/old/purple/rainbow/red/yellow/copper =
        // 1,0,1,0,1,0,1), so the whole run is asserted — an adjacent swap
        // inside it cannot pass.
        assert_eq!(buf[tail_at + 2027 + d], 1, "unlockedSlimeBlueSpawn at tail 2027+d");
        assert_eq!(
            &buf[tail_at + 2038 + d..tail_at + 2045 + d],
            &[1u8, 0, 1, 0, 1, 0, 1][..],
            "unlockedSlimeGreen..Copper at tail 2038..2044+d"
        );
    }

    /// W4-f45 — the downed-flag census lands at its C# byte offsets and
    /// follows the C# read gates. downedClown is ungated (`:2125`), the five
    /// seasonal bosses read from 131 (`:2243-2247`), downedEmpressOfLight
    /// from 223 (`:2396`).
    #[test]
    fn w4_f45_the_downed_census_lands_at_the_csharp_offsets_and_gates() {
        // v326: patch each census byte into the independent `flags_tail`
        // table and read it back through the real reader.
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 26] = 1; // downedClown (`:1314`)
        for off in 1893..=1897 {
            data[tail_at + off] = 1; // the five seasonal bosses (`:1364-1368`)
        }
        data[tail_at + 2024] = 1; // downedEmpressOfLight (`:1412`)
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.downed_clown, "downedClown at tail 26");
        assert!(w.downed_halloween_king, "downedHalloweenKing at tail 1893");
        assert!(w.downed_halloween_tree, "downedHalloweenTree at tail 1894");
        assert!(w.downed_christmas_ice_queen, "downedChristmasIceQueen at tail 1895");
        assert!(w.downed_christmas_santank, "downedChristmasSantank at tail 1896");
        assert!(w.downed_christmas_tree, "downedChristmasTree at tail 1897");
        assert!(w.downed_empress_of_light, "downedEmpressOfLight at tail 2024");
        assert!(!w.downed_queen_slime, "the queen slime byte after it stays 0");
        // The writer's own block carries the same values at the same offsets.
        // The owned world's 2-slot celebrant list shifts every field past the
        // party block by `d = 8`; anchor from the block START.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let block = expected_flags_block(&world);
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        assert_eq!(buf[tail_at + 26], 1, "downedClown at tail 26");
        for off in 1893..=1897 {
            assert_eq!(buf[tail_at + off], 1, "seasonal boss at tail {off}");
        }
        assert_eq!(buf[tail_at + 2024 + d], 1, "downedEmpressOfLight at tail 2024+d");
        // v130: the seasonal block does not exist yet — at v130 `LoadWorldFlags`
        // returns right after the dawn byte (`if (version < 131) return;`,
        // WorldFile.cs:2235-2237); the downedFishron..downedChristmasTree block
        // starts only at >= 131 (:2239). All five stay false. downedClown is
        // ungated and reads on every version.
        let mut data = synthetic_file(130, &[2, 144], 160, 7);
        let tail_at = tail_offset_in_synthetic(&data, 130);
        data[tail_at + 26] = 1; // downedClown — ungated
        let w = parse(&data).expect("v130 loads");
        assert!(w.downed_clown, "downedClown reads on every version");
        assert!(!w.downed_halloween_king, "below 131: the seasonal five stay false");
        assert!(!w.downed_christmas_tree);
        // v222: the empress byte does not exist yet (the 223 pair is absent).
        let w = parse(&synthetic_file(222, &[2, 144], 160, 11)).expect("v222 loads");
        assert!(!w.downed_empress_of_light, "below 223: the empress stays false");
        assert!(!w.downed_queen_slime);
        // v223: the pair lands — the empress is the FIRST byte of the pair.
        let mut data = synthetic_file(223, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 223);
        // The v223 tail ends at the empress/queenSlime pair (deerclops needs
        // 240): the empress is 2 from the end.
        let empress_at = flags_tail(223).len() - 2;
        data[tail_at + empress_at] = 1;
        let w = parse(&data).expect("v223 loads");
        assert!(w.downed_empress_of_light, "downedEmpressOfLight reads from 223");
        assert!(!w.downed_queen_slime, "the queen slime byte after it stays 0");
    }

    /// W4-f45 — the eight secret-seed bytes are the `InitializeSecretSeeds`
    /// mirrors of `World.micro_seeds` (`WorldGen.cs:536-574`): each byte
    /// lands its bit at its C# tail offset and follows its read gate
    /// (`LoadWorldFlags:2488-2537`).
    #[test]
    fn w4_f45_the_secret_seed_bytes_mirror_the_micro_seed_bits() {
        use crate::seeds::MicroSeedFlags as MS;
        // v326: patch each of the eight bytes and read the bits back.
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        for off in [2047, 2048, 2049, 2050, 2059, 2061, 2062, 2063] {
            data[tail_at + off] = 1;
        }
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.micro_seeds.contains(MS::ENDLESS_HALLOWEEN), "forceHalloweenForever@2047");
        assert!(w.micro_seeds.contains(MS::ENDLESS_CHRISTMAS), "forceXMasForever@2048");
        assert!(w.micro_seeds.contains(MS::VAMPIRISM), "vampireSeed@2049");
        assert!(w.micro_seeds.contains(MS::WORLD_IS_INFECTED), "infectedSeed@2050");
        assert!(w.micro_seeds.contains(MS::TEAM_BASED_SPAWNS), "teamBasedSpawnsSeed@2059");
        assert!(w.micro_seeds.contains(MS::DUAL_DUNGEONS), "dualDungeonsSeed@2061");
        assert!(w.micro_seeds.contains(MS::MORE_LIGHTNING), "moreLightningSeed@2062");
        assert!(w.micro_seeds.contains(MS::NO_LIGHTNING), "noLightningSeed@2063");
        // The writer's own block carries the same eight bytes. The owned
        // world's 2-slot celebrant list shifts them by `d = 8`; anchor from
        // the block START.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let block = expected_flags_block(&world);
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        let s = 4 * world.extra_spawn_points.len();
        for off in [2047, 2048, 2049, 2050, 2059, 2061, 2062, 2063] {
            // Bases at/after 2061 follow the inserted spawn list, so they shift
            // by `d + s`; the earlier seed bytes only by `d`.
            let shift = d + if off >= 2061 { s } else { 0 };
            // The owned world carries only four of the eight seeds (the
            // alternating pattern that pins adjacent offsets), so the byte is
            // the independent table's value, not a blanket 1.
            assert_eq!(
                buf[tail_at + off + shift],
                block[prefix_len + off + shift],
                "seed byte at tail {off}"
            );
        }
        // v286: none of the eight exists yet — the moondial pair ends the tail.
        let w = parse(&synthetic_file(286, &[2, 144], 160, 11)).expect("v286 loads");
        assert_eq!(w.micro_seeds.sum(), 0, "below 287: no seed bytes");
        // v287: only the two forced-season bytes exist (the tail's last two).
        let mut data = synthetic_file(287, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 287);
        let n = flags_tail(287).len();
        data[tail_at + n - 2] = 1; // forceHalloweenForever
        data[tail_at + n - 1] = 1; // forceXMasForever
        let w = parse(&data).expect("v287 loads");
        assert!(w.micro_seeds.contains(MS::ENDLESS_HALLOWEEN), "reads from 287");
        assert!(w.micro_seeds.contains(MS::ENDLESS_CHRISTMAS));
        assert!(!w.micro_seeds.contains(MS::VAMPIRISM), "below 288");
        // v288: the vampire byte lands (the tail's last byte).
        let mut data = synthetic_file(288, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 288);
        data[tail_at + flags_tail(288).len() - 1] = 1;
        let w = parse(&data).expect("v288 loads");
        assert!(w.micro_seeds.contains(MS::VAMPIRISM), "reads from 288");
        assert!(!w.micro_seeds.contains(MS::WORLD_IS_INFECTED), "below 296");
        // v296: the infected byte lands; the meteor/coin pair (gate 291)
        // follows it in the tail, so infected sits 9 from the end.
        let mut data = synthetic_file(296, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 296);
        data[tail_at + flags_tail(296).len() - 9] = 1;
        let w = parse(&data).expect("v296 loads");
        assert!(w.micro_seeds.contains(MS::WORLD_IS_INFECTED), "reads from 296");
        assert!(!w.micro_seeds.contains(MS::TEAM_BASED_SPAWNS), "below 297");
        // v297: teamBased + the extra-spawn count byte (the tail's last two).
        let mut data = synthetic_file(297, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 297);
        let n = flags_tail(297).len();
        data[tail_at + n - 2] = 1; // teamBasedSpawnsSeed
        let w = parse(&data).expect("v297 loads");
        assert!(w.micro_seeds.contains(MS::TEAM_BASED_SPAWNS), "reads from 297");
        assert!(!w.micro_seeds.contains(MS::DUAL_DUNGEONS), "below 304");
        // v304: the dual-dungeons byte is last before the legacy u32 + the
        // manifest (both present from 299; the u32 only through 312).
        let mut data = synthetic_file(304, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 304);
        data[tail_at + flags_tail(304).len() - 73] = 1;
        let w = parse(&data).expect("v304 loads");
        assert!(w.micro_seeds.contains(MS::DUAL_DUNGEONS), "reads from 304");
        assert!(!w.micro_seeds.contains(MS::MORE_LIGHTNING), "below 323");
        // v323: the lightning pair is last (the manifest needs 299 — present;
        // the pair sits before the manifest's 68-byte JSON .NET string).
        let mut data = synthetic_file(323, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 323);
        let n = flags_tail(323).len();
        data[tail_at + n - 70] = 1; // moreLightningSeed (69 before the tail's end)
        data[tail_at + n - 69] = 1; // noLightningSeed
        let w = parse(&data).expect("v323 loads");
        assert!(w.micro_seeds.contains(MS::MORE_LIGHTNING), "reads from 323");
        assert!(w.micro_seeds.contains(MS::NO_LIGHTNING));
    }

    /// W4-f45 Ph3 — the event snapshots (cultist delay, party quad + celebrant
    /// list, lantern quad), the wind target, savedBartender and the dungeon
    /// anchor / crimson flavour land at their C# offsets; the restored
    /// invasion/cultist/banner read gates (`LoadWorldFlags:2206-2233`) walk
    /// the old-version blocks correctly.
    #[test]
    fn w4_f45_the_event_snapshots_and_flavour_land_and_the_old_gates_walk() {
        // v326: patch the event snapshots + flavour into the independent
        // `flags_tail` table and read them back.
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 122..tail_at + 126].copy_from_slice(&4321i32.to_le_bytes()); // cultistDelay
        data[tail_at + 1907] = 1; // partyManual
        data[tail_at + 1908] = 1; // partyGenuine
        data[tail_at + 1909..tail_at + 1913].copy_from_slice(&7i32.to_le_bytes()); // partyCooldown
        // The celebrant count stays 0 (the fixture's empty list) — the
        // variable-length insert is exercised by the owned-world sweep.
        data[tail_at + 1930] = 1; // savedBartender
        data[tail_at + 1940..tail_at + 1944].copy_from_slice(&5i32.to_le_bytes()); // lanternCooldown
        data[tail_at + 1944] = 1; // lanternGenuine
        data[tail_at + 1945] = 1; // lanternManual
        data[tail_at + 1946] = 1; // lanternNextGenuine
        data[tail_at + 102..tail_at + 106].copy_from_slice(&0.4f32.to_le_bytes()); // windSpeedTarget
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.cultist_delay, 4321, "cultistDelay at tail 122");
        assert!(w.party_manual, "partyManual at tail 1907");
        assert!(w.party_genuine, "partyGenuine at tail 1908");
        assert_eq!(w.party_cooldown, 7, "partyCooldown at tail 1909");
        assert!(w.party_celebrants.is_empty(), "the empty celebrant list");
        assert!(w.saved_bartender, "savedBartender at tail 1930");
        assert_eq!(w.lantern_night_cooldown, 5, "lanternCooldown at tail 1940");
        assert!(w.lantern_night_genuine, "lanternGenuine at tail 1944");
        assert!(w.lantern_night_manual, "lanternManual at tail 1945");
        assert!(w.lantern_night_next_night_is_genuine, "lanternNextGenuine at tail 1946");
        assert_eq!(w.wind_speed_target, 0.4, "windSpeedTarget at tail 102");
        // The dungeon anchor + crimson sit at tail 2..11 (after bloodMoon/
        // eclipse) — patch them directly too.
        data[tail_at + 2..tail_at + 6].copy_from_slice(&123i32.to_le_bytes()); // dungeonX
        data[tail_at + 6..tail_at + 10].copy_from_slice(&456i32.to_le_bytes()); // dungeonY
        data[tail_at + 10] = 1; // crimson
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.dungeon_x, 123, "dungeonX at tail 2");
        assert_eq!(w.dungeon_y, 456, "dungeonY at tail 6");
        assert!(w.crimson, "crimson at tail 10");
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the owned world parses");
        assert_eq!(back.dungeon_x, 123, "dungeonX round-trips");
        assert_eq!(back.dungeon_y, 456, "dungeonY round-trips");
        assert!(back.crimson, "crimson round-trips");
        assert_eq!(back.party_celebrants, vec![3, 17], "the celebrant slots round-trip");
        // The whole owned block matches the independent table (the variable
        // celebrant list included).
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let want = expected_flags_block(&world);
        let flags_at = ptr1 - want.len();
        assert_eq!(&buf[flags_at..ptr1], &want[..], "the owned block matches the table");

        // --- the restored read gates -------------------------------------
        // v106: invasionSizeStart is absent — `FakeLoadInvasionStart`
        // re-derives it from the invasion pair. The synthetic header carries
        // invasionType=0/size=0, so the derivation is skipped (size_start 0).
        let w = parse(&synthetic_file(106, &[2, 144], 160, 6)).expect("v106 loads");
        assert_eq!(w.invasion_size_start, 0, "no invasion: no derivation");
        assert_eq!(w.cultist_delay, 86400, "below 108: the delayStart default");
        // v107: invasionSizeStart reads; the cultist delay still defaults.
        // The v107 tail ends at invasionSizeStart (the last 4 bytes — the
        // cultist delay needs 108, the banner block 109).
        let mut data = synthetic_file(107, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 107);
        let n = flags_tail(107).len();
        data[tail_at + n - 4..tail_at + n].copy_from_slice(&240i32.to_le_bytes());
        let w = parse(&data).expect("v107 loads");
        assert_eq!(w.invasion_size_start, 240, "invasionSizeStart reads from 107");
        assert_eq!(w.cultist_delay, 86400, "below 108: still the default");
        // v108: the cultist delay reads (the tail's last 4 bytes).
        let mut data = synthetic_file(108, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 108);
        let n = flags_tail(108).len();
        data[tail_at + n - 4..tail_at + n].copy_from_slice(&999i32.to_le_bytes());
        let w = parse(&data).expect("v108 loads");
        assert_eq!(w.cultist_delay, 999, "cultistDelay reads from 108");
        // v109: the banner arrays appear; the block still ends before dawn
        // (128). The kill-count array's 293 i32s are all zero.
        let w = parse(&synthetic_file(109, &[2, 144], 160, 6)).expect("v109 loads");
        assert!(!w.fast_forward_to_dawn, "below 128: the dawn byte is absent");
        // v128: the dawn byte lands (the tail's last byte).
        let mut data = synthetic_file(128, &[2, 144], 160, 7);
        let tail_at = tail_offset_in_synthetic(&data, 128);
        data[tail_at + flags_tail(128).len() - 1] = 1;
        let w = parse(&data).expect("v128 loads");
        assert!(w.fast_forward_to_dawn, "fastForwardTimeToDawn reads from 128");
    }

    /// W4-f45 Ph3 — `Main.FakeLoadInvasionStart` (`Main.cs:66307-66333`): the
    /// pre-107 `invasionSizeStart` re-derivation. The per-type (base, step)
    /// ladder, then `base + ceil((size - base) / step) * step` when positive.
    #[test]
    fn w4_f45_fake_load_invasion_start_rederives_the_start_size() {
        // Drive the reader at v106 with a live invasion pair: the synthetic
        // header's invasion block is patched to type 1 / size 200, so the
        // derivation runs (80 + ceil((200-80)/40)*40 = 80 + 3*40 = 200).
        // The pre-118 tail lacks the slimeKing + afterPartyOfDoom bytes, so
        // the invasion block sits 2 before its v326 offsets: size@40, type@44.
        let mut data = synthetic_file(106, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 106);
        data[tail_at + 40..tail_at + 44].copy_from_slice(&200i32.to_le_bytes()); // invasionSize
        data[tail_at + 44..tail_at + 48].copy_from_slice(&1i32.to_le_bytes()); // invasionType
        let w = parse(&data).expect("v106 loads");
        assert_eq!(w.invasion_size_start, 200, "goblins: 80 + ceil(120/40)*40");
        // A size below the base keeps the base (the ceiling is negative).
        let mut data = synthetic_file(106, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 106);
        data[tail_at + 40..tail_at + 44].copy_from_slice(&50i32.to_le_bytes());
        data[tail_at + 44..tail_at + 48].copy_from_slice(&1i32.to_le_bytes());
        let w = parse(&data).expect("v106 loads");
        assert_eq!(w.invasion_size_start, 80, "below the base: the base stands");
        // Type 3 (pirates): 120 + ceil((300-120)/60)*60 = 120 + 3*60 = 300.
        let mut data = synthetic_file(106, &[2, 144], 160, 6);
        let tail_at = tail_offset_in_synthetic(&data, 106);
        data[tail_at + 40..tail_at + 44].copy_from_slice(&300i32.to_le_bytes());
        data[tail_at + 44..tail_at + 48].copy_from_slice(&3i32.to_le_bytes());
        let w = parse(&data).expect("v106 loads");
        assert_eq!(w.invasion_size_start, 300, "pirates: 120 + ceil(180/60)*60");
    }

    /// W4-f45 Ph4 — the banner kill array, the angler name list and the seven
    /// spawn unlocks land at their C# offsets and follow their read gates.
    #[test]
    fn w4_f45_the_banner_tally_angler_list_and_unlocks_land() {
        // v326: patch two banner entries + the seven unlock bytes into the
        // independent `flags_tail` table and read them back.
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        // killCount[1]@132, killCount[69]@404 (128 + 4*i).
        data[tail_at + 132..tail_at + 136].copy_from_slice(&50i32.to_le_bytes());
        data[tail_at + 404..tail_at + 408].copy_from_slice(&7i32.to_le_bytes());
        // The unlocks: slimeBlue@2027, merchant@2028, demo@2029, dyeTrader@2031,
        // truffle@2032, armsDealer@2033, nurse@2034 (partyGirl@2030/princess@2035
        // stay 0 here).
        for off in [2027, 2028, 2029, 2031, 2032, 2033, 2034] {
            data[tail_at + off] = 1;
        }
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.banner_kill_counts[1], 50, "killCount[1] at tail 132");
        assert_eq!(w.banner_kill_counts[69], 7, "killCount[69] at tail 404");
        assert_eq!(w.banner_kill_counts[2], 0, "the untouched entries stay 0");
        assert!(w.unlocked_slime_blue_spawn, "unlockedSlimeBlueSpawn at tail 2027");
        assert!(w.unlocked_merchant_spawn, "unlockedMerchantSpawn at tail 2028");
        assert!(w.unlocked_demolitionist_spawn, "unlockedDemolitionistSpawn at tail 2029");
        assert!(w.unlocked_dye_trader_spawn, "unlockedDyeTraderSpawn at tail 2031");
        assert!(w.unlocked_truffle_spawn, "unlockedTruffleSpawn at tail 2032");
        assert!(w.unlocked_arms_dealer_spawn, "unlockedArmsDealerSpawn at tail 2033");
        assert!(w.unlocked_nurse_spawn, "unlockedNurseSpawn at tail 2034");
        assert!(!w.unlocked_party_girl, "the party girl byte stays 0");
        assert!(!w.unlocked_princess, "the princess byte stays 0");
        // The writer's own block carries the same values (the owned world's
        // 2-slot celebrant list shifts the unlocks by d=8; the banner array
        // sits before the party block, so it does not shift).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let block = expected_flags_block(&world);
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        assert_eq!(
            i32::from_le_bytes(buf[tail_at + 132..tail_at + 136].try_into().unwrap()),
            50, "killCount[1] round-trips"
        );
        assert_eq!(
            i32::from_le_bytes(buf[tail_at + 404..tail_at + 408].try_into().unwrap()),
            7, "killCount[69] round-trips"
        );
        for off in [2027, 2028, 2029, 2031, 2032, 2033, 2034] {
            assert_eq!(buf[tail_at + off + d], 1, "unlock at tail {off}+d");
        }
        // The whole owned block matches the independent table.
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");

        // --- the angler name list (variable-length) ----------------------
        // A world with one finished-today name round-trips the list.
        let mut world = World::new("Angler".into(), 300, 200);
        world.angler_who_finished_today = vec!["Belsin".to_string()];
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the angler world parses");
        assert_eq!(back.angler_who_finished_today, vec!["Belsin".to_string()]);
        // Two names round-trip in order.
        world.angler_who_finished_today = vec!["A".to_string(), "Bee".to_string()];
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the two-name world parses");
        assert_eq!(back.angler_who_finished_today, vec!["A".to_string(), "Bee".to_string()]);

        // --- the read gates ----------------------------------------------
        // v249: the slime-blue byte does not exist yet.
        let w = parse(&synthetic_file(249, &[2, 144], 160, 11)).expect("v249 loads");
        assert!(!w.unlocked_slime_blue_spawn, "below 250: slime-blue stays false");
        // v250: slime-blue lands (the tail's last byte — the eight unlocks
        // need 251).
        let mut data = synthetic_file(250, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 250);
        data[tail_at + flags_tail(250).len() - 1] = 1;
        let w = parse(&data).expect("v250 loads");
        assert!(w.unlocked_slime_blue_spawn, "unlockedSlimeBlueSpawn reads from 250");
        assert!(!w.unlocked_merchant_spawn, "below 251: the arrival unlocks stay false");
        // v251: the eight-unlock block lands. The v251 tail lacks the 257
        // afterPartyOfDoom byte + the 289 claimable array (589 bytes before
        // the unlocks): merchant@2028-589=1439, nurse@2034-589=1445.
        let mut data = synthetic_file(251, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 251);
        data[tail_at + 1439] = 1; // unlockedMerchantSpawn
        data[tail_at + 1445] = 1; // unlockedNurseSpawn
        let w = parse(&data).expect("v251 loads");
        assert!(w.unlocked_merchant_spawn, "unlockedMerchantSpawn reads from 251");
        assert!(w.unlocked_nurse_spawn, "unlockedNurseSpawn reads from 251");
        assert!(!w.unlocked_demolitionist_spawn, "the demo byte between stays 0");
    }

    /// W4-f45 — `Main.GameMode` lands at the flags block's first field and
    /// follows the C# read gates: the i32 from 209 (`:2009-2011`), the expert bool
    /// from 112 (`:2055-2057`), the v208 master byte (`:2063-2066`), classic below
    /// 112 (`:2059-2061`).
    #[test]
    fn w4_f45_the_game_mode_lands_at_the_csharp_offsets_and_gates() {
        let flags_start = flags_start_in_synthetic;
        // v326: the i32 head carries Master (2).
        let mut data = fixture();
        let at = flags_start(&data, VER);
        data[at..at + 4].copy_from_slice(&2i32.to_le_bytes());
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.game_mode, 2, "GameMode i32 at the flags head");
        // v209: the i32 exists, Journey (3) reads. A v209 file carries pointers
        // 0..8 (bestiary/creative are gated off below 210/220), so the footer
        // follows pointer 8 — `present` must be 9.
        let mut data = synthetic_file(209, &[2, 144], 160, 9);
        let at = flags_start(&data, 209);
        data[at..at + 4].copy_from_slice(&3i32.to_le_bytes());
        let w = parse(&data).expect("v209 loads");
        assert_eq!(w.game_mode, 3, "the i32 reads from 209");
        // v208: the expert bool + the master byte. bool 1 + master 1 -> 2.
        let mut data = synthetic_file(208, &[2, 144], 160, 9);
        let at = flags_start(&data, 208);
        data[at] = 1; // GameMode as bool (expert)
        data[at + 1] = 1; // the v208 master byte
        let w = parse(&data).expect("v208 loads");
        assert_eq!(w.game_mode, 2, "the v208 master byte upgrades to 2");
        // v208 with the master byte down stays expert (1).
        let mut data = synthetic_file(208, &[2, 144], 160, 9);
        let at = flags_start(&data, 208);
        data[at] = 1;
        let w = parse(&data).expect("v208 expert loads");
        assert_eq!(w.game_mode, 1, "the expert bool reads from 112");
        // v112: the expert bool alone.
        let mut data = synthetic_file(112, &[2, 144], 160, 6);
        let at = flags_start(&data, 112);
        data[at] = 1;
        let w = parse(&data).expect("v112 loads");
        assert_eq!(w.game_mode, 1, "the expert bool reads from 112");
        // v100 (< 112): no GameMode byte — classic.
        let w = parse(&synthetic_file(100, &[2, 144], 160, 6)).expect("v100 loads");
        assert_eq!(w.game_mode, 0, "below 112: classic");
        // The writer's own block carries the owned world's Master at the head.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        assert_eq!(&block[0..4], &2i32.to_le_bytes(), "GameMode at the block head");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        assert_eq!(&buf[flags_at..flags_at + 4], &2i32.to_le_bytes());
    }

    /// W4-f45 — the tree/cave zone tables + ice/jungle styles land at their C#
    /// offsets (`WorldFile.cs:1270-1286` write, `LoadWorldFlags:2077-2093`
    /// read, ungated — present in every version that carries the flags block)
    /// and round-trip through the writer.
    #[test]
    fn w4_f45_the_tree_cave_tables_land_at_their_csharp_offsets() {
        // v326: patch the 16 i32s (treeX[3]@0, treeStyle[4]@12, caveBackX[3]@28,
        // caveBackStyle[4]@40, ice@56, jungle@60 — relative to the prefix that
        // follows moonType) into the independent table and read them back.
        let mut data = fixture();
        let prefix_at = flags_start_in_synthetic(&data, VER) + 4 /* GameMode */
            + 9 /* seed bools */ + 16 /* times */ + 1 /* moonType */;
        let vals: [i32; 16] = [
            100, 200, 300, // treeX
            1, 2, 3, 4, // treeStyle
            110, 210, 310, // caveBackX
            5, 6, 7, 0, // caveBackStyle
            3, 1, // ice, jungle
        ];
        for (i, v) in vals.iter().enumerate() {
            data[prefix_at + 4 * i..prefix_at + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.tree_x, [100, 200, 300], "treeX");
        assert_eq!(w.tree_style, [1, 2, 3, 4], "treeStyle");
        assert_eq!(&w.cave_back_x[..3], &[110, 210, 310], "caveBackX");
        assert_eq!(w.cave_back_style, [5, 6, 7, 0], "caveBackStyle");
        assert_eq!(w.ice_back_style, 3, "iceBackStyle");
        assert_eq!(w.jungle_back_style, 1, "jungleBackStyle");
        // The writer's own block carries the owned world's tables (the prefix
        // is the independent `flags_tail_prefix`, checked by the sweep).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// W4-f45 — `cloudBGActive`/`numClouds` land at tail 96/100
    /// (`WorldFile.cs:1343-1344`, ungated) and round-trip; the load reads the
    /// stored cloudBGActive into the World mirror (the C# re-rolls the live
    /// timer at `:2168-2173`, the g69 lane's machine — the mirror keeps the
    /// file value for the round-trip).
    #[test]
    fn w4_f45_the_cloud_pair_lands_at_the_csharp_offsets() {
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 96..tail_at + 100].copy_from_slice(&(-54321i32).to_le_bytes());
        data[tail_at + 100..tail_at + 102].copy_from_slice(&180i16.to_le_bytes());
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.cloud_bg_active, -54321, "cloudBGActive at tail 96");
        assert_eq!(w.num_clouds, 180, "numClouds at tail 100");
        // The wind target after them stays 0 (the patch did not touch it).
        assert_eq!(w.wind_speed_target, 0.0, "windSpeedTarget at tail 102 untouched");
        // The writer's own block carries the owned world's pair.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        assert_eq!(
            i32::from_le_bytes(buf[tail_at + 96..tail_at + 100].try_into().unwrap()),
            -12345, "cloudBGActive round-trips"
        );
        assert_eq!(
            i16::from_le_bytes(buf[tail_at + 100..tail_at + 102].try_into().unwrap()),
            150, "numClouds round-trips"
        );
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// W4-f45 — `afterPartyOfDoom` lands at tail 37 (`WorldFile.cs:1322`) and
    /// follows the v257 read gate (`:2133`); the gen arm stamps it for the
    /// getfixedboi anniversary world (`WorldGen.cs:11154-11162`, stamp `:11161`).
    #[test]
    fn w4_f45_the_after_party_of_doom_lands_and_gates() {
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 37] = 1; // afterPartyOfDoom
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.after_party_of_doom, "afterPartyOfDoom at tail 37");
        // v256: the byte does not exist yet — stays false.
        let w = parse(&synthetic_file(256, &[2, 144], 160, 11)).expect("v256 loads");
        assert!(!w.after_party_of_doom, "below 257: afterPartyOfDoom stays false");
        // v257: the byte lands (the tail's hardMode+1 position; the v257 tail
        // lacks the 289 claimable array, 588 bytes, but afterPartyOfDoom sits
        // before it at 37 — unchanged).
        let mut data = synthetic_file(257, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 257);
        data[tail_at + 37] = 1;
        let w = parse(&data).expect("v257 loads");
        assert!(w.after_party_of_doom, "afterPartyOfDoom reads from 257");
        // The writer's own block carries the owned world's flag.
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        assert_eq!(buf[tail_at + 37], 1, "afterPartyOfDoom round-trips");
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// W4-f45 — `meteorShowerCount`/`coinRain` land at tail 2051/2055
    /// (`WorldFile.cs:1439-1440`) and follow the v291 read gate
    /// (`LoadWorldFlags:2514-2523`).
    #[test]
    fn w4_f45_the_starfall_pair_lands_and_gates() {
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 2051..tail_at + 2055].copy_from_slice(&2800i32.to_le_bytes());
        data[tail_at + 2055..tail_at + 2059].copy_from_slice(&1_200_000i32.to_le_bytes());
        let w = parse(&data).expect("the patched fixture parses");
        assert_eq!(w.meteor_shower_count, 2800, "meteorShowerCount at tail 2051");
        assert_eq!(w.coin_rain, 1_200_000, "coinRain at tail 2055");
        // v290: the pair does not exist yet — both stay 0.
        let w = parse(&synthetic_file(290, &[2, 144], 160, 11)).expect("v290 loads");
        assert_eq!(w.meteor_shower_count, 0, "below 291: meteorShowerCount stays 0");
        assert_eq!(w.coin_rain, 0, "below 291: coinRain stays 0");
        // The writer's own block carries the owned world's pair (the 2-slot
        // celebrant list shifts them by d=8).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        assert_eq!(
            i32::from_le_bytes(buf[tail_at + 2051 + d..tail_at + 2055 + d].try_into().unwrap()),
            2800, "meteorShowerCount round-trips"
        );
        assert_eq!(
            i32::from_le_bytes(buf[tail_at + 2055 + d..tail_at + 2059 + d].try_into().unwrap()),
            1_200_000, "coinRain round-trips"
        );
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// W4-f45 — `extraSpawnPoints` lands at tail 2060 (the count byte) + the
    /// (i16, i16) pairs (`WorldFile.cs:1442`,
    /// `GameContent/ExtraSpawnPointManager.cs:437-457`)
    /// and follows the v297 read gate (`LoadWorldFlags:2524-2533`).
    /// Variable-length, like the angler list.
    #[test]
    fn w4_f45_the_extra_spawn_points_land_and_gate() {
        // A world with two anchors round-trips the list (the owned-world sweep
        // pins the offsets; here the variable-length shape is the contract).
        let mut world = World::new("Spawns".into(), 300, 200);
        world.extra_spawn_points = vec![(10, 20), (30, 40)];
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the spawn world parses");
        assert_eq!(back.extra_spawn_points, vec![(10, 20), (30, 40)]);
        // The count byte + the pairs sit at the block's tail-2060 position; the
        // independent table carries them (the sweep checks the whole block).
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the spawn block matches the table");
        // An empty list round-trips too (the count byte 0, no pairs).
        world.extra_spawn_points = Vec::new();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("the empty-spawn world parses");
        assert!(back.extra_spawn_points.is_empty());
        // v296: the list does not exist yet — stays empty.
        let w = parse(&synthetic_file(296, &[2, 144], 160, 11)).expect("v296 loads");
        assert!(w.extra_spawn_points.is_empty(), "below 297: extraSpawnPoints empty");
        // v297: the count byte + pairs land. The v297 tail ends at the count
        // byte (the dual/more/no seeds need 304/323, the manifest 299), so the
        // count is the last tail byte. The pair is part of the flags section —
        // splice it at pointer 1 (the header/tiles boundary) and shift pointers
        // 1.. by the 4 inserted bytes.
        let mut data = synthetic_file(297, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 297);
        data[tail_at + flags_tail(297).len() - 1] = 1; // one anchor
        let ptr_at = 4 + 20 + 2; // v297 >= 135: version + metadata + count
        let ptr1 = i32::from_le_bytes(data[ptr_at + 4..ptr_at + 8].try_into().unwrap()) as usize;
        let mut pair = Vec::new();
        pair.extend_from_slice(&7i16.to_le_bytes());
        pair.extend_from_slice(&9i16.to_le_bytes());
        data.splice(ptr1..ptr1, pair);
        for i in 1..11 {
            let at = ptr_at + 4 * i;
            let p = i32::from_le_bytes(data[at..at + 4].try_into().unwrap());
            data[at..at + 4].copy_from_slice(&(p + 4).to_le_bytes());
        }
        let w = parse(&data).expect("v297 loads");
        assert_eq!(w.extra_spawn_points, vec![(7, 9)], "extraSpawnPoints reads from 297");
    }

    /// W4-f45 — `boughtCat/Dog/Bunny` land at tail 2021/2022/2023
    /// (`WorldFile.cs:1409-1411`) and follow the v217 read gate (`:2382-2393`).
    /// The license use-setters (`Player.cs:45824-45838`) ride the item-use lane
    /// (the f43 consumers read the latches).
    #[test]
    fn w4_f45_the_pet_licenses_land_and_gate() {
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 2021] = 1; // boughtCat
        data[tail_at + 2023] = 1; // boughtBunny (dog stays 0)
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.bought_cat, "boughtCat at tail 2021");
        assert!(!w.bought_dog, "the dog byte between stays 0");
        assert!(w.bought_bunny, "boughtBunny at tail 2023");
        // v216: the trio does not exist yet — all stay false. A v216 file has
        // no creative-powers section (gate 220), so it carries 10 pointers.
        let w = parse(&synthetic_file(216, &[2, 144], 160, 10)).expect("v216 loads");
        assert!(!w.bought_cat && !w.bought_dog && !w.bought_bunny, "below 217: false");
        // v217: the trio lands and is the LAST three tail bytes (the post-1.4
        // bosses need 223). The 289 claimable array is absent below 289, so
        // the absolute v326 offset 2021 does not apply — anchor from the end:
        // cat = len-3, dog = len-2, bunny = len-1.
        let mut data = synthetic_file(217, &[2, 144], 160, 10);
        let tail_at = tail_offset_in_synthetic(&data, 217);
        let end = flags_tail(217).len();
        data[tail_at + end - 2] = 1; // boughtDog
        let w = parse(&data).expect("v217 loads");
        assert!(w.bought_dog, "boughtDog reads from 217");
        assert!(!w.bought_cat, "the cat byte before it stays 0");
        // The writer's own block carries the owned world's trio (d=8 shift).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        for off in [2021, 2022, 2023] {
            assert_eq!(buf[tail_at + off + d], 1, "pet license at tail {off}+d");
        }
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// W4-f45 — `combatBookVolumeTwoWasUsed`/`peddlersSatchelWasUsed` land at
    /// tail 2036/2037 (`WorldFile.cs:1424-1425`) and follow the v259/v260 read
    /// gates (`:2442-2457`). The g89b boosters lane co-claims the consumers
    /// (`npc_ai_town.rs`'s `combat_book_two` env); the use-setters
    /// (`Player.cs:45809-45821`, `:45840-45850`) ride the item-use lane.
    #[test]
    fn w4_f45_the_booster_pair_lands_and_gates() {
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 2036] = 1; // combatBookVolumeTwoWasUsed
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.combat_book_volume_two_was_used, "combatBookTwo at tail 2036");
        assert!(!w.peddlers_satchel_was_used, "the satchel byte after it stays 0");
        // v258: neither byte exists yet.
        let w = parse(&synthetic_file(258, &[2, 144], 160, 11)).expect("v258 loads");
        assert!(!w.combat_book_volume_two_was_used, "below 259: combatBookTwo false");
        assert!(!w.peddlers_satchel_was_used, "below 260: satchel false");
        // v259: the book lands and is the LAST tail byte (the satchel needs
        // 260). Below 289 the claimable array is absent, so the absolute v326
        // offset 2036 does not apply — anchor from the tail end.
        let mut data = synthetic_file(259, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 259);
        data[tail_at + flags_tail(259).len() - 1] = 1;
        let w = parse(&data).expect("v259 loads");
        assert!(w.combat_book_volume_two_was_used, "combatBookTwo reads from 259");
        assert!(!w.peddlers_satchel_was_used, "below 260: the satchel stays false");
        // v260: the satchel lands — the LAST byte of the v260 tail.
        let mut data = synthetic_file(260, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 260);
        data[tail_at + flags_tail(260).len() - 1] = 1;
        let w = parse(&data).expect("v260 loads");
        assert!(w.peddlers_satchel_was_used, "peddlersSatchel reads from 260");
        // The writer's own block carries the owned world's pair (d=8 shift).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        assert_eq!(buf[tail_at + 2036 + d], 1, "combatBookTwo round-trips");
        assert_eq!(buf[tail_at + 2037 + d], 1, "peddlersSatchel round-trips");
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// W4-f45 — the five remaining slime-colour unlocks land at tail
    /// 2038/2039/2040/2043/2044 (`WorldFile.cs:1426-1432`) and follow the v261
    /// read gate (`:2458-2477`). The town-slime kinds are unported, so the
    /// latches round-trip (the green arrival setter rides the f43 town-slime
    /// lane; the doom party clears green).
    #[test]
    fn w4_f45_the_remaining_slime_unlocks_land_and_gate() {
        let mut data = fixture();
        let tail_at = tail_offset_in_synthetic(&data, VER);
        data[tail_at + 2038] = 1; // green
        data[tail_at + 2040] = 1; // purple (old stays 0)
        data[tail_at + 2044] = 1; // copper (yellow stays 0)
        let w = parse(&data).expect("the patched fixture parses");
        assert!(w.unlocked_slime_green_spawn, "green at tail 2038");
        assert!(!w.unlocked_slime_old_spawn, "the old byte between stays 0");
        assert!(w.unlocked_slime_purple_spawn, "purple at tail 2040");
        assert!(!w.unlocked_slime_yellow_spawn, "the yellow byte stays 0");
        assert!(w.unlocked_slime_copper_spawn, "copper at tail 2044");
        // The rainbow/red pair between them stays 0 (the patch skipped them).
        assert!(!w.unlocked_slime_rainbow_spawn && !w.unlocked_slime_red_spawn);
        // v260: the slime run does not exist yet — all stay false.
        let w = parse(&synthetic_file(260, &[2, 144], 160, 11)).expect("v260 loads");
        assert!(!w.unlocked_slime_green_spawn, "below 261: green stays false");
        assert!(!w.unlocked_slime_copper_spawn, "below 261: copper stays false");
        // v261: the run lands and ends the tail (the moondial needs 264, the
        // seeds 287+). Below 289 the claimable array is absent, so anchor from
        // the tail end: green/old/purple/rainbow/red/yellow/copper are the
        // last seven bytes → old = len-6, yellow = len-2.
        let mut data = synthetic_file(261, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 261);
        let end = flags_tail(261).len();
        data[tail_at + end - 6] = 1; // old
        data[tail_at + end - 2] = 1; // yellow
        let w = parse(&data).expect("v261 loads");
        assert!(w.unlocked_slime_old_spawn, "old reads from 261");
        assert!(w.unlocked_slime_yellow_spawn, "yellow reads from 261");
        assert!(!w.unlocked_slime_green_spawn, "the green byte before stays 0");
        // The writer's own block carries the owned world's five (d=8 shift).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&world);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let tail_at = flags_at + prefix_len;
        let d = 4 * world.party_celebrants.len();
        for off in [2038, 2039, 2040, 2043, 2044] {
            // The owned world's slime latches alternate (green/purple/copper
            // set, old/yellow clear — the pattern that pins adjacent bytes), so
            // the byte is the independent table's value, not a blanket 1.
            assert_eq!(
                buf[tail_at + off + d],
                block[prefix_len + off + d],
                "slime unlock at tail {off}+d"
            );
        }
        assert_eq!(&buf[flags_at..ptr1], &block[..], "the owned block matches the table");
    }

    /// c3180 / a20-082: the later-version reject (`WorldFile.cs:721`
    /// `num2 > 329 -> StatusID.LaterVersion`, the `GetAllMetadata:198`/
    /// `ValidateWorld:3048` guard): 1.4.6.2 accepts v327..329 and rejects
    /// v330+. A v327 file has the v326 flags shape (no `noSpidersSeed` byte,
    /// gated `>= 328` at `:2537`); v329 carries the byte (`flags_tail`).
    #[test]
    fn w4_f45_final_the_later_version_file_is_rejected() {
        // v327 (same flags shape as v326) loads.
        let mut data = fixture();
        data[0..4].copy_from_slice(&327i32.to_le_bytes());
        assert!(parse(&data).is_ok(), "v327 loads (C# 1.4.6.2 accepts <= 329)");
        // A fresh v329 fixture (flags_tail includes the noSpidersSeed byte)
        // loads; stamping it 330 is a later-version file and is rejected.
        let mut data = synthetic_file(329, &[2, 144], 160, 11);
        assert!(parse(&data).is_ok(), "v329 (the writer's version) loads");
        data[0..4].copy_from_slice(&330i32.to_le_bytes());
        assert!(parse(&data).is_err(), "v330 is a later-version file");
        // The writer's own output is v329 and loads.
        let world = World::new("V".into(), 8, 6);
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        assert_eq!(&buf[0..4], &FORMAT_VERSION.to_le_bytes(), "writer stamps 329");
        assert!(parse(&buf).is_ok(), "the writer's v329 file loads");
    }

    /// c3185 / a20-085: `LoadWorldFlags:2537` reads
    /// `Main.noSpidersSeed = version >= 328 && reader.ReadBoolean();` between
    /// `noLightningSeed` and the manifest string (`:2544`). A v329 synthetic
    /// fixture carries the byte; v327's tail is the v326 shape without it.
    #[test]
    fn c3185_v329_fixture_carries_the_no_spiders_seed_byte() {
        assert_eq!(
            flags_tail(329).len(),
            flags_tail(327).len() + 1,
            "the >= 328 tail adds exactly the noSpidersSeed byte"
        );
        let mut data = synthetic_file(329, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 329);
        let n = flags_tail(329).len();
        assert_eq!(data[tail_at + n - 1], b'}', "the manifest JSON closes the tail");
        data[tail_at + n - 69] = 1; // noSpidersSeed
        let w = parse(&data).expect("the v329 synthetic fixture loads");
        assert!(w.no_spiders_seed, "v329 reads the noSpidersSeed byte");

        let data = synthetic_file(327, &[2, 144], 160, 11);
        let w = parse(&data).expect("the v327 synthetic fixture loads");
        assert!(!w.no_spiders_seed, "below 328 the byte is absent");
    }

    /// W4-f45 FINAL — the legacy u32 window (`LoadWorldFlags:2540-2543`): the
    /// 299..312 files carry a u32 between the last seed byte and the manifest
    /// string; 313+ dropped it. The `flags_tail` table now carries the window
    /// (the Ph2 v304 witness's offset was re-pinned with it).
    #[test]
    fn w4_f45_final_the_legacy_u32_window_walks() {
        use crate::seeds::MicroSeedFlags as MS;
        // v299: the window opens — the dual-dungeons byte is absent (304),
        // the u32 + manifest are the tail's last five bytes.
        let data = synthetic_file(299, &[2, 144], 160, 11);
        assert!(parse(&data).is_ok(), "v299 walks the u32 + manifest");
        // v312: the window's last version — the dual byte sits 73 from the end
        // (dual 1 + u32 4 + the 68-byte manifest string).
        let mut data = synthetic_file(312, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 312);
        data[tail_at + flags_tail(312).len() - 73] = 1; // dualDungeonsSeed
        let w = parse(&data).expect("v312 loads");
        assert!(w.micro_seeds.contains(MS::DUAL_DUNGEONS), "the dual byte at len-73");
        // v313: the u32 is gone — the dual byte sits 69 from the end
        // (dual 1 + the 68-byte manifest string).
        let mut data = synthetic_file(313, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 313);
        data[tail_at + flags_tail(313).len() - 69] = 1; // dualDungeonsSeed
        let w = parse(&data).expect("v313 loads");
        assert!(w.micro_seeds.contains(MS::DUAL_DUNGEONS), "the dual byte at len-69");
        assert!(!w.micro_seeds.contains(MS::MORE_LIGHTNING), "below 323");
    }

    /// W4-f45 FINAL — `FixEndlessRainWorlds` (`WorldFile.cs:3332-3340`, called
    /// at `LoadWorldFlags:2156`): a v<=317 file whose saved rain ran a year
    /// (5184000 ticks) gets its rain triple cleared UNLESS the seed text
    /// carries the rainsForAYear secret ("bring a towel" — the community
    /// plaintext, verified against the registered code
    /// `xYBNU5Soje9VhQHNQXETDKbwlc+7XZau`, `WorldGen.cs:349`, through the
    /// game's own BCrypt walk).
    #[test]
    fn w4_f45_final_fix_endless_rain_worlds_clears_the_year_long_bug_rain() {
        // A v317 file with a year-long rain snapshot (tail 67/68..72/72..76).
        let mut data = synthetic_file(317, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 317);
        data[tail_at + 67] = 1; // _tempRaining
        data[tail_at + 68..tail_at + 72].copy_from_slice(&5_184_000i32.to_le_bytes());
        data[tail_at + 72..tail_at + 76].copy_from_slice(&0.5f32.to_le_bytes());
        // The fixture's seed text "12345" carries no secret — the triple clears.
        let w = parse(&data).expect("v317 loads");
        assert!(!w.raining, "the bug rain is cleared");
        assert_eq!(w.rain_time, 0);
        assert_eq!(w.max_raining, 0.0);
        // Under a year (5183999): the threshold keeps the rain.
        let mut data = synthetic_file(317, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 317);
        data[tail_at + 67] = 1;
        data[tail_at + 68..tail_at + 72].copy_from_slice(&5_183_999i32.to_le_bytes());
        data[tail_at + 72..tail_at + 76].copy_from_slice(&0.5f32.to_le_bytes());
        let w = parse(&data).expect("v317 loads");
        assert!(w.raining, "under a year: the rain stays");
        assert_eq!(w.rain_time, 5_183_999);
        // v318: the version gate keeps the year-long rain (the fix shipped).
        let mut data = synthetic_file(318, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 318);
        data[tail_at + 67] = 1;
        data[tail_at + 68..tail_at + 72].copy_from_slice(&5_184_000i32.to_le_bytes());
        data[tail_at + 72..tail_at + 76].copy_from_slice(&0.5f32.to_le_bytes());
        let w = parse(&data).expect("v318 loads");
        assert!(w.raining, "v318: the rain stays");
        assert_eq!(w.rain_time, 5_184_000);
        // The rainsForAYear seed keeps its year-long rain: splice the header's
        // seed string ("12345", 6 bytes) to "bring a towel" (14 bytes) and
        // shift pointers 1.. by the +8 delta (pointer 0 is the header start,
        // ahead of the seed string; the importance bitmap is ahead of both).
        let mut data = synthetic_file(317, &[2, 144], 160, 11);
        let ptr_at = 4 + 20 + 2; // v317 >= 135: version + metadata + count
        let ptr0 = i32::from_le_bytes(data[ptr_at..ptr_at + 4].try_into().unwrap()) as usize;
        let seed_at = ptr0 + cs_string("TileFixture").len();
        let mut spliced = Vec::new();
        spliced.extend_from_slice(&data[..seed_at]);
        spliced.extend(cs_string("bring a towel"));
        spliced.extend_from_slice(&data[seed_at + cs_string("12345").len()..]);
        for i in 1..11 {
            let at = ptr_at + 4 * i;
            let p = i32::from_le_bytes(spliced[at..at + 4].try_into().unwrap());
            spliced[at..at + 4].copy_from_slice(&(p + 8).to_le_bytes());
        }
        let tail_at = tail_offset_in_synthetic(&spliced, 317);
        spliced[tail_at + 67] = 1;
        spliced[tail_at + 68..tail_at + 72].copy_from_slice(&5_184_000i32.to_le_bytes());
        spliced[tail_at + 72..tail_at + 76].copy_from_slice(&0.5f32.to_le_bytes());
        let w = parse(&spliced).expect("the rainsForAYear v317 loads");
        assert!(w.raining, "the secret seed keeps its endless rain");
        assert_eq!(w.rain_time, 5_184_000);
        assert_eq!(w.max_raining, 0.5);
        // W4-g90 lane 7: the book-two/satchel bytes at their pinned offsets
        // (2036/2037 — between the princess 2035 and the slime run 2038). The
        // synthetic `spliced` file leaves the flags at their defaults, so the
        // positive pin comes from the owned world's writer block (the `+d`
        // shift covers its 2-slot celebrant list).
        let owned = owned_world();
        let buf = to_bytes(&owned, &SectionData::default(), 1).expect("writes");
        let block = expected_flags_block(&owned);
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * owned.party_celebrants.len()
            - 4 * owned.extra_spawn_points.len();
        let w_tail = flags_at + prefix_len;
        let d = 4 * owned.party_celebrants.len();
        assert_eq!(buf[w_tail + 2036 + d], 1, "combatBookVolumeTwoWasUsed at tail 2036");
        assert_eq!(buf[w_tail + 2037 + d], 1, "peddlersSatchelWasUsed at tail 2037");
    }

    /// W4-g89e — `combatBookVolumeTwoWasUsed` follows its v259 gate
    /// (`WorldFile.cs:2442-2449`): below 259 the byte does not exist and the
    /// field keeps false; at 259 it is the LAST byte of the tail (the
    /// satchel needs 260). The writer pins it at tail 2036 (princess@2035+1,
    /// `:1424`).
    #[test]
    fn w4_g89e_the_combat_book_vol_two_flag_follows_its_version_gate() {
        // v258: the vol-two byte does not exist yet.
        let w = parse(&synthetic_file(258, &[2, 144], 160, 11)).expect("v258 loads");
        assert!(
            !w.combat_book_volume_two_was_used,
            "below 259: combatBookVolumeTwoWasUsed stays false"
        );
        // v259: it lands — the last byte of the v259 tail.
        let mut data = synthetic_file(259, &[2, 144], 160, 11);
        let tail_at = tail_offset_in_synthetic(&data, 259);
        let book_at = flags_tail(259).len() - 1;
        data[tail_at + book_at] = 1;
        let w = parse(&data).expect("v259 loads");
        assert!(
            w.combat_book_volume_two_was_used,
            "combatBookVolumeTwoWasUsed reads from 259"
        );
        // v329: the writer's pinned offset (the owned-world fixture sets it).
        let world = owned_world();
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let ptr1 = i32::from_le_bytes(buf[30..34].try_into().unwrap()) as usize;
        let block = expected_flags_block(&world);
        let flags_at = ptr1 - block.len();
        let prefix_len = block.len()
            - flags_tail(FORMAT_VERSION).len()
            - 4 * world.party_celebrants.len()
            - 4 * world.extra_spawn_points.len();
        let d = 4 * world.party_celebrants.len();
        let tail_at = flags_at + prefix_len;
        // c3197 / a20-100: anchor like the big block test — the owned world's
        // two celebrants shift the tail by `d`. C# `WorldFile.cs:1423-1424`
        // writes `unlockedPrincessSpawn` (base 2035+d) then
        // `combatBookVolumeTwoWasUsed` (2036+d), then `peddlersSatchelWasUsed`
        // (2037+d) and the slime run at 2038..2044+d (`:1425-1432`). The old
        // `ptr1 - flags_tail(VER).len()` anchor landed 8 bytes late on
        // `unlockedSlimeCopperSpawn` (2044+d), which the owned world also
        // sets, so it passed by accident; keep the `+d` tail anchor.
        assert_eq!(
            buf[tail_at + 2036 + d], 1,
            "combatBookVolumeTwoWasUsed at tail 2036+d"
        );
    }

    // --- S1-A-7: the C#-generated world (real genRand) -----------------------
    //
    // `assets/test/parity_real.wld` is written by tools/WorldGenParityHarness in
    // REAL mode: the verbatim C# WorldGen.TileRunner driven by the REAL Knuth
    // UnifiedRandom(42) (WorldGen.genRand), then the save path. The save path is
    // the STALE 1.4.5.8-era `tools/WldFixtureHarness/Generated/WorldFileSave.cs`
    // body (c3198 / a20-101, linked by `WorldGenParityHarness.csproj:17`):
    // `SaveFileFormatHeader`/`SaveHeaderPointers` hardcode `writer.Write(326)`
    // (`:47`/`:84`) and the flags tail omits `noSpidersSeed`, while 1.4.6.2's
    // `WorldFile.cs:1191`/`:1228` write `329` and `:1446` writes
    // `Main.noSpidersSeed`. The fixture is the genuine C#-generated world the
    // ROADMAP row asks for up to that version skew, but it is NOT
    // byte-comparable with the port's generator (the port draws xorshift64,
    // not Knuth; research/35 #5), so this test pins what IS comparable: the
    // port decodes every section, and re-writes the TILE section byte-identical
    // (the tile codec is stream-independent — S1-J-3 proved the same for the
    // golden fixture). The algorithm-level parity proof (the port's tile_runner
    // vs the verbatim C# TileRunner fed the port's stream) lives in
    // worldgen/tile_runner.rs::s1_a_7_the_tile_runner_matches_the_csharp_differential.

    /// The C#-generated world (real genRand, seed 42), written by
    /// tools/WorldGenParityHarness REAL mode. STALE v326 1.4.5.8-era output
    /// (the linked `tools/WldFixtureHarness/Generated/WorldFileSave.cs:47/:84`
    /// hardcode 326; `tools/WorldGenParityHarness/Program.cs:209` stamps the old
    /// generator version): 1.4.6.2's `SaveFileFormatHeader:1191`/
    /// `SaveHeaderPointers:1228` write 329; regen with
    /// `dotnet run --project tools/WorldGenParityHarness -- assets/test real 42`
    /// AFTER `tools/WldFixtureHarness/Generated/*.cs` is refreshed from the
    /// current `decompiled/` (c3198 follow-up; cross-file).
    const PARITY_REAL_WLD: &[u8] = include_bytes!("../../../../assets/test/parity_real.wld");

    #[test]
    fn s1_a_7_the_csharp_generated_world_decodes_and_rewrites_tiles() {
        let loaded = parse_with_sections(PARITY_REAL_WLD).expect("the C#-generated world parses");
        let w = &loaded.world;
        assert_eq!((w.width, w.height), (200, 400));
        assert_eq!(w.name, "S1A7Parity");
        // STALE-FIXTURE marker (c3198 / a20-101): the fixture is the
        // 1.4.5.8-era v326 harness output (`WorldFileSave.cs:47`/`:84` still
        // hardcode 326); 1.4.6.2's `WorldFile.cs:1191`/`:1228` write 329, the
        // port's writer stamps FORMAT_VERSION 329 and its LoadWorld ceiling is
        // 329 (`:721`). A refreshed fixture must expect 329; until the
        // cross-file harness refresh lands this test pins the historical v326
        // artifact.
        assert_eq!(loaded.version, 326);
        // The runner painted ore (7), mud (59) and carved pockets — the world is
        // not the all-stone input.
        assert!(w.tiles.iter().any(|t| t.active() && t.kind == 7), "ore placed");
        assert!(w.tiles.iter().any(|t| t.active() && t.kind == 59), "mud placed");
        assert!(w.tiles.iter().any(|t| !t.active()), "pockets carved");
        // Re-write: the tile section (index 2) is byte-identical — the tile codec
        // is stream-independent, exactly as S1-J-3 proved for the golden fixture.
        let bag = loaded.sections.clone();
        let rewritten = to_bytes(w, &bag, 1).expect("re-write");
        let f = section_bodies(PARITY_REAL_WLD);
        let r = section_bodies(&rewritten);
        assert_eq!(f[2], r[2], "the tile section must re-write byte-identical to the C#");
    }

    // --- a15-wld03-7: witnesses for the post-load fix block ------------------
    // (`WorldFile.cs:1084-1165` + `WorldGen.cs:53096-53181`, `:64514-64548`).
    // The block mutates every loaded world but produced no byte stream of its
    // own, so the golden fixtures could not see it before these tests.

    /// `WorldFile.ConvertOldTileEntities` (`WorldFile.cs:1084-1165`): a legacy
    /// 2x3 mannequin (128) becomes the framed 470 tile plus a DisplayDoll
    /// entity, and a 3x3 rack (334) becomes 471 plus a WeaponsRack carrying the
    /// legacy item's type/prefix (`:1143-1162`).
    #[test]
    fn a15_wld03_7_convert_old_tile_entities_rewrites_mannequins_and_racks() {
        use crate::tile_entities::{TeData, TeKind};
        let mut world = World::new("OldTiles".into(), 30, 30);
        for k in 0..2 {
            for l in 0..3 {
                let i = world.index(10 + k, 10 + l);
                world.tiles[i] = tile(128, 0, 0);
            }
        }
        // The legacy rack stores its 3x3 at 18-px frames, so only the
        // top-left cell satisfies the C# anchor test (`frameY == 0 &&
        // frameX % 54 == 0`, `WorldFile.cs:1097`). An all-zero grid would
        // make all nine cells anchors, and the C# rewrites the whole 3x3 for
        // EVERY anchor (there is no de-dup between the scan and the rewrite),
        // so the later anchors would overwrite the grid back to zeros.
        for m in 0..3 {
            for n in 0..3 {
                let i = world.index(20 + m, 20 + n);
                world.tiles[i] = tile(334, (m as i16) * 18, (n as i16) * 18);
            }
        }
        // `frameX4 = 5200` -> item type 100 (`frameX4 % 5000 - 100`,
        // `WorldFile.cs:1147-1148`); `frameX5 = 10000` -> prefix 0 (`:1149`,
        // the `>= 25000` arm absent). 5100 would decode to type 0.
        let i = world.index(20, 21);
        world.tiles[i].frame_x = 5200;
        let i = world.index(21, 21);
        world.tiles[i].frame_x = 10000;

        let mut old_rack_items = Vec::new();
        convert_old_tile_entities(&mut world, &mut old_rack_items);

        for k in 0..2 {
            for l in 0..3 {
                let t = world.tiles[world.index(10 + k, 10 + l)];
                assert_eq!(
                    (t.kind, t.frame_x, t.frame_y),
                    (470, 0, 0),
                    "mannequin cell ({k},{l}): frameY is untouched by the rewrite"
                );
            }
        }
        let doll = world.tile_entities.get_at(10, 10).expect("doll entity");
        assert_eq!(doll.kind, TeKind::DisplayDoll);
        for m in 0..3 {
            for n in 0..3 {
                let t = world.tiles[world.index(20 + m, 20 + n)];
                assert_eq!(
                    (t.kind, t.frame_x, t.frame_y),
                    (471, (m as i16) * 18, (n as i16) * 18),
                    "rack cell ({m},{n})"
                );
            }
        }
        let rack = world.tile_entities.get_at(20, 20).expect("rack entity");
        assert_eq!(rack.kind, TeKind::WeaponsRack);
        assert!(
            matches!(&rack.data, TeData::Item(Some(i)) if i.kind == 100 && i.prefix == 0),
            "the legacy rack item is re-created: {:?}",
            rack.data
        );
        assert_eq!(old_rack_items, vec![(20, 20, 100, 0)]);
    }

    /// c29674 / c29675: the old weapons-rack item runs `item.SetDefaults(type)`
    /// (`Item.cs:40853-40864` -> `netDefaults` `:1206-1362`), not a u16 clamp:
    /// `frameX4 = 5099` decodes to type `-1`, which is Gold Pickaxe 3521.
    /// `frameX5 = 25043` takes the `>= 25000` arm -> prefix 43, and the raw
    /// int pair rides `old_rack_items` for the app-side `Item.Prefix` roll.
    #[test]
    fn c29674_old_rack_negative_type_maps_through_net_defaults() {
        use crate::tile_entities::{TeData, TeKind};
        let mut world = World::new("Rack".into(), 30, 30);
        for m in 0..3 {
            for n in 0..3 {
                let idx = world.index(10 + m, 10 + n);
                world.tiles[idx] = tile(334, (m as i16) * 18, (n as i16) * 18);
            }
        }
        let i_10_11 = world.index(10, 11);
        world.tiles[i_10_11].frame_x = 5099; // % 5000 - 100 = -1
        let i_11_11 = world.index(11, 11);
        world.tiles[i_11_11].frame_x = 25043; // - 25000 = 43
        let mut old_rack_items = Vec::new();
        convert_old_tile_entities(&mut world, &mut old_rack_items);
        let rack = world.tile_entities.get_at(10, 10).expect("rack entity");
        assert_eq!(rack.kind, TeKind::WeaponsRack);
        assert!(
            matches!(&rack.data, TeData::Item(Some(i)) if i.kind == 3521 && i.prefix == 43 && i.stack == 1),
            "type -1 via netDefaults is 3521 (Gold Pickaxe): {:?}",
            rack.data
        );
        assert_eq!(old_rack_items, vec![(10, 10, -1, 43)]);
    }

    /// `TEDisplayDoll.SetInventoryFromMannequin` (`TEDisplayDoll.cs:872-889`)
    /// through `WorldFile.ConvertOldTileEntities` (`WorldFile.cs:1114-1135`):
    /// the three legacy `frameX` rows encode `style * 100 + row`, and the slot
    /// tables (`crate::armor_slots`, generated from `Main.cs:7018-7035`) turn
    /// them back into the three armour items (`a15-wld02-3`).
    #[test]
    fn a15_wld02_3_mannequin_armour_is_restored_from_the_frames() {
        use crate::tile_entities::{TeData, TeKind};
        let mut world = World::new("Mannequin".into(), 30, 30);
        for k in 0..2 {
            for l in 0..3 {
                let i = world.index(10 + k, 10 + l);
                world.tiles[i] = tile(128, 0, 0);
            }
        }
        // The C# reads the LEFT column's three rows before the rewrite
        // (`WorldFile.cs:1114-1116`); style 1/2/3 are Copper Helmet (89),
        // Iron Chainmail (81) and Silver Greaves (78) — the item ids whose
        // cases assign headSlot 1 / bodySlot 2 / legSlot 3
        // (`Item.cs` cases 89/81/78), i.e. `Main.Initialize_Items`.
        let i0 = world.index(10, 10);
        world.tiles[i0].frame_x = 100;
        let i1 = world.index(10, 11);
        world.tiles[i1].frame_x = 200;
        let i2 = world.index(10, 12);
        world.tiles[i2].frame_x = 300;

        let mut old_rack_items = Vec::new();
        convert_old_tile_entities(&mut world, &mut old_rack_items);

        let doll = world.tile_entities.get_at(10, 10).expect("doll entity");
        assert_eq!(doll.kind, TeKind::DisplayDoll);
        let TeData::DisplayDoll { equip, .. } = &doll.data else {
            panic!("doll payload: {:?}", doll.data);
        };
        assert_eq!(
            (
                equip[0].map(|i| i.kind),
                equip[1].map(|i| i.kind),
                equip[2].map(|i| i.kind)
            ),
            (Some(89), Some(81), Some(78)),
            "head/shirt/legs restored from the legacy frames: {equip:?}"
        );
        assert!(equip[3..].iter().all(Option::is_none), "no extra slots");
    }

    /// A09-0014 / `WorldFile.cs:747` + `:1130-1163`: the parser's
    /// `ConvertOldTileEntities` runs before the app applies the file's
    /// TileEntities section (`tile_entities::apply_loaded` replaces the books).
    /// The carried `old_tile_entities` re-placed after `apply_loaded` restore
    /// the mannequin doll (armour intact) and the item-less rack.
    #[test]
    fn a09_0014_old_tile_entities_survive_tile_entities_apply_loaded() {
        use crate::tile_entities::{TeData, TeKind};
        let mut world = World::new("OldWipe".into(), 40, 40);
        // Mannequin 2x3 with Copper Helmet / Iron Chainmail / Silver Greaves.
        // Only (10, 10) is an anchor (`frameY == 0`, frameX % 100 == 0): the
        // right-hand top cell uses frameX 54 (not 0/36 mod 100), the lower
        // rows have frameY != 0.
        for k in 0..2 {
            for l in 0..3 {
                let i = world.index(10 + k, 10 + l);
                world.tiles[i] = tile(128, if k == 0 { 0 } else { 54 }, (l as i16) * 18);
            }
        }
        let i = world.index(10, 10);
        world.tiles[i].frame_x = 100;
        let i = world.index(10, 11);
        world.tiles[i].frame_x = 200;
        let i = world.index(10, 12);
        world.tiles[i].frame_x = 300;
        // Item-less rack 3x3: frameX 18*m, frameY 18*n (no legacy item rows).
        for m in 0..3 {
            for n in 0..3 {
                let i = world.index(20 + m, 20 + n);
                world.tiles[i] = tile(334, (m as i16) * 18, (n as i16) * 18);
            }
        }
        let mut old_rack_items = Vec::new();
        let carried = convert_old_tile_entities(&mut world, &mut old_rack_items);
        assert!(old_rack_items.is_empty(), "item-less rack has no item payload");
        assert_eq!(carried.len(), 2, "doll + item-less rack carried");
        assert_eq!(
            world.tile_entities.get_at(10, 10).map(|e| e.kind),
            Some(TeKind::DisplayDoll)
        );
        assert_eq!(
            world.tile_entities.get_at(20, 20).map(|e| e.kind),
            Some(TeKind::WeaponsRack)
        );

        // The app load's step: `LoadTileEntities` replaces the books with the
        // file section's records (none here) — this is what used to wipe them.
        sections::tile_entities::apply_loaded(&mut world, &[]);
        assert!(
            world.tile_entities.get_at(10, 10).is_none(),
            "fixture: apply_loaded wiped the books"
        );
        assert!(world.tile_entities.get_at(20, 20).is_none());

        // A09-0014 fix: re-place the carried converted entities.
        apply_old_tile_entities(&mut world, &carried);
        let doll = world.tile_entities.get_at(10, 10).expect("doll restored");
        assert_eq!(doll.kind, TeKind::DisplayDoll);
        let TeData::DisplayDoll { equip, .. } = &doll.data else {
            panic!("doll payload: {:?}", doll.data);
        };
        assert_eq!(
            (
                equip[0].map(|i| i.kind),
                equip[1].map(|i| i.kind),
                equip[2].map(|i| i.kind)
            ),
            (Some(89), Some(81), Some(78)),
            "mannequin armour survives the apply_loaded rebuild"
        );
        let rack = world.tile_entities.get_at(20, 20).expect("rack restored");
        assert_eq!(rack.kind, TeKind::WeaponsRack);
        assert!(
            matches!(&rack.data, TeData::Item(None)),
            "empty rack restored with the empty item slot: {:?}",
            rack.data
        );
    }

    /// `WorldFile.ClearTempTiles` (`WorldFile.cs:633-645`) through the
    /// `KillTile` tail (`WorldGen.cs:64514-64548`): the 127/504 block is
    /// cleared, while the wall, the liquid (with its kind), the actuator bit
    /// and the wall coatings survive (`a15-wld03-4`).
    #[test]
    fn a15_wld03_7_clear_temp_tiles_keeps_wall_liquid_and_actuator() {
        let mut world = World::new("Temps".into(), 20, 20);
        let idx = world.index(8, 8);
        world.tiles[idx] = Tile {
            kind: 127,
            wall: 5,
            wall_frame: 0x12,
            liquid: 200,
            frame_x: 36,
            frame_y: 18,
            flags: FLAG_ACTIVE
                | FLAG_ACTUATOR
                | FLAG_INACTIVE
                | FLAG_LIQUID_LAVA
                | FLAG_HALF_BRICK,
            ..tile(0, 0, 0)
        };
        world.set_extras_at(idx, 0xE5); // echo 0x20 + invisible 0x40 + fullbright 0x80 + paint 5
        world.set_frame_number(idx, 3);
        // A normal block next to it must be untouched.
        let keep = world.index(9, 8);
        world.tiles[keep] = tile(5, 0, 0);

        clear_temp_tiles(&mut world);

        let t = world.tiles[idx];
        assert_eq!((t.kind, t.frame_x, t.frame_y), (0, -1, -1), "block cleared");
        assert!(!t.active(), "no longer active");
        assert_eq!((t.wall, t.wall_frame), (5, 0x12), "wall + frame survive");
        assert_eq!(t.liquid, 200, "liquid amount survives");
        assert!(t.flags & FLAG_ACTUATOR != 0, "KillTile never clears the actuator");
        assert!(t.flags & FLAG_LIQUID_LAVA != 0, "liquid kind survives");
        assert!(t.flags & FLAG_INACTIVE == 0, "inactive cleared");
        assert!(t.flags & FLAG_HALF_BRICK == 0, "half-brick cleared");
        assert_eq!(world.frame_number(idx), 0, "frameNumber(0)");
        assert_eq!(world.extras_at(idx), 0xC5, "only the block Echo coat clears");
        assert_eq!(world.tiles[keep].kind, 5, "non-temp tiles untouched");
    }

    /// `WorldGen.FixHeart` / `DestroyHeart` (`WorldGen.cs:53111-53181`): an
    /// unsupported heart is destroyed, a one-sided support is healed into the
    /// empty cell, and the healed support survives (`a15-wld03-3`).
    #[test]
    fn a15_wld03_7_fix_heart_heals_and_destroys() {
        // Unsupported: all four heart cells die.
        let mut world = World::new("Hearts".into(), 100, 100);
        for k in 0..2 {
            for l in 0..2 {
                let i = world.index(50 + k, 50 + l);
                world.tiles[i] = tile(12, 0, 0);
            }
        }
        fix_hearts(&mut world);
        for k in 0..2 {
            for l in 0..2 {
                assert!(
                    !world.tiles[world.index(50 + k, 50 + l)].active(),
                    "unsupported heart cell ({k},{l}) destroyed"
                );
            }
        }

        // One-sided support: (55,52) is air, (56,52) is stone -> the heal
        // copies the stone into the empty cell before the support gate.
        for k in 0..2 {
            for l in 0..2 {
                let i = world.index(55 + k, 55 + l);
                world.tiles[i] = tile(12, 0, 0);
            }
        }
        let i = world.index(56, 57);
        world.tiles[i] = tile(1, 0, 0);
        fix_heart(&mut world, 55, 55);
        let healed = world.tiles[world.index(55, 57)];
        assert!(healed.active() && healed.kind == 1, "support healed into the empty cell");
        assert!(world.tiles[world.index(55, 55)].active(), "supported heart kept");
    }

    /// `WorldGen.KillTile`'s reset tail (`WorldGen.cs:64514-64548`): the
    /// actuator bit, the wall (with its coatings) and the liquid survive;
    /// half-brick, slope, block paint and the variant row clear on an interior
    /// tile (`TileFrame`'s `tile.slope(0)` at `WorldGen.cs:82851`, `a15-wld03-4`).
    #[test]
    fn a15_wld03_7_kill_tile_reset_preserves_actuator_and_clears_variant() {
        let mut world = World::new("Kill".into(), 20, 20);
        let idx = world.index(8, 8);
        let mut t = tile(5, 100, 100);
        t.wall = 9;
        t.wall_frame = 0x21;
        t.liquid = 120;
        t.flags |= FLAG_ACTUATOR | FLAG_INACTIVE | FLAG_LIQUID_HONEY;
        t.set_slope(3);
        t.set_paint(7);
        world.tiles[idx] = t;
        world.set_extras_at(idx, 0x20 | 0x40); // block Echo coat + invisibleWall
        world.set_frame_number(idx, 2);

        kill_tile_reset(&mut world, idx);

        let t = world.tiles[idx];
        assert_eq!((t.kind, t.frame_x, t.frame_y), (0, -1, -1));
        assert!(t.flags & FLAG_ACTUATOR != 0, "actuator preserved");
        assert!(t.flags & FLAG_INACTIVE == 0, "inactive cleared");
        assert!(t.flags & FLAG_LIQUID_HONEY != 0, "liquid kind preserved");
        assert_eq!((t.wall, t.wall_frame), (9, 0x21), "wall preserved");
        assert_eq!(t.liquid, 120, "liquid preserved");
        assert_eq!((t.slope(), t.paint()), (0, 0), "slope + block paint cleared");
        assert_eq!(world.extras_at(idx), 0x40, "only the Echo coat clears");
        assert_eq!(world.frame_number(idx), 0, "frameNumber(0)");
    }

    /// `WorldGen.TileFrame`'s 5-tile border guard (`WorldGen.cs:82839`):
    /// `KillTile`'s `SquareTileFrame(i, j)` (`:64548`) -> `TileFrame` returns
    /// before the inactive cell's `tile.slope(0)` (`:82851`), so a border
    /// break keeps the slope while `KillTile` itself still clears the block
    /// paint (`ClearBlockPaintAndCoating`, `:64518`) (c3199 / a20-102).
    #[test]
    fn a15_wld03_7_kill_tile_reset_keeps_slope_at_the_tileframe_border() {
        let mut world = World::new("KillBorder".into(), 20, 20);
        let idx = world.index(5, 5);
        let mut t = tile(5, 100, 100);
        t.set_slope(3);
        t.set_paint(7);
        world.tiles[idx] = t;

        kill_tile_reset(&mut world, idx);

        let t = world.tiles[idx];
        assert_eq!((t.kind, t.frame_x, t.frame_y), (0, -1, -1));
        assert_eq!(t.slope(), 3, "TileFrame's border guard keeps the slope");
        assert_eq!(t.paint(), 0, "block paint still clears in KillTile");
        assert!(!t.active(), "block cleared");
    }

    /// F363 / a20-090..a20-097: the shard's C# anchors name the restored
    /// 1.4.6.2 tree (WorldFile.cs SaveWorldFlags 1255-1448, LoadWorldFlags
    /// 2007-2545, SetTempToOngoing 1056-1082, TreeTopsInfo.cs 42-63). Locks
    /// the corrected line numbers so a 1.4.5.8-era anchor cannot drift back.
    #[test]
    fn f363_the_shard_anchors_are_pinned_to_the_restored_tree() {
        let src = include_str!("mod.rs");
        // Stop before this test so the anchor literals below cannot satisfy
        // their own `contains` checks.
        let src = &src[..src
            .find("fn f363_the_shard_anchors_are_pinned_to_the_restored_tree")
            .expect("the lock test is in this file")];
        for anchor in [
            "WorldFile.cs:1397",
            "WorldFile.cs:1424",
            "WorldFile.cs:1425",
            "WorldFile.cs:1409-1411",
            ":1430",
            "WorldFile.cs:1432",
            ":1426-1432",
            "seven-flag slime widening",
            "SaveWorldFlags:1258-1266",
            "LoadWorldFlags:2040-2047",
            "DD2Event.cs:152-157",
            "DD2Event.cs:159-171",
            "WorldFile.cs:1255-1358",
            "LoadWorldFlags:2261-2276",
            "LoadWorldFlags:2106",
            "SaveWorldFlags:1287-1288",
            "SaveWorldFlags:1329-1331",
            ":1386-1389",
            "SetTempToOngoing:1073-1075",
            "SetOngoingToTemps:160-162",
            "SaveChests:1632",
            "SaveSigns:1704",
            "SaveNPCs:1729",
            "SaveTileEntities:3364",
            "SaveWeightedPressurePlates:3421",
            "SaveTownManager:3447",
            "SaveBestiary:3458",
            "SaveCreativePowers:3474",
            "TreeTopsInfo.cs:42-63",
            "TreeTopsInfo.cs:44",
            "ItemID.cs:1072",
            "WorldFile.cs:810-865",
            "WorldGen.cs:88489-88491",
            "WorldFile.cs:2841-2860",
            "WorldGen.cs:536-574",
            "WorldManifest.cs:50-53",
            "NPC.cs:6826-6837",
            "CreateMetadata:607",
            "SaveWorldTiles:1450-1630",
            "LoadWorldTiles:2547-2752",
            ":2157-2159",
            ":2370-2373",
        ] {
            assert!(src.contains(anchor), "1.4.6.2 anchor missing: {anchor}");
        }
        for stale in [
            ["SaveWorldFlags:", "1240-1249"],
            ["LoadWorldFlags:", "2020"],
            ["WorldFile.cs:", "1379"],
            ["DD2Event.cs:", "151-156"],
            ["DD2Event.cs:", "158-170"],
            ["SetTempToOngoing:", "1057-1059"],
            ["SaveWorldFlags:", "1315-1317"],
            ["TreeTopsInfo.cs:", "47-68"],
            ["ItemID.cs:", "1303"],
            ["WorldFile.cs:", "1238-1341"],
            // F401 / c3196: the later-shard 1.4.5.8 anchors replaced in this bin.
            ["Main.cs:", "64488-64514"],
            ["WorldFile.cs:", "1253-1268"],
            ["WorldFile.cs:", "1326-1327"],
            [":", "2144"],
            ["WorldFile.cs:", "1305"],
            [":", "2109"],
            ["WorldFile.cs:", "1392-1394"],
            [":", "2357-2367"],
            ["WorldFile.cs:", "1407-1408"],
            [":", "2417-2431"],
            ["WorldFile.cs:", "1409-1415"],
            [":", "2433-2451"],
        ] {
            let stale = stale.concat();
            assert!(!src.contains(stale.as_str()), "stale 1.4.5.8 anchor returned: {stale}");
        }
    }

}
