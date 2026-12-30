//! The save listing behind the Select Player / Select World cards
//! (`Main.LoadPlayers`/`LoadWorlds`, `Main.ErasePlayer`/`EraseWorld`, plus the
//! `UICharacterSelect.UpdatePlayersList`/`UIWorldSelect.UpdateWorldsList`
//! orderings).
//!
//! Pure functions over injected directories — no `std::env` here (the App reads
//! the `TR_FAKE_CHARS`/`TR_FAKE_WORLDS` screenshot hooks and passes the counts
//! in, whole-UI P6 plan Task 5). Characters are the real
//! `Documents/My Games/Terrustaria/Players/*.plr` files (read through the
//! port's own `player_file` reader) plus the disk-less session stand-in and
//! optional fakes; worlds are the real `.../Worlds/*.trwld` headers.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::persist;

/// `PlayerFileData` as the cards need it (`UICharacterListItem` reads: Name,
/// IsFavorite, `Player.difficulty`, `statLifeMax`, `statManaMax`, loadStatus).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerEntry {
    /// `PlayerFileData.Name` (declared `IO/FileData.cs:13`) — mirrors
    /// `Player.name` once the Player is set (`IO/PlayerFileData.cs:31-32`).
    pub name: String,
    /// `Player.difficulty` (`Player.cs:1638`, 0-3; 0 fresh).
    pub difficulty: u8,
    /// `Player.statLifeMax` (`Player.cs:1908`, 100 fresh).
    pub life_max: i32,
    /// `Player.statManaMax` (`Player.cs:1916`, 20 fresh in the ctor `:56802`).
    pub mana_max: i32,
    /// `FileData.IsFavorite` (`IO/FileData.cs:23`); the port reads the
    /// `<stem>.trfav` sidecar (`player_file::favorite_marker_path`) — the
    /// stand-in for `Main.LocalFavoriteData` (`IO/FileData.cs:35`), written by
    /// the star click like `FavoritesFile.SaveFavorite` (`IO/FavoritesFile.cs:27-36`).
    pub is_favorite: bool,
    /// `loadStatus == Ok` (`ID/StatusID.cs:7`, `WorldFileData.cs:87`); a
    /// sidecar-less session entry is playable.
    pub playable: bool,
    /// `Player.loadStatus` (`ID/StatusID.cs:7-11`, `Player.cs:55812-55834`):
    /// 0 = Ok, 1 = LaterVersion, 2 = UnknownError (an unreadable file its
    /// `.bak` could not rescue, `:55830-55846`). A non-zero status draws the
    /// gray card with the `"(Status) "` name prefix
    /// (`UICharacterListItem.cs:326-332`, D3-4).
    pub load_status: i32,
    /// False for the implicit session entry and the fakes (nothing on disk to
    /// erase, `Main.ErasePlayer` `Main.cs:5032-5054` needs a file).
    pub deletable: bool,
    /// The `.plr` file a disk-backed card erases; `None` for the session
    /// stand-in and the fakes.
    pub path: Option<PathBuf>,
    /// `Item.favorited`'s per-inventory-slot bits from the `.plr`
    /// (`Player.cs:56085-56087`, the read at release ≥ 114) — the
    /// App's `favorite_slots` hydrate from these on Play (BUG-03).
    pub inv_favorites: u64,
    /// `Player.playTime`'s `TimeSpan.Ticks` (`Player.cs:55876`, read at
    /// `player_file.rs:995`). The card formats `ticks / 10_000_000` seconds
    /// (`UICharacterListItem.cs:382-384`, B3). `0` for the session/fake/damaged
    /// entries (no saved play time).
    pub play_time_ticks: i64,
    /// `PlayerFileData.LastPlayed` (`IO/PlayerFileData.cs:38`) —
    /// `DateTime.FromBinary(Player.lastTimePlayerWasSaved)`, the same binary the
    /// `player_file` tail reads (`player_file.rs:221`). The
    /// `UICharacterSelect.cs:150` `LastPlayed descending` sort key. `0` for
    /// disk-less/damaged entries (earliest, so they sort after real saves).
    pub last_played: i64,
    /// The appearance the character-select preview draws
    /// (`UICharacter.cs:97-120`'s `Main.PlayerRenderer.DrawPlayer`, BUG-02).
    /// `PlayerFile`'s seven RGB triplets read at `player_file.rs:238-242`
    /// (`Player.cs:56003-56009`'s order — hair, skin, eye, shirt, undershirt,
    /// pants, shoe) plus the hair style and skin variant; the card preview
    /// resolves `TextureAssets.Players[skin_variant, part]` and
    /// `TextureAssets.PlayerHair[hair]` per entry (`Player.cs:3404-3409`,
    /// `UICharacterListItem.cs:67`), so the variant, hairstyle and colours all
    /// reach the draw (K4-3).
    pub appearance: Appearance,
}

/// The player's appearance: the seven `.plr` colour triplets, the hair style
/// and the skin variant (`Player.Deserialize`, `Player.cs:55858`/`:55937`/
/// `:56003-56009`). Alpha stays 255 — the port stores RGB, the preview draws
/// opaque sprites (`Color` with no alpha in `PlayerRenderer`).
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub hair: i32,
    pub skin_variant: i32,
    /// hair / skin / eye / shirt / undershirt / pants / shoe, the C# order.
    pub colors: [[u8; 3]; 7],
    /// `Player.armor[0..20]` item ids (`Player.cs:1472`): `0..3` head/body/legs,
    /// `3..10` accessories, `10..13` social vanity, `13..20` social accessories.
    /// The card preview resolves `0..3` to armor sheets (`UICharacter.cs:97-120`,
    /// `UICharacterListItem.cs:67`).
    pub armor: [i32; 20],
    /// `Player.dye[0..10]` item ids (`Player.cs:1474`).
    pub dye: [i32; 10],
    /// `Player.miscEquips[5]` + `miscDyes[5]` interleaved
    /// `(equip type, equip prefix, dye type, dye prefix)` (`Player.cs:1476-1478`);
    /// slot 0 is the pet (`PreparePetProjectiles`, `UICharacter.cs:55-66`).
    pub misc: [(i32, u8, i32, u8); 5],
    /// `Player.hideMisc` (`Player.cs:1694`, BitsByte: bit 0 pet, bit 1 light pet;
    /// `player_file.rs:357`).
    pub hide_misc: u8,
    /// `Player.hairDye` (`player_file.rs:198`), 0 = none.
    pub hair_dye: u8,
    /// `Player.hideVisibleAccessory[0..10]` (`player_file.rs:353`,
    /// `Player.cs:1712`): the hidden functional accessory flags (indices
    /// `3..10` gate the visible slots in `UpdateVisibleAccessories`).
    pub hide_visible_accessory: [bool; 10],
    /// `Player.Loadouts[0..3].Armor` for the six visual armor slots, in slot
    /// order `[0, 1, 2, 10, 11, 12]` as `(item kind, favorited)`
    /// (`player_file::LoadoutData` carries the full row; the preview only
    /// needs the kind and the favorite flag). `Player.GetEffectiveArmor`
    /// (`Player.cs:5687-5707`) lends a non-air, `favorited` loadout piece to
    /// an empty current slot, and `PlayerFrame` reads that effective piece for
    /// the head/body/legs override (`:36103-36105`, A08-0377).
    pub loadout_armor: [[(i32, bool); 6]; 3],
}

impl Default for Appearance {
    /// `new Player()`'s field initializers (`Player.cs:2538-2550`): the
    /// vanilla's hair `(215, 90, 55)`, skin `(255, 125, 90)`, eye
    /// `(105, 90, 75)`, shirt `(175, 165, 140)`, undershirt
    /// `(160, 180, 215)`, pants `(255, 230, 175)` and shoe `(160, 105, 60)`.
    fn default() -> Self {
        Self {
            hair: 0,
            skin_variant: 0,
            colors: [
                [215, 90, 55],
                [255, 125, 90],
                [105, 90, 75],
                [175, 165, 140],
                [160, 180, 215],
                [255, 230, 175],
                [160, 105, 60],
            ],
            armor: [0; 20],
            dye: [0; 10],
            misc: [(0, 0, 0, 0); 5],
            hide_misc: 0,
            hair_dye: 0,
            hide_visible_accessory: [false; 10],
            loadout_armor: [[(0, false); 6]; 3],
        }
    }
}

impl Appearance {
    /// `UICharacter.PreparePetProjectiles` (`UICharacter.cs:55-66`): the
    /// equipped pet's projectile id when `!hideMisc[0]` and `miscEquips[0]` is
    /// not air (`Item.shoot` is `ItemDef::projectile`).
    pub fn pet_shoot(&self) -> Option<i32> {
        let (kind, _, _, _) = self.misc[0];
        let is_air = kind <= 0;
        let shoot = u16::try_from(kind)
            .ok()
            .and_then(crate::registry::get)
            .and_then(|d| d.projectile)
            .map_or(0, i32::from);
        super::char_creation::preview_pet_shoot(self.hide_misc & 1 != 0, is_air, shoot)
    }

    /// `Player.GetEffectiveArmor(slot)` (`Player.cs:5687-5707`) for a visual
    /// armor slot (`0..3` functional, `10..12` vanity), as the item kind:
    /// an empty current slot borrows the first loadout piece that is non-air,
    /// `favorited` and passes `CanShareArmor` (`:5709-5737`); an unshareable
    /// first candidate stops the walk (`:5698`) and leaves the slot empty.
    fn effective_armor_kind(&self, slot: usize) -> i32 {
        let current = self.armor[slot];
        if current > 0 {
            return current;
        }
        let row = slot % 10;
        // `CanShareArmor`: for the head/body/leg rows (`slot % 10 <= 3`) the
        // accessory loop is skipped and `ItemSlot.CanEquipInArmorSlot`
        // (`ItemSlot.cs:1399-1457`) remains: the piece must fit the row,
        // `DualEquipArmor` bypasses the duplicate check, otherwise the
        // opposite column must not already wear the same kind (the
        // `AccessoryIncompatibilityType` class is -1 for armor; only the
        // 6168-family accessories carry one).
        let can_share = |kind: i32| -> bool {
            let k = u16::try_from(kind).unwrap_or(0);
            let Some(d) = crate::registry::get(k) else {
                return false;
            };
            let fits = match row {
                0 => d.head_slot >= 0,
                1 => d.body_slot >= 0,
                _ => d.leg_slot >= 0,
            };
            if !fits {
                return false;
            }
            if crate::sortdata::DUAL_EQUIP_ARMOR.get(k) {
                return true;
            }
            let opposite = if slot < 10 {
                &self.armor[10..13]
            } else {
                &self.armor[0..3]
            };
            !opposite.iter().any(|&other| other == kind)
        };
        // Slot order in `loadout_armor`: `0..3` then `10..13`.
        let index = if slot >= 10 { slot - 7 } else { slot };
        for loadout in &self.loadout_armor {
            let (kind, favorited) = loadout[index];
            if kind > 0 && favorited {
                if !can_share(kind) {
                    break; // `Player.cs:5696-5699`
                }
                return kind;
            }
        }
        current
    }

    /// `Player.armor[0..3]`'s head/body/legs item ids as the preview's
    /// [`crate::render::entities::ArmorKinds`] (`0` = empty), after
    /// `PlayerFrame`'s social override (`Player.cs:36103-36105`):
    /// `head = GetEffectiveArmor(10).headSlot >= 0 ? slot 10 : slot 0`, and
    /// likewise body 11/1 and legs 12/2 — the vanity column wins the visual
    /// layer per part, exactly like `render::player_layers::visible_armor_kinds`.
    /// Both columns go through [`Self::effective_armor_kind`], so a shared
    /// favorited loadout piece shows up where the current slot is empty
    /// (A08-0377).
    pub fn armor_kinds(&self) -> [u16; 3] {
        let k = |i: usize| u16::try_from(self.effective_armor_kind(i)).unwrap_or(0);
        let social = [
            crate::registry::get(k(10)).map_or(-1, |d| d.head_slot),
            crate::registry::get(k(11)).map_or(-1, |d| d.body_slot),
            crate::registry::get(k(12)).map_or(-1, |d| d.leg_slot),
        ];
        [
            if social[0] >= 0 { k(10) } else { k(0) },
            if social[1] >= 0 { k(11) } else { k(1) },
            if social[2] >= 0 { k(12) } else { k(2) },
        ]
    }
    /// The preview's RGBA view of the seven triplets — the 255 alpha the
    /// draw's opaque sprites carry.
    pub fn preview_colors(&self) -> super::char_creation::PreviewColors {
        let rgb = |c: [u8; 3]| [c[0], c[1], c[2], 255];
        let c = &self.colors;
        super::char_creation::PreviewColors {
            hair: rgb(c[0]),
            skin: rgb(c[1]),
            eye: rgb(c[2]),
            shirt: rgb(c[3]),
            undershirt: rgb(c[4]),
            pants: rgb(c[5]),
            shoe: rgb(c[6]),
        }
    }
}

/// `WorldFileData` as the cards need it (`UIWorldListItem` reads: GetWorldName,
/// IsFavorite, IsValid, GameMode, WorldSizeName, CreationTime,
/// WorldGeneratorVersion).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WorldEntry {
    /// `WorldFileData.Name` (`WorldFile.cs:216` reads it after the metadata
    /// block; the port's `tr_core::save` header keeps it after the seed).
    pub name: String,
    /// `WorldFileData.GameMode` (`WorldFileData.cs:44`) — the v19 `.trwld`
    /// header carries it (`save.rs`'s writer after the size block); a pre-v19
    /// file reads 0 (Classic), which was the old hard-code.
    pub difficulty: u8,
    /// 0/1/2/3 from the header width (`size_bucket`;
    /// `WorldFileData.SetWorldSize`'s exact 4200/6400/8400 columns, else the
    /// `UI.WorldSizeUnknown` id 3 — K5-14).
    pub size_id: u8,
    /// `WorldFileData.WorldSizeX` (`WorldFileData.cs:24`) — the exact header
    /// width (`save.rs:955`); `1` for an invalid entry (`FromInvalidWorld`'s
    /// `SetWorldSize(1, 1)`, `WorldFileData.cs:360`). Together with
    /// [`WorldEntry::height`] this is the exact pair `GetFullSeedText` matches
    /// (`WorldFileData.cs:137-148`), which the `size_id` width bucket alone
    /// cannot reproduce (4200x1300 is "Small" by width but size code 0 in C#).
    pub width: i32,
    /// `WorldFileData.WorldSizeY` (`WorldFileData.cs:26`) — the exact header
    /// height (`save.rs:956`); `1` for an invalid entry (`WorldFileData.cs:360`).
    pub height: i32,
    /// `FileData.IsFavorite` (`IO/FileData.cs:23`); the port reads a
    /// `<world>.trfav` marker (the stand-in for `Main.LocalFavoriteData`,
    /// `IO/FileData.cs:35` — documented deviation).
    pub is_favorite: bool,
    /// The header parsed (`IsValid => LoadStatus == Ok`, `WorldFileData.cs:87`).
    pub valid: bool,
    /// `WorldFileData.LoadStatus` (`WorldFileData.cs:34`): 0 = `StatusID.Ok`,
    /// 1 = `StatusID.LaterVersion` (a header version past the writer's,
    /// `WorldFile.cs:198-200`), 2 = `StatusID.UnknownError` (`:588-590`). The
    /// invalid card's `"(Status) "` name prefix (`UIWorldListItem.cs:494-499`)
    /// reads it; the card draw itself is `world_select.rs` (a11-save-01-4's
    /// cross-file half).
    pub load_status: i32,
    /// `WorldMap.TryGetMapPath` for the ACTIVE player (`UIWorldSelect.cs:
    /// 184-188`): the map sidecar exists in the player's folder (K5-7), or the
    /// legacy shared `<world>.map` when no player is selected.
    pub has_been_played: bool,
    /// v22 header: the classic seed bitmask (`World.seeds`, the C#
    /// `WorldFileData` nine booleans). `0` for a pre-v22 file.
    pub seeds: u16,
    /// `WorldFileData.SeedText` (`WorldFileData.cs:83`, `_seedText`). The
    /// `.trwld` fixed prefix stores only the u64 generation seed
    /// (`save.rs:941`); the literal text seed rides the post-tile v23 tail
    /// (`save.rs:1795-1808`), which [`read_seed_text_tail`] reads from the
    /// length-footered EOF without loading the tile body (A08-0176). A
    /// pre-v23 or tail-less file keeps the decimal u64 seed fallback
    /// (`save::parse`'s pre-tail value, `save.rs:1808-1810`), and an invalid
    /// entry is `""` (`FromInvalidWorld`'s `SetSeedToEmpty`,
    /// `WorldFileData.cs:357`).
    pub seed_text: String,
    /// v22 header: `WorldFileData.IsHardMode` (`AWorldListItem.cs:190`).
    pub hard_mode: bool,
    /// v22 header: `WorldFileData.HasCorruption` is `!crimson` (`:194-197`);
    /// the port stores the world evil directly.
    pub crimson: bool,
    /// v22 header: `WorldFileData.DefeatedMoonlord` (`UIWorldListItem.cs:72`).
    pub defeated_moon_lord: bool,
    /// `WorldFileData.WorldGeneratorVersion` (`WorldFileData.cs:28`). The
    /// stored value lives in the post-tile v18 identity block
    /// (`save.rs:1328`, `[71..79]`), which the listing's header slice never
    /// reads, so a VALID header stands in for the non-zero case with the
    /// generator version every world this port writes stamps
    /// (`wld::WORLD_GENERATOR_VERSION`, `wld/mod.rs:64-67`) and an invalid
    /// entry (`FromInvalidWorld`) reads `0` (`WorldFileData.cs:358`).
    /// Documented deviation (a11-wsel-01-1/03-4).
    pub generator_version: u64,
    /// `WorldFileData.HasValidSeed` (`WorldFileData.cs:103`) =
    /// `WorldGeneratorVersion != 0L` (`Main.cs:6374`) — the seed
    /// button condition, derived from [`WorldEntry::generator_version`].
    pub has_seed: bool,
    /// `WorldFileData.CreationTime` as `DateTime.ToBinary` ticks — the v23
    /// fixed-prefix copy (`WorldFile.cs:1267`); `0` for a pre-v23 file, whose
    /// card falls back to the filesystem creation stamp (`:305-310`, the
    /// `created_text` helper). The "Created:" panel renders this value, not
    /// the file's metadata (row 1 of `reviews/deep_ui_world.md`).
    pub creation_time: i64,
    /// `WorldFileData.LastPlayed` as `DateTime.ToBinary` ticks — the v23
    /// header copy (`WorldFile.cs:1268`/`:317`); `0` for a pre-v23 file,
    /// where `world_entry` substitutes `File.GetLastWriteTimeUtc`
    /// (`:319-321`, `clock::file_mtime_binary`) so the recency sort still
    /// matches the C# fallback.
    pub last_played: i64,
    /// `UIWorldSelect.NewlyGeneratedWorld` (`UIWorldSelect.cs:168-175`) — the
    /// just-created world this session (in-memory, cleared on leaving the
    /// world select, `:150`). Not persisted.
    pub newly_generated: bool,
    /// The `.trwld` on disk; `None` for the fake entries (nothing to erase,
    /// `Main.EraseWorld` `Main.cs:5056-5078` needs a file).
    pub path: Option<PathBuf>,
}

/// `Main.maxLoadPlayer`/`maxLoadWorld` (`Main.cs:1979-1981`), the
/// `Directory.GetFiles` cap (`Main.cs:4180`, `:4222`).
const MAX_LOAD: usize = 1000;

/// `WorldFileData.SetWorldSize` (`WorldFileData.cs:332-351`):
/// `WorldSizeId` 0 Small / 1 Medium / 2 Large, and 3 for
/// `UI.WorldSizeUnknown` when the width is not one of the exact vanilla
/// 4200/6400/8400 columns. K5-14: the port used to bucket neighbours into the
/// next size and called every width above 6400 Large; vanilla only accepts the
/// exact sizes and reports everything else Unknown.
pub fn size_bucket(width: i32) -> u8 {
    match width {
        4200 => 0, // `WorldFileData.cs:338-339` Small
        6400 => 1, // `:341-342` Medium
        8400 => 2, // `:344-345` Large
        _ => 3,    // `:347-348` `UI.WorldSizeUnknown`
    }
}

/// `String.CompareTo` (`Main.cs:4211`/`:4249`, `UICharacterSelect.cs:188`,
/// `UIWorldSelect.cs:223`) is culture-sensitive (CurrentCulture): a
/// case-insensitive primary comparison, with the lowercase name first on a
/// case tie (`"apple" < "Banana"`, `"a" < "A"`), unlike ordinal `str::cmp`
/// (`'B' < 'a'`). This folds case for the primary key and reverses the raw
/// tie-break; non-ASCII collation (accents, ICU tailoring) stays unmodelled —
/// recorded in `docs/ANALYSIS.md` ("World metadata stand-ins").
pub(crate) fn compare_names(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| b.cmp(a))
}

/// `Main.LoadWorlds` (`Main.cs:4172-4195`) over `*.trwld`: one `WorldEntry` per
/// file whose 8-byte magic + header (name/width) parse (`tr_core::save`
/// layout); unparsable files stay listed with `valid = false` and the file
/// stem for a name (`WorldFileData.FromInvalidWorld`, `WorldFileData.cs:365`).
/// A missing `Worlds` dir is empty (`TryCreatingDirectory`'s early return,
/// `Main.cs:4175-4178`). The list is name-sorted like
/// `Main.WorldListSortMethod` (`Main.cs:4197-4212`). `fake_count > 0`
/// prepends `World 1..n` entries (`TR_FAKE_WORLDS`, Task 5) so the cards are
/// screenshotable without a save directory.
pub fn list_worlds(
    worlds_dir: &Path,
    fake_count: usize,
    active_player: Option<&Path>,
) -> Vec<WorldEntry> {
    let mut reals = Vec::new();
    if let Ok(entries) = std::fs::read_dir(worlds_dir) {
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            // `Directory.GetFiles(WorldPath, "*.wld")` (`Main.cs:4179`) matches
            // the extension case-insensitively; a byte-exact `== "trwld"` also
            // dropped `MyWorld.TRWLD` (a11-save-01-3).
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("trwld")))
            // `Directory.GetFiles` yields files only, never a directory named
            // `Foo.trwld` (A08-0381 / `Main.cs:4179`).
            .filter(|p| p.is_file())
            .collect();
        // `Directory.GetFiles` is alphabetical on Windows; sorting keeps the
        // name-sort ties deterministic regardless of host order.
        paths.sort();
        // A08-0378: `FavoritesFile.Load` once for the whole listing, not once
        // per card (`FileData.cs:35` reads the in-memory store).
        let favorites = crate::player_file::FavoritesSnapshot::load_for_dir(worlds_dir);
        for path in paths.into_iter().take(MAX_LOAD) {
            reals.push(world_entry(&path, active_player, &favorites));
        }
        // `Main.WorldList.Sort(Main.WorldListSortMethod)` (`Main.cs:4194`):
        // `data1.Name.CompareTo(data2.Name)` (`Main.cs:4211`). `.CompareTo` is
        // culture-sensitive; [`compare_names`] folds case for the primary key
        // and breaks a case tie lowercase-first, with non-ASCII collation left
        // unmodelled (recorded in `docs/ANALYSIS.md`'s "World metadata
        // stand-ins" section).
        reals.sort_by(|a, b| compare_names(&a.name, &b.name));
    }
    let mut out = Vec::with_capacity(fake_count + reals.len());
    for i in 1..=fake_count {
        out.push(WorldEntry {
            name: format!("World {i}"),
            difficulty: 0, // Classic (`WorldFileData.cs:44` default)
            size_id: 1,    // Medium, `Main.cs:5152-5153`'s 6400 default
            width: 6400,   // `Main.cs:5152-5153`'s 6400 default (`WorldSizeX`)
            height: 1800,  // the Medium `WorldSizeY` (`WorldFileData.cs:141`)
            is_favorite: false,
            valid: true,
            load_status: 0, // StatusID.Ok (`WorldFileData.cs:34`)
            has_been_played: false,
            seeds: 0,
            seed_text: String::new(),
            hard_mode: false,
            crimson: false,
            defeated_moon_lord: false,
            generator_version: 0,
            has_seed: false,
            creation_time: 0,
            last_played: 0,
            newly_generated: false,
            path: None,
        });
    }
    out.extend(reals);
    out
}

/// One directory entry: the header reader decides `valid`; the sidecars decide
/// the played/favourite flags.
fn world_entry(
    path: &Path,
    active_player: Option<&Path>,
    favorites: &crate::player_file::FavoritesSnapshot,
) -> WorldEntry {
    let (header, load_status, extras) = read_header(path);
    let stem = path
        .file_stem()
        .map(OsStr::to_string_lossy)
        .map(|s| s.into_owned())
        .unwrap_or_default();
    // `WorldFile.cs:315-322`: v23+ (num >= 284) reads `LastPlayed` from the
    // header as-is (even a stored 0); an older (but valid) file uses
    // `File.GetLastWriteTimeUtc`, exactly the C#'s pre-284 fallback. An invalid
    // entry is `FromInvalidWorld`, whose `LastPlayed` stays `default` (0) —
    // `:323-325`'s cloud/default arm.
    let last_played = if !header.valid {
        0
    } else if header.version >= 23 {
        header.last_played
    } else {
        tr_core::clock::file_mtime_binary(path).unwrap_or(0)
    };
    // `WorldFileData.WorldGeneratorVersion` (`WorldFileData.cs:28`): the real
    // value rides the post-tile v18 identity block (`save.rs:1328`), past the
    // listing's fixed-prefix slice, so a valid header stands in for the
    // non-zero case with the generator version every world this port stamps
    // (`wld::WORLD_GENERATOR_VERSION`, `wld/mod.rs:64-67`); an invalid entry
    // is `FromInvalidWorld`'s `0uL` (`WorldFileData.cs:358`).
    let generator_version = if header.valid {
        tr_core::wld::WORLD_GENERATOR_VERSION
    } else {
        0
    };
    WorldEntry {
        // A valid header's parsed name wins; every failed/to-new header is
        // `FromInvalidWorld`, whose `Name` is always the file stem
        // (`GetFileName(path, includeExtension: false)`, `WorldFileData.cs:365`),
        // even when the prefix parsed a name before failing a later guard.
        name: if header.valid {
            header.name.unwrap_or(stem)
        } else {
            stem
        },
        // The port's own header carries `GameMode` since v19; older files and
        // the invalid entries read 0 (Classic), like `FromInvalidWorld`
        // (`WorldFileData.cs:353`).
        difficulty: header.game_mode,
        // `FromInvalidWorld` calls `SetWorldSize(1, 1)` (`WorldFileData.cs:360`),
        // which is not one of the exact columns -> Unknown (`:347-348`, K5-14).
        size_id: size_bucket(header.width),
        width: extras.width,
        height: extras.height,
        is_favorite: favorites.is_favorite(path),
        valid: header.valid,
        load_status,
        // K5-7: `HasWorldBeenPlayedByActivePlayer` -> `WorldMap.TryGetMapPath`
        // (`UIWorldSelect.cs:184-188`, `WorldMap.cs:234-243`) reads the map in
        // the ACTIVE PLAYER's folder under the vanilla `MapFileName`: the
        // `UniqueId` for `UseGuidAsMapName` worlds, the numeric `WorldId`
        // otherwise, with the `<WorldId>.map` fallback when the GUID file is
        // absent (`WorldFileData.cs:105-117`, `tr_core::map::vanilla_map_paths`).
        // Those ids ride the post-tile v18 identity block (`save.rs:1390-1396`),
        // so [`vanilla_map_exists`] resolves them through [`read_world_identity`]
        // (cached per path + file stamp, A05-C0536); the port's own
        // `<player folder>/<world stem>.map` carrier (written beside the
        // vanilla name by `saveglue::save_map`) stays the cheap fallback.
        // Without a selected player the legacy shared `<world>.map` is the
        // only carrier.
        has_been_played: match active_player {
            Some(player) => {
                persist::map_path_for_player(path, player).exists()
                    || vanilla_map_exists(path, player)
            }
            None => persist::map_path(path).exists(),
        },
        seeds: header.seeds,
        // `WorldFileData.SeedText` (`WorldFileData.cs:83`): the literal text
        // rides the v23 trailer (A08-0176, `read_seed_text_tail`); a pre-v23
        // or tail-less file keeps the decimal u64 seed fallback `save::parse`
        // installs before the tail (`save.rs:1808-1810`); an invalid entry is
        // `FromInvalidWorld`'s `SetSeedToEmpty` (`:357`).
        seed_text: if header.valid {
            if header.version >= 23 {
                read_seed_text_tail(path, header.version)
                    .unwrap_or_else(|| extras.seed.to_string())
            } else {
                extras.seed.to_string()
            }
        } else {
            String::new()
        },
        hard_mode: header.hard_mode,
        crimson: header.crimson,
        defeated_moon_lord: header.defeated_moon_lord,
        generator_version,
        has_seed: generator_version != 0, // `HasValidSeed` (`WorldFileData.cs:103`)
        creation_time: header.creation_time,
        last_played,
        newly_generated: false,
        path: Some(path.to_path_buf()),
    }
}

/// A05-C0536 — the `.trwld` identity triple `(WorldId, GeneratorVersion,
/// UniqueId)` behind `vanilla_map_paths`. The block rides the post-tile v18
/// region (`save.rs:1390-1396`), so reaching it means parsing the container;
/// cache it per path keyed by `(len, mtime)` so opening Select World reuses
/// the identity instead of reading and parsing every world on each open.
type WorldIdentity = (i32, u64, [u8; 16]);

fn read_world_identity(path: &Path) -> Option<WorldIdentity> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Cache = HashMap<PathBuf, (u64, Option<std::time::SystemTime>, Option<WorldIdentity>)>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let meta = std::fs::metadata(path).ok()?;
    let len = meta.len();
    let modified = meta.modified().ok();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock() {
        if let Some((cached_len, cached_modified, value)) = map.get(path) {
            if *cached_len == len && *cached_modified == modified {
                return *value;
            }
        }
    }
    let identity = std::fs::read(path)
        .ok()
        .and_then(|raw| tr_core::save::parse(&raw).ok())
        .map(|(world, _)| (world.world_id, world.generator_version, world.unique_id));
    if let Ok(mut map) = cache.lock() {
        map.insert(path.to_path_buf(), (len, modified, identity));
    }
    identity
}

/// `WorldMap.TryGetMapPath` (`WorldMap.cs:234-243`) resolved against the
/// world's saved identity: `<player folder>/<MapFileName>.map`, falling back to
/// `<WorldId>.map` for `UseGuidAsMapName` worlds (`WorldFileData.cs:105-117`,
/// [`tr_core::map::vanilla_map_paths`]). The identity rides the post-tile v18
/// block (`save.rs:1390-1396`), resolved through [`read_world_identity`]; the
/// container is touched only while the player's folder actually holds a `.map`
/// file and the cached identity is stale (A05-C0536).
fn vanilla_map_exists(path: &Path, player: &Path) -> bool {
    let folder = player.with_extension("");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return false;
    };
    let has_map = entries.filter_map(|e| e.ok()).any(|e| {
        e.path()
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("map"))
    });
    if !has_map {
        return false;
    }
    let Some((world_id, generator_version, unique_id)) = read_world_identity(path) else {
        return false;
    };
    tr_core::map::vanilla_map_paths(player, world_id, generator_version, &unique_id)
        .iter()
        .any(|candidate| candidate.exists())
}

/// The `.trwld` fixed-prefix fields beside [`tr_core::binio::TrwldHeader`]
/// that [`WorldEntry`] carries: the u64 generation seed (`save.rs:941`) and
/// the exact tile size (`save.rs:955-956`) behind `WorldEntry::seed_text` /
/// `width` / `height` (`WorldFileData.cs:24-26,83`). The defaults are
/// `FromInvalidWorld`'s `SetSeedToEmpty` + `SetWorldSize(1, 1)`
/// (`WorldFileData.cs:357-360`).
#[derive(Clone, Copy)]
struct PrefixExtras {
    seed: u64,
    width: i32,
    height: i32,
}

impl Default for PrefixExtras {
    fn default() -> Self {
        Self {
            seed: 0,
            width: 1,
            height: 1,
        }
    }
}

/// The `save.rs:941-956` layout after the 8-byte magic: version(4) + seed(8) +
/// u32 name length + name bytes + width(4) + height(4). `None` on a truncated
/// prefix.
fn read_trwld_extras(raw: &[u8]) -> Option<PrefixExtras> {
    let mut r = tr_core::binio::Reader::new(raw);
    r.skip(8 + 4)?; // MAGIC + VERSION (`save.rs:939-940`)
    let seed = r.u64()?; // `save.rs:941`
    let name_len = r.u32()? as usize; // `save.rs:953`
    r.skip(name_len)?; // name bytes (`save.rs:954`)
    let width = r.i32()?; // `save.rs:955`
    let height = r.i32()?; // `save.rs:956`
    Some(PrefixExtras {
        seed,
        width,
        height,
    })
}

/// A08-0176 — the literal `WorldFileData.SeedText` from the `.trwld` v23
/// trailer (`write_flags_v23`'s appended seed-text section, `save.rs:1795-1808`;
/// `WorldFile.cs:1241`). The trailer is length-footered by its u32 total at
/// EOF, so only that tail is read — never the tile body, keeping the listing's
/// header-only contract. `None` on a pre-v23 file or a missing/malformed
/// trailer: the caller keeps the decimal u64 seed fallback.
fn read_seed_text_tail(path: &Path, version: u32) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    if version < 23 {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let file_len = f.metadata().ok()?.len();
    // The smallest v23 trailer is 153 bytes (`save.rs::V23_MIN_LEN`); the
    // cap keeps a corrupt footer from buffering a whole world.
    if file_len < 153 {
        return None;
    }
    f.seek(SeekFrom::End(-4)).ok()?;
    let mut foot = [0u8; 4];
    f.read_exact(&mut foot).ok()?;
    let total = u32::from_le_bytes(foot) as u64;
    if total < 153 || total > file_len || total > (16 << 20) {
        return None;
    }
    f.seek(SeekFrom::Start(file_len - total)).ok()?;
    let mut block = vec![0u8; (total - 4) as usize];
    f.read_exact(&mut block).ok()?;
    tr_core::save::seed_text_from_v23_block(&block, version)
}

/// magic(8) + version(4) + seed(8) + u32 name length (4): the leading bytes a
/// `.trwld` fixed header always starts with (`save.rs:939-953`).
const HEADER_LEAD_LEN: usize = 24;
/// Bound on the name bytes the listing buffers from an untrusted header — a
/// corrupt u32 length must not allocate unbounded memory (the creation UI
/// caps names at 27 characters). A larger promise keeps the lead only, and
/// the shared parser rejects the truncated name like any failed `take`.
const MAX_HEADER_NAME: u64 = 1 << 20;
/// `save::parse`'s importance-table cap (`imp_len > 1 << 16` bails,
/// `save.rs:2092`); `read_trwld_header` rejects it the same way (A08-0380).
const MAX_IMPORTANCE: usize = 1 << 16;

/// Reads the `.trwld` fixed header: magic/version/seed, the name whole
/// (`BinaryReader.ReadString` reads from the full stream,
/// `WorldFile.cs:195-196,216` — no fixed 8-KiB slice, A08-0379) and the fixed
/// metadata through the importance table that `read_trwld_header` validates
/// (A08-0380, `save.rs:2081-2095`). The tile body is still never read.
/// `None` when the file cannot be opened or a read fails (the caller's
/// unreadable-file arm).
fn read_header_prefix(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut raw = Vec::new();
    let mut lead = [0u8; HEADER_LEAD_LEN];
    let mut got = 0;
    while got < lead.len() {
        match f.read(&mut lead[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    raw.extend_from_slice(&lead[..got]);
    // Too short for the lead, a foreign magic or a version the shared parser
    // refuses before the name: it rejects the prefix from these bytes.
    if got < lead.len() || lead[..8] != tr_core::binio::TRWLD_MAGIC[..] {
        return Some(raw);
    }
    let version = u32::from_le_bytes([lead[8], lead[9], lead[10], lead[11]]);
    if version == 0 || version > tr_core::save::VERSION {
        return Some(raw);
    }
    let name_len = u32::from_le_bytes([lead[20], lead[21], lead[22], lead[23]]) as u64;
    if name_len > MAX_HEADER_NAME {
        return Some(raw);
    }
    let mut name = vec![0u8; name_len as usize];
    f.read_exact(&mut name).ok()?;
    raw.extend_from_slice(&name);
    // `save.rs:2081-2095`'s fixed scalars after the name, per version as
    // `read_trwld_header`/`save::parse` read them: width+height (8),
    // [v19+] game_mode (4), [v22+] seeds+flags (5), [v23+] dates (16),
    // spawn_x/spawn_y/world_surface/rock_layer/time/day_time (33),
    // [v2+] moon_type+moon_phase (2), then the u32 importance length.
    let fixed_tail = 8
        + if version >= 19 { 4 } else { 0 }
        + if version >= 22 { 5 } else { 0 }
        + if version >= 23 { 16 } else { 0 }
        + 33
        + if version >= 2 { 2 } else { 0 };
    let mut window = vec![0u8; fixed_tail + 4];
    let mut got = 0;
    while got < window.len() {
        match f.read(&mut window[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    raw.extend_from_slice(&window[..got]);
    if got == window.len() {
        let imp_len = u32::from_le_bytes([
            window[fixed_tail],
            window[fixed_tail + 1],
            window[fixed_tail + 2],
            window[fixed_tail + 3],
        ]) as usize;
        if imp_len <= MAX_IMPORTANCE {
            let mut imp = vec![0u8; imp_len];
            // A truncated table stays out of `raw`, so the shared parser
            // rejects the short take like `save::parse` would.
            if f.read_exact(&mut imp).is_ok() {
                raw.extend_from_slice(&imp);
            }
        }
    }
    Some(raw)
}

/// Reads the `tr_core::save` header prefix. The whole tile body is never read —
/// only the fixed header through the importance table ([`read_header_prefix`])
/// — and the parse itself is the shared `binio::read_trwld_header` reader
/// (one implementation of the guards, next to the [`Reader`] it uses; the
/// version ceiling is the current writer's `save::VERSION` — BG-21's v4
/// cooldown tail included).
///
/// The second value is `WorldFileData.LoadStatus` (`WorldFileData.cs:34`):
/// `GetAllMetadata` reads the version word first, so a version past the
/// writer's is `LaterVersion` (`WorldFile.cs:198-200`) and every other failure
/// falls into the catch's `UnknownError` (`:588-590`); a valid header is `Ok`.
/// The third is the rest of the fixed prefix [`WorldEntry`] needs
/// ([`PrefixExtras`]); an invalid header keeps `FromInvalidWorld`'s 1x1 size
/// and empty seed (`WorldFileData.cs:357-360`).
fn read_header(path: &Path) -> (tr_core::binio::TrwldHeader, i32, PrefixExtras) {
    // `FromInvalidWorld`'s defaults (`WorldFileData.cs:352-360`).
    let invalid = tr_core::binio::TrwldHeader {
        name: None,
        width: 1,
        game_mode: 0,
        valid: false,
        ..Default::default()
    };
    let Some(raw) = read_header_prefix(path) else {
        // An unreadable file is `FromInvalidWorld` (`WorldFileData.cs:352-360`).
        return (invalid, 2, PrefixExtras::default()); // StatusID.UnknownError
    };
    // `WorldFile.cs:197-200`: the version word follows the 8-byte magic; a
    // version past the writer's is `LaterVersion`, anything else the catch's
    // `UnknownError`.
    let later_version = raw.starts_with(tr_core::binio::TRWLD_MAGIC)
        && raw
            .get(8..12)
            .is_some_and(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) > tr_core::save::VERSION);
    let header = tr_core::binio::read_trwld_header(&raw, tr_core::save::VERSION);
    let status = if header.valid {
        0 // StatusID.Ok (`WorldFileData.cs:34`)
    } else if later_version {
        1 // StatusID.LaterVersion (`WorldFile.cs:198-200`)
    } else {
        2 // StatusID.UnknownError (`:588-590`)
    };
    let extras = if header.valid {
        read_trwld_extras(&raw).unwrap_or_default()
    } else {
        // `FromInvalidWorld` keeps the 1x1 size and the empty seed even when
        // the raw prefix is readable (`WorldFileData.cs:357-360`).
        PrefixExtras::default()
    };
    (header, status, extras)
}

/// `Main.LoadPlayers` (`Main.cs:4214-4245`): the `*.plr` scan, each file
/// through `Player.GetFileData` (`Main.cs:4225-4229`) → `Player.LoadPlayer`
/// — a file that cannot be read still lists as the gray `UnknownError` card
/// (`Player.cs:55830-55845`); only a failed `.bak` promotion / reload yields
/// no card (`:55871-55884`). `dir == None` (or a missing dir) yields only
/// the entries below. A same-named session stand-in yields to its saved
/// file: the disk card is the one vanilla lists (and erases) after
/// `PlayerFileData.CreateAndSave`. `fake_count > 0` prepends `Player 1..n`
/// entries (`TR_FAKE_CHARS`, difficulty 0, 100/20, deletable) so the cards
/// are screenshotable.
pub fn list_players(
    dir: Option<&Path>,
    session: Option<PlayerEntry>,
    fake_count: usize,
) -> Vec<PlayerEntry> {
    // A01-0059: caller-less wrapper — a deterministic `UnifiedRandom(0)`
    // stand-in for the bare `Main.rand`; the app passes `rngs.global()` via
    // [`list_players_with_rng`].
    let mut rng = tr_core::UnifiedRandom::new(0);
    list_players_with_rng(dir, session, fake_count, &mut rng)
}

/// [`list_players`] with the listing's `Main.rand` stream (`Main.cs:4225-4229`
/// → `Player.LoadPlayer`): a saved prefix the item rejects re-rolls on the
/// shared stream (A01-0059).
pub fn list_players_with_rng(
    dir: Option<&Path>,
    mut session: Option<PlayerEntry>,
    fake_count: usize,
    rng: &mut tr_core::UnifiedRandom,
) -> Vec<PlayerEntry> {
    let mut out = Vec::new();
    // The fakes rebuild on every re-list: a Yes-deleted one returns in memory
    // until `TR_FAKE_CHARS` clears (the erase is in-memory only).
    for i in 1..=fake_count {
        out.push(PlayerEntry {
            name: format!("Player {i}"),
            difficulty: 0, // `Player.cs:1654` (fresh `byte difficulty` = 0)
            life_max: 100, // `Player.cs:1924`
            mana_max: 20,  // `Player.cs:56075`
            is_favorite: false,
            playable: true,
            load_status: 0,
            deletable: true,
            path: None,
            // `new Player()`'s colour initializers (`Player.cs:2538-2550`).
            appearance: Appearance::default(),
            inv_favorites: 0,
            // No `.plr` behind a fake: `TimeSpan.Zero` and no saved timestamp.
            play_time_ticks: 0,
            last_played: 0,
        });
    }
    let mut disk = Vec::new();
    if let Some(dir) = dir {
        // The `Directory.GetFiles(PlayerPath, "*.plr")` scan (`Main.cs:4007`),
        // each through `Player.GetFileData` (`Main.cs:4010-4017`) →
        // `Player.LoadPlayer` — the port's own `player_file` reader.
        // A08-0378: one `favorites.json` snapshot for the whole listing.
        let favorites = crate::player_file::FavoritesSnapshot::load_for_dir(dir);
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                // `Directory.GetFiles(PlayerPath, "*.plr")` (`Main.cs:4221`) is
                // the same case-insensitive wildcard (a11-save-01-3).
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("plr")))
                // `Directory.GetFiles` yields files only, never a directory
                // named `Foo.plr` (A08-0381 / `Main.cs:4221`).
                .filter(|p| p.is_file())
                .collect();
            paths.sort();
            for path in paths.into_iter().take(MAX_LOAD) {
                // `GetFileData` (`Player.cs:55862-55884`): the `.bak`
                // promotion runs inside the reader; whatever still fails
                // lists as the gray `UnknownError` card below.
                let file = match crate::player_file::read_player_file_with_rng(&path, rng) {
                    Ok(file) => file,
                    // `LoadPlayer:55088-55094`: a later-version file still
                    // yields the name; the C# lists it as a gray
                    // `LaterVersion` card (D3-4).
                    Err(crate::player_file::PlayerFileError::LaterVersion(_)) => {
                        // `Player.cs:55812-55818` reads the name before it
                        // returns `LaterVersion`; if that read throws, the
                        // `:55830-55843` catch builds the `UnknownError`
                        // placeholder (named from the path) instead of dropping
                        // the card (a11-save-01-9).
                        let name = crate::player_file::read_player_name(&path);
                        let load_status = if name.is_some() { 1 } else { 2 };
                        disk.push(PlayerEntry {
                            name: name.unwrap_or_else(|| player_stem_name(&path)),
                            difficulty: 0,
                            life_max: 100, // the Player ctor (`Player.cs:1924`)
                            mana_max: 20,  // `Player.cs:56075`
                            is_favorite: favorites.is_favorite(&path),
                            playable: false,
                            load_status, // 1 = LaterVersion, 2 = UnknownError
                            deletable: true,
                            path: Some(path),
                            appearance: Appearance::default(),
                            inv_favorites: 0,
                            // The unreadable card has no saved tail.
                            play_time_ticks: 0,
                            last_played: 0,
                        });
                        continue;
                    }
                    // `LoadPlayer`'s catch (`Player.cs:55830-55845`): a file
                    // that still fails after the `.bak` promotion builds a
                    // placeholder with `StatusID.UnknownError` and returns it,
                    // so `GetFileData` lists the damaged character as the gray,
                    // deletable card (`:55871-55884` returns null only when the
                    // reload yields no player at all). The name is the header's
                    // once it was read, else the path's first dot-separated
                    // segment (`:55117-55122`).
                    Err(_) => {
                        // `Player.cs:55835-55842`: the catch accepts the read
                        // name only while `player.name.Length <= nameLen` (20,
                        // `:1422`); an over-long corrupt name falls back to the
                        // path-derived name (`String.Length` = UTF-16 units).
                        let name = crate::player_file::read_player_name(&path)
                            .filter(|name| name.encode_utf16().count() <= crate::net::NAME_LEN)
                            .unwrap_or_else(|| player_stem_name(&path));
                        disk.push(PlayerEntry {
                            name,
                            difficulty: 0,
                            life_max: 100, // the Player ctor (`Player.cs:1924`)
                            mana_max: 20,  // `Player.cs:56075`
                            is_favorite: favorites.is_favorite(&path),
                            playable: false,
                            load_status: 2, // StatusID.UnknownError
                            deletable: true,
                            path: Some(path),
                            appearance: Appearance::default(),
                            inv_favorites: 0,
                            // The unreadable card has no saved tail.
                            play_time_ticks: 0,
                            last_played: 0,
                        });
                        continue;
                    }
                };
                // `FileData.IsFavorite` is `Main.LocalFavoriteData.IsFavorite(this)`
                // (`FileData.cs:23`, the ctor at `:35`) — the central store keyed
                // by the file name — and it NEVER consults the file's dead
                // metadata bit: `FileMetadata.FromCurrentSettings` writes it false
                // (`IO/FileMetadata.cs:41`) and no writer flips it, so honouring
                // it would leave a foreign `.plr` permanently starred
                // (a11-save-02-2). The port's `<stem>.trfav` sidecar is the
                // stand-in for the central store.
                let is_favorite = favorites.is_favorite(&path);
                disk.push(PlayerEntry {
                    name: file.name,
                    difficulty: file.difficulty,
                    life_max: file.life_max,
                    mana_max: file.mana_max,
                    is_favorite,
                    playable: true,
                    load_status: 0, // StatusID.Ok
                    deletable: true,
                    path: Some(path),
                    appearance: Appearance {
                        hair: file.hair,
                        skin_variant: file.skin_variant as i32,
                        colors: [
                            file.hair_color,
                            file.skin_color,
                            file.eye_color,
                            file.shirt_color,
                            file.undershirt_color,
                            file.pants_color,
                            file.shoe_color,
                        ],
                        armor: std::array::from_fn(|i| file.armor[i].0),
                        dye: std::array::from_fn(|i| file.dye[i].0),
                        misc: file.misc,
                        hide_misc: file.hide_misc,
                        hair_dye: file.hair_dye,
                        hide_visible_accessory: file.hide_visible_accessory,
                        // A08-0377: the loadout rows' visual armor slots.
                        loadout_armor: std::array::from_fn(|i| {
                            let a = &file.loadouts[i].armor;
                            [
                                (a[0].0, a[0].3),
                                (a[1].0, a[1].3),
                                (a[2].0, a[2].3),
                                (a[10].0, a[10].3),
                                (a[11].0, a[11].3),
                                (a[12].0, a[12].3),
                            ]
                        }),
                    },
                    inv_favorites: file.inv_favorites,
                    // `Player.playTime` ticks and `LastPlayed`
                    // (`lastTimePlayerWasSaved`) ride the `.plr` tail
                    // (`player_file.rs:995`/`:221`); B3/B4.
                    play_time_ticks: file.play_time_ticks,
                    last_played: file.last_saved_binary,
                });
            }
        }
    }
    // `Main.LoadPlayers` ends with `PlayerList.Sort(PlayerListSortMethod)`
    // (`Main.cs:4244`), `data1.Name.CompareTo(data2.Name)` (`:4247-4250`) — the
    // culture-sensitive string compare; [`compare_names`] is the case-folded
    // stand-in (A08-0160), the same key `list_worlds` uses. The port's
    // fakes/session stand-ins have no source counterpart and stay prepended;
    // the disk cards take the source's name key (a11-save-02-9). The stable
    // sort stands in for `List.Sort`'s unstable introsort on duplicate names.
    disk.sort_by(|a, b| compare_names(&a.name, &b.name));
    if session
        .as_ref()
        .is_some_and(|s| disk.iter().any(|d| d.name == s.name))
    {
        session = None;
    }
    if let Some(session) = session {
        out.push(session);
    }
    out.extend(disk);
    out
}

/// `Main.EraseWorld` (`Main.cs:5056-5078`; 1.4.6.2 — the mode-9 Yes branch
/// calls it): when `!IsCloudSave` it moves only `Path`, `Path + ".bak"` and
/// `Path + ".bak2"`..`".bak9"` to the recycle bin inside a `try { ... } catch
/// { }` (`:5058-5078`) — a locked file never aborts the remaining moves and
/// the error is swallowed:
///
/// ```csharp
/// if (!WorldList[i].IsCloudSave)
/// {
///     Platform.Get<IPathService>().MoveToRecycleBin(WorldList[i].Path);
///     Platform.Get<IPathService>().MoveToRecycleBin(WorldList[i].Path + ".bak");
///     for (int j = 2; j <= 9; j++)
///         Platform.Get<IPathService>().MoveToRecycleBin(WorldList[i].Path + ".bak" + j);
/// }
/// ```
///
/// The recycle bin is the Windows shell's (`SHFileOperationW` with
/// `FOF_ALLOWUNDO`); other targets and a refused shell call fall back to a
/// plain delete. Deliberate deviations (the port has no cloud arm): besides
/// the vanilla set below,
/// `erase_world` also removes `<path>.trplayer`, `<path>.map` and its own
/// `<path>.trfav` favourite stand-in. Vanilla leaves both `.trplayer` and
/// `.map` alone (c2579):
///   * `<path>.trplayer` is the port's live-session sidecar (`persist.rs:1-6`,
///     versioned text beside the `.trwld`; vanilla keeps the live player in
///     `.plr`/memory only). Removing it with the world stops a same-named
///     replacement world from inheriting the erased world's live character
///     state (the counterpart of the `.trfav` K5-13 rule).
///   * `<path>.map` is the orphan shared map (vanilla keys `.map` per player,
///     `WorldMap.cs:234-243`; the plan-ordered drop recorded in
///     `docs/ANALYSIS.md`'s world-metadata deviations bullet).
///   * the per-character K5-7 carriers `<Players>/<plr-folder>/<world-stem>.map`
///     and `<world-stem>.trplayer` (`persist::map_path_for_player` /
///     `player_path_for_player`, A08-0161/A08-0162) are dropped too: vanilla
///     keys the map by the world id / keeps the live state in the `.plr`, so
///     an orphan can never match a same-named replacement; the stem-keyed port
///     files would otherwise be inherited by it for that character.
///   * `<path>.trfav` is the per-file replacement for the central
///     `LocalFavoriteData`, so dropping it with the world prevents a
///     same-named replacement from inheriting the star and the blocked delete
///     click (K5-13).
///
/// Missing files are ignored; the vanilla series (`.trwld`, `.bak`,
/// `.bak2`..`.bak9`) stops at the first error and returns it, mirroring the
/// single `try` that aborts the remaining moves and `LoadWorlds`
/// (`Main.cs:5058-5077`) — the caller's Err arm then keeps the card. The
/// port-only sidecars listed above are best-effort (their errors are
/// swallowed), as before.
pub fn erase_world(path: &Path) -> std::io::Result<()> {
    // `Main.cs:5058-5077`'s single `try { ... } catch { }`: the first failed
    // delete aborts the remaining moves and the re-list, so the error
    // propagates to the caller (its Err arm keeps the card).
    move_to_recycle_bin(path)?;
    // `Main.cs:5063-5067`: the `.bak` and `.bak2`..`.bak9` siblings ride the
    // same recycle-bin path.
    let sibling = |suffix: &str| {
        let mut s = path.as_os_str().to_os_string();
        s.push(suffix);
        PathBuf::from(s)
    };
    move_to_recycle_bin(&sibling(".bak"))?;
    for j in 2..=9 {
        move_to_recycle_bin(&sibling(&format!(".bak{j}")))?;
    }
    // Port-only sidecars (documented deviations): best-effort deletes, not
    // part of the vanilla series.
    let _ = delete_if_exists(&persist::player_path(path));
    let _ = delete_if_exists(&persist::map_path(path));
    // A08-0161/A08-0162: the live per-character K5-7 carriers
    // (`<Players>/<plr-folder>/<world-stem>.{trplayer,map}`) go with the world
    // too, so a same-named replacement cannot inherit them.
    delete_per_player_sidecars(path);
    crate::player_file::clear_favorite_entry(path);
    let _ = delete_if_exists(&path.with_extension("trfav"));
    Ok(())
}

/// A08-0161/A08-0162: drops the per-character sidecars
/// `<Players>/<plr-folder>/<world-stem>.trplayer` (`persist::player_path_for_player`,
/// the live-session player state) and `<world-stem>.map`
/// (`persist::map_path_for_player`, the K5-7 explored-map carrier) for every
/// character folder when the world lives in the standard `Worlds` directory —
/// `Players` is its sibling (`tr_core::save::default_players_dir`,
/// `Main.cs:1997`). Best-effort, like the legacy world-adjacent deletes above.
fn delete_per_player_sidecars(world: &Path) {
    let Some(worlds_dir) = world.parent() else {
        return;
    };
    if !worlds_dir
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("Worlds"))
    {
        return;
    }
    let Ok(entries) = std::fs::read_dir(worlds_dir.with_file_name("Players")) else {
        return;
    };
    let stem = world
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem.is_empty() {
        return;
    }
    for entry in entries.filter_map(|e| e.ok()) {
        let folder = entry.path();
        if folder.is_dir() {
            for ext in ["trplayer", "map"] {
                let _ = delete_if_exists(&folder.join(format!("{stem}.{ext}")));
            }
        }
    }
}

/// `IPathService.MoveToRecycleBin` (`Main.cs:5062-5066`,
/// `FileUtilities.cs:35`): on Windows `SHFileOperationW` with
/// `FOF_ALLOWUNDO` sends the file to the OS Recycle Bin (recoverable, as the
/// vanilla). A missing file is already gone (`Ok(())`); when the shell call
/// refuses (no recycle bin on that volume, ...) the file is deleted outright
/// — the port's old behaviour — and a locked file still reports its error.
#[cfg(windows)]
fn move_to_recycle_bin(path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    /// `SHFILEOPSTRUCTW` (`shellapi.h`): the natural `C` layout the Win32
    /// header declares (8-byte aligned on x64: `hwnd`, `wFunc`, `pFrom`, `pTo`,
    /// `fFlags`, `fAnyOperationsAborted`, `hNameMappings`,
    /// `lpszProgressTitle`). Reading its fields from a 1-byte-packed struct
    /// misreads `pFrom` at offset 16 as null, so the shell dereferences a null
    /// path and aborts (0xc0000005) — do NOT pack this struct.
    #[repr(C)]
    struct ShFileOpStructW {
        hwnd: *mut core::ffi::c_void,
        w_func: u32,
        p_from: *const u16,
        p_to: *const u16,
        f_flags: u16,
        f_any_operations_aborted: i32,
        h_name_mappings: *mut core::ffi::c_void,
        psz_progress_title: *const u16,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        /// `int SHFileOperationW(LPSHFILEOPSTRUCTW lpFileOp);` — 0 on success.
        unsafe fn SHFileOperationW(op: *mut ShFileOpStructW) -> i32;
    }

    const FO_DELETE: u32 = 0x0003;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    if !path.exists() {
        return Ok(());
    }
    // `pFrom` is a double-NUL-terminated list (`path\0\0`).
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide.push(0);
    let mut op = ShFileOpStructW {
        hwnd: std::ptr::null_mut(),
        w_func: FO_DELETE,
        p_from: wide.as_ptr(),
        p_to: std::ptr::null(),
        f_flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT,
        f_any_operations_aborted: 0,
        h_name_mappings: std::ptr::null_mut(),
        psz_progress_title: std::ptr::null(),
    };
    // SAFETY: `wide` outlives the call and holds the double-NUL-terminated
    // path; `op` is a live `SHFILEOPSTRUCTW` laid out to the shell's packed
    // declaration, and the shell keeps no pointer into either after returning.
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc == 0 && !path.exists() {
        return Ok(());
    }
    // The shell refused (no recycle bin on that volume, ...): delete outright.
    delete_if_exists(path)
}

/// Non-Windows: no Recycle Bin — delete outright (the port's old behaviour).
#[cfg(not(windows))]
fn move_to_recycle_bin(path: &Path) -> std::io::Result<()> {
    delete_if_exists(path)
}

/// `WorldFileData.Rename` -> `WorldGen.RenameWorld` -> `RenameWorldCallBack`
/// (`IO/WorldFileData.cs:444-453`, `WorldGen.cs:6721-6753`): `SetAsActive` +
/// `WorldFile.LoadWorld`, `Main.worldName = newName`, `WorldFile.SaveWorld(
/// resetTime: false, useTemps: true)`. The port's listing reads `.trwld`
/// (`list_worlds`), so the native container is the rename target: splice the
/// name header field in place (`save.rs:230-232` — u32 byte length + UTF-8,
/// at offset 20 after magic 8 + version 4 + seed 8, the same shape as the
/// `.plr` rename), then load the spliced container through the shared
/// `tr_core::save` parser and re-save it through the writer — the C#'s
/// `LoadWorld` + `SaveWorld` round-trip, so every world byte rides the save
/// path rather than only the header. `SaveWorld` writes
/// `DateTime.UtcNow.ToBinary()` as `LastPlayed` on every save
/// (`SaveWorldFlags`, `WorldFile.cs:1268`), so the rename restamps it too.
/// The file keeps its stem: the vanilla
/// `GetWorldPathFromName` move is the cloud-save path's
/// (`WorldFileData.cs:433`), and `RenameWorldCallBack` itself only rewrites
/// the loaded file. `false` when the header cannot be read (the C#'s
/// `WorldGen.loadFailed` arm re-lists without writing, `WorldGen.cs:6681-6689`)
/// or when the post-write validation/backup walk fails (A08-0018: the rename
/// saves through `WorldFile.SaveWorld` -> `InternalSaveWorld`, so it validates
/// the written file, rolls back on a bad write and rotates the `.bak` chain,
/// `WorldFile.cs:951-979`). `keep` is `Main.WorldRollingBackupsCountToKeep`
/// clamped to the 1..=9 chain, as in `App::save_world`.
pub fn rename_world(path: &Path, new_name: &str, keep: usize) -> bool {
    let Ok(raw) = std::fs::read(path) else {
        return false;
    };
    // The header-name splice: validate the listing header and rewrite only the
    // name field.
    let Some(spliced) = splice_trwld_name(&raw, new_name) else {
        return false;
    };
    // `WorldFile.LoadWorld` over the renamed header, then
    // `WorldFile.SaveWorld(resetTime: false, useTemps: true)`: parse the full
    // container (the name is already the new one) and write it back through
    // the shared saver.
    let Ok((mut world, side)) = tr_core::save::parse(&spliced) else {
        return false;
    };
    // `RenameWorldCallBack` saves through `WorldFile.SaveWorld(resetTime:
    // false, useTemps: true)` (`WorldGen.cs:6692`), whose
    // `SaveWorldHeader` -> `SaveWorldFlags` writes
    // `DateTime.UtcNow.ToBinary()` as `LastPlayed` (`WorldFile.cs:1267-1268`)
    // — never the loaded value. The `.trwld` writer persists
    // `world.last_played` in the v23 prefix (`save.rs:979`) and the identity
    // block (`:1332`), so the parsed old stamp is replaced before the re-save.
    world.last_played = tr_core::clock::utc_now_binary();
    if tr_core::save::save(path, &world, &side).is_err() {
        return false;
    }
    // A08-0018 / `WorldFile.cs:951-979`: `RenameWorldCallBack` saves via
    // `WorldFile.SaveWorld(resetTime: false, useTemps: true)` (`WorldGen.cs:6692`),
    // whose `InternalSaveWorld` re-reads the written file and validates it
    // (`:956-962`), restores the captured pre-write bytes on a bad write
    // (`:971-979`) and rotates the pre-rename file into the `.bak` chain on
    // success (`DoRollingBackups`, `:964-969`, `:982-1020`). `raw` is the
    // C# `array2` captured before the write.
    crate::app::saveglue::finish_world_write(path, keep.clamp(1, 9), Some(&raw), |b| {
        tr_core::save::parse(b).is_ok()
    })
}

/// The `.trwld` header-name splice [`rename_world`] runs — the same
/// read-modify-write shape as the `.plr` rename: validate the header prefix
/// the listing validates (`binio::read_trwld_header`), replace ONLY the name
/// field, keep every later byte (the tile body and the v7+ side sections).
fn splice_trwld_name(raw: &[u8], new_name: &str) -> Option<Vec<u8>> {
    let header = tr_core::binio::read_trwld_header(raw, tr_core::save::VERSION);
    if !header.valid {
        return None;
    }
    // `save.rs:227-232`: MAGIC(8) + VERSION(4) + seed(8), then the u32 name
    // length + the UTF-8 bytes.
    let mut r = tr_core::binio::Reader::new(raw);
    r.skip(8 + 4 + 8)?;
    let name_len = r.u32()? as usize;
    let name_start = r.pos();
    r.skip(name_len)?;
    let name_end = r.pos();
    let mut out = Vec::with_capacity(raw.len() + new_name.len());
    out.extend_from_slice(&raw[..name_start - 4]);
    out.extend_from_slice(&(new_name.len() as u32).to_le_bytes());
    out.extend_from_slice(new_name.as_bytes());
    out.extend_from_slice(&raw[name_end..]);
    Some(out)
}

/// `Main.ErasePlayer` (`Main.cs:5032-5054`) for a sidecar-backed entry:
/// recycles the file and its `.bak` (`:5034-5041` ->
/// `FileUtilities.Delete` -> `MoveToRecycleBin`, `FileUtilities.cs:23-37`,
/// A08-0164) and deletes the sibling directory named by the extensionless
/// path (`:5042-5053`) in TWO independent `try { ... } catch { }` blocks, so a
/// locked `.plr` never stops the other deletes; the caller re-lists
/// (`Main.LoadPlayers`, `:5049`). The port also drops its `<stem>.trfav`
/// star stand-in (K5-13, as `erase_world` does), or a same-named replacement
/// would inherit the star. The session/fake entries have nothing on disk —
/// `None` drops them from the list in memory only.
pub fn erase_player(path: Option<&Path>) -> std::io::Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let bak = {
        let mut s = path.as_os_str().to_os_string();
        s.push(".bak");
        PathBuf::from(s)
    };
    // `Main.cs:5034-5041`'s first `try { ... } catch { }`: the `.plr` delete
    // decides the outcome — a throw on it skips the `.bak` delete in the C#
    // block too, while a `.bak` throw is caught and swallowed, so a `.plr`
    // that is gone still drops the card (`a11-save-01-2`). `FileUtilities.Delete`
    // sends both to the OS Recycle Bin, the same helper `erase_world` uses
    // (A08-0164).
    let primary = move_to_recycle_bin(path);
    if primary.is_ok() {
        let _ = move_to_recycle_bin(&bak);
    }
    // `Main.cs:5042-5053`'s second, independent `try { ... } catch { }`.
    // `text = Path.Substring(0, Path.Length - 4)` — the path minus its
    // 4-code-unit extension (`Main.cs:5044`). .NET `Length` counts UTF-16 code
    // units, not Unicode scalars: a non-BMP path component costs two units, so
    // the cut is done in the same unit space (a cut through a surrogate leaves
    // U+FFFD, matching the lossy `Substring` walk elsewhere in this crate);
    // delete it only when it exists and does not end in '.' or a separator
    // (`:5045`, with '/' added for the port's separators).
    let units: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    let mut dir_err = None;
    if units.len() >= 4 {
        let stripped = String::from_utf16_lossy(&units[..units.len() - 4]);
        if let Some(last) = stripped.chars().last() {
            if last != '.' && last != '\\' && last != '/' {
                let dir = Path::new(&stripped);
                if dir.is_dir() {
                    // `Main.cs:5047-5053`: a `Directory.Delete` throw is caught
                    // before `LoadPlayers()`, so the card stays listed.
                    if let Err(e) = std::fs::remove_dir_all(dir) {
                        dir_err = Some(e);
                    }
                }
            }
        }
    }
    // K5-13: drop the central `favorites.json` entry (and the legacy
    // `<stem>.trfav` marker) so a same-named replacement cannot inherit the
    // star (the world side does the same in `erase_world`).
    crate::player_file::clear_favorite_entry(path);
    let _ = delete_if_exists(&path.with_extension("trfav"));
    // The card is dropped only when the primary delete succeeded (a locked
    // `.plr` keeps the entry) and the sibling-directory delete did not throw
    // (the C# `LoadPlayers` re-list, `Main.cs:5049`, is skipped when it does).
    primary.and_then(|()| match dir_err {
        Some(e) => Err(e),
        None => Ok(()),
    })
}

/// `FileUtilities.Delete`'s port-side shape: a missing file is already gone.
fn delete_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// `UICharacterSelect.UpdatePlayersList` (`UICharacterSelect.cs:146-157`):
/// `orderby x.IsFavorite descending, x.LastPlayed descending, x.Name,
/// x.GetFileName()` (`:149-151`). `LastPlayed` is live from the `.plr` tail
/// (`PlayerFileData.cs:38`), so the recency key sorts between favourite and
/// name; the last key is the path's file name (`FileData.GetFileName`,
/// `FileData.cs:32-34`), `None` (the session/fake entry) sorting first.
/// The `Name` and `GetFileName` keys go through the C# culture-sensitive
/// `String.CompareTo`; [`compare_names`] / [`compare_file_names`] are the
/// case-folded stand-in (A08-0160), the same key `list_worlds` uses;
/// non-ASCII collation stays unmodelled (`docs/ANALYSIS.md`'s "World metadata
/// stand-ins").
pub fn sort_players(players: &mut [PlayerEntry]) {
    players.sort_by(|a, b| {
        b.is_favorite
            .cmp(&a.is_favorite)
            .then_with(|| b.last_played.cmp(&a.last_played))
            .then_with(|| compare_names(&a.name, &b.name))
            .then_with(|| compare_file_names(&a.path, &b.path))
    });
}

/// `UIWorldSelect.UpdateWorldsList` (`UIWorldSelect.cs:153-166`):
/// `OrderByDescending(CanWorldBeJoinedByActivePlayer)
/// .ThenByDescending(IsNewlyGenerated).ThenByDescending(x.IsFavorite)
/// .ThenByDescending(HasWorldBeenPlayedByActivePlayer)
/// .ThenByDescending(x.LastPlayed).ThenBy(x.Name).ThenBy(x.GetFileName())`.
/// K5-10: the newly-generated key is live (`UIWorldSelect.cs:168-175`).
/// `LastPlayed` is live since the v23 header prefix carries the dates
/// (`WorldFile.cs:1251`; a pre-v23 entry gets the C# `LastWriteTimeUtc`
/// fallback from `world_entry`), so the chain matches the source exactly.
/// The filename tie-break compares the path's file name (`FileData.GetFileName`,
/// `FileData.cs:32-34`); `None` (a fake entry) sorts first, keeping the
/// prepend order on ties. The `Name` and `GetFileName` keys use
/// [`compare_names`] / [`compare_file_names`] — the case-folded stand-in for
/// the C# culture-sensitive `String.CompareTo` (A08-0160); non-ASCII
/// collation stays unmodelled (`docs/ANALYSIS.md`'s "World metadata
/// stand-ins").
pub fn sort_worlds(worlds: &mut [WorldEntry], active_is_creative: bool) {
    worlds.sort_by(|a, b| {
        joinable_by_creative(active_is_creative, b.difficulty)
            .cmp(&joinable_by_creative(active_is_creative, a.difficulty))
            .then_with(|| b.newly_generated.cmp(&a.newly_generated))
            .then_with(|| b.is_favorite.cmp(&a.is_favorite))
            .then_with(|| b.has_been_played.cmp(&a.has_been_played))
            .then_with(|| b.last_played.cmp(&a.last_played))
            .then_with(|| compare_names(&a.name, &b.name))
            .then_with(|| compare_file_names(&a.path, &b.path))
    });
}

/// `UIWorldSelect.CanWorldBeJoinedByActivePlayer`
/// (`UIWorldSelect.cs:177-180`): `Main.ActivePlayerFileData.Player.difficulty
/// == 3 == (file.GameMode == 3)` — the active player's Journey flag must match
/// the world's. Private helper of [`sort_worlds`]; the card-facing
/// `world_select::joinable` lands with Task 4.
fn joinable_by_creative(active_is_creative: bool, world_game_mode: u8) -> bool {
    active_is_creative == (world_game_mode == 3)
}

/// `FileData.GetFileName` (`FileData.cs:32-34`) — the path's final component;
/// `None` for the port's disk-less entries.
fn file_name(path: &Option<PathBuf>) -> Option<&OsStr> {
    path.as_deref().and_then(Path::file_name)
}

/// A08-0160: the `GetFileName()` tie-break under the C# culture-sensitive
/// `ThenBy(x => x.GetFileName())` string compare — [`compare_names`] over the
/// lossy UTF-8 final component, `None` (disk-less entries) still first.
fn compare_file_names(a: &Option<PathBuf>, b: &Option<PathBuf>) -> std::cmp::Ordering {
    match (file_name(a), file_name(b)) {
        (Some(a), Some(b)) => compare_names(&a.to_string_lossy(), &b.to_string_lossy()),
        (a, b) => a.cmp(&b),
    }
}

/// The damaged-file fallback name of `Player.LoadPlayer`'s catch
/// (`Player.cs:55830-55846`, the split at `:55841-55842`):
/// `array[array.Length - 1].Split('.')[0]` — the
/// filename up to its first dot (`"hero.v2.plr"` -> `"hero"`), not the
/// [`Path::file_stem`] `"hero.v2"`.
fn player_stem_name(path: &Path) -> String {
    let last = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    last.split('.').next().unwrap_or(last.as_str()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::World;

    fn temp_dir(name: &str) -> PathBuf {
        crate::test_world_helpers::test_scratch(&format!("savelist-{name}"))
    }

    fn player(name: &str, favorite: bool, life_max: i32) -> PlayerEntry {
        PlayerEntry {
            name: name.into(),
            difficulty: 0,
            life_max,
            mana_max: 20,
            is_favorite: favorite,
            playable: true,
            load_status: 0,
            deletable: true,
            path: None,
            appearance: Appearance::default(),
            inv_favorites: 0,
            play_time_ticks: 0,
            last_played: 0,
        }
    }

    fn world(name: &str, difficulty: u8, favorite: bool, played: bool) -> WorldEntry {
        WorldEntry {
            name: name.into(),
            difficulty,
            size_id: 0,
            is_favorite: favorite,
            valid: true,
            has_been_played: played,
            ..WorldEntry::default()
        }
    }

    /// Writes a real `.trwld` through the port's own saver.
    fn write_world(path: &Path, name: &str, width: i32, height: i32) {
        tr_core::save::save(path, &World::new(name.into(), width, height), &tr_core::save::WorldSide::default()).unwrap();
    }

    /// Hand-writes a `tr_core::save` header (magic, version, seed, name,
    /// width, height and the fixed v2 metadata through the importance length)
    /// followed by junk, without building the tile body — exactly what the
    /// listing reads.
    fn write_header_only(path: &Path, name: &str, width: i32, height: i32) {
        write_header_only_with_seed(path, name, width, height, 0);
    }

    /// [`write_header_only`] with an explicit u64 generation seed
    /// (`save.rs:941`).
    fn write_header_only_with_seed(
        path: &Path,
        name: &str,
        width: i32,
        height: i32,
        seed: u64,
    ) {
        let mut buf = Vec::new();
        buf.extend_from_slice(tr_core::binio::TRWLD_MAGIC);
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&seed.to_le_bytes());
        buf.extend_from_slice(&(name.len() as u32).to_le_bytes());
        buf.extend_from_slice(name.as_bytes());
        buf.extend_from_slice(&width.to_le_bytes());
        buf.extend_from_slice(&height.to_le_bytes());
        // A08-0380: the rest of the v2 fixed header `read_trwld_header` now
        // validates (`save.rs:2081-2095`): spawn_x/spawn_y, world_surface,
        // rock_layer, time, day_time, v2 moon pair, u32 importance length.
        buf.extend_from_slice(&0i32.to_le_bytes()); // spawn_x
        buf.extend_from_slice(&0i32.to_le_bytes()); // spawn_y
        buf.extend_from_slice(&0f64.to_le_bytes()); // world_surface
        buf.extend_from_slice(&0f64.to_le_bytes()); // rock_layer
        buf.extend_from_slice(&0f64.to_le_bytes()); // time
        buf.push(0); // day_time
        buf.extend_from_slice(&[0, 0]); // moon_type, moon_phase (v2)
        buf.extend_from_slice(&0u32.to_le_bytes()); // imp_len
        buf.extend_from_slice(b"junk tail");
        std::fs::write(path, buf).unwrap();
    }

    // --- The world-card rename (research/19 M1 twin, W4-f22) ------------------

    #[test]
    fn rename_world_rewrites_the_header_name_and_the_relist_reads_it() {
        // `WorldGen.RenameWorldCallBack` (`WorldGen.cs:6691-6692`): load,
        // `Main.worldName = newName`, `WorldFile.SaveWorld(resetTime: false,
        // useTemps: true)` — the file keeps its stem and the re-list reads the
        // rewritten header. `SaveWorldHeader` -> `SaveWorldFlags` writes
        // `DateTime.UtcNow.ToBinary()` as `LastPlayed` on every save
        // (`WorldFile.cs:1251`, `:1268`), so the rename replaces the stale
        // stamp too. The tile body rides through unchanged (the full parse
        // still succeeds).
        let dir = temp_dir("rename-world");
        let path = dir.join("alpha.trwld");
        let mut saved = World::new("Alpha".into(), 64, 48);
        saved.last_played = 42; // stale stamp: the rename save must replace it
        tr_core::save::save(&path, &saved, &tr_core::save::WorldSide::default()).unwrap();
        let before = tr_core::clock::utc_now_binary();
        assert!(rename_world(&path, "Renamed Realm", 2));
        let after = tr_core::clock::utc_now_binary();
        let listed = list_worlds(&dir, 0, None);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Renamed Realm");
        assert!(listed[0].valid);
        assert!(
            listed[0].last_played >= before && listed[0].last_played <= after,
            "the rename save stamps UtcNow as LastPlayed (`WorldFile.cs:1268`): {} not in {before}..={after}",
            listed[0].last_played
        );
        // The whole file still parses — only the header name and LastPlayed
        // changed.
        let raw = std::fs::read(&path).unwrap();
        let (world, _side) = tr_core::save::parse(&raw).unwrap();
        assert_eq!(world.name, "Renamed Realm");
        assert_eq!((world.width, world.height), (64, 48));
        assert_eq!(world.last_played, listed[0].last_played);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_world_splice_keeps_every_byte_past_the_name_field() {
        // The header-only witness: magic/version/seed before the name and the
        // whole tail after it are byte-identical; only the u32 length + the
        // name bytes change.
        let dir = temp_dir("rename-world-splice");
        let path = dir.join("mid.trwld");
        write_header_only(&path, "Mid", 6400, 1800);
        let raw = std::fs::read(&path).unwrap();
        let spliced = splice_trwld_name(&raw, "A Longer World Name").unwrap();
        assert_eq!(&spliced[..20], &raw[..20]); // magic 8 + version 4 + seed 8
        let old_len = u32::from_le_bytes(raw[20..24].try_into().unwrap()) as usize;
        let new_len = u32::from_le_bytes(spliced[20..24].try_into().unwrap()) as usize;
        assert_eq!(new_len, "A Longer World Name".len());
        assert_eq!(&spliced[24 + new_len..], &raw[24 + old_len..]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_world_refuses_an_invalid_header_and_a_missing_file() {
        // The `WorldGen.loadFailed` arm (`WorldGen.cs:6681-6689`): no write,
        // the caller re-lists. Garbage and a missing path both answer false.
        let dir = temp_dir("rename-world-bad");
        let path = dir.join("junk.trwld");
        std::fs::write(&path, b"not a world at all").unwrap();
        assert!(!rename_world(&path, "X", 2));
        assert_eq!(std::fs::read(&path).unwrap(), b"not a world at all");
        assert!(!rename_world(&dir.join("absent.trwld"), "X", 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a08_0018_rename_world_validates_and_rotates_the_backup_chain() {
        // A08-0018 / `WorldGen.cs:6692` -> `WorldFile.SaveWorld(resetTime:
        // false, useTemps: true)` -> `InternalSaveWorld` (`WorldFile.cs:951-979`):
        // the rename write is validated and the captured pre-rename bytes are
        // rolled into `.bak`; a second rename shifts `.bak` to `.bak2` and
        // writes the new pre-image into `.bak` (`DoRollingBackups`,
        // `:982-1020`).
        let dir = temp_dir("a08-0018-rename-backups");
        let path = dir.join("alpha.trwld");
        tr_core::save::save(
            &path,
            &World::new("Alpha".into(), 64, 48),
            &tr_core::save::WorldSide::default(),
        )
        .unwrap();
        let raw0 = std::fs::read(&path).unwrap();
        assert!(rename_world(&path, "Beta", 2));
        let raw1 = std::fs::read(&path).unwrap();
        let bak = dir.join("alpha.trwld.bak");
        let bak2 = dir.join("alpha.trwld.bak2");
        assert_eq!(std::fs::read(&bak).unwrap(), raw0);
        assert!(!bak2.exists(), "only slot 1 is filled by the first rename");
        assert_eq!(tr_core::save::parse(&raw1).unwrap().0.name, "Beta");
        assert!(rename_world(&path, "Gamma", 2));
        assert_eq!(std::fs::read(&bak).unwrap(), raw1);
        assert_eq!(std::fs::read(&bak2).unwrap(), raw0);
        assert_eq!(
            tr_core::save::parse(&std::fs::read(&path).unwrap()).unwrap().0.name,
            "Gamma"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn size_buckets_match_the_vanilla_widths() {
        // `WorldFileData.SetWorldSize` (`:329-348`) matches the three exact
        // columns; every other width is Unknown (K5-14).
        assert_eq!(size_bucket(4200), 0);
        assert_eq!(size_bucket(6400), 1);
        assert_eq!(size_bucket(8400), 2);
        assert_eq!(size_bucket(1200), 3, "not an exact column -> Unknown");
        assert_eq!(size_bucket(4201), 3, "neighbour is not Small");
        assert_eq!(size_bucket(5000), 3, "custom width -> Unknown");
        assert_eq!(size_bucket(6401), 3, "neighbour is not Large");
        assert_eq!(size_bucket(9000), 3, "above 8400 is not Large");
        // `FromInvalidWorld`'s 1x1 size (`WorldFileData.cs:360`).
        assert_eq!(size_bucket(1), 3);
    }

    #[test]
    fn list_worlds_reads_the_trwld_headers() {
        let dir = temp_dir("tr-savelist-worlds");
        write_world(&dir.join("alpha.trwld"), "Alpha", 64, 48);
        // A garbage `.trwld` stays listed with `valid = false` and the stem
        // for a name (`WorldFileData.cs:360`).
        std::fs::write(dir.join("Beta.trwld"), b"not a world at all").unwrap();
        // Non-`.trwld` files are not listed (`Main.cs:4179`'s "*.wld" filter).
        std::fs::write(dir.join("notes.txt"), b"ignore").unwrap();
        // The atomic-write temp suffix (`save.rs:39`) is not a world either.
        std::fs::write(dir.join("alpha.trwld.tmp"), b"partial").unwrap();

        let worlds = list_worlds(&dir, 0, None);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Beta"], "name-sorted per :4197-4212");
        let alpha = &worlds[0];
        assert!(alpha.valid);
        assert_eq!(alpha.load_status, 0, "StatusID.Ok");
        assert_eq!(alpha.name, "Alpha");
        assert_eq!(alpha.size_id, size_bucket(64));
        // `WorldFileData.WorldSizeX`/`WorldSizeY` (`WorldFileData.cs:24-26`):
        // the exact header pair, not the bucket.
        assert_eq!((alpha.width, alpha.height), (64, 48));
        // `WorldFileData.SeedText` (`WorldFileData.cs:83`): the `.trwld`
        // prefix carries only the u64 seed, so the loader's decimal fallback
        // (`save.rs:1808-1810`) stands in.
        assert_eq!(alpha.seed_text, "0");
        // `WorldFileData.WorldGeneratorVersion` (`WorldFileData.cs:28`) /
        // `HasValidSeed` (`:103`) — the valid-header stand-in and its
        // `!= 0` seed condition (`UIWorldListItem.cs:126`).
        assert_eq!(alpha.generator_version, tr_core::wld::WORLD_GENERATOR_VERSION);
        assert!(alpha.has_seed);
        assert_eq!(
            alpha.path.as_deref(),
            Some(dir.join("alpha.trwld").as_path())
        );
        assert_eq!(alpha.difficulty, 0, "a fresh World::new is Classic");
        let beta = &worlds[1];
        assert!(!beta.valid, "garbage fails the header reader");
        assert_eq!(beta.load_status, 2, "StatusID.UnknownError");
        assert_eq!(beta.name, "Beta", "the stem stands in for the name");
        assert_eq!(beta.size_id, 3, "FromInvalidWorld's 1x1 size is Unknown");
        // `FromInvalidWorld` (`WorldFileData.cs:357-360`): `SetWorldSize(1, 1)`,
        // `SetSeedToEmpty`, `WorldGeneratorVersion = 0uL` -> no seed button.
        assert_eq!((beta.width, beta.height), (1, 1));
        assert!(beta.seed_text.is_empty(), "SetSeedToEmpty (`:357`)");
        assert_eq!(beta.generator_version, 0, "`0uL` (`:358`)");
        assert!(!beta.has_seed, "HasValidSeed is WorldGeneratorVersion != 0");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// c2574 — `WorldEntry` carries the exact `WorldSizeX`/`WorldSizeY` pair
    /// (`WorldFileData.cs:24-26`), the seed text (`:83`) and the generator
    /// version the `HasValidSeed` condition reads (`:103`,
    /// `UIWorldListItem.cs:126`). `GetFullSeedText` matches the exact vanilla
    /// pairs (`WorldFileData.cs:137-148`), so the width bucket alone is not
    /// enough (`4200x1300` is Small by `SetWorldSize`'s width switch but size
    /// code 0 in `GetFullSeedText`).
    #[test]
    fn list_worlds_carries_exact_size_seed_text_and_generator_version() {
        let dir = temp_dir("tr-savelist-extras");
        write_header_only_with_seed(&dir.join("medium.trwld"), "Medium", 6400, 1800, 987_654_321);
        write_header_only(&dir.join("odd.trwld"), "Odd", 4200, 1300);
        write_header_only(&dir.join("large.trwld"), "Large", 8400, 2400);

        let worlds = list_worlds(&dir, 0, None);
        assert_eq!(worlds.len(), 3);
        let medium = worlds.iter().find(|w| w.name == "Medium").expect("card");
        assert_eq!((medium.width, medium.height), (6400, 1800));
        assert_eq!(medium.size_id, 1, "Medium by width (`WorldFileData.cs:335`)");
        assert_eq!(medium.seed_text, "987654321", "the u64 seed's decimal text");
        assert_eq!(
            medium.generator_version,
            tr_core::wld::WORLD_GENERATOR_VERSION
        );
        assert!(medium.has_seed, "generator_version != 0");

        let odd = worlds.iter().find(|w| w.name == "Odd").expect("card");
        assert_eq!(
            (odd.width, odd.height),
            (4200, 1300),
            "the exact pair rides the entry"
        );
        assert_eq!(odd.size_id, 0, "SetWorldSize switches on width only (`:336-340`)");
        assert_ne!(
            (odd.width, odd.height),
            (4200, 1200),
            "not one of GetFullSeedText's exact pairs (`:137-148`)"
        );

        let large = worlds.iter().find(|w| w.name == "Large").expect("card");
        assert_eq!((large.width, large.height), (8400, 2400));
        assert_eq!(large.size_id, 2, "Large (`WorldFileData.cs:338-340`)");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A08-0176 — the literal `WorldFileData.SeedText` (`WorldFile.cs:1241`)
    /// rides the v23 trailer of a saved `.trwld`; the listing reads just that
    /// length-footered tail (no tile body) so a literal seed such as
    /// `getfixedboi` reaches the card hover/clipboard instead of the decimal
    /// u64 seed. A pre-v23/tail-less file keeps the decimal fallback.
    #[test]
    fn a08_0176_list_worlds_reads_the_literal_seed_text_from_the_v23_tail() {
        let dir = temp_dir("a08-0176-seed-tail");
        let path = dir.join("literal.trwld");
        let mut w = World::new("Literal".into(), 64, 48);
        w.set_seed_text("getfixedboi");
        tr_core::save::save(&path, &w, &tr_core::save::WorldSide::default()).unwrap();
        let listed = list_worlds(&dir, 0, None);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].seed_text, "getfixedboi");
        // A saved world with no literal seed text (v23 tail without the
        // appended section) still falls back to the u64 seed's decimal text.
        let plain_path = dir.join("plain.trwld");
        write_world(&plain_path, "Plain", 64, 48);
        // A header-only pre-v23 fixture (version 2 + junk tail): decimal too.
        write_header_only_with_seed(&dir.join("old.trwld"), "Old", 4200, 1200, 12345);
        let listed = list_worlds(&dir, 0, None);
        let plain = listed.iter().find(|e| e.name == "Plain").expect("plain card");
        assert_eq!(plain.seed_text, "0");
        let old = listed.iter().find(|e| e.name == "Old").expect("old card");
        assert_eq!(old.seed_text, "12345");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `WorldFileData.LoadStatus` (`WorldFileData.cs:34`) — the listing keeps
    /// the status `GetAllMetadata` assigns, so a header version past the
    /// writer's is `LaterVersion` (`WorldFile.cs:198-200`) while garbage is
    /// `UnknownError` (`:588-590`); both stay listed (a11-save-01-4).
    #[test]
    fn list_worlds_records_the_load_status() {
        let dir = temp_dir("tr-savelist-world-status");
        // The version word follows the magic; anything past `save::VERSION` is
        // a later version, not corruption.
        let mut future = Vec::new();
        future.extend_from_slice(tr_core::binio::TRWLD_MAGIC);
        future.extend_from_slice(&(tr_core::save::VERSION + 1).to_le_bytes());
        std::fs::write(dir.join("future.trwld"), future).unwrap();
        std::fs::write(dir.join("junk.trwld"), b"not a world").unwrap();
        let worlds = list_worlds(&dir, 0, None);
        let future = worlds.iter().find(|w| w.name == "future").expect("card");
        assert_eq!(future.load_status, 1, "StatusID.LaterVersion");
        assert!(!future.valid);
        let junk = worlds.iter().find(|w| w.name == "junk").expect("card");
        assert_eq!(junk.load_status, 2, "StatusID.UnknownError");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// c2575 — `WorldFileData.FromInvalidWorld` always names the card from the
    /// file stem (`GetFileName(path, includeExtension: false)`,
    /// `WorldFileData.cs:365`), even when the prefix parsed a name before a
    /// later guard failed (`width = 0` here). The partial header name must not
    /// leak into the listed entry.
    #[test]
    fn invalid_world_uses_the_file_stem_not_the_partial_header_name() {
        let dir = temp_dir("tr-savelist-invalid-name");
        write_header_only(&dir.join("stemname.trwld"), "Partial", 0, 1800);
        let worlds = list_worlds(&dir, 0, None);
        assert_eq!(worlds.len(), 1);
        let card = &worlds[0];
        assert!(!card.valid);
        assert_eq!(card.load_status, 2, "StatusID.UnknownError");
        assert_eq!(
            card.name, "stemname",
            "FromInvalidWorld uses the file stem (`WorldFileData.cs:365`)"
        );
        assert_eq!((card.width, card.height), (1, 1), "SetWorldSize(1, 1) (`:360`)");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn list_worlds_reads_the_v23_creation_and_last_played_dates() {
        // W5 worldselect: the v23 fixed prefix duplicates the `WorldFileData`
        // dates (`WorldFile.cs:1267-1268`), so the card's "Created:" text and
        // the `LastPlayed` sort key come from the header, not the filesystem.
        let dir = temp_dir("tr-savelist-dates");
        let created = 0x48DF_4506_E391_C000u64 as i64; // 2026-11-18T00:00:00Z
        let played = created + 10_000_000; // +1 s of ticks
        let mut world = World::new("Dated".into(), 64, 48);
        world.creation_time = created;
        world.last_played = played;
        tr_core::save::save(
            &dir.join("dated.trwld"),
            &world,
            &tr_core::save::WorldSide::default(),
        )
        .unwrap();
        let worlds = list_worlds(&dir, 0, None);
        let card = worlds.iter().find(|w| w.name == "Dated").expect("card");
        assert!(card.valid);
        assert_eq!(card.creation_time, created);
        assert_eq!(card.last_played, played);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn w5_sort_worlds_orders_by_last_played_descending() {
        // `UIWorldSelect.cs:158`: `.ThenByDescending(x => x.LastPlayed)`
        // sits after the played key and before the name. Same name + same
        // played flags exercises only the recency key.
        let mut worlds = vec![
            WorldEntry {
                name: "Same".into(),
                valid: true,
                last_played: 10,
                ..WorldEntry::default()
            },
            WorldEntry {
                name: "Same".into(),
                valid: true,
                last_played: 30,
                ..WorldEntry::default()
            },
            WorldEntry {
                name: "Same".into(),
                valid: true,
                last_played: 20,
                ..WorldEntry::default()
            },
        ];
        sort_worlds(&mut worlds, false);
        let stamps: Vec<i64> = worlds.iter().map(|w| w.last_played).collect();
        assert_eq!(stamps, vec![30, 20, 10], "newest world first");
    }

    #[test]
    fn list_worlds_reads_the_persisted_game_mode() {
        // K5-1: the v19 `.trwld` stores `Main.GameMode`, so an Expert world's
        // card is Expert (not Classic) after a save/re-list.
        let dir = temp_dir("tr-savelist-gamemode");
        let mut expert = World::new("Expert".into(), 64, 48);
        expert.game_mode = 1;
        tr_core::save::save(&dir.join("expert.trwld"), &expert, &tr_core::save::WorldSide::default())
            .unwrap();
        let mut journey = World::new("Journey".into(), 64, 48);
        journey.game_mode = 3;
        tr_core::save::save(&dir.join("journey.trwld"), &journey, &tr_core::save::WorldSide::default())
            .unwrap();
        let worlds = list_worlds(&dir, 0, None);
        let expert_card = worlds.iter().find(|w| w.name == "Expert").expect("expert");
        let journey_card = worlds.iter().find(|w| w.name == "Journey").expect("journey");
        assert!(expert_card.valid && journey_card.valid);
        assert_eq!(expert_card.difficulty, 1, "the Expert card is Expert");
        assert_eq!(journey_card.difficulty, 3, "the Journey card is Journey");
        // The Journey join gate sees a Journey world (`UIWorldSelect.cs:177-180`).
        assert!(crate::ui::world_select::joinable(3, journey_card.difficulty));
        assert!(!crate::ui::world_select::joinable(3, expert_card.difficulty));

        // A pre-v19 payload (the writer's stream with the GameMode field
        // removed and the version patched) reads Classic.
        let separate = temp_dir("tr-savelist-gamemode-old");
        let bytes = std::fs::read(dir.join("expert.trwld")).unwrap();
        let mut old = bytes.clone();
        crate::test_world_helpers::downgrade_trwld_to(&mut old, 18);
        std::fs::write(separate.join("old.trwld"), old).unwrap();
        let old_card = &list_worlds(&separate, 0, None)[0];
        assert!(old_card.valid);
        assert_eq!(old_card.difficulty, 0, "a pre-v19 file loads Classic");
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&separate).unwrap();
    }

    #[test]
    fn list_worlds_flags_the_sidecars() {
        let dir = temp_dir("tr-savelist-flags");
        // A 6400-wide header parses without building the tile body.
        write_header_only(&dir.join("mid.trwld"), "Mid", 6400, 1800);
        std::fs::write(dir.join("mid.map"), b"explored").unwrap();
        std::fs::write(dir.join("mid.trfav"), b"").unwrap();

        let worlds = list_worlds(&dir, 0, None);
        assert_eq!(worlds.len(), 1);
        let mid = &worlds[0];
        assert!(mid.valid);
        assert_eq!(mid.size_id, 1, "6400 is the Medium bucket (`WorldFileData.cs:341-343`)");
        assert!(mid.has_been_played, "the `.map` sidecar exists");
        assert!(mid.is_favorite, "the `.trfav` marker exists");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// K5-7 - `HasWorldBeenPlayedByActivePlayer` reads the map in the ACTIVE
    /// PLAYER's folder (`WorldMap.TryGetMapPath`, `WorldMap.cs:234-243`), so a
    /// world one character explored is not "Played" for another. The legacy
    /// shared `<world>.map` stays the no-player fallback and never leaks into
    /// a selected player's view (the pre-K5-7 bug).
    ///
    /// The vanilla name is `<MapFileName>.map`: the `UniqueId` for
    /// `UseGuidAsMapName` worlds (a `World::new` world stamps
    /// `WORLD_GENERATOR_VERSION >= 777389080577`, `WorldFileData.cs:105-117`)
    /// with the `<WorldId>.map` fallback, the numeric `WorldId` otherwise. The
    /// identity rides the post-tile v18 block (`save.rs:1390-1396`), so the
    /// listing resolves it from the real container; the port's stem carrier
    /// stays only as a fallback.
    #[test]
    fn k5_7_the_played_flag_is_per_active_player() {
        let dir = temp_dir("tr-savelist-perplayer");
        let mid_path = dir.join("mid.trwld");
        let mid = World::new("Mid".into(), 64, 48);
        tr_core::save::save(&mid_path, &mid, &tr_core::save::WorldSide::default()).unwrap();
        let players = dir.join("Players");
        std::fs::create_dir_all(&players).unwrap();
        // The `.plr` paths the C# `playerFileData.Path` carries (`Substring(0,
        // Length - 4)` drops the 4-character `.plr`, `WorldMap.cs:236`).
        let p1 = players.join("P1.plr");
        let p2 = players.join("P2.plr");
        std::fs::write(&p1, b"").unwrap();
        std::fs::write(&p2, b"").unwrap();
        std::fs::create_dir_all(players.join("P1")).unwrap();
        let played = |worlds: &[WorldEntry], name: &str| {
            worlds
                .iter()
                .find(|w| w.name == name)
                .expect("card")
                .has_been_played
        };
        // `WorldFileData.MapFileName`: the `UniqueId` GUID for `mid`.
        let guid = tr_core::map::map_file_name(mid.world_id, mid.generator_version, &mid.unique_id);
        let guid_map = players.join("P1").join(format!("{guid}.map"));
        std::fs::write(&guid_map, b"explored").unwrap();
        assert!(
            played(&list_worlds(&dir, 0, Some(p1.as_path())), "Mid"),
            "P1 explored the world under the vanilla <MapFileName>.map name"
        );
        assert!(
            !played(&list_worlds(&dir, 0, Some(p2.as_path())), "Mid"),
            "P2 never did — the map is per player"
        );
        // `WorldMap.cs:238-241`: the `<WorldId>.map` fallback when the GUID
        // file is absent.
        let fallback_map = players.join("P1").join(format!("{}.map", mid.world_id));
        std::fs::rename(&guid_map, &fallback_map).unwrap();
        assert!(
            played(&list_worlds(&dir, 0, Some(p1.as_path())), "Mid"),
            "the <WorldId>.map fallback counts when the GUID map is absent"
        );
        // A pre-GUID-name world (`UseGuidAsMapName` false) resolves to its
        // numeric `WorldId` (`WorldFileData.cs:111-113`).
        let legacy_path = dir.join("legacy.trwld");
        let mut legacy = World::new("Legacy".into(), 64, 48);
        legacy.generator_version = 0;
        legacy.world_id = 77;
        tr_core::save::save(&legacy_path, &legacy, &tr_core::save::WorldSide::default()).unwrap();
        std::fs::write(players.join("P1/77.map"), b"explored").unwrap();
        let listed = list_worlds(&dir, 0, Some(p1.as_path()));
        assert!(played(&listed, "Legacy"), "legacy WorldId map counts");
        assert!(played(&listed, "Mid"), "the GUID-fallback map still counts");
        // The port's `<player folder>/<world stem>.map` carrier stays a
        // fallback for pre-fix saves; without any map the world is not played.
        std::fs::remove_file(&fallback_map).unwrap();
        assert!(
            !played(&list_worlds(&dir, 0, Some(p1.as_path())), "Mid"),
            "no vanilla map -> not played"
        );
        std::fs::write(players.join("P1/mid.map"), b"explored").unwrap();
        assert!(
            played(&list_worlds(&dir, 0, Some(p1.as_path())), "Mid"),
            "the stem carrier still counts as a fallback"
        );
        std::fs::write(dir.join("mid.map"), b"shared").unwrap();
        assert!(
            played(&list_worlds(&dir, 0, None), "Mid"),
            "the shared sidecar is the no-player fallback"
        );
        assert!(
            !played(&list_worlds(&dir, 0, Some(p2.as_path())), "Mid"),
            "the shared sidecar does not count for a selected player"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// K5-9/K5-10 — the v22 header carries the seed bitmask and the
    /// hardmode/evil/Moon-Lord flags the cards read without the tile body.
    #[test]
    fn k5_9_k5_10_the_v22_header_carries_the_listing_flags() {
        let dir = temp_dir("tr-savelist-v22flags");
        let mut w = World::new("Worthy".into(), 64, 48);
        w.game_mode = 2; // Master
        w.seeds = tr_core::seeds::SeedFlags::from(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        w.hard_mode = true;
        w.crimson = true;
        w.downed_moon_lord = true;
        tr_core::save::save(
            &dir.join("worthy.trwld"),
            &w,
            &tr_core::save::WorldSide::default(),
        )
        .unwrap();
        let card = &list_worlds(&dir, 0, None)[0];
        assert_eq!(card.difficulty, 2, "Master survives the header round trip");
        assert_ne!(card.seeds & tr_core::seeds::SeedFlags::FOR_THE_WORTHY, 0);
        assert!(card.hard_mode && card.crimson && card.defeated_moon_lord);
        // The card helpers read the same bits: Master + FTW -> Legendary.
        let flags = crate::ui::world_select::WorldIconFlags::from_entry(card);
        assert!(flags.ftw && flags.hardmode && !flags.corruption);
        assert_eq!(
            crate::ui::world_select::difficulty_text_with_ftw(card.difficulty, flags.ftw).0,
            crate::lang::text("UI.Legendary")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// K5-10 — the newly-generated key sorts BEFORE the favourite key
    /// (`UIWorldSelect.cs:156`).
    #[test]
    fn k5_10_newly_generated_sorts_before_favorite() {
        let mut fav = world("favorite", 0, true, false);
        let mut new = world("new", 0, false, false);
        new.newly_generated = true;
        let mut worlds = vec![fav.clone(), new.clone()];
        sort_worlds(&mut worlds, false);
        assert_eq!(worlds[0].name, "new", "newly-generated leads");
        // Without the new flag the favourite leads.
        new.newly_generated = false;
        fav.newly_generated = false;
        let mut worlds = vec![new, fav];
        sort_worlds(&mut worlds, false);
        assert_eq!(worlds[0].name, "favorite");
    }

    #[test]
    fn list_worlds_missing_dir_is_empty() {
        let dir = temp_dir("tr-savelist-nope");
        let missing = dir.join("absent");
        assert!(list_worlds(&missing, 0, None).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn list_worlds_prepends_the_fakes() {
        let dir = temp_dir("tr-savelist-fakeworlds");
        write_world(&dir.join("zeta.trwld"), "Zeta", 64, 48);
        let worlds = list_worlds(&dir, 2, None);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["World 1", "World 2", "Zeta"]);
        assert!(worlds[0].path.is_none() && worlds[0].valid);
        assert_eq!(worlds[0].size_id, 1, "the Medium default (`Main.cs:5152-5153`)");
        assert_eq!(
            (worlds[0].width, worlds[0].height),
            (6400, 1800),
            "the Medium exact pair (`WorldFileData.cs:141`)"
        );
        assert!(worlds[0].seed_text.is_empty());
        assert_eq!(worlds[0].generator_version, 0);
        assert!(!worlds[0].has_been_played && !worlds[0].is_favorite && !worlds[0].has_seed);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn list_players_session_fakes_and_garbage() {
        // `list_players(None, None, 0)` is the empty-list screenshot case.
        assert!(list_players(None, None, 0).is_empty());
        // The session entry passes through unchanged.
        let session = PlayerEntry {
            name: "Hero".into(),
            difficulty: 0,
            life_max: 100,
            mana_max: 20,
            is_favorite: false,
            playable: true,
            load_status: 0,
            deletable: false,
            path: None,
            appearance: Appearance::default(),
            inv_favorites: 0,
            play_time_ticks: 0,
            last_played: 0,
        };
        assert_eq!(
            list_players(None, Some(session.clone()), 0),
            vec![session.clone()]
        );
        // `fake_count > 0` prepends `Player 1..n`, deletable per the plan.
        let fakes = list_players(None, None, 2);
        assert_eq!(
            fakes.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            vec!["Player 1", "Player 2"]
        );
        assert!(fakes.iter().all(|p| p.deletable && p.playable));
        assert_eq!(fakes[0].difficulty, 0);
        assert_eq!((fakes[0].life_max, fakes[0].mana_max), (100, 20));
        // Fakes go in front of the session entry.
        let mixed = list_players(None, Some(session.clone()), 1);
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0].name, "Player 1");
        assert_eq!(mixed[1], session);
        // An unreadable `.plr` lists as the gray `UnknownError` card: the
        // `LoadPlayer` catch builds a placeholder (`Player.cs:55833-55845`)
        // that `GetFileData` still returns (`:56595-56610`).
        let dir = temp_dir("tr-savelist-players");
        std::fs::write(dir.join("somebody.plr"), b"unreadable").unwrap();
        let damaged = list_players(Some(&dir), None, 0);
        assert_eq!(damaged.len(), 1);
        assert_eq!(damaged[0].name, "somebody");
        assert_eq!(damaged[0].load_status, 2, "StatusID.UnknownError");
        assert!(!damaged[0].playable && damaged[0].deletable);
        // A missing player directory is not an error either.
        let missing = dir.join("absent-players");
        assert!(list_players(Some(&missing), None, 0).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// c2576 — `Player.LoadPlayer`'s catch accepts the name read from a corrupt
    /// file only while `player.name.Length <= nameLen` (20, `Player.cs:1422`,
    /// `:55835-55842`); an over-long name falls back to the path-derived name
    /// (`array[last].Split('.')[0]`). The name is read from the decrypted
    /// prologue, then the body is cut so `read_player_file` still fails.
    #[test]
    fn corrupt_player_overlong_name_falls_back_to_the_stem() {
        let dir = temp_dir("tr-savelist-player-name-len");
        let cut_after_name = |path: &Path| {
            let raw = std::fs::read(path).unwrap();
            let plain = crate::player_file::cbc_decrypt(&raw);
            // version(4) + FileMetadata(20) + 7-bit string length + name bytes.
            let name_len = plain[4 + 20] as usize;
            let end = 4 + 20 + 1 + name_len;
            std::fs::write(path, crate::player_file::cbc_encrypt(&plain[..end])).unwrap();
        };
        let long = dir.join("longname.plr");
        write_plr(&long, &"A".repeat(25));
        cut_after_name(&long);
        let ok = dir.join("okname.plr");
        write_plr(&ok, &"B".repeat(20));
        cut_after_name(&ok);

        let listed = list_players(Some(&dir), None, 0);
        assert_eq!(listed.len(), 2);
        let long_card = listed
            .iter()
            .find(|p| p.path.as_deref() == Some(long.as_path()))
            .expect("card");
        assert_eq!(long_card.load_status, 2, "StatusID.UnknownError");
        assert_eq!(
            long_card.name, "longname",
            "over-long name rejected (`Player.cs:55835`)"
        );
        let ok_card = listed
            .iter()
            .find(|p| p.path.as_deref() == Some(ok.as_path()))
            .expect("card");
        assert_eq!(ok_card.load_status, 2);
        assert_eq!(
            ok_card.name,
            "B".repeat(20),
            "nameLen 20 accepted (`Player.cs:55835`)"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn list_players_reads_real_plr_files() {
        // The saved character lists through the port's own `.plr` reader
        // (`Main.LoadPlayers`' `GetFileData` hop); a corrupt file lists as the
        // gray `UnknownError` card (`Player.cs:55830-55843`), and a same-named
        // session stand-in yields to the disk card.
        let dir = temp_dir("tr-savelist-plr-read");
        let mut inventory = [(0i32, 0i32, 0u8); 58];
        inventory[0] = (3507, 1, 0);
        let file = crate::player_file::PlayerFileWrite {
            name: "Belsin".into(),
            difficulty: 2,
            skin_variant: 0,
            hair: 3,
            life: 400,
            life_max: 400,
            mana: 100,
            mana_max: 100,
            ate_artisan_bread: false,
            used_aegis_crystal: false,
            used_arcane_crystal: false,
            used_galaxy_pearl: false,
            used_gummy_worm: false,
            used_ambrosia: false,
            hair_color: [215, 90, 55],
            skin_color: [255, 125, 90],
            eye_color: [105, 90, 75],
            shirt_color: [175, 165, 140],
            undershirt_color: [160, 180, 215],
            pants_color: [255, 230, 175],
            shoe_color: [160, 105, 60],
            inventory,
            inv_favorites: 0,
            used_aegis_fruit: false,
            last_saved_binary: 0,
            ..Default::default()
        };
        crate::player_file::write_player_file(&dir.join("Belsin.plr"), &file).unwrap();
        std::fs::write(dir.join("junk.plr"), b"garbage").unwrap();

        let listed = list_players(Some(&dir), None, 0);
        assert_eq!(listed.len(), 2, "the readable file + the gray corrupt card");
        assert_eq!(listed[0].name, "Belsin");
        // `junk.plr` is the `UnknownError` placeholder (`Player.cs:55833-55845`).
        assert_eq!(listed[1].name, "junk");
        assert_eq!(listed[1].load_status, 2);
        assert!(!listed[1].playable);
        assert_eq!(listed[0].difficulty, 2);
        assert_eq!((listed[0].life_max, listed[0].mana_max), (400, 100));
        assert!(listed[0].playable && listed[0].deletable);
        assert_eq!(
            listed[0].path.as_deref().and_then(Path::file_name),
            Some(std::ffi::OsStr::new("Belsin.plr"))
        );

        // The same-named session entry drops; the disk card (deletable, like
        // vanilla after `CreateAndSave`) stays.
        let session = PlayerEntry {
            name: "Belsin".into(),
            difficulty: 0,
            life_max: 100,
            mana_max: 20,
            is_favorite: false,
            playable: true,
            load_status: 0,
            deletable: false,
            path: None,
            appearance: Appearance::default(),
            inv_favorites: 0,
            play_time_ticks: 0,
            last_played: 0,
        };
        let replaced = list_players(Some(&dir), Some(session.clone()), 0);
        assert_eq!(replaced.len(), 2);
        assert!(replaced[0].deletable && replaced[0].path.is_some());

        // A different-named session entry stays alongside.
        let mut other = session.clone();
        other.name = "Hero".into();
        let both = list_players(Some(&dir), Some(other), 0);
        assert_eq!(both.len(), 3);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A minimal real `.plr` through the port's own writer.
    fn write_plr(path: &Path, name: &str) {
        let mut inventory = [(0i32, 0i32, 0u8); 58];
        inventory[0] = (3507, 1, 0);
        let file = crate::player_file::PlayerFileWrite {
            name: name.into(),
            difficulty: 2,
            skin_variant: 0,
            hair: 3,
            life: 400,
            life_max: 400,
            mana: 100,
            mana_max: 100,
            ate_artisan_bread: false,
            used_aegis_crystal: false,
            used_arcane_crystal: false,
            used_galaxy_pearl: false,
            used_gummy_worm: false,
            used_ambrosia: false,
            hair_color: [215, 90, 55],
            skin_color: [255, 125, 90],
            eye_color: [105, 90, 75],
            shirt_color: [175, 165, 140],
            undershirt_color: [160, 180, 215],
            pants_color: [255, 230, 175],
            shoe_color: [160, 105, 60],
            inventory,
            inv_favorites: 0,
            used_aegis_fruit: false,
            last_saved_binary: 0,
            ..Default::default()
        };
        crate::player_file::write_player_file(path, &file).unwrap();
    }

    /// The character favourite rides the central `SavePath/favorites.json`
    /// (`FavoritesFile`, `Main.cs:368`), not the `.plr`'s dead metadata bit:
    /// `IO/FavoritesFile.SaveFavorite` writes the JSON map on the click
    /// (`IO/FavoritesFile.cs:27-36`), which is why a `.plr` re-save cannot
    /// clear the star (A8/F3).
    #[test]
    fn the_player_favourite_marker_survives_a_resave_and_reads_back() {
        let dir = temp_dir("tr-savelist-player-fav");
        let path = dir.join("Belsin.plr");
        write_plr(&path, "Belsin");
        write_plr(&dir.join("Aaron.plr"), "Aaron");

        // Fresh files: the writer emits flags 0 (`player_file.rs`'s metadata),
        // so no card is starred and the disk cards are name-sorted by
        // `Main.PlayerListSortMethod` (`Main.cs:4244-4250`).
        let fresh = list_players(Some(&dir), None, 0);
        assert_eq!(fresh.len(), 2);
        assert!(fresh.iter().all(|p| !p.is_favorite));
        assert_eq!(fresh[0].name, "Aaron");

        // The star click's write (`app/flow.rs`'s `set_favorite_marker` call).
        crate::player_file::set_favorite_marker(&path, true).unwrap();
        assert_eq!(
            crate::player_file::favorites_file_path(&path),
            dir.join("favorites.json"),
            "the store is the central `SavePath/favorites.json` (`Main.cs:368`)"
        );
        let json = std::fs::read_to_string(dir.join("favorites.json")).expect("favorites.json");
        assert!(
            json.contains("\"Player\"") && json.contains("\"Belsin.plr\": true"),
            "SaveFavorite wrote the C# map entry: {json}"
        );
        assert!(!crate::player_file::favorite_marker_path(&path).exists());
        let listed = list_players(Some(&dir), None, 0);
        let belsin = listed.iter().find(|p| p.name == "Belsin").expect("card");
        assert!(belsin.is_favorite, "the star came back from favorites.json");

        // A full `.plr` re-save rebuilds the metadata from zero — the star
        // must not go with it, because the carrier is the sibling file.
        write_plr(&path, "Belsin");
        let mut relisted = list_players(Some(&dir), None, 0);
        assert!(
            relisted
                .iter()
                .find(|p| p.name == "Belsin")
                .expect("card")
                .is_favorite,
            "re-saving the character keeps the star"
        );

        // `orderby IsFavorite descending, ... Name` (`UICharacterSelect.cs:150`)
        // over the disk cards: the starred Belsin jumps ahead of Aaron.
        sort_players(&mut relisted);
        assert_eq!(relisted[0].name, "Belsin");
        assert_eq!(relisted[1].name, "Aaron");

        // Un-favourite flips the JSON entry to false, and the next listing
        // drops the star.
        crate::player_file::set_favorite_marker(&path, false).unwrap();
        let json = std::fs::read_to_string(dir.join("favorites.json")).expect("favorites.json");
        assert!(json.contains("\"Belsin.plr\": false"), "{json}");
        assert!(!crate::player_file::favorite_marker_path(&path).exists());
        assert!(list_players(Some(&dir), None, 0)
            .iter()
            .all(|p| !p.is_favorite));
        // Removing an absent entry is a no-op, not an error.
        crate::player_file::set_favorite_marker(&path, false).unwrap();

        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `Main.EraseWorld` (`Main.cs:5056-5078`, 1.4.6.2) recycles only the
    /// world file, `.bak` and `.bak2..9`; it never touches `<path>.trplayer`
    /// or `<path>.map`. Port deviation witness (c2579): besides the recycled
    /// vanilla set the port also drops its own `.trplayer` live-session
    /// sidecar, the orphan shared `.map` and the per-file `.trfav` star
    /// stand-in — all deliberate deviations documented on [`erase_world`].
    #[test]
    fn erase_world_removes_the_world_and_its_sidecars() {
        let dir = temp_dir("tr-savelist-erase");
        let world = dir.join("gone.trwld");
        write_world(&world, "Gone", 64, 48);
        // Port-only live-session sidecar (`persist.rs`), vanilla leaves none.
        std::fs::write(dir.join("gone.trplayer"), b"3\n1 1 100\n").unwrap();
        // The orphan shared map (vanilla keys maps per player).
        std::fs::write(dir.join("gone.map"), b"").unwrap();
        std::fs::write(dir.join("gone.trfav"), b"").unwrap();
        // `Main.cs:5063-5067`: the `.bak` and `.bak2..9` rotation siblings.
        std::fs::write(dir.join("gone.trwld.bak"), b"").unwrap();
        std::fs::write(dir.join("gone.trwld.bak2"), b"").unwrap();
        std::fs::write(dir.join("gone.trwld.bak9"), b"").unwrap();

        erase_world(&world).unwrap();
        assert!(!world.exists());
        assert!(!dir.join("gone.trwld.bak").exists());
        assert!(!dir.join("gone.trwld.bak2").exists());
        assert!(!dir.join("gone.trwld.bak9").exists());
        // Port deviation (c2579): the `.trplayer` live-session sidecar goes
        // with the world so a same-named replacement cannot inherit it.
        assert!(!dir.join("gone.trplayer").exists());
        assert!(!dir.join("gone.map").exists());
        // K5-13: the port's `<stem>.trfav` stands in for the central
        // `Main.LocalFavoriteData`; dropping it with the world stops a
        // same-named replacement from inheriting the star.
        assert!(!dir.join("gone.trfav").exists());
        // Missing files are ignored.
        erase_world(&world).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A08-0161: `erase_world` also drops the live per-character
    /// `<Players>/<plr-folder>/<world-stem>.trplayer` sidecar for every
    /// character folder (not only the legacy world-adjacent one), so a
    /// same-named replacement world cannot inherit the erased world's saved
    /// player state.
    #[test]
    fn a08_0161_erase_world_drops_per_player_trplayer_sidecars() {
        let root = temp_dir("a08-0161-erase-perplayer-trplayer");
        let worlds = root.join("Worlds");
        let alice = root.join("Players").join("Alice");
        let bob = root.join("Players").join("Bob");
        std::fs::create_dir_all(&worlds).unwrap();
        std::fs::create_dir_all(&alice).unwrap();
        std::fs::create_dir_all(&bob).unwrap();
        let world = worlds.join("gone.trwld");
        write_world(&world, "Gone", 64, 48);
        std::fs::write(alice.join("gone.trplayer"), b"state").unwrap();
        std::fs::write(bob.join("gone.trplayer"), b"state").unwrap();
        std::fs::write(bob.join("other.trplayer"), b"keep").unwrap();

        erase_world(&world).unwrap();
        assert!(!world.exists());
        assert!(
            !alice.join("gone.trplayer").exists(),
            "Alice's live sidecar of the erased world goes"
        );
        assert!(!bob.join("gone.trplayer").exists(), "Bob's too");
        assert!(
            bob.join("other.trplayer").exists(),
            "another world's sidecar stays"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A08-0162: `erase_world` also drops the K5-7 per-character
    /// `<Players>/<plr-folder>/<world-stem>.map` carrier, so `has_been_played`
    /// and `load_map` do not hand the erased world's explored map to a
    /// same-named replacement.
    #[test]
    fn a08_0162_erase_world_drops_per_player_map_sidecars() {
        let root = temp_dir("a08-0162-erase-perplayer-map");
        let worlds = root.join("Worlds");
        let alice = root.join("Players").join("Alice");
        std::fs::create_dir_all(&worlds).unwrap();
        std::fs::create_dir_all(&alice).unwrap();
        let world = worlds.join("gone.trwld");
        write_world(&world, "Gone", 64, 48);
        std::fs::write(alice.join("gone.map"), b"map").unwrap();
        std::fs::write(alice.join("other.map"), b"keep").unwrap();

        erase_world(&world).unwrap();
        assert!(!world.exists());
        assert!(
            !alice.join("gone.map").exists(),
            "the erased world's per-character map goes"
        );
        assert!(alice.join("other.map").exists(), "another world's map stays");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn erase_player_removes_the_file_bak_and_sibling_dir() {
        let dir = temp_dir("tr-savelist-eraseplayer");
        let plr = dir.join("bob.plr");
        std::fs::write(&plr, b"player").unwrap();
        std::fs::write(dir.join("bob.plr.bak"), b"backup").unwrap();
        std::fs::create_dir(dir.join("bob")).unwrap();
        std::fs::write(dir.join("bob").join("client-side"), b"data").unwrap();

        erase_player(Some(&plr)).unwrap();
        assert!(!plr.exists());
        assert!(!dir.join("bob.plr.bak").exists());
        assert!(
            !dir.join("bob").exists(),
            "the sibling directory is removed"
        );
        // Missing files are already gone -> still Ok.
        erase_player(Some(&plr)).unwrap();
        // The session/fake entries are dropped in memory only.
        erase_player(None).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sort_players_favourites_first_then_name() {
        // `orderby IsFavorite descending, LastPlayed descending, Name,
        // GetFileName()` (`UICharacterSelect.cs:149-150`); every key is live,
        // the filename one included (`:150`). These entries are path-less, so
        // that last key ties on `None` and the stable sort preserves the
        // insertion order.
        let mut players = vec![
            player("Same", false, 100),
            player("Zed", true, 100),
            player("Same", false, 50),
            player("Art", false, 100),
            player("Cal", true, 100),
        ];
        sort_players(&mut players);
        let names: Vec<&str> = players.iter().map(|p| p.name.as_str()).collect();
        // Name orders within each favourite group: with no play times every
        // `LastPlayed` ties, so the `Name` key applies (`:148-150`).
        assert_eq!(names, vec!["Cal", "Zed", "Art", "Same", "Same"]);
        // The equal-key pair keeps its insertion order: the `GetFileName()`
        // key ties (`None` vs `None`) and the stable sort leaves life 100
        // before life 50.
        assert_eq!(players[3].life_max, 100);
        assert_eq!(players[4].life_max, 50);
    }

    #[test]
    fn sort_players_tie_breaks_on_the_file_name() {
        // A full tie on the live keys falls through to the final
        // `GetFileName()` key (`UICharacterSelect.cs:149-151`): the two disk
        // cards order by their `.plr` names, and the disk-less entry (no
        // filename) sorts first, keeping `None < Some`.
        let mut players = vec![
            player("Same", false, 100),
            PlayerEntry {
                path: Some(PathBuf::from("Players/z.plr")),
                ..player("Same", false, 100)
            },
            PlayerEntry {
                path: Some(PathBuf::from("Players/a.plr")),
                ..player("Same", false, 100)
            },
        ];
        sort_players(&mut players);
        assert!(players[0].path.is_none());
        assert_eq!(players[1].path.as_deref(), Some(Path::new("Players/a.plr")));
        assert_eq!(players[2].path.as_deref(), Some(Path::new("Players/z.plr")));
    }

    #[test]
    fn sort_worlds_follows_the_vanilla_key_chain() {
        // Joinable desc, newly-generated desc, favourite desc, played desc,
        // LastPlayed desc, name asc (`UIWorldSelect.cs:153-160`); every key is
        // live (the v23 header carries LastPlayed since K5-9).
        let mut worlds = vec![
            world("a", 0, false, false),
            world("b", 3, false, false),
            world("c", 3, true, false),
            world("d", 0, false, true),
        ];
        // A Journey active player joins Journey worlds first.
        sort_worlds(&mut worlds, true);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["c", "b", "d", "a"]);
        // A Classic active player joins Classic worlds first.
        sort_worlds(&mut worlds, false);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["d", "a", "c", "b"]);
    }

    #[test]
    fn sort_worlds_tie_breaks_on_the_file_name() {
        // Equal keys: `ThenBy(GetFileName())` (`UIWorldSelect.cs:156-160`).
        // A disk-less fake (no filename) sorts first, keeping the prepend
        // order; two files compare by their final path component.
        let mut worlds = vec![
            world("same", 0, false, false),
            WorldEntry {
                name: "same".into(),
                difficulty: 0,
                size_id: 0,
                is_favorite: false,
                valid: true,
                has_been_played: false,
                path: Some(PathBuf::from("saves/z.trwld")),
                ..WorldEntry::default()
            },
            WorldEntry {
                name: "same".into(),
                difficulty: 0,
                size_id: 0,
                is_favorite: false,
                valid: true,
                has_been_played: false,
                path: Some(PathBuf::from("saves/a.trwld")),
                ..WorldEntry::default()
            },
        ];
        sort_worlds(&mut worlds, false);
        assert!(worlds[0].path.is_none());
        assert_eq!(worlds[1].path.as_deref(), Some(Path::new("saves/a.trwld")));
        assert_eq!(worlds[2].path.as_deref(), Some(Path::new("saves/z.trwld")));
    }

    /// A08-0160: the listing name sorts use `compare_names`
    /// (`String.CompareTo` stand-in), not ordinal `str::cmp`: "apple" sorts
    /// before "Banana" in `list_players`, `sort_players` and `sort_worlds`.
    #[test]
    fn a08_0160_name_sorts_use_compare_names() {
        // `sort_players` (`UICharacterSelect.cs:150`).
        let mut players = vec![player("Banana", false, 100), player("apple", false, 100)];
        sort_players(&mut players);
        let names: Vec<&str> = players.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["apple", "Banana"]);
        // `sort_worlds` (`UIWorldSelect.cs:159`).
        let mut worlds = vec![
            world("Banana", 0, false, false),
            world("apple", 0, false, false),
        ];
        sort_worlds(&mut worlds, false);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["apple", "Banana"]);
        // `list_players` disk sort (`Main.cs:4244-4249`).
        let dir = temp_dir("a08-0160-name-sort");
        write_plr(&dir.join("lower.plr"), "apple");
        write_plr(&dir.join("upper.plr"), "Banana");
        let listed = list_players(Some(&dir), None, 0);
        let names: Vec<&str> = listed.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["apple", "Banana"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `new Player()`'s colour initializers (`Player.cs:2538-2550`) — the
    /// appearance a session/fake card carries until a `.plr` says otherwise.
    #[test]
    fn the_default_appearance_carries_the_vanilla_colors() {
        let a = Appearance::default();
        assert_eq!(
            a.colors,
            [
                [215, 90, 55],   // hairColor
                [255, 125, 90],  // skinColor
                [105, 90, 75],   // eyeColor
                [175, 165, 140], // shirtColor
                [160, 180, 215], // underShirtColor
                [255, 230, 175], // pantsColor
                [160, 105, 60],  // shoeColor
            ],
            "the seven `Player` field initializers in the serialized order"
        );
        assert_eq!((a.hair, a.skin_variant), (0, 0), "a fresh player's 0/0");
    }

    /// The preview's view of the seven triplets: the RGBA slots in the
    /// serialized `Player` colour order (`Player.cs:2538-2550`), alpha 255
    /// (the draw's sprites are opaque).
    #[test]
    fn the_preview_colors_map_the_seven_triplets() {
        let mut a = Appearance::default();
        a.colors = [
            [1, 2, 3],
            [4, 5, 6],
            [7, 8, 9],
            [10, 11, 12],
            [13, 14, 15],
            [16, 17, 18],
            [19, 20, 21],
        ];
        let c = a.preview_colors();
        assert_eq!(
            (c.hair, c.skin, c.eye, c.shirt, c.undershirt, c.pants, c.shoe),
            (
                [1, 2, 3, 255],
                [4, 5, 6, 255],
                [7, 8, 9, 255],
                [10, 11, 12, 255],
                [13, 14, 15, 255],
                [16, 17, 18, 255],
                [19, 20, 21, 255],
            ),
            "hair/skin/eye/shirt/undershirt/pants/shoe — the C# ReadRGB order"
        );
    }

    /// The disk-backed card carries its `.plr` appearance into the preview
    /// (BUG-02): a written player file round-trips all seven colours through
    /// `list_players`, so the card draws the saved character, not a blank one.
    #[test]
    fn a_disk_card_carries_its_plr_appearance() {
        let dir = temp_dir("tr-save-list-appearance");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hero.plr");
        crate::player_file::write_player_file(
            &path,
            &crate::player_file::PlayerFileWrite {
                name: "Hero".into(),
                difficulty: 2,
                skin_variant: 9,
                hair: 42,
                life: 100,
                life_max: 120,
                mana: 20,
                mana_max: 40,
                ate_artisan_bread: false,
                used_aegis_crystal: false,
                used_arcane_crystal: false,
                used_galaxy_pearl: false,
                used_gummy_worm: false,
                used_ambrosia: false,
                hair_color: [11, 12, 13],
                skin_color: [21, 22, 23],
                eye_color: [31, 32, 33],
                shirt_color: [41, 42, 43],
                undershirt_color: [51, 52, 53],
                pants_color: [61, 62, 63],
                shoe_color: [71, 72, 73],
                inventory: [(0, 0, 0); 58],
                // Slots 0 and 4 starred — the BUG-03 half of the card.
                inv_favorites: 1 << 0 | 1 << 4,
                used_aegis_fruit: false,
                last_saved_binary: 0,
                ..Default::default()
            },
        )
        .unwrap();
        let entries = list_players(Some(&dir), None, 0);
        assert_eq!(entries.len(), 1, "the one card");
        let a = &entries[0].appearance;
        assert_eq!(
            a.colors,
            [
                [11, 12, 13],
                [21, 22, 23],
                [31, 32, 33],
                [41, 42, 43],
                [51, 52, 53],
                [61, 62, 63],
                [71, 72, 73],
            ],
            "the saved character's colours ride the card"
        );
        assert_eq!((a.hair, a.skin_variant), (42, 9), "the hair and skin variant");
        assert_eq!(
            entries[0].inv_favorites,
            1 << 0 | 1 << 4,
            "the saved stars ride the card (BUG-03)"
        );
        assert_eq!(entries[0].difficulty, 2, "the difficulty still rides");
    }

    /// A08-0164 — `Main.ErasePlayer` calls `FileUtilities.Delete`
    /// (`Main.cs:5036-5037`), which routes to `IPathService.MoveToRecycleBin`
    /// (`FileUtilities.cs:35`): `erase_player` recycles the `.plr` and `.bak`
    /// through `move_to_recycle_bin`, like `erase_world`, instead of
    /// `remove_file`-ing them outright. Source-scan: the shell call itself is
    /// the shared helper exercised by the `erase_world` tests.
    #[test]
    fn a08_0164_erase_player_recycles_the_plr_and_bak_like_erase_world() {
        let src = include_str!("save_list.rs").replace("\r\n", "\n");
        let start = src.find("pub fn erase_player(").expect("erase_player");
        let end = src[start..].find("\n}\n").map(|i| start + i).expect("end");
        let body = &src[start..end];
        assert!(body.contains("let primary = move_to_recycle_bin(path);"));
        assert!(body.contains("let _ = move_to_recycle_bin(&bak);"));
        assert!(!body.contains("delete_if_exists(path)"));
        assert!(!body.contains("delete_if_exists(&bak)"));
    }

    /// A08-0377 — `PlayerFrame` reads `GetEffectiveArmor(10..12)` / `(0..2)`
    /// (`Player.cs:36103-36105`): an empty current slot borrows the first
    /// loadout armor piece that is non-air, `favorited` and shareable
    /// (`GetEffectiveArmor` `:5687-5707`, `CanShareArmor` `:5709-5737`).
    /// The `.plr` loadout rows reach `Appearance::loadout_armor`, and an
    /// unshareable first candidate stops the walk.
    #[test]
    fn a08_0377_armor_kinds_share_favorited_loadout_pieces() {
        let mut a = Appearance::default();
        a.loadout_armor[0][0] = (89, false); // copper helmet, NOT favorited
        assert_eq!(a.armor_kinds(), [0, 0, 0], "only favorited loadout armor is shared");
        a.loadout_armor[0][0] = (89, true);
        assert_eq!(a.armor_kinds(), [89, 0, 0], "shared favorited head, slot 10 empty");
        a.armor[10] = 730; // ebonwood head vanity fills the slot
        assert_eq!(a.armor_kinds(), [730, 0, 0], "own vanity piece wins over the loadout");
        // Body via vanity slot 11 (`loadout_armor` index 4).
        a.armor[11] = 0;
        a.loadout_armor[1][4] = (80, true);
        assert_eq!(a.armor_kinds(), [730, 80, 0], "shared vanity body from loadout 1");
        // An unshareable first candidate (same kind already in the opposite
        // column, not DualEquipArmor) breaks the walk: a later shareable
        // loadout piece is not tried (`Player.cs:5696-5699`).
        let mut b = Appearance::default();
        b.armor[0] = 730;
        b.loadout_armor[0][3] = (730, true); // slot 10 duplicates armor[0]
        b.loadout_armor[1][3] = (89, true);
        assert_eq!(b.armor_kinds(), [730, 0, 0], "duplicate blocks the later loadout");

        // Disk half: the `.plr` loadout rows map into `loadout_armor`.
        let dir = temp_dir("a08-0377-loadout-share");
        let path = dir.join("Shared.plr");
        let mut l0 = crate::player_file::LoadoutData::default();
        l0.armor[0] = (89, 1, 0, true); // copper helmet
        l0.armor[11] = (80, 1, 0, true); // copper chainmail, vanity body
        crate::player_file::write_player_file(
            &path,
            &crate::player_file::PlayerFileWrite {
                name: "Shared".into(),
                life: 100,
                life_max: 100,
                mana: 20,
                mana_max: 20,
                loadouts: std::array::from_fn(|i| {
                    if i == 0 {
                        l0.clone()
                    } else {
                        crate::player_file::LoadoutData::default()
                    }
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let entries = list_players(Some(&dir), None, 0);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].appearance.armor_kinds(),
            [89, 80, 0],
            "the saved loadout's favorited armor is the preview's effective armor"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A08-0378 — both listings snapshot `favorites.json` once per directory
    /// (`FavoritesSnapshot::load_for_dir`) instead of re-reading and
    /// re-parsing it inside every card (`is_favorite_marker` per file).
    #[test]
    fn a08_0378_world_and_player_listings_snapshot_favorites_once() {
        let src = include_str!("save_list.rs");
        for (name, next) in [
            ("pub fn list_worlds(", "fn read_trwld_extras"),
            ("pub fn list_players_with_rng(", "pub fn erase_world("),
        ] {
            let start = src.find(name).expect(name);
            let end = src[start..].find(next).map(|i| start + i).expect("section end");
            let section = &src[start..end];
            assert!(
                section.contains("FavoritesSnapshot::load_for_dir("),
                "{name} loads the favorites store once"
            );
            assert!(
                !section.contains("is_favorite_marker("),
                "{name} does not re-read favorites.json per card"
            );
        }
    }

    /// A08-0379 — the listing reads the `.trwld` name whole instead of from a
    /// fixed 8-KiB slice (`WorldFile.cs:195-196,216` reads from the full
    /// stream): a valid world whose header name passes 8 KiB lists as valid
    /// and the loader parses it.
    #[test]
    fn a08_0379_long_world_name_lists_valid_past_the_old_8k_slice() {
        let dir = temp_dir("a08-0379-long-name");
        let long = "N".repeat(10_000);
        let path = dir.join("long.trwld");
        write_world(&path, &long, 64, 48);
        assert!(std::fs::read(&path).unwrap().len() > 8192);
        let worlds = list_worlds(&dir, 0, None);
        assert_eq!(worlds.len(), 1);
        assert!(worlds[0].valid, "the old 8-KiB cap no longer cuts the name");
        assert_eq!(worlds[0].load_status, 0, "StatusID.Ok");
        assert_eq!(worlds[0].name, long);
        let raw = std::fs::read(&path).unwrap();
        assert!(tr_core::save::parse(&raw).is_ok(), "the loader accepts it too");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A08-0380 — `read_header` marks a `.trwld` valid only when the whole
    /// fixed header through the importance table parses (`save.rs:2081-2095`),
    /// so a file cut after the size block lists as `UnknownError`, not `Ok`.
    #[test]
    fn a08_0380_truncated_world_fixed_header_lists_unknown_error() {
        let dir = temp_dir("a08-0380-truncated-fixed");
        let full = dir.join("full.trwld");
        write_header_only(&full, "Cut", 6400, 1800);
        let bytes = std::fs::read(&full).unwrap();
        // magic+version+seed+nameLen(24) + "Cut"(3) + width+height(8) = 35;
        // cutting at 37 leaves spawn_x truncated.
        std::fs::write(dir.join("cut.trwld"), &bytes[..37]).unwrap();
        let worlds = list_worlds(&dir, 0, None);
        let full_card = worlds.iter().find(|w| w.name == "Cut").expect("full card");
        assert!(full_card.valid);
        assert_eq!(full_card.load_status, 0);
        let cut_card = worlds.iter().find(|w| w.name == "cut").expect("cut card");
        assert!(
            !cut_card.valid,
            "the missing spawn/surface/importance block fails the header"
        );
        assert_eq!(
            cut_card.load_status, 2,
            "StatusID.UnknownError (`WorldFile.cs:588-590`)"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A08-0381 — `Directory.GetFiles(..., "*.plr")` /
    /// `Directory.GetFiles(..., "*.wld")` (`Main.cs:4221`, `:4179`) return files
    /// only: a directory whose name ends in `.plr` / `.trwld` must not become a
    /// gray `UnknownError` card.
    #[test]
    fn a08_0381_directories_named_like_saves_are_not_listed() {
        let dir = temp_dir("a08-0381-dir-suffix");
        std::fs::create_dir(dir.join("Fake.plr")).unwrap();
        std::fs::create_dir(dir.join("Fake.trwld")).unwrap();
        std::fs::write(dir.join("real.plr"), b"garbage").unwrap();
        std::fs::write(dir.join("real.trwld"), b"garbage").unwrap();
        let players = list_players(Some(&dir), None, 0);
        assert_eq!(players.len(), 1, "only the real .plr file");
        assert_eq!(players[0].name, "real");
        let worlds = list_worlds(&dir, 0, None);
        assert_eq!(worlds.len(), 1, "only the real .trwld file");
        assert_eq!(worlds[0].path.as_deref(), Some(dir.join("real.trwld").as_path()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A05-C0536 — the identity triple behind `vanilla_map_exists` is cached
    /// per world path and invalidated when the file's `(len, mtime)` changes,
    /// so opening Select World does not re-read/parse every `.trwld` on every
    /// open while the player folder holds any `.map`.
    #[test]
    fn a5_c0536_world_identity_is_cached_and_invalidated() {
        let dir = temp_dir("tr-savelist-identity-cache");
        let path = dir.join("w.trwld");
        let mut first = World::new("W".into(), 64, 48);
        first.world_id = 12;
        first.generator_version = 777;
        first.unique_id = [7u8; 16];
        tr_core::save::save(&path, &first, &tr_core::save::WorldSide::default()).unwrap();
        assert_eq!(read_world_identity(&path), Some((12, 777, [7u8; 16])));
        // Second read serves the cached identity (same stamp).
        assert_eq!(read_world_identity(&path), Some((12, 777, [7u8; 16])));
        // Rewrite with a longer name (the file length part of the cache key
        // changes): the stale identity must not survive.
        let mut second = World::new("Wider Name".into(), 64, 48);
        second.world_id = 34;
        second.generator_version = 0;
        second.unique_id = [9u8; 16];
        tr_core::save::save(&path, &second, &tr_core::save::WorldSide::default()).unwrap();
        assert_eq!(read_world_identity(&path), Some((34, 0, [9u8; 16])));
        // Missing/corrupt files resolve to None instead of panicking.
        assert_eq!(read_world_identity(&dir.join("absent.trwld")), None);
        std::fs::write(dir.join("bad.trwld"), b"not a world").unwrap();
        assert_eq!(read_world_identity(&dir.join("bad.trwld")), None);
        // Source pin: the map lookup goes through the cached identity.
        let src = include_str!("save_list.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod ").unwrap()];
        let f = &prod[prod.find("fn vanilla_map_exists(").unwrap()..];
        let f = &f[..f.find("\n}").unwrap()];
        assert!(f.contains("read_world_identity(path)"));
        assert!(!f.contains("save::parse"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
