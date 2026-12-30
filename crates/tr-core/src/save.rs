//! Native save format (`TRWLD`) for generated worlds.
//!
//! Deliberately tiny and lossless for everything the renderer needs: header fields,
//! the frame-importance bitset and the full 14-byte tile struct, RLE-compressed per
//! row. The original `.wld` writer is a much larger job; this format exists so the
//! generator can persist a world under `Documents/My Games/Terrustaria`.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};

use crate::tile::Tile;
use crate::tile_entities::TileEntities;
use crate::wiring::WireState;
use crate::world::World;

const MAGIC: &[u8; 8] = b"TRWLD01\0";
/// v2 added `moon_type`/`moon_phase`; v1 files still load with 0/0. v3 added
/// the sparse paint/coating extras; v4 appended the two dial cooldown bytes;
/// v5 appended the bed spawn (a port-only `.trwld` extension: the vanilla
/// keeps it in the *player* file's `spX/spY` arrays, `Player.cs:55607-55608`
/// — read back `:56331-56332` — and writes only `spawnTileX/Y` to the world
/// file, `WorldFile.cs:1287-1288`; the port's single-player world save
/// carries it world-side, `World::bed_spawn`);
/// v6 appended the world
/// flags block (the C# `SaveWorldFlags` progression subset, `WorldFile.cs:1255-1448`),
/// the wire side table and the tile entities (`SaveTileEntities`, `WorldFile.cs:3364`)
/// and the world chests (`SaveChests`, `WorldFile.cs:1632-1702`). The v6 tail on this
/// branch instead carries the classic secret-seed flags (`World.seeds` — the
/// `SaveWorldFlags` byte block, `WorldFile.cs:1255-1267`, as the port's own u16
/// bitmask; the C# `.wld` stores the nine booleans and re-derives the seed from the
/// stored seed *text*), so the v6 block below is re-assembled as v7. v8 appended the
/// banner kill counts (`BannerSystem.Save`, `BannerSystem.cs:172-186`); v9 appended the
/// bestiary kill counts (`NPCKillsTracker.Save`, `NPCKillsTracker.cs:60-71`); v10 appended
/// the town NPCs (`SaveNPCs`'s block B, `WorldFile.cs:1740-1761`); v11 appended the
/// saved ore tiers (`WorldGen.SavedOreTiers`, the C#'s world-flags bytes,
/// `WorldFile.cs:1332-1334` + `:1405-1408`).
/// v12 appended the two secret-seed bitmasks (the classic `World.seeds` u16
/// — the `SaveWorldFlags` nine booleans, `WorldFile.cs:1255-1267` — and the
/// M5-SEED-2 `World.micro_seeds` u64); the C# `.wld` stores the nine
/// booleans in the flags block and re-derives the micro seeds from the seed
/// text, so the port carries both as its own tail block.
/// v13 appended the signs and the weighted pressure plates (`LoadSigns` /
/// `LoadWeightedPressurePlates`, `WorldFile.cs:2862-2905` / `:3435-3445`).
/// Both are `World` fields the port already loaded from the C# `.wld`
/// (M6-SAVE-1), so a `.trwld` round trip used to drop them.
/// v15 appended `NPC.downedQueenSlime` (`WorldFile.cs:1413`'s flags byte —
/// the Queen Slime's stock gate, `Chest.cs:3431-3434`, reads it; S1-F-16); a
/// pre-v15 file loads with the flag down.
/// v14 appended the rain event's triple (`Main.raining`/`rainTime`/
/// `maxRaining` — the C#'s flag block writes the save-time snapshot
/// `_tempRaining`/`_tempRainTime`/`_tempMaxRain`, `WorldFile.cs:1329-1331`,
/// and `SetOngoingToTemps` `:159-162` restores it on load, `cloudAlpha` :=
/// `maxRaining`); a pre-v14 file loads with the event off, which is also
/// what the vanilla does for a world saved before the rain block existed.
/// v16 appended the five surface-background style bytes (`WorldGen.corruptBG`
/// / `jungleBG` / `hallowBG` / `crimsonBG` at `WorldFile.cs:1336-1340` and
/// `mushroomBG` at `:1392`) that the `DrawSurfaceBG_*` variants resolve their
/// `Background_<id>` sheets from; a pre-v16 file loads the `setBG` defaults.
/// v18 appended the three town-pet license world flags (`NPC.boughtCat` /
/// `boughtDog` / `boughtBunny`, `WorldFile.cs:1409-1411`) the 4829/4830/4910
/// Pet License use-unlocks raise (W4-g87); a pre-v18 file loads them false.
/// v18 also carries the three remaining surface style bytes (`snowBG`/
/// `desertBG`/`oceanBG`, `WorldFile.cs:1338`/`:1341-1342`, the W4-g71 lane)
/// and the whole fixed BG/flag/identity head (batch-M); a pre-v18 file loads
/// those three at the slot-0 defaults. The land-MD 115-byte head supersedes
/// batch-M's 107-byte head (Lead arbitration v615 / f43b) — see the writer.
/// The 107-byte batch-M layout **never shipped**: every v18 file on disk
/// carries the 115-byte head, so `VERSION` 24 does not need a separate
/// sentinel to tell the two shapes apart.
/// v18 also appended `Main.dungeonX/dungeonY` (`Main.cs:1214-1216`, the C#'s
/// flags block `WorldFile.cs:1296-1297`) — the dungeon entrance anchor the
/// Plantera bulb event reads (W4-c31 jungle residuals); a pre-v18 file loads
/// 0/0. v18 appended the packed framing variants (`World::variants`, the
/// runtime `Tile.bTileHeader2` bits 4-7, `Tile.cs:464-482`) as a dense
/// `width*height` byte block (W4-d109, the save half of S1-A-3). The C#
/// `.wld` never serializes these bits (`SaveWorldTiles` `WorldFile.cs:1450-1629`),
/// so this is a port-only persistence: a v18 load restores them and sets
/// `World::variants_from_save`, and the full-world framing passes reuse the
/// stored values (`TileFrame`/`WallFrame` resetFrame:false) instead of
/// re-rolling. A pre-v18 file loads with the `World::new` zeros and re-rolls.
/// v19 appended `World.game_mode` (`Main.GameMode` — `SaveWorldFlags` writes
/// it first, `WorldFile.cs:1255-1257`, and `LoadWorldFlags` reads it back,
/// `WorldFile.cs:2011`) to the fixed header after the size block; a pre-v19 file reads as
/// 0/Classic, which is exactly what the port used to hard-code (K5-1).
/// v20 appended the per-world Journey powers (`IPersistentPerWorldContent`
/// `SaveToWorld`/`LoadFromWorld` — the `.wld`'s section 11,
/// `WorldFile.SaveCreativePowers:3474`): freeze-time/freeze-rain/freeze-wind/
/// stop-biome-spread toggles, the time-rate and difficulty sliders. The
/// `.trwld` save path used to drop them (only the `.wld` wrote the section),
/// so a reload reset every per-world power; a pre-v20 file loads none
/// (`CreativePowers::new` defaults) — exactly the pre-section vanilla arm.
/// v21 appended the Angler's per-day state (`WorldFile.cs:1346-1350`'s
/// `anglerWhoFinishedToday` count+names plus the port's SP-collapsed
/// `anglerQuestFinished`/`anglerQuestTurnedIn` booleans, D5-1). The `.wld`
/// recovers the finished flag by deriving it from the name list after
/// `LoadWorld` (`WorldGen.cs:6779-6782`); the port-native file had no list at
/// all, so a reload of a port world forgot today's hand-in. A pre-v21 file
/// loads the empty/false set (the pre-section vanilla arm, and the `App::new`
/// derive still runs for whichever list it has).
/// v22 appended the `SaveWorldFlags` boolean tail the port had World fields
/// for but never wrote: `savedWizard`/`savedStylist`/`savedTaxCollector`/
/// `savedGolfer`/`savedBartender` (`WorldFile.cs:1311,1353-1355,1390`) and the
/// eight `unlocked*Spawn` seller unlocks (`:1416-1423`, T21-2). A pre-v22 file
/// loads them false — the vanilla's own reset arm — and, crucially, the new
/// tail rides AFTER v21's Angler section so every already-written v21 file
/// still parses byte-for-byte.
/// v22 appended the listing flags the world-select cards read without the
/// tile body (K5-9/K5-10): the classic seed bitmask (`World.seeds`, the C#'
/// `WorldFileData` `ZenithWorld`/`DrunkWorld`/`ForTheWorthy`/`NotTheBees`/
/// `Anniversary`/`DontStarve`/`RemixWorld`/`NoTrapsWorld`/`SkyblockWorld`
/// nine booleans), the hardmode flag, the world evil and the Moon Lord
/// defeat. These already ride the v6/v7 flags block after the tiles, but the
/// listing only reads the fixed header prefix; the C# `.wld` writes them in
/// `SaveWorldFlags` before the tiles, so a pre-v22 `.trwld` lists the
/// defaults (all-false seeds, Classic evil, no hardmode/completion).
/// v23 appends the two world dates the Select World card renders — the
/// `WorldFileData.CreationTime` and `LastPlayed` `DateTime.ToBinary` longs
/// (`WorldFile.cs:1267-1268`, load reads `:303-326` — FromBinary at `:305`
/// and `:317`) — to the fixed prefix.
/// They already ride the v18 identity block, but that block sits after the
/// tile body; the listing only reads the 8 KiB prefix, so it could not see
/// them and fell back to the filesystem stamps. The C# loader's own fallback
/// is `File.GetCreationTime(file)` (local time, `:307-314`) and
/// `File.GetLastWriteTimeUtc(file)` (UTC, `:319-326`), which the listing keeps
/// for pre-v23 files.
///
/// v23 appended the remaining `SaveWorldFlags` world-tail state (T21-3/T21-4)
/// that the port had `World` fields for but never wrote: `cloudBGActive`
/// (`WorldFile.cs:1343`), `numClouds`/`windSpeedTarget` (`:1344-1345`), the
/// cultist delay (`:1357`), the party quad + celebrant list (`:1378-1385`), the
/// lantern quad (`:1398-1401`), the 13 tree-top variations (`TreeTopsInfo.cs:
/// 47-54`), the two `*ForToday` force-season bools (`:1403-1404`) and the
/// world-generation manifest string (`:1447`). The section is appended after
/// v22's fixed 13-byte tail — v22's header 5 + tail 13 layout is untouched —
/// and ends with a `u32` block-length footer so the test-only downgrade can
/// peel it without parsing. A pre-v23 file keeps the `World::new` defaults.
///
/// v24 replaced the tile body: the v2..v23 row-major RLE stored each run as a
/// full 14-byte `Tile` + a `u16` count and ranked tiles by whole-`Tile`
/// equality, so the baked `frame_x/frame_y`/wall-frame bytes broke nearly
/// every run (9.24 B/tile measured on a real world). The body is now the
/// vanilla `SaveWorldTiles` record stream (`WorldFile.cs:1450-1629`,
/// `wld::sections::tiles::write`) — column-major chained headers with
/// `Tile.isTheSameAs` batching (`wld::load_tiles` on the read side) — which
/// reproduces the C# 0.58 B/tile. Frames of non-important tiles are not in
/// the stream (the C# never writes them); a v24 load leaves them at the
/// `-1` recompute sentinel and `framing::frame_world`/`frame_walls` rebuild
/// them exactly as a generated world or a `.wld` load does. The v18 dense
/// `World::variants` block is dropped (the C# runtime bits are not
/// serialized either; `frame_world`'s seed-pinned re-roll restores the same
/// values), and the v<=23 reader keeps the old row-major layout.
///
/// The App-side tables that used to be missing all ride `WorldSide` now: the
/// per-world Journey powers (v20 `creative_powers`), the TownManager rooms
/// (`WorldFile.cs:3447-3451`, v28 `town_rooms`) and the bestiary sights/chats
/// (`SaveBestiary` `WorldFile.cs:3458-3462`, v28 `bestiary_sights`/
/// `bestiary_chats`), each filled and restored by the app save path
/// (`tr-app/src/app/saveglue.rs`, `tr-app/src/app/mod.rs`).
/// `Main.weatherCounter` is re-armed on every load (`WorldFile.cs:777`), so it
/// is intentionally not a file field (L1-7 closes the live re-arm instead).
/// The `SaveWorldFlags` event snapshot (`_tempSandstorm*`/`_tempParty*`/
/// `_tempLanternNight*`, `WorldFile.cs:1378-1389`, `:1398-1401`) is written
/// both by the C# and by the port's v23 `write_flags_v23`/`read_flags_v23`
/// tail (S1-J-7).
/// The on-disk format version. v24 has always carried the 115-byte v18 UNION
/// head: the 107-byte batch-M layout never shipped, so the head is not gated
/// on a separate sentinel/version (the seven v18 witnesses pin 115).
/// v25 narrows the v23 `numClouds` world-tail field to the C# `short`
/// (`WorldFile.cs:1344` `writer.Write((short)Main.numClouds)`, read
/// `:2171` `ReadInt16`); a v24 file keeps the old 4-byte `i32`.
/// v26 widens the town-NPC `variation_index` per-record field to the C#
/// full `int32` (`WorldFile.cs:1758` `writer.Write(nPC.townNpcVariationIndex)`);
/// a pre-v26 record keeps the port's original clamped byte.
/// v27 appends the `homeless_despawn` byte to each town-NPC record
/// (`WorldFile.cs:1760`); a pre-v27 record reads it as false.
/// v28 appends the shimmered town-NPC index list (`SaveNPCs` block A,
/// `WorldFile.cs:1731-1739` `NPC.ShimmeredTownNPCs`; `LoadNPCs` `:2920-2927`)
/// to the v23 world tail, before the seed text; a pre-v28 `.trwld` loads an
/// empty list (the `.wld` path always carried it in `data.npcs.shimmered`).
/// v29 appends the stable `Npc.uid` (`u32`) to each town-NPC record so the
/// saved native party-celebrant list (written as uids) keeps naming the same
/// NPCs after a load (A09-0156); a pre-v29 record reads 0.
/// v30 appends the `Main.noSpidersSeed` byte (`WorldFile.cs:1446`, read
/// `:2537`) to the v23 world tail after the two force-season bytes; a pre-v30
/// file re-derives it from the v12 micro-seed mask (A09-0214).
pub const VERSION: u32 = 30;

/// The v7+ sections' payload — the world chests, the banner kill counts, the
/// bestiary kill counts and the town NPCs. New sections grow this struct
/// rather than the entry points' return tuples.
#[derive(Default)]
pub struct WorldSide {
    pub chests: Vec<ChestRecord>,
    pub banners: Vec<BannerKill>,
    /// `BannerSystem.Save`'s `claimableBanners` half (`BannerSystem.cs:180-185`,
    /// the `version >= 289` load arm `:203-211`) — the claimable-banner pool
    /// the milestone fills (W4-e24). Sparse like `banners`; a pre-v18 file
    /// loads none (the pool starts empty, the C#'s pre-289 reset).
    pub banner_claimable: Vec<BannerClaimable>,
    pub bestiary: Vec<BestiaryKill>,
    pub npcs: Vec<NpcRecord>,
    /// `WorldGen.SavedOreTiers` (`WorldGen.cs:3221-3236`) — seven `i32` metal
    /// tiers; `None` for a file written before v11, whose World carries the
    /// static defaults (the C#'s own reset arm, `WorldFile.cs:2376-2381`).
    pub ore_tiers: Option<[i32; 7]>,
    /// The per-world Journey powers — the same derived records the `.wld`'s
    /// section 11 carries (`tr-app/src/creative.rs::persistent_powers`), kept
    /// here so a `.trwld` reload restores them (v20). The default empty bag
    /// is the pre-section/no-powers arm (`CreativePowers::new`).
    pub creative_powers: crate::wld::sections::creative_powers::WldCreativePowers,
    /// `NPC.ShimmeredTownNPCs` truth indices (`SaveNPCs` block A,
    /// `WorldFile.cs:1731-1739`, load `:2920-2927`), ascending — v28; the
    /// `.wld` codec carries the same list in `data.npcs.shimmered`. Empty for
    /// a pre-v28 file (no shimmered NPCs).
    pub shimmered: Vec<i32>,
    /// `SaveNPCs` block C (`WorldFile.cs:1763-1774`) — the `SavesAndLoads`
    /// passives (the four lunar towers), same records the `.wld` codec keeps
    /// in `data.npcs.towers`; empty for a pre-v28 file.
    pub towers: Vec<TowerRecord>,
    /// `SaveTownManager` (`WorldFile.cs:3447-3451` → `TownRoomManager.Save`)
    /// — the town rooms, the same `(npcID, X, Y)` triples the `.wld` codec
    /// carries in `data.town_rooms`; empty for a pre-v28 file.
    pub town_rooms: Vec<crate::wld::sections::town_rooms::WldTownRoom>,
    /// `SaveBestiary` (`WorldFile.cs:3458-3462` → `BestiaryUnlocksTracker`) —
    /// the two credit-id sets beside the kills in [`WorldSide::bestiary`];
    /// empty for a pre-v28 file.
    pub bestiary_sights: Vec<String>,
    pub bestiary_chats: Vec<String>,
}

/// One `SavesAndLoads` passive NPC (`SaveNPCs` block C, `WorldFile.cs:1763-
/// 1774`): the port's internal `NpcKind` id and the pixel position. A v28
/// `.trwld` carries the list; the `.wld` codec stores the vanilla net id in
/// `WldTower`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TowerRecord {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
}

/// One town NPC — the C# `SaveNPCs` block-B record (`active`, `netID`,
/// `givenName`, `position.X/Y`, `homeless`, `homeTileX/Y`, the variation
/// `BitsByte`, `homelessDespawn`, `WorldFile.cs:1740-1761`). The port stores
/// its own internal kind id (not the netID). `homelessDespawn` is **not**
/// merely a load-validation flag: the C# writes it unconditionally (`:1760`),
/// reads it at `version >= 315` (`:2951-2953`) and the live game uses it as
/// the homeless-despawn trigger (`WorldGen.cs:5097/5119/5131`). v27 persists
/// it as a per-record byte (a pre-v27 record reads false); the app builders
/// (`saveglue.rs`, `worldgen_job.rs`, `mod.rs`, `world_creation.rs`) write it
/// and the `.trwld` restore loop reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct NpcRecord {
    /// The port's internal `NpcKind` id (`npc::NpcKind::to_u16`) — the
    /// vanilla record carries the netID; the port-native file keeps its own
    /// identity, and the town roster's ids round-trip through the same table.
    pub kind: u16,
    /// `NPC.GivenName` (`NPC.cs:6786-6796`); empty = the kind's static name.
    pub given_name: String,
    /// The pixel position (`NPC.position.X/Y`, the f32 pair).
    pub x: f32,
    pub y: f32,
    /// `NPC.homeless` inverted (the record is written once per live town NPC,
    /// which the C# addresses through its `Main.npc` array's townNPC flag).
    pub homeless: bool,
    /// `NPC.homeTileX/Y` while housed.
    pub home_x: i32,
    pub home_y: i32,
    /// `NPC.townNpcVariationIndex` — the C# writes it as a full `int32`
    /// after a `BitsByte` whose bit 0 is the `townNPC` flag
    /// (`WorldFile.cs:1753-1759`), not as a bits 0-2 payload. v26 stores the
    /// full `i32`; a pre-v26 record carries the port's original clamped byte
    /// on the per-record tail, so the license pets' rolled variant survives
    /// the reload.
    pub variation_index: i32,
    /// `NPC.homelessDespawn` (`WorldFile.cs:1760` writer; read at
    /// `version >= 315`, `:2951-2954`) — the homeless-arrival despawn flag.
    pub homeless_despawn: bool,
    /// A09-0156: the port's stable NPC identity (`Npc.uid`, the `NPC.whoAmI`
    /// stand-in). v29 persists it per record so the native party-celebrant
    /// list (written as uids) still names the same NPCs after a load; a
    /// pre-v29 record reads 0 and the load assigns the uid in roster order
    /// like the first tick.
    pub uid: u32,
}

/// One banner's kill count — the C# `BannerSystem.Save` shape (`int32` per
/// banner id, `BannerSystem.cs:172-186`); the port stores the counts sparsely
/// (a `BTreeMap` by banner id) where the vanilla keeps a dense array, so each
/// record carries its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BannerKill {
    pub banner: i32,
    pub kills: i32,
}

/// One banner's claimable count — the C# `BannerSystem.Save`'s
/// `claimableBanners` half (`ushort` per banner id, `BannerSystem.cs:180-185`);
/// the port stores the counts sparsely like `BannerKill`, so each record
/// carries its id (W4-e24).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BannerClaimable {
    pub banner: i32,
    pub count: u16,
}

/// One bestiary entry's kill count — the C# `NPCKillsTracker.Save` shape
/// (the persistent-id string + `int32` per entry, `NPCKillsTracker.cs:60-71`);
/// both stores key by the credit id, so each record carries its string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestiaryKill {
    pub credit_id: String,
    pub kills: i32,
}

/// One item inside a chest record — the C# `SaveChests` slot shape
/// (`int16 stack`, then `int32 itemType` + `byte prefix` while the stack is
/// positive, `WorldFile.cs:1632-1702`); the stack is widened to `i32` for
/// the port's `u32` counts (the vanilla cap is 9999, far inside `i16`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestItem {
    pub stack: i32,
    pub kind: u16,
    pub prefix: u8,
}

/// One chest record — the anchor tile, the effective name, the slots and the
/// slot capacity (`Chest.maxItems`).
///
/// The slots keep the port's implicit-air compression: a `stack == 0` entry
/// is an empty slot and trailing airs are dropped, where the C# always
/// writes `maxItems` slots — the port's store materializes them on open
/// (`chest::open_chest`'s `resize`), so the compressed vec round-trips
/// exactly. `max_items` carries the live `Chest.maxItems` (`WorldFile.cs:1680-
/// 1681`); a v28 `.trwld` writes it per chest (a pre-v28 chest record keeps
/// the frozen `DEFAULT_MAX_ITEMS` 40).
#[derive(Clone, Debug, PartialEq)]
pub struct ChestRecord {
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub slots: Vec<ChestItem>,
    /// `Chest.maxItems` (`WorldFile.cs:1680`); v28 persists it.
    pub max_items: u32,
}

pub fn default_world_dir() -> Option<PathBuf> {
    // `Program.cs:188`: the C# honours `-savedirectory <path>` before anything
    // else — `SavePath` becomes the launch override and `Main.WorldPath` is
    // `SavePath/Worlds` (`Main.cs:1993`). The port applies the same root here,
    // so `default_players_dir` (`Terrustaria/Players`) follows it too.
    if let Some(root) = savedirectory_override() {
        return Some(root.join("Worlds"));
    }
    Some(
        documents_dir()?
            .join("My Games")
            .join("Terrustaria")
            .join("Worlds"),
    )
}

/// The C# `-savedirectory <path>` launch parameter (`Program.cs:188`,
/// `LaunchParameters["-savedirectory"]`). Parsing mirrors `Utils.ParseArguements`
/// (`Utils.cs:178-214`): a token starting with `-`/`+` opens a key, every
/// following non-empty, non-key token is appended to that key's value joined by
/// single spaces, and the key is stored lower-cased. The `=` form is **not** a
/// key/value separator in the C# (the whole token becomes a different key), and
/// a key with no value maps to the empty string. A duplicate key throws in the
/// C# `Dictionary.Add` (`Program.cs:187` leaves it uncaught, so the game
/// aborts); the port keeps the first occurrence rather than aborting the
/// shell — the deviation is recorded in `docs/ANALYSIS.md`.
fn savedirectory_override() -> Option<PathBuf> {
    savedirectory_from_args(std::env::args_os().skip(1))
}

/// The testable core of [`savedirectory_override`]: `Utils.ParseArguements`
/// (`Utils.cs:178-214`) followed by the `Program.cs:188` lookup.
fn savedirectory_from_args<I>(args: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    use std::ffi::{OsStr, OsString};

    fn commit(key: &str, value: &OsStr, out: &mut Option<PathBuf>) {
        // `Utils.cs:193`/`:210`: `dictionary.Add(text.ToLower(), text2)`. A
        // duplicate key aborts the C#; the port keeps the first (docs/ANALYSIS.md).
        if key.to_lowercase() == "-savedirectory" && out.is_none() {
            *out = Some(PathBuf::from(value.to_os_string()));
        }
    }

    let mut savedirectory = None;
    let mut key: Option<String> = None;
    let mut value = OsString::new();
    for arg in args {
        if arg.is_empty() {
            continue; // `Utils.cs:185-188`: empty arguments are skipped.
        }
        // `Utils.cs:189`: a token beginning with `-` or `+` starts a new key.
        let is_key = matches!(arg.to_string_lossy().chars().next(), Some('-' | '+'));
        if is_key {
            if let Some(prev) = key.take() {
                commit(&prev, value.as_os_str(), &mut savedirectory);
            }
            value.clear();
            key = Some(arg.to_string_lossy().into_owned());
        } else {
            // `Utils.cs:199-206`: concatenate the value tokens with one space.
            if !value.is_empty() {
                value.push(" ");
            }
            value.push(arg);
        }
    }
    if let Some(prev) = key {
        commit(&prev, value.as_os_str(), &mut savedirectory);
    }
    savedirectory
}

/// The C# `Environment.GetFolderPath(Environment.SpecialFolder.Personal)` that
/// `ReLogic.OS.Windows.PathService.GetStoragePath` combines with "My Games"
/// (`PathService.cs:10-13`, `Program.cs:188`) — the shell's Documents Known
/// Folder, so a redirected (OneDrive) `Documents` resolves the same way in
/// vanilla and the port. A `USERPROFILE` that names a different profile than
/// the shell's (a test/portable pin) wins over the Known Folder, which would
/// otherwise ignore the override; the `%USERPROFILE%\Documents` join is the
/// fallback when the shell query fails. On non-Windows targets
/// `Environment.SpecialFolder.Personal` is `$HOME` itself (no extra `Documents`
/// component), so a Linux/macOS build does not degrade to `None` and resolves
/// the same `<Personal>/My Games/<game>` root the C# `IPathService` uses.
fn documents_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let pinned = Path::new(&profile);
            let shell_profile = shell_folder(CSIDL_PROFILE);
            if shell_profile
                .as_deref()
                .is_some_and(|real| same_path(real, pinned))
            {
                if let Some(docs) = shell_folder(CSIDL_PERSONAL) {
                    return Some(docs);
                }
            }
            return Some(pinned.to_path_buf().join("Documents"));
        }
        if let Some(docs) = shell_folder(CSIDL_PERSONAL) {
            return Some(docs);
        }
    }
    // Non-Windows: `Environment.SpecialFolder.Personal` is `$HOME` itself
    // (Mono/.NET Unix maps Personal/MyDocuments to `HOME`, not `$HOME/Documents`
    // — c28705; the old `.join("Documents")` produced
    // `$HOME/Documents/My Games/...` instead of the C# `$HOME/My Games/...`).
    // (The old tail read `USERPROFILE` on every platform, so a Unix build
    // always returned `None` and the callers turned that into a CWD-relative
    // root.)
    #[cfg(not(windows))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return Some(PathBuf::from(home));
        }
    }
    None
}

/// `CSIDL_PERSONAL`/`CSIDL_PROFILE` (`shlobj.h`): the shell's Documents and
/// profile folders — the two ids [`documents_dir`] compares.
#[cfg(windows)]
const CSIDL_PERSONAL: i32 = 5;
#[cfg(windows)]
const CSIDL_PROFILE: i32 = 40;

/// The shell folder for a `CSIDL_*` id via `SHGetFolderPathW` — the legacy
/// query behind `Environment.GetFolderPath` on Windows; it resolves the Known
/// Folder registry (`User Shell Folders`), so a OneDrive-redirected Documents
/// is returned. `None` when the shell reports failure.
#[cfg(windows)]
fn shell_folder(csidl: i32) -> Option<PathBuf> {
    /// `MAX_PATH` (`windef.h`): the `SHGetFolderPathW` buffer size.
    const MAX_PATH: usize = 260;

    #[link(name = "shell32")]
    unsafe extern "system" {
        /// `HRESULT SHGetFolderPathW(HWND hwnd, int csidl, HANDLE hToken,
        /// DWORD dwFlags, LPWSTR pszPath);` — `system` ABI.
        unsafe fn SHGetFolderPathW(
            hwnd: *mut std::ffi::c_void,
            csidl: i32,
            token: *mut std::ffi::c_void,
            flags: u32,
            path: *mut u16,
        ) -> i32;
    }

    let mut buf = [0u16; MAX_PATH];
    // SAFETY: `buf` is a live, writable `MAX_PATH` `u16` buffer — the
    // `LPWSTR` the call fills — and the null handles/flags are the documented
    // "current user, default" arguments. The call keeps no pointer into `buf`.
    let hr = unsafe {
        SHGetFolderPathW(
            std::ptr::null_mut(),
            csidl,
            std::ptr::null_mut(),
            0,
            buf.as_mut_ptr(),
        )
    };
    // S_OK (0) and S_FALSE (1, the folder does not exist yet but the path is
    // still written) are both success; a negative HRESULT is a failure.
    if hr < 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    use std::os::windows::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..len])))
}

/// Case-insensitive path equality (Windows paths) with the trailing separator
/// trimmed, so a pinned `USERPROFILE` matches the shell's profile path.
#[cfg(windows)]
fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(|c: char| c == '\\' || c == '/')
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/// The world-name → filename half of `Main.GetWorldPathFromName`
/// (`Main.cs:5107-5116`): invalid filename characters become `-`, spaces
/// become `_`, and only then `.` becomes `_` and `*` becomes `_`. The invalid
/// set is the platform's `Path.GetInvalidFileNameChars()`: on the shipped
/// Windows target it includes `*` and the control chars, so `*` takes the `-`
/// arm there (the later `Replace("*","_")` is dead); on Unix/Mono only `\0`
/// and `/` are invalid, so `*` survives the loop and the `Replace("*","_")`
/// maps it to `_`.
fn world_file_stem(name: &str) -> String {
    let mut stem = String::with_capacity(name.len());
    for c in name.chars() {
        #[cfg(windows)]
        let invalid = matches!(
            c,
            '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\' | '/' | '\0'
        ) || (c as u32) < 0x20;
        // `Path.GetInvalidFileNameChars()` on Unix is only `\0` and `/`.
        #[cfg(not(windows))]
        let invalid = matches!(c, '/' | '\0');
        stem.push(if invalid {
            '-'
        } else if c == ' ' {
            '_'
        } else {
            c
        });
    }
    // `Main.cs:5115-5116`: `Replace(".", "_")` then `Replace("*", "_")`; the
    // `*` replace is dead on Windows (already `-`), live on Unix.
    stem.replace('.', "_").replace('*', "_")
}

/// The reserved Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`,
/// `CONOUT$`, `COM1`..`COM9`, `LPT1`..`LPT9` — the ASCII digits plus the
/// superscript `¹`/`²`/`³` forms Win32 also reserves). **Port deviation**, not
/// a C# port: the `Main.GetWorldPathFromName`/`GetPlayerPathFromName` `\\.\`
/// guards (`Main.cs:5118-5121` / `:5091-5094`) never fire — the stem is
/// always joined onto the absolute `Main.WorldPath`/`PlayerPath` with a
/// `.wld`/`.plr` extension, and `Path.GetFullPath` returns a normal path for
/// `<dir>\CON.wld` (only a bare `CON`/`NUL` becomes `\\.\`). Vanilla therefore
/// writes `CON.wld`/`CON.plr`; on Windows that name is the console device, so
/// the port appends `_` to keep `File::create`/`rename` writing a real file
/// (`CON` -> `CON_.trwld`/`CON_.plr`), applied uniformly to both stems.
/// Windows-only (c28707): the C# `\\.\` guard is a Windows-only `GetFullPath`
/// result, so Unix/Mono keeps the stem verbatim. Recorded in ANALYSIS
/// "World path naming".
#[cfg_attr(not(windows), allow(dead_code))]
fn is_reserved_device_name(stem: &str) -> bool {
    let trimmed = stem.trim_end();
    let upper = trimmed.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = upper.chars();
    // Win32 reserves `COM`/`LPT` + one digit (ASCII 1..9, or the superscript
    // ¹/²/³ forms), so test chars, not UTF-8 bytes.
    let (Some(a), Some(b), Some(c)) = (chars.next(), chars.next(), chars.next()) else {
        return false;
    };
    if !((a == 'C' && b == 'O' && c == 'M') || (a == 'L' && b == 'P' && c == 'T')) {
        return false;
    }
    let Some(d) = chars.next() else {
        return false;
    };
    chars.next().is_none() && matches!(d, '1'..='9' | '¹' | '²' | '³')
}

/// `Main.GetWorldPathFromName` (`Main.cs:5107-5132`): sanitize the display
/// name into a file stem ([`world_file_stem`]), append `_` when the stem is a
/// reserved Windows device name (the documented port deviation —
/// [`is_reserved_device_name`]; the C# `\\.\` guard at `:5118-5121` never
/// fires for `<WorldPath>\<stem>.wld`), then — when
/// `<stem>.trwld` already exists — walk `num = 2, 3, …` until
/// `<stem><num>.trwld` is free and append the number after the whole stem
/// (`text += num`, so `World` → `World2` → `World3`, with no separator). The
/// port's worlds live in the native `.trwld` container, so the existence test
/// is over that extension (the C# checks `.wld`). The walk reuses the first
/// gap exactly like the C#.
pub fn world_path_in_dir(dir: &Path, name: &str) -> PathBuf {
    let mut stem = world_file_stem(name);
    // The device-name escape is a Windows-only port deviation (c28707).
    #[cfg(windows)]
    if is_reserved_device_name(&stem) {
        stem.push('_');
    }
    // `FileUtilities.Exists` is `File.Exists` (c28711): a directory with the
    // candidate name is not a file and does not claim the name (`Path::exists`
    // counted it and skipped to `2`).
    if dir.join(format!("{stem}.trwld")).is_file() {
        let mut num = 2;
        while dir.join(format!("{stem}{num}.trwld")).is_file() {
            num += 1;
        }
        stem.push_str(&num.to_string());
    }
    dir.join(format!("{stem}.trwld"))
}

/// The one implementation of the back-compat header re-encoding: takes a
/// `.trwld` buffer written by the current writer (v23) and rewrites it as an
/// older `version` - removes the v23 appended length-footered world tail AND
/// the v23 fixed-prefix listing dates (16 bytes, right after the v22 flags),
/// then the v22 listing flags (5 bytes, sitting right after the `GameMode` i32
/// at `24 + name_len + 8 + 4`) and the appended 13-byte seller-flags tail when
/// the target is below 22, removes the v19 `GameMode` i32 when the target is
/// below 19, then patches the version field.
/// The old-format tests (`tr-core` and `tr-app`) and fixtures use it;
/// `#[doc(hidden)]` because this is a test seam, not a save API.
/// Rewrites a v24 tile body (the vanilla record stream) into the v<=23
/// row-major full-`Tile` RLE **in place**, so the old-version reader tests can
/// downgrade a byte stream the current writer produced. Only the tile body is
/// converted; the header and the later sections keep their offsets' meaning
/// (the tile body is self-delimiting, the sections after it are shifted as a
/// block). Frames of non-important tiles are already the `-1` sentinel in the
/// v24 read, so the legacy copy carries them like the old writer did.
fn rebase_v24_tiles_to_legacy(bytes: &mut Vec<u8>) -> Option<()> {
    let mut r = crate::binio::Reader::new(&bytes[..]);
    r.take(8)?; // magic
    r.u32()?; // version
    r.u64()?; // seed
    let n = r.u32()? as usize;
    r.take(n)?; // name
    let width = r.i32()?;
    let height = r.i32()?;
    // Mirror `parse`'s trust boundary (`:1526-1528`) — the seam also runs over
    // caller-supplied bytes, so a bogus header must not make `World::new`
    // allocate an engine-impossible world.
    if width <= 0 || height <= 0 || width > MAX_TILES_X || height > MAX_TILES_Y {
        return None;
    }
    r.i32()?; // game_mode (v19)
    r.u16()?; // seed bitmask (v22)
    r.take(3)?; // hardmode / evil / moon lord
    r.take(16)?; // creation / last played (v23)
    r.i32()?; // spawn_x
    r.i32()?; // spawn_y
    r.f64()?; // world_surface
    r.f64()?; // rock_layer
    r.f64()?; // time
    r.u8()?; // day_time
    r.take(2)?; // moon type / phase
    let imp_len = r.u32()? as usize;
    if imp_len > 1 << 16 {
        return None; // the reader's same cap (`parse:1564-1566`)
    }
    let imp = r.take(imp_len)?;
    let importance: Vec<bool> = imp.iter().map(|&b| b != 0).collect();
    let tile_start = r.pos();

    let mut world = World::new(String::new(), width, height);
    world.frame_important = importance.clone();
    // 105: the `.wld` pre-105 `FixHearts` arm must not run for a `.trwld`.
    let tile_end =
        crate::wld::load_tiles_at(&bytes[..], tile_start, &mut world, &importance, 105).ok()?;

    let w = width as usize;
    let mut body = Vec::with_capacity(tile_end - tile_start);
    for y in 0..height as usize {
        let row = &world.tiles[y * w..(y + 1) * w];
        let mut runs: Vec<(Tile, u16)> = Vec::new();
        for &t in row {
            if let Some((last, count)) = runs.last_mut() {
                if *last == t && *count < u16::MAX {
                    *count += 1;
                    continue;
                }
            }
            runs.push((t, 1));
        }
        body.extend_from_slice(&(runs.len() as u32).to_le_bytes());
        for (tile, count) in runs {
            write_tile(&mut body, &tile).ok()?;
            body.extend_from_slice(&count.to_le_bytes());
        }
    }
    bytes.splice(tile_start..tile_end, body);
    Some(())
}

#[doc(hidden)]
pub fn downgrade_trwld_header(bytes: &mut Vec<u8>, version: u32) {
    // A test seam over caller-supplied bytes: a buffer too short to hold the
    // fixed header (magic 8 + version 4 + seed 8 + name length 4) is left
    // untouched rather than indexed (`save.rs`'s earlier unguarded slices).
    if bytes.len() < 24 {
        return;
    }
    let mut current = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    // True when the tail came from the caller's already-truncated buffer
    // rather than a fresh v23 re-serialise: such a buffer has no genuine v23
    // length footer, so the peel below must not run on it.
    let mut rebased = false;
    // v24 changed the tile body (and dropped the v18 dense variants block).
    // The old-version readers below only know the pre-v24 layout, so re-encode
    // before patching the version. A complete buffer is re-serialised at the
    // requested v25/v24/v23 layout (which restores the variants block for a
    // v18..v23 target and emits the target's version-gated body, e.g. the v28
    // chest `max_items` is dropped for a pre-v28 reader); the older-version
    // tests truncate their tails first, so their buffer is not parseable —
    // those fall back to the in-place tile-body rebase only for a pre-v18
    // target, whose reader never looks at the v18+ trailers.
    if current >= 24 && version < current {
        let target = if version >= 26 {
            26
        } else if version >= 25 {
            25
        } else if version >= 24 {
            24
        } else {
            23
        };
        let mut reserialised = false;
        if let Ok((world, side)) = parse(bytes) {
            let mut out = Vec::new();
            if write_world_at(&mut out, &world, &side, target).is_ok() {
                *bytes = out;
                current = target;
                reserialised = true;
            }
        }
        if !reserialised {
            // A v18..v23 reader consumes the dense `World::variants` block the
            // rebase never appends, and its `LoadWorldTiles` cannot parse the
            // pre-v24 body without a real v23 footer. Refuse to fake a
            // downgrade: leave the (still v24/v25/v26) buffer untouched.
            if version >= 18 {
                return;
            }
            if rebase_v24_tiles_to_legacy(bytes).is_some() {
                current = 23;
                rebased = true;
            }
        }
    }
    let name_len = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
    // v23's appended world tail (length-footered) rides AFTER v22's fixed 13
    // bytes, so it is peeled first; the fixed-prefix CreationTime/LastPlayed
    // pair then drains from right after the v22 listing flags, so the v22/v19
    // drains below see their old offsets.
    if current >= 23 && version < 23 {
        // A rebased (caller-truncated) buffer has no genuine v23 length
        // footer — the old `current >= 23` gate let the footer read random
        // trailing bytes and truncate the fixture.
        if !rebased && bytes.len() >= V23_LEN_FOOTER {
            let len = u32::from_le_bytes(
                bytes[bytes.len() - V23_LEN_FOOTER..]
                    .try_into()
                    .unwrap(),
            ) as usize;
            if len >= V23_MIN_LEN && len <= bytes.len().saturating_sub(24 + name_len + 8) {
                bytes.truncate(bytes.len() - len);
            }
        }
        let at = 24 + name_len + 8 + 4 + 5;
        if at + 16 <= bytes.len() {
            bytes.drain(at..at + 16);
        }
    }
    // v22's seed bitmask + hardmode/evil/Moon-Lord sit right after GameMode.
    if current >= 22 && version < 22 {
        let at = 24 + name_len + 8 + 4; // magic+version+seed(8)+nameLen(4)+name+size(8)+gameMode(4)
        if at + 5 <= bytes.len() {
            bytes.drain(at..at + 5);
        }
        // ...and the appended 13-byte seller-flags tail (T21-2). A rebased
        // (caller-truncated) buffer ends at the target layout already, so the
        // end-relative peel would eat real bytes.
        if !rebased {
            let len = bytes.len();
            bytes.truncate(len.saturating_sub(V22_FLAGS_LEN));
        }
    }
    if current >= 19 && version < 19 {
        let at = 24 + name_len + 8;
        if at + 4 <= bytes.len() {
            bytes.drain(at..at + 4);
        }
    }
    if bytes.len() >= 12 {
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
    }
}

/// `Main.PlayerPath` (`Main.cs:1997`): `SavePath/Players` — the
/// `Worlds` dir's parent joined with `Players` (`Terrustaria/Players`).
pub fn default_players_dir() -> Option<PathBuf> {
    Some(default_world_dir()?.parent()?.join("Players"))
}

/// `AchievementManager`'s save path (`Main.SavePath/achievements.dat`) —
/// the port writes its own text format beside the vanilla name
/// (`achievements.trdat`; M6-ACH-1's documented deviation).
pub fn achievements_path() -> Option<PathBuf> {
    Some(default_world_dir()?.parent()?.join("achievements.trdat"))
}

/// The name → filename half of `Main.GetPlayerPathFromName`
/// (`Main.cs:5082-5089`): `.` and `*` become `_`, the platform's
/// `Path.GetInvalidFileNameChars()` set becomes `-`, spaces become `_`. The
/// Windows target's set is the control chars + `"<>|:*?\/`, so `*` never
/// reaches the invalid arm (it is already `_`); on Unix/Mono only `\0` and `/`
/// are invalid. The character-name validation rules are unchanged — this is
/// the file-name sanitizer only.
fn player_file_stem(name: &str) -> String {
    #[cfg(windows)]
    const INVALID: &[char] = &['"', '<', '>', '|', ':', '?', '\\', '/', '\u{0}'];
    // `Path.GetInvalidFileNameChars()` on Unix is only `\0` and `/`.
    #[cfg(not(windows))]
    const INVALID: &[char] = &['/', '\u{0}'];
    let mut safe = String::with_capacity(name.len());
    for c in name.chars() {
        #[cfg(windows)]
        let control = (c as u32) < 0x20;
        #[cfg(not(windows))]
        let control = false;
        safe.push(if c == '.' || c == '*' {
            '_'
        } else if INVALID.contains(&c) || control {
            '-'
        } else if c == ' ' {
            '_'
        } else {
            c
        });
    }
    safe
}

/// `Main.GetPlayerPathFromName`'s candidate path *before* the existence walk
/// (`Main.cs:5095`): `<sanitized name>.plr` under [`default_players_dir`],
/// never suffixed. This is the port's stand-in for the file a character was
/// bound to when no `PlayerFileData.Path` is parked (`App::play_player`): the
/// base-name file, exactly the pre-suffix-walk behaviour.
pub fn player_path_for_name(name: &str) -> Option<PathBuf> {
    Some(default_players_dir()?.join(format!("{}.plr", player_file_stem(name))))
}

/// `Main.GetPlayerPathFromName` (`Main.cs:5080-5105`): sanitize the name
/// (`player_file_stem`, `:5082-5089`), then — if `<name>.plr` already exists
/// — walk `num = 2, 3, …` until `<name><num>.plr` is free and append the
/// number *after* the whole stem (`:5097-5102`, the C#'s `text += num`, so
/// there is no separator: `Zealot` → `Zealot2` → `Zealot3`). The walk reuses
/// the first gap (a `Zealot.plr` + `Zealot3.plr` directory takes `Zealot2`),
/// because the C# `while` stops at the first missing number.
///
/// The C#'s `\\.\` device-path guard (`:5091-5094`) never fires for
/// `<PlayerPath>\<name>.plr` either: [`default_players_dir`] is always a
/// normal absolute directory and `Path.GetFullPath` returns a normal path
/// once the `.plr` extension is appended (dead in the C# too), so vanilla
/// would use `CON.plr`. On Windows the port applies the same documented safety
/// deviation as [`world_path_in_dir`] ([`is_reserved_device_name`]:
/// `CON`/`NUL`/`COM1` get `_` appended before the existence walk), keeping
/// the two path families consistent (ANALYSIS "World path naming"); Unix has
/// no `\\.\` device paths so the stem is kept verbatim there (c28707). The
/// existence test is the OS's own
/// (`FileUtilities.Exists` → `File.Exists`, which is false for a directory —
/// `Path::is_file` here, c28711), so duplicate detection keeps the
/// platform's case rules — case-insensitive on Windows (`Zealot.plr` collides
/// with `zealot`), case-sensitive elsewhere, exactly like the vanilla on each
/// platform.
pub fn default_player_path(name: &str) -> Option<PathBuf> {
    Some(player_path_in_dir(&default_players_dir()?, name))
}

/// The directory-taking core of [`default_player_path`] — the C#
/// `GetPlayerPathFromName` body with `text2` passed in, so the suffix walk is
/// testable without touching `USERPROFILE`.
fn player_path_in_dir(dir: &Path, name: &str) -> PathBuf {
    let mut stem = player_file_stem(name);
    // The device-name escape is a Windows-only port deviation (c28707).
    #[cfg(windows)]
    if is_reserved_device_name(&stem) {
        stem.push('_');
    }
    // `FileUtilities.Exists(text2 + sep + text + ".plr")` (`:5095`) —
    // `File.Exists` is false for a directory (c28711).
    if dir.join(format!("{stem}.plr")).is_file() {
        let mut num = 2;
        // `while (FileUtilities.Exists(... + text + num + ".plr")) num++;`
        // (`:5097-5101`).
        while dir.join(format!("{stem}{num}.plr")).is_file() {
            num += 1;
        }
        // `text += num` (`:5102`) — the number rides the whole stem.
        stem.push_str(&num.to_string());
    }
    dir.join(format!("{stem}.plr"))
}

/// Witnesses for the c28705..c28716 save-path fixes: the platform invalid
/// sets (`Main.cs:5082-5089` / `:5109-5116`), the `File.Exists` existence
/// test (`FileUtilities.cs:14-20`) and the Unix default root.
#[cfg(test)]
mod save_path_witness {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tr_save_path_witness_{}_{:?}_{tag}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// c28711 — the existence walk is `File.Exists`: a *directory* named
    /// `<stem>.trwld`/`<stem>.plr` does not claim the name (`Path::exists`
    /// counted it and skipped to `2`), so the base name stays free.
    #[test]
    fn a_directory_at_the_candidate_does_not_claim_the_name() {
        let dir = scratch("dir-candidate");
        std::fs::create_dir_all(dir.join("Same.trwld")).unwrap();
        assert_eq!(world_path_in_dir(&dir, "Same"), dir.join("Same.trwld"));
        std::fs::create_dir_all(dir.join("Zealot.plr")).unwrap();
        assert_eq!(player_path_in_dir(&dir, "Zealot"), dir.join("Zealot.plr"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// c28706/c28708/c28709 — on Unix `Path.GetInvalidFileNameChars()` is
    /// only `\0` and `/`, so `:` survives and `*` reaches `Replace("*","_")`.
    #[cfg(not(windows))]
    #[test]
    fn non_windows_uses_the_unix_invalid_set_and_star_to_underscore() {
        let dir = scratch("unix-set");
        assert_eq!(world_path_in_dir(&dir, "A:B*C"), dir.join("A:B_C.trwld"));
        assert_eq!(player_path_in_dir(&dir, "a:b*c"), dir.join("a:b_c.plr"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// c28705 — on Unix `SpecialFolder.Personal` is `$HOME` itself, so the
    /// default root is `$HOME/My Games/...` (no extra `Documents`).
    #[cfg(not(windows))]
    #[test]
    fn non_windows_default_root_has_no_documents_component() {
        assert_eq!(
            documents_dir(),
            std::env::var_os("HOME").map(PathBuf::from),
        );
    }
}

/// The C# `WorldFile.IOLock` (`WorldFile.cs:900`, `Monitor.TryEnter(IOLock)`)
/// — one process-wide monitor serialises every world write, so two savers of
/// the same world can never interleave their temp files.
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Makes each write's temp file unique per call (pid + counter), so even
/// without the lock two concurrent savers cannot share one `.tmp`.
static SAVE_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn save(path: &Path, world: &World, side: &WorldSide) -> Result<()> {
    // The C# serialises the whole save body under `IOLock` (`WorldFile.cs:900`
    // ..`917-920`); this guard is the port's equivalent. A poisoned lock only
    // means an earlier save panicked — the bytes are still written under the
    // same exclusion, so recover rather than propagate.
    let _guard = SAVE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    // A unique temp per call: the old pure-function-of-the-target name let two
    // savers truncate each other's in-flight file. The target keeps its
    // extension, so `<stem>.trwld` becomes `<stem>.trwld.<pid>.<seq>.tmp` and
    // `rename` still installs it over the exact target.
    let seq = SAVE_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("trwld.{}.{seq}.tmp", std::process::id()));
    // The C# `InternalSaveWorld` (`WorldFile.cs:924-980`) writes the file and
    // then reads it back before rotating the `.bak` chain; the port writes a
    // temp file and renames it over the target. Three durability details the
    // C# gets from `FileUtilities`/the filesystem are explicit here: the
    // contents are `sync_all`ed before the rename (the rename is atomic for
    // the directory entry, not for the file's bytes), a failed write removes
    // the stale `.tmp` so it cannot masquerade as a save, and the rename is
    // retried briefly because Windows `MoveFileEx` fails while a reader (the
    // world-select list) has the target open.
    if let Err(e) = write_tmp(&tmp, world, side) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    // `FileUtilities.Write` clears the destination's ReadOnly attribute before
    // overwriting (`FileUtilities.cs:145` -> `RemoveReadOnlyAttribute:156-174`);
    // Windows refuses the rename over a read-only target.
    remove_read_only(path);
    let mut last_err = None;
    for attempt in 0..10 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 9 {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    let err = last_err.expect("the rename loop runs at least once");
    Err::<(), _>(err).with_context(|| format!("replacing {}", path.display()))
}

/// `FileUtilities.RemoveReadOnlyAttribute` (`FileUtilities.cs:156-174`):
/// clears the destination's `ReadOnly` attribute before the replace, ignoring a
/// missing file and swallowing an attribute failure like the C# does. Windows
/// `MoveFileEx` fails with ACCESS_DENIED over a read-only target, and
/// `FileUtilities.Write` clears it at `:145` before `File.Open(path,
/// FileMode.Create)` at `:146`.
pub fn remove_read_only(path: &Path) {
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    let mut perms = meta.permissions();
    if perms.readonly() {
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(path, perms);
    }
}

/// Writes the full `.trwld` payload to `tmp` and syncs it to disk — the
/// failure-cleanup split of [`save`].
fn write_tmp(tmp: &Path, world: &World, side: &WorldSide) -> Result<()> {
    let file = std::fs::File::create(tmp).with_context(|| format!("creating {}", tmp.display()))?;
    let mut w = std::io::BufWriter::new(file);
    write_world(&mut w, world, side)?;
    w.flush()?;
    w.get_ref().sync_all()?;
    Ok(())
}

/// Serialises a world to memory (multiplayer world transfer).
pub fn to_bytes(world: &World, side: &WorldSide) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    write_world(&mut out, world, side)?;
    Ok(out)
}

fn write_world(w: &mut impl Write, world: &World, side: &WorldSide) -> Result<()> {
    write_world_at(w, world, side, VERSION)
}

/// The version-taking writer — [`write_world`] with a v<=23 body for the test
/// seam [`downgrade_trwld_header`]'s re-encode (a v24 tile body cannot be read
/// by the old-version parsers, and a v18..v23 file needs the dense variants
/// block the current writer no longer emits).
fn write_world_at(
    w: &mut impl Write,
    world: &World,
    side: &WorldSide,
    version: u32,
) -> Result<()> {
    w.write_all(MAGIC)?;
    w.write_all(&version.to_le_bytes())?;
    w.write_all(&world.seed.to_le_bytes())?;
    // `WorldFile.cs:892-895`: `_SaveWorld` normalises an empty world name to
    // "World" before any writer runs. The port's `World` may still carry the
    // empty `World::new` name (a test fixture, a headless generator), so the
    // writer applies the same fallback — a v18 identity / listing read then
    // sees the same non-empty display name vanilla writes.
    let name = if world.name.is_empty() {
        "World"
    } else {
        world.name.as_str()
    };
    let name = name.as_bytes();
    w.write_all(&(name.len() as u32).to_le_bytes())?;
    w.write_all(name)?;
    w.write_all(&world.width.to_le_bytes())?;
    w.write_all(&world.height.to_le_bytes())?;
    // v19: `Main.GameMode` — `SaveWorldFlags` writes it as the first flags
    // field (`WorldFile.cs:1255-1257`) and `LoadWorldFlags` reads it back
    // (`WorldFile.cs:2011`). A pre-v19 `.trwld` has no such byte and loads as
    // 0/Classic
    // (K5-1: the card's difficulty and the Journey join gate read it).
    w.write_all(&world.game_mode.to_le_bytes())?;
    // v22: the listing flags the world-select cards read without the tile body
    // (K5-9/K5-10) — the classic seed bitmask + hardmode/evil/Moon-Lord. The
    // same values also ride the v6/v7 flags block after the tiles; this is the
    // fixed-header copy the C# `SaveWorldFlags` writes before the tiles.
    w.write_all(&world.seeds.sum().to_le_bytes())?;
    w.write_all(&[
        u8::from(world.hard_mode),
        u8::from(world.crimson),
        u8::from(world.downed_moon_lord),
    ])?;
    // v23: the listing dates (`WorldFileData.CreationTime`/`LastPlayed`,
    // `WorldFile.cs:1267-1268`). The v18 identity block after the tiles still
    // carries the same values; this fixed-prefix copy is what lets the Select
    // World listing render "Created:" and sort by recency without reading the
    // body (a pre-v23 file uses the C# fs fallbacks: `File.GetCreationTime`
    // local at `WorldFile.cs:307-314`, `File.GetLastWriteTimeUtc` UTC at
    // `:319-326`).
    w.write_all(&world.creation_time.to_le_bytes())?;
    w.write_all(&world.last_played.to_le_bytes())?;
    w.write_all(&world.spawn_x.to_le_bytes())?;
    w.write_all(&world.spawn_y.to_le_bytes())?;
    w.write_all(&world.world_surface.to_le_bytes())?;
    w.write_all(&world.rock_layer.to_le_bytes())?;
    w.write_all(&world.time.to_le_bytes())?;
    w.write_all(&[u8::from(world.day_time)])?;
    w.write_all(&[world.moon_type, world.moon_phase as u8])?;
    // `Main.tileFrameImportant` (`Main.cs:1429`): `SaveFileFormatHeader`
    // writes the compiled static table (`WorldFile.cs:1187-1203`), and the
    // v24 tile writer (`wld::sections::tiles::write`, `SaveWorldTiles:1482`)
    // keys its frame payloads on that same compiled table (`c3221`). The
    // per-world `frame_important` mirror is only a partial boot-statics
    // subset for a generated world (`worldgen::pipeline::boot_statics`), so
    // writing it here desynced the file bitmap from the frame payloads and
    // `load_tiles` read the stream at the wrong offsets ("RLE run overflows
    // the column"). Always stamp the compiled table, like the `.wld` header.
    let packed: Vec<u8> = (0..crate::tiledata::TILE_COUNT)
        .map(|kind| u8::from(crate::tileobject::frame_important(kind as u16)))
        .collect();
    w.write_all(&(packed.len() as u32).to_le_bytes())?;
    w.write_all(&packed)?;

    if version >= 24 {
        // v24: the vanilla tile-record stream (`SaveWorldTiles`,
        // `WorldFile.cs:1450-1629`) — column-major, the chained header bytes
        // and `Tile.isTheSameAs` batching. The old v<=23 row-major full-`Tile`
        // RLE wrote 9.24 B/tile on a real world; this is the C# 0.58 B/tile
        // shape.
        let mut sec = crate::binio::Writer::new();
        crate::wld::sections::tiles::write(&mut sec, world);
        w.write_all(&sec.into_inner())?;
    } else {
        // The pre-v24 layout, written only by the downgrade test seam.
        let width = world.width as usize;
        let mut run_tiles: Vec<Tile> = Vec::new();
        let mut run_counts: Vec<u16> = Vec::new();
        for y in 0..world.height as usize {
            run_tiles.clear();
            run_counts.clear();
            let row = &world.tiles[y * width..(y + 1) * width];
            for &t in row {
                if let Some(last) = run_tiles.last() {
                    if *last == t && *run_counts.last().unwrap() < u16::MAX {
                        *run_counts.last_mut().unwrap() += 1;
                        continue;
                    }
                }
                run_tiles.push(t);
                run_counts.push(1);
            }
            w.write_all(&(run_tiles.len() as u32).to_le_bytes())?;
            for (t, n) in run_tiles.iter().zip(run_counts.iter()) {
                write_tile(w, t)?;
                w.write_all(&n.to_le_bytes())?;
            }
        }
    }

    // v3: the sparse paint/coating extras (`World.extras`) — wall paint,
    // invisible block/wall, fullbright wall. Sorted by index for determinism.
    let mut extras: Vec<(u32, u8)> = world.extras.iter().map(|(k, v)| (*k, *v)).collect();
    extras.sort_unstable();
    w.write_all(&(extras.len() as u32).to_le_bytes())?;
    for (idx, byte) in extras {
        w.write_all(&idx.to_le_bytes())?;
        w.write_all(&[byte])?;
    }
    // v4: the dial cooldowns (`Main.sundialCooldown`/`Main.moondialCooldown`,
    // `WorldFile.cs:1328`/`:1434`); 0..=8 each. The two fast-forward flags are
    // NOT runtime-only: the C# `.wld` writes `Main.fastForwardTimeToDawn`
    // (`WorldFile.cs:1359`) and `Main.fastForwardTimeToDusk` (`:1433`) in the
    // flags block, and the port persists them in the v23 world tail
    // (`write_flags_v23` below; the C# load reads them at `:2234`/`:2480`,
    // with the pre-264 dusk reset to false at `:2485`).
    w.write_all(&[world.sundial_cooldown, world.moondial_cooldown])?;
    // v5: the bed spawn (`ChangeSpawn`'s cell — the CheckSpawn-validated
    // ground cell under the bed, `Player.cs:55358-55394`; a port-only
    // `.trwld` extension, the C# writes only `spawnTileX/Y` to the world
    // file, `WorldFile.cs:1287-1288`).
    match world.bed_spawn {
        Some((x, y)) => {
            w.write_all(&[1u8])?;
            w.write_all(&x.to_le_bytes())?;
            w.write_all(&y.to_le_bytes())?;
        }
        None => w.write_all(&[0u8])?,
    }
    // v6 (re-assembled as v7): the classic secret-seed flags
    // (`WorldFile.SaveWorldFlags`'s nine `Main.*` booleans,
    // `WorldFile.cs:1255-1267`) as the port's own `serializedSeedsSum`
    // bitmask (`WorldFileData.cs:157-197`). D1-19: this is the SECOND write
    // of the same u16 (the v22 fixed header above is the first). It is kept
    // as a FROZEN LAYOUT: `read_flags_v6` has always consumed it here, and
    // removing it would shift every v7..v22 tail. The duplicate 2 bytes are
    // part of the on-disk contract, not a live value.
    w.write_all(&world.seeds.sum().to_le_bytes())?;
    // v7: the world flags block, then the wires, the tile entities and the
    // chests — the four port-native sections whose C# counterparts ride
    // `SaveWorldFlags` / the per-tile header bits / `SaveTileEntities` /
    // `SaveChests`.
    write_flags_v6(w, world)?;
    let mut sec = crate::binio::Writer::new();
    world.wires.write_in_bounds(&mut sec, world.width, world.height);
    w.write_all(&sec.into_inner())?;
    let mut sec = crate::binio::Writer::new();
    world.tile_entities.write_all(&mut sec);
    w.write_all(&sec.into_inner())?;
    // v7: the world chests — the `.trwld` port-native layout (recorded
    // deviation from the C# `SaveChests`, `WorldFile.cs:1632-1702`; the
    // vanilla-shaped codec is `wld/sections/chests.rs`; the deltas are in
    // docs/ANALYSIS.md ".trwld v7 — the world chests"): a u32 count, then per
    // chest the anchor (i32 x/y), the name (the file's u32-length UTF-8 string
    // convention), `max_items` (u32, v28 — C# `:1680` `chest.maxItems`) and
    // the slot count (u32, the port's sparse length). Each slot is an i32 stack
    // (C# `(short)item.stack`, `:1693`), then the u16 item kind (C# `int32`,
    // `:1696`) and the u8 prefix (`:1697`) while the stack is positive; an
    // empty slot is a four-byte i32 zero (C# writes a two-byte `(short)0`,
    // `:1686`).
    let chests = &side.chests;
    w.write_all(&(chests.len() as u32).to_le_bytes())?;
    for chest in chests {
        w.write_all(&chest.x.to_le_bytes())?;
        w.write_all(&chest.y.to_le_bytes())?;
        // The name rides a u32 length + UTF-8, the file's own string
        // convention (the world name at the stream head).
        let name = chest.name.as_bytes();
        w.write_all(&(name.len() as u32).to_le_bytes())?;
        w.write_all(name)?;
        // v28: `SaveChests` writes the live `chest.maxItems` (`WorldFile.cs:
        // 1680-1681`); the pre-v28 record left it frozen at 40.
        if version >= 28 {
            w.write_all(&chest.max_items.to_le_bytes())?;
        }
        w.write_all(&(chest.slots.len() as u32).to_le_bytes())?;
        for slot in &chest.slots {
            // `WorldFile.cs:1684-1688`: the C# writes a bare `(short)0` (no
            // type/prefix) for a banned `ItemsThatShouldNotBeInInventory`
            // item, before the negative-stack clamp below.
            if crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&slot.kind) {
                w.write_all(&0i32.to_le_bytes())?;
                continue;
            }
            // `WorldFile.cs:1689-1693`: the C# clamps a negative stack to 1 on
            // save (`if (item.stack < 0) item.stack = 1;`) and only writes the
            // type/prefix while the stack is positive.
            let stack = if slot.stack < 0 { 1 } else { slot.stack };
            w.write_all(&stack.to_le_bytes())?;
            if stack != 0 {
                w.write_all(&slot.kind.to_le_bytes())?;
                w.write_all(&[slot.prefix])?;
            }
        }
    }
    // v8: the banner kill counts — a u32 count, then per banner the id and
    // the count (the port's sparse map where the vanilla writes a dense array).
    w.write_all(&(side.banners.len() as u32).to_le_bytes())?;
    for banner in &side.banners {
        w.write_all(&banner.banner.to_le_bytes())?;
        w.write_all(&banner.kills.to_le_bytes())?;
    }
    // v9: the bestiary kill counts — `NPCKillsTracker.Save`'s shape
    // (`NPCKillsTracker.cs:60-71`): a u32 count, then per entry the
    // persistent-id string (the file's u32 length + UTF-8 convention) and
    // the count. The vanilla rides them in the world file's section 10; the
    // port had them on the `.trplayer` sidecar (the recorded deviation), and
    // that line stays the back-compat fallback.
    w.write_all(&(side.bestiary.len() as u32).to_le_bytes())?;
    for entry in &side.bestiary {
        let id = entry.credit_id.as_bytes();
        w.write_all(&(id.len() as u32).to_le_bytes())?;
        w.write_all(id)?;
        w.write_all(&entry.kills.to_le_bytes())?;
    }
    // v10: the town NPCs — `SaveNPCs`'s block-B record shape
    // (`WorldFile.cs:1740-1761`): the kind, the given name, the pixel
    // position, the homeless flag and the home tile. The block-A shimmer
    // list (`:1731-1739`) and the block-C `SavesAndLoads` passives
    // (`:1763-1774`) ride the v28 world-tail section (`write_flags_v23`),
    // which the app fills and restores (`tr-app/src/app/saveglue.rs`,
    // `tr-app/src/app/mod.rs`); the `.wld` codec models both too
    // (`wld/sections/npcs.rs`).
    w.write_all(&(side.npcs.len() as u32).to_le_bytes())?;
    for npc in &side.npcs {
        w.write_all(&npc.kind.to_le_bytes())?;
        let name = npc.given_name.as_bytes();
        w.write_all(&(name.len() as u32).to_le_bytes())?;
        w.write_all(name)?;
        w.write_all(&npc.x.to_le_bytes())?;
        w.write_all(&npc.y.to_le_bytes())?;
        w.write_all(&[u8::from(npc.homeless)])?;
        w.write_all(&npc.home_x.to_le_bytes())?;
        w.write_all(&npc.home_y.to_le_bytes())?;
        // v26: `SaveNPCs` writes the full `int32` `townNpcVariationIndex`
        // (`WorldFile.cs:1758`); the original v10 per-record tail clamped it
        // to one byte and stays the pre-v26 encoding. W4-f43b — the license
        // pet's rolled variant survives the save/load.
        if version >= 26 {
            w.write_all(&npc.variation_index.to_le_bytes())?;
        } else {
            w.write_all(&[npc.variation_index.clamp(0, 255) as u8])?;
        }
        // v27: `homelessDespawn` (`WorldFile.cs:1760`).
        if version >= 27 {
            w.write_all(&[u8::from(npc.homeless_despawn)])?;
        }
        // v29: the stable NPC uid (A09-0156) — keeps the native
        // `party_celebrants` uid list valid across a load.
        if version >= 29 {
            w.write_all(&npc.uid.to_le_bytes())?;
        }
    }
    // v11: the saved ore tiers — the seven `i32` tiers in the `SavedOreTiers`
    // field order (the C# rides them in the world-flags block,
    // `WorldFile.cs:1332-1334` for the hardmode trio + `:1405-1408` for the
    // pre-hardmode quartet; the port's own section, the same values).
    w.write_all(&[side.ore_tiers.is_some() as u8])?;
    if let Some(tiers) = &side.ore_tiers {
        for t in tiers {
            w.write_all(&t.to_le_bytes())?;
        }
    }
    // v12: the secret-seed bitmasks — the classic u16 (`World.seeds`, the
    // `SaveWorldFlags` nine booleans) then the micro u64
    // (`World.micro_seeds`, the 38 `SecretSeed` flags — the a02 pair
    // `NO_SPIDER_CAVES`/`MANY_SPIDER_CAVES` included, `seeds.rs::no_spiders`).
    w.write_all(&world.seeds.sum().to_le_bytes())?;
    w.write_all(&world.micro_seeds.sum().to_le_bytes())?;
    // v13: the signs and the weighted pressure plates. Both are `World`
    // fields (loaded from the C# `.wld` in M6-SAVE-1), so the `.trwld` used
    // to lose them on reload. A09-0391 / `SaveSigns:1706-1725` walks
    // `Main.sign[0..32000]` in slot order and `LoadSigns:2862-2885` puts record
    // `i` back at `Main.sign[i]`: `flatten` emits the occupied slots in that
    // order (holes compress, no coordinate sort), like `signs::from_world`, and
    // the count is clamped to `MAX_SIGNS` (32000) like the `.wld` writer. The
    // plates stay sorted by position (the C# dictionary order is unspecified).
    let signs: Vec<&crate::wld::sections::WldSign> = world
        .signs
        .iter()
        .flatten()
        .take(crate::wld::sections::signs::MAX_SIGNS as usize)
        .collect();
    w.write_all(&(signs.len() as u32).to_le_bytes())?;
    for sign in signs {
        let text = sign.text.as_bytes();
        w.write_all(&(text.len() as u32).to_le_bytes())?;
        w.write_all(text)?;
        w.write_all(&sign.x.to_le_bytes())?;
        w.write_all(&sign.y.to_le_bytes())?;
    }
    let mut plates: Vec<&crate::wld::sections::WldPressurePlate> =
        world.pressure_plates.iter().collect();
    plates.sort_by_key(|p| (p.x, p.y));
    w.write_all(&(plates.len() as u32).to_le_bytes())?;
    for plate in plates {
        w.write_all(&plate.x.to_le_bytes())?;
        w.write_all(&plate.y.to_le_bytes())?;
    }
    // v14: the rain event's triple — the C#'s flag block writes the
    // save-time snapshot of `Main.raining`/`Main.rainTime`/`Main.maxRaining`
    // (`WorldFile.cs:1329-1331`), and the loader reads them back into the
    // temps (`:2127-2130`) for `SetOngoingToTemps` (`:159-162`) to apply.
    // The save path syncs the App's live `Rain` into these fields first
    // (the C#'s `SetTempToOngoing`, `:1058-1060`).
    w.write_all(&[u8::from(world.raining)])?;
    w.write_all(&world.rain_time.to_le_bytes())?;
    w.write_all(&world.max_raining.to_le_bytes())?;
    // v15: `NPC.downedQueenSlime` (`WorldFile.cs:1413`'s flags byte).
    w.write_all(&[u8::from(world.downed_queen_slime)])?;
    // v16: the five surface-background style bytes the renderer resolves ids
    // from — the vanilla rides them in the flags block (`WorldFile.cs:
    // 1336-1340`, `:1392`); the port's own block, same values, same order.
    w.write_all(&[
        world.corrupt_bg_style,
        world.jungle_bg_style,
        world.hallow_bg_style,
        world.crimson_bg_style,
        world.mushroom_bg_style,
    ])?;
    // v17: `NPC.downedFishron` (`NPC.cs:6369`, the case-370 death flag
    // `:79349`) — S1-D-3 W-9 fishron wiring; the v15 queen-slime byte's
    // shape.
    w.write_all(&[u8::from(world.downed_fishron)])?;
    // v18: the town-pet license world flags (W4-g87) — the C#'s
    // `NPC.boughtCat`/`boughtDog`/`boughtBunny` (`WorldFile.cs:1409-1411`),
    // the 4829/4830/4910 Pet License use-unlocks. At the union merge these
    // 3 bytes seat [57..60] of the v18 head.
    // v18 UNION fixed head, batch-M compose (research/218 §1-FULL.2 per
    // g88 103 §L3-ARBITER A3 — the A3 offsets; the 64a-stable
    // books-in-prefix order is OVERRULED). The lanes present in this batch
    // seat their blocks at the A3 offsets: g70 forest [0..16] → g71 surface
    // [47..50] → identity [71..115]. The UNCLAIMED seats (g72 cave [16..47]
    // — lands next in this batch; g69 crimson [50], c39 moon [51..56],
    // g71 underworld [56], g87 pets [57..60], d125 empress [60], g90 books
    // [62..64] — other batches) write their `World::new` defaults as
    // placeholders so the identity block keeps its A3 offset; each claimant
    // replaces its placeholder with the live write at its landing. The
    // d109 dense-variants block rides LAST (not in this batch).
    //
    // LAND-MD SUPERSEDE (Lead arbitration v615 / f43b): batch-M seated a
    // 107-byte head; the arbitration mandates a 115-byte head. The 6-byte
    // flag tail (crimson [50] + moon quintet [51..56]) is UNCHANGED; the HEAD
    // gains f43b's `blue` at [61] and the 7 slime unlock bytes at [64..71],
    // books move [61..63] → [62..64], and the 44-byte identity block moves
    // [63..107] → [71..115]. Every truncation constant moved 107 → 115. (The
    // 107-byte layout never shipped, so there is no legacy shape to read.)
    //
    // DEVIATION (a15-save03-9): the head is **not** strict C# row order. The
    // C# writes `treeStyle[0..3]` in the forest seat (`WorldFile.cs:1273-1276`)
    // and `treeBG1`/`treeBG2..4` much later (`:1335`, `:1394-1396`); the port
    // seats `World.forest_bg_styles` at [12..16] and carries the C#
    // `treeStyle[0..3]` in the v23 tail (`write_flags_v23`), matched by the
    // `parse` v18 arm and `read_flags_v23`. The values round-trip; only the
    // seat differs from the C# row.
    for x in world.tree_x {
        w.write_all(&x.to_le_bytes())?; // [0..12]
    }
    w.write_all(&world.forest_bg_styles)?; // [12..16] treeBG1..4
    // [16..47] cave block (W4-g72 — `WorldFile.cs:1277-1283`, the same
    // values the `.wld` flags block carries; caveBackX[3] never persisted).
    for i in 0..3 {
        w.write_all(&world.cave_back_x[i].to_le_bytes())?; // [16..28]
    }
    for &s in &world.cave_back_style {
        w.write_all(&s.to_le_bytes())?; // [28..44]
    }
    w.write_all(&[
        world.ice_back_style as u8,
        world.jungle_back_style as u8,
        world.hell_back_style as u8,
    ])?; // [44..47] (.trwld seats one byte each)
    w.write_all(&[
        world.snow_bg_style,
        world.desert_bg_style,
        world.ocean_bg_style,
    ])?; // [47..50]
    // [50..56] crimson + moon bosses — the W4-f45 flags-second-half fields
    // are World-owned now (the g69/c39 claimant hunks supersede at their
    // landings; the values are the same World mirrors).
    // v18 TAIL GROUP — 9 bytes, LAND-K SUPERSET, MARKER FOR GROUP 5:
    // crimson [50] (1) + moon-boss quintet [51..56] (5) + town-pet license
    // [57..60] (3). K's 9-byte end-of-file tail (MD's 6-byte crimson+quintet
    // PLUS the 3-byte pet-license group) is fully absorbed INTO this SEALED
    // 115-byte head at its A3 offsets — do NOT append it a second time.
    // GROUP 5: batch-B's d109 additions (dungeonX/Y 8 B + the dense variants
    // block) append AFTER this head; they do NOT touch the [50..60] seats.
    w.write_all(&[u8::from(world.crimson)])?; // [50] :1298
    w.write_all(&[
        u8::from(world.downed_halloween_king),
        u8::from(world.downed_halloween_tree),
        u8::from(world.downed_christmas_ice_queen),
        u8::from(world.downed_christmas_santank),
        u8::from(world.downed_christmas_tree),
    ])?; // [51..56] :1364-1368
    w.write_all(&[world.underworld_bg_style])?; // [56] :1393 (g71 seat, live)
    // [57..71] pets/empress/blue/books/7 slimes — f45-owned mirrors, with
    // the f43b arbitration adding `blue` + the seven slime-colour unlocks.
    w.write_all(&[
        u8::from(world.bought_cat),
        u8::from(world.bought_dog),
        u8::from(world.bought_bunny),
    ])?; // [57..60] :1409-1411
    w.write_all(&[u8::from(world.downed_empress_of_light)])?; // [60] :1412
    // f43b slot: the blue town-slime unlock (`WorldFile.cs:1415`).
    w.write_all(&[u8::from(world.unlocked_slime_blue_spawn)])?; // [61] :1415
    w.write_all(&[
        u8::from(world.combat_book_volume_two_was_used),
        u8::from(world.peddlers_satchel_was_used),
    ])?; // [62..64] :1424-1425
    // f43b slot: the seven remaining town-slime colour unlocks
    // (`WorldFile.cs:1426-1432`, the W4-f45 Ph13 mirrors).
    w.write_all(&[
        u8::from(world.unlocked_slime_green_spawn),
        u8::from(world.unlocked_slime_old_spawn),
        u8::from(world.unlocked_slime_purple_spawn),
        u8::from(world.unlocked_slime_rainbow_spawn),
        u8::from(world.unlocked_slime_red_spawn),
        u8::from(world.unlocked_slime_yellow_spawn),
        u8::from(world.unlocked_slime_copper_spawn),
    ])?; // [64..71] :1426-1432
    // v18: the world-identity block (W4-c43) — the `.wld` header's identity
    // fields (`WorldFile.cs:1242-1244` + `SaveWorldFlags:1267-1268`), the
    // same values the retail writer emits; a `.trwld` round trip used to
    // drop them.
    // [71..115] identity block (c43/f45 claim — the fields already live on
    // World; the .trwld never persisted them before v18).
    w.write_all(&world.generator_version.to_le_bytes())?; // [71..79]
    w.write_all(&world.unique_id)?; // [79..95]
    w.write_all(&world.world_id.to_le_bytes())?; // [95..99]
    w.write_all(&world.creation_time.to_le_bytes())?; // [99..107]
    w.write_all(&world.last_played.to_le_bytes())?; // [107..115]
    // W4-d109 / batch-B (the save half of S1-A-3): the dungeon entrance
    // anchor (`Main.cs:1214-1216`, `WorldFile.cs:1296-1297`) and the packed
    // framing-variants block ride AFTER group4's SEALED 115-byte head. They
    // do NOT touch the [50..60] v18 tail seats (crimson [50] + moon quintet
    // [51..56] + pet license [57..60]) — no byte is double-booked.
    w.write_all(&world.dungeon_x.to_le_bytes())?; // [115..119]
    w.write_all(&world.dungeon_y.to_le_bytes())?; // [119..123]
    // v24: the v18 dense `World::variants` block is gone. The C# never
    // serializes the runtime bits (`SaveWorldTiles` `WorldFile.cs:1450-1629`);
    // the seed-pinned `frame_world`/`frame_walls` pass re-rolls the identical
    // values on load, exactly like a `.wld` load or a generated world. The
    // downgrade seam still emits it for a v18..v23 target.
    if version < 24 {
        w.write_all(&world.variants)?; // [123..123 + width*height]
    }
    // v18: the banner claimable counts (`BannerSystem.Save`'s
    // `claimableBanners` half, `BannerSystem.cs:180-185`) — a u32 count, then
    // per banner the id (i32) and the count (u16). The port's sparse map
    // where the vanilla writes a dense `ushort[293]` array (W4-e24).
    w.write_all(&(side.banner_claimable.len() as u32).to_le_bytes())?;
    for c in &side.banner_claimable {
        w.write_all(&c.banner.to_le_bytes())?;
        w.write_all(&c.count.to_le_bytes())?;
    }
    // v20: the per-world Journey powers — the C#'s section 11
    // (`WorldFile.SaveCreativePowers:3474` / `CreativePowerManager
    // .SaveToWorld:125-137`). Port-native shape: a u32 count, then per record
    // the registration-order id (u16), a payload-kind byte (0 = `bool`,
    // 1 = `f32`) and the *derived* value the state owner carries (the `.wld`
    // codec's remap is that module's seam). A pre-v20 file loads none.
    w.write_all(&(side.creative_powers.records.len() as u32).to_le_bytes())?;
    for (id, value) in &side.creative_powers.records {
        w.write_all(&id.to_le_bytes())?;
        match value {
            crate::wld::sections::creative_powers::WldCreativeValue::Bool(v) => {
                w.write_all(&[0, u8::from(*v)])?;
            }
            crate::wld::sections::creative_powers::WldCreativeValue::F32(v) => {
                w.write_all(&[1])?;
                w.write_all(&v.to_le_bytes())?;
            }
        }
    }
    // v21: the Angler's per-day state (D5-1) — `SaveWorldFlags`'s
    // `anglerWhoFinishedToday` count + names (`WorldFile.cs:1346-1350`, the
    // `anglerWhoFinishedToday.Count` i32 then a string each) plus the port's
    // SP collapse of `Main.anglerQuestFinished`/the hand-in bool. The `.wld`
    // re-derives `anglerQuestFinished` from the list after `LoadWorld`
    // (`WorldGen.cs:6779-6782`); a `.trwld` had no list, so the hand-in reset
    // on every reload of a port-native world. The string shape follows the
    // file's convention (u32 byte length + UTF-8, like the chest names).
    w.write_all(&(world.angler_who_finished_today.len() as u32).to_le_bytes())?;
    for name in &world.angler_who_finished_today {
        let bytes = name.as_bytes();
        w.write_all(&(bytes.len() as u32).to_le_bytes())?;
        w.write_all(bytes)?;
    }
    w.write_all(&[
        u8::from(world.angler_quest_finished),
        u8::from(world.angler_quest_turned_in),
    ])?;
    // v22: the saved/unlocked seller booleans (T21-2) — the remaining
    // `SaveWorldFlags` lines the port had World fields for but never wrote.
    // Appended so a pre-v22 (`<= 21`) file ends exactly at the Angler trailer
    // and the new tail is simply absent.
    write_flags_v22(w, world)?;
    // v23: the consolidated persistent `SaveWorldFlags` world tail
    // (T21-3/T21-4, F1). It rides after v22's fixed 13-byte tail, so the v22
    // layout is unchanged; a pre-v23 file ends there and is not asked for
    // these bytes.
    write_flags_v23(w, world, side, version)?;
    Ok(())
}

/// The fixed size of the v22 flags tail — five `saved*` booleans
/// (`WorldFile.cs:1311,1353-1355,1390`) and eight `unlocked*Spawn` booleans
/// (`:1416-1423`), one byte each. The back-compat tests subtract it from the
/// end of a current-writer payload.
const V22_FLAGS_LEN: usize = 5 + 8;

/// v22: `SaveWorldFlags`'s saved/unlocked seller booleans, in the C# write
/// order. The `.trwld` used to persist only `savedGoblin` (v6), so a native
/// reload forgot which bound NPCs had been rescued and which sellers the
/// player had already unlocked for respawn (T21-2).
fn write_flags_v22(w: &mut impl Write, world: &World) -> Result<()> {
    w.write_all(&[
        // `WorldFile.cs:1311` — `NPC.savedWizard`.
        u8::from(world.saved_wizard),
        // `:1353-1355` — `NPC.savedStylist`/`savedTaxCollector`/`savedGolfer`.
        u8::from(world.saved_stylist),
        u8::from(world.saved_tax_collector),
        u8::from(world.saved_golfer),
        // `:1390` — `NPC.savedBartender`.
        u8::from(world.saved_bartender),
        // `:1416-1423` — the eight `unlocked*Spawn` seller unlocks
        // (`unlockedMerchantSpawn`, `unlockedDemolitionistSpawn`,
        // `unlockedPartyGirlSpawn`, `unlockedDyeTraderSpawn`,
        // `unlockedTruffleSpawn`, `unlockedArmsDealerSpawn`,
        // `unlockedNurseSpawn`, `unlockedPrincessSpawn`).
        u8::from(world.unlocked_merchant_spawn),
        u8::from(world.unlocked_demolitionist_spawn),
        u8::from(world.unlocked_party_girl),
        u8::from(world.unlocked_dye_trader_spawn),
        u8::from(world.unlocked_truffle_spawn),
        u8::from(world.unlocked_arms_dealer_spawn),
        u8::from(world.unlocked_nurse_spawn),
        u8::from(world.unlocked_princess),
    ])?;
    Ok(())
}

/// The v23 trailer's length footer width: a `u32` copy of the block's total
/// byte length (including this footer), so the test-only
/// [`downgrade_trwld_header`] can peel a variable-length block without parsing
/// it. A reader ignores it (append-only files may carry trailing bytes).
const V23_LEN_FOOTER: usize = 4;

/// The smallest v23 trailer (empty celebrant/extra lists + empty manifest): the
/// fixed fields plus the length footer. Used only to sanity-check the downgrade
/// peel against a truncated buffer. The v25 field widths (the `numClouds`
/// `short`, 153 B) make the floor 153; a v24 trailer is 2 B longer, a v30
/// trailer (the v30 no_spiders_seed byte, A09-0214) 1 B longer, and both still
/// pass the floor.
const V23_MIN_LEN: usize = 153;

/// v23: the consolidated remaining `SaveWorldFlags` world-tail state (T21-3/
/// T21-4, F1). The `.trwld` had `World` fields for all of these but no writer,
/// so a native reload reset the event/wind progress and the tree-top
/// variations. The block rides after v22's fixed 13-byte tail and is
/// length-footered as described on [`V23_LEN_FOOTER`].
fn write_flags_v23(
    w: &mut impl Write,
    world: &World,
    side: &WorldSide,
    version: u32,
) -> Result<()> {
    // The reader hard-caps the three length-prefixed fields (`read_flags_v23`:
    // celebrants/extra spawn points <= 1<<16, manifest <= 1<<20). Enforce the
    // same domain here so a save can never emit a buffer the reader refuses.
    if world.party_celebrants.len() > 1 << 16 {
        bail!(
            "party celebrant count {} exceeds the 65536 read cap",
            world.party_celebrants.len()
        );
    }
    // The C# `ExtraSpawnPointManager.Write` casts the count to one byte
    // (`writer.Write((byte)extraSpawnPoints.Length)`,
    // `ExtraSpawnPointManager.cs:451`, read back at `:439`) with no range
    // check, so 256 silently wraps to 0 and corrupts the stream. The port
    // refuses >255 instead of reproducing that silent wrap (recorded
    // deviation, docs/ANALYSIS.md); the port-native v23 block keeps a `u32`
    // count (see the writer below).
    if world.extra_spawn_points.len() > 255 {
        bail!(
            "extra spawn point count {} exceeds 255 (C# casts the count to byte and silently wraps)",
            world.extra_spawn_points.len()
        );
    }
    if world.manifest_json.len() > 1 << 20 {
        bail!(
            "world manifest length {} exceeds the 1 MiB read cap",
            world.manifest_json.len()
        );
    }
    // The reader also caps the appended seed text at 1 MiB (and requires its
    // length to fill the space before the footer, `read_flags_v23`): enforce
    // the same domain here so an oversized seed is never silently dropped.
    if world.seed_text_known && world.seed_text.len() > 1 << 20 {
        bail!(
            "seed text length {} exceeds the 1 MiB read cap",
            world.seed_text.len()
        );
    }
    let mut b: Vec<u8> = Vec::new();
    b.write_all(&[
        u8::from(world.saved_mech),             // `WorldFile.cs:1312`
        u8::from(world.downed_clown),           // `:1314`
        u8::from(world.after_party_of_doom),    // `:1322`
    ])?;
    for style in world.tree_style {
        b.write_all(&style.to_le_bytes())?; // `WorldFile.cs:1273-1276` (treeStyle 0..3)
    }
    b.write_all(&world.cloud_bg_active.to_le_bytes())?; // `:1343`
    // `WorldFile.cs:1344` writes `(short)Main.numClouds`; v25 narrowed the
    // field to that 2-byte width. A v24 file keeps the old 4-byte copy so the
    // already-written saves still parse (`a15-save04-1`).
    if version >= 25 {
        b.write_all(&(world.num_clouds as i16).to_le_bytes())?;
    } else {
        b.write_all(&world.num_clouds.to_le_bytes())?;
    }
    b.write_all(&world.wind_speed_target.to_le_bytes())?; // `:1345`
    b.write_all(&[u8::from(world.saved_angler)])?; // `:1351`
    b.write_all(&world.angler_quest.to_le_bytes())?; // `:1352`
    b.write_all(&world.cultist_delay.to_le_bytes())?; // `:1357`
    b.write_all(&[
        u8::from(world.fast_forward_to_dawn),   // `:1359`
        u8::from(world.fast_forward_to_dusk),   // `:1433`
        u8::from(world.downed_martians),        // `:1361`
        u8::from(world.downed_ancient_cultist), // `:1362`
        u8::from(world.lunar_apocalypse_is_up), // `:1377`
        u8::from(world.party_manual),           // `:1378`
        u8::from(world.party_genuine),          // `:1379`
    ])?;
    b.write_all(&world.party_cooldown.to_le_bytes())?; // `:1380`
    b.write_all(&(world.party_celebrants.len() as u32).to_le_bytes())?;
    for id in &world.party_celebrants {
        b.write_all(&id.to_le_bytes())?; // `:1381-1385`
    }
    b.write_all(&[u8::from(world.sandstorm_happening)])?; // `:1386`
    b.write_all(&world.sandstorm_time_left.to_le_bytes())?; // `:1387`
    b.write_all(&world.sandstorm_severity.to_le_bytes())?; // `:1388`
    b.write_all(&world.sandstorm_intended_severity.to_le_bytes())?; // `:1389`
    b.write_all(&world.lantern_night_cooldown.to_le_bytes())?; // `:1398`
    b.write_all(&[
        u8::from(world.lantern_night_genuine), // `:1399`
        u8::from(world.lantern_night_manual),  // `:1400`
        u8::from(world.lantern_night_next_night_is_genuine), // `:1401`
        u8::from(world.dd2_downed_t1),         // `DD2Event.Save`
        u8::from(world.dd2_downed_t2),
        u8::from(world.dd2_downed_t3),
        u8::from(world.combat_book_was_used),  // `:1397`
        u8::from(world.downed_deerclops),      // `:1414`
    ])?;
    b.write_all(&world.meteor_shower_count.to_le_bytes())?; // `:1439`
    b.write_all(&world.coin_rain.to_le_bytes())?; // `:1440`
    // Port-native shape for the extra spawn points: a `u32` count then
    // `(i16, i16)` pairs. The C# `ExtraSpawnPointManager.Write`
    // (`ExtraSpawnPointManager.cs:449-457`) writes a `byte` count and
    // `(short)` pairs; the count width is a recorded port deviation (the
    // v23..v26 files on disk share this layout; the cap is held to 255).
    b.write_all(&(world.extra_spawn_points.len() as u32).to_le_bytes())?;
    for &(x, y) in &world.extra_spawn_points {
        b.write_all(&x.to_le_bytes())?; // `ExtraSpawnPointManager.Write`
        b.write_all(&y.to_le_bytes())?;
    }
    // Port-native shape for `WorldGen.TreeTops`: thirteen raw `i32` values.
    // The C# `TreeTopsInfo.Save` (`TreeTopsInfo.cs:42-49`) prefixes the
    // `_variations.Length` count (`writer.Write(_variations.Length)`, `:44`)
    // before the thirteen `writer.Write(_variations[i])` values, and `Load`
    // (`:58-62`) reads that count first; the port-native v23 tail omits the
    // prefix (recorded deviation — v23..v26 files on disk share this layout).
    // `TreeTopsInfo.Save` (`:42-49`) writes the count then each `_variations[i]`
    // as a full `int32`; `World.tree_tops` is `[i32; 13]`, so the values
    // round-trip unclamped (c28798-c28806).
    for v in world.tree_tops {
        b.write_all(&v.to_le_bytes())?;
    }
    b.write_all(&[u8::from(world.downed_mech_boss_any)])?; // `:1306` (D5-8)
    // The seasonal force flags (`:1403-1404`) and the `WorldGen.Manifest`
    // JSON (`:1447`, D5-6).
    b.write_all(&[
        u8::from(world.force_halloween_for_today),
        u8::from(world.force_xmas_for_today),
    ])?;
    if version >= 30 {
        // A09-0214 — `WorldFile.cs:1446` `writer.Write(Main.noSpidersSeed)`;
        // the `.wld` read is `:2537` (`version >= 328`).
        b.write_all(&[u8::from(world.no_spiders_seed)])?;
    }
    let manifest = world.manifest_json.as_bytes();
    b.write_all(&(manifest.len() as u32).to_le_bytes())?;
    b.write_all(manifest)?;
    // v28: the shimmered town-NPC list (`SaveNPCs` block A, `WorldFile.cs:1731-1739`:
    // `writer.Write(array.Count(value: true))` then each true index). Rides
    // after the manifest and before the seed text so a pre-v28 file parses
    // unchanged.
    if version >= 28 {
        b.write_all(&(side.shimmered.len() as u32).to_le_bytes())?;
        for &index in &side.shimmered {
            b.write_all(&index.to_le_bytes())?;
        }
        // `SaveNPCs` block C (`WorldFile.cs:1763-1774`): the `SavesAndLoads`
        // passives. Port-native shape: a u32 count, then per record the
        // internal kind id (u16) and the pixel position (f32 pair).
        b.write_all(&(side.towers.len() as u32).to_le_bytes())?;
        for tower in &side.towers {
            b.write_all(&tower.kind.to_le_bytes())?;
            b.write_all(&tower.x.to_le_bytes())?;
            b.write_all(&tower.y.to_le_bytes())?;
        }
        // `SaveTownManager` (`WorldFile.cs:3447-3451`): the town rooms —
        // the same `(npcID, X, Y)` triples as `TownRoomManager.Save:98-102`.
        b.write_all(&(side.town_rooms.len() as u32).to_le_bytes())?;
        for room in &side.town_rooms {
            b.write_all(&room.npc_id.to_le_bytes())?;
            b.write_all(&room.x.to_le_bytes())?;
            b.write_all(&room.y.to_le_bytes())?;
        }
        // `SaveBestiary` (`WorldFile.cs:3458-3462`): the two credit-id sets
        // beside the kill counts (`NPCWasNearPlayerTracker`/`NPCWasChatWith
        // Tracker`), the file's u32-length UTF-8 string shape.
        for ids in [&side.bestiary_sights, &side.bestiary_chats] {
            b.write_all(&(ids.len() as u32).to_le_bytes())?;
            for id in ids {
                let bytes = id.as_bytes();
                b.write_all(&(bytes.len() as u32).to_le_bytes())?;
                b.write_all(bytes)?;
            }
        }
    }
    // The original seed text (`WorldFile.cs:1241` writes
    // `WorldFileData.SeedText` into the `.wld`). It rides before the length
    // footer; an older v23 file (written before this field) has only the
    // footer there. A world that never had a text (`seed_text_known == false`,
    // e.g. `World::new`) appends nothing, which keeps the fixture byte layout.
    if world.seed_text_known {
        let text = world.seed_text.as_bytes();
        b.write_all(&(text.len() as u32).to_le_bytes())?;
        b.write_all(text)?;
    }
    let total = b.len() + V23_LEN_FOOTER;
    b.write_all(&(total as u32).to_le_bytes())?;
    w.write_all(&b)?;
    Ok(())
}

/// The seed-text section of a v23+ trailer block: the bytes
/// [`write_flags_v23`] emits without the trailing [`V23_LEN_FOOTER`] length
/// word. Walks the block's fixed and length-prefixed fields to the appended
/// `WorldFileData.SeedText` copy (`WorldFile.cs:1241`; `save.rs:1795-1804`)
/// and returns it when a u32 length fills the rest of the block; `None` for a
/// malformed block or an older v23 file that ends at its footer (A08-0176 —
/// lets the world-select listing read the literal seed text from the file
/// tail without parsing the tile body).
pub fn seed_text_from_v23_block(block: &[u8], version: u32) -> Option<String> {
    let mut r = crate::binio::Reader::new(block);
    // saved_mech/downed_clown/after_party_of_doom, tree_style[4],
    // cloud_bg_active, num_clouds (i16 since v25, i32 before), wind_speed,
    // angler trio, seven flag bytes, party_cooldown.
    r.skip(3 + 16 + 4)?;
    r.skip(if version >= 25 { 2 } else { 4 })?;
    r.skip(4 + 1 + 4 + 4 + 7 + 4)?;
    let celebrants = (r.u32()? as i32).max(0) as usize;
    if celebrants > 1 << 16 {
        return None;
    }
    r.skip(celebrants.checked_mul(4)?)?;
    // sandstorm (bool + i32 + f32 + f32), lantern-night cool + eight bools,
    // meteor_shower_count, coin_rain.
    r.skip(1 + 4 + 4 + 4)?;
    r.skip(4 + 8 + 4 + 4)?;
    let extra = (r.u32()? as i32).max(0) as usize;
    if extra > 255 {
        return None;
    }
    r.skip(extra.checked_mul(4)?)?;
    // tree_tops[13], downed_mech_boss_any, force_halloween, force_xmas.
    r.skip(13 * 4 + 3)?;
    if version >= 30 {
        r.skip(1)?; // v30 no_spiders_seed (A09-0214)
    }
    let manifest_len = r.u32()? as usize;
    if manifest_len > 1 << 20 {
        return None;
    }
    r.skip(manifest_len)?;
    if version >= 28 {
        let shimmered = (r.u32()? as i32).max(0) as usize;
        if shimmered > 1 << 16 {
            return None;
        }
        r.skip(shimmered.checked_mul(4)?)?;
        let towers = (r.u32()? as i32).max(0) as usize;
        if towers > 1 << 16 {
            return None;
        }
        r.skip(towers.checked_mul(10)?)?; // u16 kind + two f32
        let rooms = (r.u32()? as i32).max(0) as usize;
        if rooms > 1 << 16 {
            return None;
        }
        r.skip(rooms.checked_mul(12)?)?; // three i32
        for _ in 0..2 {
            let count = (r.u32()? as i32).max(0) as usize;
            if count > 1 << 16 {
                return None;
            }
            for _ in 0..count {
                let len = r.u32()? as usize;
                r.skip(len)?;
            }
        }
    }
    if r.remaining() == 0 {
        return None; // older v23 file / seed_text_known == false
    }
    let len = r.u32()? as usize;
    if len > 1 << 20 || len != r.remaining() {
        return None;
    }
    String::from_utf8(r.take(len)?.to_vec()).ok()
}

/// The fixed size of the v6 flags block (16 + 16 bools, 14 i32s, 2 f64s, 1 f32) —
/// a back-compat test truncates exactly this many bytes.
const V6_FLAGS_LEN: usize = 16 + 16 + 14 * 4 + 2 * 8 + 4;

/// v6: the flags block — the port's `World` fields that the C#
/// `SaveWorldFlags` persists (`WorldFile.cs:1255-1448`), grouped with the C#
/// line citations. The port's extra state that the C# does not save (the
/// slime-rain flag/kill counter, the DD2 wave counter, the tower shields as
/// live values) rides its group with the deviation noted; the runtime-only
/// fields (the WoF/Golem/boss write-through anchors, `travel_shop`, the
/// App-side weather block) stay out.
fn write_flags_v6(w: &mut impl Write, world: &World) -> Result<()> {
    // `_tempBloodMoon`/`_tempEclipse` (`:1294-1295`), the downed-boss ladder
    // (`:1299-1310`: Boss1/2/3, QueenBee, MechBoss1/2/3, PlantBoss, GolemBoss,
    // SlimeKing, savedGoblin — `savedWizard`/`savedMech`/`savedStylist` etc.
    // ride the v22 tail below) and the invasion downed flags (`:1313-1316`).
    // `unlockedSlimeBlueSpawn` (`:1415`) is NOT in this block: it rides the
    // v18 fixed head [61] (`write_flags_v18`) and `downed_clown` (`:1314`)
    // the v23 block (`write_flags_v23`).
    w.write_all(&[
        u8::from(world.blood_moon),
        u8::from(world.eclipse),
        u8::from(world.downed_eoc),
        u8::from(world.downed_eow),
        u8::from(world.downed_skeletron),
        u8::from(world.downed_queen_bee),
        u8::from(world.downed_mech_boss1),
        u8::from(world.downed_mech_boss2),
        u8::from(world.downed_mech_boss3),
        u8::from(world.downed_plant_boss),
        u8::from(world.downed_golem),
        u8::from(world.downed_slime_king),
        u8::from(world.saved_goblin),
        u8::from(world.downed_goblins),
        u8::from(world.downed_frost),
        u8::from(world.downed_pirates),
    ])?;
    // `shadowOrbSmashed`/`spawnMeteor`/`hardMode` (`:1317-1321`), the DD2
    // event flag, `downedMoonlord` (`:1363`), `slimeRainTime`'s companion flag
    // and kill counter (port-only), `TowerActive*` (`:1373-1376`) and
    // `downedTower*` (`:1369-1372`). A09-0215 — `DD2Event.Save`
    // (`DD2Event.cs:152-157`) persists only the tiers (`write_flags_v23`);
    // `LoadWorld` runs `WorldGen.clearWorld` -> `DD2Event.ResetProgressEntirely`
    // (`WorldGen.cs:7057`, `DD2Event.cs:173-181`), so the live event slots
    // stay frozen in this block for layout back-compat but are written as the
    // reset state (false/0) and discarded on read.
    w.write_all(&[
        u8::from(world.shadow_orb_smashed),
        u8::from(world.spawn_meteor),
        u8::from(world.hard_mode),
        0, // `dd2_event_ongoing` (live, not saved — A09-0215)
        0, // `dd2_lost` (live, not saved — A09-0215)
        u8::from(world.downed_moon_lord),
        u8::from(world.slime_rain),
        u8::from(world.tower_active_solar),
        u8::from(world.tower_active_vortex),
        u8::from(world.tower_active_nebula),
        u8::from(world.tower_active_stardust),
        u8::from(world.downed_tower_solar),
        u8::from(world.downed_tower_vortex),
        u8::from(world.downed_tower_nebula),
        u8::from(world.downed_tower_stardust),
        0, // reserved — keeps the two bool groups 16 bytes each
    ])?;
    // `shadowOrbCount`/`altarCount` (`:1319-1320`), the invasion block
    // (`:1323-1326` + `invasionSizeStart` `:1356`), the slime-rain counter
    // (port-only), the DD2 wave counters (frozen, live-only — A09-0215) and
    // the tower shields — the C# never saves the shields; its load re-arms
    // every active tower to `ShieldStrengthTowerMax` (`WorldFile.cs:2261-2276`).
    // The four slots stay in the frozen block for back-compat, but the reader
    // discards them.
    for v in [
        world.shadow_orb_count,
        world.altars_smashed,
        world.invasion_delay,
        world.invasion_size,
        world.invasion_type,
        world.invasion_size_start,
        world.slime_rain_kills,
        0, // `dd2_wave` (live, not saved — A09-0215)
        0, // `dd2_spawn_hold` (live, not saved — A09-0215)
        world.tower_shield_solar,
        world.tower_shield_vortex,
        world.tower_shield_nebula,
        world.tower_shield_stardust,
        world.lunar_shield_power_normal,
    ] {
        w.write_all(&v.to_le_bytes())?;
    }
    w.write_all(&world.invasion_x.to_le_bytes())?;
    w.write_all(&world.slime_rain_time.to_le_bytes())?;
    w.write_all(&0f32.to_le_bytes())?; // `dd2_wave_kills` (live — A09-0215)
    Ok(())
}

/// The v6 flags block reader — the exact inverse of `write_flags_v6`.
fn read_flags_v6(r: &mut Reader<'_>, world: &mut World) -> Result<()> {
    let a = r.take(16)?;
    world.blood_moon = a[0] != 0;
    world.eclipse = a[1] != 0;
    world.downed_eoc = a[2] != 0;
    world.downed_eow = a[3] != 0;
    world.downed_skeletron = a[4] != 0;
    world.downed_queen_bee = a[5] != 0;
    world.downed_mech_boss1 = a[6] != 0;
    world.downed_mech_boss2 = a[7] != 0;
    world.downed_mech_boss3 = a[8] != 0;
    world.downed_plant_boss = a[9] != 0;
    world.downed_golem = a[10] != 0;
    world.downed_slime_king = a[11] != 0;
    world.saved_goblin = a[12] != 0;
    world.downed_goblins = a[13] != 0;
    world.downed_frost = a[14] != 0;
    world.downed_pirates = a[15] != 0;
    let b = r.take(16)?;
    world.shadow_orb_smashed = b[0] != 0;
    world.spawn_meteor = b[1] != 0;
    world.hard_mode = b[2] != 0;
    // b[3]/b[4] are the frozen `dd2_event_ongoing`/`dd2_lost` slots — live
    // event state the C# never saves (A09-0215); discarded after the reads.
    world.downed_moon_lord = b[5] != 0;
    world.slime_rain = b[6] != 0;
    world.tower_active_solar = b[7] != 0;
    world.tower_active_vortex = b[8] != 0;
    world.tower_active_nebula = b[9] != 0;
    world.tower_active_stardust = b[10] != 0;
    world.downed_tower_solar = b[11] != 0;
    world.downed_tower_vortex = b[12] != 0;
    world.downed_tower_nebula = b[13] != 0;
    world.downed_tower_stardust = b[14] != 0;
    for field in [
        &mut world.shadow_orb_count,
        &mut world.altars_smashed,
        &mut world.invasion_delay,
        &mut world.invasion_size,
        &mut world.invasion_type,
        &mut world.invasion_size_start,
        &mut world.slime_rain_kills,
        &mut world.dd2_wave,
        &mut world.dd2_spawn_hold,
        &mut world.tower_shield_solar,
        &mut world.tower_shield_vortex,
        &mut world.tower_shield_nebula,
        &mut world.tower_shield_stardust,
        &mut world.lunar_shield_power_normal,
    ] {
        *field = r.i32()?;
    }
    // `Main.invasionType` is the only C# source; the port's `invasion_goblins`
    // mirror must follow it on every load (`.wld` / `.trwld`), not only on the
    // runtime start/update passes.
    world.invasion_goblins = world.invasion_type == 1;
    // `WorldFile.cs:2261-2276`: the `.wld` never stores the shield strengths;
    // the load re-arms every **active** tower to `ShieldStrengthTowerMax` and
    // leaves an inactive tower's value untouched (the C# has no `else`
    // branch). The port keeps the four slots in the frozen block for
    // back-compat; only an inactive tower keeps the persisted value.
    let shield_max = if world.downed_moon_lord {
        world.lunar_shield_power_normal / 2
    } else {
        world.lunar_shield_power_normal
    };
    if world.tower_active_solar {
        world.tower_shield_solar = shield_max;
    }
    if world.tower_active_vortex {
        world.tower_shield_vortex = shield_max;
    }
    if world.tower_active_nebula {
        world.tower_shield_nebula = shield_max;
    }
    if world.tower_active_stardust {
        world.tower_shield_stardust = shield_max;
    }
    world.invasion_x = r.f64()?;
    world.slime_rain_time = r.f64()?;
    world.dd2_wave_kills = r.f32()?;
    // A09-0215 — `LoadWorld` runs `WorldGen.clearWorld` ->
    // `DD2Event.ResetProgressEntirely` (`WorldGen.cs:7057`,
    // `DD2Event.cs:173-181`) before `LoadWorldFlags` (`WorldFile.cs:2003-2004`),
    // and `DD2Event.Save` persists only the tiers. A reload aborts the Old
    // One's Army: the frozen live slots are discarded.
    world.dd2_event_ongoing = false;
    world.dd2_lost = false;
    world.dd2_wave = 0;
    world.dd2_spawn_hold = 0;
    world.dd2_wave_kills = 0.0;
    Ok(())
}

fn write_tile(w: &mut impl Write, t: &Tile) -> Result<()> {
    w.write_all(&t.kind.to_le_bytes())?;
    w.write_all(&t.wall.to_le_bytes())?;
    w.write_all(&t.frame_x.to_le_bytes())?;
    w.write_all(&t.frame_y.to_le_bytes())?;
    w.write_all(&[
        t.liquid,
        t.flags,
        t.slope(),
        t.paint(),
        t.wall_col(),
        t.wall_row(),
    ])?;
    Ok(())
}

pub fn load(path: &Path) -> Result<(World, WorldSide)> {
    let (world, side, _version) = load_with_version(path)?;
    Ok((world, side))
}

/// [`load`] plus the `.trwld` header format version (gates the pre-v9
/// sidecar fallbacks, e.g. `App::new`'s bestiary arm).
pub fn load_with_version(path: &Path) -> Result<(World, WorldSide, u32)> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let (mut world, side, version) =
        parse_with_version(&data).with_context(|| format!("parsing {}", path.display()))?;
    // A09-0254 — `WorldFile.cs:748` `ClearTempTiles()` runs for every load
    // format (the `.wld` parser already calls it, the `.trwld` path did not):
    // the transient MagicalIceBlock 127 / MysticSnakeRope 504 tiles are killed
    // after decoding, like the C# `LoadWorld` tail (`WorldFile.cs:633-645`).
    crate::wld::clear_temp_tiles(&mut world);
    Ok((world, side, version))
}

/// The engine's largest selectable world (`Main.maxTilesX`/`Main.maxTilesY`);
/// `parse`'s size guard rejects anything above these before the tile vectors
/// are allocated.
const MAX_TILES_X: i32 = 8400;
const MAX_TILES_Y: i32 = 2400;

pub fn parse(data: &[u8]) -> Result<(World, WorldSide)> {
    let (world, side, _version) = parse_with_version(data)?;
    Ok((world, side))
}

/// [`parse`] plus the `.trwld` header format version.
pub fn parse_with_version(data: &[u8]) -> Result<(World, WorldSide, u32)> {
    let mut r = Reader::new(data);
    if r.take(8)? != MAGIC {
        bail!("not a TRWLD save");
    }
    let version = r.u32()?;
    if version == 0 || version > VERSION {
        bail!("unsupported TRWLD version {version}");
    }
    let seed = r.u64()?;
    let name_len = r.u32()? as usize;
    // The file's string convention is UTF-8 (what `BinaryWriter.Write(string)`
    // emits); `.NET ReadString` throws on invalid bytes, so reject rather than
    // silently replace them (`from_utf8_lossy`).
    let name = String::from_utf8(r.take(name_len)?.to_vec())
        .map_err(|e| anyhow!("world name is not UTF-8: {e}"))?;
    let width = r.i32()?;
    let height = r.i32()?;
    // `Main.maxTilesX`/`Main.maxTilesY`'s engine ceiling (the largest selectable
    // world); a header above it cannot be a world this engine wrote, so bail
    // here — `World::new` would otherwise allocate ~4·10^8 tiles (multi-GB)
    // from the untrusted size before a single tile byte is read.
    if width <= 0 || height <= 0 || width > MAX_TILES_X || height > MAX_TILES_Y {
        bail!("implausible world size {width}x{height}");
    }
    let mut world = World::new(name, width, height);
    world.seed = seed;
    // The native `.trwld` stores only the derived u64; the decimal text is the
    // `.wld` writer's representation if this world is ever exported.
    world.set_seed_text(seed.to_string());
    // v19: the world's `Main.GameMode` (the header field's read); a pre-v19
    // file keeps `World::new`'s Classic 0 (K5-1).
    if version >= 19 {
        world.game_mode = r.i32()?;
    }
    // v22: the fixed-header listing flags (K5-9/K5-10). The v6/v7 blocks below
    // re-read the same values; this seeds them for the header-only listing.
    if version >= 22 {
        world.seeds = crate::seeds::SeedFlags::from_sum(r.u16()?);
        world.hard_mode = r.u8()? != 0;
        world.crimson = r.u8()? != 0;
        world.downed_moon_lord = r.u8()? != 0;
    }
    // v23: the fixed-prefix listing dates; the v18 identity block below
    // re-reads the same values (a pre-v23 file keeps the v18 copy there).
    if version >= 23 {
        world.creation_time = r.u64()? as i64;
        world.last_played = r.u64()? as i64;
    }
    world.spawn_x = r.i32()?;
    world.spawn_y = r.i32()?;
    world.world_surface = r.f64()?;
    world.rock_layer = r.f64()?;
    world.time = r.f64()?;
    world.day_time = r.u8()? != 0;
    if version >= 2 {
        world.moon_type = r.u8()?;
        world.moon_phase = i32::from(r.u8()?);
    }
    let imp_len = r.u32()? as usize;
    if imp_len > 1 << 16 {
        bail!("bad importance table length {imp_len}");
    }
    world.frame_important = r.take(imp_len)?.iter().map(|&b| b != 0).collect();

    if version >= 24 {
        // v24: the vanilla `LoadWorldTiles` record stream (`WorldFile.cs:
        // 2519-2721`) — `wld::load_tiles` is the exact inverse of the writer
        // above, including the `-1` frame sentinel for active non-important
        // tiles. The importance table is the file's own packed bitmap.
        let importance = world.frame_important.clone();
        let start = r.position();
        // `load_tiles`'s only version arm is the pre-105 `FixHearts` walk
        // (`WorldFile.cs:2750`); a `.trwld` is not that old `.wld`
        // namespace, so pass 105 to skip it.
        let end = crate::wld::load_tiles_at(data, start, &mut world, &importance, 105)?;
        r.seek_to(end)?;
    } else {
        // v2..v23: the old row-major full-`Tile` RLE.
        let w = width as usize;
        for y in 0..height as usize {
            let runs = r.u32()? as usize;
            let mut x = 0usize;
            for _ in 0..runs {
                let t = read_tile(&mut r)?;
                let n = r.u16()? as usize;
                if x + n > w {
                    bail!("RLE run overflows row {y}");
                }
                let start = y * w + x;
                world.tiles[start..start + n].fill(t);
                x += n;
            }
            if x != w {
                bail!("row {y} has {x} of {w} tiles");
            }
        }
    }
    // The `.trwld` only carries `World.crimson` from v18 on (the UNION head
    // byte / the v22 fixed-header copy below); the C# `.wld` writes
    // `WorldGen.crimson` unconditionally (`WorldFile.cs:1281`), so a pre-v18
    // native file has no evil byte. Recover it from the generated evil tiles
    // instead of silently defaulting to corruption: the C# `TileID` ids are
    // 23 CorruptGrass / 25 Ebonstone (corruption) and 199 CrimsonGrass / 203
    // Crimstone (crimson) (`TileID.cs:483,487,835,843`).
    if version < 18 {
        let mut crimstone = 0usize;
        let mut ebonstone = 0usize;
        for t in &world.tiles {
            // A09-0392 / `WorldGen.CountTileTypesInWorld` (`WorldGen.cs:88489`)
            // skips inactive tiles; a cleared tile keeps its stale kind.
            if !t.active() {
                continue;
            }
            match t.kind {
                23 | 25 => ebonstone += 1,
                199 | 203 => crimstone += 1,
                _ => {}
            }
        }
        world.crimson = crimstone > ebonstone;
    }
    if version >= 3 {
        // Signed max(0), like the other section counters: a corrupt negative
        // count is zero records rather than a ~4e9-iteration loop.
        let count = (r.u32()? as i32).max(0) as usize;
        for _ in 0..count {
            let idx = r.u32()? as usize;
            let byte = r.u8()?;
            if idx >= world.tiles.len() {
                bail!("extras index {idx} out of range");
            }
            world.set_extras_at(idx, byte);
        }
    }
    // v4: the dial cooldowns; a v3 file (and older) loads with the 0s from
    // `World::new`.
    if version >= 4 {
        world.sundial_cooldown = r.u8()?;
        world.moondial_cooldown = r.u8()?;
    }
    // v5: the bed spawn. `World::bed_spawn` is a port-only `.trwld`
    // extension (the C# keeps `Player.SpawnX/SpawnY` in the player save and
    // writes only `spawnTileX/Y` to the world file, `WorldFile.cs:1287-1288`,
    // `:2094-2095`). A corrupt/out-of-range cell degrades to `None` — the
    // payload rides disk reads (the load is a trust boundary) and a dropped
    // spawn point only falls back to the world spawn (`Player.cs:37918-37923`:
    // `FindSpawn` then `CheckSpawn`, else `SpawnX = SpawnY = -1`). The guard
    // below is only the first `CheckSpawn_Internal` bounds test
    // (`Player.cs:55267-55270`); the full bed/obstruction/room check runs
    // when the spawn is used (`bed_spawn_valid` in tr-app).
    if version >= 5 && r.u8()? != 0 {
        let x = r.i32()?;
        let y = r.i32()?;
        // `Player.CheckSpawn_Internal` (`Player.cs:55265`) gates the cell
        // inclusive on both edges and uses `maxTilesX` for the Y bound too (a
        // vanilla quirk); the C# then rejects a `Main.tile[x, y - 1]` outside
        // the array, which is the `y <= height` guard here.
        if x >= 10 && x <= world.width - 10 && y >= 10 && y <= world.width - 10 && y <= world.height
        {
            world.bed_spawn = Some((x, y));
        }
    }
    // v6 (re-assembled as v7): the secret-seed flags. A v5 file loads with
    // the classic (all-false) world, which is what the pre-M5-SEED-1 saves
    // were.
    if version >= 6 {
        world.seeds = crate::seeds::SeedFlags::from_sum(r.u16()?);
    }
    // v7: the flags block, the wires, the tile entities and the chests. A v6
    // file (and older) keeps the `World::new` defaults — the same contract as
    // the earlier tails. The wire/TE/chest sections are self-delimiting
    // (count + records), so a truncated one bails like every other structural
    // failure.
    let mut side = WorldSide::default();
    if version >= 7 {
        read_flags_v6(&mut r, &mut world)?;
        world.wires = WireState::read_in_bounds(&mut r.0, world.width, world.height)
            .ok_or_else(|| eof(r.0.pos()))?;
        let tes = TileEntities::read_all(&mut r.0, &world).ok_or_else(|| eof(r.0.pos()))?;
        world.tile_entities = tes;
        // v7: the world chests (`LoadChests`'s shape `WorldFile.cs:2754-2860` —
        // the port keeps the store's implicit-air compression instead of the
        // vanilla fixed `maxItems`). The `LoadWorld_LastMinuteFixes` ->
        // `FixAgainstExploits` -> `Chest.FixLoadedData` -> `Item.
        // FixAgainstExploit` banned `ItemsThatShouldNotBeInInventory` arm
        // (`WorldFile.cs:1890-1926`, `Chest.cs:3698-3705`, `Item.cs:41680-41686`)
        // runs inside `read_chests_v7`; the maxStack clamp and prefix reset need
        // the tr-app item tables and stay the app-side follow-up.
        side.chests = read_chests_v7(&mut r, version)?;
    }
    // v8: the banner kill counts (`BannerSystem.Save`'s `int32` per banner id,
    // `BannerSystem.cs:172-186` — the vanilla rides the world-flags block; the
    // port keeps the counts sparse, so each record carries its banner id).
    if version >= 8 {
        side.banners = read_banners_v8(&mut r)?;
    }
    // v9: the bestiary kill counts (the C#'s world-file section 10). The side
    // sections are **port-native**: their order (chests, banners, bestiary,
    // NPCs, ore tiers, seeds, signs, plates) is the port's own and does not
    // mirror the C# `SaveWorld_Version2` pointer order.
    if version >= 9 {
        side.bestiary = read_bestiary_v9(&mut r)?;
    }
    // v10: the town NPCs (the C#'s block-B records; the load-side
    // `ValidateLoadNPCs` skip of unknown ids the app re-checks).
    if version >= 10 {
        side.npcs = read_npcs_v10(&mut r, version)?;
    }
    // v11: the saved ore tiers; a pre-v11 file carries none, so the C#
    // pre-216 arm resets Copper..Gold to -1 (`WorldFile.cs:2376-2381`) and
    // `LoadWorld` then runs `CheckSavedOreTiers` (`:746` / `:810-864`) to
    // re-derive them from the tile counts — applied at the end of `parse`,
    // after the tiles are read.
    if version >= 11 {
        if r.u8()? != 0 {
            let mut tiers = [0i32; 7];
            for t in &mut tiers {
                *t = r.i32()?;
            }
            side.ore_tiers = Some(tiers);
            world.ore_tiers = crate::ores::SavedOreTiers {
                copper: tiers[0],
                iron: tiers[1],
                silver: tiers[2],
                gold: tiers[3],
                cobalt: tiers[4],
                mythril: tiers[5],
                adamantite: tiers[6],
            };
        }
    }
    // v12: the secret-seed bitmasks (the classic u16, then the micro u64).
    if version >= 12 {
        world.seeds = crate::seeds::SeedFlags::from_sum(r.u16()?);
        world.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(r.u64()?);
    }
    // v13: the signs and the weighted pressure plates.
    if version >= 13 {
        // C# `LoadSigns` reads a signed `short` (`WorldFile.cs:2864`) and
        // loops `for (i = 0; i < num; i++)` (`:2866`); a negative count is
        // zero records. The port-native count is u32, so read it signed and
        // clamp at 0 instead of looping ~4e9 times.
        let count = (r.u32()? as i32).max(0) as usize;
        // A09-0219 / `Main.sign` has 32000 slots (`Main.cs:1736`, `Sign.cs:5`);
        // `LoadSigns:2884` (`Main.sign[i] = sign`) throws past it. The `.wld`
        // decoder refuses the same (`wld/sections/signs.rs:68-70`).
        if count > crate::wld::sections::signs::MAX_SIGNS as usize {
            bail!("bad sign count {count}");
        }
        world.signs = Vec::with_capacity(count.min(4096));
        // `LoadSigns` (`WorldFile.cs:2871-2883`) keeps a record only when its
        // anchor is an active `Main.tileSign` tile, and the duplicate pass
        // (`:2886-2905`) drops a later sign on an already-seen position. The
        // `.wld` reader applies both (`wld/sections/signs.rs:106-125`); the
        // `.trwld` path used to keep every record.
        let mut seen: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::with_capacity(count.min(4096));
        for _ in 0..count {
            let len = r.u32()? as usize;
            // The file's string convention (u32 length + UTF-8), the same one
            // the world name and the chest names use.
            let text = String::from_utf8(r.take(len)?.to_vec())
                .map_err(|e| anyhow!("sign text at {len} bytes is not UTF-8: {e}"))?;
            let x = r.i32()?;
            let y = r.i32()?;
            let anchored = world
                .tile(x, y)
                .is_some_and(|t| t.active() && is_sign_kind(t.kind));
            if !anchored || !seen.insert((x, y)) {
                // `LoadSigns:2873-2884` writes record `i` into `Main.sign[i]`:
                // a dropped record leaves a null hole at its slot.
                world.signs.push(None);
                continue;
            }
            world
                .signs
                .push(Some(crate::wld::sections::WldSign { text, x, y }));
        }
        crate::wld::sections::signs::trim(&mut world.signs);
        let count = (r.u32()? as i32).max(0) as usize;
        world.pressure_plates = Vec::with_capacity(count.min(65536));
        // A09-0219 / `LoadWeightedPressurePlates:3443` inserts each point into
        // the `PressurePlatesPressed` dictionary; `.Add` throws `ArgumentException`
        // on a repeated key (`loadFailed`), the rule the `.wld` decoder enforces
        // (`wld/sections/pressure_plates.rs:56-64`).
        let mut seen: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::with_capacity(count.min(65536));
        for _ in 0..count {
            let plate = crate::wld::sections::WldPressurePlate {
                x: r.i32()?,
                y: r.i32()?,
            };
            if !seen.insert((plate.x, plate.y)) {
                bail!("duplicate pressure plate at ({}, {})", plate.x, plate.y);
            }
            world.pressure_plates.push(plate);
        }
    }
    // v14: the rain event's triple (see the writer's citation) — a pre-v14
    // file loads with the event off, the vanilla's own reset behavior.
    if version >= 14 {
        world.raining = r.u8()? != 0;
        world.rain_time = r.i32()?;
        world.max_raining = r.f32()?;
    }
    // v15: the Queen Slime's downed flag (see the writer's citation).
    if version >= 15 {
        world.downed_queen_slime = r.u8()? != 0;
    }
    // v16: the five surface-background style bytes (see the writer's citation).
    if version >= 16 {
        world.corrupt_bg_style = r.u8()?;
        world.jungle_bg_style = r.u8()?;
        world.hallow_bg_style = r.u8()?;
        world.crimson_bg_style = r.u8()?;
        world.mushroom_bg_style = r.u8()?;
    } else {
        // A pre-v16 file predates the variants' style tracking: fall back to
        // the `setBG` defaults (`WorldGen.corruptBG` etc. start at 0, whose
        // arm is the classic `12/13/14`-style row set).
        world.corrupt_bg_style = 0;
        world.jungle_bg_style = 0;
        world.hallow_bg_style = 0;
        world.crimson_bg_style = 0;
        world.mushroom_bg_style = 0;
    }
    // v17: Duke Fishron's downed flag (see the writer's citation).
    if version >= 17 {
        world.downed_fishron = r.u8()? != 0;
    }
    // v18 UNION fixed head (see the writer's citation — the A3 offsets, the
    // land-MD 115-byte supersede). A pre-v18 file keeps the `World::new`
    // defaults. The town-pet flags (W4-g87, research/263 §6.4) seat [57..60].
    if version >= 18 {
        for x in &mut world.tree_x {
            *x = r.i32()?; // [0..12]
        }
        for s in &mut world.forest_bg_styles {
            *s = r.u8()?; // [12..16]
        }
        // [16..47] cave block (W4-g72). The C# boot roll (`Main.cs:6603`)
        // fires BEFORE any world load, so it does NOT restore them — the
        // load's read overwrites the boot roll (research/64 §2 corrected).
        for slot in world.cave_back_x.iter_mut().take(3) {
            *slot = r.i32()?; // [16..28]
        }
        for slot in world.cave_back_style.iter_mut() {
            *slot = r.i32()?; // [28..44]
        }
        world.ice_back_style = i32::from(r.u8()?); // [44]
        world.jungle_back_style = i32::from(r.u8()?); // [45]
        world.hell_back_style = i32::from(r.u8()?); // [46]
        world.snow_bg_style = r.u8()?; // [47]
        world.desert_bg_style = r.u8()?; // [48]
        world.ocean_bg_style = r.u8()?; // [49]
        world.crimson = r.u8()? != 0; // [50] :1298
        world.downed_halloween_king = r.u8()? != 0; // [51]
        world.downed_halloween_tree = r.u8()? != 0; // [52]
        world.downed_christmas_ice_queen = r.u8()? != 0; // [53]
        world.downed_christmas_santank = r.u8()? != 0; // [54]
        world.downed_christmas_tree = r.u8()? != 0; // [55]
        world.underworld_bg_style = r.u8()?; // [56] :1393
        world.bought_cat = r.u8()? != 0; // [57]
        world.bought_dog = r.u8()? != 0; // [58]
        world.bought_bunny = r.u8()? != 0; // [59]
        world.downed_empress_of_light = r.u8()? != 0; // [60] :1412
        world.unlocked_slime_blue_spawn = r.u8()? != 0; // [61] :1415 (f43b)
        world.combat_book_volume_two_was_used = r.u8()? != 0; // [62]
        world.peddlers_satchel_was_used = r.u8()? != 0; // [63]
        world.unlocked_slime_green_spawn = r.u8()? != 0; // [64]
        world.unlocked_slime_old_spawn = r.u8()? != 0; // [65]
        world.unlocked_slime_purple_spawn = r.u8()? != 0; // [66]
        world.unlocked_slime_rainbow_spawn = r.u8()? != 0; // [67]
        world.unlocked_slime_red_spawn = r.u8()? != 0; // [68]
        world.unlocked_slime_yellow_spawn = r.u8()? != 0; // [69]
        world.unlocked_slime_copper_spawn = r.u8()? != 0; // [70]
        // v18: the world-identity block (see the writer's citation) — a pre-v18
        // file keeps the `World::new` zeros, exactly the values the pre-W4-c43
        // saves carried.
        world.generator_version = r.u64()?; // [71..79]
        world.unique_id = {
            let mut id = [0u8; 16];
            for b in &mut id {
                *b = r.u8()?; // [79..95]
            }
            id
        };
        world.world_id = r.i32()?; // [95..99]
        world.creation_time = r.u64()? as i64; // [99..107]
        world.last_played = r.u64()? as i64; // [107..115]
    }
    // W4-d109 / batch-B: the dungeon anchor + the dense framing-variants
    // block (a pre-v18 file keeps the World::new 0/0 + zero variants and the
    // framing passes re-roll them). 4 + 4 + width*height bytes consumed.
    if version >= 18 {
        world.dungeon_x = r.i32()?;
        world.dungeon_y = r.i32()?;
        // v18..v23 carried the dense framing-variants block after the dungeon
        // anchor; v24 dropped it (the seed-pinned framing re-roll restores the
        // values, like the C# `.wld` load). Old files still read it.
        if version < 24 {
            let n = world.tiles.len();
            world.variants = r.take(n)?.to_vec();
            world.variants_from_save = true;
        }
    }
    // v18: the banner claimable counts (`BannerSystem.Load`'s `version >= 289`
    // claimable half, `BannerSystem.cs:203-211`); a pre-v18 file loads none
    // (the pool starts empty, the C#'s pre-289 reset). W4-e24.
    if version >= 18 {
        side.banner_claimable = read_banner_claimable_v18(&mut r)?;
    }
    // v20: the per-world Journey powers (see the writer's citation). A pre-v20
    // file keeps the empty bag — the pre-section vanilla arm.
    if version >= 20 {
        side.creative_powers = read_creative_powers_v20(&mut r)?;
    }
    // v21: the Angler's per-day state (see the writer's citation). A pre-v21
    // file keeps the empty/false set — the `World::new` defaults — and
    // `App::new`'s `WorldGen.cs:6779-6782` derive still runs on its list.
    if version >= 21 {
        world.angler_who_finished_today = read_angler_v21(&mut r)?;
        // A09-0216 — the two bools stay in the file for layout back-compat,
        // but they are not authoritative: `WorldFile.ResetTemps`
        // (`WorldFile.cs:629-630`) clears `anglerQuestFinished` before
        // `LoadWorldFlags` (`:2003-2004`), and the post-load derive
        // (`WorldGen.cs:6779-6782`) sets it from the name list plus the
        // current player's name. `World::new` already starts them false.
        let _ = r.u8()?;
        let _ = r.u8()?;
    }
    // v22: the saved/unlocked seller booleans (see the writer's citation). A
    // pre-v22 file keeps the `World::new` false defaults — the vanilla reset
    // arm — and a v21 file (whose stream ends at the Angler trailer) is not
    // asked for these bytes.
    if version >= 22 {
        read_flags_v22(&mut r, &mut world)?;
    }
    // v23: the consolidated `SaveWorldFlags` world tail (T21-3/T21-4, F1). A
    // pre-v23 file keeps the `World::new` defaults; the length footer after the
    // block is deliberately left unread (append-only trailing bytes).
    if version >= 23 {
        read_flags_v23(&mut r, &mut world, &mut side, version)?;
    }
    // `LoadWorld` -> `CheckSavedOreTiers` (`WorldFile.cs:746`, `:810-864`): the
    // C# pre-216 arm resets Copper..Gold to -1 (`:2376-2381`) and the load
    // re-derives all four from the tile counts (7/166, 6/167, 9/168, 8/169).
    // A pre-v11 `.trwld` (or a v11 file whose presence byte was 0) carries no
    // stored tiers: apply the same reset and re-derivation once the tiles are
    // in (unconditionally, like `LoadWorld` — all four already set is a no-op).
    if side.ore_tiers.is_none() {
        world.ore_tiers.copper = -1;
        world.ore_tiers.iron = -1;
        world.ore_tiers.silver = -1;
        world.ore_tiers.gold = -1;
    }
    crate::wld::check_saved_ore_tiers(&mut world);
    world.revision = 0;
    Ok((world, side, version))
}

/// The v22 reader — the exact inverse of [`write_flags_v22`].
fn read_flags_v22(r: &mut Reader<'_>, world: &mut World) -> Result<()> {
    let a = r.take(V22_FLAGS_LEN)?;
    world.saved_wizard = a[0] != 0;
    world.saved_stylist = a[1] != 0;
    world.saved_tax_collector = a[2] != 0;
    world.saved_golfer = a[3] != 0;
    world.saved_bartender = a[4] != 0;
    world.unlocked_merchant_spawn = a[5] != 0;
    world.unlocked_demolitionist_spawn = a[6] != 0;
    world.unlocked_party_girl = a[7] != 0;
    world.unlocked_dye_trader_spawn = a[8] != 0;
    world.unlocked_truffle_spawn = a[9] != 0;
    world.unlocked_arms_dealer_spawn = a[10] != 0;
    world.unlocked_nurse_spawn = a[11] != 0;
    world.unlocked_princess = a[12] != 0;
    Ok(())
}

/// The v23 reader — the exact inverse of [`write_flags_v23`]. The trailing
/// length footer is not consumed (see the writer).
fn read_flags_v23(
    r: &mut Reader<'_>,
    world: &mut World,
    side: &mut WorldSide,
    version: u32,
) -> Result<()> {
    world.saved_mech = r.u8()? != 0;
    world.downed_clown = r.u8()? != 0;
    world.after_party_of_doom = r.u8()? != 0;
    for style in &mut world.tree_style {
        *style = r.i32()?;
    }
    world.cloud_bg_active = r.i32()?;
    // `Main.numClouds` is a C# `short` (`WorldFile.cs:1344` write `(short)`,
    // `:2171` read `ReadInt16`), not a widened `i32` (`a15-save04-1`): v25
    // narrowed the field. A v24 file still carries the old 4-byte copy.
    world.num_clouds = if version >= 25 {
        r.i16()? as i32
    } else {
        r.i32()?
    };
    world.wind_speed_target = r.f32()?;
    world.saved_angler = r.u8()? != 0;
    // `Main.anglerQuest` is a C# `int` (`WorldFile.cs:2192`); the port keeps
    // the full i32 (a15-tw03-3), so the value round-trips exactly.
    world.angler_quest = r.i32()?;
    world.cultist_delay = r.i32()?;
    world.fast_forward_to_dawn = r.u8()? != 0;
    world.fast_forward_to_dusk = r.u8()? != 0;
    world.downed_martians = r.u8()? != 0;
    world.downed_ancient_cultist = r.u8()? != 0;
    world.lunar_apocalypse_is_up = r.u8()? != 0;
    world.party_manual = r.u8()? != 0;
    world.party_genuine = r.u8()? != 0;
    world.party_cooldown = r.i32()?;
    // `WorldFile.cs:2289-2294`: the C# reads a signed `int` and loops
    // `for (int i = 0; i < num2; i++)`; a negative count (a corrupt
    // `0xFFFF_FFFF` u32 in the port-native stream) is zero records, not a
    // bail or a 4e9-iteration loop.
    let celebrants = (r.u32()? as i32).max(0) as usize;
    if celebrants > 1 << 16 {
        bail!("bad party celebrant count {celebrants}");
    }
    world.party_celebrants.clear();
    for _ in 0..celebrants {
        world.party_celebrants.push(r.i32()?);
    }
    world.sandstorm_happening = r.u8()? != 0;
    world.sandstorm_time_left = r.i32()?;
    world.sandstorm_severity = r.f32()?;
    world.sandstorm_intended_severity = r.f32()?;
    world.lantern_night_cooldown = r.i32()?;
    world.lantern_night_genuine = r.u8()? != 0;
    world.lantern_night_manual = r.u8()? != 0;
    world.lantern_night_next_night_is_genuine = r.u8()? != 0;
    world.dd2_downed_t1 = r.u8()? != 0;
    world.dd2_downed_t2 = r.u8()? != 0;
    world.dd2_downed_t3 = r.u8()? != 0;
    world.combat_book_was_used = r.u8()? != 0;
    world.downed_deerclops = r.u8()? != 0;
    world.meteor_shower_count = r.i32()?;
    world.coin_rain = r.i32()?;
    // Port-native u32 count (the C# `ExtraSpawnPointManager.Read` reads one
    // byte, `ExtraSpawnPointManager.cs:439`): a signed negative count is
    // zero records like the C# loop, and a count above 255 is refused (a
    // port deviation: C# casts the length to byte on write and silently
    // wraps, `ExtraSpawnPointManager.cs:451`, with no range check).
    let extra = (r.u32()? as i32).max(0) as usize;
    world.extra_spawn_points.clear();
    if extra > 255 {
        bail!("bad extra spawn point count {extra}");
    }
    for _ in 0..extra {
        world.extra_spawn_points.push((r.i16()?, r.i16()?));
    }
    for variation in &mut world.tree_tops {
        // `TreeTopsInfo.Load` reads full C# `int`s (`TreeTopsInfo.cs:58-62`,
        // `_variations` is `int[13]` at `:40`) with no range check; the field
        // is `[i32; 13]`, so the values are stored unclamped and round-trip
        // unchanged (c28798-c28806). The C# `TreeTopsInfo.Save` also writes an
        // `int32` count prefix at `:44` that this port-native block omits —
        // see the writer.
        *variation = r.i32()?;
    }
    world.downed_mech_boss_any = r.u8()? != 0;
    world.force_halloween_for_today = r.u8()? != 0;
    world.force_xmas_for_today = r.u8()? != 0;
    // A09-0214 — `WorldFile.cs:1446` `Main.noSpidersSeed` (read `:2537`).
    world.no_spiders_seed = if version >= 30 {
        r.u8()? != 0
    } else {
        // A pre-v30 `.trwld` predates the byte: mirror
        // `WorldGen.InitializeSecretSeeds` (`WorldGen.cs:570-572`) over the v12
        // micro-seed mask instead of leaving the `World::new` false.
        world.micro_seeds.no_spiders()
    };
    let manifest_len = r.u32()? as usize;
    if manifest_len > 1 << 20 {
        bail!("bad world manifest length {manifest_len}");
    }
    world.manifest_json = String::from_utf8(r.take(manifest_len)?.to_vec())
        .map_err(|e| anyhow!("world manifest is not UTF-8: {e}"))?;
    // v28: the shimmered town-NPC truth indices (`LoadNPCs` `WorldFile.cs:2920-2927`).
    if version >= 28 {
        let count = (r.u32()? as i32).max(0) as usize;
        if count > 1 << 16 {
            bail!("bad shimmered NPC count {count}");
        }
        side.shimmered.clear();
        for _ in 0..count {
            let index = r.i32()?;
            // A09-0393 / `NPC.ShimmeredTownNPCs[reader.ReadInt32()] = true`
            // (`WorldFile.cs:2925`) indexes a `bool[NPCID.Count]` bitmap
            // (`NPC.cs:6085`) and throws past it; the `.wld` decoder refuses
            // the same (`wld/sections/npcs.rs:142-144`).
            if !(0..crate::wld::sections::npcs::NPCID_COUNT as i32).contains(&index) {
                bail!("shimmered NPC index {index} out of range");
            }
            side.shimmered.push(index);
        }
        // `SaveNPCs` block C: the `SavesAndLoads` passives. A09-0218 — the
        // town and tower lists share `Main.npc`'s 201 slots (`LoadNPCs:2932`,
        // `:2963`; `wld/sections/npcs.rs::MAX_NPC_SLOTS`).
        let count = (r.u32()? as i32).max(0) as usize;
        let max_npc_slots = crate::wld::sections::npcs::MAX_NPC_SLOTS;
        if count > 1 << 16 || side.npcs.len() + count > max_npc_slots {
            bail!("bad tower NPC count {count}");
        }
        side.towers.clear();
        for _ in 0..count {
            side.towers.push(TowerRecord {
                kind: r.u16()?,
                x: r.f32()?,
                y: r.f32()?,
            });
        }
        // `SaveTownManager`: the town rooms.
        let count = (r.u32()? as i32).max(0) as usize;
        if count > 1 << 16 {
            bail!("bad town room count {count}");
        }
        side.town_rooms.clear();
        for _ in 0..count {
            let room = crate::wld::sections::town_rooms::WldTownRoom {
                npc_id: r.i32()?,
                x: r.i32()?,
                y: r.i32()?,
            };
            // A09-0393 / `TownRoomManager.cs:117`: `_hasRoom[num2] = true` is a
            // `bool[NPCID.Count]` index and throws out of range; the `.wld`
            // decoder refuses the same (`wld/sections/town_rooms.rs:53-55`).
            if !(0..crate::wld::sections::npcs::NPCID_COUNT as i32).contains(&room.npc_id) {
                bail!("town room npc id {} out of range", room.npc_id);
            }
            side.town_rooms.push(room);
        }
        // `SaveBestiary`: the sight and chat credit-id sets.
        for list in [&mut side.bestiary_sights, &mut side.bestiary_chats] {
            let count = (r.u32()? as i32).max(0) as usize;
            if count > 1 << 16 {
                bail!("bad bestiary set count {count}");
            }
            list.clear();
            for _ in 0..count {
                let len = r.u32()? as usize;
                list.push(
                    String::from_utf8(r.take(len)?.to_vec())
                        .map_err(|e| anyhow!("bestiary credit id is not UTF-8: {e}"))?,
                );
            }
        }
    }
    // The original seed text (`WorldFile.cs:1241`) rides the same
    // length-footered block after the manifest. An older v23 file ends at the
    // footer, which the parser leaves unread; the appended text is only
    // accepted when its u32 length exactly fills the space before that footer
    // (an unknown trailing section is ignored, as before).
    if r.0.remaining() > V23_LEN_FOOTER {
        let len = r.u32()? as usize;
        // The exact-space check already bounds the read; the old `len <= 4096`
        // cap silently dropped a longer seed text that the writer can emit.
        // Keep only a generous 1 MiB sanity cap.
        if len <= 1 << 20 && len == r.0.remaining().saturating_sub(V23_LEN_FOOTER) {
            let text = String::from_utf8(r.take(len)?.to_vec())
                .map_err(|e| anyhow!("seed text is not UTF-8: {e}"))?;
            world.set_seed_text(text);
        }
    }
    Ok(())
}

/// The v21 Angler reader — the name list half of the exact inverse of the v21
/// write (`WorldFile.cs:1346-1350`'s count + strings).
fn read_angler_v21(r: &mut Reader<'_>) -> Result<Vec<String>> {
    let count = (r.u32()? as i32).max(0) as usize;
    let mut names = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        let len = r.u32()? as usize;
        names.push(
            String::from_utf8(r.take(len)?.to_vec())
                .map_err(|e| anyhow!("angler name is not UTF-8: {e}"))?,
        );
    }
    Ok(names)
}

/// The v20 creative-powers reader — the exact inverse of the v20 write.
fn read_creative_powers_v20(
    r: &mut Reader<'_>,
) -> Result<crate::wld::sections::creative_powers::WldCreativePowers> {
    use crate::wld::sections::creative_powers::{WldCreativePowers, WldCreativeValue};
    let count = (r.u32()? as i32).max(0) as usize;
    let mut records = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let id = r.u16()?;
        let value = match r.u8()? {
            0 => WldCreativeValue::Bool(r.u8()? != 0),
            1 => WldCreativeValue::F32(r.f32()?),
            // A kind the writer never emits: reject rather than guess.
            _ => bail!("creative power {id} has an unknown payload kind"),
        };
        records.push((id, value));
    }
    Ok(WldCreativePowers { records })
}

/// The v18 banner-claimable reader — the exact inverse of the v18 write.
fn read_banner_claimable_v18(r: &mut Reader<'_>) -> Result<Vec<BannerClaimable>> {
    let count = (r.u32()? as i32).max(0) as usize;
    let mut out = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let banner = r.i32()?;
        let count = r.u16()?;
        out.push(BannerClaimable { banner, count });
    }
    Ok(out)
}

/// The v8 banners reader — the exact inverse of the v8 write.
fn read_banners_v8(r: &mut Reader<'_>) -> Result<Vec<BannerKill>> {
    let count = (r.u32()? as i32).max(0) as usize;
    let mut out = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let banner = r.i32()?;
        let kills = r.i32()?;
        out.push(BannerKill { banner, kills });
    }
    Ok(out)
}

/// The v9 bestiary reader — the exact inverse of the v9 write.
fn read_bestiary_v9(r: &mut Reader<'_>) -> Result<Vec<BestiaryKill>> {
    let count = (r.u32()? as i32).max(0) as usize;
    let mut out = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let id_len = r.u32()? as usize;
        let credit_id = String::from_utf8(r.take(id_len)?.to_vec())
            .map_err(|e| anyhow!("bestiary credit id is not UTF-8: {e}"))?;
        let kills = r.i32()?;
        out.push(BestiaryKill { credit_id, kills });
    }
    Ok(out)
}

/// The v10 NPC reader — the exact inverse of the v10 write. The per-record
/// variation field is read **unconditionally**: the writer has always emitted
/// it (`SaveNPCs` writes the BitsByte + `townNpcVariationIndex`,
/// `WorldFile.cs:1753-1759`) and `downgrade_trwld_header` never strips it
/// (W4-f43b — a pre-v18 record written by an older build still carries it).
/// v26 widens it to the C# full `int32`; a pre-v26 record carries the
/// original single clamped byte.
fn read_npcs_v10(r: &mut Reader<'_>, version: u32) -> Result<Vec<NpcRecord>> {
    let count = (r.u32()? as i32).max(0) as usize;
    // A09-0218 — `Main.npc[num2]` has 201 slots (`Main.cs:1724`,
    // `WorldFile.cs:2932`); the `.wld` codec rejects more (`MAX_NPC_SLOTS`).
    let max_npc_slots = crate::wld::sections::npcs::MAX_NPC_SLOTS;
    if count > max_npc_slots {
        bail!("bad town NPC count {count}");
    }
    let mut out = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        let kind = r.u16()?;
        let name_len = r.u32()? as usize;
        let given_name = String::from_utf8(r.take(name_len)?.to_vec())
            .map_err(|e| anyhow!("NPC given name is not UTF-8: {e}"))?;
        let x = r.f32()?;
        let y = r.f32()?;
        let homeless = r.u8()? != 0;
        let home_x = r.i32()?;
        let home_y = r.i32()?;
        let variation_index = if version >= 26 { r.i32()? } else { r.u8()? as i32 };
        let homeless_despawn = if version >= 27 { r.u8()? != 0 } else { false };
        // v29: the stable NPC uid (A09-0156); a pre-v29 record reads 0 and the
        // app load assigns it in roster order.
        let uid = if version >= 29 { r.u32()? } else { 0 };
        out.push(NpcRecord {
            kind,
            given_name,
            x,
            y,
            homeless,
            home_x,
            home_y,
            variation_index,
            homeless_despawn,
            uid,
        });
    }
    Ok(out)
}

/// The v7 chests reader — the exact inverse of the v7 write.
fn read_chests_v7(r: &mut Reader<'_>, version: u32) -> Result<Vec<ChestRecord>> {
    let count = (r.u32()? as i32).max(0) as usize;
    // A09-0219 / `Main.chest` has 8000 slots (`Main.cs:1116,1734`), so
    // `LoadChests:2767` (`Chest.CreateWorldChest(i, ..)` → `Main.chest[i]`) throws
    // past it; the `.wld` decoder refuses the same (`wld/sections/chests.rs:299`).
    if count > crate::wld::sections::chests::MAX_CHESTS as usize {
        bail!("bad chest count {count}");
    }
    let mut out = Vec::with_capacity(count.min(8192));
    // A09-0394: duplicate `(x, y)` anchors stay in the parsed list. The
    // `LoadChests` pass (`WorldFile.cs:2815-2830`) is not a plain drop:
    // `Chest.RemoveChest` (`Chest.cs:128-136`) also deletes the surviving
    // first chest's `_chestsByCoords[(x, y)]` key, which the app-side
    // `chest_gen::store_from_records` mirrors by marking the survivor
    // `unfindable` (the `.wld` twin is `chest::drop_duplicate_positions`).
    for _ in 0..count {
        let x = r.i32()?;
        let y = r.i32()?;
        let name_len = r.u32()? as usize;
        let name = String::from_utf8(r.take(name_len)?.to_vec())
            .map_err(|e| anyhow!("chest name is not UTF-8: {e}"))?;
        // v28: the live `chest.maxItems` (`WorldFile.cs:1680`); a pre-v28
        // record keeps the port's frozen 40. A09-0220 / `LoadChests:2771-2772`
        // reads a signed `int` and `Chest.Resize` (`Chest.cs:114-126`) is a
        // plain `Array.Resize` with NO 200 ceiling (AUDIT-5 C0648): any
        // non-negative size is accepted, matching the `.wld` decoder
        // (`wld/sections/chests.rs:333`). A negative size would later resize
        // to ~4e9 slots and abort, so only negatives are refused here;
        // allocations/iterations over `max_items` are guarded at their use
        // sites instead of capping the stored value.
        let max_items = if version >= 28 {
            let n = r.i32()?;
            if n < 0 {
                bail!("bad chest maxItems {n}");
            }
            n as u32
        } else {
            40
        };
        let slots = r.u32()? as usize;
        // C1091 / `LoadChests:2777-2787`: the C# reader reads at most
        // `min(shared, chest.maxItems)` slots (and the `.wld` decoder never
        // exceeds `maxItems`), so a corrupt/crafted `.trwld` slot count above
        // the chest's capacity is refused instead of looping to EOF and
        // returning a `ChestRecord` with more slots than `max_items`.
        if slots > max_items as usize {
            bail!("bad chest slot count {slots} exceeds maxItems {max_items}");
        }
        let mut items = Vec::with_capacity(slots.min(64));
        for _ in 0..slots {
            let stack = r.i32()?;
            if stack == 0 {
                items.push(ChestItem {
                    stack: 0,
                    kind: 0,
                    prefix: 0,
                });
                continue;
            }
            let kind = r.u16()?;
            let prefix = r.u8()?;
            // `LoadWorld_LastMinuteFixes` -> `FixAgainstExploits`
            // (`WorldFile.cs:1890-1926`) -> `Chest.FixLoadedData`
            // (`Chest.cs:3698-3705`) -> `Item.FixAgainstExploit`
            // (`Item.cs:41680-41686`): the banned
            // `ItemsThatShouldNotBeInInventory` arm calls `TurnToAir();
            // return;`. That table is the one item set reachable from tr-core
            // (`wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY`); the maxStack
            // clamp (`:41687-41690`) and the prefix reset (`:41691-41694`) need
            // the tr-app item tables and stay the app-side follow-up.
            if crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&kind) {
                items.push(ChestItem {
                    stack: 0,
                    kind: 0,
                    prefix: 0,
                });
                continue;
            }
            items.push(ChestItem {
                // `WorldFile.cs:2797-2802`: a negative stack (a corrupt or
                // pre-clamp record) still carries the type/prefix and becomes
                // stack 1, exactly like the C# `item.stack = 1`.
                stack: stack.max(1),
                kind,
                prefix,
            });
        }
        out.push(ChestRecord {
            x,
            y,
            name,
            slots: items,
            max_items,
        });
    }
    Ok(out)
}

/// `Main.tileSign` (`Main.cs:10367-10370`): the four tile kinds a sign text
/// may sit on (55 Sign, 85 Tombstones, 425 Announcement Box, 573 Tattered Wood
/// Sign). Hand-transcribed exactly like `wld/sections/signs.rs:53-55` (that
/// predicate is private to the module).
fn is_sign_kind(kind: u16) -> bool {
    matches!(kind, 55 | 85 | 425 | 573)
}

fn read_tile(r: &mut Reader) -> Result<Tile> {
    let kind = r.u16()?;
    // A09-0007 / `WorldFile.cs:2592,2614`: an active kind at/above
    // `TileID.Count` throws in the C# importance/TileID tables, and a wall at
    // or above `WallID.Count` clamps to 0. The pre-v24 RLE path skipped both.
    if kind as usize >= crate::tiledata::TILE_COUNT {
        bail!("tile kind {kind} outside the tile table");
    }
    let wall_raw = r.u16()?;
    let wall = if wall_raw as usize >= crate::tiledata::WALL_COUNT {
        0
    } else {
        wall_raw
    };
    let mut tile = Tile {
        kind,
        wall,
        frame_x: r.i16()?,
        frame_y: r.i16()?,
        liquid: r.u8()?,
        flags: r.u8()?,
        ..Default::default()
    };
    let slope = r.u8()?;
    let paint = r.u8()?;
    let col = r.u8()?;
    let row = r.u8()?;
    tile.set_slope(slope);
    tile.set_paint(paint);
    tile.set_wall_frame(col, row);
    Ok(tile)
}

/// Thin `anyhow` adapter over `crate::binio::Reader`: a short read becomes the
/// parser's original `unexpected end of file at offset N` bail. All decoding
/// lives in `crate::binio`.
struct Reader<'a>(crate::binio::Reader<'a>);

fn eof(pos: usize) -> anyhow::Error {
    anyhow!("unexpected end of file at offset {pos}")
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self(crate::binio::Reader::new(data))
    }

    fn position(&self) -> usize {
        self.0.pos()
    }

    fn seek_to(&mut self, pos: usize) -> Result<()> {
        self.0.seek(pos).map(|_| ()).ok_or_else(|| eof(pos))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        self.0.take(n).ok_or_else(|| eof(self.0.pos()))
    }

    fn u8(&mut self) -> Result<u8> {
        self.0.u8().ok_or_else(|| eof(self.0.pos()))
    }

    fn u16(&mut self) -> Result<u16> {
        self.0.u16().ok_or_else(|| eof(self.0.pos()))
    }

    fn i16(&mut self) -> Result<i16> {
        self.0.i16().ok_or_else(|| eof(self.0.pos()))
    }

    fn u32(&mut self) -> Result<u32> {
        self.0.u32().ok_or_else(|| eof(self.0.pos()))
    }

    fn i32(&mut self) -> Result<i32> {
        self.0.i32().ok_or_else(|| eof(self.0.pos()))
    }

    fn u64(&mut self) -> Result<u64> {
        self.0.u64().ok_or_else(|| eof(self.0.pos()))
    }

    fn f64(&mut self) -> Result<f64> {
        self.0.f64().ok_or_else(|| eof(self.0.pos()))
    }

    fn f32(&mut self) -> Result<f32> {
        self.0.f32().ok_or_else(|| eof(self.0.pos()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rewrites a buffer written by the current writer (v28) as an older
    /// version through the shared [`super::downgrade_trwld_header`] helper.
    /// The older-tail tests below pin the byte layout, so the reader must not
    /// mistake the GameMode bytes for `spawn_x`.
    fn downgrade(buf: &mut Vec<u8>, version: u32) {
        super::downgrade_trwld_header(buf, version);
    }
    use crate::tile::FLAG_ACTIVE;
    use crate::tile_entities::{TeData, TeItem, TeKind};
    use crate::wiring::WireColor;

    /// A09-0007: the pre-v24 RLE `read_tile` rejects kinds outside the tile
    /// table (C# `importance[num2]`/`TileID.Count`) and clamps an oversized
    /// wall to 0 (`WorldFile.cs:2614`).
    #[test]
    fn a09_0007_legacy_rle_tile_kind_is_validated_and_wall_clamped() {
        let mut bad = Vec::new();
        bad.extend_from_slice(&(crate::tiledata::TILE_COUNT as u16).to_le_bytes());
        bad.extend_from_slice(&5u16.to_le_bytes());
        bad.extend_from_slice(&[0u8; 10]);
        let mut r = Reader::new(&bad);
        assert!(read_tile(&mut r).is_err(), "kind >= TILE_COUNT must bail");

        let mut ok = Vec::new();
        ok.extend_from_slice(&5u16.to_le_bytes());
        ok.extend_from_slice(&(crate::tiledata::WALL_COUNT as u16 + 7).to_le_bytes());
        ok.extend_from_slice(&[0u8; 10]);
        let mut r = Reader::new(&ok);
        let t = read_tile(&mut r).unwrap();
        assert_eq!(t.kind, 5);
        assert_eq!(t.wall, 0, "wall >= WALL_COUNT clamps to 0");
    }

    /// A09-0254 — `WorldFile.cs:748`: `ClearTempTiles()` (`:633-645`) runs for
    /// every world load; the native `.trwld` path now clears the transient
    /// MagicalIceBlock 127 / MysticSnakeRope 504 tiles after decoding, keeping
    /// the wall/liquid behind the killed block (`KillTile` top half) and every
    /// other tile untouched.
    #[test]
    fn a09_0254_trwld_load_clears_temp_tiles() {
        let mut w = World::new("Temps".into(), 32, 24);
        let t127 = w.index(8, 8);
        w.tiles[t127] = Tile {
            kind: 127,
            wall: 5,
            liquid: 200,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let t504 = w.index(10, 10);
        w.tiles[t504] = Tile {
            kind: 504,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let keep = w.index(12, 8);
        w.tiles[keep] = Tile {
            kind: 5,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let path = std::env::temp_dir().join(format!(
            "tr_save_a09_0254_{}.trwld",
            std::process::id()
        ));
        save(&path, &w, &WorldSide::default()).unwrap();
        let (back, _side, _version) = load_with_version(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let a = back.tiles[back.index(8, 8)];
        assert!(!a.active() && a.kind == 0, "tile 127 is killed on load");
        assert_eq!((a.wall, a.liquid), (5, 200), "wall and liquid survive");
        assert!(
            !back.tiles[back.index(10, 10)].active(),
            "tile 504 is killed on load"
        );
        let k = back.tiles[back.index(12, 8)];
        assert_eq!((k.kind, k.active()), (5, true), "normal tile untouched");
    }

    #[test]
    fn round_trips_tiles_and_header() {
        let mut w = World::new("Test".into(), 64, 48);
        w.seed = 99;
        w.world_surface = 12.5;
        w.rock_layer = 30.0;
        w.spawn_x = 32;
        w.spawn_y = 10;
        w.time = 27000.0;
        w.moon_type = 5;
        w.moon_phase = 3;
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[5] = true;
        for x in 0..64 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile {
                kind: 2,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let i = w.index(5, 30);
        w.tiles[i] = Tile {
            kind: 0,
            wall: 2,
            frame_x: 18,
            frame_y: 54,
            liquid: 200,
            flags: FLAG_ACTIVE | crate::tile::FLAG_LIQUID_LAVA,
            ..Default::default()
        };
        w.tiles[i].set_slope(2);
        w.tiles[i].set_paint(3);
        w.tiles[i].set_wall_frame(4, 2);
        // A frame-important kind (5's bit is the only one set): its frames DO
        // ride the stream (`WorldFile.cs:1450-1629`).
        let fi = w.index(10, 40);
        w.tiles[fi] = Tile {
            kind: 5,
            frame_x: 18,
            frame_y: 36,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        // A wired cell: the wire colours ride the record header bits in the
        // stream (`Tile.cs:623-672`) and the port reads them into `World.wires`.
        w.wires.set(2, 3, WireColor::Red, true);
        w.wires.set(3, 3, WireColor::Blue, true);
        // v3 extras: wall paint + the Echo bit on (3, 0); the zero byte at
        // (7, 7) collapses back to absent.
        w.set_wall_paint(3, 0, 4);
        w.set_invisible_block(3, 0, true);
        w.set_extras_at(w.index(7, 7), 0);
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _chests) = parse(&buf).unwrap();
        assert_eq!(back.width, 64);
        assert_eq!(back.name, "Test");
        assert_eq!(back.seed, 99);
        let t = back.tiles[back.index(5, 30)];
        // The wall autotile cell (`Tile.wall_frame`) is a runtime variant the
        // C# does not serialize (`SaveWorldTiles` `WorldFile.cs:1450-1629`);
        // the slope/paint do ride the record, and the wall paint (extras) is
        // carried by the v3 extras section, not this cell.
        assert_eq!(
            (t.slope(), t.paint(), t.wall_col(), t.wall_row()),
            (2, 3, 0, 0)
        );
        // The v24 record stream (`SaveWorldTiles`, `WorldFile.cs:1500-1558`)
        // must carry the wall id, the liquid byte and its kind flag too — the
        // old witness only checked slope/paint/wall frame (a15-tw04-8).
        assert_eq!(
            (t.wall, t.liquid, t.flags & crate::tile::FLAG_LIQUID_LAVA),
            (2, 200, crate::tile::FLAG_LIQUID_LAVA)
        );
        // The wire colours ride the header bits in that stream (`Tile.cs:623-
        // 672`); the port reads them back into `World.wires`.
        assert!(back.wires.get(2, 3, WireColor::Red), "red wire survives");
        assert!(back.wires.get(3, 3, WireColor::Blue), "blue wire survives");
        assert_eq!(back.world_surface, 12.5);
        assert_eq!((back.moon_type, back.moon_phase), (5, 3));
        assert!(back.frame_important[5]);
        // v24: the vanilla stream writes frames only for frame-important
        // kinds. The kind-5 tile keeps its frames; the non-important active
        // cells load with the `-1` recompute sentinel (`WorldFile.cs:2601-2605`)
        // that `framing::frame_world` consumes, exactly like a `.wld` load.
        let imp = back.tiles[back.index(10, 40)];
        assert_eq!((imp.frame_x, imp.frame_y), (18, 36));
        assert_eq!((t.frame_x, t.frame_y), (-1, -1));
        assert_eq!(back.tiles[back.index(0, 20)].kind, 2);
        assert_eq!(back.tiles[back.index(0, 20)].frame_x, -1);
        // v3: the sparse paint/coating extras round-trip (the zero byte
        // collapses back to absent).
        assert_eq!(back.extras.len(), 1);
        assert_eq!(back.extras_at(back.index(3, 0)), 0x24);
        assert_eq!(back.wall_paint(3, 0), 4, "wall paint rides the low 5 bits");
        assert!(back.invisible_block(3, 0), "the Echo bit rides bit 5");
        assert!(!back.invisible_wall(3, 0));
        assert!(!back.invisible_block(7, 7), "the zero byte collapses");
    }

    /// B03 — the v24 tile body must stay near the C# ~0.58 B/tile, not the old
    /// 9.24 B/tile full-`Tile` RLE (which could not batch a run once the baked
    /// frames varied). The fixture is a 2000x1200 world — not the 20M-tile
    /// engine maximum, which the unit suite should not allocate twice — whose
    /// non-important tiles vary every cell's baked frames; the `isTheSameAs`
    /// stream ignores those frames. The old "within 1 MB of the `.wld`" check
    /// compared one writer against itself (both call
    /// `wld::sections::tiles::write`), so it was tautological; a per-tile byte
    /// bound replaces it (a15-tw04-9).
    #[test]
    fn v24_the_tile_body_stays_within_the_size_budget() {
        const W: i32 = 2000;
        const H: i32 = 1200;
        let mut w = World::new("size".into(), W, H);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for y in 0..H {
            for x in 0..W {
                if y < 300 {
                    continue; // air: one long run per column
                }
                let idx = w.index(x, y);
                // A constant kind + wall per band (so v24 batches), but a
                // per-cell frame variation the old full-`Tile` equality split
                // into single-tile runs.
                w.tiles[idx] = Tile {
                    kind: if y < 900 { 1 } else { 0 },
                    wall: 2,
                    frame_x: ((x * 7 + y * 13) % 90) as i16,
                    frame_y: ((x * 11 + y * 5) % 54) as i16,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        let native = to_bytes(&w, &WorldSide::default()).unwrap();
        assert!(
            native.len() < 20 * 1024 * 1024,
            "v24 native body {} B exceeds the 20 MB bound",
            native.len()
        );
        // A real content bound: the C#-shaped stream is well under 2 B/tile for
        // this fixture, while the old full-`Tile` RLE (14 B + 2 B per run when
        // every cell differs) would blow past it.
        assert!(
            native.len() < 2 * (W as usize * H as usize),
            "v24 native body {} B exceeds the 2 B/tile bound",
            native.len()
        );
        // It still round-trips the header/geometry (the frames re-roll on the
        // caller's framing pass, exactly like a `.wld` load).
        drop(w);
        let (back, _) = parse(&native).unwrap();
        assert_eq!((back.width, back.height), (W, H));
        assert_eq!(back.tiles.len(), (W * H) as usize);
        assert!(!back.variants_from_save, "v24 re-rolls the framing variants");
    }

    #[test]
    fn dw_1_4_dial_cooldowns_round_trip_v4() {
        // DW-1.4: the v4 tail carries both cooldown bytes (`WorldFile.cs:1328`/`:1434`).
        let mut w = World::new("Test".into(), 32, 32);
        w.sundial_cooldown = 5;
        w.moondial_cooldown = 8;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        assert_eq!(
            &buf[8..12],
            VERSION.to_le_bytes(),
            "the writer emits the current version"
        );
        let (back, _chests) = parse(&buf).unwrap();
        assert_eq!(back.sundial_cooldown, 5);
        assert_eq!(back.moondial_cooldown, 8);
    }

    #[test]
    fn dw_1_4_v3_loads_zero_cooldowns() {
        // DW-1.4: a pristine v3 file (the current stream stripped of the
        // v4 tail (2 bytes) and the v5 tail (1 presence byte — the world has
        // no bed spawn), the version field restored) loads with both
        // cooldowns at 0. (+115: the whole v18 head rides the stream end.)
        let mut w = World::new("Test".into(), 32, 32);
        w.sundial_cooldown = 7;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        // The pre-v4 stream ends after the v3 extras count; the whole v4+
        // tail strips off: cooldowns 2 + bed presence 1 + the seeds u16 2
        // + the v6 flags block + wires/TEs 8 + the five empty v7..v11
        // counts 20 + the ore presence 1 + the v12 seed masks 10 +
        // EMPTY_V16_TAIL (signs/plates 8 + rain 9 + v15 1 + v16 5 + v17 1
        // + the v18 UNION head 115), then the v18+ trailers (claimable 4 +
        // creative 4 + angler 6 + v22 13 + the v23 tail). The old `- 3`
        // literal predated the tail's growth (stale on the code-only lanes).
        buf.truncate(buf.len() - (v18_tail_len(&buf) + 2 + 1 + 2 + V6_FLAGS_LEN + 4 * 4 + 5 * 4 + 1 + 10 + EMPTY_V16_TAIL + EMPTY_CLAIMABLE_TRAILER + EMPTY_CREATIVE_TRAILER + EMPTY_ANGLER_TRAILER + V22_FLAGS_LEN + v23_tail_len(&buf)));
        downgrade(&mut buf, 3);
        let (back, _chests) = parse(&buf).unwrap();
        assert_eq!(back.sundial_cooldown, 0);
        assert_eq!(back.moondial_cooldown, 0);
    }

    #[test]
    fn dw_1_4_version_above_current_rejected() {
        // DW-1.4 (dirty): the existing loader rejects a version above the
        // current one (`save.rs` `VERSION` gate, currently 28: v25 narrows
        // `num_clouds` to i16, v26 widens the town-NPC `variation_index` to
        // i32, v27 adds `homeless_despawn`, v28 adds the shimmered town-NPC
        // list). The test patches the header to `VERSION + 1`, so the reader
        // rejects it.
        let w = World::new("Test".into(), 32, 32);
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        buf[8..12].copy_from_slice(&(VERSION + 1).to_le_bytes());
        assert!(
            parse(&buf).is_err(),
            "version {} is unsupported",
            VERSION + 1
        );
    }

    #[test]
    fn the_bed_spawn_round_trips_in_v5() {
        // DW-3.1 — the v5 tail field: `World::bed_spawn` (a port-only
        // `.trwld` extension; the C# keeps `Player.SpawnX/SpawnY` in the
        // player save) survives the save (both arms), and a `None` world
        // stays `None`.
        let mut w = World::new("Test".into(), 64, 48);
        w.bed_spawn = Some((30, 20));
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _chests) = parse(&buf).unwrap();
        assert_eq!(back.bed_spawn, Some((30, 20)));
        w.bed_spawn = None;
        buf.clear();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        assert_eq!(parse(&buf).unwrap().0.bed_spawn, None);
    }

    #[test]
    fn a_v4_payload_still_loads_without_the_bed_spawn() {
        // DW-3.1 — the back-compat read: the v5 payload with the version
        // field patched to 4 parses as v4 — the tail sits unread and the bed
        // spawn degrades to `None`.
        let mut w = World::new("Test".into(), 64, 48);
        w.spawn_x = 32;
        w.spawn_y = 20;
        w.bed_spawn = Some((30, 22));
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        downgrade(&mut buf, 4);
        let (back, _chests) = parse(&buf).unwrap();
        assert_eq!(back.bed_spawn, None);
        assert_eq!((back.spawn_x, back.spawn_y), (32, 20));
    }

    #[test]
    fn a_corrupt_bed_spawn_degrades_to_none() {
        // DW-3.1 (dirty, the deserialization trust boundary): an
        // out-of-range bed cell degrades to `None` instead of erroring or
        // poisoning the spawn. Port-format witness for the `.trwld`-only
        // `bed_spawn` field: this parse guard mirrors only the first
        // `CheckSpawn_Internal` bounds test (`Player.cs:55267-55270`); the
        // full check (tile 79 at y-1, obstruction, room) is app-side
        // (`bed_spawn_valid`), run when the spawn is used.
        let mut w = World::new("Test".into(), 64, 48);
        w.bed_spawn = Some((30, 20));
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        // The v5 tail is the last 9 bytes AHEAD of the v6..v12 sections:
        // the fixed flags block + the four empty colour counts + one empty
        // entity count + the chests + banners + bestiary + NPC counts and
        // the v12 bitmasks (2 + 8) sit after it — poison the x.
        // Locate the v5 tail by its own bytes — [presence][x][y] = 1, 30,
        // 20 — rather than by counting the v6..v12 sections behind it (that
        // count changes every time a section lands).
        let pattern = {
            let mut p = vec![1u8];
            p.extend_from_slice(&30i32.to_le_bytes());
            p.extend_from_slice(&20i32.to_le_bytes());
            p
        };
        let at = buf
            .windows(pattern.len())
            .position(|w| w == pattern.as_slice())
            .expect("the bed-spawn tail is in the payload");
        buf[at + 1..at + 5].copy_from_slice(&99999i32.to_le_bytes());
        assert_eq!(parse(&buf).unwrap().0.bed_spawn, None);
    }

    #[test]
    fn dw_2_1_a_v6_payload_loads_the_seeds_but_not_the_v7_tail() {
        // DW-2.1: a v6 payload (the seed flags only — the v7 block truncated
        // and the version field patched) parses with the seeds and with the
        // `World::new` defaults for the v7 sections — the tail sits unread.
        let mut w = World::new("Test".into(), 32, 32);
        w.seeds = crate::seeds::SeedFlags::from_seed_text("for the worthy");
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        // The v7+ tail of an empty-wire/entity/chest/banner/bestiary world:
        // the fixed flags block + four empty colour counts + one empty
        // entity count + the five empty v7..v11 counts (20) + the ore
        // presence (1) + the v12 masks (10) + EMPTY_V16_TAIL (signs/plates
        // + v14 rain + v15 + v16 + v17 fishron + the v18 UNION head 115
        // + the v18+ trailers (claimable/creative/angler/v22/v23)).
        buf.truncate(buf.len() - (v18_tail_len(&buf) + V6_FLAGS_LEN + 4 * 4 + 5 * 4 + 1 + 10 + EMPTY_V16_TAIL + EMPTY_CLAIMABLE_TRAILER + EMPTY_CREATIVE_TRAILER + EMPTY_ANGLER_TRAILER + V22_FLAGS_LEN + v23_tail_len(&buf)));
        downgrade(&mut buf, 6);
        let (back, side) = parse(&buf).unwrap();
        let chests = side.chests;
        assert_eq!(back.seeds, w.seeds);
        assert!(!back.downed_eoc, "the v7 flags stay default");
        assert!(!back.wires.get(1, 1, WireColor::Red));
        assert!(back.tile_entities.get_at(2, 2).is_none());
        assert!(chests.is_empty());
    }

    #[test]
    fn m5_seed_1_the_secret_seed_flags_round_trip_in_v12() {
        // M5-SEED-1: the v12 block carries the classic secret-seed flags
        // (`WorldFile.SaveWorldFlags`'s nine booleans as the port's
        // `serializedSeedsSum` bitmask); a classic world keeps all bits 0 and
        // a seed world survives the save/load.
        let mut classic = World::new("Test".into(), 32, 32);
        let mut buf = Vec::new();
        write_world(&mut buf, &classic, &WorldSide::default()).unwrap();
        assert_eq!(back_flags(&buf), 0, "a classic world writes no seed bits");
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.seeds, crate::seeds::SeedFlags::none());
        classic.seeds = crate::seeds::SeedFlags::from_seed_text("for the worthy");
        buf.clear();
        write_world(&mut buf, &classic, &WorldSide::default()).unwrap();
        assert_eq!(back_flags(&buf), crate::seeds::SeedFlags::FOR_THE_WORTHY);
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.seeds, classic.seeds);
    }

    #[test]
    fn m5_seed_2_the_micro_seed_flags_round_trip_in_v12() {
        // M5-SEED-2: the v12 block also carries the 38 micro-seed flags as
        // the u64 bitmask; a classic world keeps all bits 0 and a seeded
        // world survives the save/load.
        let mut w = World::new("Test".into(), 32, 32);
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        assert_eq!(back_micro(&buf), 0, "a classic world writes no micro bits");
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.micro_seeds, crate::seeds::MicroSeedFlags::none());
        w.micro_seeds = crate::seeds::micro_flags_for_texts(["pumpkinseason", "arachnophobia"]);
        buf.clear();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        assert_eq!(back_micro(&buf), w.micro_seeds.sum());
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.micro_seeds, w.micro_seeds);
        // A v11 file (the same stream minus the v12 block and the v13..v16
        // tails, the version byte restored) loads as the classic world it was.
        // (+115: the v18 head rides the stream end.)
        buf.truncate(
            buf.len()
                - v18_tail_len(&buf)
                - 10
                - EMPTY_V16_TAIL
                - EMPTY_CLAIMABLE_TRAILER
                - EMPTY_CREATIVE_TRAILER
                - EMPTY_ANGLER_TRAILER
                - V22_FLAGS_LEN
                - v23_tail_len(&buf),
        );
        downgrade(&mut buf, 11);
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.micro_seeds, crate::seeds::MicroSeedFlags::none());
    }

    #[test]
    fn w4_g72_the_cave_background_roll_round_trips_in_v18() {
        // The v18 UNION head's cave block at the A3 offsets [16..47]
        // (research/218 §1-FULL.2): the three band boundaries + the four
        // styles + the variant bytes survive the save; `cave_back_x[3]`
        // stays 0 (never rolled/persisted — the C# writes only [0..3],
        // `WorldFile.cs:1277-1279`).
        let mut w = World::new("Test".into(), 32, 32);
        w.cave_back_x = [120, 240, 290, 7]; // [3] must NOT round-trip
        w.cave_back_style = [3, 1, 7, 5];
        w.ice_back_style = 2;
        w.jungle_back_style = 1;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.cave_back_x, [120, 240, 290, 0]);
        assert_eq!(back.cave_back_style, [3, 1, 7, 5]);
        assert_eq!((back.ice_back_style, back.jungle_back_style), (2, 1));
        // A pre-v18 file (the 115-byte UNION head truncated, the version
        // patched down) loads the World::new zeros — the boot roll
        // (`Main.cs:6603`) fires before any load and does not restore them
        // (research/64 §2 corrected: the load overwrites the boot roll).
        let mut v17 = buf.clone();
        v17.truncate(
            v17.len()
                - v18_tail_len(&v17)
                - V22_FLAGS_LEN
                - EMPTY_ANGLER_TRAILER
                - EMPTY_CREATIVE_TRAILER
                - EMPTY_CLAIMABLE_TRAILER
                - v23_tail_len(&v17)
                - 8
                - 115,
        );
        downgrade(&mut v17, 17);
        let (back17, _) = parse(&v17).unwrap();
        assert_eq!(back17.cave_back_x, [0; 4]);
        assert_eq!(back17.cave_back_style, [0; 4]);
        assert_eq!((back17.ice_back_style, back17.jungle_back_style), (0, 0));
    }

    #[test]
    fn m6_save_1b_the_signs_and_plates_round_trip_in_v13() {
        // M6-SAVE-1b: the signs and the weighted pressure plates are `World`
        // fields the C# `.wld` already loads (`LoadSigns`,
        // `WorldFile.cs:2862-2905`; `LoadWeightedPressurePlates`, `:3435-3445`),
        // but the `.trwld` had no twin, so a native save dropped them.
        let mut w = World::new("Test".into(), 32, 32);
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert!(back.signs.is_empty(), "an empty world writes no signs");
        assert!(back.pressure_plates.is_empty());

        // The v13 reader mirrors `LoadSigns`' anchor test (`WorldFile.cs:2871-
        // 2883`): a record only survives on an active `Main.tileSign` tile.
        for &(x, y) in &[(3, 7), (9, 4)] {
            let i = w.index(x, y);
            w.tiles[i].kind = 55; // Sign
            w.tiles[i].flags |= FLAG_ACTIVE;
        }

        w.signs = vec![
            Some(crate::wld::sections::WldSign {
                text: "second".into(),
                x: 9,
                y: 4,
            }),
            // Out of coordinate order on purpose: A09-0391 / `SaveSigns:1706-1725`
            // walks `Main.sign` in slot order, so slot 0 stays first.
            Some(crate::wld::sections::WldSign {
                text: "first — ünïcode".into(),
                x: 3,
                y: 7,
            }),
        ];
        w.pressure_plates = vec![
            crate::wld::sections::WldPressurePlate { x: 12, y: 5 },
            crate::wld::sections::WldPressurePlate { x: 2, y: 1 },
        ];
        buf.clear();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.signs.len(), 2);
        let s0 = back.signs[0].as_ref().expect("slot 0");
        let s1 = back.signs[1].as_ref().expect("slot 1");
        assert_eq!(s0.text, "second", "slot 0 stays first (slot order, not x)");
        assert_eq!((s0.x, s0.y), (9, 4));
        assert_eq!(s1.text, "first — ünïcode");
        assert_eq!((s1.x, s1.y), (3, 7));
        assert_eq!(
            back.pressure_plates
                .iter()
                .map(|p| (p.x, p.y))
                .collect::<Vec<_>>(),
            vec![(2, 1), (12, 5)],
            "the plates sort by position too"
        );

        // A v12 file (the same stream minus the v13 block and the v14 tail)
        // loads as the sign-less world it was — the version gate, not a
        // length guess.
        let cur_len = buf.len();
        let mut v12 = buf.clone();
        // The v13 block is the tail: the signs' u32 count (4) + two records
        // (4+len+8 each) + the plates' u32 count (4) + two plate records
        // (2*8), then the v14 rain block (9), the v15 flag (1), the v16
        // styles (5), the v17 fishron flag (1), the v18 UNION head (115), the
        // dungeon pair (8) and the v18+ trailers (claimable/creative/angler/
        // v22/v23). The old `- 1` and the single `+ 8` for two plates
        // under-counted the tail.
        let tail = v18_tail_len(&v12)
            + 4
            + (4 + "first — ünïcode".len() + 8)
            + (4 + "second".len() + 8)
            + 4
            + 2 * 8
            + 9
            + 1
            + 5
            + 1
            + 8
            + 115
            + EMPTY_CLAIMABLE_TRAILER
            + EMPTY_CREATIVE_TRAILER
            + EMPTY_ANGLER_TRAILER
            + V22_FLAGS_LEN
            + v23_tail_len(&v12);
        v12.truncate(cur_len - tail);
        downgrade(&mut v12, 12);
        let (back, _) = parse(&v12).unwrap();
        assert!(back.signs.is_empty(), "a v12 file has no sign block");
        assert!(back.pressure_plates.is_empty());
    }

    /// A `WorldSide` carrying only the chest records (the v7 tests).
    fn chest_side(chests: &[ChestRecord]) -> WorldSide {
        WorldSide {
            chests: chests.to_vec(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        }
    }

    /// The v6 block's u16 bitmask, read back out of the written buffer — the
    /// two bytes ahead of the fixed v7 flags block.
    /// The empty-world v13 tail: the signs' u32 count + the plates' u32 count
    /// (0 + 0). The v12 fixtures below write a world with no signs or plates,
    /// so the two blocks ahead of it sit this many bytes from the end.
    const EMPTY_V13_TAIL: usize = 8;
    /// The v14 rain block: 1 bool + 4 i32 + 4 f32 (the constants-off defaults
    /// for an empty rain event), the v15 Queen Slime flag byte, the v16
    /// five style bytes, the v17 downedFishron byte (S1-D-3 W-9) and the
    /// v18 UNION fixed head (115 B — forest 16 + cave 31 + surface 3 +
    /// flag middle 20 (incl. the f43b blue + 7 slimes) + identity 44; the
    /// W4-g87 pet-license trio sits at [57..60]; research/218 §1-FULL.2 per
    /// 103 A3, land-MD 107→115 supersede). The v18 dungeonX/Y pair (W4-c31)
    /// adds 8 bytes behind the head; the dense variants block is peeled
    /// separately with [`v18_tail_len`].
    const EMPTY_V16_TAIL: usize = EMPTY_V13_TAIL + 9 + 1 + 5 + 1 + 8 + 115;

    /// The v18 framing-variants block's size: a dense `width*height` byte
    /// array (W4-d109). End-relative fixtures peel it off before truncating
    /// the older tails; the version is read from the header. The separate
    /// BannerSystem claimable trailer that follows it (W4-e24) is peeled by
    /// the callers that need the exact end ([`back_flags`]/[`back_micro`]).
    fn v18_tail_len(buf: &[u8]) -> usize {
        let version = u32::from_le_bytes(buf[8..12].try_into().unwrap());
        // v24 dropped the dense variants block, so a current buffer has no
        // v18 tail to peel (the old-version tests' truncation is a no-op for
        // it; the target reader ignores the newer trailers after its own).
        if !(18..24).contains(&version) {
            return 0;
        }
        // Header: magic(8) + version(4) + seed(8) + name_len(4) + name
        // + width(4) + height(4). The name length sits at offset 20.
        let name_len = u32::from_le_bytes(buf[20..24].try_into().unwrap()) as usize;
        let dims = 24 + name_len;
        let width = i32::from_le_bytes(buf[dims..dims + 4].try_into().unwrap()) as usize;
        let height = i32::from_le_bytes(buf[dims + 4..dims + 8].try_into().unwrap()) as usize;
        width * height
    }

    /// The v18 claimable trailer's size for an empty pool: the u32 count
    /// (W4-e24). The tests here all write `WorldSide::default()`, so the count
    /// is 0 and no `(i32, u16)` records follow.
    const EMPTY_CLAIMABLE_TRAILER: usize = 4;

    /// The v20 creative-powers trailer's size for an empty bag: the u32 count
    /// (the `.trwld` writer always emits the section). The tests that use
    /// [`back_flags`]/[`back_micro`] write `WorldSide::default()`, so no
    /// records follow and the section is exactly four bytes.
    const EMPTY_CREATIVE_TRAILER: usize = 4;

    /// The v21 Angler trailer's size for an empty day (D5-1): the u32 name
    /// count + the two SP bools — the writer always emits the section.
    const EMPTY_ANGLER_TRAILER: usize = 4 + 2;

    /// The v23 world-tail's size for a `World::new`/`WorldSide::default` world:
    /// its `u32` total-length footer carries the exact value for any content.
    fn v23_tail_len(buf: &[u8]) -> usize {
        let version = u32::from_le_bytes(buf[8..12].try_into().unwrap());
        if version < 23 || buf.len() < V23_LEN_FOOTER {
            return 0;
        }
        u32::from_le_bytes(buf[buf.len() - V23_LEN_FOOTER..].try_into().unwrap()) as usize
    }

    /// Bytes the current writer appends after the v11 ore section: the v12
    /// seed masks (u16 + u64 = 10), the v13..v18 empty tails (`EMPTY_V16_TAIL`
    /// covers signs/plates, rain, v15, v16, v17, the 115-byte v18 head and the
    /// dungeon pair), then the v18 claimable, v20 creative, v21 angler, v22
    /// flags and the v23 length-footered world tail. The truncation witnesses
    /// below write an empty `WorldSide` except the section under test, so these
    /// are the exact widths to peel before cutting inside that section.
    fn tail_after_ore_section(buf: &[u8]) -> usize {
        10 + EMPTY_V16_TAIL
            + EMPTY_CLAIMABLE_TRAILER
            + EMPTY_CREATIVE_TRAILER
            + EMPTY_ANGLER_TRAILER
            + V22_FLAGS_LEN
            + v23_tail_len(buf)
    }

    fn back_flags(buf: &[u8]) -> u16 {
        let end = buf.len()
            - EMPTY_V16_TAIL
            - v18_tail_len(buf)
            - EMPTY_CLAIMABLE_TRAILER
            - EMPTY_CREATIVE_TRAILER
            - EMPTY_ANGLER_TRAILER
            - v23_tail_len(buf)
            - V22_FLAGS_LEN;
        u16::from_le_bytes([buf[end - 10], buf[end - 9]])
    }

    /// The v12 block's micro u64 bitmask (the eight bytes ahead of the v13
    /// tail).
    fn back_micro(buf: &[u8]) -> u64 {
        let end = buf.len()
            - EMPTY_V16_TAIL
            - v18_tail_len(buf)
            - EMPTY_CLAIMABLE_TRAILER
            - EMPTY_CREATIVE_TRAILER
            - EMPTY_ANGLER_TRAILER
            - v23_tail_len(buf)
            - V22_FLAGS_LEN;
        u64::from_le_bytes(buf[end - 8..end].try_into().unwrap())
    }

    #[test]
    fn dw_2_1_the_v6_flags_wires_and_tes_round_trip() {
        // DW-2.1: the v6 tail carries the `SaveWorldFlags` progression subset
        // (`WorldFile.cs:1255-1448`), the wire side table and the tile-entity
        // books (`SaveTileEntities`, `WorldFile.cs:3364`) across a
        // save/load.
        let mut w = World::new("Test".into(), 64, 48);
        // One flag from every group.
        w.blood_moon = true;
        w.downed_eoc = true;
        w.downed_golem = true;
        w.saved_goblin = true;
        w.downed_pirates = true;
        w.shadow_orb_smashed = true;
        w.spawn_meteor = true;
        w.hard_mode = true;
        w.dd2_event_ongoing = true;
        w.downed_moon_lord = true;
        w.slime_rain = true;
        w.tower_active_nebula = true;
        w.downed_tower_stardust = true;
        // The counter block.
        w.shadow_orb_count = 7;
        w.altars_smashed = 12;
        w.invasion_delay = 3;
        w.invasion_size = 80;
        w.invasion_type = 2;
        w.invasion_size_start = 120;
        w.slime_rain_kills = 41;
        w.dd2_wave = 3;
        w.dd2_spawn_hold = 90;
        w.tower_shield_nebula = 4_000;
        w.lunar_shield_power_normal = 100;
        w.invasion_x = 1234.5;
        w.slime_rain_time = 9876.25;
        w.dd2_wave_kills = 12.5;
        // The wires — all four colours, the origin and the in-bounds far
        // corner; the out-of-world cell at (-5, 7) is dropped (the C# wires
        // are tile header bits serialized only over the world grid,
        // `WorldFile.cs:1453-1460`).
        w.wires.set(3, 4, WireColor::Red, true);
        w.wires.set(0, 0, WireColor::Blue, true);
        w.wires.set(63, 47, WireColor::Green, true);
        w.wires.set(-5, 7, WireColor::Green, true);
        w.wires.set(9, 9, WireColor::Yellow, true);
        w.wires.set(9, 9, WireColor::Yellow, false); // the clear round-trips too
        // The tile entities — a dummy with its npc, an item frame, a logic
        // sensor and a pylon. The load-side re-validation (`LoadTileEntities`
        // `WorldFile.cs:3377`) reads the anchor tiles, so the entities sit on
        // their real kinds/frames.
        for &(x, y, kind, frame_y) in &[
            (5, 5, 378, 0i16), // TrainingDummy
            (6, 6, 395, 0),    // ItemFrame
            (7, 7, 423, 36),   // LogicSensor (check 2 rides frameY/18)
            (8, 8, 597, 0),    // TeleportationPylon
        ] {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].frame_x = 0;
            w.tiles[i].frame_y = frame_y;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let dummy = w.tile_entities.place_unchecked(TeKind::TrainingDummy, 5, 5);
        w.tile_entities.by_id_mut(dummy).unwrap().data = TeData::Dummy(7);
        let frame = w.tile_entities.place_unchecked(TeKind::ItemFrame, 6, 6);
        w.tile_entities.by_id_mut(frame).unwrap().data = TeData::Item(Some(TeItem {
            kind: 75,
            prefix: 3,
            stack: 12,
        }));
        let sensor = w.tile_entities.place_unchecked(TeKind::LogicSensor, 7, 7);
        // The sensor is mid liquid-grace when the save happens (a live
        // `CountedData` countdown, `TELogicSensor.cs:260-268`) — the point of
        // the assertion below is that the 15 is NOT part of the file.
        w.tile_entities.by_id_mut(sensor).unwrap().data = TeData::Logic {
            check: 2,
            on: true,
            counted: 15,
        };
        let pylon = w
            .tile_entities
            .place_unchecked(TeKind::TeleportationPylon, 8, 8);

        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _chests) = parse(&buf).unwrap();
        // The set flags round-trip and the unset ones stay default.
        assert!(back.blood_moon && back.downed_eoc && back.downed_golem && back.saved_goblin);
        assert!(
            back.downed_pirates && back.shadow_orb_smashed && back.spawn_meteor && back.hard_mode
        );
        // A09-0215: the live DD2 event slots are not restored — a load equals
        // `WorldGen.clearWorld` -> `DD2Event.ResetProgressEntirely`.
        assert!(!back.dd2_event_ongoing && back.downed_moon_lord && back.slime_rain);
        assert!(back.tower_active_nebula && back.downed_tower_stardust);
        assert!(!back.downed_eow && !back.downed_frost && !back.eclipse && !back.downed_goblins);
        // The counters and the float fields.
        assert_eq!(back.shadow_orb_count, 7);
        assert_eq!(back.altars_smashed, 12);
        assert_eq!(back.invasion_delay, 3);
        assert_eq!(back.invasion_size, 80);
        assert_eq!(back.invasion_type, 2);
        assert_eq!(back.invasion_size_start, 120);
        assert_eq!(back.slime_rain_kills, 41);
        assert_eq!(back.dd2_wave, 0, "A09-0215: live DD2 wave is reset on load");
        assert_eq!(back.dd2_spawn_hold, 0, "A09-0215: live DD2 hold is reset");
        // The loader re-arms every ACTIVE pillar to `ShieldStrengthTowerMax`
        // (`WorldFile.cs:2261-2276`; the port's `wld/sections/flags.rs:632`
        // mirror), so the file's 4000 is clamped to the 50 the halved
        // (Moon-Lord-downed) maximum reads.
        assert_eq!(back.tower_shield_nebula, 50);
        assert_eq!(back.lunar_shield_power_normal, 100);
        assert_eq!(back.invasion_x, 1234.5);
        assert_eq!(back.slime_rain_time, 9876.25);
        assert_eq!(back.dd2_wave_kills, 0.0, "A09-0215: live DD2 kills reset");
        // The wires.
        assert!(back.wires.get(3, 4, WireColor::Red));
        assert!(back.wires.get(0, 0, WireColor::Blue));
        assert!(back.wires.get(63, 47, WireColor::Green));
        assert!(
            !back.wires.get(-5, 7, WireColor::Green),
            "an out-of-world wire cell is dropped"
        );
        assert!(
            !back.wires.get(9, 9, WireColor::Yellow),
            "the clear round-trips"
        );
        assert!(
            !back.wires.get(3, 4, WireColor::Blue),
            "no cross-colour bleed"
        );
        // The tile entities — the stored ids and payloads.
        assert_eq!(
            back.tile_entities.get_by_id(dummy).unwrap().data,
            TeData::Dummy(7)
        );
        assert_eq!(
            back.tile_entities.get_by_id(frame).unwrap().data,
            TeData::Item(Some(TeItem {
                kind: 75,
                prefix: 3,
                stack: 12
            }))
        );
        // `TELogicSensor.WriteExtraData` (`TELogicSensor.cs:381-388`) writes
        // only `(byte)logicCheck` + `On`, and `ReadExtraData` (`:390-397`)
        // reads back only those two; `CountedData` (`:37`) is runtime-only, so
        // a loaded sensor keeps the field's default `0` (the 15 write → 0 read
        // in `wld/sections/tile_entities.rs:183-187,469-477`). The disk round
        // trip therefore restores check/on but restarts the grace.
        assert_eq!(
            back.tile_entities.get_by_id(sensor).unwrap().data,
            TeData::Logic {
                check: 2,
                on: true,
                counted: 0
            }
        );
        assert_eq!(back.tile_entities.get_at(8, 8).map(|e| e.id), Some(pylon));
        assert_eq!(back.tile_entities.get_at(5, 5).map(|e| e.id), Some(dummy));
    }

    #[test]
    fn s1_j_7_rain_round_trips_load_after_quit() {
        // The C#'s save-time snapshot rides the flags block
        // (`_tempRaining`/`_tempRainTime`/`_tempMaxRain`, `WorldFile.cs:1329-1331`;
        // `SetTempToOngoing` `:1058-1060` refreshes the temps before the write) and
        // `SetOngoingToTemps` (`:159-162`) restores it on load — load-after-quit
        // keeps the rain event (`Main.cloudAlpha` comes back as `maxRaining`).
        // Watched RED against the v13 writer: load returned the defaults.
        let mut w = World::new("Test".into(), 64, 48);
        w.raining = true;
        w.rain_time = 12_345;
        w.max_raining = 0.75;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert!(back.raining, "the rain event survives the reload");
        assert_eq!(back.rain_time, 12_345);
        assert!((back.max_raining - 0.75).abs() < f32::EPSILON);
    }

    #[test]
    fn s1_f_16_the_queen_slime_flag_round_trips() {
        // `NPC.downedQueenSlime` rides the vanilla `.wld` flags block
        // (`WorldFile.cs:1413`) and the Skeleton Merchant's rank gate reads
        // it (`Chest.cs:3431-3434`); the port's v15 tail carries the same bit.
        let mut w = World::new("Test".into(), 64, 48);
        w.downed_queen_slime = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert!(back.downed_queen_slime, "the flag survives the reload");
        // A pre-v15 file (the tail truncated, the version patched) loads
        // with the flag down — the vanilla's own reset arm
        // (`WorldFile.cs:2394-2403`; `downedQueenSlime = false` at `:2402`).
        // The v16 style bytes + the v17 fishron byte + the v18 UNION head
        // (115 B, land-MD supersede) + the dungeon pair + the v18+ trailers
        // (claimable/creative/angler/v22/v23) ride behind the v15 flag — the
        // W4-g87 pet-license flags included at [57..60]. Peeling the whole
        // tail leaves a clean v14 payload ending after the rain block.
        let mut v14 = buf.clone();
        let tail = v18_tail_len(&v14)
            + 1
            + 5
            + 1
            + 8
            + 115
            + EMPTY_CLAIMABLE_TRAILER
            + EMPTY_CREATIVE_TRAILER
            + EMPTY_ANGLER_TRAILER
            + V22_FLAGS_LEN
            + v23_tail_len(&v14);
        v14.truncate(v14.len() - tail);
        downgrade(&mut v14, 14);
        let (back, _) = parse(&v14).unwrap();
        assert!(!back.downed_queen_slime, "a pre-v15 file resets the flag");
    }

    /// W4-g87 — the three town-pet license world flags (`NPC.boughtCat`/
    /// `boughtDog`/`boughtBunny`, `WorldFile.cs:1409-1411`) ride the v18 tail.
    /// All three survive the save/load; a pre-v18 file loads them false.
    #[test]
    fn w4_g87_the_pet_license_flags_round_trip_in_v18() {
        let mut w = World::new("Test".into(), 64, 48);
        w.bought_cat = true;
        w.bought_dog = true;
        w.bought_bunny = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert!(back.bought_cat, "boughtCat survives");
        assert!(back.bought_dog, "boughtDog survives");
        assert!(back.bought_bunny, "boughtBunny survives");
        // A pre-v18 file: cut the whole v18 head, the dungeon pair and the
        // v18+ trailers, so the buffer genuinely ends after the v17 fishron
        // byte. (The old `- 3` only clipped the v23 footer; the downgrade
        // seam then re-serialised the World at v23, so the fixture was never
        // pre-v18 — a15-tw04-6.)
        let mut v17 = buf.clone();
        v17.truncate(
            v17.len()
                - (115
                    + 8
                    + EMPTY_CLAIMABLE_TRAILER
                    + EMPTY_CREATIVE_TRAILER
                    + EMPTY_ANGLER_TRAILER
                    + V22_FLAGS_LEN
                    + v23_tail_len(&v17)),
        );
        downgrade(&mut v17, 17);
        let (back, _) = parse(&v17).unwrap();
        assert!(!back.bought_cat, "a pre-v18 file resets boughtCat");
        assert!(!back.bought_dog, "a pre-v18 file resets boughtDog");
        assert!(!back.bought_bunny, "a pre-v18 file resets boughtBunny");
    }

    #[test]
    fn w4_c43_the_world_identity_round_trips_in_v18() {
        // W4-c43: the v18 tail carries the `.wld` header's identity fields
        // (`WorldFile.cs:1242-1244` + `SaveWorldFlags:1267-1268`) — a
        // `.trwld` round trip used to drop them (the audit's placeholder
        // finding, research/42).
        let mut w = World::new("Test".into(), 32, 32);
        // The generator stamp is identity metadata: the C# writes
        // 1413044240385 (`WorldFile.cs:607`, `Main.cs:230`) and every C#
        // consumer tests `!= 0` / `>= 777389080577`
        // (`WorldFileData.cs:103-105`).
        w.generator_version = 1_413_044_240_385;
        w.unique_id = [1, 2, 3, 4, 5, 6, 7, 0x48, 0x89, 10, 11, 12, 13, 14, 15, 16];
        w.world_id = 0x1234_5678;
        w.creation_time = 0x48DF_4506_E391_C000u64 as i64; // the fixture clock
        w.last_played = w.creation_time + 10_000_000; // +1 s of ticks
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.generator_version, w.generator_version);
        assert_eq!(back.unique_id, w.unique_id);
        assert_eq!(back.world_id, w.world_id);
        assert_eq!(back.creation_time, w.creation_time);
        assert_eq!(back.last_played, w.last_played);
        // A pre-v18 file (the block truncated, the version patched) loads the
        // `World::new` zeros — the values the pre-W4-c43 saves carried.
        let mut v17 = buf.clone();
        v17.truncate(
            v17.len()
                - v18_tail_len(&v17)
                - V22_FLAGS_LEN
                - EMPTY_ANGLER_TRAILER
                - EMPTY_CREATIVE_TRAILER
                - EMPTY_CLAIMABLE_TRAILER
                - v23_tail_len(&v17)
                - 8
                - 115,
        ); // d109 pair + v18 head
        downgrade(&mut v17, 17);
        let (back, _) = parse(&v17).unwrap();
        assert_eq!(back.generator_version, 0);
        assert_eq!(back.unique_id, [0u8; 16]);
        assert_eq!(back.world_id, 0);
        assert_eq!(back.creation_time, 0);
        assert_eq!(back.last_played, 0);
    }

    #[test]
    fn w4_c43_the_created_identity_stamp_follows_create_metadata() {
        // `WorldFile.CreateMetadata` (`WorldFile.cs:594-618`) sets the version
        // literal and a v4-shaped GUID; its CreationTime is `DateTime.Now`
        // (`:604`, Kind Local → `ToBinary` bit 63 with the UTC ticks), while
        // `LastPlayed` is `DateTime.UtcNow` (`:1268`, bit 62). The port stamps
        // the same Local-kind long (`clock::local_now_binary`).
        let mut w = World::new("Test".into(), 32, 32);
        let mut rng = crate::unified_random::UnifiedRandom::new(1234);
        crate::wld::stamp_created_identity(&mut w, &mut rng);
        // The literal (not the same constant) so the stamp is actually pinned.
        // The C# `CreateMetadata` writes 1413044240385 (`WorldFile.cs:607`,
        // `Main.cs:230`); the port stamps the same literal, pinned here
        // directly (not via the constant) so a constant regression is caught.
        assert_eq!(w.generator_version, 1_413_044_240_385);
        assert_eq!(w.unique_id[7] & 0xF0, 0x40, "the GUID version nibble is 4");
        assert_eq!(w.unique_id[8] & 0xC0, 0x80, "the RFC-4122 variant bits");
        assert_ne!(
            w.creation_time & (0x8000_0000_0000_0000u64 as i64),
            0,
            "Local kind (bit 63)"
        );
        assert_eq!(
            w.creation_time & (0x4000_0000_0000_0000u64 as i64),
            0,
            "the Utc kind bit stays clear (DateTime.Now is Local)"
        );
        assert!(crate::clock::from_binary_ticks(w.creation_time) > crate::clock::TICKS_AT_UNIX_EPOCH);
        // The WorldId is NOT part of the stamp — the pipeline's Reset draw
        // owns it (`WorldGen.cs:11364`), so the stamp leaves it untouched.
        assert_eq!(w.world_id, 0);
        // A different stream draws a different GUID (uniqueness per world).
        let mut w2 = World::new("Test2".into(), 32, 32);
        let mut rng2 = crate::unified_random::UnifiedRandom::new(4321);
        crate::wld::stamp_created_identity(&mut w2, &mut rng2);
        assert_ne!(w.unique_id, w2.unique_id);
    }

    #[test]
    fn dw_2_1_a_v5_payload_loads_defaults() {
        // DW-2.1: the v6 payload truncated to the v5 length (the version
        // field patched) parses with the `World::new` defaults — the flags
        // false, the counters 0, no wires, no entities.
        let mut w = World::new("Test".into(), 32, 32);
        w.hard_mode = true;
        w.wires.set(1, 1, WireColor::Red, true);
        w.tile_entities.place_unchecked(TeKind::ItemFrame, 2, 2);
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        // The bytes after the v5 bed-spawn byte on this world: the v6 seeds
        // u16 (2) + the fixed flags block + the wire section (four colour
        // counts 16 B + one red cell 8 B) + the tile-entity section (count
        // 4 B + one ItemFrame record: type 1 + id 4 + x/y 4 + presence 1 =
        // 10 B) + the four empty chest/banner/bestiary/NPC counts (16) + the
        // ore presence (1) + the v12 masks (10) + EMPTY_V16_TAIL (signs/plates
        // + v14 rain + v15 + v16 + v17 + the v18 UNION head 115 + the dungeon
        // pair) + the v18+ trailers (claimable/creative/angler/v22/v23).
        // Peeling the full body leaves a clean v5 payload.
        buf.truncate(buf.len() - (v18_tail_len(&buf) + 2 + V6_FLAGS_LEN + (4 * 4 + 8) + (4 + 10) + 4 * 4 + 1 + 10 + EMPTY_V16_TAIL + EMPTY_CLAIMABLE_TRAILER + EMPTY_CREATIVE_TRAILER + EMPTY_ANGLER_TRAILER + V22_FLAGS_LEN + v23_tail_len(&buf)));
        downgrade(&mut buf, 5);
        let (back, _chests) = parse(&buf).unwrap();
        assert!(!back.hard_mode);
        assert!(!back.downed_eoc);
        assert_eq!(back.invasion_size, 0);
        assert!(!back.wires.get(1, 1, WireColor::Red));
        assert!(back.tile_entities.get_at(2, 2).is_none());
    }

    #[test]
    fn dw_2_1_a_truncated_v6_tail_bails() {
        // DW-2.1 (dirty): the wire/TE sections are self-delimiting; a payload
        // cut mid-record is a structural error, not a silent default.
        let mut w = World::new("Test".into(), 32, 32);
        w.hard_mode = true;
        w.wires.set(1, 1, WireColor::Red, true);
        w.tile_entities.place_unchecked(TeKind::ItemFrame, 2, 2);
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        // Peel the empty chest/banner/bestiary/npc counts (4 * 4), the ore
        // presence byte and the v12..v23 tail, then cut 2 bytes off the TE
        // record (the old `- 31` offset predated the consolidated v18 head).
        let after = tail_after_ore_section(&buf) + 4 + 4 + 4 + 4 + 1;
        buf.truncate(buf.len() - after - 2); // inside the TE record
        assert!(parse(&buf).is_err());
    }

    #[test]
    fn dw_2_1_the_wire_and_te_sections_are_deterministic() {
        // DW-2.1: the same world written twice is byte-equal — the HashSet
        // iteration order must not leak into the stream.
        let mut w = World::new("Test".into(), 32, 32);
        for (x, y) in [(4, 1), (1, 4), (2, 2), (9, 0)] {
            w.wires.set(x, y, WireColor::Green, true);
        }
        for (x, y) in [(3, 3), (5, 1)] {
            w.wires.set(x, y, WireColor::Yellow, true);
        }
        w.tile_entities.place_unchecked(TeKind::ItemFrame, 2, 2);
        w.tile_entities
            .place_unchecked(TeKind::TeleportationPylon, 7, 3);
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world(&mut a, &w, &WorldSide::default()).unwrap();
        write_world(&mut b, &w, &WorldSide::default()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn dw_2_2_the_chests_round_trip_in_v7() {
        // DW-2.2: the v7 tail carries `SaveChests`'s logical fields
        // (`WorldFile.cs:1632-1702`) in a port-native layout — the anchor, the
        // name (the effective one, renamed or default) and the slots,
        // including interior airs (the implicit-air compression) and the
        // prefixed items; the exact bytes are pinned at the end of the test.
        let mut w = World::new("Test".into(), 64, 48);
        let chests = vec![
            ChestRecord {
                x: 12,
                y: 7,
                name: "Gold Chest".into(),
                slots: vec![
                    ChestItem {
                        stack: 35,
                        kind: 19,
                        prefix: 0,
                    },
                    ChestItem {
                        stack: 0,
                        kind: 0,
                        prefix: 0,
                    }, // interior air
                    ChestItem {
                        stack: 1,
                        kind: 1541,
                        prefix: 81,
                    },
                ],
                max_items: 40,
            },
            ChestRecord {
                x: 40,
                y: 9,
                name: String::new(),
                slots: Vec::new(),
                max_items: 40,
            },
        ];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &chest_side(&chests)).unwrap();
        assert_eq!(
            &buf[8..12],
            VERSION.to_le_bytes(),
            "the writer emits the current version"
        );
        let (back, side) = parse(&buf).unwrap();
        let back_chests = side.chests;
        assert_eq!(back_chests, chests);

        // Pin the exact port-native v7 chests bytes (the old witness only
        // checked the self-round-trip). This is the `.trwld` native layout
        // (docs/ANALYSIS.md ".trwld v7 — the world chests"), NOT the C#
        // `SaveChests` byte contract (that codec is `wld/sections/chests.rs`):
        // u32 chest count; per chest i32 x, i32 y, u32 name length + UTF-8,
        // u32 max_items (v28), u32 slot count; per slot i32 stack, then u16
        // kind + u8 prefix when the stack is non-zero. The deltas from
        // `SaveChests` (`WorldFile.cs:1669-1699`) — widened i32 stack, u16
        // kind, 4-byte empty slot, compressed slot list — are deliberate and
        // recorded there.
        let name = b"Gold Chest";
        let at = buf
            .windows(name.len())
            .position(|w| w == name)
            .expect("the chest name rides the v7 section");
        let mut head = Vec::new();
        head.extend_from_slice(&2u32.to_le_bytes());
        head.extend_from_slice(&12i32.to_le_bytes());
        head.extend_from_slice(&7i32.to_le_bytes());
        head.extend_from_slice(&(name.len() as u32).to_le_bytes());
        assert_eq!(&buf[at - head.len()..at], &head[..]);
        let mut tail = Vec::new();
        tail.extend_from_slice(&40u32.to_le_bytes()); // max_items (v28)
        tail.extend_from_slice(&3u32.to_le_bytes()); // slots count
        tail.extend_from_slice(&35i32.to_le_bytes()); // stack
        tail.extend_from_slice(&19u16.to_le_bytes()); // item kind
        tail.push(0); // prefix
        tail.extend_from_slice(&0i32.to_le_bytes()); // interior air: i32 0
        tail.extend_from_slice(&1i32.to_le_bytes());
        tail.extend_from_slice(&1541u16.to_le_bytes());
        tail.push(81);
        // Second chest: anchor (40, 9), empty name, max_items 40, no slots.
        tail.extend_from_slice(&40i32.to_le_bytes());
        tail.extend_from_slice(&9i32.to_le_bytes());
        tail.extend_from_slice(&0u32.to_le_bytes());
        tail.extend_from_slice(&40u32.to_le_bytes());
        tail.extend_from_slice(&0u32.to_le_bytes());
        let after = at + name.len();
        assert_eq!(&buf[after..after + tail.len()], &tail[..]);
    }

    /// A09-0394: the v7 reader keeps duplicate `(x, y)` records so the app-side
    /// `LoadChests` pass (`chest_gen::store_from_records`) can mirror
    /// `Chest.RemoveChest`'s survivor side effect (`unfindable`,
    /// `WorldFile.cs:2815-2830`, `Chest.cs:128-136`). Dropping them in the
    /// parser would erase the evidence that the survivor's coords key was
    /// deleted.
    #[test]
    fn a09_0394_read_chests_v7_preserves_duplicate_anchors() {
        let w = World::new("Test".into(), 32, 32);
        let chests = vec![
            ChestRecord {
                x: 12,
                y: 7,
                name: "First".into(),
                slots: Vec::new(),
                max_items: 40,
            },
            ChestRecord {
                x: 12,
                y: 7,
                name: "Dup".into(),
                slots: Vec::new(),
                max_items: 40,
            },
            ChestRecord {
                x: 40,
                y: 9,
                name: "Other".into(),
                slots: Vec::new(),
                max_items: 40,
            },
        ];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &chest_side(&chests)).unwrap();
        let (_back, side) = parse(&buf).unwrap();
        assert_eq!(side.chests, chests, "duplicate anchors survive the parse");
    }

    #[test]
    fn c3128_the_chest_reader_turns_a_banned_item_to_air() {
        // `LoadWorld_LastMinuteFixes` -> `FixAgainstExploits` (`WorldFile.cs:
        // 1890-1926`) -> `Chest.FixLoadedData` (`Chest.cs:3698-3705`) ->
        // `Item.FixAgainstExploit` (`Item.cs:41680-41686`): the
        // `ItemsThatShouldNotBeInInventory` arm calls `TurnToAir(); return;`.
        // 58 is a Heart (`ItemID.Sets.ItemsThatShouldNotBeInInventory`), the
        // tr-core reachable arm (`wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY`);
        // the maxStack clamp and the prefix reset need the tr-app item tables.
        let w = World::new("Test".into(), 32, 32);
        let chests = vec![ChestRecord {
            x: 3,
            y: 4,
            name: "Wooden Chest".into(),
            slots: vec![
                ChestItem {
                    stack: 5,
                    kind: 58,
                    prefix: 0,
                },
                ChestItem {
                    stack: 3,
                    kind: 9,
                    prefix: 0,
                },
            ],
            max_items: 40,
        }];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &chest_side(&chests)).unwrap();
        let (_, side) = parse(&buf).unwrap();
        assert_eq!(
            side.chests[0].slots[0],
            ChestItem {
                stack: 0,
                kind: 0,
                prefix: 0,
            },
            "`TurnToAir()` on the banned slot"
        );
        assert_eq!(
            side.chests[0].slots[1], chests[0].slots[1],
            "an ordinary item is untouched"
        );
    }

    #[test]
    fn dw_2_2_a_v6_payload_loads_no_chests() {
        // DW-2.2: a v6 payload (the version field patched) parses with no chests —
        // the v7 tail sits unread, the same back-compat contract as the earlier
        // tails.
        let mut w = World::new("Test".into(), 32, 32);
        let chests = vec![ChestRecord {
            x: 3,
            y: 4,
            name: "Wooden Chest".into(),
            slots: vec![ChestItem {
                stack: 99,
                kind: 9,
                prefix: 0,
            }],
            max_items: 40,
        }];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &chest_side(&chests)).unwrap();
        downgrade(&mut buf, 6);
        let (back, side) = parse(&buf).unwrap();
        let back_chests = side.chests;
        assert!(back_chests.is_empty());
        assert!(!back_chests.iter().any(|c| c.x == 3 && c.y == 4));
    }

    #[test]
    fn dw_2_2_a_truncated_chest_section_bails() {
        // DW-2.2 (dirty): the chests section is self-delimiting; a payload cut
        // mid-record is a structural error.
        let mut w = World::new("Test".into(), 32, 32);
        let chests = vec![ChestRecord {
            x: 3,
            y: 4,
            name: "Wooden Chest".into(),
            slots: vec![ChestItem {
                stack: 99,
                kind: 9,
                prefix: 0,
            }],
            max_items: 40,
        }];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &chest_side(&chests)).unwrap();
        // Cut inside the item record: peel the empty sections after the chest
        // section (banners 4 + bestiary 4 + npcs 4 + ore presence 1) followed
        // by the v12..v23 tail, then 3 bytes off the record's last slot.
        let after = tail_after_ore_section(&buf) + 4 + 4 + 4 + 1;
        buf.truncate(buf.len() - after - 3); // inside the item record
        assert!(parse(&buf).is_err());
    }

    #[test]
    fn dw_2_2_the_chest_section_is_deterministic() {
        // DW-2.2: the same records written twice are byte-equal.
        let mut w = World::new("Test".into(), 32, 32);
        let chests = vec![
            ChestRecord {
                x: 5,
                y: 6,
                name: "Ivy Chest".into(),
                slots: vec![ChestItem {
                    stack: 20,
                    kind: 166,
                    prefix: 3,
                }],
                max_items: 40,
            },
            ChestRecord {
                x: 7,
                y: 8,
                name: "Water Chest".into(),
                slots: Vec::new(),
                max_items: 40,
            },
        ];
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world(&mut a, &w, &chest_side(&chests)).unwrap();
        write_world(&mut b, &w, &chest_side(&chests)).unwrap();
        assert_eq!(a, b);
        let (_, back) = parse(&a).unwrap();
        assert_eq!(back.chests[0].name, "Ivy Chest");
        assert_eq!(back.chests[1].name, "Water Chest");
    }

    #[test]
    fn dw_2_3_the_banner_counts_round_trip_in_v8() {
        // DW-2.3: the v8 tail carries `BannerSystem.Save`'s kill counts
        // (`int32` per banner id, `BannerSystem.cs:172-186`) as the port's
        // sparse records — including a zeroed banner and the 999999999-range
        // counts the bestiary tracker caps at.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: vec![
                BannerKill {
                    banner: 3331,
                    kills: 50,
                },
                BannerKill {
                    banner: 71,
                    kills: 0,
                },
                BannerKill {
                    banner: 1569,
                    kills: 999_999_999,
                },
            ],
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(back_side.banners, side.banners);
        assert!(back_side.chests.is_empty());
    }

    #[test]
    fn dw_2_3_a_v7_payload_loads_no_banners() {
        // DW-2.3: a v7 payload (the version field patched) parses with the
        // chests intact and no banners — the v8 tail sits unread, the same
        // back-compat contract as the earlier tails.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: vec![ChestRecord {
                x: 4,
                y: 5,
                name: "Gold Chest".into(),
                slots: vec![ChestItem {
                    stack: 3,
                    kind: 19,
                    prefix: 0,
                }],
                max_items: 40,
            }],
            banners: vec![BannerKill {
                banner: 3331,
                kills: 7,
            }],
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        downgrade(&mut buf, 7);
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(back_side.chests, side.chests, "the chests still load");
        assert!(back_side.banners.is_empty(), "no banners below v8");
    }

    #[test]
    fn dw_2_3_a_truncated_banner_section_bails() {
        // DW-2.3 (dirty): the banners section is self-delimiting; a payload
        // cut mid-record is a structural error.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: vec![BannerKill {
                banner: 3331,
                kills: 7,
            }],
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        // Peel the empty bestiary/npc counts (4 + 4), the ore presence byte and
        // the v12..v23 tail, then cut 2 bytes off the banner record.
        let after = tail_after_ore_section(&buf) + 4 + 4 + 1;
        buf.truncate(buf.len() - after - 2); // inside the banner record
        assert!(parse(&buf).is_err());
    }

    #[test]
    fn dw_2_3_the_banner_section_is_deterministic() {
        // DW-2.3: the same records written twice are byte-equal.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: vec![
                BannerKill {
                    banner: 3331,
                    kills: 7,
                },
                BannerKill {
                    banner: 71,
                    kills: 0,
                },
                BannerKill {
                    banner: 1569,
                    kills: 12,
                },
            ],
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world(&mut a, &w, &side).unwrap();
        write_world(&mut b, &w, &side).unwrap();
        assert_eq!(a, b);
        let (_, back) = parse(&a).unwrap();
        assert_eq!(back.banners.len(), 3);
        assert_eq!(back.banners[0].banner, 3331);
    }

    #[test]
    fn dw_2_4_the_bestiary_counts_round_trip_in_v9() {
        // DW-2.4: the v9 tail carries `NPCKillsTracker.Save`'s counts
        // (the credit-id string + int32, `NPCKillsTracker.cs:60-71`) — the
        // vanilla's world-file section; the port had them on the `.trplayer`
        // sidecar, and that line stays the back-compat fallback.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: vec![
                BestiaryKill {
                    credit_id: "BlueSlime".into(),
                    kills: 137,
                },
                BestiaryKill {
                    credit_id: "KingSlime".into(),
                    kills: 0,
                },
                BestiaryKill {
                    credit_id: " EyeofCthulhu".into(),
                    kills: 1,
                },
            ],
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(back_side.bestiary, side.bestiary);
    }

    #[test]
    fn dw_2_4_a_v8_payload_loads_no_bestiary() {
        // DW-2.4: a v8 payload (the version field patched) parses with the
        // chests and banners intact and no bestiary — the sidecar fallback is
        // the load path's decision (app-side).
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: vec![BannerKill {
                banner: 69,
                kills: 50,
            }],
            bestiary: vec![BestiaryKill {
                credit_id: "BlueSlime".into(),
                kills: 3,
            }],
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        downgrade(&mut buf, 8);
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(back_side.banners, side.banners, "the banners still load");
        assert!(back_side.bestiary.is_empty(), "no bestiary below v9");
    }

    #[test]
    fn dw_2_4_a_truncated_bestiary_section_bails() {
        // DW-2.4 (dirty): the bestiary section is self-delimiting; a payload
        // cut mid-record is a structural error.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: vec![BestiaryKill {
                credit_id: "BlueSlime".into(),
                kills: 3,
            }],
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        // Peel the empty npc count (4), the ore presence byte and the v12..v23
        // tail, then cut 2 bytes off the bestiary record.
        let after = tail_after_ore_section(&buf) + 4 + 1;
        buf.truncate(buf.len() - after - 2); // inside the record
        assert!(parse(&buf).is_err());
    }

    #[test]
    fn dw_2_4_the_bestiary_section_is_deterministic() {
        // DW-2.4: the same records written twice are byte-equal.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: vec![
                BestiaryKill {
                    credit_id: "BlueSlime".into(),
                    kills: 7,
                },
                BestiaryKill {
                    credit_id: "KingSlime".into(),
                    kills: 0,
                },
            ],
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world(&mut a, &w, &side).unwrap();
        write_world(&mut b, &w, &side).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn dw_2_5_the_town_npcs_round_trip_in_v10() {
        // v10/v28: the town-NPC tail carries the port-native subset of
        // `SaveNPCs`'s block-B record (`WorldFile.cs:1740-1761`): the kind,
        // the given name, the pixel position, the homeless flag, the home tile
        // and the variation index (full `int32`, `:1758`; v26 matched that
        // width), plus the v27 `homeless_despawn` byte (`:1760`). Block A
        // (`ShimmeredTownNPCs`, `:1731-1739`) and block C (`SavesAndLoads`,
        // `:1763-1774`) ride the v28 world-tail section and round-trip here
        // too. The fixtures use a non-zero variation index and one above 255
        // instead of the all-zero default; the two NPCs cover both
        // `homeless_despawn` values.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: vec![
                NpcRecord {
                    kind: 5, // the Guide
                    given_name: "Andrew".into(),
                    x: 96.5,
                    y: 128.25,
                    homeless: false,
                    home_x: 6,
                    home_y: 7,
                    variation_index: 7,
                    homeless_despawn: false,
                    uid: 0,
                },
                NpcRecord {
                    kind: 17, // the Merchant
                    given_name: String::new(),
                    x: 320.0,
                    y: 64.0,
                    homeless: true,
                    home_x: -1,
                    home_y: -1,
                    variation_index: 300,
                    homeless_despawn: true,
                    uid: 0,
                },
            ],
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: vec![5, 17],
            towers: vec![TowerRecord {
                kind: 7,
                x: 100.0,
                y: 200.0,
            }],
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(back_side.npcs, side.npcs);
        assert!(!back_side.npcs[0].homeless_despawn);
        assert!(back_side.npcs[1].homeless_despawn);
        assert_eq!(back_side.shimmered, vec![5, 17]);
        assert_eq!(back_side.towers, side.towers);
    }

    #[test]
    fn dw_2_5_a_v9_payload_loads_no_npcs() {
        // DW-2.5: a v9 payload (the version field patched) parses with the
        // bestiary intact and no town NPCs — the app keeps its
        // spawn-the-Guide path for such a world.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: vec![BestiaryKill {
                credit_id: "BlueSlime".into(),
                kills: 2,
            }],
            npcs: vec![NpcRecord {
                kind: 5,
                given_name: "Andrew".into(),
                x: 96.0,
                y: 64.0,
                homeless: false,
                home_x: 1,
                home_y: 1,
                variation_index: 0,
                homeless_despawn: false,
                uid: 0,
            }],
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        downgrade(&mut buf, 9);
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(
            back_side.bestiary, side.bestiary,
            "the bestiary still loads"
        );
        assert!(back_side.npcs.is_empty(), "no NPCs below v10");
    }

    #[test]
    fn dw_2_5_a_truncated_npc_section_bails() {
        // DW-2.5 (dirty): the NPC section is self-delimiting; a payload cut
        // mid-record is a structural error.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: vec![NpcRecord {
                kind: 5,
                given_name: "Andrew".into(),
                x: 96.0,
                y: 64.0,
                homeless: false,
                home_x: 1,
                home_y: 1,
                variation_index: 0,
                homeless_despawn: false,
                uid: 0,
            }],
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        // Peel the ore presence byte and the v12..v23 tail, then cut 2 bytes
        // off the NPC record's trailing variation index.
        let after = tail_after_ore_section(&buf) + 1;
        buf.truncate(buf.len() - after - 2); // inside the record
        assert!(parse(&buf).is_err());
    }

    #[test]
    fn dw_2_5_the_npc_section_is_deterministic() {
        // DW-2.5: the same records written twice are byte-equal.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: vec![
                NpcRecord {
                    kind: 5,
                    given_name: "A".into(),
                    x: 1.0,
                    y: 2.0,
                    homeless: true,
                    home_x: -1,
                    home_y: -1,
                    variation_index: 0,
                    homeless_despawn: false,
                    uid: 0,
                },
                NpcRecord {
                    kind: 17,
                    given_name: "B".into(),
                    x: 3.0,
                    y: 4.0,
                    homeless: false,
                    home_x: 2,
                    home_y: 3,
                    variation_index: 0,
                    homeless_despawn: false,
                    uid: 0,
                },
            ],
            banner_claimable: Vec::new(),
            ore_tiers: None,
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world(&mut a, &w, &side).unwrap();
        write_world(&mut b, &w, &side).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn c3123_the_npc_variation_index_round_trips_full_i32_in_v26() {
        // `SaveNPCs` writes `writer.Write(nPC.townNpcVariationIndex)` as a
        // full `int32` (`WorldFile.cs:1758`), not a clamped byte. v26 widened
        // the port's per-record field; a pre-v26 record keeps the original
        // single clamped byte.
        let w = World::new("Test".into(), 32, 32);
        let side_with = |variation_index: i32| WorldSide {
            npcs: vec![NpcRecord {
                kind: 5,
                given_name: "Andrew".into(),
                x: 96.0,
                y: 64.0,
                homeless: false,
                home_x: 1,
                home_y: 1,
                variation_index,
                homeless_despawn: false,
                uid: 0,
            }],
            ..Default::default()
        };
        // 0x0102_0304 exceeds both a byte and a u16: the old clamp lost it.
        let mut buf = Vec::new();
        write_world_at(&mut buf, &w, &side_with(0x0102_0304), 26).unwrap();
        assert_eq!(&buf[8..12], 26u32.to_le_bytes());
        let (_, back) = parse(&buf).unwrap();
        assert_eq!(back.npcs[0].variation_index, 0x0102_0304);
        // A v25 record still reads its original clamped byte.
        let mut old = Vec::new();
        write_world_at(&mut old, &w, &side_with(200), 25).unwrap();
        assert_eq!(&old[8..12], 25u32.to_le_bytes());
        let (_, old_back) = parse(&old).unwrap();
        assert_eq!(old_back.npcs[0].variation_index, 200);
        // Downgrading a current file to v25 keeps the older layout too.
        let mut downgraded = buf.clone();
        downgrade_trwld_header(&mut downgraded, 25);
        assert_eq!(&downgraded[8..12], 25u32.to_le_bytes());
        let (_, down_back) = parse(&downgraded).unwrap();
        // The pre-v26 encoding is the port's original `clamp(0, 255)` byte
        // (`write_world_at`'s `variation_index.clamp(0, 255) as u8`), not a
        // truncation: 0x0102_0304 saturates to 255.
        assert_eq!(down_back.npcs[0].variation_index, 255);
    }

    #[test]
    fn dw_2_6_the_ore_tiers_round_trip_in_v11() {
        // DW-2.6: the v11 tail carries `WorldGen.SavedOreTiers`
        // (`WorldGen.cs:3221-3236`) — the seven i32 tiers in the field order,
        // including the -1 hardmode sentinels and the alternate-metal flips
        // (the tin/lead/tungsten/platinum kinds).
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: Some([166, 167, 168, 169, -1, -1, -1]),
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (back, back_side) = parse(&buf).unwrap();
        assert_eq!(back_side.ore_tiers, side.ore_tiers);
        // The World that comes back carries them too (the app reads
        // `World.ore_tiers`). The alternate-metal set is Copper 166, Iron 167,
        // Silver 168, Gold 169 (`WorldFile.cs:816`, `:824-861`).
        assert_eq!(back.ore_tiers.copper, 166);
        assert_eq!(back.ore_tiers.iron, 167);
        assert_eq!(back.ore_tiers.silver, 168);
        assert_eq!(back.ore_tiers.gold, 169);
        assert_eq!(back.ore_tiers.cobalt, -1);
        // The classic-metal set (Copper 7, Iron 6, Silver 9, Gold 8).
        let classic = WorldSide {
            ore_tiers: Some([7, 6, 9, 8, -1, -1, -1]),
            ..Default::default()
        };
        let mut buf2 = Vec::new();
        write_world(&mut buf2, &w, &classic).unwrap();
        let (back2, back_side2) = parse(&buf2).unwrap();
        assert_eq!(back_side2.ore_tiers, classic.ore_tiers);
        assert_eq!(back2.ore_tiers.copper, 7);
        assert_eq!(back2.ore_tiers.iron, 6);
        assert_eq!(back2.ore_tiers.silver, 9);
        assert_eq!(back2.ore_tiers.gold, 8);
    }

    #[test]
    fn dw_2_6_a_v10_payload_loads_default_tiers() {
        // DW-2.6: a v10 payload (the version field patched) carries no ore
        // section; the C# pre-216 arm resets Copper..Gold to -1
        // (`WorldFile.cs:2376-2381`) and `LoadWorld` runs
        // `CheckSavedOreTiers` (`:746`, `:810-864`), so the four metals
        // re-derive from the tile counts — a tile-less rig gets the
        // alternate metals 166/167/168/169 (hardmode tiers stay -1).
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: Some([166, 6, 9, 8, 107, -1, -1]),
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        downgrade(&mut buf, 10);
        let (back, back_side) = parse(&buf).unwrap();
        assert!(back_side.ore_tiers.is_none(), "no section below v11");
        assert_eq!(back.ore_tiers.copper, 166);
        assert_eq!(back.ore_tiers.iron, 167);
        assert_eq!(back.ore_tiers.silver, 168);
        assert_eq!(back.ore_tiers.gold, 169);
        assert_eq!(back.ore_tiers.cobalt, -1);
        assert_eq!(back.ore_tiers.mythril, -1);
        assert_eq!(back.ore_tiers.adamantite, -1);
    }

    #[test]
    fn dw_2_6_a_truncated_ore_section_bails() {
        // DW-2.6 (dirty): the ore section is self-delimiting (the presence
        // byte + seven i32s); a payload cut mid-section bails.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: Some([7, 6, 9, 8, -1, -1, -1]),
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        // Peel the v12..v23 tail, then cut 3 bytes off the last ore tier.
        let after = tail_after_ore_section(&buf);
        buf.truncate(buf.len() - after - 3); // inside the tiers
        assert!(parse(&buf).is_err());
    }

    #[test]
    fn dw_2_6_the_ore_section_is_deterministic() {
        // DW-2.6: the same tiers written twice are byte-equal.
        let mut w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: Vec::new(),
            banners: Vec::new(),
            bestiary: Vec::new(),
            npcs: Vec::new(),
            banner_claimable: Vec::new(),
            ore_tiers: Some([13, 6, 9, 8, -1, -1, -1]),
            creative_powers: Default::default(),
            shimmered: Vec::new(),
            ..Default::default()
        };
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world(&mut a, &w, &side).unwrap();
        write_world(&mut b, &w, &side).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn the_five_surface_bg_styles_round_trip() {
        // `SaveWorldFlags` writes `WorldGen.corruptBG`/`jungleBG`/`hallowBG`/
        // `crimsonBG` at `WorldFile.cs:1336-1340` and `mushroomBG` at `:1392`;
        // `LoadWorldFlags` reads them back at `WorldFile.cs:2160-2167`
        // (`setBG` slots 0..7), `:2313` (slot 8), `:2321` (slot 9) and
        // `:2329-2331` (slots 10..12).
        let mut w = World::new("Test".into(), 32, 32);
        w.corrupt_bg_style = 3;
        w.jungle_bg_style = 4;
        w.hallow_bg_style = 5;
        w.crimson_bg_style = 6;
        w.mushroom_bg_style = 2;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.corrupt_bg_style, 3);
        assert_eq!(back.jungle_bg_style, 4);
        assert_eq!(back.hallow_bg_style, 5);
        assert_eq!(back.crimson_bg_style, 6);
        assert_eq!(back.mushroom_bg_style, 2);
        // The style bytes resolve to the `setBG` texture-id rows.
        assert_eq!(
            crate::world::surface_bg_texture_ids(1, 3),
            Some([225, 226, 227])
        );
        assert_eq!(
            crate::world::surface_bg_texture_ids(8, 2),
            Some([234, 235, 236])
        );
    }

    #[test]
    fn w4_g70_the_forest_set_block_round_trips_in_v18() {
        // `Main.treeX[0..3]` + `WorldGen.treeBG1..4` ride the vanilla flags
        // block (`WorldFile.cs:1270-1272` / `:1335`, `:1394-1396`); the
        // port's v18 UNION head carries the same values at the A3 offsets
        // [0..16] (research/218 §1-FULL.2).
        let mut w = World::new("Test".into(), 64, 48);
        w.tree_x = [17, 33, 49];
        w.forest_bg_styles = [1, 11, 12, 13];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.tree_x, [17, 33, 49]);
        assert_eq!(back.forest_bg_styles, [1, 11, 12, 13]);
        // The styles resolve through `SetForestBGSet`.
        assert_eq!(back.forest_bg(0), ([7, 8], [50, 51, 52]));
        assert_eq!(back.forest_bg(3), ([7, -1], [343, 342, 341]));
        // A pre-v18 file (the 115-byte UNION head truncated, the version
        // patched) keeps the `WorldGen.Reset` defaults (`World::new`):
        // dividers at maxTilesX, all four styles 0.
        let mut v17 = buf.clone();
        v17.truncate(
            v17.len()
                - v18_tail_len(&v17)
                - V22_FLAGS_LEN
                - EMPTY_ANGLER_TRAILER
                - EMPTY_CREATIVE_TRAILER
                - EMPTY_CLAIMABLE_TRAILER
                - v23_tail_len(&v17)
                - 8
                - 115,
        );
        downgrade(&mut v17, 17);
        let (back, _) = parse(&v17).unwrap();
        assert_eq!(back.tree_x, [64, 64, 64]);
        assert_eq!(back.forest_bg_styles, [0; 4]);
    }

    #[test]
    fn w4_g71_snow_desert_ocean_styles_round_trip_in_v18() {
        // The v18 UNION head's surface bytes (`setBG` slots 3/6/7 at the A3
        // offsets [47..50]): the bytes survive the save and resolve through
        // the new style tables.
        let mut w = World::new("Test".into(), 32, 32);
        w.snow_bg_style = 7;
        w.desert_bg_style = 52;
        w.ocean_bg_style = 5;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.snow_bg_style, 7);
        assert_eq!(back.desert_bg_style, 52);
        assert_eq!(back.ocean_bg_style, 5);
        assert_eq!(back.snow_bg(), [267, 266, 268]);
        assert_eq!(back.desert_bg_set()[3], [314, 312, -1]);
        assert_eq!(back.ocean_bg(), 283);
        // A pre-v18 file (the 115-byte head truncated, version patched
        // down) keeps the slot-0 defaults.
        let mut old = Vec::new();
        let w0 = World::new("Test".into(), 32, 32);
        write_world(&mut old, &w0, &WorldSide::default()).unwrap();
        old.truncate(
            old.len()
                - v18_tail_len(&old)
                - V22_FLAGS_LEN
                - EMPTY_ANGLER_TRAILER
                - EMPTY_CREATIVE_TRAILER
                - EMPTY_CLAIMABLE_TRAILER
                - v23_tail_len(&old)
                - 8
                - 115,
        );
        downgrade(&mut old, 17);
        let (back17, _) = parse(&old).unwrap();
        assert_eq!(
            (back17.snow_bg_style, back17.desert_bg_style, back17.ocean_bg_style),
            (0, 0, 0)
        );
    }
    // ---- W4-d109: the v18 framing-variants block (the save half of S1-A-3) ----

    /// B03: v24 dropped the dense variants block (the C# resets and re-rolls
    /// the runtime bits, `SaveWorldTiles` `WorldFile.cs:1450-1629`), so a
    /// current file loads `variants_from_save == false`. The v18..v23 reader
    /// still restores the block; the downgrade seam's v23 re-encode exercises
    /// that path, including both 2-bit fields (a wall variant of 3).
    #[test]
    fn w4_d109_the_framing_variants_round_trip_in_v18() {
        let mut w = World::new("Test".into(), 16, 12);
        for y in 0..12 {
            for x in 0..16 {
                let i = w.index(x, y);
                w.set_frame_number(i, ((x + y) % 3) as u8);
                w.set_wall_frame_number(i, ((x * 2 + y) % 4) as u8); // reaches 3
            }
        }
        // The current file does not carry the block: the framing pass re-rolls.
        let mut current = Vec::new();
        write_world(&mut current, &w, &WorldSide::default()).unwrap();
        assert_eq!(
            &current[8..12],
            VERSION.to_le_bytes(),
            "the writer emits the current version"
        );
        let (fresh, _) = parse(&current).unwrap();
        assert!(!fresh.variants_from_save, "v24 re-rolls the runtime bits");
        assert!(fresh.variants.iter().all(|&v| v == 0), "the World::new zeros");
        // The v18..v23 layout still round-trips the dense block.
        let mut legacy = Vec::new();
        write_world_at(&mut legacy, &w, &WorldSide::default(), 23).unwrap();
        assert_eq!(&legacy[8..12], 23u32.to_le_bytes());
        let (back, _) = parse(&legacy).unwrap();
        assert!(back.variants_from_save, "a v23 load arms the reuse seam");
        assert_eq!(back.variants, w.variants, "the packed bits round-trip");
        for y in 0..12 {
            for x in 0..16 {
                let i = back.index(x, y);
                assert_eq!(back.frame_number(i), w.frame_number(i));
                assert_eq!(back.wall_frame_number(i), w.wall_frame_number(i));
            }
        }
        // The block is dense width*height and rides just ahead of the
        // claimable/creative/angler/v22 trailers (empty counts / false flags
        // here).
        assert_eq!(v18_tail_len(&legacy), 16 * 12);
        let after_variants = legacy.len()
            - EMPTY_CLAIMABLE_TRAILER
            - EMPTY_CREATIVE_TRAILER
            - EMPTY_ANGLER_TRAILER
            - v23_tail_len(&legacy)
            - V22_FLAGS_LEN;
        assert_eq!(
            &legacy[after_variants - 16 * 12..after_variants],
            w.variants.as_slice()
        );
    }

    /// A pre-v18 file (the v18 block truncated, the version patched to 17) loads
    /// with the `World::new` zero variants and `variants_from_save` false — the
    /// C#'s own reset semantics (the runtime bits are not in the `.wld`, so they
    /// reset and re-roll). The older tails still load.
    #[test]
    fn w4_d109_a_pre_v18_file_resets_the_variants() {
        let mut w = World::new("Test".into(), 16, 12);
        for i in 0..w.tiles.len() {
            w.set_frame_number(i, 2);
            w.set_wall_frame_number(i, 3);
        }
        w.downed_fishron = true;
        let mut buf = Vec::new();
        // Build a genuine v23 buffer: it carries the dense v18 variants block
        // (a v24 buffer does not, so `v18_tail_len` would be 0 and the
        // truncation a no-op — a15-tw04-7). The old reader re-rolls the bits.
        write_world_at(&mut buf, &w, &WorldSide::default(), 23).unwrap();
        let v18 = v18_tail_len(&buf);
        assert!(v18 > 0, "a v23 file carries the dense variants block");
        // `downgrade(17)` peels the v23 tail and the v22 header/tail and
        // patches the version, but leaves every v18+ section in the stream.
        // Cut them so the buffer genuinely ends at the v17 fishron byte (the
        // w4_g70/w4_g71 arithmetic, applied after the downgrade has already
        // removed the v22/v23 tails): the 115-byte v18 head, the 8-byte
        // dungeon pair, the dense variants block and the claimable / creative
        // / angler trailers. The old code cut only `v18`, slicing into the
        // variants block and leaving the v18 head/dungeon in the fixture.
        downgrade(&mut buf, 17);
        buf.truncate(
            buf.len()
                - (v18
                    + EMPTY_ANGLER_TRAILER
                    + EMPTY_CREATIVE_TRAILER
                    + EMPTY_CLAIMABLE_TRAILER
                    + 8
                    + 115),
        );
        let (back, _) = parse(&buf).unwrap();
        assert!(!back.variants_from_save, "a pre-v18 file re-rolls");
        assert!(back.variants.iter().all(|&v| v == 0), "the zeros of World::new");
        assert!(back.downed_fishron, "the v17 flag still loads");
    }

    /// A v18 payload cut mid-variants-block is a structural error (the dense
    /// block is self-delimiting by `width*height`), not a silent default.
    #[test]
    fn w4_d109_a_truncated_variants_block_bails() {
        let mut w = World::new("Test".into(), 16, 12);
        for i in 0..w.tiles.len() {
            w.set_frame_number(i, 1);
        }
        let mut buf = Vec::new();
        // Use the v23 layout: the current v24 stream has no variants block.
        write_world_at(&mut buf, &w, &WorldSide::default(), 23).unwrap();
        // The dense block is followed by the claimable/creative/angler/v22
        // trailers; cut past all of them and 5 bytes into the variants.
        buf.truncate(
            buf.len()
                - (EMPTY_CLAIMABLE_TRAILER
                    + EMPTY_CREATIVE_TRAILER
                    + EMPTY_ANGLER_TRAILER
                    + v23_tail_len(&buf)
                    + V22_FLAGS_LEN
                    + 5),
        ); // inside the dense variants block
        assert!(parse(&buf).is_err());
    }

    /// The same world written twice is byte-equal — the variants block is a
    /// dense row-major array, so no iteration order can leak into the stream.
    /// Written at v23: the v24+ layout drops the block (C# `SaveWorldTiles`
    /// never persists the runtime framing bits), so a current-version buffer
    /// would not carry it.
    #[test]
    fn w4_d109_the_variants_block_is_deterministic() {
        let mut w = World::new("Test".into(), 16, 12);
        for i in 0..w.tiles.len() {
            w.set_frame_number(i, (i % 3) as u8);
            w.set_wall_frame_number(i, (i % 4) as u8);
        }
        let mut a = Vec::new();
        let mut b = Vec::new();
        write_world_at(&mut a, &w, &WorldSide::default(), 23).unwrap();
        write_world_at(&mut b, &w, &WorldSide::default(), 23).unwrap();
        assert_eq!(v18_tail_len(&a), 16 * 12, "the v23 file carries the block");
        assert_eq!(a, b);
    }

    // --- `Main.GetPlayerPathFromName`'s duplicate-name walk (`Main.cs:5080-5105`)

    /// A scratch Players dir for the suffix-walk tests. Unique per call (the
    /// test binary's pid + a counter), so the parallel tests cannot collide.
    fn player_path_scratch(tag: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tr_save_player_path_{}_{:?}_{tag}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(dir: &Path, file: &str) {
        std::fs::write(dir.join(file), b"character bytes").unwrap();
    }

    fn file_name(path: &Path) -> String {
        path.file_name().unwrap().to_string_lossy().into_owned()
    }

    /// The first character keeps the bare name, and the sanitizer rules are
    /// unchanged (`:5082-5089`: `.`/`*` → `_`, the invalid set → `-`,
    /// spaces → `_`).
    #[test]
    fn get_player_path_keeps_a_free_name_unchanged() {
        let dir = player_path_scratch("free");
        assert_eq!(player_path_in_dir(&dir, "Zealot"), dir.join("Zealot.plr"));
        assert_eq!(
            player_path_in_dir(&dir, "Zealot.v1"),
            dir.join("Zealot_v1.plr")
        );
        assert_eq!(player_path_in_dir(&dir, "a*b/c:d"), dir.join("a_b-c-d.plr"));
        assert_eq!(player_path_in_dir(&dir, "Big Guy"), dir.join("Big_Guy.plr"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The player-path half of the documented **Windows-only** device-name
    /// deviation (ANALYSIS "World path naming"), applied uniformly with the
    /// world path: the C# `GetPlayerPathFromName` guard (`Main.cs:5091-5094`)
    /// is equally dead for an absolute `<PlayerPath>\<name>.plr`, so vanilla
    /// would use `CON.plr`; the port appends `_` to keep the console device
    /// untouched. Deviation contract, not C# parity (c28794).
    #[cfg(windows)]
    #[test]
    fn get_player_path_escapes_reserved_device_names() {
        let dir = player_path_scratch("player-device");
        for (name, expected) in [
            ("CON", "CON_.plr"),
            ("nul", "nul_.plr"),
            ("AUX", "AUX_.plr"),
            ("PRN", "PRN_.plr"),
            ("COM1", "COM1_.plr"),
            ("lpt9", "lpt9_.plr"),
            ("COM0", "COM0.plr"),
            ("Console", "Console.plr"),
        ] {
            assert_eq!(file_name(&player_path_in_dir(&dir, name)), expected, "{name}");
        }
        touch(&dir, "CON_.plr");
        assert_eq!(file_name(&player_path_in_dir(&dir, "CON")), "CON_2.plr");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Unix/Mono C# parity: there are no `\\.\` device paths, so the
    /// reserved Windows stems keep the verbatim vanilla file name (`CON.plr`,
    /// not the Windows-only `CON_.plr` safety deviation; c28707/c28794).
    #[cfg(not(windows))]
    #[test]
    fn get_player_path_keeps_reserved_device_names_verbatim_on_unix() {
        let dir = player_path_scratch("player-device-unix");
        for name in ["CON", "nul", "AUX", "PRN", "COM1", "lpt9", "COM0", "Console"] {
            assert_eq!(
                file_name(&player_path_in_dir(&dir, name)),
                format!("{name}.plr"),
                "{name}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn os_args(args: &[&str]) -> Vec<std::ffi::OsString> {
        args.iter()
            .map(|s| std::ffi::OsString::from(*s))
            .collect()
    }

    /// c3119 — `-savedirectory` parsing mirrors `Utils.ParseArguements`
    /// (`Utils.cs:178-214`) + `Program.cs:188`: lower-cased keys, values
    /// joined from every following non-key token with a single space, no `=`
    /// key/value form, a `-flag` never taken as the value, and a key with no
    /// value mapping to "" (`ContainsKey` is still true).
    #[test]
    fn savedirectory_follows_parse_arguements() {
        assert_eq!(
            savedirectory_from_args(os_args(&["-savedirectory", "C:\\games"])),
            Some(PathBuf::from("C:\\games"))
        );
        // `Utils.cs:193`,`:210` lower-case the key.
        assert_eq!(
            savedirectory_from_args(os_args(&["-SaveDirectory", "D:\\Worlds"])),
            Some(PathBuf::from("D:\\Worlds"))
        );
        // `Utils.cs:199-206`: every non-key token is appended with a space,
        // so an unquoted path with spaces survives.
        assert_eq!(
            savedirectory_from_args(os_args(&[
                "-savedirectory",
                "C:\\My",
                "Games",
                "Terraria"
            ])),
            Some(PathBuf::from("C:\\My Games Terraria"))
        );
        // No `=` form in the C#: the whole token is just a different key.
        assert_eq!(
            savedirectory_from_args(os_args(&["-savedirectory=C:\\x"])),
            None
        );
        assert_eq!(
            savedirectory_from_args(os_args(&[
                "-savedirectory=C:\\x",
                "-savedirectory",
                "C:\\y"
            ])),
            Some(PathBuf::from("C:\\y"))
        );
        // A following `-flag` opens the next key instead of becoming the
        // value; `Program.cs:188` still sees the key with `""`.
        assert_eq!(
            savedirectory_from_args(os_args(&["-savedirectory", "-console"])),
            Some(PathBuf::new())
        );
        // Empty argv entries are skipped (`Utils.cs:185-188`).
        assert_eq!(
            savedirectory_from_args(os_args(&["", "-savedirectory", "", "C:\\x"])),
            Some(PathBuf::from("C:\\x"))
        );
        assert_eq!(
            savedirectory_from_args(os_args(&["-console", "-savedirectory", "E:\\w"])),
            Some(PathBuf::from("E:\\w"))
        );
        // Duplicate keys throw in the C# `Dictionary.Add`; the port keeps
        // the first (documented on `savedirectory_override`, `docs/ANALYSIS.md`).
        assert_eq!(
            savedirectory_from_args(os_args(&["-savedirectory", "A", "-savedirectory", "B"])),
            Some(PathBuf::from("A"))
        );
    }

    /// A taken name walks `2, 3, 4, …` (`:5097-5102`): the second character
    /// becomes `Zealot2.plr`, the third `Zealot3.plr`, rather than overwriting.
    #[test]
    fn get_player_path_suffixes_duplicates_in_order() {
        let dir = player_path_scratch("suffix-order");
        assert_eq!(file_name(&player_path_in_dir(&dir, "Zealot")), "Zealot.plr");
        touch(&dir, "Zealot.plr");
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "Zealot")),
            "Zealot2.plr"
        );
        touch(&dir, "Zealot2.plr");
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "Zealot")),
            "Zealot3.plr"
        );
        touch(&dir, "Zealot3.plr");
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "Zealot")),
            "Zealot4.plr"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The `while` stops at the FIRST free number, so a gap is reused
    /// (`:5097-5101`): `Zealot.plr` + `Zealot3.plr` resolve to `Zealot2.plr`.
    #[test]
    fn get_player_path_reuses_the_first_number_gap() {
        let dir = player_path_scratch("suffix-gap");
        touch(&dir, "Zealot.plr");
        touch(&dir, "Zealot3.plr");
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "Zealot")),
            "Zealot2.plr"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The number is appended to the whole sanitized stem with no separator
    /// (`text += num`, `:5102`), so the empty-ish names still walk: `""` →
    /// `.plr` → `2.plr` → `3.plr`, and a dotted name keeps the concatenation
    /// order (`Zealot_v1` → `Zealot_v12`).
    #[test]
    fn get_player_path_suffixes_the_empty_and_dotted_stem_tails() {
        let dir = player_path_scratch("suffix-empty");
        assert_eq!(player_path_in_dir(&dir, ""), dir.join(".plr"));
        assert_eq!(player_path_in_dir(&dir, "  "), dir.join("__.plr"));
        touch(&dir, ".plr");
        assert_eq!(file_name(&player_path_in_dir(&dir, "")), "2.plr");
        touch(&dir, "2.plr");
        assert_eq!(file_name(&player_path_in_dir(&dir, "")), "3.plr");
        // `text += num` rides the last character, not a new segment.
        touch(&dir, "Zealot_v1.plr");
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "Zealot.v1")),
            "Zealot_v12.plr"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `FileUtilities.Exists` is `File.Exists`: on Windows the duplicate
    /// check is case-insensitive, so `Zealot.plr` also claims `zealot`.
    #[cfg(windows)]
    #[test]
    fn get_player_path_duplicate_check_follows_the_os_case_rules() {
        let dir = player_path_scratch("suffix-case");
        touch(&dir, "Zealot.plr");
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "zealot")),
            "zealot2.plr"
        );
        assert_eq!(
            file_name(&player_path_in_dir(&dir, "ZEALOT")),
            "ZEALOT2.plr"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // --- K5-2 / D1-1: `Main.GetWorldPathFromName` (`Main.cs:5107-5131`) ------

    /// The world-name sanitizer: invalid filename chars → `-`, spaces → `_`,
    /// then `.` → `_` and `*` → `_` (`Main.cs:5111-5116`). The invalid set is
    /// the platform's `Path.GetInvalidFileNameChars()` (`world_file_stem`):
    /// Windows includes `*` and `:`, so they take the `-` arm (the C#
    /// `Replace("*","_")` is dead there); Unix/Mono only has `\0` and `/`, so
    /// `:`/`*` survive the loop and `*` becomes `_` in the final replace
    /// (c28793).
    #[test]
    fn get_world_path_sanitizes_illegal_characters() {
        let dir = player_path_scratch("world-sanitize");
        assert_eq!(world_path_in_dir(&dir, "My World"), dir.join("My_World.trwld"));
        // A dot is a legal filename char, then the C# `Replace` runs.
        assert_eq!(world_path_in_dir(&dir, "A.B"), dir.join("A_B.trwld"));
        #[cfg(windows)]
        {
            assert_eq!(world_path_in_dir(&dir, "A:B*C. D"), dir.join("A-B-C__D.trwld"));
            assert_eq!(world_path_in_dir(&dir, "a*b/c:d"), dir.join("a-b-c-d.trwld"));
            // A name made entirely of illegal characters still yields a path.
            assert_eq!(world_path_in_dir(&dir, "::"), dir.join("--.trwld"));
        }
        #[cfg(not(windows))]
        {
            // Unix `Path.GetInvalidFileNameChars()` is only `\0` and `/`:
            // `:`/`*` survive the loop and `*` becomes `_` in `Replace("*","_")`.
            assert_eq!(world_path_in_dir(&dir, "A:B*C. D"), dir.join("A:B_C__D.trwld"));
            assert_eq!(world_path_in_dir(&dir, "a*b/c:d"), dir.join("a_b-c:d.trwld"));
            assert_eq!(world_path_in_dir(&dir, "::"), dir.join("::.trwld"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Windows reserved-device safety deviation (the port's documented,
    /// Windows-only departure from `Main.GetWorldPathFromName`,
    /// `Main.cs:5107-5132`): the C# `\\.\` guard (`:5118-5121`) never fires
    /// for an absolute `<WorldPath>\<stem>.wld` (only a bare `CON`/`NUL`
    /// becomes `\\.\`), so 1.4.6.2 itself would return `CON.wld`. The port
    /// instead appends `_` via [`is_reserved_device_name`] so a reserved stem
    /// is not the console device on Windows; the same rule is applied to
    /// player stems (`player_path_in_dir`). Case-insensitive; `CON.txt`
    /// already lost its dot. Deviation contract, not C# parity (c28794).
    #[cfg(windows)]
    #[test]
    fn get_world_path_escapes_reserved_device_names() {
        let dir = player_path_scratch("world-device");
        for (name, expected) in [
            ("CON", "CON_.trwld"),
            ("nul", "nul_.trwld"),
            ("AUX", "AUX_.trwld"),
            ("PRN", "PRN_.trwld"),
            ("COM1", "COM1_.trwld"),
            ("lpt9", "lpt9_.trwld"),
            // Not reserved: COM0, COM10, Console, a non-device suffix.
            ("COM0", "COM0.trwld"),
            ("COM10", "COM10.trwld"),
            ("Console", "Console.trwld"),
        ] {
            assert_eq!(file_name(&world_path_in_dir(&dir, name)), expected, "{name}");
        }
        // The suffix walk still applies after the guard.
        touch(&dir, "CON_.trwld");
        assert_eq!(file_name(&world_path_in_dir(&dir, "CON")), "CON_2.trwld");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Unix/Mono C# parity: no `\\.\` device guard fires, so a reserved
    /// Windows stem keeps the verbatim vanilla file name (`CON.trwld`, not the
    /// Windows-only `CON_.trwld` safety deviation; c28707/c28794).
    #[cfg(not(windows))]
    #[test]
    fn get_world_path_keeps_reserved_device_names_verbatim_on_unix() {
        let dir = player_path_scratch("world-device-unix");
        for name in ["CON", "nul", "AUX", "PRN", "COM1", "lpt9", "COM0", "COM10", "Console"] {
            assert_eq!(
                file_name(&world_path_in_dir(&dir, name)),
                format!("{name}.trwld"),
                "{name}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A taken world name walks `2, 3, 4, …` (`:5122-5130`): the second world
    /// becomes `Name2.trwld`, never overwriting the first (K5-2 data loss).
    /// The walk reuses the first gap, exactly like the player path.
    #[test]
    fn get_world_path_suffixes_duplicate_names() {
        let dir = player_path_scratch("world-suffix");
        assert_eq!(file_name(&world_path_in_dir(&dir, "Same")), "Same.trwld");
        touch(&dir, "Same.trwld");
        assert_eq!(file_name(&world_path_in_dir(&dir, "Same")), "Same2.trwld");
        touch(&dir, "Same2.trwld");
        assert_eq!(file_name(&world_path_in_dir(&dir, "Same")), "Same3.trwld");
        touch(&dir, "Same3.trwld");
        assert_eq!(file_name(&world_path_in_dir(&dir, "Same")), "Same4.trwld");
        // The first free number wins.
        let gap = player_path_scratch("world-suffix-gap");
        touch(&gap, "Same.trwld");
        touch(&gap, "Same3.trwld");
        assert_eq!(file_name(&world_path_in_dir(&gap, "Same")), "Same2.trwld");
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&gap).unwrap();
    }

    /// K5-1: `World.game_mode` rides the v19 header. Expert/Master/Journey
    /// survive a save→load, and a pre-v19 payload (the field absent) loads as
    /// Classic 0 — the old hard-code's behaviour.
    #[test]
    fn trwld_game_mode_round_trips_and_old_files_are_classic() {
        let mut w = World::new("Diff".into(), 32, 32);
        for mode in [1i32, 2, 3] {
            w.game_mode = mode;
            let mut buf = Vec::new();
            write_world(&mut buf, &w, &WorldSide::default()).unwrap();
            let (back, _) = parse(&buf).unwrap();
            assert_eq!(back.game_mode, mode, "mode {mode} survives");
        }
        // A pre-v19 file: the writer's stream with the GameMode field removed
        // from the header and the version patched to 18.
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        downgrade(&mut buf, 18);
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.game_mode, 0, "a v18 file loads Classic (K5-1)");
        assert_eq!(back.name, "Diff", "the rest of the header still parses");
    }

    /// W5 worldselect: v23 duplicates `CreationTime`/`LastPlayed` into the
    /// fixed prefix (`WorldFile.cs:1267-1268`), so the world-select listing
    /// reads them from the 8 KiB header without the tile body. A pre-v23
    /// payload keeps the 0 sentinels (the C# fs fallback: `File.GetCreationTime`
    /// local at `WorldFile.cs:307-314`, `File.GetLastWriteTimeUtc` UTC at
    /// `:319-326`).
    #[test]
    fn w5_the_v23_prefix_carries_the_listing_dates() {
        let created = 0x48DF_4506_E391_C000u64 as i64; // 2026-11-18T00:00:00Z
        let played = created + 10_000_000; // +1 s of ticks
        let mut w = World::new("Dated".into(), 32, 32);
        w.creation_time = created;
        w.last_played = played;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let h = crate::binio::read_trwld_header(&buf, VERSION);
        assert!(h.valid);
        assert_eq!(h.creation_time, created);
        assert_eq!(h.last_played, played);
        // The full parse still reads the v18 identity block at its old offset.
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.creation_time, created);
        assert_eq!(back.last_played, played);
        // Downgrading below v23 restores the pre-v23 prefix shape.
        let mut old = buf.clone();
        downgrade(&mut old, 22);
        let h = crate::binio::read_trwld_header(&old, VERSION);
        assert!(h.valid);
        assert_eq!((h.creation_time, h.last_played), (0, 0));
        let (back, _) = parse(&old).unwrap();
        assert_eq!(back.creation_time, created, "the v18 copy still parses");
        assert_eq!(back.last_played, played);
    }

    /// f2 L1-6 — the `.trwld` v20 per-world Journey powers. The side section
    /// carries the same `(registration id, derived value)` records the `.wld`
    /// section 11 holds; a pre-v20 file loads the empty bag (the state owner's
    /// `CreativePowers::new` defaults).
    #[test]
    fn f2_l1_6_the_per_world_creative_powers_round_trip_in_v20() {
        use crate::wld::sections::creative_powers::{WldCreativePowers, WldCreativeValue};
        let records = vec![
            (0, WldCreativeValue::Bool(true)),   // FreezeTime
            (8, WldCreativeValue::F32(12.0)),    // ModifyTimeRate
            (9, WldCreativeValue::Bool(true)),   // FreezeRain
            (10, WldCreativeValue::Bool(false)), // FreezeWind
            (12, WldCreativeValue::F32(1.5)),    // Difficulty
            (13, WldCreativeValue::Bool(true)),  // StopBiomeSpread
        ];
        let w = World::new("Journey".into(), 32, 32);
        let side = WorldSide {
            creative_powers: WldCreativePowers {
                records: records.clone(),
            },
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (_, back) = parse(&buf).unwrap();
        assert_eq!(back.creative_powers.records, records, "v20 round trip");
        // A pre-v20 file: keep the v19 `GameMode` header field (only the v20
        // tail is what a 19 reader must not read), patch the version, and the
        // reader stops before the tail and keeps the empty default.
        downgrade_trwld_header(&mut buf, 19);
        let (_, old) = parse(&buf).unwrap();
        assert!(
            old.creative_powers.records.is_empty(),
            "a v19 file loads no per-world powers"
        );
    }

    /// D5-1 — the `.trwld` v21 Angler section: `Main.anglerWhoFinishedToday`
    /// (the C#'s count + name list, `WorldFile.cs:1346-1350`) survives a
    /// reload of a port-native world; the two trailing booleans stay in the
    /// layout but are discarded on load (A09-0216: C# `ResetTemps` clears
    /// `anglerQuestFinished` and `WorldGen.cs:6779-6782` re-derives it). A
    /// pre-v21 file loads the empty/false set (and `App::new`'s
    /// `WorldGen.cs:6779-6782` derive still runs on whatever list the file
    /// carries).
    #[test]
    fn d5_1_the_angler_daily_state_round_trips_in_v21() {
        let mut w = World::new("Angler".into(), 32, 32);
        w.angler_who_finished_today = vec!["Belsin".into(), "Steeve — ünïcode".into()];
        w.angler_quest_finished = true;
        w.angler_quest_turned_in = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(
            back.angler_who_finished_today, w.angler_who_finished_today,
            "v21 carries the name list in order"
        );
        // A09-0216: the two booleans are layout-only (C# `WorldFile.ResetTemps`
        // clears `anglerQuestFinished` before load and `WorldGen.cs:6779-6782`
        // re-derives it from the list + player name), so `parse` discards them.
        assert!(
            !back.angler_quest_finished,
            "the finished flag is not restored as authoritative"
        );
        assert!(
            !back.angler_quest_turned_in,
            "the SP hand-in bool is not restored as authoritative"
        );
        // A pre-v21 file (only the section version-gated off, the GameMode
        // header untouched) loads the `World::new` empty/false defaults.
        downgrade_trwld_header(&mut buf, 20);
        let (old, _) = parse(&buf).unwrap();
        assert!(old.angler_who_finished_today.is_empty());
        assert!(!old.angler_quest_finished);
        assert!(!old.angler_quest_turned_in);
    }

    /// T21-2 — the `.trwld` v22 saved/unlocked seller booleans
    /// (`WorldFile.cs:1311,1353-1355,1390,1416-1423`): the five `saved*`
    /// rescue flags and the eight `unlocked*Spawn` seller unlocks survive a
    /// reload of a port-native world.
    #[test]
    fn t21_2_the_saved_and_unlocked_seller_flags_round_trip_in_v22() {
        let mut w = World::new("Saves".into(), 32, 32);
        w.saved_wizard = true;
        w.saved_stylist = true;
        w.saved_tax_collector = true;
        w.saved_golfer = true;
        w.saved_bartender = true;
        w.unlocked_merchant_spawn = true;
        w.unlocked_demolitionist_spawn = true;
        w.unlocked_party_girl = true;
        w.unlocked_dye_trader_spawn = true;
        w.unlocked_truffle_spawn = true;
        w.unlocked_arms_dealer_spawn = true;
        w.unlocked_nurse_spawn = true;
        w.unlocked_princess = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert!(back.saved_wizard, "savedWizard :1311");
        assert!(back.saved_stylist, "savedStylist :1353");
        assert!(back.saved_tax_collector, "savedTaxCollector :1354");
        assert!(back.saved_golfer, "savedGolfer :1355");
        assert!(back.saved_bartender, "savedBartender :1390");
        assert!(back.unlocked_merchant_spawn, "unlockedMerchantSpawn :1416");
        assert!(
            back.unlocked_demolitionist_spawn,
            "unlockedDemolitionistSpawn :1417"
        );
        assert!(back.unlocked_party_girl, "unlockedPartyGirlSpawn :1418");
        assert!(back.unlocked_dye_trader_spawn, "unlockedDyeTraderSpawn :1419");
        assert!(back.unlocked_truffle_spawn, "unlockedTruffleSpawn :1420");
        assert!(back.unlocked_arms_dealer_spawn, "unlockedArmsDealerSpawn :1421");
        assert!(back.unlocked_nurse_spawn, "unlockedNurseSpawn :1422");
        assert!(back.unlocked_princess, "unlockedPrincessSpawn :1423");
    }

    /// T21-2 back-compat: an already-written v21 file ends at the Angler
    /// trailer and has no v22 fixed-header block. Downgrading the current
    /// (v22) payload must strip BOTH v22 additions — the 5-byte listing
    /// header (`write_world`'s seeds+hardmode/evil/Moon-Lord) and the 13-byte
    /// seller-flags tail — then the v21 reader must parse it: the new section
    /// is never requested for `version < 22`.
    #[test]
    fn t21_2_a_written_v21_file_still_parses_without_the_v22_tail() {
        let mut w = World::new("Backcompat".into(), 32, 32);
        w.saved_wizard = true; // the current writer sets the v22 bit...
        w.angler_who_finished_today = vec!["Baelin".into()];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        // ...but the v21-shaped file carries neither the header block nor the
        // tail, and the shared downgrader removes both (and patches 21).
        downgrade_trwld_header(&mut buf, 21);
        let (old, _) = parse(&buf).unwrap();
        assert_eq!(old.angler_who_finished_today, vec!["Baelin".to_string()]);
        // The absent v22 section loads the `World::new` false defaults.
        assert!(!old.saved_wizard);
        assert!(!old.saved_stylist);
        assert!(!old.saved_tax_collector);
        assert!(!old.saved_golfer);
        assert!(!old.saved_bartender);
        assert!(!old.unlocked_merchant_spawn);
        assert!(!old.unlocked_demolitionist_spawn);
        assert!(!old.unlocked_party_girl);
        assert!(!old.unlocked_dye_trader_spawn);
        assert!(!old.unlocked_truffle_spawn);
        assert!(!old.unlocked_arms_dealer_spawn);
        assert!(!old.unlocked_nurse_spawn);
        assert!(!old.unlocked_princess);
    }

    /// T21-3/T21-4 — the `.trwld` v23 world tail: the cloud/wind timer, the
    /// cultist/party/lantern progress, the tree-top variations, the force-season
    /// pair and the manifest string round-trip; a v22-shaped file (the v23
    /// footer peeled) keeps the `World::new` defaults. The v22 header 5 + tail
    /// 13 layout is untouched by the append.
    #[test]
    fn t23_1_the_world_tail_round_trips_in_v23() {
        let mut w = World::new("WorldTail".into(), 32, 32);
        w.cloud_bg_active = -4321;
        w.num_clouds = 77;
        w.wind_speed_target = 0.42;
        w.cultist_delay = 123;
        w.party_manual = true;
        w.party_genuine = true;
        w.party_cooldown = 9;
        w.party_celebrants = vec![3, 7];
        w.lantern_night_cooldown = 4;
        w.lantern_night_genuine = true;
        w.lantern_night_manual = true;
        w.lantern_night_next_night_is_genuine = true;
        w.tree_tops = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
        w.force_halloween_for_today = true;
        w.force_xmas_for_today = true;
        w.manifest_json = "{\"Version\":326,\"GitSHA\":\"abc\"}".into();
        // The remaining v23 fields the same writer emits — the old witness
        // only checked ~16 of the ~40 values (a15-tw04-10).
        w.saved_mech = true;
        w.downed_clown = true;
        w.after_party_of_doom = true;
        w.tree_style = [1, 2, 3, 4];
        w.saved_angler = true;
        w.angler_quest = 7;
        w.fast_forward_to_dawn = true;
        w.fast_forward_to_dusk = true;
        w.downed_martians = true;
        w.downed_ancient_cultist = true;
        w.lunar_apocalypse_is_up = true;
        w.sandstorm_happening = true;
        w.sandstorm_time_left = 4321;
        w.sandstorm_severity = 0.25;
        w.sandstorm_intended_severity = 0.75;
        w.dd2_downed_t1 = true;
        w.dd2_downed_t2 = true;
        w.dd2_downed_t3 = true;
        w.combat_book_was_used = true;
        w.downed_deerclops = true;
        w.meteor_shower_count = 5;
        w.coin_rain = 2;
        w.extra_spawn_points = vec![(10, -20), (33, 44)];
        w.downed_mech_boss_any = true;
        w.set_seed_text("12345");
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        assert_eq!(&buf[8..12], VERSION.to_le_bytes());
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.cloud_bg_active, -4321);
        assert_eq!(back.num_clouds, 77);
        assert!((back.wind_speed_target - 0.42).abs() < f32::EPSILON);
        assert_eq!(back.cultist_delay, 123);
        assert!(back.party_manual && back.party_genuine);
        assert_eq!(back.party_cooldown, 9);
        assert_eq!(back.party_celebrants, vec![3, 7]);
        assert_eq!(back.lantern_night_cooldown, 4);
        assert!(back.lantern_night_genuine);
        assert!(back.lantern_night_manual);
        assert!(back.lantern_night_next_night_is_genuine);
        assert_eq!(back.tree_tops, w.tree_tops);
        assert!(back.force_halloween_for_today && back.force_xmas_for_today);
        assert_eq!(back.manifest_json, w.manifest_json);
        assert!(back.saved_mech && back.downed_clown && back.after_party_of_doom);
        assert_eq!(back.tree_style, [1, 2, 3, 4]);
        assert!(back.saved_angler);
        assert_eq!(back.angler_quest, 7);
        assert!(back.fast_forward_to_dawn && back.fast_forward_to_dusk);
        assert!(back.downed_martians && back.downed_ancient_cultist);
        assert!(back.lunar_apocalypse_is_up);
        assert!(back.sandstorm_happening);
        assert_eq!(back.sandstorm_time_left, 4321);
        assert!((back.sandstorm_severity - 0.25).abs() < f32::EPSILON);
        assert!((back.sandstorm_intended_severity - 0.75).abs() < f32::EPSILON);
        assert!(back.dd2_downed_t1 && back.dd2_downed_t2 && back.dd2_downed_t3);
        assert!(back.combat_book_was_used && back.downed_deerclops);
        assert_eq!(back.meteor_shower_count, 5);
        assert_eq!(back.coin_rain, 2);
        assert_eq!(back.extra_spawn_points, vec![(10, -20), (33, 44)]);
        assert!(back.downed_mech_boss_any);
        assert_eq!(back.seed_text, "12345");

        // A v22-shaped file (the v23 tail peeled, the version patched) loads
        // the World::new defaults for every v23 field.
        downgrade_trwld_header(&mut buf, 22);
        let (old, _) = parse(&buf).unwrap();
        assert_eq!(old.cloud_bg_active, 0);
        assert_eq!(old.num_clouds, 0);
        assert_eq!(old.cultist_delay, 86400); // `CultistRitual.delayStart`
        assert!(old.party_celebrants.is_empty());
        assert_eq!(old.tree_tops, [0; 13]);
        assert!(!old.force_halloween_for_today);
        assert!(!old.force_xmas_for_today);
        assert!(old.manifest_json.is_empty());
    }

    /// c3124/c3127 — the v23 tail's port-native shape: tree-top values are
    /// full `int32`s like `TreeTopsInfo` (`_variations` is `int[13]`, `Load`/
    /// `Save` read/write any int unclamped, `TreeTopsInfo.cs:40-62`), so 300
    /// and -5 round-trip unchanged (c28798-c28806), and a payload with more
    /// than 255 extra spawn points is refused by the writer (port deviation:
    /// C# `ExtraSpawnPointManager.cs:451` casts the length to `byte` with no
    /// range check, so 256 silently wraps to 0 and corrupts the stream).
    #[test]
    fn c3124_c3127_tree_tops_round_trip_and_extra_spawn_points_cap() {
        let mut w = World::new("TreeTops".into(), 16, 12);
        w.tree_tops = [101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let pattern: Vec<u8> = w
            .tree_tops
            .iter()
            .flat_map(|&v| v.to_le_bytes())
            .collect();
        let at = buf
            .windows(pattern.len())
            .position(|b| b == pattern.as_slice())
            .expect("the port-native tree-top block");
        // The C# accepts any int (`TreeTopsInfo.cs:58-62`); the field is
        // `[i32; 13]`, so 300 and -5 come back unchanged.
        buf[at..at + 4].copy_from_slice(&300i32.to_le_bytes());
        buf[at + 4..at + 8].copy_from_slice(&(-5i32).to_le_bytes());
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.tree_tops[0], 300, "C# keeps the full int32");
        assert_eq!(back.tree_tops[1], -5, "negative int32 is preserved");
        assert_eq!(&back.tree_tops[2..], &w.tree_tops[2..]);

        let mut over = World::new("TooMany".into(), 16, 12);
        over.extra_spawn_points = (0..256i16).map(|i| (i, 0i16)).collect::<Vec<_>>();
        let mut out = Vec::new();
        assert!(
            write_world(&mut out, &over, &WorldSide::default()).is_err(),
            "256 extra spawn points refused (C# casts the count to byte and silently wraps to 0)"
        );
    }

    /// c3126 — negative section/tail counts are zero records, like the C#
    /// signed loops (`LoadSigns:2864-2866` short, `LoadNPCs:2922-2923` int
    /// `while (num-- > 0)`, `LoadWorldFlags:2289-2294` int): the old
    /// `u32 as usize` counters looped ~4e9 times / bailed the load.
    #[test]
    fn c3126_negative_counts_load_as_empty() {
        let neg = [0xFFu8; 4];
        let mut r = Reader::new(&neg);
        assert!(read_banners_v8(&mut r).unwrap().is_empty());
        let mut r = Reader::new(&neg);
        assert!(read_bestiary_v9(&mut r).unwrap().is_empty());
        let mut r = Reader::new(&neg);
        assert!(read_npcs_v10(&mut r, VERSION).unwrap().is_empty());
        let mut r = Reader::new(&neg);
        assert!(read_chests_v7(&mut r, VERSION).unwrap().is_empty());
        let mut r = Reader::new(&neg);
        assert!(read_angler_v21(&mut r).unwrap().is_empty());
        let mut r = Reader::new(&neg);
        assert!(read_creative_powers_v20(&mut r).unwrap().records.is_empty());
        let mut r = Reader::new(&neg);
        assert!(read_banner_claimable_v18(&mut r).unwrap().is_empty());

        // The v23 tail's inline party/extra counters (the old bail!s).
        let mut w = World::new("Neg".into(), 16, 12);
        w.party_cooldown = 0x1357_9BDF;
        w.coin_rain = 0x2468_ACE0;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        for marker in [0x1357_9BDFi32, 0x2468_ACE0i32] {
            let pat = marker.to_le_bytes();
            let at = buf
                .windows(pat.len())
                .position(|b| b == pat.as_slice())
                .unwrap_or_else(|| panic!("marker {marker:#x} in the v23 tail"));
            buf[at + 4..at + 8].copy_from_slice(&neg);
        }
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.party_cooldown, 0x1357_9BDF);
        assert!(back.party_celebrants.is_empty());
        assert_eq!(back.coin_rain, 0x2468_ACE0);
        assert!(back.extra_spawn_points.is_empty());
    }

    #[test]
    fn c3121_save_clears_the_read_only_attribute_on_the_target() {
        // `FileUtilities.Write` calls `RemoveReadOnlyAttribute(path)` before
        // `File.Open(path, FileMode.Create)` (`FileUtilities.cs:145-146`);
        // `RemoveReadOnlyAttribute` (`:156-174`) clears `FileAttributes.
        // ReadOnly`. Windows `MoveFileEx` fails with ACCESS_DENIED over a
        // read-only destination, so the port's tmp+rename must clear it too.
        let dir = player_path_scratch("readonly");
        let path = dir.join("world.trwld");
        std::fs::write(&path, b"old bytes").unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&path, perms).unwrap();
        let w = World::new("Test".into(), 32, 32);
        save(&path, &w, &WorldSide::default()).expect("save replaces a read-only target");
        let (back, _) = load(&path).expect("the replaced file parses");
        assert_eq!(back.name, "Test");
        assert!(
            !std::fs::metadata(&path).unwrap().permissions().readonly(),
            "the replaced file is writable again"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn c28724_oversized_seed_text_is_rejected_on_save() {
        // `read_flags_v23` only consumes an appended seed text of <= 1 MiB
        // filling the space before the footer; the writer must reject the same
        // domain instead of emitting a seed that would be silently dropped.
        let mut w = World::new("Test".into(), 32, 32);
        w.set_seed_text("x".repeat((1 << 20) + 1));
        let mut buf = Vec::new();
        let err = write_world(&mut buf, &w, &WorldSide::default()).unwrap_err();
        assert!(
            format!("{err:#}").contains("seed text length"),
            "unexpected error: {err:#}"
        );
    }

    #[test]
    fn v28_side_and_chest_max_items_round_trip() {
        use crate::wld::sections::town_rooms::WldTownRoom;
        // C# `SaveChests:1680-1681` writes the live `chest.maxItems`;
        // `SaveNPCs:1731-1774` writes block A (ShimmeredTownNPCs) and block C
        // (SavesAndLoads); `SaveTownManager:3447-3451` writes the rooms;
        // `SaveBestiary:3458-3462` writes kills + sights + chats.
        let w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: vec![ChestRecord {
                x: 3,
                y: 4,
                name: "Small".into(),
                slots: vec![ChestItem {
                    stack: 5,
                    kind: 9,
                    prefix: 0,
                }],
                max_items: 20,
            }],
            npcs: vec![NpcRecord {
                kind: 17,
                given_name: "Merchant".into(),
                x: 16.0,
                y: 32.0,
                homeless: false,
                home_x: 1,
                home_y: 2,
                variation_index: 0,
                homeless_despawn: true,
                uid: 0,
            }],
            shimmered: vec![17, 18],
            towers: vec![TowerRecord {
                kind: 7,
                x: 100.0,
                y: 200.0,
            }],
            town_rooms: vec![WldTownRoom {
                npc_id: 17,
                x: 1,
                y: 2,
            }],
            bestiary: vec![BestiaryKill {
                credit_id: "BlueSlime".into(),
                kills: 4,
            }],
            bestiary_sights: vec!["GreenSlime".into()],
            bestiary_chats: vec!["Pinky".into()],
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (_, back) = parse(&buf).unwrap();
        assert_eq!(back.chests[0].max_items, 20);
        assert!(back.npcs[0].homeless_despawn);
        assert_eq!(back.shimmered, vec![17, 18]);
        assert_eq!(back.towers, side.towers);
        assert_eq!(back.town_rooms, side.town_rooms);
        assert_eq!(back.bestiary, side.bestiary);
        assert_eq!(back.bestiary_sights, vec!["GreenSlime".to_string()]);
        assert_eq!(back.bestiary_chats, vec!["Pinky".to_string()]);
        // A v27 file keeps the old defaults (maxItems 40, no v28 side block).
        let mut old = Vec::new();
        write_world_at(&mut old, &w, &side, 27).unwrap();
        let (_, old_back) = parse(&old).unwrap();
        assert_eq!(old_back.chests[0].max_items, 40);
        assert!(old_back.shimmered.is_empty());
        assert!(old_back.towers.is_empty());
        assert!(old_back.town_rooms.is_empty());
        assert!(old_back.bestiary_sights.is_empty());
        assert!(old_back.bestiary_chats.is_empty());
    }

    #[test]
    fn a09_0156_trwld_v29_npc_uid_round_trips_and_pre_v29_reads_zero() {
        // A09-0156: v29 persists the stable `Npc.uid` per town-NPC record so
        // the native `party_celebrants` uid list keeps naming the same NPCs
        // after a load; a pre-v29 record reads 0 (the load assigns it in
        // roster order, like the first tick).
        let w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            npcs: vec![NpcRecord {
                kind: 17,
                given_name: "Merchant".into(),
                x: 16.0,
                y: 32.0,
                homeless: false,
                home_x: 1,
                home_y: 2,
                variation_index: 0,
                homeless_despawn: false,
                uid: 42,
            }],
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        assert_eq!(&buf[8..12], VERSION.to_le_bytes());
        let (_, back) = parse(&buf).unwrap();
        assert_eq!(back.npcs[0].uid, 42, "the v29 record keeps its uid");
        let mut old = Vec::new();
        write_world_at(&mut old, &w, &side, 28).unwrap();
        assert_eq!(&old[8..12], 28u32.to_le_bytes());
        let (_, old_back) = parse(&old).unwrap();
        assert_eq!(old_back.npcs[0].uid, 0, "a v28 record has no uid");
        assert_eq!(old_back.npcs[0].given_name, "Merchant");
    }

    /// A09-0214 — v30 appends `Main.noSpidersSeed` (`WorldFile.cs:1446`, read
    /// `:2537`) to the v23 world tail. A pre-v30 `.trwld` has no byte and
    /// re-derives it from the v12 micro-seed mask (`InitializeSecretSeeds`,
    /// `WorldGen.cs:570-572`).
    #[test]
    fn a09_0214_trwld_v30_no_spiders_seed_round_trips() {
        let mut w = World::new("Spiders".into(), 32, 32);
        w.no_spiders_seed = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        assert_eq!(&buf[8..12], VERSION.to_le_bytes());
        let (back, _) = parse(&buf).unwrap();
        assert!(back.no_spiders_seed, "v30 carries Main.noSpidersSeed");

        let mut old = Vec::new();
        write_world_at(&mut old, &w, &WorldSide::default(), 29).unwrap();
        let (old_back, _) = parse(&old).unwrap();
        assert!(
            !old_back.no_spiders_seed,
            "a v29 file has no noSpidersSeed byte"
        );

        let mut w2 = World::new("SpidersMask".into(), 32, 32);
        w2.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::NO_SPIDER_CAVES,
        );
        let mut old2 = Vec::new();
        write_world_at(&mut old2, &w2, &WorldSide::default(), 29).unwrap();
        let (old2_back, _) = parse(&old2).unwrap();
        assert!(
            old2_back.no_spiders_seed,
            "a pre-v30 file mirrors InitializeSecretSeeds over the micro-seed mask"
        );
    }

    /// A09-0215 — `DD2Event.Save` persists only the tiers (`DD2Event.cs:152-
    /// 157`); a load runs `WorldGen.clearWorld` -> `DD2Event.ResetProgressEntirely`
    /// (`WorldGen.cs:7057`, `DD2Event.cs:173-181`), so the live event state in
    /// the frozen v6 block is discarded.
    #[test]
    fn a09_0215_trwld_load_resets_live_dd2_event_state() {
        let mut w = World::new("DD2".into(), 32, 32);
        w.dd2_event_ongoing = true;
        w.dd2_lost = true;
        w.dd2_wave = 4;
        w.dd2_spawn_hold = 60;
        w.dd2_wave_kills = 7.5;
        w.dd2_downed_t1 = true;
        w.dd2_downed_t2 = true;
        w.dd2_downed_t3 = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert!(
            !back.dd2_event_ongoing && !back.dd2_lost,
            "DD2Event.ResetProgressEntirely clears Ongoing/Lost"
        );
        assert_eq!((back.dd2_wave, back.dd2_spawn_hold), (0, 0));
        assert_eq!(back.dd2_wave_kills, 0.0);
        assert!(
            back.dd2_downed_t1 && back.dd2_downed_t2 && back.dd2_downed_t3,
            "the downed tiers persist"
        );
    }

    /// A09-0216 — `WorldFile.ResetTemps` (`WorldFile.cs:629-630`) clears
    /// `anglerQuestFinished` before load and `WorldGen.cs:6779-6782` derives
    /// it from `anglerWhoFinishedToday` + the current player's name; the v21
    /// booleans stay layout-only and are not restored.
    #[test]
    fn a09_0216_trwld_angler_finished_bools_are_not_restored() {
        let mut w = World::new("Angler".into(), 32, 32);
        w.angler_who_finished_today = vec!["A".into()];
        w.angler_quest_finished = true;
        w.angler_quest_turned_in = true;
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        assert_eq!(back.angler_who_finished_today, vec!["A".to_string()]);
        assert!(
            !back.angler_quest_finished,
            "ResetTemps clears anglerQuestFinished; the post-load derive owns it"
        );
        assert!(
            !back.angler_quest_turned_in,
            "the SP hand-in bool is re-derived, not loaded"
        );
    }

    /// A09-0218 — the town and tower lists share `Main.npc`'s 201 slots
    /// (`LoadNPCs:2932`, `:2963`); a `.trwld` with more records is rejected
    /// like the `.wld` codec (`MAX_NPC_SLOTS`).
    #[test]
    fn a09_0218_trwld_npc_and_tower_lists_respect_201_slots() {
        let w = World::new("NpcCap".into(), 32, 32);
        let npc = |i: usize| NpcRecord {
            kind: 17,
            given_name: format!("n{i}"),
            x: 1.0,
            y: 2.0,
            homeless: false,
            home_x: 1,
            home_y: 2,
            variation_index: 0,
            homeless_despawn: false,
            uid: i as u32,
        };
        let tower = |i: usize| TowerRecord {
            kind: 1,
            x: i as f32,
            y: 0.0,
        };
        // Boundary: 201 town NPCs load.
        let side_ok = WorldSide {
            npcs: (0..201).map(npc).collect(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side_ok).unwrap();
        let (_, back) = parse(&buf).unwrap();
        assert_eq!(back.npcs.len(), 201);
        // 202 town NPCs are rejected.
        let side_bad = WorldSide {
            npcs: (0..202).map(npc).collect(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side_bad).unwrap();
        assert!(
            parse(&buf).is_err(),
            "202 town NPCs exceed Main.npc's 201 slots"
        );
        // Towers share the same slot cursor: 1 town + 200 towers loads,
        // 1 town + 201 towers is rejected.
        let side_mix = WorldSide {
            npcs: vec![npc(0)],
            towers: (0..200).map(tower).collect(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side_mix).unwrap();
        let (_, back) = parse(&buf).unwrap();
        assert_eq!(back.npcs.len() + back.towers.len(), 201);
        let side_over = WorldSide {
            npcs: vec![npc(0)],
            towers: (0..201).map(tower).collect(),
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side_over).unwrap();
        assert!(
            parse(&buf).is_err(),
            "town + tower NPCs share the 201 Main.npc slots"
        );
    }

    /// A09-0219 — the native v7/v13 sections must not pass the C# fixed-array
    /// ceilings (`Main.chest` 8000, `Main.sign` 32000) and a repeated weighted
    /// pressure-plate point must be refused (`WorldFile.cs:3443` `.Add` throws).
    #[test]
    fn a09_0219_trwld_native_count_ceilings_and_plate_duplicates() {
        // Chest count past `Main.chest`'s 8000 slots (`Main.cs:1734`).
        let bad_count = 8001u32.to_le_bytes();
        let mut r = Reader::new(&bad_count);
        let err = read_chests_v7(&mut r, VERSION).unwrap_err();
        assert!(format!("{err:#}").contains("bad chest count"), "{err:#}");
        // Sign count past `Main.sign`'s 32000 slots (`Main.cs:1736`).
        let mut w = World::new("Test".into(), 32, 32);
        let i = w.index(3, 7);
        w.tiles[i].kind = 55; // Sign
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.signs = vec![Some(crate::wld::sections::WldSign {
            text: "A09S".into(),
            x: 3,
            y: 7,
        })];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        parse(&buf).expect("baseline sign file loads");
        let at = buf
            .windows(4)
            .position(|b| b == b"A09S")
            .expect("sign text in the v13 section");
        // Layout: u32 count, then per sign u32 text_len + text + x + y.
        let mut bad = buf.clone();
        bad[at - 8..at - 4].copy_from_slice(&32_001u32.to_le_bytes());
        let err = parse(&bad).err().expect("32001 signs must bail");
        assert!(format!("{err:#}").contains("bad sign count"), "{err:#}");

        // A repeated pressure-plate point (`LoadWeightedPressurePlates:3443`).
        let mut w2 = World::new("Test".into(), 32, 32);
        w2.pressure_plates = vec![
            crate::wld::sections::WldPressurePlate { x: 5, y: 6 },
            crate::wld::sections::WldPressurePlate { x: 5, y: 6 },
        ];
        let mut dup = Vec::new();
        write_world(&mut dup, &w2, &WorldSide::default()).unwrap();
        let err = parse(&dup).err().expect("a duplicate plate must bail");
        assert!(
            format!("{err:#}").contains("duplicate pressure plate"),
            "{err:#}"
        );
    }

    /// A09-0220 (corrected by AUDIT-5 C0648) — the v28 `max_items` is a C#
    /// signed `int` (`WorldFile.cs:2771`) and `Chest.Resize`
    /// (`Chest.cs:114-126`) accepts any non-negative size (`Array.Resize`, no
    /// 200 ceiling). The native reader must refuse only negatives; >200 matches
    /// the `.wld` decoder and the writer round-trips.
    #[test]
    fn a09_0220_trwld_chest_max_items_rejects_negative_and_oversized() {
        let chest_bytes = |max_items: i32| {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&1u32.to_le_bytes()); // count
            bytes.extend_from_slice(&3i32.to_le_bytes()); // x
            bytes.extend_from_slice(&4i32.to_le_bytes()); // y
            bytes.extend_from_slice(&0u32.to_le_bytes()); // empty name
            bytes.extend_from_slice(&max_items.to_le_bytes());
            bytes.extend_from_slice(&0u32.to_le_bytes()); // zero slots
            bytes
        };
        for bad in [-1i32, i32::MIN] {
            let bytes = chest_bytes(bad);
            let mut r = Reader::new(&bytes);
            let err = read_chests_v7(&mut r, VERSION).unwrap_err();
            assert!(
                format!("{err:#}").contains("bad chest maxItems"),
                "{bad}: {err:#}"
            );
        }
        // 0 is a valid `Resize(0)`; 201 is past the vanilla default but the C#
        // `Chest.Resize` has no ceiling and the `.wld` decoder accepts it, so
        // the `.trwld` reader must not turn the world into a load failure.
        for ok in [0i32, 40, 200, 201, i32::MAX] {
            let bytes = chest_bytes(ok);
            let mut r = Reader::new(&bytes);
            let chests = read_chests_v7(&mut r, VERSION).unwrap();
            assert_eq!(chests.len(), 1);
            assert_eq!(chests[0].max_items, ok as u32);
        }
    }

    /// AUDIT-5 C0648 — a `.wld` chest with `maxItems = 201` (the vanilla file
    /// writer emits it, `wld/sections/chests.rs:710` accepts it) survives the
    /// `.trwld` save/load round trip instead of failing the whole world.
    #[test]
    fn a5_c0648_chest_max_items_round_trip_accepts_over_200() {
        let w = World::new("Test".into(), 32, 32);
        let side = WorldSide {
            chests: vec![ChestRecord {
                x: 5,
                y: 6,
                name: "Wide".into(),
                slots: vec![
                    ChestItem { stack: 3, kind: 1, prefix: 0 },
                    ChestItem { stack: 0, kind: 0, prefix: 0 },
                    ChestItem { stack: 7, kind: 2, prefix: 0 },
                ],
                max_items: 201,
            }],
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &side).unwrap();
        let (_, back) = parse(&buf).expect("201-slot chest survives .trwld load");
        assert_eq!(back.chests.len(), 1);
        assert_eq!(back.chests[0].max_items, 201);
        assert_eq!(back.chests[0].slots.len(), 3);
    }

    /// A09-0391 — `SaveSigns:1706-1725` walks `Main.sign` in slot order and
    /// `LoadSigns:2862-2885` writes record `i` back into `Main.sign[i]`: the
    /// native writer must not re-sort the signs by `(x, y)`.
    #[test]
    fn a09_0391_trwld_signs_keep_slot_order() {
        use crate::wld::sections::WldSign;
        let mut w = World::new("Test".into(), 32, 32);
        for &(x, y) in &[(9, 4), (3, 7), (20, 20)] {
            let i = w.index(x, y);
            w.tiles[i].kind = 55;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.signs = vec![
            Some(WldSign {
                text: "slot0".into(),
                x: 9,
                y: 4,
            }),
            None, // a dropped record's hole stays at slot 1
            Some(WldSign {
                text: "slot2".into(),
                x: 3,
                y: 7,
            }),
            Some(WldSign {
                text: "slot3".into(),
                x: 20,
                y: 20,
            }),
        ];
        let mut buf = Vec::new();
        write_world(&mut buf, &w, &WorldSide::default()).unwrap();
        let (back, _) = parse(&buf).unwrap();
        // SaveSigns emits only the occupied slots, consecutively (0, 2, 3).
        let texts: Vec<&str> = back.signs.iter().flatten().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["slot0", "slot2", "slot3"], "slot order");
        let coords: Vec<(i32, i32)> = back.signs.iter().flatten().map(|s| (s.x, s.y)).collect();
        assert_eq!(coords, vec![(9, 4), (3, 7), (20, 20)]);
    }

    /// A09-0392 — the pre-v18 crimson recovery must count only active evil
    /// tiles, like `WorldGen.CountTileTypesInWorld` (`WorldGen.cs:88489`); a
    /// cleared tile keeps its stale kind under air.
    #[test]
    fn a09_0392_pre_v18_crimson_recovery_skips_inactive_tiles() {
        let mut w = World::new("Test".into(), 16, 12);
        let active_corrupt = w.index(2, 2);
        w.tiles[active_corrupt].kind = 25; // Ebonstone, active
        w.tiles[active_corrupt].flags |= FLAG_ACTIVE;
        for &(x, y) in &[(4, 4), (5, 5)] {
            let i = w.index(x, y);
            w.tiles[i].kind = 199; // CrimsonGrass kind left on an inactive tile
        }
        let mut buf = Vec::new();
        write_world_at(&mut buf, &w, &WorldSide::default(), 23).unwrap();
        let v18 = v18_tail_len(&buf);
        downgrade(&mut buf, 17);
        buf.truncate(
            buf.len()
                - (v18
                    + EMPTY_ANGLER_TRAILER
                    + EMPTY_CREATIVE_TRAILER
                    + EMPTY_CLAIMABLE_TRAILER
                    + 8
                    + 115),
        );
        let (back, _) = parse(&buf).unwrap();
        assert!(!back.crimson, "inactive stale crimson kinds are not counted");
        assert_eq!(back.tiles[active_corrupt].kind, 25);
        assert!(!back.tiles[w.index(4, 4)].active());
    }

    /// A09-0393 — the v28 shimmered NPC indices (`ShimmeredTownNPCs[idx]`,
    /// `WorldFile.cs:2925`) and town-room npc ids (`TownRoomManager.cs:117`)
    /// index `bool[NPCID.Count]` tables in C#; out-of-range values fail the
    /// load and are refused at parse time like the `.wld` codec.
    #[test]
    fn a09_0393_trwld_v28_out_of_range_indices_bail() {
        use crate::wld::sections::npcs::NPCID_COUNT;
        use crate::wld::sections::town_rooms::WldTownRoom;
        let w = World::new("Test".into(), 32, 32);
        let bad_shimmer = WorldSide {
            shimmered: vec![NPCID_COUNT as i32],
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world_at(&mut buf, &w, &bad_shimmer, 28).unwrap();
        let err = parse(&buf).err().expect("shimmered index >= NPCID_COUNT");
        assert!(
            format!("{err:#}").contains("shimmered NPC index"),
            "{err:#}"
        );
        let bad_room = WorldSide {
            town_rooms: vec![WldTownRoom {
                npc_id: -1,
                x: 1,
                y: 2,
            }],
            ..Default::default()
        };
        let mut buf = Vec::new();
        write_world_at(&mut buf, &w, &bad_room, 28).unwrap();
        let err = parse(&buf).err().expect("room npc id out of range must bail");
        assert!(
            format!("{err:#}").contains("town room npc id"),
            "{err:#}"
        );
    }

    /// C1091 / `LoadChests:2777-2787`: the v7/v28 chest reader caps the slot
    /// count at `max_items` (the `.wld` decoder never exceeds `maxItems`), so
    /// a corrupt/crafted `.trwld` with `slots > max_items` is refused before
    /// reading slot bytes while valid counts still load.
    #[test]
    fn a5_c1091_trwld_chest_slots_bounded_by_max_items() {
        let chest_bytes = |max_items: i32, slots: u32| {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&1u32.to_le_bytes()); // chest count
            bytes.extend_from_slice(&3i32.to_le_bytes()); // x
            bytes.extend_from_slice(&4i32.to_le_bytes()); // y
            bytes.extend_from_slice(&0u32.to_le_bytes()); // empty name
            bytes.extend_from_slice(&max_items.to_le_bytes());
            bytes.extend_from_slice(&slots.to_le_bytes());
            bytes
        };
        for (max_items, slots) in [(40i32, 41u32), (40, u32::MAX), (0, 1), (200, 201)] {
            let bytes = chest_bytes(max_items, slots);
            let mut r = Reader::new(&bytes);
            let err = read_chests_v7(&mut r, VERSION).unwrap_err();
            assert!(
                format!("{err:#}").contains("bad chest slot count"),
                "{max_items}/{slots}: {err:#}"
            );
        }
        // `slots == max_items` still loads that many slots.
        let mut bytes = chest_bytes(2, 2);
        bytes.extend_from_slice(&0i32.to_le_bytes()); // empty slot
        bytes.extend_from_slice(&5i32.to_le_bytes());
        bytes.extend_from_slice(&7u16.to_le_bytes());
        bytes.push(0);
        let mut r = Reader::new(&bytes);
        let chests = read_chests_v7(&mut r, VERSION).unwrap();
        assert_eq!(chests.len(), 1);
        assert_eq!(chests[0].max_items, 2);
        assert_eq!(chests[0].slots.len(), 2);
        assert_eq!(chests[0].slots[0].stack, 0);
        assert_eq!(
            chests[0].slots[1],
            ChestItem {
                stack: 5,
                kind: 7,
                prefix: 0,
            }
        );
    }
}
