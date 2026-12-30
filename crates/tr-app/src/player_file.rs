//! The `.plr` character file reader/writer тАФ `Player.LoadPlayer`/
//! `Player.SavePlayer` (`Player.cs:55782`, `:55396`), stamped release **329**
//! (`InternalSavePlayerFile` writes `binaryWriter.Write(329)`,
//! `Player.cs:55461`).
//!
//! **Anchor coordinates.** The `Player.cs:NNNNN` citations in this module are
//! 1.4.5.8 (release 326) coordinates, the base the cited numbers use; the
//! port now writes release 329 (the 1.4.6.2 stamp, `Player.cs:55461`) and
//! reads every release up to 329 (`Player.cs:55812`).
//! `decompiled/` now holds 1.4.6.2 (release 329): the `Serialize` block sits
//! ~+723 lower there (54750-54933 -> 55473-55657), the `.plr` envelope
//! 54734-54742 -> 55457-55465, the `UtcNow` stamp 54909 -> 55632, the
//! `PaddingMode.None` read 55074 -> 55797, the mtime fallback 55096-55099 ->
//! 55820-55823, `KillMeForGood` 38789-38805 -> 39168-39184 and
//! `PlayerFileData.Rename` 207-214 -> 210-217. Re-verify against the restored
//! tree with that offset, not by following the cited number literally. The
//! test module's citations are re-anchored to the restored 1.4.6.2 tree
//! (c1458-c1460); the production comments keep the 1.4.5.8 base unless a
//! citation carries a fresh 1.4.6.2 number.
//!
//! The vanilla files are AES-128-CBC encrypted with the fixed key
//! `"h3y_gUyZ"` in UTF-16-LE (`Player.cs:782` in 1.4.6.2 - the key doubles as the
//! IV). `InternalSavePlayerFile` uses a bare `new RijndaelManaged()`
//! (`Player.cs:55457-55459`) тАФ its default `Padding` is **PKCS7**, so
//! `cryptoStream.FlushFinalBlock()` (`:55465`) appends 1..16 bytes of value
//! `16 - len % 16` (a full block when already aligned). The `PaddingMode.None`
//! at `Player.cs:55797` is the *read* path only (it decrypts whole blocks and
//! lets `Deserialize` stop at the logical field end). S1-J-5 inc3 ports the
//! write-side PKCS7; the reader still ignores the padding like the C# does.
//! The port writes the same section order so vanilla save editors and the
//! vanilla client can read the port's characters.
//!
//! **S1-J-5 increment 3: the full `Serialize`.** `Player.Serialize`
//! (`Player.cs:55473-55657`) is now ported end-to-end: through `hideInfo`
//! (`:54893`, increments 1-2) plus the tail (`:54894-54933`) тАФ angler
//! quests, the DpadRadial bindings, `builderAccStatus[12]`, the bartender
//! log, `dead` (+ the conditional respawn timer), the save timestamp, the
//! golfer score, the creative tracker, the temporary item slots, the
//! per-player creative powers, the super-cart BitsByte, the loadout index +
//! the three `EquipmentLoadout`s, the voice pair, the crafting refunds and
//! the one-time dialogues. The only unowned field is the wall-clock
//! `DateTime.UtcNow.ToBinary()` (`:55632`), carried on
//! [`PlayerFileWrite::last_saved_binary`] exactly like the `.wld` writer's
//! CreationTime policy (ANALYSIS "The C#-written golden fixture").
//!
//! **Default-value policy.** The port models the character-card state
//! (name, difficulty, appearance, life/mana, the 58-slot inventory and its
//! favourited bits) plus, since W4-f44, EVERY per-player payload the `.plr`
//! carries: phases 1-2 added the loadouts, the void vault, the research
//! pairs, the equip/dye tails, the hide flags and the creative powers;
//! phase 3 completes the set тАФ playtime/hairDye/team, the three banks, the
//! buffs, the spawn points, the quest/death counters, the temp slots, the
//! super-cart byte, the voice pair, the refunds and the dialogues. The
//! writer's `Default` still emits the value a *fresh vanilla player*
//! carries тАФ the `Player` ctor (`Player.cs:56036-56096`) and the field
//! initializers тАФ never omitted: omission shifts every later section and
//! breaks byte-comparability (the golden.plr parity pins it). The reader
//! walks the same span with the C# `Deserialize` version gates
//! (`Player.cs:55858-56489`), capturing every field verbatim.
//!
//! **W4-f44 phase 2: the equip/dye tails + the Journey unlocks.** The three
//! equipment tails the reader used to drop are captured verbatim on BOTH
//! models: `armor[20]`/`dye[10]` as `(type, prefix[, favorited >= 322])`
//! pairs (`Serialize:54812-54823` / `Deserialize:55306-55340`), the
//! interleaved `miscEquips[5]`/`miscDyes[5]` `(type, prefix)` pairs
//! (`:54831-54837` / `:55420-55447`) and the accessory-hide tails тАФ
//! `hideVisibleAccessory[10]`'s two BitsBytes (`:54758-54769` /
//! `:55171-55183`), `hideMisc` (`:54770` / `:55192-55195`) and `hideInfo[13]`
//! (`:54890-54893` / `:56340-56347`). The Journey side gains the
//! per-player creative powers `CreativePowerManager.SaveToPlayer` writes
//! (`:54913` / `:56432`, ids 5/11/14 тАФ `CreativePowers.cs:705-707`/
//! `:744-746`/`:1717-1719`), completing the research payload phase 1 started.
//!
//! **W4-f44 phase 3: the remainder.** Every field the writer used to emit
//! at fresh defaults now rides both models verbatim: playtime/hairDye/team
//! (`:54754-54757`), bank/bank2/bank3 (`:54838-54855`), the compacted buffs
//! with the full `Main.buffNoSave` table (`:54864-54876`), the spawn points
//! (`:54877-54888`), angler/dpad/builderAcc (with the < 210 / < 249 fixups)
//! /bartender/dead+respawnTimer/golfer (`:54894-54910`), the temp slots
//! (`:54912`), the super-cart byte with the < 253 cart-derive (`:54914-54918`),
//! the voice pair with the 1..4 clamp + the < 280 Male-derive
//! (`:54924-54925`), the refunds (`:54926`) and the deduped dialogues
//! (`:54927-54932`). See `docs/ANALYSIS.md` "W4-f44 phase 3".
//!
//! **W4-f44 verify-sweep.** The full Serialize/Deserialize walk audit
//! (`docs/research/99-plr-complete-audit.md`) found and fixed: the playtime
//! gate 138 and the misc < 136 slot-1 skip (both variable inside the accepted
//! [135, 329] range); the shared `netDefaults`/`stack`/`Prefix` air policy
//! (`air_checked_triple`/`air_checked_pair` тАФ an out-of-band id airs id+prefix
//! while the file's stack rides, the favourited bool rides, and a type-0 slot
//! with a nonzero prefix byte airs the prefix); and the previously-unmodelled
//! unlock/seed header block (`extraAccessory`, the torch pair, artisan bread,
//! the six used-upgrades, the DD2 downed flag, taxMoney, the death counters),
//! `hbLocked` and the save timestamp's read side тАФ all now ride both models.
//!
//! **Backward compat.** The port's own pre-S1-J-5 files were a *subset* mirror
//! stamped release 279 (truncated after the inventory, missing `team` /
//! `hideMisc` / the 324 bool / the armour-dye favourites), and its
//! increment-1 files end at `voidVaultInfo` with no buffs tail. Neither is a
//! valid vanilla file at its stamp, so the C# gates cannot read them;
//! [`read_legacy_port_subset`] and the increment-1/2 truncation retries in
//! [`read_player_bytes`] keep them loadable as documented port-only shims
//! (see `docs/ANALYSIS.md`).

use std::path::{Path, PathBuf};

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::Aes128;
use aes::Block;
use tr_core::binio::{Reader, Writer};

/// `Player.ENCRYPTION_KEY` (`Player.cs:782` in 1.4.6.2): the UTF-16-LE bytes of
/// `"h3y_gUyZ"`; it doubles as the CBC IV (`CreateEncryptor(KEY, KEY)`).
pub const ENCRYPTION_KEY: [u8; 16] = [
    0x68, 0x00, 0x33, 0x00, 0x79, 0x00, 0x5F, 0x00, 0x67, 0x00, 0x55, 0x00, 0x79, 0x00, 0x5A,
    0x00,
];

/// `FileMetadata.MAGIC_NUMBER` (`FileMetadata.cs:8`): `"relogic"` in the low
/// 56 bits; the top byte is the `FileType`.
const FILE_METADATA_MAGIC: u64 = 0x6369_676F_6C65_72;
/// `FileType.Player` (`FileType.cs:8`): the enum is `None=0, Map=1, World=2,
/// Player=3`, so a player file's metadata top byte is **3**. S1-J-3's C#-written
/// `.plr` fixture exposed the old value `1` (which is `Map`): the reader rejected
/// every real vanilla character with `WrongFileType`, and the writer stamped the
/// wrong type. `FileMetadata.Read(reader, FileType.Player)` (`Player.cs:55806`)
/// validates exactly this byte.
const FILE_TYPE_PLAYER: u64 = 3;
/// The section set this port writes: the current vanilla release **329**
/// (`Player.InternalSavePlayerFile` writes `binaryWriter.Write(329)`,
/// `Player.cs:55461`). S1-J-5 raised this from the old subset's 279; the
/// emitted span is the FULL `Serialize` (`Player.cs:55473-55657`) тАФ the
/// verify-sweep audit (`docs/research/99-plr-complete-audit.md`) pins every
/// field's offset. `Deserialize`'s newest gate is 324 (`Player.cs:55971`,
/// the dead bool), so releases 325..=329 parse identically.
const RELEASE: i32 = 329;

/// The release the port's *pre-S1-J-5* subset writer stamped. Those files are
/// truncated after the inventory and miss `team`/`hideMisc`/the 324 bool, so
/// they are not valid vanilla 279 files; [`read_legacy_port_subset`] keeps
/// them loadable.
const LEGACY_PORT_RELEASE: i32 = 279;

/// `ItemID.Count` (`ItemID.cs:14861`): the inventory reader turns a type at or
/// past this into an empty slot (`Player.cs:55346`). The old subset reader used
/// 5455, which wrongly air-gapped the 5455..6195 band.
const ITEM_ID_COUNT: i32 = 6196;

/// `Item.CommonMaxStack` (`Item.cs:82`). `ResetStats` assigns it as every
/// item's `maxStack` (`Item.cs:41207`) and `SetDefaults(0)` leaves it in place
/// for the air item, so `Item.FixAgainstExploit`'s `if (stack > maxStack)
/// stack = maxStack;` (`:41687-41690`) also clamps a type-0 slot to 9999
/// (c1455).
const COMMON_MAX_STACK: i32 = 9999;

/// `PlayerVariantID.Count` (`ID/PlayerVariantID.cs`): the load-time
/// `skinVariant` clamp ceiling (`LoadPlayer_LastMinuteFixes`, `Player.cs:56555`).
const PLAYER_VARIANT_COUNT: i32 = 12;

/// `Main.buffNoSave` (`Main.cs:9255-9359` + the mount loop `:9492-9499`): the
/// buff types the save writes as (0, 0) instead of their live values
/// (`Serialize:54866-54870`). The explicit set, the 173..=181 range
/// (`:9070-9073`), and every `BuffID.Sets.MountType != -1` buff
/// (`ID/BuffID.cs:169`). `buffNoSave[0]` is false, so a padded empty slot
/// writes its (0, 0) unchanged.
fn buff_no_save(id: i32) -> bool {
    const SET: [i32; 91] = [
        20, 22, 23, 24, 28, 30, 31, 34, 35, 37, 38, 39, 43, 44, 46, 47, 156, 149, 48, 58, 59,
        60, 62, 63, 64, 67, 68, 69, 70, 395, 72, 80, 87, 158, 146, 147, 215, 88, 89, 94, 95,
        96, 97, 98, 99, 100, 103, 119, 120, 125, 126, 133, 134, 135, 139, 140, 137, 144, 161,
        163, 164, 170, 171, 172, 182, 187, 188, 194, 195, 196, 197, 198, 199, 205, 213, 214,
        263, 271, 322, 320, 321, 325, 335, 150, 93, 159, 29, 348, 366, 353, 355,
    ];
    // The tail of the explicit block (`:9060-9069`).
    const TAIL: [i32; 10] = [385, 386, 389, 390, 393, 394, 397, 398, 399, 400];
    // The mount buffs (`BuffID.Sets.MountType`, `ID/BuffID.cs:169` тАФ the
    // CreateIntSet keys; `Main.cs:9492-9499` marks each no-save).
    const MOUNTS: [i32; 66] = [
        90, 118, 128, 129, 130, 131, 132, 141, 142, 143, 162, 166, 168, 184, 193, 208, 210,
        212, 220, 222, 224, 226, 228, 230, 231, 233, 235, 237, 239, 241, 243, 245, 247, 249,
        251, 253, 255, 265, 269, 272, 275, 276, 277, 278, 279, 280, 281, 282, 283, 305, 318,
        338, 342, 346, 370, 374, 377, 378, 379, 380, 381, 384, 387, 388, 391, 392,
    ];
    SET.contains(&id) || TAIL.contains(&id) || MOUNTS.contains(&id) || (173..=181).contains(&id)
}

/// The read `.plr` тАФ the character-card state plus the per-player payloads
/// the port models. The reader walks the full `Deserialize`
/// (`Player.cs:55858-56487`) with the C# version gates, consuming and
/// dropping every field the port does not model.
pub struct PlayerFile {
    pub name: String,
    pub difficulty: u8,
    /// `PlayerFileData.GetPlayTime().Ticks` (`Serialize:54754` writes the
    /// TimeSpan ticks; `Deserialize:55874-55881` reads them at >= 138 into
    /// `data.SetPlayTime`, else `TimeSpan.Zero`). W4-f44 ph3 carries them.
    pub play_time_ticks: i64,
    /// `Player.hairDye` (`Serialize:54756` / `Deserialize:55163-55166`,
    /// gate 82) тАФ the hair-dye item slot id, 0 = none.
    pub hair_dye: u8,
    /// `Player.team` (`Serialize:54757` writes `(byte)team` /
    /// `Deserialize:55167-55170`, gate 283) тАФ 0 = no team.
    pub team: u8,
    /// `Player.extraAccessory` (`Serialize:54776` / `Deserialize:55235-55238`,
    /// gate 125) тАФ the Demon Heart's sixth accessory slot. The verify-sweep
    /// rides it (it used to be read-dropped / written fresh).
    pub extra_accessory: bool,
    /// `Player.unlockedBiomeTorches` (`Serialize:54777` /
    /// `Deserialize:55241`, gate 229) тАФ the Torch God's Favor permanent.
    pub unlocked_biome_torches: bool,
    /// The `:54778` / `:55242` bool тАФ the `UsingBiomeTorches` PROPERTY, not
    /// a field: the read lands on the setter (`Player.cs:3947-3950`,
    /// `builderAccStatus[11] = !value`), the getter recomputes
    /// `unlocked && builderAccStatus[11] == 0` (`:3939-3945`). This field is
    /// the file-verbatim byte; the effective state rides
    /// `builder_acc_status[11]` (the final re-diff fix).
    pub using_biome_torches: bool,
    /// `Player.ateArtisanBread` (`Serialize:54779` /
    /// `Deserialize:55243-55246`, gate 256 inside the 229 block).
    pub ate_artisan_bread: bool,
    /// The six one-use upgrade flags `usedAegisCrystal`/`usedAegisFruit`/
    /// `usedArcaneCrystal`/`usedGalaxyPearl`/`usedGummyWorm`/`usedAmbrosia`
    /// (`Serialize:54781-54786` / `Deserialize:55253-55261`, gate 260),
    /// in file order.
    pub used_upgrades: [bool; 6],
    /// `Player.downedDD2EventAnyDifficulty` (`Serialize:54787` /
    /// `Deserialize:55263-55266`, gate 182).
    pub downed_dd2_any_difficulty: bool,
    /// `Player.taxMoney` (`Serialize:54788` / `Deserialize:55267-55270`,
    /// gate 128) тАФ the Tax Collector's stored coin.
    pub tax_money: i32,
    /// `Player.numberOfDeathsPVE` / `numberOfDeathsPVP`
    /// (`Serialize:54789-54790` / `Deserialize:55271-55278`, gate 254).
    pub deaths_pve: i32,
    pub deaths_pvp: i32,
    /// `Player.hbLocked` (`Serialize:54889` / `Deserialize:56336-56339`,
    /// gate 16) тАФ the hotbar lock. The verify-sweep rides it.
    pub hb_locked: bool,
    /// `Player.lastTimePlayerWasSaved` (`Serialize:55632` writes
    /// `DateTime.UtcNow.ToBinary()` / `Deserialize:56411-56415`, gate 202,
    /// 0 below) тАФ the read side of the write's `last_saved_binary`. A zero
    /// file stamp is replaced by the file's mtime on the DISK read
    /// (`LoadPlayer:55820-55823`, [`read_player_file`]); the byte-level walk
    /// keeps the raw value.
    pub last_saved_binary: i64,
    pub skin_variant: u8,
    pub hair: i32,
    pub life: i32,
    pub life_max: i32,
    pub mana: i32,
    pub mana_max: i32,
    pub hair_color: [u8; 3],
    pub skin_color: [u8; 3],
    pub eye_color: [u8; 3],
    pub shirt_color: [u8; 3],
    pub undershirt_color: [u8; 3],
    pub pants_color: [u8; 3],
    pub shoe_color: [u8; 3],
    /// `Player.usedAegisCrystal` (`Player.cs:852`) — the 5337 permanent
    /// life-regen ramp; read at release >= 260 (`:55255`, the six-unlock
    /// block's FIRST bool). W4-g90 lane 7; older files load false
    /// (the ctor `:56078`).
    pub used_aegis_crystal: bool,
    /// `Player.usedArcaneCrystal` (`Player.cs:856`) — the 5339 mana-regen
    /// boost; read at `:55257` (the block's third bool). W4-g90 lane 7.
    pub used_arcane_crystal: bool,
    /// `Player.usedGalaxyPearl` (`Player.cs:858`) — the 5340 +0.03 luck;
    /// read at `:55258` (the fourth bool). W4-g90 lane 7.
    pub used_galaxy_pearl: bool,
    /// `Player.usedGummyWorm` (`Player.cs:860`) — the 5341 +3 fishing
    /// skill; read at `:55259` (the fifth bool). W4-g90 lane 7.
    pub used_gummy_worm: bool,
    /// `Player.usedAmbrosia` (`Player.cs:862`) — the 5342 +5% speed
    /// triple; read at `:55260` (the sixth bool). W4-g90 lane 7.
    pub used_ambrosia: bool,
    /// The 58 inventory slots as `(id, stack, prefix)`; `id == 0` = empty.
    pub inventory: [(i32, i32, u8); 58],
    /// `Item.favorited`'s per-slot bits for the inventory тАФ bit `i` is
    /// `inventory[i].favorited` (`Player.cs:54820-54824`'s write,
    /// `:55340-55362`'s read at release >= 114). The armour and dye
    /// favourites ride the per-slot bool at release >= 322
    /// (`:55315`/`:55336`) тАФ W4-f44 ph2 captures them on `armor`/`dye`.
    pub inv_favorites: u64,
    /// `Player.usedAegisFruit` (`Player.cs:854`, load `:55256`, the 260+
    /// six-unlock block's second bool) — W4-g89. Older releases (< 260)
    /// carry no unlock block; the flag reads false.
    pub used_aegis_fruit: bool,
    pub is_favorite: bool,
    pub revision: u32,
    /// `Player.CurrentLoadoutIndex` (`Player.cs:3207`, read `:56447`, clamped
    /// to `0..Loadouts.Length-1`). The port has no loadout-switch UI, but the
    /// index rides the file so a vanilla character's selection survives.
    pub current_loadout: i32,
    /// `Player.Loadouts[3]` (`Player.cs:3200-3204`, `EquipmentLoadout.cs:8-18`),
    /// read at release >= 262 (`:56444-56451`). Persisted verbatim so the
    /// stored equipment is not lost on a port re-save.
    pub loadouts: [LoadoutData; 3],
    /// `Player.voidVaultInfo` (`Player.cs:1590`, a `BitsByte`; bit 0 is
    /// `IsVoidVaultEnabled`, `:3900-3910`). Read at >= 199 (`:55501-55504`).
    pub void_vault_info: u8,
    /// `Player.buffType`/`buffTime` (`Player.cs:1510-1512`, maxBuffs = 44
    /// `:1492`) тАФ the COMPACTED live pairs: the `Deserialize` zero-type arm
    /// (`:56317-56321`) shrinks the target so only non-zero buffs remain,
    /// in file order. The write pads back to 44 with (0, 0) and zeroes the
    /// `Main.buffNoSave` types (`Serialize:54864-54876`).
    pub buffs: Vec<(i32, i32)>,
    /// `Player.spX/spY/spI/spN` (`Player.cs:2484-2488`, int[200]/string[200])
    /// тАФ the bed spawn points, up to 200 `(x, y, worldId, worldName)` records
    /// (`Serialize:54877-54888` writes until the first null spN then the -1
    /// sentinel; `Deserialize:56324-56335` reads until spX == -1).
    pub spawn_points: Vec<(i32, i32, i32, String)>,
    /// `Player.bank` (the piggy bank's 40 slots, `Chest.cs:142-144` maxItems),
    /// each `(type, stack, prefix)` тАФ read at >= 58 (`Deserialize:55449-55456`;
    /// the < 58 arm reads 20, `:55464-55471`). The read is
    /// `netDefaults`/`stack`/`Prefix` with NO `TurnToAir`: an out-of-range id
    /// airs id+prefix (`Item.cs:40853-40864` then `Prefix` no-ops on air
    /// `:515-518`) while the stack rides; the legacy -1..-48 ids ride verbatim
    /// like the equip tails.
    pub bank: [(i32, i32, u8); 40],
    /// `Player.bank2` (the safe), the same shape (`:55457-55462` / `:55472-55477`).
    pub bank2: [(i32, i32, u8); 40],
    /// `Player.bank3` (the defender's forge), read at >= 182 (`:55479-55487`).
    pub bank3: [(i32, i32, u8); 40],
    /// `Player.bank4` (the Void Bag's 40 slots, `Player.cs:1591`), each
    /// `(type, stack, prefix, favorited)` тАФ read at >= 198 with the favourited
    /// bool gated >= 255 (`:55488-55500`). An out-of-band id airs id+prefix
    /// while the stack + favourited ride (`Item.DeserializeFrom`,
    /// `Item.cs:42113-42126`, the verify-sweep audit).
    pub bank4: [(i32, i32, u8, bool); 40],
    /// `Player.creativeTracker.ItemSacrifices`' `(persistentId, count)` pairs
    /// (`ItemsSacrificedUnlocksTracker.cs:157-169`), the Journey research the
    /// `.plr` carries per-player (`:54911` save / `:56420-56423` load).
    pub research: Vec<(String, i32)>,
    /// `Player.armor[20]` (`Player.cs:1488`) as `(type, prefix, favorited)` тАФ
    /// the write carries NO stack (`Serialize:54812-54817`); the favourited
    /// bool is gated >= 322 on read (`Deserialize:55313-55316`). An
    /// out-of-range type airs through `SetDefaults` (`Item.cs:40861-40864`)
    /// and `Prefix` no-ops on air (`Item.cs:515-518`) тАФ id+prefix air, the
    /// favorited bit rides. Legacy ids -1..-48 (`Item.netDefaults`,
    /// `:1213-1360`) ride verbatim so a re-save round-trips the bytes.
    pub armor: [(i32, u8, bool); 20],
    /// `Player.armor` BEFORE `FixLoadedData`'s `FixAgainstExploit` airing and
    /// `EliminiateDuplicateAccessories` dedup. C# runs
    /// `LoadPlayer_LastMinuteFixes`' `GetEffectiveArmor(3..10)` bonus loop
    /// (`Player.cs:56559-56585`) BEFORE `newPlayer.FixLoadedData()`
    /// (`:56586-56587`), so the grants read duplicates/banned rows; this raw
    /// copy feeds that loop in `hydrate_from_file` (c12977).
    pub pre_fix_armor: [(i32, u8, bool); 20],
    /// `Player.Loadouts` BEFORE `FixLoadedData` (same ordering contract as
    /// [`Self::pre_fix_armor`]).
    pub pre_fix_loadouts: [LoadoutData; 3],
    /// `Player.dye[10]`, the same `(type, prefix, favorited)` shape
    /// (`Serialize:54818-54823` / `Deserialize:55330-55339`).
    pub dye: [(i32, u8, bool); 10],
    /// `Player.miscEquips[5]` + `Player.miscDyes[5]` interleaved per slot тАФ
    /// `(equip type, equip prefix, dye type, dye prefix)`
    /// (`Serialize:54831-54837` / `Deserialize:55420-55447`, the >= 136 arm).
    /// No stack, no favorited тАФ the pet/light-pet/mount/cart/hook pairs.
    pub misc: [(i32, u8, i32, u8); 5],
    /// `Player.hideVisibleAccessory[10]` (`Player.cs:1708`) тАФ the two
    /// BitsBytes' bits flattened (`Serialize:54758-54769` /
    /// `Deserialize:55171-55183`, gate 124): bits 0..7 then bits 8..9.
    pub hide_visible_accessory: [bool; 10],
    /// `Player.hideMisc` (`Player.cs:1710`, a BitsByte; the pet/light-pet
    /// hide bits 0/1, `:17344`/`:17353`) тАФ `Serialize:54770` /
    /// `Deserialize:55192-55195`, gate 119.
    pub hide_misc: u8,
    /// `Player.hideInfo[13]` (`Player.cs:812`) тАФ the info-accessory visibility
    /// toggles (`Serialize:54890-54893` / `Deserialize:56340-56347`, gate 115).
    pub hide_info: [bool; 13],
    /// The Journey per-player creative powers (`CreativePowerManager
    /// .LoadToPlayer`, `CreativePowerManager.cs:197-215`): Godmode (id 5)
    /// and FarPlacementRange (id 11) toggles + the SpawnRate slider (id 14),
    /// read at >= 220 (`Deserialize:56432`). A fresh non-Journey player
    /// has all three reset (`ResetPowersForPlayer`, `:211-214`).
    pub powers: CreativePowersSave,
    /// `Player.anglerQuestsFinished` (`Player.cs:1910`) тАФ `Serialize:54894` /
    /// `Deserialize:56348-56351`, gate 98.
    pub angler_quests_finished: i32,
    /// `Player.DpadRadial.Bindings[4]` (`Player.cs:800`, the Dpad4 ctor sets
    /// all -1 `:602-606`) тАФ `Serialize:54895-54898` / `Deserialize:56352-56358`,
    /// gate 162.
    pub dpad_bindings: [i32; 4],
    /// `Player.builderAccStatus[12]` (`Player.cs:814`,
    /// `BuilderAccToggleIDs.Count = 12`; the ctor's `[0] = 1` `:56819`) тАФ
    /// `Serialize:54899-54902` / `Deserialize:56359-56397`: the count gates
    /// 8/10/11/12 at 164/167/197/230, then the < 210 `[0] = 1` and the
    /// < 249 inventory-3611 `[1] = 1` fixups (state-only, no extra bytes).
    pub builder_acc_status: [i32; 12],
    /// `Player.bartenderQuestLog` (`Player.cs:1914`) тАФ `Serialize:54903` /
    /// `Deserialize:56399-56402`, gate 181.
    pub bartender_quest_log: i32,
    /// `Player.dead` (`Serialize:54904` / `Deserialize:56403-56410`, gate 200)
    /// тАФ the respawnTimer rides ONLY when dead.
    pub dead: bool,
    /// `Player.respawnTimer` (`Player.cs:1636`) тАФ read with the
    /// `Utils.Clamp(0, 60000)` (`:56408`) when dead; written verbatim only
    /// when dead (`:54905-54908`).
    pub respawn_timer: i32,
    /// `Player.golferScoreAccumulated` (`Player.cs:1912`) тАФ `Serialize:54910`
    /// / `Deserialize:56416-56419`, gate 206.
    pub golfer_score: i32,
    /// `Player._temporaryItemSlots[4]` (`Player.cs:3223`, a null-able
    /// `Item[4]`) тАФ the mouse / creative-menu / guide / reforge global slots
    /// (`SaveTemporaryItemSlotContents:54935-54959` /
    /// `LoadTemporaryItemSlotContents:55686-55709`): one BitsByte over the
    /// four `!IsAir` flags, then an `Item.DeserializeFrom` triple per set
    /// bit. `None` = the slot is air (no payload).
    pub temp_slots: [Option<(i32, i32, u8)>; 4],
    /// The super-cart BitsByte (`Serialize:54914-54918`): bit 0
    /// `unlockedSuperCart` (`Player.cs:2052`, fresh false), bit 1
    /// `enabledSuperCart` (`:2038`, fresh **true**) тАФ so a fresh save is 2.
    /// Read at >= 253 (`Deserialize:56434-56438`); below 253 the unlock is
    /// derived from `HasItemInAnyInventory(3353)` (`:56440-56443`) and the
    /// enabled bit keeps its field default true.
    pub super_cart: u8,
    /// `Player.voiceVariant` (`Serialize:54924` writes `(byte)voiceVariant` /
    /// `Deserialize:56453-56456`, gate 280; the ctor sets 1 `Player.cs:56772`).
    /// `LoadPlayer_LastMinuteFixes` clamps it to 1..4 (`:56558`). Below 280
    /// it derives from `Male ? 1 : 2` (`:56460`, `PlayerVariantID.Sets.Male`
    /// = {0,1,2,3,8,10}, `ID/PlayerVariantID.cs:9`).
    /// The W4-e10 canonical shape was `pub voice_variant: i32` (the live
    /// `Player.voice_variant` is still i32, clamped 1..4 at `:56558`); W4-f44's
    /// keep-one fold narrowed the FILE transport to u8 (the byte written at
    /// `:54924`), so the i32 model now lives in the live Player instead of a
    /// second copy here. Byte parity and the 1..4 clamp are unchanged.
    pub voice_variant: u8,
    /// `Player.voicePitchOffset` (`Player.cs:1348`, `Serialize:54925` /
    /// `Deserialize:56463-56466`, gate 281; below 281 it is 0f `:56467-56470`).
    pub voice_pitch_offset: f32,
    /// `Player._pendingRefunds` (`Deserialize:56471-56479`, gate 300) /
    /// `CraftingRequests.SavePossibleRefunds` (`Serialize:54926` ->
    /// `CraftingRequests.cs:353-362`): the sum of consumed items over the
    /// pending crafts, as `(type, stack, prefix)` triples
    /// (`Item.Serialize`/`DeserializeFrom`, no favourited). A fresh queue is
    /// empty тЖТ count 0.
    pub refunds: Vec<(i32, i32, u8)>,
    /// `Player.oneTimeDialoguesSeen` (`Player.cs:3209`, a `HashSet<string>`)
    /// тАФ `Serialize:54927-54932` writes count + the strings /
    /// `Deserialize:56480-56487` (gate 310) reads count + strings, `.Add`
    /// deduping. The port keeps first-occurrence order (the HashSet's
    /// practical enumeration order for an add-only set).
    pub dialogues: Vec<String>,
}

/// The three `IPersistentPerPlayerContent` powers the `.plr` carries
/// (`CreativePowerManager.Initialize`, `CreativePowerManager.cs:86-105`):
/// `GodmodePower` id 5 (`CreativePowers.cs:692-728`), `FarPlacementRangePower`
/// id 11 (`:730-767`) and `SpawnRateSliderPerPlayerPower` id 14 (`:1573+`).
/// Each Save writes one bool / one bool / one f32 (`:705-707`/`:744-746`/
/// `:1717-1719`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreativePowersSave {
    pub godmode: bool,
    pub far_placement: bool,
    pub spawn_rate: f32,
}

impl Default for CreativePowersSave {
    /// The reset defaults: Godmode `_defaultToggleState` false,
    /// FarPlacementRange true (`CreativePowers.cs:740`), SpawnRate
    /// `_sliderDefaultValue` 0.5 (`:1603`) тАФ `ResetDataForNewPlayer`
    /// (`:714-717`/`:754-757`/`:1746-1749`) seeds these before the Load.
    /// The read-side default of a non-Journey character.
    fn default() -> Self {
        CreativePowersSave { godmode: false, far_placement: true, spawn_rate: 0.5 }
    }
}

impl CreativePowersSave {
    /// The bytes a fresh non-Journey vanilla save writes. Before a new
    /// character is saved, `CreativePowerManager.ResetDataForNewPlayer`
    /// (`CreativePowerManager.cs:239-249`) calls `Reset()` on every
    /// `IPersistentPerPlayerContent` power: `APerPlayerTogglePower.Reset`
    /// (`CreativePowers.cs:131-137`) copies `_defaultToggleState` into
    /// `_perPlayerIsEnabled[i]`, and `FarPlacementRangePower`'s ctor sets
    /// `_defaultToggleState = true` (`:740`). Its `Save` then writes
    /// `IsEnabledForPlayer(Main.myPlayer)` (`:748-752`) = true. Godmode's
    /// default is false, and `APerPlayerSliderPower.Reset`/`ResetForPlayer`
    /// (`CreativePowers.cs:354-370`) sets `_sliderCurrentValueCache =
    /// _sliderDefaultValue` for `Main.myPlayer` (`:1603` = 0.5f), which
    /// `SpawnRateSliderPerPlayerPower.Save` writes (`:1740-1744`) - the fresh
    /// save carries 0.5f, same as [`Default`] (c13878-c13883).
    /// (The stale `golden.plr` harness shim has an empty
    /// `FarPlacementRangePower.Reset()` — `tools/WldFixtureHarness/Shims/
    /// CreativePowers.cs:207` - so the fixture records false/0f; the write-parity
    /// tests normalise that byte.) The *saved-field* reset defaults
    /// (false/true/0.5) are the read side's тАФ see [`Default`].
    pub fn written_fresh() -> Self {
        CreativePowersSave { godmode: false, far_placement: true, spawn_rate: 0.5 }
    }
}

/// One `EquipmentLoadout`'s persisted slots (`EquipmentLoadout.cs:8-18`):
/// `Armor[20]` + `Dye[10]` as `Item.Serialize(writeFavorite: true)` records
/// `(type, stack, prefix, favorited)` (`Item.cs:42102-42111`), then `Hide[10]`.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutData {
    pub armor: [(i32, i32, u8, bool); 20],
    pub dye: [(i32, i32, u8, bool); 10],
    pub hide: [bool; 10],
}

impl Default for LoadoutData {
    /// A fresh `EquipmentLoadout` (`EquipmentLoadout.cs:14-19`): every slot a
    /// `new Item()` = `(0, 0, 0, false)`, every hide false.
    fn default() -> Self {
        LoadoutData {
            armor: [(0, 0, 0, false); 20],
            dye: [(0, 0, 0, false); 10],
            hide: [false; 10],
        }
    }
}

#[derive(Debug)]
pub enum PlayerFileError {
    Io(std::io::Error),
    NotReLogicFormat,
    WrongFileType,
    LaterVersion(i32),
    Truncated(&'static str),
    /// A VALID file shape the port does not model (port-only refusal): unlike
    /// [`Self::Truncated`], it does not mean the bytes are damaged, so
    /// `Player.GetFileData`'s `.bak` promotion (`:56596-56604`) must NOT run.
    /// The pre-38 legacy string-item body that used to claim it is now walked
    /// (c13959); the variant stays for the anti-restore gate.
    Unsupported(&'static str),
}

impl PlayerFileError {
    /// `Player.GetFileData` (`Player.cs:56596-56610`) promotes `<path>.bak`
    /// only when `LoadPlayer` failed on the FILE (`loadStatus != Ok &&
    /// != LaterVersion`). A later-version character is listed, not replaced
    /// (`:55812-55818`), and a valid-but-unported shape is never an error in
    /// the C# — neither may consume the newer character's `.bak`.
    fn may_restore_from_backup(&self) -> bool {
        !matches!(
            self,
            PlayerFileError::LaterVersion(_) | PlayerFileError::Unsupported(_)
        )
    }
}

impl From<std::io::Error> for PlayerFileError {
    fn from(e: std::io::Error) -> Self {
        PlayerFileError::Io(e)
    }
}

impl std::fmt::Display for PlayerFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlayerFileError::Io(e) => write!(f, "io: {e}"),
            PlayerFileError::NotReLogicFormat => write!(f, "not a Re-Logic file"),
            PlayerFileError::WrongFileType => write!(f, "not a player file"),
            PlayerFileError::LaterVersion(v) => write!(f, "later version: {v}"),
            PlayerFileError::Truncated(w) => write!(f, "truncated at {w}"),
            PlayerFileError::Unsupported(w) => write!(f, "unsupported: {w}"),
        }
    }
}

/// The AES-128-CBC decrypt with the vanilla key/IV тАФ the read-side envelope
/// (`Player.cs:55797-55801`): `Padding = PaddingMode.None`, whole blocks
/// only; any trailing PKCS7 padding stays in the output and is simply never
/// read (`Deserialize` stops at the logical field end).
///
/// This is the raw block primitive. The .NET `CryptoStream` decrypts whole
/// blocks on demand and only throws when a read actually reaches the final
/// partial block (`Player.cs:55797-55802`); a ragged trailing tail left past
/// the parsed fields is therefore never touched and the C# load succeeds, so
/// the port decrypts the complete blocks and drops the trailing partial one
/// (c13884). [`decrypt_player_ciphertext`] is the disk-reader entry point.
pub fn cbc_decrypt(data: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new((&ENCRYPTION_KEY).into());
    let mut out = vec![0u8; data.len() - data.len() % 16];
    let mut prev = ENCRYPTION_KEY;
    for (i, chunk) in data.chunks_exact(16).enumerate() {
        let mut block = (&Block::clone_from_slice(chunk)).clone();
        cipher.decrypt_block(&mut block);
        for (b, p) in block.iter_mut().zip(prev.iter()) {
            *b ^= *p;
        }
        out[i * 16..(i + 1) * 16].copy_from_slice(&block);
        prev.copy_from_slice(chunk);
    }
    out
}

/// The read-side disk decrypt (`Player.cs:55797-55802`): whole blocks only,
/// the trailing partial block (if any) is dropped. That matches the C#
/// `CryptoStream` (`PaddingMode.None`): it decrypts lazily and only throws if
/// `Deserialize` actually reads into the partial final block, where the port
/// then fails with `Truncated` because the bytes are absent (c13884). Output
/// still carries the PKCS7 padding, exactly like [`cbc_decrypt`].
fn decrypt_player_ciphertext(raw: &[u8]) -> Result<Vec<u8>, PlayerFileError> {
    Ok(cbc_decrypt(raw))
}

/// The AES-128-CBC encrypt with **PKCS7** padding тАФ the write-side envelope
/// of `InternalSavePlayerFile` (`Player.cs:55457-55465`): a bare
/// `RijndaelManaged` defaults to `PaddingMode.PKCS7`, and
/// `cryptoStream.FlushFinalBlock()` appends `n = 16 - len % 16` bytes of
/// value `n` (a FULL extra block when the plaintext is already aligned).
/// The read path's `PaddingMode.None` (`:55797`) never strips anything тАФ
/// `Deserialize` stops at the logical field end тАФ so [`cbc_decrypt`] leaves
/// the padding in place, exactly like the C# reader.
pub fn cbc_encrypt(data: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new((&ENCRYPTION_KEY).into());
    let pad = (16 - data.len() % 16) as u8; // 1..=16, never 0 (PKCS7)
    let mut padded = data.to_vec();
    padded.resize(data.len() + pad as usize, pad);
    let mut out = vec![0u8; padded.len()];
    let mut prev = ENCRYPTION_KEY;
    for (i, chunk) in padded.chunks_exact(16).enumerate() {
        let mut block = (&Block::clone_from_slice(chunk)).clone();
        for (b, p) in block.iter_mut().zip(prev.iter()) {
            *b ^= *p;
        }
        cipher.encrypt_block(&mut block);
        out[i * 16..(i + 1) * 16].copy_from_slice(&block);
        prev.copy_from_slice(&block);
    }
    out
}

/// `Player.GetFileData` (`Player.cs:56589-56612`): load the character; when
/// the load FAILS on the FILE (not merely a later-version file, which the C#
/// accepts with `StatusID.LaterVersion`, and not a valid-but-unported shape),
/// promote `<path>.bak` over the character (`FileUtilities.Move(file + ".bak",
/// file)`, `:56600-56602`) and reload it. A successful restore loses the
/// corrupt bytes exactly like the C#; the existing [`write_player_file`] then
/// re-creates the `.bak` from the promoted file on the next save. If the
/// promoted `.bak` also fails, that second load error is returned (the C#
/// returns null).
pub fn read_player_file(path: &Path) -> Result<PlayerFile, PlayerFileError> {
    // The caller-less wrapper: a deterministic stand-in for the bare
    // `Main.rand` stream (the C# `LoadPlayer` seeds a fresh `UnifiedRandom`
    // when `Main.rand == null`, `Player.cs:55789-55792`). App callers that
    // hold the shared stream pass it through [`read_player_file_with_rng`].
    let mut rng = tr_core::UnifiedRandom::new(0);
    read_player_file_with_rng(path, &mut rng)
}

/// [`read_player_file`] with the load-time `Main.rand` stream (`Item.cs:522`:
/// a `.plr` load runs outside worldgen, so the unified random is the bare
/// `Main.rand` = the app's `NamedRngs::global`). Only a saved positive prefix
/// that `Item.Prefix(int)` rejects draws from it ([`crate::prefix::apply_loaded_prefix`]);
/// an accepted prefix consumes no draw, so a vanilla file leaves the stream
/// untouched.
pub fn read_player_file_with_rng<T: crate::prefix::PrefixRandom + ?Sized>(
    path: &Path,
    rng: &mut T,
) -> Result<PlayerFile, PlayerFileError> {
    match read_player_file_at_with_rng(path, rng) {
        Ok(file) => Ok(file),
        Err(e) => {
            // `:56598`: `StatusID.Ok`/`LaterVersion` skip the restore; the port
            // also keeps its own `Unsupported` shape (no longer produced by the
            // pre-38 walk, c13959) from promoting a `.bak` over a valid file.
            if !e.may_restore_from_backup() || !promote_backup(path) {
                return Err(e);
            }
            log::warn!(
                "corrupt player file {} replaced by its .bak (Player.cs:56600-56604)",
                path.display()
            );
            // A second failure is reported as-is (the C# returns null either
            // way); the backup is already consumed at this point.
            read_player_file_at_with_rng(path, rng)
        }
    }
}

/// `Player.LoadPlayer:55812-55818`: a later-version file still yields the
/// character's NAME for the card (the C# reads it before returning
/// `LaterVersion`). The port's reader refuses the body, so the listing reads
/// the name here without trusting the rest (D3-4).
pub fn read_player_name(path: &Path) -> Option<String> {
    let raw = std::fs::read(path).ok()?;
    let plain = decrypt_player_ciphertext(&raw).ok()?;
    let mut r = Reader::new(&plain);
    let version = r.i32()?;
    if version >= 135 {
        // `FileMetadata.Read(reader, FileType.Player)` (`Player.cs:55806`):
        // ANY bad magic / non-Player type throws `FormatException` in the C#,
        // so `LoadPlayer` falls back to the name derived from the path
        // (`:55841-55842`) instead of trusting the body. Validate the header
        // (u64 magic + u32 revision + u64 favourites) before decoding the name.
        let magic = r.u64()?;
        if (magic & 0x00FF_FFFF_FFFF_FFFF) != FILE_METADATA_MAGIC
            || (magic >> 56) & 0xFF != FILE_TYPE_PLAYER
        {
            return None; // the caller falls back to `player_stem_name`
        }
        r.skip(12)?; // revision u32 + favourites u64
    }
    // `BinaryReader.ReadString` (`:55861`) decodes invalid UTF-8 with U+FFFD
    // instead of failing, so a later-version card still shows its name (B9).
    r.cs_string_lossy()
}

/// `Player.LoadPlayer` (`Player.cs:55782`): decrypt, then walk the version +
/// `FileMetadata` + the full `Deserialize` section set. The disk-level core of
/// [`read_player_file`] (no `.bak` restore тАФ that wrapper owns it).
fn read_player_file_at(path: &Path) -> Result<PlayerFile, PlayerFileError> {
    let mut rng = tr_core::UnifiedRandom::new(0);
    read_player_file_at_with_rng(path, &mut rng)
}

/// The disk-level core with the load-time `Main.rand` stream (see
/// [`read_player_file_with_rng`]).
fn read_player_file_at_with_rng<T: crate::prefix::PrefixRandom + ?Sized>(
    path: &Path,
    rng: &mut T,
) -> Result<PlayerFile, PlayerFileError> {
    let raw = std::fs::read(path)?;
    // c13884: the partial final block is dropped like C#'s lazy CryptoStream;
    // bytes the walk actually needs past it still fail as Truncated.
    let plain = decrypt_player_ciphertext(&raw)?;
    let mut file = read_player_bytes_with_rng(&plain, rng)?;
    // `LoadPlayer:55820-55823`: a zero lastTimePlayerWasSaved falls back to
    // the file's last-write time (`File.GetLastWriteTimeUtc(path).ToBinary()`,
    // local files only тАФ the port has no cloud saves). `PlayerFileData.LastPlayed`
    // (`PlayerFileData.cs:38`) reads through it. The port's own writers stamp
    // `utc_now_binary()` on every save (see [`write_player_file`]), so
    // this fallback only fires for a legacy/foreign file whose in-file stamp is 0.
    with_mtime_fallback(&mut file, path);
    Ok(file)
}

/// `FileUtilities.Move(file + ".bak", file)` (`Player.GetFileData:56602`): the corrupt
/// load's recovery step. `std::fs::rename` is the C# Move on a local file
/// (Windows' `MoveFileEx(..., MOVEFILE_REPLACE_EXISTING)` overwrites the
/// corrupt target, matching `File.Move` under `FileUtilities.Move`'s
/// `File.Replace`-free path). `false` when there is no backup or the move
/// fails тАФ the caller then reports the original load error.
fn promote_backup(path: &Path) -> bool {
    let bak = backup_path(path);
    if !bak.exists() {
        return false;
    }
    std::fs::rename(&bak, path).is_ok()
}

/// `LoadPlayer:55820-55823`: a zero `lastTimePlayerWasSaved` falls back to
/// `File.GetLastWriteTimeUtc(playerPath).ToBinary()` — the local-file arm
/// (`!cloudSave`; the port has no cloud saves). The port's own writer stamps
/// `utc_now_binary()` on every save ([`write_player_file`]), so this
/// fallback only fires for a legacy/foreign file whose in-file stamp is 0.
/// The named helper keeps the byte-level walk caller-stamped and applies the
/// mtime only on the DISK read (the W4-c43 canonical shape).
fn with_mtime_fallback(file: &mut PlayerFile, path: &Path) {
    if file.last_saved_binary == 0 {
        if let Some(binary) = last_write_time_binary(path) {
            file.last_saved_binary = binary;
        }
    }
}

/// `File.GetLastWriteTimeUtc(path).ToBinary()` for the zero-stamp fallback
/// above. It applies the same 100 ns tick conversion as the `.wld` lane's seam
/// ([`tr_core::clock::file_mtime_binary`], `unix_to_ticks`/`to_binary_utc`)
/// plus the pre-1970 arm that seam floors; the port and a `.wld` stamp share
/// one conversion (a15-plr02-4 / a20-s03-5). `None` only when the file's
/// mtime cannot be read at all.
fn last_write_time_binary(path: &Path) -> Option<i64> {
    // A missing/unreadable file or mtime is `None` (the C# `File.GetLastWriteTimeUtc`
    // on a vanished path would throw; `LoadPlayer` is inside its try/catch).
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(mtime_to_binary(modified))
}

/// `File.GetLastWriteTimeUtc(path).ToBinary()` for one `SystemTime` stamp.
/// `GetLastWriteTimeUtc` yields a positive Utc-kind `.NET` DateTime for every
/// Windows FILETIME, including 1601-01-01..1969-12-31 (the ticks count from
/// 0001-01-01, so a pre-1970 stamp is still ~`6.13e17` ticks and NOT the 1970
/// epoch). `SystemTime::duration_since(UNIX_EPOCH)` reports that arm as `Err`
/// with the distance before the epoch; subtract the same 100 ns ticks
/// ([`tr_core::clock::unix_to_ticks`]'s formula) instead of flooring to the
/// epoch (audit c1447; `Player.cs:55820-55823`).
fn mtime_to_binary(modified: std::time::SystemTime) -> i64 {
    use std::time::UNIX_EPOCH;
    match modified.duration_since(UNIX_EPOCH) {
        Ok(since) => tr_core::clock::to_binary_utc(tr_core::clock::unix_to_ticks(
            since.as_secs(),
            since.subsec_nanos(),
        )),
        Err(before_epoch) => {
            let before = before_epoch.duration();
            let ticks = tr_core::clock::TICKS_AT_UNIX_EPOCH
                - (before.as_secs() as i64) * 10_000_000
                - (before.subsec_nanos() as i64) / 100;
            tr_core::clock::to_binary_utc(ticks)
        }
    }
}

/// `DateTime.UtcNow.ToBinary()` (`Player.cs:55632`) for the production save
/// callers тАФ the wall clock is the ONE field the byte-level writers keep
/// caller-owned (the golden fixture pins its FixtureClock value), so this
/// helper lives beside the codec, not inside it. A thin alias of the shared
/// seam [`tr_core::clock::utc_now_binary`] (full 100 ns ticks, the C# shape).
pub fn utc_now_binary() -> i64 {
    tr_core::clock::utc_now_binary()
}

fn read_player_bytes(plain: &[u8]) -> Result<PlayerFile, PlayerFileError> {
    // The byte-walk seam without a caller stream: a deterministic
    // `UnifiedRandom(0)` stand-in for the bare `Main.rand` (no draw unless a
    // saved positive prefix is rejected by `Item.Prefix(int)`).
    let mut rng = tr_core::UnifiedRandom::new(0);
    read_player_bytes_with_rng(plain, &mut rng)
}

fn read_player_bytes_with_rng<T: crate::prefix::PrefixRandom + ?Sized>(
    plain: &[u8],
    rng: &mut T,
) -> Result<PlayerFile, PlayerFileError> {
    let mut r = Reader::new(plain);
    let version = r.i32().ok_or(PlayerFileError::Truncated("version"))?;
    if version < 135 {
        // `LoadPlayer:55804-55811`: a pre-135 file has NO FileMetadata (the
        // C# synthesises `FromCurrentSettings`). Releases 38..134 use the
        // numeric item layout `read_player_fields` walks with its own gates
        // (D3-5); below 38 it walks the legacy string-item layout
        // (`:56230-56293`, c13959) and loads the character like the C#
        // `Deserialize` does (`StatusID.Ok`, no `.bak` promotion). The
        // structural validator ([`looks_like_legacy_player`]) still gates the
        // walk: a short/corrupt pre-38 buffer is damage (`Truncated`, c1464)
        // and the restore arm runs.
        if version >= 38 {
            return read_player_fields(&mut r, version, 0, false, 3, rng);
        }
        if !looks_like_legacy_player(plain) {
            return Err(PlayerFileError::Truncated("pre-135"));
        }
        return read_player_fields(&mut r, version, 0, false, 3, rng);
    }
    // `FileMetadata.Read` (`FileMetadata.cs:45-71`): the magic u64, the
    // revision u32, the favorites u64.
    let magic = r.u64().ok_or(PlayerFileError::Truncated("meta"))?;
    if (magic & 0x00FF_FFFF_FFFF_FFFF) != FILE_METADATA_MAGIC & 0x00FF_FFFF_FFFF_FFFF {
        return Err(PlayerFileError::NotReLogicFormat);
    }
    // `FileMetadata.Read` calls the private `Read` first: the magic,
    // Revision u32 (`FileMetadata.cs:79`) and favourite u64 (`:80`) are ALL
    // read (a short metadata block fails as EndOfStream -> `Truncated`) BEFORE
    // `Read` compares `Type != expectedType` (`:49-53`).
    let revision = r.u32().ok_or(PlayerFileError::Truncated("revision"))?;
    let favorite_bits = r.u64().ok_or(PlayerFileError::Truncated("fav"))?;
    let is_favorite = favorite_bits & 1 == 1;
    let type_byte = (magic >> 56) & 0xFF;
    if type_byte != FILE_TYPE_PLAYER {
        // `FileMetadata.Read(reader, FileType.Player)` (`IO/FileMetadata.cs:49-53`)
        // throws on ANY other type (and `:65-77` on a non-FileType byte), so
        // the exception is never a "player" envelope; the port collapses it to
        // `WrongFileType` (audit c1449 — the old pre-S1-J-3 type-1/279 port
        // artifact acceptance is gone: a Map-typed file is never a character).
        return Err(PlayerFileError::WrongFileType);
    }
    match read_player_fields(&mut r, version, revision, is_favorite, 3, rng) {
        Ok(f) => Ok(f),
        // The port's own pre-S1-J-5 subset files are stamped 279 but are
        // truncated after the inventory and miss `hideMisc`; the C# gates
        // cannot read them. Retry with the port-only shim so old saves load —
        // but ONLY when the buffer ends on a completed write envelope at the
        // shim's structural stop ([`envelope_ends_at`]: the legacy zero pad or
        // the current PKCS7 pad).
        Err(e @ PlayerFileError::Truncated(_)) if version == LEGACY_PORT_RELEASE => {
            let mut r2 = Reader::new(plain);
            r2.skip(4 + 20)
                .ok_or(PlayerFileError::Truncated("legacy"))?;
            match read_legacy_port_subset(&mut r2, revision, is_favorite, rng) {
                // A01-0025: the envelope alone is not enough — a genuine
                // vanilla 279 file chopped at the inventory block boundary
                // also ends on a zero tail at the subset stop; require the
                // subset's own signature ([`legacy_port_subset_plausible`]).
                Ok(f) if envelope_ends_at(plain, r2.pos(), version)
                    && legacy_port_subset_plausible(&f, plain) => Ok(f),
                _ => Err(e),
            }
        }
        // The port's own S1-J-5 increment-1/2 files are stamped 326 (the
        // release of their day) or 329 (the current stamp) but end
        // early: inc1 at `voidVaultInfo` (`Serialize:54863`), inc2 at
        // `hideInfo` (`:54893`). The C# `Deserialize` would run off the end;
        // retry at each shallower depth so those dev characters still load
        // (port-only shims, same pattern as the 279 one above — see
        // `docs/ANALYSIS.md`).
        // D3-2: a GENUINE release-326/329 file can also hit `Truncated` (a damaged
        // vanilla character cut after `hideInfo`), and a plain version gate
        // cannot tell the two apart. The shim therefore requires a write
        // envelope at the walk's exact stop ([`envelope_ends_at`]): the
        // pre-`6e93ec74a` writer's ZERO pad for the 326 stamp (its inc1/inc2
        // files, c13890/c13891) or the current writer's PKCS7 pad (all 329
        // files: a chop inside a zero run cannot produce `n` bytes of value
        // `n`, so it fails honestly and the caller restores `<path>.bak`
        // (D3-3, a15-tw06-3)).
        Err(e @ PlayerFileError::Truncated(_)) if version == RELEASE || version == 326 => {
            // Try the DEEPEST recoverable shim first: an inc1 cut (right
            // after `voidVaultInfo`) also satisfies depth 1, so probing depth
            // 1 first would mask every inc2 file (cut after `hideInfo`) as
            // inc1 and silently drop its buffs/spawn/hideInfo. Depth 2 only
            // fails on a file cut before `hideInfo` completes, which is
            // exactly the inc1 shape — then depth 1 reads the tail it has.
            let mut r2 = Reader::new(plain);
            r2.skip(4 + 20).ok_or(PlayerFileError::Truncated("inc2"))?;
            match read_player_fields(&mut r2, version, revision, is_favorite, 2, rng) {
                Ok(f) if envelope_ends_at(plain, r2.pos(), version) => Ok(f),
                Ok(_) | Err(PlayerFileError::Truncated(_)) => {
                    let mut r3 = Reader::new(plain);
                    r3.skip(4 + 20).ok_or(PlayerFileError::Truncated("inc1"))?;
                    match read_player_fields(&mut r3, version, revision, is_favorite, 1, rng) {
                        Ok(f) if envelope_ends_at(plain, r3.pos(), version) => Ok(f),
                        _ => Err(e),
                    }
                }
                Err(other) => Err(other),
            }
        }
        Err(e) => Err(e),
    }
}

/// Does the plaintext at the shim's structural stop (`pos`) carry a COMPLETED
/// write envelope for a file stamped `version`? Two envelopes exist in the
/// tree:
///
/// * the pre-`6e93ec74a` port writer (inc1 `1d64ade22`, 279 `5fc50f094`)
///   ZERO-padded to the 16-byte alignment (`padded.resize(aligned, 0)` -- no
///   extra block when the length is already aligned), so the tail after `pos`
///   is exactly the alignment remainder, all zeros;
/// * the current writer's PKCS7 (`Player.cs:55457-55465`,
///   `FlushFinalBlock`) -- `n = 16 - len % 16` bytes of value `n`, always 1..=16.
///
/// The zero-pad arm is honoured for the port-era stamps ONLY: the 279 subset
/// (`LEGACY_PORT_RELEASE`) and 326 — the release the old inc1/inc2 writers
/// stamped (`const RELEASE: i32 = 326` in `1d64ade22`/`0b24f2ec6`), so a
/// genuine zero-padded 326 inc1/inc2 file (0..=15 zero bytes, or an aligned
/// empty tail) loads through the 326 retry (c13890/c13891). The current 329
/// stamp is always PKCS7 (`InternalSavePlayerFile`): the alignment remainder
/// of a *chopped* modern ciphertext is also an all-zero run whenever the cut
/// lands in the all-zero buff pairs — the equality `tail.len() == zero_pad`
/// holds for every `pos` within 15 bytes of the end, so it is not evidence of
/// a completed write (a15-plr03-4 / a15-tw06-3). A release-329 chop therefore
/// cannot satisfy the PKCS7 arm (`n` bytes of value `n`) and is refused. The
/// reader still keeps the pad in place for parsing (`PaddingMode.None`,
/// `:55797`), exactly like the C#.
fn envelope_ends_at(plain: &[u8], pos: usize, version: i32) -> bool {
    if pos > plain.len() || plain.len() % 16 != 0 {
        return false;
    }
    let legacy_zero = version == LEGACY_PORT_RELEASE || version == 326;
    let tail = &plain[pos..];
    if tail.is_empty() {
        // An aligned stop with no tail is the pre-`6e93ec74a` port writer's
        // "already aligned" shape (zero pad adds no block). The current
        // writer always appends a FULL 16-byte PKCS7 block when aligned
        // (`FlushFinalBlock`, `Player.cs:55457-55465`), so an empty tail on
        // the current 329 release is a chopped file, never a completed write
        // (c1450).
        return legacy_zero && pos % 16 == 0;
    }
    if legacy_zero {
        // Legacy zero pad: 0..=15 bytes of 0 (empty only when `pos` is aligned).
        let zero_pad = (16 - pos % 16) % 16;
        if tail.len() == zero_pad && tail.iter().all(|&b| b == 0) {
            return true;
        }
    }
    // Current PKCS7 pad: 1..=16 bytes of the pad value.
    let pkcs7 = 16 - pos % 16;
    tail.len() == pkcs7 && tail.iter().all(|&b| b as usize == pkcs7)
}

/// A01-0025: can `plain` be the header of a GENUINE vanilla release-279 file
/// (its stats, read at the `Deserialize` gates `Player.cs:55916-55958` — with
/// `hideMisc` at `:55916-55919`), and does that header's inventory fit? The
/// subset omits `hideMisc` and reads eleven unlock bools, while at release 279
/// the C# reads only `extraAccessory` (`:55959-55962`) and `dd2`
/// (`:55987-55990`), so a genuine 279 header through the inventory ends eight
/// bytes before the subset's stop; a chopped genuine file carries zero bytes
/// there. The old port writer only ever wrote in-game stats, so the header is
/// "plausible" inside the physical ranges (`statLife` <= 600 with the 1.2x
/// Lifeforce cap, `statLifeMax` <= 500, `statMana` <= 400, `statManaMax` <=
/// 200; the wire clamps `:55945-55958`).
fn vanilla_279_stats(plain: &[u8]) -> Option<[i32; 4]> {
    let mut r = Reader::new(plain);
    if r.i32()? != LEGACY_PORT_RELEASE {
        return None;
    }
    r.skip(20)?; // FileMetadata
    r.cs_string_lossy()?; // name
    r.skip(1 + 8 + 4 + 1 + 2)?; // difficulty, playTime, hair, hairDye, two hide bytes
    r.u8()?; // hideMisc (`Player.cs:55916-55919`)
    r.u8()?; // skinVariant
    Some([r.i32()?, r.i32()?, r.i32()?, r.i32()?])
}

/// A01-0025: the port-only 279 subset is accepted only when ITS stats are
/// in-game values and the buffered bytes are NOT also a plausible genuine
/// vanilla-279 header. On a genuine subset the vanilla layout reads shifted
/// bytes (`life = (life >> 8) | (lifeMax & 0xFF) << 24`, normally `lifeMax <<
/// 24` — out of range); on a genuine vanilla file the subset layout sees
/// `hideMisc` as `skinVariant` and every stat shifted by one byte (huge life /
/// mana), so a truncated vanilla file is refused and `read_player_file`
/// promotes `<path>.bak` (`Player.cs:56598-56604`).
fn legacy_port_subset_plausible(file: &PlayerFile, plain: &[u8]) -> bool {
    let subset_sane = (0..=600).contains(&file.life)
        && (0..=500).contains(&file.life_max)
        && (0..=400).contains(&file.mana)
        && (0..=200).contains(&file.mana_max);
    if !subset_sane {
        return false;
    }
    match vanilla_279_stats(plain) {
        Some([life, life_max, mana, mana_max]) => {
            !((0..=600).contains(&life)
                && (0..=500).contains(&life_max)
                && (0..=400).contains(&mana)
                && (0..=200).contains(&mana_max))
        }
        None => true,
    }
}

/// `Player.Deserialize`'s pre-38 body validator (`Player.cs:55858-56503` with
/// the `release < 38` legacy string-item branch `:56230-56293`): the C# has no
/// lower version bound (`LoadPlayer:55803-55819` only compares `>= 135` and
/// `> 329`), so the port walks the legacy string-item branch too (c13959;
/// `ItemID.FromLegacyName`, `ID/ItemID.cs:14654-14718`, is a generated table
/// the port does not carry - the name is consumed and the slot airs, the same
/// policy as the pre-38 world chests). The C# read sequence is independent of
/// the item id resolution (`FromLegacyName` returns 0 for an unknown name,
/// never throws), so the structural walk decides whether a pre-38 buffer is a
/// genuine character and the WHOLE per-release `Deserialize` walk is readable.
///
/// A truncated/shorter buffer makes the C# `BinaryReader` throw `EndOfStream`
/// inside `LoadPlayer`'s try (`:55795-55832`) -> `StatusID.UnknownError` ->
/// `Player.GetFileData` promotes `<path>.bak` (`:56598-56604`). Only a fully
/// parsed body is accepted as a legacy character (c13959); a short one stays
/// damage (`Truncated("pre-135")`, c1464). The C# reads the name with ZERO validation
/// (`:55861-55862`); the 20-char `nameLen` is consulted only on the ERROR
/// path (`:55835`), it never rejects a file, so an empty, overlong or
/// control-character name is still a genuine pre-38 character (a15-plr03-2).
fn looks_like_legacy_player(plain: &[u8]) -> bool {
    let mut r = Reader::new(plain);
    let Some(version) = r.i32() else {
        return false;
    };
    // The caller invokes this only for release < 38; the C# has NO lower
    // bound on the release value (c1451: `LoadPlayer:55803-55819`).
    if version >= 38 {
        return false;
    }
    // `BinaryReader.ReadString` lossily decodes invalid UTF-8 (B9).
    if r.cs_string_lossy().is_none() {
        return false;
    }
    // `:55863-55873`: difficulty byte at >= 17, bool at 10..16, absent below 10.
    if version >= 10 {
        let ok = if version >= 17 {
            r.u8().is_some()
        } else {
            r.boolean().is_some()
        };
        if !ok {
            return false;
        }
    }
    // playTime (`:55874-55881`) is gated >= 138 — never here.
    if r.i32().is_none() {
        return false; // hair (`:55882`)
    }
    // hairDye (82), team (283), hideVisibleAccessory (124/83) and hideMisc
    // (119) are all above 38.
    // `:55920-55938`: 18..106 reads `Male` as a bool; <= 17 derives it from
    // the hair style (no byte).
    if version >= 18 && r.boolean().is_none() {
        return false;
    }
    // stats: statLife, statLifeMax, statMana, statManaMax (`:55943-55958`).
    for _ in 0..4 {
        if r.i32().is_none() {
            return false;
        }
    }
    // Gates 125..254 (extraAccessory, biome torches, dd2, tax, deaths) are all
    // above 38; the seven RGB colours are ungated (`:56003-56009`).
    if r.take(21).is_none() {
        return false;
    }
    // The `release < 38` legacy string-item block (`:56230-56293`): names via
    // ReadString, stacks via ReadInt32, prefixes via ReadByte at >= 36.
    let read_legacy = |r: &mut Reader<'_>, with_stack: bool| -> bool {
        if r.cs_string_lossy().is_none() {
            return false;
        }
        if with_stack && r.i32().is_none() {
            return false;
        }
        version < 36 || r.u8().is_some()
    };
    // armor[0..8] (`:56232-56239`).
    for _ in 0..8 {
        if !read_legacy(&mut r, false) {
            return false;
        }
    }
    // armor[10..13] at release >= 6 (`:56240-56250`).
    if version >= 6 {
        for _ in 0..3 {
            if !read_legacy(&mut r, false) {
                return false;
            }
        }
    }
    // inventory[0..44] (`:56251-56259`).
    for _ in 0..44 {
        if !read_legacy(&mut r, true) {
            return false;
        }
    }
    // inventory[44..48] at release >= 15 (`:56260-56271`).
    if version >= 15 {
        for _ in 0..4 {
            if !read_legacy(&mut r, true) {
                return false;
            }
        }
    }
    // bank[0..20] (`:56272-56280`).
    for _ in 0..20 {
        if !read_legacy(&mut r, true) {
            return false;
        }
    }
    // bank2[0..20] at release >= 20 (`:56281-56292`).
    if version >= 20 {
        for _ in 0..20 {
            if !read_legacy(&mut r, true) {
                return false;
            }
        }
    }
    // The `release < 58` inventory re-index (`:56294-56301`) reads no bytes.
    // buffs at release >= 11 (`:56302-56323`): 10 `(type, time)` pairs below
    // 74 — the zero-type compaction (`num28--; num27--`) always consumes the
    // whole pair count (each iteration advances the read index or shrinks the
    // target).
    if version >= 11 {
        for _ in 0..10 {
            if r.i32().is_none() || r.i32().is_none() {
                return false;
            }
        }
    }
    // spawn points (`:56324-56335`): up to 200 records until the -1 sentinel.
    for _ in 0..200 {
        let Some(sp_x) = r.i32() else {
            return false;
        };
        if sp_x == -1 {
            break;
        }
        if r.i32().is_none() || r.i32().is_none() || r.cs_string_lossy().is_none() {
            return false;
        }
    }
    // hbLocked at release >= 16 (`:56336-56339`); the higher gates (115, 98,
    // 162, ...) are all above 38 and read nothing here.
    if version >= 16 && r.boolean().is_none() {
        return false;
    }
    true
}

/// The bank-slot triple, captured as `(type, stack, prefix)` тАФ the bank slots
/// (`Deserialize:55449-55487`'s `netDefaults(id); stack; Prefix(byte)` read
/// order). For an out-of-range id `netDefaults`тЖТ`SetDefaults` airs the item
/// (`Item.cs:40853-40864`: type 0, stack 0, prefix 0); the read then overwrites
/// `stack` with the file's value and `Prefix` no-ops on air (`CanHavePrefixes`
/// false, `:515-518`) so the prefix stays 0 тАФ id+prefix air, stack rides. The
/// legacy -1..-48 ids ride verbatim (the card model carries no item-defaults
/// tables); anything outside those bands airs like `SetDefaults` does (the
/// ph2 equip policy). There is no `TurnToAir` in the bank read path.
fn read_bank_item<T: crate::prefix::PrefixRandom + ?Sized>(
    r: &mut Reader,
    what: &'static str,
    rng: &mut T,
) -> Result<(i32, i32, u8), PlayerFileError> {
    let id = r.i32().ok_or(PlayerFileError::Truncated(what))?;
    let stack = r.i32().ok_or(PlayerFileError::Truncated(what))?;
    let prefix = r.u8().ok_or(PlayerFileError::Truncated(what))?;
    Ok(air_checked_triple(id, stack, prefix, rng))
}

/// The `release < 38` legacy string-item read (`Player.cs:56251-56292`):
/// `SetDefaults(ItemID.FromLegacyName(fileIO.ReadString(), release))`, then
/// `stack = fileIO.ReadInt32()`, then `Prefix(fileIO.ReadByte())` at
/// `release >= 36` (ARMOUR is the same without the stack, `:56232-56249`). The
/// port carries no generated `ItemID.FromLegacyName` table
/// (`ID/ItemID.cs:13940-14718`) - the same policy as the pre-38 world chests
/// (`tr-core/src/wld/mod.rs`), so the name is consumed and the slot loads as
/// air (`FromLegacyName`'s unknown-name 0 -> `SetDefaults(0)`), the stack
/// riding and the prefix airing (c13959).
fn read_legacy_stack_item(
    r: &mut Reader,
    version: i32,
) -> Result<(i32, i32, u8), PlayerFileError> {
    r.cs_string_lossy()
        .ok_or(PlayerFileError::Truncated("legacyItemName"))?;
    let stack = r
        .i32()
        .ok_or(PlayerFileError::Truncated("legacyItemStack"))?;
    if version >= 36 {
        r.u8()
            .ok_or(PlayerFileError::Truncated("legacyItemPrefix"))?;
    }
    Ok((0, stack, 0))
}

/// The shared `netDefaults`/`stack`/`Prefix` air policy for the triple reads
/// (banks, bank4, loadouts, temp slots, refunds тАФ the verify-sweep audit,
/// `docs/research/99-plr-complete-audit.md`). C# `netDefaults(id)`
/// (`Item.cs:1211-1367`): ids -1..-48 map to real items (the port keeps them
/// verbatim per the ph2 policy); any OTHER negative has no switch case and
/// leaves the fresh air item; ids >= `ItemID.Count` air through `SetDefaults`
/// (`Item.cs:40861-40864`, `:40861-40864`). The stack read then OVERWRITES the
/// aired stack (`Item.cs:42116` / `Player.cs:55359`), and `Prefix` no-ops on
/// the air item (`CanHavePrefixes` false, `Item.cs:515-518`) тАФ including a
/// type-0 slot carrying a nonzero prefix byte. So: an aired id keeps the
/// file's stack (a `netDefaults` no-op negative still clamps it to 0 in
/// `air_checked_triple` below) but airs the prefix; a live id rides verbatim.
/// `Item.netDefaults(int)`'s negative-id switch (`Item.cs:1211-1367`): the
/// legacy ids -1..-48 name the same items the modern ids do. The port used to
/// carry the negative id verbatim; a re-save now writes the real type, as the
/// C# does (D3-8).
pub(crate) fn net_defaults_id(id: i32) -> Option<i32> {
    match id {
        -18..=-1 => Some(3522 + id), // -1 -> 3521, -18 -> 3504
        -24..=-19 => Some(3745 - id), // -19 -> 3764, -24 -> 3769
        -48..=-25 => Some(3528 + id), // -25 -> 3503, -48 -> 3480
        _ => None,
    }
}

/// The C# `Prefix(byte)` applied to a loaded prefix (`Item.Prefix(int)`,
/// `Item.cs:498-613`): `0` and a non-prefixable item (`!CanHavePrefixes`,
/// `:509-512`) carry 0; a positive byte on a prefixable item is validated
/// with `TryGetPrefixStatMultipliersForItem` (`:558`, `:1058-1073`) — an
/// effective prefix rides verbatim with NO RNG draw, an ineffective one is
/// re-rolled through the `while (flag)` loop (`Next(4)` zero arm +
/// `RollAPrefix`, `:535-568`) on the load-time `Main.rand` stream
/// ([`crate::prefix::apply_loaded_prefix`] → `roll_prefix`, c13892-c13899).
/// An out-of-table prefix is NOT rejected by the effect test: the prefix
/// switch has no `default` arm and returns identity multipliers (`:1041`,
/// `:1074`), so it rides verbatim like the C#.
fn checked_prefix<T: crate::prefix::PrefixRandom + ?Sized>(
    kind: i32,
    prefix: u8,
    rng: &mut T,
) -> u8 {
    if prefix == 0 || !(1..ITEM_ID_COUNT).contains(&kind) {
        return prefix;
    }
    crate::prefix::apply_loaded_prefix(kind as u16, prefix, rng)
}

/// `Item.SetDefaults`'s body/epilogue (`Item.cs:3747-3749`, `:41107-41115`):
/// the 226→227 re-point (`:3747-3749`) and the old key moulds 1803..1807 →
/// 1533..1537 (`:41107-41110`) come from the shared `itemdata::canonical_type`
/// table, and an `ItemID.Sets.Deprecated` id (`ItemID.cs:1098`) airs through
/// `TurnToAir()` -> `SetDefaults(0)` (`:41112-41115`, `:42076-42082`).
/// `netDefaults` runs this for every `type >= 0` (`:1358-1361`), so the read
/// paths see the redirected/air type (c13902). A10-0029.
fn canonical_set_defaults_id(id: i32) -> i32 {
    if (1..ITEM_ID_COUNT).contains(&id) {
        let id = i32::from(crate::itemdata::canonical_type(id as u16));
        if crate::item_sorting::DEPRECATED_ITEMS.contains(&(id as u16)) {
            return 0;
        }
        return id;
    }
    id
}

/// The shared `netDefaults`/`stack`/`Prefix` air policy without the `maxStack = 0`
/// clamp: an id in `1..ITEM_ID_COUNT` or the `-1..-48` band rides (prefix
/// checked), any other id airs id+prefix and keeps the file's stack. The
/// `_pendingRefunds` read uses this directly: that list is not in
/// `FixLoadedData_Items` (`Player.cs:56507-56522`), so no `FixAgainstExploit`
/// clamp runs on it.
fn air_checked_triple_keep_stack<T: crate::prefix::PrefixRandom + ?Sized>(
    id: i32,
    stack: i32,
    prefix: u8,
    rng: &mut T,
) -> (i32, i32, u8) {
    if (1..ITEM_ID_COUNT).contains(&id) {
        let id = canonical_set_defaults_id(id);
        if id == 0 {
            // Deprecated id: `TurnToAir()` -> `SetDefaults(0)` airs type+prefix
            // (`Item.cs:41112-41115`); the stack read overwrites (`:42116`).
            return (0, stack, 0);
        }
        (id, stack, checked_prefix(id, prefix, rng))
    } else if let Some(real) = net_defaults_id(id) {
        (real, stack, checked_prefix(real, prefix, rng))
    } else {
        (0, stack, 0)
    }
}

fn air_checked_triple<T: crate::prefix::PrefixRandom + ?Sized>(
    id: i32,
    stack: i32,
    prefix: u8,
    rng: &mut T,
) -> (i32, i32, u8) {
    // A negative id outside the `-1..-48` switch (`Item.cs:1206-1361`) is a
    // `netDefaults` NO-OP (c13951/c13952): the slot stays the fresh `new Item()`
    // with `maxStack = 0` (`:154-156`, `:40844-40846`), so `FixLoadedData_Items`
    // -> `Item.FixAgainstExploit`'s `if (stack > maxStack) stack = maxStack;`
    // (`:41687-41690`) zeroes a positive stack while the favorited bool rides.
    // Every family using this helper (banks, inventory, temp slots, loadouts,
    // bank4) does run `FixAgainstExploit`, so the clamp is applied here.
    let noop_negative = id < 0 && net_defaults_id(id).is_none();
    let (id, stack, prefix) = air_checked_triple_keep_stack(id, stack, prefix, rng);
    if noop_negative {
        (0, stack.min(0), 0)
    } else {
        (id, stack, prefix)
    }
}

/// The equip-pair flavour of [`air_checked_triple`] (no stack in the card
/// model): armor/dye/misc air id+prefix together; the favorited bool is read
/// unconditionally by the caller and rides (`Player.cs:55315`/`:55337`).
fn air_checked_pair<T: crate::prefix::PrefixRandom + ?Sized>(
    id: i32,
    prefix: u8,
    rng: &mut T,
) -> (i32, u8) {
    if (1..ITEM_ID_COUNT).contains(&id) {
        let id = canonical_set_defaults_id(id);
        if id == 0 {
            return (0, 0); // `TurnToAir()` -> `SetDefaults(0)`: air id+prefix (`Item.cs:41112-41115`)
        }
        (id, checked_prefix(id, prefix, rng))
    } else if let Some(real) = net_defaults_id(id) {
        (real, checked_prefix(real, prefix, rng))
    } else {
        (0, 0)
    }
}

/// The full `Player.Deserialize` walk (`Player.cs:55858-56489`) for a file at
/// `version` in `[..=329]`: the numeric item layout at `release >= 38` and the
/// legacy string-item arm below it (`:56230-56293`, c13959). Sub-135 files
/// carry no FileMetadata. Every field the port does not model is consumed and dropped
/// so the cursor stays aligned through the tail; gates that can vary inside the
/// range are kept.
/// `depth` is the port-only truncation-retry selector for the port's own
/// pre-inc3 files тАФ never below 3 for genuine vanilla files:
/// 1 = stop at `voidVaultInfo` (`:56227`, the inc1 files),
/// 2 = stop at `hideInfo` (`:56347`, the inc2 files),
/// 3 = the full `Deserialize` walk through the dialogues (`:56487`).
fn read_player_fields<T: crate::prefix::PrefixRandom + ?Sized>(
    r: &mut Reader,
    version: i32,
    revision: u32,
    is_favorite: bool,
    depth: u8,
    rng: &mut T,
) -> Result<PlayerFile, PlayerFileError> {
    // `Player.LoadPlayer` (`Player.cs:55812-55818`): for a version > 329 the
    // C# sets `LaterVersion` and then reads the name INSIDE the try
    // (`:55815`); an unreadable/EOF name throws -> catch -> `UnknownError`, so
    // `GetFileData` promotes `<path>.bak` (`:56600-56602`). Only a readable
    // name yields `LaterVersion` (c13885).
    if version > RELEASE {
        r.cs_string_lossy().ok_or(PlayerFileError::Truncated("name"))?;
        return Err(PlayerFileError::LaterVersion(version));
    }
    // The per-player tail the walk captures as it goes тАФ created up-front so
    // the header fields land on it too; defaults for the sections a shallower
    // port-only depth (or an older release gate) never reaches.
    let mut tail = PlayerTail::default();
    // `Deserialize:55861`: `BinaryReader.ReadString` replaces invalid UTF-8
    // with U+FFFD and keeps the walk aligned instead of rejecting the file (B9).
    let name = r.cs_string_lossy().ok_or(PlayerFileError::Truncated("name"))?;
    // `Deserialize:55139-55149`: difficulty is a byte at release >= 17, a
    // bool (true -> 2) at 10..16, and absent below 10 (D3-5).
    let difficulty = if version >= 17 {
        r.u8().ok_or(PlayerFileError::Truncated("difficulty"))?
    } else if version >= 10 {
        if r.boolean().ok_or(PlayerFileError::Truncated("difficulty"))? {
            2
        } else {
            0
        }
    } else {
        0
    };
    // playTime ticks (`:55874-55881`, gate 138) тАФ W4-f44 ph3 rides them.
    // The gate can vary inside the accepted [135, 329] range: a genuine
    // 135..137 file carries NO playtime i64 (`SetPlayTime(TimeSpan.Zero)`),
    // the verify-sweep audit caught the unconditional read desyncing those.
    if version >= 138 {
        tail.play_time_ticks = r.u64().ok_or(PlayerFileError::Truncated("playtime"))? as i64;
    }
    let mut hair = r.i32().ok_or(PlayerFileError::Truncated("hair"))?;
    if hair >= 228 {
        hair = 0; // `:55159-55162`
    }
    // hairDye (`:55163-55166`, gate 82); a pre-82 file has none.
    if version >= 82 {
        tail.hair_dye = r.u8().ok_or(PlayerFileError::Truncated("hairDye"))?;
    }
    if version >= 283 {
        tail.team = r.u8().ok_or(PlayerFileError::Truncated("team"))?; // `:55167-55170`
    }
    // hideVisibleAccessory: two BitsBytes (`:55171-55183`, gate 124), one
    // BitsByte at 83..123, absent below 83 (D3-5).
    let mut hide_visible_accessory = [false; 10];
    if version >= 124 {
        let hide1 = r.u8().ok_or(PlayerFileError::Truncated("hide1"))?;
        let hide2 = r.u8().ok_or(PlayerFileError::Truncated("hide2"))?;
        for (i, slot) in hide_visible_accessory.iter_mut().enumerate() {
            *slot = if i < 8 { hide1 & (1 << i) != 0 } else { hide2 & (1 << (i - 8)) != 0 };
        }
    } else if version >= 83 {
        let hide1 = r.u8().ok_or(PlayerFileError::Truncated("hide1"))?;
        for (i, slot) in hide_visible_accessory[..8].iter_mut().enumerate() {
            *slot = hide1 & (1 << i) != 0;
        }
    }
    // hideMisc (`:55192-55195`, gate 119).
    let hide_misc = if version >= 119 {
        r.u8().ok_or(PlayerFileError::Truncated("hideMisc"))?
    } else {
        0
    };
    // skinVariant: a byte at >= 107; below it `Male` is a bool (`:55196-55218`).
    // `Male` is a property whose setter moves the variant through
    // `PlayerVariantID.Sets.AltGenderReference` (`Player.cs:3405-3424`): from
    // the ctor variant 0, `false` selects the female starter variant 4.
    let mut skin_variant = if version >= 107 {
        r.u8().ok_or(PlayerFileError::Truncated("skin"))?
    } else if version >= 18 {
        if !r.boolean().ok_or(PlayerFileError::Truncated("male"))? {
            4
        } else {
            0
        }
    } else if matches!(hair, 5 | 6 | 9 | 11) {
        // `:55920-55930`: release <= 17 derives `Male` from the hair style
        // (5/6/9/11 are female), with NO byte in the stream. `Male = false`
        // lands on the ctor variant 0's AltGenderReference = 4.
        4
    } else {
        0
    };
    if version < 161 && skin_variant == 7 {
        skin_variant = 9; // `:55215-55218`
    }
    let life = r.i32().ok_or(PlayerFileError::Truncated("life"))?;
    let mut life_max = r.i32().ok_or(PlayerFileError::Truncated("lifeMax"))?;
    life_max = life_max.min(500); // `:55221-55224`
    let mut mana = r.i32().ok_or(PlayerFileError::Truncated("mana"))?;
    let mut mana_max = r.i32().ok_or(PlayerFileError::Truncated("manaMax"))?;
    mana_max = mana_max.min(200); // `:55227-55230`
    mana = mana.min(400); // `:55231-55234`
    // The unlock/seed bools (`:55235-55262`) тАФ the verify-sweep rides them
    // (they used to be consumed-and-dropped / written fresh).
    tail.extra_accessory = if version >= 125 {
        r.boolean().ok_or(PlayerFileError::Truncated("extra"))?
    } else {
        false
    }; // gate 125
    // The unlock/seed bools (`:55235-55262`). The six one-use flags are
    // DIFFERENT C# fields from the array view below, so the walk reads the
    // block exactly once and mirrors it onto both struct views.
    let mut used_aegis_fruit = false; // W4-g89 — set by the 260+ block below
    let mut used_gummy_worm = false; // W4-g89 — same block, fifth bool
    let mut used_ambrosia = false; // W4-g89c — same block, sixth bool
    let mut used_aegis_crystal = false; // W4-g89i — same block, FIRST bool
    let mut used_arcane_crystal = false;
    let mut used_galaxy_pearl = false;
    // `ateArtisanBread` (`:55245`, gate 256 inside the 229 block) — W4-g90
    // models it; below 256 the ctor default false stands (`:56077`).
    if version >= 229 {
        tail.unlocked_biome_torches = r.boolean().ok_or(PlayerFileError::Truncated("bt1"))?;
        // `:55242` reads into the UsingBiomeTorches SETTER
        // (`Player.cs:3947-3950`): `builderAccStatus[11] = !value` тАФ the
        // bool has no field of its own. The raw byte still rides
        // `using_biome_torches` (file-verbatim transport); the live state
        // is slot 11. The builder-array read (`:56359-56377`, count 12 at
        // >= 230) runs LATER and overwrites slot 11 from the file тАФ the
        // C# order; below 230 the setter's value stands (final re-diff).
        tail.using_biome_torches = r.boolean().ok_or(PlayerFileError::Truncated("bt2"))?;
        tail.builder_acc_status[11] = i32::from(!tail.using_biome_torches);
        if version >= 256 {
            tail.ate_artisan_bread = r.boolean().ok_or(PlayerFileError::Truncated("bread"))?;
        }
        if version >= 324 {
            r.boolean().ok_or(PlayerFileError::Truncated("extra324"))?; // `:55247-55250` тАФ the dead slot, read-dropped
        }
        if version >= 260 {
            // The six shimmer/permanent unlocks (`:55979-55984`): read the
            // block ONCE (6 bools), then mirror it onto both struct views
            // (the `used_upgrades` array and the individual fields).
            for slot in tail.used_upgrades.iter_mut() {
                *slot = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
            }
            used_aegis_crystal = tail.used_upgrades[0]; // `:55255`
            used_aegis_fruit = tail.used_upgrades[1]; // `:55256`
            used_arcane_crystal = tail.used_upgrades[2]; // `:55257`
            used_galaxy_pearl = tail.used_upgrades[3]; // `:55258`
            used_gummy_worm = tail.used_upgrades[4]; // `:55259`
            used_ambrosia = tail.used_upgrades[5]; // `:55260`
        }
    }
    if version >= 182 {
        tail.downed_dd2_any_difficulty = r.boolean().ok_or(PlayerFileError::Truncated("dd2"))?;
    }
    tail.tax_money = if version >= 128 {
        r.i32().ok_or(PlayerFileError::Truncated("tax"))?
    } else {
        0
    };
    if version >= 254 {
        tail.deaths_pve = r.i32().ok_or(PlayerFileError::Truncated("pve"))?;
        tail.deaths_pvp = r.i32().ok_or(PlayerFileError::Truncated("pvp"))?;
    }
    let mut colors = [[0u8; 3]; 7];
    for color in colors.iter_mut() {
        for b in color.iter_mut() {
            *b = r.u8().ok_or(PlayerFileError::Truncated("color"))?;
        }
    }
    // The armor: 20 slots x (id, prefix[, favorited >= 322]) (`:55306-55318`);
    // a 38..123 file reads 11 slots (16 from 81) into the C#'s offset map
    // with no favourited byte (`:55288-55304`, D3-5).
    let mut armor = [(0i32, 0u8, false); 20];
    if version < 38 {
        // c13959: `Deserialize`'s `release < 38` legacy string-item arm
        // (`Player.cs:56232-56250`): armor[0..8], then armor[10..13] at
        // release >= 6 - each a legacy item NAME (+ a prefix byte at
        // release >= 36), no stack, loaded as air (`read_legacy_stack_item`).
        let slots = [0usize, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12];
        let count = if version >= 6 { slots.len() } else { 8 };
        for &i in &slots[..count] {
            r.cs_string_lossy()
                .ok_or(PlayerFileError::Truncated("legacyArmor"))?;
            if version >= 36 {
                r.u8()
                    .ok_or(PlayerFileError::Truncated("legacyArmorPrefix"))?;
            }
            armor[i] = (0, 0, false);
        }
    } else if version >= 124 {
        for slot in armor.iter_mut() {
            let id = r.i32().ok_or(PlayerFileError::Truncated("armor"))?;
            let prefix = r.u8().ok_or(PlayerFileError::Truncated("armorPrefix"))?;
            let mut fav = false;
            if version >= 322 {
                fav = r.boolean().ok_or(PlayerFileError::Truncated("armorFav"))?;
            }
            let (id, prefix) = air_checked_pair(id, prefix, rng);
            *slot = (id, prefix, fav);
        }
    } else {
        let count = if version >= 81 { 16 } else { 11 };
        for l in 0..count {
            let slot = if l >= 8 { l + 2 } else { l };
            let id = r.i32().ok_or(PlayerFileError::Truncated("armor"))?;
            let prefix = r.u8().ok_or(PlayerFileError::Truncated("armorPrefix"))?;
            let (id, prefix) = air_checked_pair(id, prefix, rng);
            armor[slot] = (id, prefix, false);
        }
    }
    // The dye: `num4` slots x (id, prefix[, favorited >= 322]) (`:55319-55340`):
    // 3 slots from release 47, 8 from 81, 10 from 124.
    let mut dye = [(0i32, 0u8, false); 10];
    if version >= 47 {
        let count = if version >= 124 {
            10
        } else if version >= 81 {
            8
        } else {
            3
        };
        for slot in dye[..count].iter_mut() {
            let id = r.i32().ok_or(PlayerFileError::Truncated("dye"))?;
            let prefix = r.u8().ok_or(PlayerFileError::Truncated("dyePrefix"))?;
            let mut fav = false;
            if version >= 322 {
                fav = r.boolean().ok_or(PlayerFileError::Truncated("dyeFav"))?;
            }
            let (id, prefix) = air_checked_pair(id, prefix, rng);
            *slot = (id, prefix, fav);
        }
    }
    // The inventory: 58 slots (`:55341-55367`); a 38..57 file reads 48
    // (`:55368-55385`), then moves 40..48 to 50..58 (`:55570-55577`, D3-5).
    let mut inventory = [(0i32, 0i32, 0u8); 58];
    let mut inv_favorites: u64 = 0;
    if version < 38 {
        // c13959: the legacy string-item arm (`Player.cs:56251-56271`):
        // inventory[0..44], then inventory[44..48] at release >= 15 - each a
        // legacy item NAME + stack (+ prefix at release >= 36), loaded as air
        // with the stack riding (`read_legacy_stack_item`).
        let inv_count = if version >= 15 { 48 } else { 44 };
        for slot in inventory[..inv_count].iter_mut() {
            *slot = read_legacy_stack_item(r, version)?;
        }
    } else {
        let inv_count = if version >= 58 { 58 } else { 48 };
        for i in 0..inv_count {
            let id = r.i32().ok_or(PlayerFileError::Truncated("invId"))?;
            let stack = r.i32().ok_or(PlayerFileError::Truncated("invStack"))?;
            let prefix = r.u8().ok_or(PlayerFileError::Truncated("invPrefix"))?;
            if version >= 114 {
                let fav = r.boolean().ok_or(PlayerFileError::Truncated("invFav"))?;
                if id < ITEM_ID_COUNT && fav {
                    inv_favorites |= 1 << i;
                }
            }
            if id >= ITEM_ID_COUNT {
                // `netDefaults(0)` airs the item; the file's stack/prefix are
                // consumed but never land (`:55346-55354`).
                continue;
            }
            inventory[i] = air_checked_triple(id, stack, prefix, rng);
        }
    }
    if version < 58 {
        // `:55570-55577`: the old armour loop put slots 40..48 in the
        // inventory array; the C# moves them to 50..58 and airs the source.
        for i in 40..48 {
            inventory[i + 10] = inventory[i];
            inventory[i] = (0, 0, 0);
        }
    }
    // --- the post-inventory tail the old subset never reached -------------
    // miscEquips + miscDyes: 5 x (equip id/prefix, dye id/prefix)
    // (`:55387-55447`, gate 117). The < 136 arm reads only FOUR pairs тАФ
    // slot 1 is skipped (`num10 != 1`, `:55391-55393`), so a genuine 135
    // file carries 4 pairs mapping to slots 0/2/3/4 (the verify-sweep
    // audit; >= 136 reads all five, `:55420-55447`). W4-f44 ph2 captures
    // the interleaved pairs verbatim (`Serialize:54831-54837`'s order).
    let mut misc = [(0i32, 0u8, 0i32, 0u8); 5];
    if version >= 117 {
        for (i, slot) in misc.iter_mut().enumerate() {
            if version < 136 && i == 1 {
                continue; // `:55393` — no bytes for slot 1 below 136
            }
            let eq_id = r.i32().ok_or(PlayerFileError::Truncated("miscEquip"))?;
            let eq_prefix = r.u8().ok_or(PlayerFileError::Truncated("miscEquipPrefix"))?;
            let dye_id = r.i32().ok_or(PlayerFileError::Truncated("miscDye"))?;
            let dye_prefix = r.u8().ok_or(PlayerFileError::Truncated("miscDyePrefix"))?;
            let (eq_id, eq_prefix) = air_checked_pair(eq_id, eq_prefix, rng);
            let (dye_id, dye_prefix) = air_checked_pair(dye_id, dye_prefix, rng);
            *slot = (eq_id, eq_prefix, dye_id, dye_prefix);
        }
    }
    // bank + bank2: 40 slots x (id, stack, prefix) each (`:55449-55462`);
    // a pre-58 file reads 20 (`:55464-55477`, D3-5).
    let bank_count = if version >= 58 { 40 } else { 20 };
    // The legacy arm gates bank2 on `release >= 20` (`:56281-56292`); the
    // numeric arm (>= 38) always reads it, and 38 >= 20.
    let bank2_count = if version >= 20 { bank_count } else { 0 };
    for slot in tail.bank.iter_mut().take(bank_count) {
        // c13959: a pre-38 file reads the legacy string-item form
        // (`Player.cs:56272-56280`), not the numeric triple.
        *slot = if version < 38 {
            read_legacy_stack_item(r, version)?
        } else {
            read_bank_item(r, "bank", rng)?
        };
    }
    for slot in tail.bank2.iter_mut().take(bank2_count) {
        *slot = if version < 38 {
            read_legacy_stack_item(r, version)?
        } else {
            read_bank_item(r, "bank2", rng)?
        };
    }
    if version >= 182 {
        for slot in tail.bank3.iter_mut() {
            *slot = read_bank_item(r, "bank3", rng)?; // `:55479-55487`
        }
    }
    // `Player.bank4` тАФ the Void Bag's 40 slots (`:55488-55500`); the C#
    // `netDefaults(type)` airs a type >= ItemID.Count inside
    // `Item.DeserializeFrom` (`Item.cs:42113`), then the stack read
    // OVERWRITES the aired stack (`:49924`), `Prefix` no-ops on air
    // (`:49925` тЖТ `:515-518`) and the favourited bool rides (`:49928`);
    // the final `type >= Count тЖТ TurnToAir` check (`:49930-49933`) sees
    // type 0 and no-ops. So an aired slot keeps stack + favorited тАФ
    // the verify-sweep audit corrected the old whole-slot drop.
    let mut bank4 = [(0i32, 0i32, 0u8, false); 40];
    if version >= 198 {
        for slot in bank4.iter_mut() {
            let id = r.i32().ok_or(PlayerFileError::Truncated("bank4"))?;
            let stack = r.i32().ok_or(PlayerFileError::Truncated("bank4Stack"))?;
            let prefix = r.u8().ok_or(PlayerFileError::Truncated("bank4Prefix"))?;
            let mut fav = false;
            if version >= 255 {
                fav = r.boolean().ok_or(PlayerFileError::Truncated("bank4Fav"))?;
            }
            let (id, stack, prefix) = air_checked_triple(id, stack, prefix, rng);
            *slot = (id, stack, prefix, fav);
        }
    }
    let mut void_vault_info = 0u8;
    if version >= 199 {
        void_vault_info = r.u8().ok_or(PlayerFileError::Truncated("voidVault"))?;
        // `:55501-55504`
    }
    // Fold the fields captured after the tail's creation point into it.
    tail.void_vault_info = void_vault_info;
    tail.bank4 = bank4;
    tail.armor = armor;
    tail.dye = dye;
    tail.misc = misc;
    tail.hide_visible_accessory = hide_visible_accessory;
    tail.hide_misc = hide_misc;
    if depth <= 1 {
        // The port-only retry for increment-1 files (see `read_player_bytes`).
        return Ok(finish_player_file(
            name,
            difficulty,
            skin_variant,
            hair,
            life,
            life_max,
            mana,
            mana_max,
            [
                used_aegis_crystal,
                used_arcane_crystal,
                used_galaxy_pearl,
                used_gummy_worm,
                used_ambrosia,
            ],
            colors,
            inventory,
            inv_favorites,
            used_aegis_fruit,
            is_favorite,
            revision,
            tail,
        ));
    }
    // --- S1-J-5 increment 2: buffs through hideInfo (`:56302-56347`) ------
    // buffs (`:56302-56323`, gate 11): the slot count is 10 below 74, 22,
    // and 44 at >= 252 (`Player.maxBuffs`, `Player.cs:1492`). The zero-type
    // compaction (`num28--; num27--`, `:56317-56321`) still consumes exactly
    // `count` (type, time) pairs тАФ each iteration advances either the read
    // index or shrinks the target. W4-f44 ph3: the compacted live pairs ride.
    if version >= 11 {
        let mut count: i32 = if version < 74 { 10 } else { 22 };
        if version >= 252 {
            count = 44;
        }
        let mut i: i32 = 0;
        while i < count {
            let buff_type = r.i32().ok_or(PlayerFileError::Truncated("buffType"))?;
            let buff_time = r.i32().ok_or(PlayerFileError::Truncated("buffTime"))?;
            if buff_type == 0 {
                i -= 1;
                count -= 1;
            } else {
                tail.buffs.push((buff_type, buff_time));
            }
            i += 1;
        }
    }
    // spawn points (`:56324-56335`, ungated): up to 200 records, each
    // (spX, spY, spI, spN); spX == -1 is the end sentinel. W4-f44 ph3: the
    // records ride verbatim (an spX of -1 inside a record ends the read,
    // exactly like the C# loop тАФ no special case).
    for _ in 0..200 {
        let sp_x = r.i32().ok_or(PlayerFileError::Truncated("spawnX"))?;
        if sp_x == -1 {
            break;
        }
        let sp_y = r.i32().ok_or(PlayerFileError::Truncated("spawnY"))?;
        let sp_i = r.i32().ok_or(PlayerFileError::Truncated("spawnI"))?;
        let sp_n = r.cs_string_lossy().ok_or(PlayerFileError::Truncated("spawnN"))?;
        tail.spawn_points.push((sp_x, sp_y, sp_i, sp_n));
    }
    if version >= 16 {
        tail.hb_locked = r.boolean().ok_or(PlayerFileError::Truncated("hbLocked"))?; // `:56336-56339`
    }
    if version >= 115 {
        for hide in tail.hide_info.iter_mut() {
            *hide = r.boolean().ok_or(PlayerFileError::Truncated("hideInfo"))?; // `:56340-56347`
        }
    }
    if depth <= 2 {
        // The port-only retry for increment-2 files (see `read_player_bytes`).
        return Ok(finish_player_file(
            name,
            difficulty,
            skin_variant,
            hair,
            life,
            life_max,
            mana,
            mana_max,
            [
                used_aegis_crystal,
                used_arcane_crystal,
                used_galaxy_pearl,
                used_gummy_worm,
                used_ambrosia,
            ],
            colors,
            inventory,
            inv_favorites,
            used_aegis_fruit,
            is_favorite,
            revision,
            tail,
        ));
    }
    // --- S1-J-5 increment 3: the Deserialize tail (`:56348-56487`) --------
    if version >= 98 {
        tail.angler_quests_finished =
            r.i32().ok_or(PlayerFileError::Truncated("angler"))?; // `:56348-56351`
    }
    if version >= 162 {
        for binding in tail.dpad_bindings.iter_mut() {
            *binding = r.i32().ok_or(PlayerFileError::Truncated("dpad"))?; // `:56352-56358`
        }
    }
    if version >= 164 {
        // The builderAccStatus count gate (`:56359-56377`): 8, then 10 at
        // 167, 11 at 197, 12 at 230. W4-f44 ph3: the slots ride; the
        // < 210 / < 249 fixups (`:56378-56397`) mutate state only тАФ no
        // extra bytes.
        let mut count = 8;
        if version >= 167 {
            count = 10;
        }
        if version >= 197 {
            count = 11;
        }
        if version >= 230 {
            count = 12;
        }
        for slot in tail.builder_acc_status[..count].iter_mut() {
            *slot = r.i32().ok_or(PlayerFileError::Truncated("builderAcc"))?;
        }
        if version < 210 {
            tail.builder_acc_status[0] = 1; // `:56378-56381`
        }
        if version < 249 {
            // `:56382-56397`: the Terraprisma-in-inventory check (3611).
            if inventory.iter().any(|(id, _, _)| *id == 3611) {
                tail.builder_acc_status[1] = 1;
            }
        }
    }
    if version >= 181 {
        tail.bartender_quest_log =
            r.i32().ok_or(PlayerFileError::Truncated("bartender"))?; // `:56399-56402`
    }
    if version >= 200 {
        // dead + the conditional respawnTimer (`:56403-56410`); the timer
        // reads through `Utils.Clamp(0, 60000)` (`:56408`).
        tail.dead = r.boolean().ok_or(PlayerFileError::Truncated("dead"))?;
        if tail.dead {
            let timer = r.i32().ok_or(PlayerFileError::Truncated("respawn"))?;
            tail.respawn_timer = timer.clamp(0, 60000);
        }
    }
    if version >= 202 {
        tail.last_saved_binary = r.u64().ok_or(PlayerFileError::Truncated("lastSaved"))? as i64; // `:56411-56415`
    }
    if version >= 206 {
        tail.golfer_score = r.i32().ok_or(PlayerFileError::Truncated("golfer"))?; // `:56416-56419`
    }
    if version >= 218 {
        // creativeTracker.Load -> CreativeUnlocksTracker.Load
        // (`CreativeUnlocksTracker.cs:14-17`) -> ItemsSacrificedUnlocksTracker
        // .Load (`ItemsSacrificedUnlocksTracker.cs:171-186`): the >= 282 bool
        // then the (string, i32) sacrifice pairs, which the tracker STORES
        // (`_sacrificeCountByItemPersistentId[key] = value`, `:194`). Carried
        // in `tail.research` to the writer (:2510-2515) / `research::save_pairs`
        // (saveglue.rs:719) — never dropped.
        if version >= 282 {
            r.boolean().ok_or(PlayerFileError::Truncated("sacrFlag"))?;
        }
        let n = r.i32().ok_or(PlayerFileError::Truncated("sacrCount"))?;
        for _ in 0..n {
            let key = r.cs_string_lossy().ok_or(PlayerFileError::Truncated("sacrKey"))?;
            let val = r.i32().ok_or(PlayerFileError::Truncated("sacrVal"))?;
            // `ItemsSacrificedUnlocksTracker.Load` (`:182-194`): the key is
            // canonicalised through the ContentSamples persistent-id tables and
            // the dictionary write is last-wins (duplicates collapse), so the
            // re-save emits each unique canonical key once (c13904/c13905).
            let key = crate::research::canonical_persistent_id(&key);
            crate::research::upsert_research_row(&mut tail.research, key, val);
        }
    }
    if version >= 214 {
        // LoadTemporaryItemSlotContents (`Player.cs:55686-55709`): one
        // BitsByte, then an Item.DeserializeFrom triple per set bit 0..3.
        // W4-f44 ph3: the slots ride; the triple airs id+prefix on an
        // out-of-band id while the stack rides (`air_checked_triple`, the
        // verify-sweep audit тАФ the aired `netDefaults` is overwritten by
        // the stack read, `Item.cs:42113-42126`).
        let bits = r.u8().ok_or(PlayerFileError::Truncated("tempSlots"))?;
        for (i, slot) in tail.temp_slots.iter_mut().enumerate() {
            if bits & (1 << i) != 0 {
                let id = r.i32().ok_or(PlayerFileError::Truncated("tempItem"))?;
                let stack = r.i32().ok_or(PlayerFileError::Truncated("tempItem"))?;
                let prefix = r.u8().ok_or(PlayerFileError::Truncated("tempItem"))?;
                *slot = Some(air_checked_triple(id, stack, prefix, rng));
            }
        }
    }
    if version >= 220 {
        // CreativePowerManager.LoadToPlayer (`CreativePowerManager.cs:197-215`):
        // while(bool) { u16 id; the power's Load }. The three per-player
        // powers: Godmode (5) / FarPlacementRange (11) read one bool
        // (`CreativePowers.cs:705-707`/`:744-746` shape), SpawnRate (14) one
        // f32 (`:1717-1719` shape). An unknown id BREAKS the loop in the C#
        // (`:203-206`) тАФ mirror that instead of guessing a payload size.
        // W4-f44 ph2: the loaded values ride the tail; the C# then resets
        // them for non-Journey characters (`difficulty != 3`, `:211-214`)
        // after the whole walk тАФ mirrored in `finish_player_file`.
        loop {
            let more = r.boolean().ok_or(PlayerFileError::Truncated("powerFlag"))?;
            if !more {
                break;
            }
            let id = r.u16().ok_or(PlayerFileError::Truncated("powerId"))?;
            match id {
                5 => {
                    tail.powers.godmode =
                        r.boolean().ok_or(PlayerFileError::Truncated("powerBool"))?;
                }
                11 => {
                    tail.powers.far_placement =
                        r.boolean().ok_or(PlayerFileError::Truncated("powerBool"))?;
                }
                14 => {
                    tail.powers.spawn_rate =
                        r.f32().ok_or(PlayerFileError::Truncated("powerSlider"))?;
                }
                // A registered power that is not `IPersistentPerPlayerContent`
                // has no payload; the C# keeps looping (`:202-209`). Ids 0..=14
                // are the 15 registrations of `Initialize` (`:90-105`); only an
                // unregistered id breaks (`:202-205`).
                0..=14 => {}
                _ => break, // unknown id (`CreativePowerManager.cs:202-205`)
            }
        }
    }
    if version >= 253 {
        tail.super_cart = r.u8().ok_or(PlayerFileError::Truncated("superCart"))?; // `:56434-56438`
    } else {
        // `:56440-56443`: the unlock derives from `HasItemInAnyInventory(3353)`
        // (`:56658-56697`, `HasItem` needs stack > 0 `:56621-56631`); the
        // enabled bit keeps its field default true (`:2038`). The equip
        // arrays carry no stack in the card model, so a non-air equip slot
        // stands in for stack > 0 (documented in ANALYSIS).
        let has_cart = inventory.iter().any(|(id, stack, _)| *id == 3353 && *stack > 0)
            || tail.armor.iter().any(|(id, _, _)| *id == 3353)
            || tail.dye.iter().any(|(id, _, _)| *id == 3353)
            || tail.misc.iter().any(|(eq, _, dye, _)| *eq == 3353 || *dye == 3353)
            || tail.bank.iter().chain(tail.bank2.iter()).chain(tail.bank3.iter())
                .any(|(id, stack, _)| *id == 3353 && *stack > 0)
            || tail.bank4.iter().any(|(id, stack, _, _)| *id == 3353 && *stack > 0);
        tail.super_cart = u8::from(has_cart) | 2;
    }
    if version >= 262 {
        // CurrentLoadoutIndex + the three loadouts (`:56444-56451`);
        // EquipmentLoadout.Deserialize (`EquipmentLoadout.cs:47-61`):
        // 20 armor + 10 dye x (type, stack, prefix[, favorited >= 322])
        // then Hide[10] bools. `Item.DeserializeFrom` airs id+prefix on an
        // out-of-band type while the stack + favourited ride
        // (`air_checked_triple`, the verify-sweep audit тАФ `Item.cs:42113-42126`).
        let idx = r.i32().ok_or(PlayerFileError::Truncated("loadoutIdx"))?;
        // `Utils.Clamp(idx, 0, Loadouts.Length - 1)` (`:56447`).
        tail.current_loadout = idx.clamp(0, 2);
        for loadout in tail.loadouts.iter_mut() {
            for slot in loadout.armor.iter_mut().chain(loadout.dye.iter_mut()) {
                let id = r.i32().ok_or(PlayerFileError::Truncated("loadoutItem"))?;
                let stack = r
                    .i32()
                    .ok_or(PlayerFileError::Truncated("loadoutStack"))?;
                let prefix = r
                    .u8()
                    .ok_or(PlayerFileError::Truncated("loadoutPrefix"))?;
                let mut fav = false;
                if version >= 322 {
                    fav = r.boolean().ok_or(PlayerFileError::Truncated("loadoutFav"))?;
                }
                let (id, stack, prefix) = air_checked_triple(id, stack, prefix, rng);
                *slot = (id, stack, prefix, fav);
            }
            for hide in loadout.hide.iter_mut() {
                *hide = r.boolean().ok_or(PlayerFileError::Truncated("loadoutHide"))?;
            }
        }
    }
    if version >= 280 {
        tail.voice_variant = r.u8().ok_or(PlayerFileError::Truncated("voice"))?; // `:56453-56456`
    } else {
        // `:56457-56462`: the skinVariant clamp (done in finish_player_file),
        // then voiceVariant = Male ? 1 : 2. `Male` reads
        // `PlayerVariantID.Sets.Male[skinVariant]` (`Player.cs:3405-3410`,
        // the set {0,1,2,3,8,10}, `ID/PlayerVariantID.cs:9`); the variant is
        // clamped first exactly like `:56459`.
        let variant = (skin_variant as i32).clamp(0, PLAYER_VARIANT_COUNT - 1);
        let male = matches!(variant, 0 | 1 | 2 | 3 | 8 | 10);
        tail.voice_variant = if male { 1 } else { 2 };
        tail.voice_pitch_offset = 0.0;
    }
    if version >= 281 {
        tail.voice_pitch_offset =
            r.f32().ok_or(PlayerFileError::Truncated("voicePitch"))?; // `:56463-56466`
    } else {
        tail.voice_pitch_offset = 0.0; // `:56467-56470`
    }
    if version >= 300 {
        // _pendingRefunds (`:56471-56479`): count + Item.DeserializeFrom
        // triples. W4-f44 ph3: the triples ride; an out-of-band id airs
        // id+prefix while the stack rides (`air_checked_triple`, the
        // verify-sweep audit тАФ `Item.cs:42113-42126`).
        let n = r.i32().ok_or(PlayerFileError::Truncated("refundCount"))?;
        // `:56473` allocates `new Item[count]` from the file int; a negative
        // count throws in the C# and fails the load (the `.bak` promotion
        // path). `0..n` would read nothing and keep walking from a misaligned
        // cursor, silently accepting a corrupt file (B7).
        if n < 0 {
            return Err(PlayerFileError::Truncated("refundCount"));
        }
        for _ in 0..n {
            let id = r.i32().ok_or(PlayerFileError::Truncated("refundItem"))?;
            let stack = r.i32().ok_or(PlayerFileError::Truncated("refundItem"))?;
            let prefix = r.u8().ok_or(PlayerFileError::Truncated("refundItem"))?;
            tail.refunds.push(air_checked_triple_keep_stack(id, stack, prefix, rng));
        }
    }
    if version >= 310 {
        // oneTimeDialoguesSeen (`:56480-56487`): count + strings. W4-f44
        // ph3: the strings ride; `.Add` on the HashSet dedupes, so the port
        // keeps first occurrences only. The write order is
        // `List<string>(HashSet)` enumeration (unspecified; insertion order in
        // practice), so multi-entry byte parity is empirical (B10).
        let n = r.i32().ok_or(PlayerFileError::Truncated("dialogueCount"))?;
        for _ in 0..n {
            let key = r.cs_string_lossy().ok_or(PlayerFileError::Truncated("dialogue"))?;
            if !tail.dialogues.contains(&key) {
                tail.dialogues.push(key);
            }
        }
    }
    // `LoadPlayer_LastMinuteFixes` (`:56555`) clamps skinVariant to the
    // variant set (done in `finish_player_file`).
    Ok(finish_player_file(
        name,
        difficulty,
        skin_variant,
        hair,
        life,
        life_max,
        mana,
        mana_max,
        [
            used_aegis_crystal,
            used_arcane_crystal,
            used_galaxy_pearl,
            used_gummy_worm,
            used_ambrosia,
        ],
        colors,
        inventory,
        inv_favorites,
        used_aegis_fruit,
        is_favorite,
        revision,
        tail,
    ))
}

/// The per-player payloads the walk captures past the character-card state тАФ
/// the void vault (bank4 + the info byte), the Journey research pairs and the
/// three equipment loadouts, plus (W4-f44 ph2) the armor/dye/misc equip tails,
/// the hide flags and the creative powers. Defaults for the sections a
/// shallower port-only depth (or an older release gate) never reaches.
struct PlayerTail {
    play_time_ticks: i64,
    hair_dye: u8,
    team: u8,
    extra_accessory: bool,
    unlocked_biome_torches: bool,
    using_biome_torches: bool,
    ate_artisan_bread: bool,
    used_upgrades: [bool; 6],
    downed_dd2_any_difficulty: bool,
    tax_money: i32,
    deaths_pve: i32,
    deaths_pvp: i32,
    hb_locked: bool,
    last_saved_binary: i64,
    buffs: Vec<(i32, i32)>,
    spawn_points: Vec<(i32, i32, i32, String)>,
    current_loadout: i32,
    loadouts: [LoadoutData; 3],
    void_vault_info: u8,
    bank: [(i32, i32, u8); 40],
    bank2: [(i32, i32, u8); 40],
    bank3: [(i32, i32, u8); 40],
    bank4: [(i32, i32, u8, bool); 40],
    research: Vec<(String, i32)>,
    armor: [(i32, u8, bool); 20],
    dye: [(i32, u8, bool); 10],
    misc: [(i32, u8, i32, u8); 5],
    hide_visible_accessory: [bool; 10],
    hide_misc: u8,
    hide_info: [bool; 13],
    powers: CreativePowersSave,
    angler_quests_finished: i32,
    dpad_bindings: [i32; 4],
    builder_acc_status: [i32; 12],
    bartender_quest_log: i32,
    dead: bool,
    respawn_timer: i32,
    golfer_score: i32,
    temp_slots: [Option<(i32, i32, u8)>; 4],
    super_cart: u8,
    voice_variant: u8,
    voice_pitch_offset: f32,
    refunds: Vec<(i32, i32, u8)>,
    dialogues: Vec<String>,
}

impl Default for PlayerTail {
    /// The fresh defaults тАФ a manual impl because `bank4` is a 40-element
    /// array and std's derived array `Default` stops at 32
    /// (`core::array::array_impl_default!{32, ...}`).
    fn default() -> Self {
        PlayerTail {
            play_time_ticks: 0,
            hair_dye: 0,
            team: 0,
            extra_accessory: false,
            unlocked_biome_torches: false,
            using_biome_torches: false,
            ate_artisan_bread: false,
            used_upgrades: [false; 6],
            downed_dd2_any_difficulty: false,
            tax_money: 0,
            deaths_pve: 0,
            deaths_pvp: 0,
            hb_locked: false,
            last_saved_binary: 0,
            buffs: Vec::new(),
            spawn_points: Vec::new(),
            current_loadout: 0,
            loadouts: Default::default(),
            void_vault_info: 0,
            bank: [(0, 0, 0); 40],
            bank2: [(0, 0, 0); 40],
            bank3: [(0, 0, 0); 40],
            bank4: [(0, 0, 0, false); 40],
            research: Vec::new(),
            armor: [(0, 0, false); 20],
            dye: [(0, 0, false); 10],
            misc: [(0, 0, 0, 0); 5],
            hide_visible_accessory: [false; 10],
            hide_misc: 0,
            hide_info: [false; 13],
            powers: CreativePowersSave::default(),
            angler_quests_finished: 0,
            dpad_bindings: [-1; 4], // the Dpad4 ctor (`Player.cs:602-606`)
            // The ctor's `builderAccStatus[0] = 1` (`Player.cs:56819`).
            builder_acc_status: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            bartender_quest_log: 0,
            dead: false,
            respawn_timer: 0,
            golfer_score: 0,
            temp_slots: [None; 4],
            // `enabledSuperCart = true` (`Player.cs:2038`) тЖТ 0b10 = 2.
            super_cart: 2,
            voice_variant: 1, // the ctor (`Player.cs:56772`)
            voice_pitch_offset: 0.0,
            refunds: Vec::new(),
            dialogues: Vec::new(),
        }
    }
}

/// The shared tail of both walk depths: the `LoadPlayer_LastMinuteFixes`
/// skinVariant clamp (`Player.cs:56555`), `FixLoadedData` (`:56586`, body
/// `:56505-56542`) and the `PlayerFile` assembly.
#[allow(clippy::too_many_arguments)]
fn finish_player_file(
    name: String,
    difficulty: u8,
    skin_variant: u8,
    hair: i32,
    life: i32,
    life_max: i32,
    mana: i32,
    mana_max: i32,
    unlocks: [bool; 5],
    colors: [[u8; 3]; 7],
    inventory: [(i32, i32, u8); 58],
    inv_favorites: u64,
    used_aegis_fruit: bool,
    is_favorite: bool,
    revision: u32,
    mut tail: PlayerTail,
) -> PlayerFile {
    let skin_variant = (skin_variant as i32).clamp(0, PLAYER_VARIANT_COUNT - 1) as u8;
    // `LoadPlayer_LastMinuteFixes` (`:56558`): voiceVariant clamps to 1..4.
    let voice_variant = (tail.voice_variant as i32).clamp(1, 4) as u8;
    // `newPlayer.FixLoadedData()` (`Player.cs:56586`, body `:56505-56522`) runs
    // LAST in `LoadPlayer_LastMinuteFixes`: `FixLoadedData_Items`
    // (`:56544-56553`) runs `Item.FixAgainstExploit` (`Item.cs:41680-41695`)
    // over armour/dye/inventory/misc/banks/temp slots, then the
    // duplicate-accessory arms (`:56517`, body `:56524-56542`; the loadout copy
    // is `EquipmentLoadout.cs:104`). The item registry lives in this crate, so
    // the card tuples are the seam for both halves (a15-plr06-4).
    // c12977 — snapshot the pre-FixLoadedData rows: `LoadPlayer_LastMinuteFixes`
    // runs its `GetEffectiveArmor(3..10)` bonus loop BEFORE `FixLoadedData`
    // (`Player.cs:56559-56586`), so the grants must see the raw armor/loadouts.
    let pre_fix_armor = tail.armor;
    let pre_fix_loadouts = tail.loadouts.clone();
    let mut inventory = inventory;
    let mut inv_favorites = inv_favorites;
    fix_loaded_data(&mut inventory, &mut inv_favorites, &mut tail);
    // CreativePowerManager.LoadToPlayer (`CreativePowerManager.cs:211-214`):
    // a non-Journey character (difficulty != 3) has the loaded powers RESET
    // after the walk тАФ Godmode false / FarPlacement true / SpawnRate 0.5
    // (`ResetDataForNewPlayer`, `CreativePowers.cs:714-717`/`:754-757`/
    // `:1746-1749` -> the ctor defaults). Only Journey keeps the loaded state.
    let powers = if difficulty != 3 { CreativePowersSave::default() } else { tail.powers };
    PlayerFile {
        name,
        difficulty,
        play_time_ticks: tail.play_time_ticks,
        hair_dye: tail.hair_dye,
        team: tail.team,
        extra_accessory: tail.extra_accessory,
        unlocked_biome_torches: tail.unlocked_biome_torches,
        using_biome_torches: tail.using_biome_torches,
        ate_artisan_bread: tail.ate_artisan_bread,
        used_upgrades: tail.used_upgrades,
        downed_dd2_any_difficulty: tail.downed_dd2_any_difficulty,
        tax_money: tail.tax_money,
        deaths_pve: tail.deaths_pve,
        deaths_pvp: tail.deaths_pvp,
        hb_locked: tail.hb_locked,
        last_saved_binary: tail.last_saved_binary,
        buffs: tail.buffs,
        spawn_points: tail.spawn_points,
        skin_variant,
        hair,
        life,
        life_max,
        mana,
        mana_max,
        used_aegis_crystal: unlocks[0],
        used_arcane_crystal: unlocks[1],
        used_galaxy_pearl: unlocks[2],
        used_gummy_worm: unlocks[3],
        used_ambrosia: unlocks[4],
        hair_color: colors[0],
        skin_color: colors[1],
        eye_color: colors[2],
        shirt_color: colors[3],
        undershirt_color: colors[4],
        pants_color: colors[5],
        shoe_color: colors[6],
        inventory,
        inv_favorites,
        used_aegis_fruit,
        is_favorite,
        revision,
        current_loadout: tail.current_loadout,
        loadouts: tail.loadouts,
        void_vault_info: tail.void_vault_info,
        bank: tail.bank,
        bank2: tail.bank2,
        bank3: tail.bank3,
        bank4: tail.bank4,
        research: tail.research,
        armor: tail.armor,
        pre_fix_armor,
        pre_fix_loadouts,
        dye: tail.dye,
        misc: tail.misc,
        hide_visible_accessory: tail.hide_visible_accessory,
        hide_misc: tail.hide_misc,
        hide_info: tail.hide_info,
        powers,
        angler_quests_finished: tail.angler_quests_finished,
        dpad_bindings: tail.dpad_bindings,
        builder_acc_status: tail.builder_acc_status,
        bartender_quest_log: tail.bartender_quest_log,
        dead: tail.dead,
        respawn_timer: tail.respawn_timer,
        golfer_score: tail.golfer_score,
        temp_slots: tail.temp_slots,
        super_cart: tail.super_cart,
        voice_variant,
        voice_pitch_offset: tail.voice_pitch_offset,
        refunds: tail.refunds,
        dialogues: tail.dialogues,
    }
}

/// `Player.FixLoadedData` (`Player.cs:56505-56522`): `FixLoadedData_Items`
/// (`:56544-56553`) runs `Item.FixAgainstExploit` (`Item.cs:41680-41695`) over
/// armor/dye/inventory/misc/banks/bank4/temp slots + the loadouts, then
/// `FixLoadedData_EliminiateDuplicateAccessories` (`:56524-56542`) over armor
/// and each loadout's armor. Shared by the full walk ([`finish_player_file`])
/// and the legacy 279 subset shim ([`read_legacy_port_subset`], c13917-c13919).
/// `TurnToAir` on a banned inventory slot also clears `favorited`
/// (`SetDefaults(0)`, `Item.cs:41237`), hence the `inv_favorites` mask.
fn fix_loaded_data(
    inventory: &mut [(i32, i32, u8); 58],
    inv_favorites: &mut u64,
    tail: &mut PlayerTail,
) {
    for (i, slot) in inventory.iter_mut().enumerate() {
        if slot.0 > 0 && crate::chest::banned_in_inventory(slot.0 as u16) {
            *inv_favorites &= !(1u64 << i);
        }
        fix_against_exploit_triple(slot);
    }
    for slot in tail.armor.iter_mut() {
        fix_against_exploit_pair(slot);
    }
    for slot in tail.dye.iter_mut() {
        fix_against_exploit_pair(slot);
    }
    for slot in tail.misc.iter_mut() {
        fix_against_exploit_misc(slot);
    }
    for slot in tail
        .bank
        .iter_mut()
        .chain(tail.bank2.iter_mut())
        .chain(tail.bank3.iter_mut())
    {
        fix_against_exploit_triple(slot);
    }
    for slot in tail.bank4.iter_mut() {
        fix_against_exploit_quad(slot);
    }
    for slot in tail.temp_slots.iter_mut().flatten() {
        fix_against_exploit_triple(slot);
    }
    for loadout in tail.loadouts.iter_mut() {
        for slot in loadout.armor.iter_mut().chain(loadout.dye.iter_mut()) {
            fix_against_exploit_quad(slot);
        }
    }
    // `Item.IsAir` (`Item.cs:379-389`): `type > 0 ? stack <= 0 : true`. The
    // armor rows carry no stack (a live id is never air); the loadout rows
    // carry the file's stack (c13913).
    air_duplicate_accessories(&mut tail.armor, |slot| slot.0, |slot| slot.0 <= 0, (0, 0, false));
    for loadout in tail.loadouts.iter_mut() {
        air_duplicate_accessories(
            &mut loadout.armor,
            |slot| slot.0,
            |slot| slot.0 <= 0 || slot.1 <= 0,
            (0, 0, 0, false),
        );
    }
}

/// `Player.FixLoadedData_EliminiateDuplicateAccessories` (`Player.cs:56524-56542`,
/// called from `FixLoadedData` `:56517` and from `EquipmentLoadout.FixLoadedData`
/// `EquipmentLoadout.cs:94-105`): walking the accessory slots `3..10`, every LATER
/// slot whose `type` repeats an earlier accessory's is aired. `Item.TurnToAir()`
/// (`Item.cs:42076-42082`) goes through `SetDefaults(0)`, which zeroes type, stack
/// (`if (type == 0) stack = 0;`, `:40875-40878`), prefix and `favorited`
/// (`:41237`) тАФ hence the `air` tuple. The rest of `FixLoadedData`
/// (`FixLoadedData_Items` -> `Item.FixAgainstExploit`, `:56544-56553`) runs
/// in `finish_player_file` beside this ([`fix_against_exploit_triple`]).
fn air_duplicate_accessories<T: Copy>(
    slots: &mut [T; 20],
    slot_type: impl Fn(&T) -> i32,
    is_air: impl Fn(&T) -> bool,
    air: T,
) {
    for i in 3..10 {
        if is_air(&slots[i]) {
            continue; // `item.IsAir` (`:56529-56532`): `type > 0 ? stack <= 0 : true`
        }
        let held = slot_type(&slots[i]);
        for j in i + 1..10 {
            if slot_type(&slots[j]) == held {
                slots[j] = air; // `item2.TurnToAir();` (`:56536-56539`)
            }
        }
    }
}

/// `Item.FixAgainstExploit` (`Item.cs:41680-41695`) on an inventory/bank/
/// temp-slot card triple: a banned-in-inventory kind airs the slot (the early
/// `TurnToAir` return), an over-`maxStack` stack clamps and an unrollable
/// prefix resets (`ResetPrefix`, `:42128-42135`). `air_checked_triple` has
/// already normalised the id; an air slot (kind 0) still runs the stack clamp
/// against `Item.CommonMaxStack` 9999 (`SetDefaults(0)` keeps `maxStack =
/// CommonMaxStack`, `Item.cs:41207`; C# has no early return for type 0, c1455).
fn fix_against_exploit_triple(slot: &mut (i32, i32, u8)) {
    let (id, stack, prefix) = *slot;
    if id <= 0 {
        *slot = (0, stack.min(COMMON_MAX_STACK), 0);
        return;
    }
    let kind = id as u16;
    if crate::chest::banned_in_inventory(kind) {
        *slot = (0, 0, 0); // `TurnToAir()` + `return`
        return;
    }
    let cap = crate::registry::max_stack(kind) as i32;
    *slot = (id, stack.min(cap), fixed_prefix(kind, prefix));
}

/// The equip-pair (armour/dye) flavour of [`fix_against_exploit_triple`]: the
/// card carries no stack, so only the banned-kind and prefix arms apply.
fn fix_against_exploit_pair(slot: &mut (i32, u8, bool)) {
    let (id, prefix, favorited) = *slot;
    if id <= 0 {
        return;
    }
    let kind = id as u16;
    if crate::chest::banned_in_inventory(kind) {
        *slot = (0, 0, false); // `TurnToAir()` + `return`
        return;
    }
    *slot = (id, fixed_prefix(kind, prefix), favorited);
}

/// The misc pair (`FixLoadedData_Items(miscEquips)` then `(miscDyes)`,
/// `Player.cs:56510-56511`): the equip half and the dye half each run the
/// same `Item.FixAgainstExploit`.
fn fix_against_exploit_misc(slot: &mut (i32, u8, i32, u8)) {
    let (mut id, mut prefix, mut dye, mut dye_prefix) = *slot;
    if id > 0 {
        if crate::chest::banned_in_inventory(id as u16) {
            id = 0;
            prefix = 0;
        } else {
            prefix = fixed_prefix(id as u16, prefix);
        }
    }
    if dye > 0 {
        if crate::chest::banned_in_inventory(dye as u16) {
            dye = 0;
            dye_prefix = 0;
        } else {
            dye_prefix = fixed_prefix(dye as u16, dye_prefix);
        }
    }
    *slot = (id, prefix, dye, dye_prefix);
}

/// The quad flavour (`bank4` + the loadout armour/dye rows):
/// `(type, stack, prefix, favorited)`. The air slot still clamps its stack to
/// `Item.CommonMaxStack` 9999 (`Item.cs:41687-41690`; c1455); the favourited
/// bool is not touched by `FixAgainstExploit` and rides unchanged.
fn fix_against_exploit_quad(slot: &mut (i32, i32, u8, bool)) {
    let (id, stack, prefix, favorited) = *slot;
    if id <= 0 {
        *slot = (0, stack.min(COMMON_MAX_STACK), 0, favorited);
        return;
    }
    let kind = id as u16;
    if crate::chest::banned_in_inventory(kind) {
        *slot = (0, 0, 0, false); // `TurnToAir()` + `return`
        return;
    }
    let cap = crate::registry::max_stack(kind) as i32;
    *slot = (id, stack.min(cap), fixed_prefix(kind, prefix), favorited);
}

/// `Item.CanRollPrefix` (`Item.cs:615-630`) + `ResetPrefix` (`:42128-42135`):
/// a nonzero byte outside the kind's own rollable table resets to 0.
fn fixed_prefix(kind: u16, prefix: u8) -> u8 {
    if prefix == 0 {
        return 0;
    }
    if crate::prefix::rollable_prefixes(kind).is_some_and(|set| set.contains(&u16::from(prefix))) {
        prefix
    } else {
        0
    }
}

/// The port's pre-S1-J-5 **subset** reader (release 279): the same prefix as
/// [`read_player_fields`] but *without* the `hideMisc` byte, stopping right
/// after the 58-slot inventory. Those files were never valid vanilla 279 files
/// (the C# would read `hideMisc` then run off the end), so this is a port-only
/// backward-compat shim, not a C# gate тАФ see `docs/ANALYSIS.md`.
fn read_legacy_port_subset<T: crate::prefix::PrefixRandom + ?Sized>(
    r: &mut Reader,
    revision: u32,
    is_favorite: bool,
    rng: &mut T,
) -> Result<PlayerFile, PlayerFileError> {
    let name = r.cs_string_lossy().ok_or(PlayerFileError::Truncated("name"))?;
    let difficulty = r.u8().ok_or(PlayerFileError::Truncated("difficulty"))?;
    // W4-f44 ph3: the subset's playtime/hairDye ride (it has no team byte).
    let play_time_ticks = r.u64().ok_or(PlayerFileError::Truncated("playtime"))? as i64;
    let mut hair = r.i32().ok_or(PlayerFileError::Truncated("hair"))?;
    if hair >= 228 {
        hair = 0;
    }
    let hair_dye = r.u8().ok_or(PlayerFileError::Truncated("hairDye"))?;
    // The old writer emitted the two hide BitsBytes but no hideMisc.
    // W4-f44 ph2: the ten hide bits ride (same order as the full walk).
    let hide1 = r.u8().ok_or(PlayerFileError::Truncated("hide1"))?;
    let hide2 = r.u8().ok_or(PlayerFileError::Truncated("hide2"))?;
    let mut hide_visible_accessory = [false; 10];
    for (i, slot) in hide_visible_accessory.iter_mut().enumerate() {
        *slot = if i < 8 { hide1 & (1 << i) != 0 } else { hide2 & (1 << (i - 8)) != 0 };
    }
    let mut skin_variant = r.u8().ok_or(PlayerFileError::Truncated("skin"))?;
    // `if (release < 161 && skinVariant == 7) skinVariant = 9` (`:55939-55942`).
    // This shim only ever runs for a file stamped 279, and 279 < 161 is FALSE,
    // so the C# keeps 7 — no remap here (a08-f02-1).
    let life = r.i32().ok_or(PlayerFileError::Truncated("life"))?;
    let mut life_max = r.i32().ok_or(PlayerFileError::Truncated("lifeMax"))?;
    life_max = life_max.min(500);
    let mut mana = r.i32().ok_or(PlayerFileError::Truncated("mana"))?;
    let mut mana_max = r.i32().ok_or(PlayerFileError::Truncated("manaMax"))?;
    mana_max = mana_max.min(200);
    mana = mana.min(400);
    // extraAccessory, biome-torch pair, artisan bread, six unlocks, dd2 тАФ
    // the 11 bools the old subset writer emitted (no 324 dead slot).
    // The verify-sweep rides them (the full walk's order, all gates true
    // at the subset's effective 279 shape).
    let extra_accessory = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
    let unlocked_biome_torches = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
    let using_biome_torches = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
    let ate_artisan_bread = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
    // extraAccessory, biome-torch pair, artisan bread, six unlocks, dd2 —
    // the 11 bools the old subset writer emitted (no 324 dead slot). The
    // bread is the 4th bool above; the six unlocks are the SAME C# fields
    // as the full walk, so read them once and mirror them onto the two
    // struct views (the old code read the whole block a second time, which
    // consumed 12 extra bytes and truncated every legacy file).
    let mut used_upgrades = [false; 6];
    for slot in used_upgrades.iter_mut() {
        *slot = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
    }
    let unlocks = [
        used_upgrades[0], // usedAegisCrystal
        used_upgrades[2], // usedArcaneCrystal
        used_upgrades[3], // usedGalaxyPearl
        used_upgrades[4], // usedGummyWorm
        used_upgrades[5], // usedAmbrosia
    ];
    let downed_dd2_any_difficulty = r.boolean().ok_or(PlayerFileError::Truncated("unlock"))?;
    let tax_money = r.i32().ok_or(PlayerFileError::Truncated("tax"))?;
    let deaths_pve = r.i32().ok_or(PlayerFileError::Truncated("pve"))?;
    let deaths_pvp = r.i32().ok_or(PlayerFileError::Truncated("pvp"))?;
    let mut colors = [[0u8; 3]; 7];
    for color in colors.iter_mut() {
        for b in color.iter_mut() {
            *b = r.u8().ok_or(PlayerFileError::Truncated("color"))?;
        }
    }
    // The subset's armour/dye pairs (no favourited bool at 279) тАФ W4-f44
    // ph2 captures them with the same air policy as the full walk.
    let mut armor = [(0i32, 0u8, false); 20];
    for slot in armor.iter_mut() {
        let id = r.i32().ok_or(PlayerFileError::Truncated("armor"))?;
        let prefix = r.u8().ok_or(PlayerFileError::Truncated("armorPrefix"))?;
        let (id, prefix) = air_checked_pair(id, prefix, rng);
        *slot = (id, prefix, false);
    }
    let mut dye = [(0i32, 0u8, false); 10];
    for slot in dye.iter_mut() {
        let id = r.i32().ok_or(PlayerFileError::Truncated("dye"))?;
        let prefix = r.u8().ok_or(PlayerFileError::Truncated("dyePrefix"))?;
        let (id, prefix) = air_checked_pair(id, prefix, rng);
        *slot = (id, prefix, false);
    }
    let mut inventory = [(0i32, 0i32, 0u8); 58];
    let mut inv_favorites: u64 = 0;
    for (i, slot) in inventory.iter_mut().enumerate() {
        let id = r.i32().ok_or(PlayerFileError::Truncated("invId"))?;
        if id >= ITEM_ID_COUNT {
            r.i32().ok_or(PlayerFileError::Truncated("invSkip"))?;
            r.u8().ok_or(PlayerFileError::Truncated("invSkipPrefix"))?;
            r.boolean().ok_or(PlayerFileError::Truncated("invSkipFav"))?;
            continue;
        }
        let stack = r.i32().ok_or(PlayerFileError::Truncated("invStack"))?;
        let prefix = r.u8().ok_or(PlayerFileError::Truncated("invPrefix"))?;
        if r.boolean().ok_or(PlayerFileError::Truncated("invFav"))? {
            inv_favorites |= 1 << i;
        }
        *slot = air_checked_triple(id, stack, prefix, rng);
    }
    // `LoadPlayer_LastMinuteFixes` -> `FixLoadedData` (`Player.cs:56586`,
    // body `:56505-56522`) runs for EVERY loaded character, so this port-only
    // 279 subset goes through the same FixAgainstExploit + duplicate-accessory
    // pass as the full walk (c13917-c13919).
    let mut tail = PlayerTail {
        armor,
        dye,
        ..PlayerTail::default()
    };
    let pre_fix_armor = tail.armor;
    let pre_fix_loadouts = tail.loadouts.clone();
    let mut inv_favorites = inv_favorites;
    let mut inventory = inventory;
    fix_loaded_data(&mut inventory, &mut inv_favorites, &mut tail);
    let skin_variant = (skin_variant as i32).clamp(0, PLAYER_VARIANT_COUNT - 1) as u8;
    Ok(PlayerFile {
        name,
        difficulty,
        play_time_ticks,
        hair_dye,
        team: 0, // the subset shape has no team byte
        extra_accessory,
        unlocked_biome_torches,
        using_biome_torches,
        ate_artisan_bread,
        used_upgrades,
        downed_dd2_any_difficulty,
        tax_money,
        deaths_pve,
        deaths_pvp,
        hb_locked: false, // the subset files end after the inventory
        last_saved_binary: 0,
        buffs: Vec::new(), // the subset files end after the inventory
        spawn_points: Vec::new(),
        skin_variant,
        hair,
        life,
        life_max,
        mana,
        mana_max,
        used_aegis_crystal: unlocks[0],
        used_arcane_crystal: unlocks[1],
        used_galaxy_pearl: unlocks[2],
        used_gummy_worm: unlocks[3],
        used_ambrosia: unlocks[4],
        hair_color: colors[0],
        skin_color: colors[1],
        eye_color: colors[2],
        shirt_color: colors[3],
        undershirt_color: colors[4],
        pants_color: colors[5],
        shoe_color: colors[6],
        inventory,
        inv_favorites,
        // `Player.usedAegisFruit` is ONE C# field (`:55980` read, `:54782`
        // write); the block above read it into `used_upgrades[1]`, so the
        // shim's second view takes the same bool (a08-f02-2).
        used_aegis_fruit: used_upgrades[1],
        is_favorite,
        revision,
        // The subset files end after the inventory тАФ the per-player tail was
        // never written; the fresh defaults stand in (the back-compat gate).
        current_loadout: 0,
        loadouts: Default::default(),
        void_vault_info: 0,
        bank: [(0, 0, 0); 40],
        bank2: [(0, 0, 0); 40],
        bank3: [(0, 0, 0); 40],
        bank4: [(0, 0, 0, false); 40],
        research: Vec::new(),
        // W4-f44 ph2: the subset carries armour/dye + the hide BitsBytes;
        // everything past the inventory is fresh defaults.
        armor: tail.armor,
        pre_fix_armor,
        pre_fix_loadouts,
        dye: tail.dye,
        misc: tail.misc,
        hide_visible_accessory,
        hide_misc: 0,
        hide_info: [false; 13],
        powers: CreativePowersSave::default(),
        angler_quests_finished: 0,
        dpad_bindings: [-1; 4],
        // The subset never wrote the builder array; the ctor default
        // stands, EXCEPT slot 11 which the :55242-equivalent bool's SETTER
        // owns (`Player.cs:3947-3950`, the full walk's fix rides here too).
        builder_acc_status: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, i32::from(!using_biome_torches)],
        bartender_quest_log: 0,
        dead: false,
        respawn_timer: 0,
        golfer_score: 0,
        temp_slots: [None; 4],
        super_cart: 2,
        // `release < 280` derives the voice from `Male` (`:56457-56461`):
        // `Male` = `PlayerVariantID.Sets.Male[skinVariant]` = {0,1,2,3,8,10}
        // (`ID/PlayerVariantID.cs:9`); `skin_variant` is already clamped below
        // (a15-plr06-3). The subset's 279 stamp is < 280.
        voice_variant: if matches!(skin_variant, 0 | 1 | 2 | 3 | 8 | 10) { 1 } else { 2 },
        voice_pitch_offset: 0.0,
        refunds: Vec::new(),
        dialogues: Vec::new(),
    })
}

/// The created character's inventory: the vanilla ctor's starter items are
/// the copper shortsword/axe/pickaxe in slots 0-2 (`Player.cs:54356-54360`).
/// The writer serializes whatever the caller passes.
#[derive(Clone)]
pub struct PlayerFileWrite {
    pub name: String,
    pub difficulty: u8,
    /// `PlayerFileData.Metadata.Revision` (`Player.cs:54739` +
    /// `FileMetadata.Write` / `:29-33`). The C# writer does NOT increment on a
    /// normal save (`Write`, not `IncrementAndWrite`), so the read file's
    /// value is carried back verbatim (D3-6). A fresh character starts at 0.
    pub revision: u32,
    /// `PlayerFileData.Metadata.IsFavorite` (`FileMetadata.cs:26`): the dead
    /// `.plr` bit the C# `Write` still preserves. The live star is the central
    /// `favorites.json` store; carrying the header bit round-trips foreign
    /// files (D3-6).
    pub is_favorite: bool,
    /// `PlayerFileData.GetPlayTime().Ticks` (`:54754`) тАФ the play time the
    /// caller carries (0 = a fresh character, `TimeSpan.Zero`).
    pub play_time_ticks: i64,
    /// `Player.hairDye` (`:54756`), default 0 = no dye.
    pub hair_dye: u8,
    /// `(byte)Player.team` (`:54757`), default 0 = no team.
    pub team: u8,
    /// `Player.extraAccessory` (`:54776`), default false (ctor `:56076`).
    pub extra_accessory: bool,
    /// `Player.unlockedBiomeTorches` (`:54777`), default false.
    pub unlocked_biome_torches: bool,
    /// The raw `:54778` byte. The writer IGNORES it тАФ the C# writes the
    /// `UsingBiomeTorches` GETTER (`unlocked && builderAccStatus[11] == 0`,
    /// `Player.cs:3939-3945`); drive the toggle through
    /// `builder_acc_status[11]` (0 = using, 1 = disabled). Kept for the
    /// f33-lane fold's field-shape parity; a reader's file-verbatim carry.
    pub using_biome_torches: bool,
    /// `Player.ateArtisanBread` (`:54779`), default false (ctor `:56077`).
    pub ate_artisan_bread: bool,
    /// The six one-use upgrade flags (`:54781-54786`, ctor `:56078-56083`),
    /// in file order: AegisCrystal, AegisFruit, ArcaneCrystal, GalaxyPearl,
    /// GummyWorm, Ambrosia. Default all false.
    pub used_upgrades: [bool; 6],
    /// `Player.downedDD2EventAnyDifficulty` (`:54787`), default false.
    pub downed_dd2_any_difficulty: bool,
    /// `Player.taxMoney` (`:54788`), default 0.
    pub tax_money: i32,
    /// `Player.numberOfDeathsPVE` / `numberOfDeathsPVP` (`:54789-54790`),
    /// default 0.
    pub deaths_pve: i32,
    pub deaths_pvp: i32,
    /// `Player.hbLocked` (`:54889`), default false (`Player.cs:1436`).
    pub hb_locked: bool,
    pub skin_variant: u8,
    pub hair: i32,
    pub life: i32,
    pub life_max: i32,
    pub mana: i32,
    pub mana_max: i32,
    /// `Player.usedAegisCrystal` (`Player.cs:852`) — written at `:54781`
    /// (W4-g90 lane 7). A fresh character carries false (ctor `:56078`).
    pub used_aegis_crystal: bool,
    /// `Player.usedArcaneCrystal` (`:856`) — written at `:54783` (W4-g90
    /// lane 7; ctor `:56080`).
    pub used_arcane_crystal: bool,
    /// `Player.usedGalaxyPearl` (`:858`) — written at `:54784` (W4-g90
    /// lane 7; ctor `:56081`).
    pub used_galaxy_pearl: bool,
    /// `Player.usedGummyWorm` (`:860`) — written at `:54785` (W4-g90
    /// lane 7; ctor `:56082`).
    pub used_gummy_worm: bool,
    /// `Player.usedAmbrosia` (`:862`) — written at `:54786` (W4-g90
    /// lane 7; ctor `:56083`).
    pub used_ambrosia: bool,
    pub hair_color: [u8; 3],
    pub skin_color: [u8; 3],
    pub eye_color: [u8; 3],
    pub shirt_color: [u8; 3],
    pub undershirt_color: [u8; 3],
    pub pants_color: [u8; 3],
    pub shoe_color: [u8; 3],
    pub inventory: [(i32, i32, u8); 58],
    /// `Item.favorited`'s per-inventory-slot bits тАФ bit `i` is slot `i`'s
    /// (`Player.cs:54820-54824`). The App's `favorite_slots` flatten to it.
    pub inv_favorites: u64,
    /// `Player.usedAegisFruit` (`Player.cs:854`, save `:54782`, read `:55256`)
    /// — W4-g89. The 5338 permanent +4 defense unlock persists through the
    /// vanilla `Serialize` slot (previously hardcoded `false`).
    pub used_aegis_fruit: bool,
    /// `DateTime.UtcNow.ToBinary()` at save time (`Player.cs:55632`) — the
    /// one wall-clock field in `Serialize`. The port does not track a clock,
    /// so the caller stamps it (0 = the port's historical "unknown" stamp);
    /// the golden-fixture test pins the harness's `FixtureClock` value
    /// (2026-11-18T00:00:00Z, kind Utc тЖТ kind bits 01, no offset).
    pub last_saved_binary: i64,
    /// `Player.CurrentLoadoutIndex` (`:54919`) — written RAW (`Player.cs:55643`
    /// has no clamp); the 0..2 clamp is read-side only (`:56447`).
    pub current_loadout: i32,
    /// `Player.Loadouts[3]` (`:54920-54923`, `EquipmentLoadout.Serialize`,
    /// `EquipmentLoadout.cs:31-45`).
    pub loadouts: [LoadoutData; 3],
    /// `Player.voidVaultInfo` (`:54863`) тАФ bit 0 the vault-enabled flag.
    pub void_vault_info: u8,
    /// `Player.buffType`/`buffTime`'s live pairs (`:54864-54876`) тАФ the write
    /// pads to maxBuffs = 44 with (0, 0) and zeroes the `Main.buffNoSave`
    /// types; a fresh player has none.
    pub buffs: Vec<(i32, i32)>,
    /// `Player.spX/spY/spI/spN`'s bed spawn points (`:54877-54888`) тАФ the
    /// write emits up to 200 records then the -1 sentinel; a fresh player's
    /// spN[200] is all null, so only the sentinel is written.
    pub spawn_points: Vec<(i32, i32, i32, String)>,
    /// `Player.bank`'s 40 slots (`:54838-54843`) тАФ the piggy bank.
    pub bank: [(i32, i32, u8); 40],
    /// `Player.bank2`'s 40 slots (`:54844-54849`) тАФ the safe.
    pub bank2: [(i32, i32, u8); 40],
    /// `Player.bank3`'s 40 slots (`:54850-54855`) тАФ the defender's forge.
    pub bank3: [(i32, i32, u8); 40],
    /// `Player.bank4`'s 40 slots (`:54856-54862`).
    pub bank4: [(i32, i32, u8, bool); 40],
    /// The Journey research pairs (`:54911` -> `ItemsSacrificedUnlocksTracker
    /// .Save`, `ItemsSacrificedUnlocksTracker.cs:157-169`).
    pub research: Vec<(String, i32)>,
    /// `Player.armor[20]` as `(type, prefix, favorited)` (`:54812-54817`) тАФ
    /// no stack; the favourited bool is unconditional at 326.
    pub armor: [(i32, u8, bool); 20],
    /// `Player.dye[10]`, the same shape (`:54818-54823`).
    pub dye: [(i32, u8, bool); 10],
    /// `Player.miscEquips[5]` + `Player.miscDyes[5]` interleaved per slot тАФ
    /// `(equip type, equip prefix, dye type, dye prefix)` (`:54831-54837`).
    pub misc: [(i32, u8, i32, u8); 5],
    /// `Player.hideVisibleAccessory[10]` тАФ the two BitsBytes (`:54758-54769`).
    pub hide_visible_accessory: [bool; 10],
    /// `Player.hideMisc` BitsByte (`:54770`).
    pub hide_misc: u8,
    /// `Player.hideInfo[13]` (`:54890-54893`).
    pub hide_info: [bool; 13],
    /// The Journey per-player creative powers (`:54913` ->
    /// `CreativePowerManager.SaveToPlayer`, `CreativePowerManager.cs:183-195`).
    /// Defaults to [`CreativePowersSave::written_fresh`] — the fresh
    /// non-Journey live state (FarPlacementRangePower `_defaultToggleState`
    /// true -> `Reset()` -> Save true; `CreativePowers.cs:740`, `:131-137`;
    /// `CreativePowerManager.cs:239-249`).
    pub powers: CreativePowersSave,
    /// `Player.anglerQuestsFinished` (`:54894`), default 0.
    pub angler_quests_finished: i32,
    /// `Player.DpadRadial.Bindings[4]` (`:54895-54898`), default all -1.
    pub dpad_bindings: [i32; 4],
    /// `Player.builderAccStatus[12]` (`:54899-54902`), default `[1, 0..]`.
    pub builder_acc_status: [i32; 12],
    /// `Player.bartenderQuestLog` (`:54903`), default 0.
    pub bartender_quest_log: i32,
    /// `Player.dead` (`:54904`) тАФ the respawnTimer is written only when dead.
    pub dead: bool,
    /// `Player.respawnTimer` (`:54905-54908`, written verbatim when dead).
    pub respawn_timer: i32,
    /// `Player.golferScoreAccumulated` (`:54910`), default 0.
    pub golfer_score: i32,
    /// `(byte)Player.voiceVariant` (`:54924`), default 1 (the ctor `:56772`).
    pub voice_variant: u8,
    /// `Player.voicePitchOffset` (`:54925`), default 0f.
    pub voice_pitch_offset: f32,
    /// `Player._temporaryItemSlots[4]` (`:54912` ->
    /// `SaveTemporaryItemSlotContents:54935-54959`): `Some(triple)` writes
    /// the slot's bit + payload, `None` = air. A fresh save is all-`None`.
    pub temp_slots: [Option<(i32, i32, u8)>; 4],
    /// The super-cart BitsByte (`:54914-54918`): bit 0 unlockedSuperCart,
    /// bit 1 enabledSuperCart тАФ a fresh save is 2 (enabled true, `:2038`).
    pub super_cart: u8,
    /// `CraftingRequests.SavePossibleRefunds` (`:54926` ->
    /// `CraftingRequests.cs:353-362`): the consumed-item triples over the
    /// pending crafts. A fresh queue is empty тЖТ count 0, no payloads.
    pub refunds: Vec<(i32, i32, u8)>,
    /// `Player.oneTimeDialoguesSeen` (`:54927-54932`): count + the strings.
    /// A fresh HashSet is empty тЖТ count 0. The write dedupes like the set;
    /// the C# order is `new List<string>(HashSet)`'s enumeration order.
    pub dialogues: Vec<String>,
}

impl Default for PlayerFileWrite {
    /// The fresh-vanilla defaults for every field тАФ the same values the
    /// pre-model writer hardcoded (the module-level default-value policy).
    fn default() -> Self {
        PlayerFileWrite {
            name: String::new(),
            difficulty: 0,
            revision: 0,
            is_favorite: false,
            play_time_ticks: 0,
            hair_dye: 0,
            team: 0,
            extra_accessory: false,
            unlocked_biome_torches: false,
            using_biome_torches: false,
            ate_artisan_bread: false,
            used_aegis_fruit: false,
            used_gummy_worm: false,
            used_ambrosia: false,
            used_aegis_crystal: false,
            used_arcane_crystal: false,
            used_galaxy_pearl: false,
            used_upgrades: [false; 6],
            downed_dd2_any_difficulty: false,
            tax_money: 0,
            deaths_pve: 0,
            deaths_pvp: 0,
            hb_locked: false,
            buffs: Vec::new(),
            spawn_points: Vec::new(),
            skin_variant: 0,
            hair: 0,
            life: 100,
            life_max: 100,
            // `Player.statMana` has no initializer (`Player.cs:1914` -> 0); the
            // ctor sets only `statManaMax = 20` (`:56802`), and only the Journey
            // creation branch sets `statMana = statManaMax = 20`
            // (`UICharacterCreation.cs:1740-1744`; c13921).
            mana: 0,
            mana_max: 20,
            hair_color: [215, 90, 55], // `Player.cs:2538-2550` (a08-f03-2)
            skin_color: [255, 125, 90],
            eye_color: [105, 90, 75],
            shirt_color: [175, 165, 140],
            undershirt_color: [160, 180, 215],
            pants_color: [255, 230, 175],
            shoe_color: [160, 105, 60],
            inventory: [(0, 0, 0); 58],
            inv_favorites: 0,
            last_saved_binary: 0,
            current_loadout: 0,
            loadouts: Default::default(),
            void_vault_info: 0,
            bank: [(0, 0, 0); 40],
            bank2: [(0, 0, 0); 40],
            bank3: [(0, 0, 0); 40],
            bank4: [(0, 0, 0, false); 40],
            research: Vec::new(),
            armor: [(0, 0, false); 20],
            dye: [(0, 0, false); 10],
            misc: [(0, 0, 0, 0); 5],
            hide_visible_accessory: [false; 10],
            hide_misc: 0,
            hide_info: [false; 13],
            powers: CreativePowersSave::written_fresh(),
            angler_quests_finished: 0,
            dpad_bindings: [-1; 4],
            builder_acc_status: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            bartender_quest_log: 0,
            dead: false,
            respawn_timer: 0,
            golfer_score: 0,
            temp_slots: [None; 4],
            super_cart: 2,
            voice_variant: 1, // the ctor (`Player.cs:56772`)
            voice_pitch_offset: 0.0,
            refunds: Vec::new(),
            dialogues: Vec::new(),
        }
    }
}

/// The read `.plr` into the write model: every field the `Deserialize` walk
/// captured rides into [`PlayerFileWrite`] verbatim, so re-serialising the
/// loaded character is the C# `SavePlayer` of the live `Player`. The save path
/// stamps its own `last_saved_binary` (`Serialize:55632`).
impl From<PlayerFile> for PlayerFileWrite {
    fn from(f: PlayerFile) -> Self {
        PlayerFileWrite {
            name: f.name,
            difficulty: f.difficulty,
            revision: f.revision,
            is_favorite: f.is_favorite,
            play_time_ticks: f.play_time_ticks,
            hair_dye: f.hair_dye,
            team: f.team,
            extra_accessory: f.extra_accessory,
            unlocked_biome_torches: f.unlocked_biome_torches,
            using_biome_torches: f.using_biome_torches,
            ate_artisan_bread: f.ate_artisan_bread,
            used_upgrades: f.used_upgrades,
            downed_dd2_any_difficulty: f.downed_dd2_any_difficulty,
            tax_money: f.tax_money,
            deaths_pve: f.deaths_pve,
            deaths_pvp: f.deaths_pvp,
            hb_locked: f.hb_locked,
            skin_variant: f.skin_variant,
            hair: f.hair,
            life: f.life,
            life_max: f.life_max,
            mana: f.mana,
            mana_max: f.mana_max,
            used_aegis_crystal: f.used_aegis_crystal,
            used_arcane_crystal: f.used_arcane_crystal,
            used_galaxy_pearl: f.used_galaxy_pearl,
            used_gummy_worm: f.used_gummy_worm,
            used_ambrosia: f.used_ambrosia,
            hair_color: f.hair_color,
            skin_color: f.skin_color,
            eye_color: f.eye_color,
            shirt_color: f.shirt_color,
            undershirt_color: f.undershirt_color,
            pants_color: f.pants_color,
            shoe_color: f.shoe_color,
            inventory: f.inventory,
            inv_favorites: f.inv_favorites,
            used_aegis_fruit: f.used_aegis_fruit,
            last_saved_binary: 0,
            current_loadout: f.current_loadout,
            loadouts: f.loadouts,
            void_vault_info: f.void_vault_info,
            buffs: f.buffs,
            spawn_points: f.spawn_points,
            bank: f.bank,
            bank2: f.bank2,
            bank3: f.bank3,
            bank4: f.bank4,
            research: f.research,
            armor: f.armor,
            dye: f.dye,
            misc: f.misc,
            hide_visible_accessory: f.hide_visible_accessory,
            hide_misc: f.hide_misc,
            hide_info: f.hide_info,
            powers: f.powers,
            angler_quests_finished: f.angler_quests_finished,
            dpad_bindings: f.dpad_bindings,
            builder_acc_status: f.builder_acc_status,
            bartender_quest_log: f.bartender_quest_log,
            dead: f.dead,
            respawn_timer: f.respawn_timer,
            golfer_score: f.golfer_score,
            voice_variant: f.voice_variant,
            voice_pitch_offset: f.voice_pitch_offset,
            temp_slots: f.temp_slots,
            super_cart: f.super_cart,
            refunds: f.refunds,
            dialogues: f.dialogues,
        }
    }
}

/// The `SavePlayer` mirror (`Player.cs:55457-55465`): release 329, the
/// `FileMetadata`, then the FULL `Serialize` (`Player.cs:55473-55657`) тАФ
/// S1-J-5 increment 3. Encrypted like `:55396`'s CryptoStream with the
/// default PKCS7 padding flushed by `FlushFinalBlock` (`:55465`).
pub fn write_player_bytes(file: &PlayerFileWrite) -> Vec<u8> {
    cbc_encrypt(&serialize_plaintext(file))
}

/// The unencrypted release-329 prologue (`InternalSavePlayerFile:55461-55462`:
/// the `i32 329` + `FileMetadata`) plus the FULL `Player.Serialize`
/// (`Player.cs:55473-55657`).
///
/// Every field the port does not model is written at its fresh-vanilla default
/// (the `Player` ctor `:56036-56096` + the field initializers), never omitted тАФ
/// see the module-level default-value policy. The single caller-supplied
/// unmodelled value is the save timestamp ([`PlayerFileWrite::last_saved_binary`]).
pub fn serialize_plaintext(file: &PlayerFileWrite) -> Vec<u8> {
    let mut w = Writer::new();
    w.i32(RELEASE); // `InternalSavePlayerFile:55461` writes `binaryWriter.Write(329)`.
                    // `FileMetadata.Write` (`FileMetadata.cs:22-27`).
    w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
    w.u32(file.revision); // D3-6: `Write`, not `IncrementAndWrite` (`Player.cs:54739`)
              // `FileMetadata.Write`'s favourites flags (`FileMetadata.cs:26`): the bit
              // is dead in the vanilla too тАФ `IsFavorite` is only ever set `false`
              // (`FileMetadata.cs:41`) and the live state sits in `favorites.json`
              // (`IO/FavoritesFile.cs:27-36`). The port's live store is the same
              // central `SavePath/favorites.json` ([`favorites_file_path`]), which this
              // writer never opens тАФ so re-saving a character cannot clear its star.
    w.u64(file.is_favorite as u64); // D3-6: the header's favourite bit rides back

    // --- Player.Serialize (`Player.cs:54752-54893`) ------------------------
    w.cs_string(&file.name); // `:54752`
    w.u8(file.difficulty); // `:54753`
    w.u64(file.play_time_ticks as u64); // `:54754` playTime.Ticks (fresh Zero)
    w.i32(file.hair); // `:54755`
    w.u8(file.hair_dye); // `:54756` hairDye (default 0)
    w.u8(file.team); // `:54757` (byte)team (`Player.cs:1430`, default 0 = none)

    // `:54758-54763` hideVisibleAccessory[0..8] BitsByte тАФ the caller's bits
    // (W4-f44 ph2); a fresh player's are all false.
    let mut hide1 = 0u8;
    for (i, hide) in file.hide_visible_accessory[..8].iter().enumerate() {
        hide1 |= u8::from(*hide) << i;
    }
    w.u8(hide1);
    // `:54764-54769` hideVisibleAccessory[8..10] BitsByte.
    let mut hide2 = 0u8;
    for (i, hide) in file.hide_visible_accessory[8..].iter().enumerate() {
        hide2 |= u8::from(*hide) << i;
    }
    w.u8(hide2);
    w.u8(file.hide_misc); // `:54770` hideMisc BitsByte (`Player.cs:1710` = 0 fresh)
    w.u8(file.skin_variant); // `:54771`
    w.i32(file.life); // `:54772`
    w.i32(file.life_max); // `:54773`
    w.i32(file.mana); // `:54774`
    w.i32(file.mana_max); // `:54775`
    // The unlock/seed block (`:54776-54790`) тАФ the verify-sweep rides the
    // caller's values (they used to be hardcoded fresh false/0). The 324
    // dead slot (`:54780`) stays the hardcoded `false` the C# writes.
    w.boolean(file.extra_accessory); // `:54776` (ctor `:56076`)
    w.boolean(file.unlocked_biome_torches); // `:54777`
    // `:54778` writes the UsingBiomeTorches GETTER (`Player.cs:3939-3945`):
    // `unlocked && builderAccStatus[11] == 0` тАФ NOT the raw bool field.
    // A locked character writes false even when slot 11 is 0 (the ctor
    // state); an unlocked+disabled one (slot 11 == 1) writes false too.
    w.boolean(file.unlocked_biome_torches && file.builder_acc_status[11] == 0); // `:54778`
    w.boolean(file.ate_artisan_bread); // `:54779` (ctor `:56077`)
    w.boolean(false); // `:54780` the hardcoded `false` (the dead 324 slot)
    // `:54781-54786` the six one-use flags, in C# order (AegisCrystal,
    // AegisFruit, ArcaneCrystal, GalaxyPearl, GummyWorm, Ambrosia). The
    // struct carries both the array view (`used_upgrades`) and the six
    // individual fields (the W4-g89 / W4-g90-lane-7 merge); they are the
    // SAME six C# bools, so the writer emits each slot exactly once — a set
    // bit in either view wins. Writing both would duplicate 6 bytes and shift
    // every later section (the +24 B layout drift).
    let single = [
        file.used_aegis_crystal,
        file.used_aegis_fruit,
        file.used_arcane_crystal,
        file.used_galaxy_pearl,
        file.used_gummy_worm,
        file.used_ambrosia,
    ];
    for (used, one) in file.used_upgrades.iter().copied().zip(single) {
        w.boolean(used || one); // `:54781-54786` (ctor `:56078-56083`)
    }
    w.boolean(file.downed_dd2_any_difficulty); // `:54787`
    w.i32(file.tax_money); // `:54788` taxMoney
    w.i32(file.deaths_pve); // `:54789` numberOfDeathsPVE
    w.i32(file.deaths_pvp); // `:54790` numberOfDeathsPVP
    for color in [
        file.hair_color, // `:54791-54793`
        file.skin_color, // `:54794-54796`
        file.eye_color, // `:54797-54799`
        file.shirt_color, // `:54800-54802`
        file.undershirt_color, // `:54803-54805`
        file.pants_color, // `:54806-54808`
        file.shoe_color, // `:54809-54811`
    ] {
        for b in color {
            w.u8(b);
        }
    }
    // armor[20]: type, prefix, favorited (`:54812-54817`) тАФ no stack. Fresh
    // armor is all `new Item()` (type 0, prefix 0, favorited false); the
    // favourited bool is unconditional at 329 (reader gate >= 322, `:55313`).
    // W4-f44 ph2: the caller's slots ride verbatim.
    for (id, prefix, fav) in file.armor {
        w.i32(id);
        w.u8(prefix);
        w.boolean(fav);
    }
    // dye[10]: type, prefix, favorited (`:54818-54823`).
    for (id, prefix, fav) in file.dye {
        w.i32(id);
        w.u8(prefix);
        w.boolean(fav);
    }
    // inventory[58]: type, stack, prefix, favorited (`:54824-54830`).
    for (i, (id, stack, prefix)) in file.inventory.iter().enumerate() {
        w.i32(*id);
        w.i32(*stack);
        w.u8(*prefix);
        w.boolean(file.inv_favorites & (1 << i) != 0);
    }
    // miscEquips[5] + miscDyes[5] interleaved: type, prefix each
    // (`:54831-54837`) тАФ no stack, no favorited. Fresh `Item()`s are air
    // (ctor `:56064-56071`). W4-f44 ph2: the caller's pairs ride verbatim.
    for (eq_id, eq_prefix, dye_id, dye_prefix) in file.misc {
        w.i32(eq_id);
        w.u8(eq_prefix);
        w.i32(dye_id);
        w.u8(dye_prefix);
    }
    // bank / bank2 / bank3: 40 x (type, stack, prefix) each
    // (`:54838-54855`); `Chest.CreateBank`'s maxItems = 40 (`Chest.cs:142-144`,
    // `:191`), filled with empty `Item`s (ctor `:56056-56058`). W4-f44 ph3:
    // the caller's slots ride verbatim (a fresh player's are all-air).
    for bank in [&file.bank, &file.bank2, &file.bank3] {
        for (id, stack, prefix) in bank.iter() {
            w.i32(*id);
            w.i32(*stack);
            w.u8(*prefix);
        }
    }
    // bank4 (the void bag): 40 x (type, stack, prefix, favorited)
    // (`:54856-54862`); the favourited bool reads at >= 255 (`:55495`).
    // The caller's slots ride verbatim (a fresh player's are all-air).
    for (id, stack, prefix, fav) in file.bank4 {
        w.i32(id);
        w.i32(stack);
        w.u8(prefix);
        w.boolean(fav);
    }
    // voidVaultInfo: one BitsByte (`:54863`), default 0 (`Player.cs:1590`);
    // read at >= 199 (`Deserialize:55501-55504`). Bit 0 is IsVoidVaultEnabled
    // (`Player.cs:3900-3910`).
    w.u8(file.void_vault_info);
    // --- S1-J-5 increment 2: buffs through hideInfo (`:54864-54893`) ------
    // buffs: maxBuffs = 44 (`Player.cs:1492`) x (buffType, buffTime)
    // (`:54864-54876`). W4-f44 ph3: the caller's live pairs ride in order;
    // `Main.buffNoSave` types write (0, 0) (`:54866-54870`), the remaining
    // slots pad with the fresh all-zero buffType/buffTime (`:1510-1512`).
    for i in 0..44 {
        let (buff_type, buff_time) = file.buffs.get(i).copied().unwrap_or((0, 0));
        if buff_no_save(buff_type) {
            w.i32(0);
            w.i32(0);
        } else {
            w.i32(buff_type);
            w.i32(buff_time);
        }
    }
    // spawn points (`:54877-54888`): up to 200 (spX, spY, spI, spN) records;
    // the -1 sentinel is written at the first null spN and the loop breaks.
    // With all 200 slots non-null the loop writes 200 records and NO sentinel
    // (it exits on the bound, `:54877`). A fresh spN[200] is all null
    // (`Player.cs:2488`), so only the sentinel is written. W4-f44 ph3: the
    // caller's records ride verbatim.
    let spawn_count = file.spawn_points.len().min(200);
    for (x, y, world_id, world_name) in file.spawn_points.iter().take(200) {
        w.i32(*x);
        w.i32(*y);
        w.i32(*world_id);
        w.cs_string(world_name);
    }
    if spawn_count < 200 {
        w.i32(-1);
    }
    // hbLocked (`:54889`): default false (`Player.cs:1436`) тАФ the
    // verify-sweep rides the caller's flag.
    w.boolean(file.hb_locked);
    // hideInfo[13] (`:54890-54893`): a fresh `bool[13]` (`Player.cs:812`),
    // all false тАФ W4-f44 ph2: the caller's toggles ride verbatim.
    for hide in file.hide_info {
        w.boolean(hide);
    }
    // --- S1-J-5 increment 3: the Serialize tail (`:54894-54933`) ----------
    w.i32(file.angler_quests_finished); // `:54894` anglerQuestsFinished (`:1910`)
    // `:54895-54898` DpadRadial.Bindings[4] (`Player.cs:800`): the Dpad4
    // ctor sets all four to -1 (`Player.cs:602-606`) тАФ the caller's ride.
    for binding in file.dpad_bindings {
        w.i32(binding);
    }
    // `:54899-54902` builderAccStatus[12] (`Player.cs:814`,
    // `BuilderAccToggleIDs.Count = 12`, `Player.cs:47-75`): a fresh int[12]
    // with the ctor's `builderAccStatus[0] = 1` (`:56819`) тАФ the caller's ride.
    for status in file.builder_acc_status {
        w.i32(status);
    }
    w.i32(file.bartender_quest_log); // `:54903` bartenderQuestLog (`:1914`)
    // `:54904-54908` dead; the respawnTimer is written ONLY when dead тАФ
    // a fresh save emits the single bool.
    w.boolean(file.dead);
    if file.dead {
        w.i32(file.respawn_timer);
    }
    // `:55632` DateTime.UtcNow.ToBinary() тАФ the wall-clock field, carried
    // by the caller (see `PlayerFileWrite::last_saved_binary`).
    w.u64(file.last_saved_binary as u64);
    w.i32(file.golfer_score); // `:54910` golferScoreAccumulated (`:1912`)
              // `:54911` creativeTracker.Save -> CreativeUnlocksTracker.Save
              // (`CreativeUnlocksTracker.cs:9-12`) -> ItemsSacrificedUnlocksTracker.Save
              // (`ItemsSacrificedUnlocksTracker.cs:157-169`): the literal `false` flag
              // (`AnyNewUnlocksFromTeammates`, always written false) then the
              // sacrifice-pair count + the (persistentId, count) pairs тАФ the
              // Journey research the caller carries (a fresh tracker has none).
    w.boolean(false);
    w.i32(file.research.len() as i32);
    for (key, count) in &file.research {
        w.cs_string(key);
        w.i32(*count);
    }
    // `:54912` SaveTemporaryItemSlotContents (`Player.cs:54935-54959`): one
    // BitsByte over mouseItem / CreativeMenu.GetItemByIndex(0) / guideItem /
    // reforgeItem IsAir, then an Item.Serialize triple per set bit. W4-f44
    // ph3: the caller's slots ride; a fresh save is all-air тЖТ 0, no payloads.
    // The bits come from `!IsAir` (`Player.cs:54939-54942`); `IsAir` is
    // `type <= 0 || stack <= 0` (`Item.cs:385-395`), so a slot aired by an
    // out-of-band id (or a zero stack) writes neither its bit nor a payload,
    // exactly like the C# (B6).
    let mut temp_bits = 0u8;
    for (i, slot) in file.temp_slots.iter().enumerate() {
        if let Some((id, stack, _)) = *slot {
            if id > 0 && stack > 0 {
                temp_bits |= 1 << i;
            }
        }
    }
    w.u8(temp_bits);
    for slot in file.temp_slots.iter().flatten() {
        if slot.0 > 0 && slot.1 > 0 {
            w.i32(slot.0);
            w.i32(slot.1);
            w.u8(slot.2);
        }
    }
    // `:54913` CreativePowerManager.SaveToPlayer
    // (`CreativePowerManager.cs:183-195`): for each registered power that is
    // IPersistentPerPlayerContent, `true` + the u16 id + its Save. The
    // registration order (`Initialize`, `:86-105`) gives GodmodePower id 5
    // (`IsEnabledForPlayer(Main.myPlayer)`, `CreativePowers.cs:705-707` тАФ
    // fresh false), FarPlacementRangePower id 11 (`:744-746` тАФ fresh true:
    // `_defaultToggleState = true` `:740` copied by `Reset` `:131-137`
    // through `ResetDataForNewPlayer` `CreativePowerManager.cs:239-249`),
    // SpawnRateSliderPerPlayerPower id 14 (`_sliderCurrentValueCache`,
    // `:1717-1719` тАФ fresh 0f). Then the `false` terminator. W4-f44 ph2:
    // the caller's live power state rides (the default is `written_fresh`).
    w.boolean(true);
    w.u16(5);
    w.boolean(file.powers.godmode);
    w.boolean(true);
    w.u16(11);
    w.boolean(file.powers.far_placement);
    w.boolean(true);
    w.u16(14);
    w.f32(file.powers.spawn_rate);
    w.boolean(false);
    // `:54914-54918` the super-cart BitsByte: bit0 unlockedSuperCart
    // (`Player.cs:2052`, default false), bit1 enabledSuperCart
    // (`Player.cs:2038`, default **true**) тЖТ a fresh save is 0b10 = 2.
    // `:54914-54918`: the C# builds a FRESH BitsByte with bits 0/1 only, so
    // any foreign high bits are dropped (D3-10).
    w.u8(file.super_cart & 0b11);
    // `:54919` CurrentLoadoutIndex (`Player.cs:3207`, default 0): the C#
    // writes the int RAW (`Player.cs:55643`); the 0..Loadouts.Length-1 clamp
    // is read-side only (`:56447`), so the port does not clamp here either
    // (a08-f05-2 / a15-plr07-6).
    w.i32(file.current_loadout);
    // `:54920-54923` Loadouts[3].Serialize (`Player.cs:3200-3204`;
    // `EquipmentLoadout.cs:31-45`): Armor[20] + Dye[10] each
    // Item.Serialize(writeFavorite: true) = (type, stack, prefix, favorited)
    // тАФ fresh `Item()`s are (0, 0, 0, false) (`EquipmentLoadout.cs:14-19`) тАФ
    // then Hide[10] bools. The caller's slots ride verbatim.
    for loadout in &file.loadouts {
        for (id, stack, prefix, fav) in loadout.armor.iter().chain(loadout.dye.iter()) {
            w.i32(*id);
            w.i32(*stack);
            w.u8(*prefix);
            w.boolean(*fav);
        }
        for hide in loadout.hide {
            w.boolean(hide);
        }
    }
    w.u8(file.voice_variant); // `:54924` (byte)voiceVariant (ctor 1, `:56772`)
    w.f32(file.voice_pitch_offset); // `:54925` voicePitchOffset (`:1348`)
    // `:54926` CraftingRequests.SavePossibleRefunds
    // (`CraftingRequests.cs:353-362`): the sum of consumed items over
    // _pendingCrafts, each Item.Serialize (no favourited). W4-f44 ph3: the
    // caller's triples ride; a fresh queue is empty тЖТ count 0, no payloads.
    w.i32(file.refunds.len() as i32);
    for (id, stack, prefix) in &file.refunds {
        w.i32(*id);
        w.i32(*stack);
        w.u8(*prefix);
    }
    // `:54927-54932` oneTimeDialoguesSeen (`Player.cs:3209`): a HashSet тЖТ
    // count + the strings. W4-f44 ph3: the caller's strings ride, deduped
    // first-occurrence; the C# order is `new List<string>(HashSet)`'s
    // enumeration, so multi-entry byte parity is empirical (B10). A fresh
    // HashSet is empty тЖТ count 0.
    let mut seen: Vec<&str> = Vec::new();
    for key in &file.dialogues {
        if !seen.contains(&key.as_str()) {
            seen.push(key);
        }
    }
    w.i32(seen.len() as i32);
    for key in seen {
        w.cs_string(key);
    }
    w.into_inner()
}

/// `PlayerFileData.CreateAndSave` (`Player.cs:54560`): the write to
/// `Players/<name>.plr`.
/// The legacy favourite marker beside a character's `.plr`: `<stem>.trfav` in
/// the same directory — a pre-`favorites.json` port sidecar, kept only as a
/// read fallback and for cleanup; the live store is `favorites_file_path`
/// (`Main.cs:368`, `IO/FavoritesFile.cs:27-36`), keyed by the file name
/// (`IO/FavoritesFile.cs:34`).
pub fn favorite_marker_path(path: &Path) -> PathBuf {
    path.with_extension("trfav")
}

/// The C# `FavoritesFile` store (`Main.cs:368`:
/// `SavePath + "/favorites.json"`). `SavePath` is the parent of the
/// `Players`/`Worlds` folder; a scratch/test directory that holds the save
/// directly is its own `SavePath`.
pub fn favorites_file_path(save_file: &Path) -> PathBuf {
    let dir = save_file.parent().unwrap_or_else(|| Path::new(""));
    let is_side_dir = dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("Players") || n.eq_ignore_ascii_case("Worlds"));
    if is_side_dir {
        dir.parent().unwrap_or(dir).join("favorites.json")
    } else {
        dir.join("favorites.json")
    }
}

/// `FileData.Type` (`IO/PlayerFileData.cs:41` "Player",
/// `IO/WorldFileData.cs:314` "World").
fn favorite_file_type(path: &Path) -> &'static str {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("trwld"))
    {
        "World"
    } else {
        "Player"
    }
}

/// `FileData.GetFileName()` (`IO/FileData.cs:43-46`) — with the extension.
fn favorite_file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `FavoritesFile.Load` (`IO/FavoritesFile.cs:77-106`): the JSON map
/// `Type -> { GetFileName(): IsFavorite }`, UTF-8 (BOM tolerated).
fn load_favorites_json(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read(favorites_file_path(path))
        .ok()
        .and_then(|bytes| {
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
            serde_json::from_slice::<serde_json::Value>(bytes).ok()
        })
        .and_then(|v| match v {
            serde_json::Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

/// `FavoritesFile.Save` (`IO/FavoritesFile.cs:62-75`): UTF-8 **without
/// BOM** (`UTF8Encoding.GetBytes` never emits the preamble even with
/// `encoderShouldEmitUTF8Identifier: true`), indented JSON
/// (`Formatting.Indented`).
fn save_favorites_json(
    path: &Path,
    root: &serde_json::Map<String, serde_json::Value>,
) -> std::io::Result<()> {
    let fav_path = favorites_file_path(path);
    if let Some(parent) = fav_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(root.clone()))
        .map_err(std::io::Error::other)?;
    std::fs::write(&fav_path, text.as_bytes())
}

/// `FavoritesFile.IsFavorite` (`IO/FavoritesFile.cs:48-60`) for a `.plr` /
/// `.trwld`. A legacy `<stem>.trfav` marker is honoured only when
/// `favorites.json` carries no entry for the file.
pub fn is_favorite_marker(path: &Path) -> bool {
    FavoritesSnapshot::from_file(path).is_favorite(path)
}

/// A snapshot of the central `favorites.json` store (`FavoritesFile.Load`,
/// `IO/FavoritesFile.cs:77-106`), loaded once per save listing so N cards do
/// not each re-read and re-parse the JSON (A08-0378: the C# keeps the store
/// in memory, `FileData.cs:35`). The legacy `<stem>.trfav` fallback is still
/// probed per file, as in [`is_favorite_marker`].
#[derive(Clone, Default)]
pub struct FavoritesSnapshot {
    root: serde_json::Map<String, serde_json::Value>,
}

impl FavoritesSnapshot {
    /// Loads the store that applies to every save inside `dir` (`Players`,
    /// `Worlds`, or a scratch directory holding saves directly).
    pub fn load_for_dir(dir: &Path) -> Self {
        Self::from_file(&dir.join("_"))
    }

    /// Loads the store for one save file's directory.
    pub fn from_file(path: &Path) -> Self {
        Self {
            root: load_favorites_json(path),
        }
    }

    /// `FavoritesFile.IsFavorite` for `path` against the already-loaded store.
    pub fn is_favorite(&self, path: &Path) -> bool {
        let kind = favorite_file_type(path);
        let name = favorite_file_name(path);
        if let Some(flag) = self
            .root
            .get(kind)
            .and_then(|t| t.get(&name))
            .and_then(serde_json::Value::as_bool)
        {
            return flag;
        }
        favorite_marker_path(path).exists()
    }
}

/// `FileData.SetFavorite` -> `FavoritesFile.SaveFavorite`
/// (`IO/FileData.cs:48-54`, `IO/FavoritesFile.cs:27-36`): writes
/// `_data[Type][GetFileName()] = favorite; Save();` at once. The legacy
/// `<stem>.trfav` marker is removed so it cannot shadow the JSON entry.
pub fn set_favorite_marker(path: &Path, favorite: bool) -> std::io::Result<()> {
    let mut root = load_favorites_json(path);
    let kind = favorite_file_type(path);
    let name = favorite_file_name(path);
    let entry = root
        .entry(kind.to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if let serde_json::Value::Object(map) = entry {
        map.insert(name, serde_json::Value::Bool(favorite));
    }
    save_favorites_json(path, &root)?;
    let marker = favorite_marker_path(path);
    match std::fs::remove_file(&marker) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// `FavoritesFile.ClearEntry` (`IO/FavoritesFile.cs:38-46`): drops the
/// `_data[Type][GetFileName()]` row (no-op for the JSON when it is absent).
/// The port's legacy `<stem>.trfav` marker is removed as well, even when
/// `favorites.json` does not exist, so a newly created same-name character
/// cannot inherit a stale star through the read fallback.
pub fn clear_favorite_entry(path: &Path) {
    let marker = favorite_marker_path(path);
    if let Err(e) = std::fs::remove_file(&marker) {
        if e.kind() != std::io::ErrorKind::NotFound {
            log::warn!("legacy favourite marker remove failed: {e}");
        }
    }
    let fav_path = favorites_file_path(path);
    if !fav_path.exists() {
        return;
    }
    let mut root = load_favorites_json(path);
    let kind = favorite_file_type(path);
    let name = favorite_file_name(path);
    let mut changed = false;
    if let Some(serde_json::Value::Object(map)) = root.get_mut(kind) {
        changed = map.remove(&name).is_some();
    }
    if changed {
        if let Err(e) = save_favorites_json(path, &root) {
            log::warn!("favorites.json write failed: {e}");
        }
    }
}

pub fn write_player_file(path: &Path, file: &PlayerFileWrite) -> Result<(), PlayerFileError> {
    // `Player.cs:55632-55633`: `Serialize` always writes a FRESH
    // `DateTime.UtcNow.ToBinary()` (`InternalSavePlayerFile` calls it
    // unconditionally, `:55463`), so a disk save never carries a caller stamp
    // (c1462). The pinned fixture stamp stays available on the pure codec
    // (`serialize_plaintext` / `write_player_bytes`).
    let mut stamped = file.clone();
    stamped.last_saved_binary = utc_now_binary();
    let file = &stamped;
    // `Player.SavePlayer` (`Player.cs:55440-55458`) streams through
    // `FileUtilities.WriteAllBytes` after the path's directory exists — the
    // Players dir may not exist yet on a first run.
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // `InternalSavePlayerFile:55453-55456`: before `new FileStream(path,
    // FileMode.Create)`, an existing character is copied to `<path>.bak`
    // (`FileUtilities.Copy`) — the previous save is the recovery net.
    if path.exists() {
        std::fs::copy(path, backup_path(path))?;
    }
    std::fs::write(path, write_player_bytes(file))?;
    Ok(())
}

/// `with_extension` swap. The `SavePlayer` backup copy (`:54732`,
/// `FileUtilities.Copy(path, path + ".bak")`) and the corrupt-load restore
/// (`LoadPlayer`, `:56600-56602`, `FileUtilities.Move(file + ".bak", file)`)
/// are the f44-family persistence lane's `.plr`-walk; only the death-side
/// DELETE reads this helper here (W4-c46).
pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".bak");
    PathBuf::from(s)
}

/// `Player.KillMeForGood` (`Player.cs:39168-39184`): the hardcore
/// permadeath file deletion. `Main.playerPathName` is
/// `Main.ActivePlayerFileData.Path` (`Main.cs:3067`); the `Exists`-then-
/// `Delete` pair runs on the `.plr` first, then `<path>.bak` (`:39174-39181`).
/// `FileUtilities.Delete` without `forceDeleteFile` routes to
/// `IPathService.MoveToRecycleBin` (`FileUtilities.cs:23-37`) тАФ the port
/// deletes outright here (this death-path delete is not wired to the recycle
/// bin yet; `save_list::erase_player` recycles its `.plr`/`.bak` through
/// `move_to_recycle_bin`, A08-0164). The cloud arm (`IsCloudSave`) has no port carrier тАФ
/// the path is always local. The caller owns the
/// `!ServerSideCharacter` gate (`:39171` тАФ the port has no server-side
/// characters) and the `Main.ActivePlayerFileData = new PlayerFileData()`
/// reset (`:39182`). A delete error is logged, not propagated тАФ the C#
/// `File.Delete` throw would crash the death tick; the port keeps dying.
///
/// Vanilla deletes exactly two files (the `.plr` and its `.bak`) and leaves its
/// star in the central `FavoritesFile` (`IO/FileData.cs:35`). The port matches
/// that (A01-0058): `favorites.json` and any legacy `<stem>.trfav` marker are
/// NOT touched here — a same-named replacement character inherits the star
/// exactly like the C# (cleanup stays with the explicit erase action in
/// `ui/save_list.rs`).
pub fn kill_player_files(path: &Path) {
    // `Player.cs:39174-39181`: only the `.plr` then the string-concat `.bak`.
    for target in [path.to_path_buf(), backup_path(path)] {
        if target.exists() {
            if let Err(e) = std::fs::remove_file(&target) {
                log::warn!("hardcore permadeath delete failed ({}): {e}", target.display());
            }
        }
    }
}

/// `PlayerFileData.Rename` (`IO/PlayerFileData.cs:210-217`): trims the name and
/// calls `Player.SavePlayer(this)`, whose `InternalSavePlayerFile`
/// (`Player.cs:55440-55471`) is a FULL re-save — `binaryWriter.Write(329)`
/// (`:55461`), `playerFile.Metadata.Write` (`:55462`; a pre-135 load synthesises
/// the metadata via `FileMetadata.FromCurrentSettings`, `:55808-55811`), the
/// full `Serialize` (`:55463`, with the wall-clock `lastTimePlayerWasSaved` at
/// `:55632`) and the previous bytes copied to `.bak` (`:55453-55456`). There is
/// NO version gate: a renamed pre-135 character is upgraded to a release-329
/// file with the 20-byte metadata (c13960/c13962/c13964). The load gate is
/// `Player.GetFileData`'s (`:56589-56612`): a file that cannot load cannot be
/// renamed either.
///
/// The caller-less wrapper: a deterministic `UnifiedRandom(0)` stand-in for
/// the bare `Main.rand` stream (`read_player_bytes`). App callers that hold
/// the shared stream pass it through [`rename_player_file_with_rng`]
/// (A01-0059).
pub fn rename_player_file(path: &Path, new_name: &str) -> Result<(), PlayerFileError> {
    let mut rng = tr_core::UnifiedRandom::new(0);
    rename_player_file_with_rng(path, new_name, &mut rng)
}

/// [`rename_player_file`] with the load-time `Main.rand` stream (`rngs.global()`
/// in the app, `Player.cs:55789-55792`): a rejected saved prefix re-rolls on
/// the shared stream exactly like the listing's `LoadPlayer`, not on a fresh
/// deterministic `UnifiedRandom(0)` (A01-0059).
pub fn rename_player_file_with_rng<T: crate::prefix::PrefixRandom + ?Sized>(
    path: &Path,
    new_name: &str,
    rng: &mut T,
) -> Result<(), PlayerFileError> {
    let raw = std::fs::read(path)?;
    // c13884: the partial final block is dropped like C#'s lazy CryptoStream.
    let plain = decrypt_player_ciphertext(&raw)?;
    // The load gate: a file the listing would skip cannot be renamed either.
    // It yields the Player the C# then re-serialises (the read walk already
    // applied `LoadPlayer_LastMinuteFixes` / `FixLoadedData`).
    let mut file = PlayerFileWrite::from(read_player_bytes_with_rng(&plain, rng)?);
    file.name = new_name.trim().to_string(); // `PlayerFileData.cs:214`
    // `Serialize:55632` stamps `DateTime.UtcNow.ToBinary()` on every save; a
    // rename is a save in the C#.
    file.last_saved_binary = utc_now_binary();
    // `InternalSavePlayerFile:55453-55456`: `FileUtilities.Copy(path, path +
    // ".bak")` when the file exists — it does (the read above succeeded).
    let mut bak = path.as_os_str().to_os_string();
    bak.push(".bak");
    std::fs::write(PathBuf::from(bak), &raw)?;
    std::fs::write(path, write_player_bytes(&file))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pre-`6e93ec74a` port writer's `.plr` envelope: the plaintext is
    /// ZERO-padded to the 16-byte alignment (`padded.resize(aligned, 0)` — the
    /// same shape the 279 writer `5fc50f094` and the 326 inc1/inc2 writer
    /// `1d64ade22` produced).
    /// Accepted for the port-era stamps only (279 subset and 326 inc1/inc2):
    /// the current 329 release always carries a PKCS7 envelope, so a vanilla
    /// 329 file chopped inside the all-zero buff run cannot masquerade as an
    /// inc1/inc2 shim (a15-tw06-3).
    fn cbc_encrypt_legacy(data: &[u8]) -> Vec<u8> {
        let aligned = data.len() - data.len() % 16 + if data.len() % 16 == 0 { 0 } else { 16 };
        let mut padded = data.to_vec();
        padded.resize(aligned, 0);
        let cipher = Aes128::new((&ENCRYPTION_KEY).into());
        let mut out = vec![0u8; aligned];
        let mut prev = ENCRYPTION_KEY;
        for (i, chunk) in padded.chunks_exact(16).enumerate() {
            let mut block = (&Block::clone_from_slice(chunk)).clone();
            for (b, p) in block.iter_mut().zip(prev.iter()) {
                *b ^= *p;
            }
            cipher.encrypt_block(&mut block);
            out[i * 16..(i + 1) * 16].copy_from_slice(&block);
            prev.copy_from_slice(&block);
        }
        out
    }

    /// The C#-written `golden.plr` plaintext (`Player.Serialize` 1.4.6.2 body,
    /// `Player.cs:55473-55657`), normalised for two known stale-harness
    /// artifacts so the write-parity tests pin the 1.4.6.2 behaviour:
    ///
    /// * the 4-byte release prologue: `tools/WldFixtureHarness/Program.cs:359`
    ///   writes the stale 1.4.5.8 literal 326 (`w.Write(326)`); normalised to
    ///   `RELEASE` 329 (`Player.cs:55461` `binaryWriter.Write(329)`). The body
    ///   is identical for both (`Deserialize`'s newest gate is 324,
    ///   `Player.cs:55971`).
    /// * the `FarPlacementRangePower` byte: the harness shim has an empty
    ///   `FarPlacementRangePower.Reset()` (`tools/WldFixtureHarness/Shims/
    ///   CreativePowers.cs:207`), so the fixture records `false`; the C# ctor
    ///   sets `_defaultToggleState = true` (`CreativePowers.cs:740`), `Reset()`
    ///   writes it to `_perPlayerIsEnabled` (`:131-137`), and
    ///   `CreativePowerManager.ResetDataForNewPlayer` (`CreativePowerManager.cs:
    ///   239-249`) runs before a new character's save. Normalised to `true`
    ///   (c1446; regenerating the fixture is the cross-file harness remainder).
    /// * the SpawnRate f32: the shim never runs `Reset()` on the slider
    ///   (`_sliderCurrentValueCache` stays 0f), while the C# reset sets it to
    ///   `_sliderDefaultValue` 0.5f (`CreativePowers.cs:354-370`, `:1603`);
    ///   normalised 0.0 -> 0.5f (c13878-c13883).
    fn golden_plaintext() -> Vec<u8> {
        let mut plain = cbc_decrypt(include_bytes!("../../../assets/test/golden.plr"));
        if plain.len() >= 4 && i32::from_le_bytes(plain[..4].try_into().unwrap()) == 326 {
            plain[..4].copy_from_slice(&RELEASE.to_le_bytes());
        }
        // The powers payload starts at 2863: true, id 5, godmode(false),
        // true, id 11, far_placement(stale false), true, id 14, f32 (stale
        // 0.0), terminator false. The stale far_placement byte and the
        // un-reset spawn-rate float are patched to the 1.4.6.2 reset defaults
        // (true / 0.5f; c1446, c13878-c13883).
        if plain.len() >= 2879
            && &plain[2863..2870] == &[1u8, 5, 0, 0, 1, 11, 0][..]
            && &plain[2871..2874] == &[1u8, 14, 0][..]
            && plain[2878] == 0
        {
            let rate = &plain[2874..2878];
            if rate == &[0u8, 0, 0, 0][..] || rate == &[0u8, 0, 0, 0x3F][..] {
                plain[2870] = 1;
                plain[2874..2878].copy_from_slice(&0.5f32.to_le_bytes());
            }
        }
        plain
    }

    // --- S1-J-3: the C#-written .plr fixture reads ----------------------------
    // `assets/test/golden.plr` is written by the REAL decompiled
    // `Player.Serialize` (Player.cs:55473+) through `tools/WldFixtureHarness`,
    // with the real AES-CBC envelope. The fixture exposed FILE_TYPE_PLAYER=1
    // (Map) where the C# enum says Player=3 тАФ the reader rejected every real
    // vanilla character. Read parity only; the .plr writer stays S1-J-5's.
    #[test]
    fn s1_j_3_the_csharp_plr_fixture_reads() {
        let raw = include_bytes!("../../../assets/test/golden.plr");
        let plain = cbc_decrypt(raw);
        let version = i32::from_le_bytes(plain[0..4].try_into().unwrap());
        // 1.4.6.2 stamps 329 (`Player.cs:55461`); the harness still writes the
        // stale 326 literal (`Program.cs:359`). Both are accepted (the newest
        // `Deserialize` gate is 324, `Player.cs:55971`).
        assert!(version == 326 || version == 329, "fixture release {version}");
        let magic = u64::from_le_bytes(plain[4..12].try_into().unwrap());
        assert_eq!((magic >> 56) & 0xFF, 3, "FileType.Player (FileType.cs:8)");
        let file = read_player_bytes(&plain).expect("the C# .plr fixture must read");
        assert_eq!(file.name, "Golden");
        assert_eq!(file.difficulty, 0);
        assert_eq!(file.hair, 1);
        assert_eq!((file.life, file.life_max), (100, 100));
        assert_eq!((file.mana, file.mana_max), (20, 20));
        assert_eq!(file.inventory[0], (3507, 1, 0)); // copper shortsword
        assert_eq!(file.inventory[1], (3509, 1, 0)); // copper pickaxe
        assert_eq!(file.inventory[2], (3506, 1, 0)); // copper axe
        assert_eq!(file.inventory[3], (2, 50, 0));
        assert_eq!(file.inv_favorites, 1 << 3);
        assert_eq!(file.hair_color, [215, 90, 55]);
        assert_eq!(file.skin_color, [255, 125, 90]);
    }

    fn sample() -> PlayerFileWrite {
        let mut inventory = [(0i32, 0i32, 0u8); 58];
        inventory[0] = (2, 50, 0); // Dirt Block x50
        inventory[1] = (3, 50, 0); // Stone Block x50
        inventory[2] = (8, 99, 0); // Torch x99
        inventory[3] = (42, 44, 0); // Shuriken x44
        PlayerFileWrite {
            name: "Belsin".into(),
            difficulty: 0,
            skin_variant: 0,
            hair: 0,
            life: 100,
            life_max: 100,
            mana: 20,
            mana_max: 20,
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
            inv_favorites: 1 << 0 | 1 << 2, // slots 0 and 2 starred
            used_aegis_fruit: false,
            last_saved_binary: 0,
            ..Default::default()
        }
    }

    #[test]
    fn round_trip_through_the_crypto_and_the_sections() {
        // The write -> the read: the name/stats/inventory round-trip through
        // the AES-CBC layer and the release-329 section walk.
        let bytes = write_player_bytes(&sample());
        assert_eq!(bytes.len() % 16, 0, "the CBC padding aligns the file");
        // `read_player_bytes` takes the decrypted body тАФ the CBC layer is
        // `read_player_file`'s job, so peel it here.
        let file = match read_player_bytes(&cbc_decrypt(&bytes)) {
            Ok(f) => f,
            Err(e) => panic!("read err: {e:?}"),
        };
        assert_eq!(file.name, "Belsin");
        assert_eq!(file.difficulty, 0);
        assert_eq!(file.life, 100);
        assert_eq!(file.life_max, 100);
        assert_eq!(file.mana, 20);
        assert_eq!(file.mana_max, 20);
        assert_eq!(file.skin_variant, 0);
        assert_eq!(file.hair, 0);
        assert_eq!(file.inventory[0], (2, 50, 0));
        assert_eq!(file.inventory[2], (8, 99, 0));
        assert_eq!(file.inventory[57], (0, 0, 0));
        assert!((file.hair_color, file.skin_color) == ([215, 90, 55], [255, 125, 90]));
        assert_eq!(
            file.inv_favorites,
            1 << 0 | 1 << 2,
            "the per-slot favourited bits ride the release-329 inventory walk"
        );
    }

    /// `Item.favorited`'s bitfield round-trips (`Player.cs:55547-55553`'s
    /// write order тАФ type, stack, prefix, favorited): toggling two slots,
    /// saving and loading leaves the same two starred (BUG-03). Before this
    /// the writer emitted a hardcoded `false` and the reader dropped it, so
    /// every reload lost the stars.
    #[test]
    fn the_favorited_bits_survive_a_save_and_a_load() {
        let written = PlayerFileWrite {
            inv_favorites: (1 << 1) | (1 << 57),
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = match read_player_bytes(&cbc_decrypt(&bytes)) {
            Ok(f) => f,
            Err(e) => panic!("read err: {e:?}"),
        };
        assert_eq!(file.inv_favorites, (1 << 1) | (1 << 57));
        // The set bit lands on the slot the C# reads it for.
        assert_eq!(file.inventory[1], (3, 50, 0));
        // The empty slots read false тАФ their favourited byte is consumed with
        // the rest of the triple (`:56087`).
        assert_eq!(file.inventory[30], (0, 0, 0));
    }

    /// W4-f44 ph3: playTime ticks / hairDye / team round-trip and sit at the
    /// `Serialize:55477-55480` offsets (right after difficulty, before hair).
    #[test]
    fn the_header_fields_round_trip() {
        let written = PlayerFileWrite {
            play_time_ticks: 123_456_789_012,
            hair_dye: 7,
            team: 3,
            ..sample()
        };
        let plain = serialize_plaintext(&written);
        // The byte offsets: 24 prologue + name(1 len + 6 chars) + difficulty.
        let mut r = Reader::new(&plain);
        r.skip(24).unwrap();
        assert_eq!(r.cs_string().unwrap(), "Belsin");
        assert_eq!(r.u8().unwrap(), 0); // difficulty `:55476`
        assert_eq!(r.u64().unwrap(), 123_456_789_012); // playTime `:55477`
        assert_eq!(r.i32().unwrap(), 0); // hair `:55478`
        assert_eq!(r.u8().unwrap(), 7); // hairDye `:55479`
        assert_eq!(r.u8().unwrap(), 3); // team `:55480`
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.play_time_ticks, 123_456_789_012);
        assert_eq!(file.hair_dye, 7);
        assert_eq!(file.team, 3);
        // A fresh write keeps the golden zeros (`:55477-55480`).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert_eq!((fresh.play_time_ticks, fresh.hair_dye, fresh.team), (0, 0, 0));
    }

    /// W4-f44 ph3: the one-time dialogues round-trip as count + strings,
    /// deduped first-occurrence on both sides (the HashSet `.Add`); a fresh
    /// set is count 0.
    #[test]
    fn the_dialogues_round_trip_deduped() {
        let dialogues = vec!["First".to_string(), "Second".to_string(), "Third".to_string()];
        let written = PlayerFileWrite { dialogues: dialogues.clone(), ..sample() };
        let plain = serialize_plaintext(&written);
        // The dialogue count is the 4 bytes before the strings, at the end.
        let mut total = 4usize;
        for key in &dialogues {
            total += 1 + key.len(); // the 7-bit length prefix + ASCII bytes
        }
        let count_at = plain.len() - total;
        assert_eq!(
            i32::from_le_bytes(plain[count_at..count_at + 4].try_into().unwrap()),
            3
        );
        let file = read_player_bytes(&plain).unwrap();
        assert_eq!(file.dialogues, dialogues);
        // Duplicates collapse on write (the HashSet cannot hold them).
        let written = PlayerFileWrite {
            dialogues: vec!["A".into(), "B".into(), "A".into(), "C".into(), "B".into()],
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.dialogues, vec!["A", "B", "C"]);
        // A file that somehow carries duplicates: the read `.Add` dedupes.
        let mut w = Writer::new();
        let base = serialize_plaintext(&sample());
        // Replace the trailing dialogue count 0 with 3 + "A","A","B".
        w.bytes(&base[..base.len() - 4]);
        w.i32(3);
        w.cs_string("A");
        w.cs_string("A");
        w.cs_string("B");
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.dialogues, vec!["A", "B"]);
        // Fresh: count 0 (golden parity).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(fresh.dialogues.is_empty());
    }

    /// W4-f44 ph3: the crafting refunds round-trip as count + triples; an
    /// over-count id airs id+prefix (the stack rides); a fresh queue is count 0.
    #[test]
    fn the_refunds_round_trip_as_count_and_triples() {
        let refunds = vec![(757, 1, 81), (2, 999, 0), (3507, 1, 0)];
        let written = PlayerFileWrite { refunds: refunds.clone(), ..sample() };
        let plain = serialize_plaintext(&written);
        // The refunds sit after the voice pair, before the dialogues. Walk
        // to them: the tail's fixed prefix is 1425 - 4 dialogues - (4 + 9*n)
        // refunds... simpler: read back and also pin the count bytes by
        // locating the dialogue count at the very end.
        let file = read_player_bytes(&plain).unwrap();
        assert_eq!(file.refunds, refunds);
        // The last 4 bytes are the dialogue count (0); the 4 before the
        // refund payloads are the refund count.
        let n = refunds.len();
        let refund_count_at = plain.len() - 4 - (9 * n) - 4;
        assert_eq!(
            i32::from_le_bytes(plain[refund_count_at..refund_count_at + 4].try_into().unwrap()),
            n as i32
        );
        // An over-count id airs id+prefix while the stack rides
        // (`Item.DeserializeFrom`, `Item.cs:42113-42126` тАФ the verify-sweep
        // audit: the aired netDefaults stack is overwritten by the read,
        // Prefix no-ops on air).
        let written = PlayerFileWrite {
            refunds: vec![(ITEM_ID_COUNT + 2, 7, 9), (8, 99, 0)],
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.refunds, vec![(0, 7, 0), (8, 99, 0)]);
        // Fresh: count 0, no payloads (golden parity).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(fresh.refunds.is_empty());
    }

    /// W4-f44 ph3: the voice pair round-trips; the read clamps the variant
    /// to 1..4 (`:56558`); a pre-280 file derives the variant from the
    /// skinVariant's Male set and zeroes the pitch.
    #[test]
    fn the_voice_pair_round_trips_clamps_and_derives() {
        let written = PlayerFileWrite {
            voice_variant: 3,
            voice_pitch_offset: -0.25,
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.voice_variant, 3);
        assert_eq!(file.voice_pitch_offset, -0.25);
        // The clamp: 0 тЖТ 1, 9 тЖТ 4 (`Utils.Clamp(1, 4)`, `:56558`).
        for (raw, want) in [(0u8, 1u8), (5, 4), (255, 4), (2, 2)] {
            let written = PlayerFileWrite { voice_variant: raw, ..sample() };
            let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
            assert_eq!(file.voice_variant, want);
        }
        // A pre-280 body: hand-built at 279's gates (no team < 283, no 324
        // bool, no armour/dye favourites < 322, no bank4 favourites < 255,
        // no tracker flag < 282, no voice bytes) тАФ ends after the loadouts.
        fn body_279(skin_variant: u8) -> Vec<u8> {
            let mut w = Writer::new();
            w.i32(279);
            w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
            w.u32(0);
            w.u64(0);
            w.cs_string("Belsin");
            w.u8(0); // difficulty
            w.u64(0); // playtime
            w.i32(0); // hair
            w.u8(0); // hairDye тАФ no team at 279
            w.bytes(&[0, 0]); // hide BitsBytes
            w.u8(0); // hideMisc
            w.u8(skin_variant);
            for v in [100, 100, 20, 20] {
                w.i32(v);
            }
            for _ in 0..11 {
                w.boolean(false); // extra + torch pair + bread + 6 unlocks + dd2
            }
            w.i32(0); // tax
            w.i32(0); // deathsPVE (254)
            w.i32(0); // deathsPVP (254)
            w.bytes(&[0; 21]); // colors
            for _ in 0..30 {
                w.i32(0); // armor + dye pairs, no favourited (< 322)
                w.u8(0);
            }
            for _ in 0..58 {
                w.bytes(&[0; 10]); // inventory triples + favourited
            }
            for _ in 0..5 {
                w.bytes(&[0; 10]); // misc pairs
            }
            for _ in 0..120 {
                w.bytes(&[0; 9]); // bank + bank2 + bank3 triples
            }
            for _ in 0..40 {
                w.bytes(&[0; 10]); // bank4 with favourited (>= 255)
            }
            w.u8(0); // voidVaultInfo (199)
            for _ in 0..44 {
                w.i32(0); // buffs (>= 252)
                w.i32(0);
            }
            w.i32(-1); // spawn sentinel
            w.boolean(false); // hbLocked
            w.bytes(&[0; 13]); // hideInfo
            w.i32(0); // angler
            for _ in 0..4 {
                w.i32(-1); // dpad
            }
            for i in 0..12 {
                w.i32(i32::from(i == 0)); // builderAcc (>= 230)
            }
            w.i32(0); // bartender
            w.boolean(false); // dead
            w.u64(0); // timestamp
            w.i32(0); // golfer (206)
            w.i32(0); // tracker count (218) тАФ no flag (< 282)
            w.u8(0); // temp-slot BitsByte (214)
            w.boolean(false); // powers terminator (220)
            w.u8(2); // superCart (253)
            w.i32(0); // CurrentLoadoutIndex (262)
            for _ in 0..3 {
                for _ in 0..30 {
                    w.bytes(&[0; 9]); // loadout items, no favourited (< 322)
                }
                w.bytes(&[0; 10]); // Hide[10]
            }
            w.into_inner() // the 279 file ends before the voice bytes
        }
        // Male variants {0,1,2,3,8,10} тЖТ 1; female {4,5,6,7,9,11} тЖТ 2.
        for variant in [0u8, 1, 2, 3, 8, 10] {
            let file = read_player_bytes(&body_279(variant)).unwrap();
            assert_eq!(file.voice_variant, 1, "variant {variant} is Male");
            assert_eq!(file.voice_pitch_offset, 0.0);
        }
        for variant in [4u8, 5, 6, 7, 9, 11] {
            let file = read_player_bytes(&body_279(variant)).unwrap();
            assert_eq!(file.voice_variant, 2, "variant {variant} is female");
            assert_eq!(file.voice_pitch_offset, 0.0);
        }
    }

    /// W4-f44 ph3: the super-cart BitsByte round-trips verbatim; a pre-253
    /// file derives the unlock from a 3353 in any inventory (stack > 0) and
    /// keeps the enabled default true.
    #[test]
    fn the_super_cart_byte_rides_and_the_legacy_unlock_derives() {
        // The C# builds a BitsByte from two bools (`Player.cs:55638-55642`), so
        // only bit 0 / bit 1 are reachable: (unlocked, enabled) = (false,true)
        // -> 0b10 (the fresh default), (true,true) -> 0b11, (false,false) -> 0.
        for (byte, unlocked, enabled) in [(0u8, false, false), (2, false, true), (3, true, true)] {
            let written = PlayerFileWrite { super_cart: byte, ..sample() };
            let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
            assert_eq!(file.super_cart, byte, "the writer keeps bits 0/1 (D3-10)");
            assert_eq!(file.super_cart & 1 != 0, unlocked, "bit 0 = unlockedSuperCart");
            assert_eq!(file.super_cart & 2 != 0, enabled, "bit 1 = enabledSuperCart");
        }
        // A foreign byte with bits 2..7 set is dropped by the writer (the C#
        // can never produce one), leaving the two representable bits.
        let written = PlayerFileWrite { super_cart: 0xFF, ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.super_cart, 0b11, "bits 2..7 are unreachable in the C#");
        // The fresh default is 2 (enabled true, unlocked false).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert_eq!(fresh.super_cart, 2);
        // A pre-253 body, hand-built at its own gates (no team < 283, no
        // bread/unlock-block < 256/260, no 324 bool, no deaths < 254, no
        // armour/dye favourites < 322, no bank4 favourites < 255, no
        // tracker flag < 282) тАФ ends right before the superCart byte.
        fn body_252(inventory: [(i32, i32, u8); 58]) -> Vec<u8> {
            let mut w = Writer::new();
            w.i32(252);
            w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
            w.u32(0);
            w.u64(0);
            w.cs_string("Belsin");
            w.u8(0); // difficulty
            w.u64(0); // playtime
            w.i32(0); // hair
            w.u8(0); // hairDye тАФ no team at 252
            w.bytes(&[0, 0]); // hide BitsBytes
            w.u8(0); // hideMisc
            w.u8(0); // skinVariant
            for v in [100, 100, 20, 20] {
                w.i32(v);
            }
            w.boolean(false); // extraAccessory (125)
            w.boolean(false); // unlockedBiomeTorches (229)
            w.boolean(false); // UsingBiomeTorches (229)
            w.boolean(false); // dd2 (182)
            w.i32(0); // tax (128) тАФ no deaths at 252
            w.bytes(&[0; 21]); // colors
            for _ in 0..30 {
                w.i32(0); // armor + dye pairs, no favourited (< 322)
                w.u8(0);
            }
            for (id, stack, prefix) in inventory {
                w.i32(id);
                w.i32(stack);
                w.u8(prefix);
                w.boolean(false);
            }
            for _ in 0..5 {
                w.bytes(&[0; 10]); // misc pairs
            }
            for _ in 0..120 {
                w.bytes(&[0; 9]); // bank + bank2 + bank3 triples
            }
            for _ in 0..40 {
                w.bytes(&[0; 9]); // bank4, no favourited (< 255)
            }
            w.u8(0); // voidVaultInfo (199)
            for _ in 0..44 {
                w.i32(0); // buffs: 44 at 252 (>= 252)
                w.i32(0);
            }
            w.i32(-1); // spawn sentinel
            w.boolean(false); // hbLocked
            w.bytes(&[0; 13]); // hideInfo
            w.i32(0); // angler (98)
            for _ in 0..4 {
                w.i32(-1); // dpad (162)
            }
            for i in 0..12 {
                w.i32(i32::from(i == 0)); // builderAcc: 12 at 252 (>= 230)
            }
            w.i32(0); // bartender (181)
            w.boolean(false); // dead (200)
            w.u64(0); // timestamp (202)
            w.i32(0); // golfer (206)
            w.i32(0); // tracker count (218) тАФ no flag (< 282)
            w.u8(0); // temp-slot BitsByte (214)
            w.boolean(false); // powers terminator (220) тАФ the 252 file ends here
            w.into_inner()
        }
        let file = read_player_bytes(&body_252([(0, 0, 0); 58])).unwrap();
        assert_eq!(file.super_cart, 2); // no 3353 anywhere тЖТ unlock false
        // With a 3353 (stack 1) in inventory slot 10: unlock true тЖТ 3.
        let mut inv = [(0i32, 0i32, 0u8); 58];
        inv[10] = (3353, 1, 0);
        let file = read_player_bytes(&body_252(inv)).unwrap();
        assert_eq!(file.super_cart, 3);
        // A zero-stack 3353 does NOT count (`HasItem` needs stack > 0).
        inv[10] = (3353, 0, 0);
        let file = read_player_bytes(&body_252(inv)).unwrap();
        assert_eq!(file.super_cart, 2);
    }

    /// W4-f44 ph3: the four temporary item slots round-trip through the
    /// BitsByte + per-set-bit triples; air slots carry no payload.
    #[test]
    fn the_temp_slots_round_trip_through_the_bits_byte() {
        // Bits 0 and 2 set (mouse + guide), 1 and 3 air.
        let written = PlayerFileWrite {
            temp_slots: [Some((757, 1, 81)), None, Some((2, 999, 0)), None],
            ..sample()
        };
        let plain = serialize_plaintext(&written);
        let file = read_player_bytes(&plain).unwrap();
        assert_eq!(file.temp_slots, [Some((757, 1, 81)), None, Some((2, 999, 0)), None]);
        // All four set: the BitsByte is 0x0F and four triples follow.
        let written = PlayerFileWrite {
            temp_slots: [Some((1, 1, 0)), Some((2, 2, 0)), Some((3, 3, 0)), Some((4, 4, 0))],
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.temp_slots, [Some((1, 1, 0)), Some((2, 2, 0)), Some((3, 3, 0)), Some((4, 4, 0))]);
        // An over-count id airs id+prefix, the stack rides
        // (`Item.cs:42113-42126`, the verify-sweep audit).
        let written = PlayerFileWrite {
            temp_slots: [Some((ITEM_ID_COUNT + 1, 5, 9)), None, None, None],
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.temp_slots[0], Some((0, 5, 0)));
        // Fresh: the lone 0 BitsByte, no payloads (golden parity).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert_eq!(fresh.temp_slots, [None; 4]);
    }

    /// W4-f44 ph3: angler/dpad/builderAcc/bartender/dead/golfer round-trip;
    /// the respawnTimer rides only when dead and clamps on read.
    #[test]
    fn the_quest_and_death_fields_round_trip() {
        let written = PlayerFileWrite {
            angler_quests_finished: 42,
            dpad_bindings: [3, -1, 17, 0],
            builder_acc_status: [0, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1],
            bartender_quest_log: 7,
            dead: true,
            respawn_timer: 1234,
            golfer_score: -50,
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.angler_quests_finished, 42);
        assert_eq!(file.dpad_bindings, [3, -1, 17, 0]);
        assert_eq!(file.builder_acc_status, [0, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1]);
        assert_eq!(file.bartender_quest_log, 7);
        assert!(file.dead);
        assert_eq!(file.respawn_timer, 1234);
        assert_eq!(file.golfer_score, -50);
        // Alive: no respawnTimer bytes тАФ the read keeps the default 0.
        let alive = PlayerFileWrite { dead: false, respawn_timer: 999, ..sample() };
        let plain = serialize_plaintext(&alive);
        let file = read_player_bytes(&plain).unwrap();
        assert!(!file.dead);
        assert_eq!(file.respawn_timer, 0);
        // The clamp: `Utils.Clamp(0, 60000)` (`:56408`).
        let over = PlayerFileWrite { dead: true, respawn_timer: 99999, ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&over))).unwrap();
        assert_eq!(file.respawn_timer, 60000);
        let under = PlayerFileWrite { dead: true, respawn_timer: -5, ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&under))).unwrap();
        assert_eq!(file.respawn_timer, 0);
        // The fresh defaults keep the golden bytes (builderAcc [0]=1, dpad -1).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert_eq!(fresh.dpad_bindings, [-1; 4]);
        assert_eq!(fresh.builder_acc_status, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!fresh.dead);
    }

    /// The < 210 builderAcc[0] = 1 fixup and the < 249 inventory-3611
    /// builderAcc[1] = 1 fixup (`Deserialize:56378-56397`): state-only, the
    /// byte stream stays aligned. The 205 body is hand-built at its own
    /// gates (no team/unlock-block/deaths/favourites, 22 buffs, 11 builder
    /// slots, ends after the timestamp) тАФ the same pattern as the legacy
    /// subset witness.
    #[test]
    fn the_builder_acc_legacy_fixups_apply_without_extra_bytes() {
        fn body_205(inventory: [(i32, i32, u8); 58]) -> Vec<u8> {
            let mut w = Writer::new();
            w.i32(205);
            w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
            w.u32(0);
            w.u64(0);
            w.cs_string("Belsin");
            w.u8(0); // difficulty
            w.u64(0); // playtime
            w.i32(0); // hair
            w.u8(0); // hairDye тАФ no team at 205 (< 283)
            w.bytes(&[0, 0]); // hide BitsBytes
            w.u8(0); // hideMisc
            w.u8(0); // skinVariant
            for v in [100, 100, 20, 20] {
                w.i32(v);
            }
            w.boolean(false); // extraAccessory (125) тАФ no 229 block at 205
            w.boolean(false); // dd2 (182)
            w.i32(0); // tax (128) тАФ no deaths at 205 (< 254)
            w.bytes(&[0; 21]); // colors
            for _ in 0..30 {
                w.i32(0); // armor + dye pairs, no favourited (< 322)
                w.u8(0);
            }
            for (id, stack, prefix) in inventory {
                w.i32(id);
                w.i32(stack);
                w.u8(prefix);
                w.boolean(false);
            }
            for _ in 0..5 {
                w.bytes(&[0; 10]); // misc pairs
            }
            for _ in 0..120 {
                w.bytes(&[0; 9]); // bank + bank2 + bank3 triples
            }
            for _ in 0..40 {
                w.bytes(&[0; 9]); // bank4, no favourited (< 255)
            }
            w.u8(0); // voidVaultInfo (199)
            for _ in 0..22 {
                w.i32(0); // buffs: 22 at 205 (< 252)
                w.i32(0);
            }
            w.i32(-1); // spawn sentinel
            w.boolean(false); // hbLocked
            w.bytes(&[0; 13]); // hideInfo
            w.i32(0); // angler (98)
            for _ in 0..4 {
                w.i32(-1); // dpad (162)
            }
            for _ in 0..11 {
                w.i32(0); // builderAcc: 11 at 205 (>= 197, < 230)
            }
            w.i32(0); // bartender (181)
            w.boolean(false); // dead (200)
            w.u64(0); // timestamp (202) тАФ the 205 file ends here
            w.into_inner()
        }
        // builderAcc[0] reads 0 from the file; 205 < 210 forces it to 1.
        let file = read_player_bytes(&body_205([(0, 0, 0); 58])).unwrap();
        assert_eq!(file.builder_acc_status[0], 1);
        // 205 < 249 and no 3611 in the inventory: [1] stays 0.
        assert_eq!(file.builder_acc_status[1], 0);
        assert_eq!(file.builder_acc_status[11], 0); // the 12th slot never read
        // The same body with a 3611 in inventory slot 5: [1] forced to 1.
        let mut inv = [(0i32, 0i32, 0u8); 58];
        inv[5] = (3611, 1, 0);
        let file = read_player_bytes(&body_205(inv)).unwrap();
        assert_eq!(file.builder_acc_status[0], 1);
        assert_eq!(file.builder_acc_status[1], 1);
        assert_eq!(file.inventory[5], (3611, 1, 0));
    }

    /// W4-f44 ph3: spawn points round-trip in order, the write emits the
    /// records then the -1 sentinel, and the 200-record cap holds.
    #[test]
    fn the_spawn_points_round_trip_with_the_sentinel() {
        let points = vec![
            (100, 200, 7, "Alpha".to_string()),
            (0, 0, 0, String::new()), // an empty world name still rides
            (4000, 1200, 3, "Beta".to_string()),
        ];
        let written = PlayerFileWrite { spawn_points: points.clone(), ..sample() };
        let plain = serialize_plaintext(&written);
        // The spawn block starts at 2402 + 352 buffs = 2754.
        let mut r = Reader::new(&plain);
        r.skip(2754).unwrap();
        assert_eq!(r.i32().unwrap(), 100);
        assert_eq!(r.i32().unwrap(), 200);
        assert_eq!(r.i32().unwrap(), 7);
        assert_eq!(r.cs_string().unwrap(), "Alpha");
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.cs_string().unwrap(), "");
        assert_eq!(r.i32().unwrap(), 4000);
        assert_eq!(r.i32().unwrap(), 1200);
        assert_eq!(r.i32().unwrap(), 3);
        assert_eq!(r.cs_string().unwrap(), "Beta");
        assert_eq!(r.i32().unwrap(), -1); // the sentinel `:55604`
        let file = read_player_bytes(&plain).unwrap();
        assert_eq!(file.spawn_points, points);
        // The 200 cap: record 201 never reaches the file (`:55600`).
        let many: Vec<_> = (0..205).map(|i| (i, i, 0, format!("W{i}"))).collect();
        let written = PlayerFileWrite { spawn_points: many.clone(), ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.spawn_points.len(), 200);
        assert_eq!(file.spawn_points[199], many[199]);
        // A fresh write is the lone sentinel (golden parity).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(fresh.spawn_points.is_empty());
    }

    /// W4-f44 ph3: buffs round-trip through the compaction read and the
    /// padded write; `Main.buffNoSave` types zero on write; an over-long
    /// list truncates to maxBuffs = 44 (the C# array bound).
    #[test]
    fn the_buffs_round_trip_compacted_and_no_save_types_zero() {
        // Interleaved zero padding: the read compaction keeps only the live
        // pairs in file order (`:56313-56322`).
        let buffs = vec![(26, 3600), (113, 60), (1, 999)];
        let written = PlayerFileWrite { buffs: buffs.clone(), ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.buffs, buffs);
        // A no-save type (20, `Main.cs:9255-9355`) writes (0, 0) тАФ the read drops
        // it via the zero-type compaction; its neighbours survive.
        let written = PlayerFileWrite { buffs: vec![(26, 60), (20, 500), (113, 7)], ..sample() };
        let plain = serialize_plaintext(&written);
        // The buffs start at 2402 (24 + 87 header + 120 + 60 + 580 + 50 +
        // 1080 + 400 + 1 vault).
        let mut r = Reader::new(&plain);
        r.skip(2402).unwrap();
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (26, 60));
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 0)); // no-save 20
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (113, 7));
        let file = read_player_bytes(&plain).unwrap();
        assert_eq!(file.buffs, vec![(26, 60), (113, 7)]);
        // `Main.buffNoSave`: the explicit block (`Main.cs:9255-9355`), the
        // 173..=181 range (`:9356-9359`) and the mount loop (`:9492-9499`).
        // The expectation is the C# table, hand-transcribed — NOT
        // `buff_no_save` called on itself (a15-tw05-6).
        for id in [
            20, 22, 28, 30, 38, 80, 120, 139, 172, 173, 177, 181, 182, 90, 118, 384, 385,
        ] {
            assert!(buff_no_save(id), "buff {id} is in Main.buffNoSave");
        }
        // `Main.cs:9346`: `buffNoSave[385] = true` (the explicit tail block,
        // `:9346-9355`). The range's neighbours outside every table stay
        // savable. In-range ids only: `Main.buffNoSave` is `bool[BuffID.Count]`
        // with Count = 401 (`BuffID.cs:973`), so the C# would throw
        // IndexOutOfRange on an id >= 401 (c1458).
        for id in [0, 1, 26, 169, 183, 396] {
            assert!(!buff_no_save(id), "buff {id} is NOT in Main.buffNoSave");
        }
        // Over-long list: only the first 44 slots exist (`:55587`). Fifty
        // VALID savable BuffIDs (1..401 = `BuffID.Count`, none in
        // `Main.buffNoSave`): C# `Serialize` indexes `Main.buffNoSave[buffType]`
        // (`Player.cs:55589`), so an id >= 401 throws IndexOutOfRange (c1458).
        let valid: [i32; 50] = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 25, 26, 27,
            32, 33, 36, 40, 41, 42, 45, 49, 50, 51, 52, 53, 54, 55, 56, 57, 61, 65, 66, 71, 73,
            74, 75, 76, 77, 78, 79,
        ];
        let long: Vec<(i32, i32)> = valid.iter().enumerate().map(|(i, &id)| (id, i as i32)).collect();
        let written = PlayerFileWrite { buffs: long.clone(), ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.buffs.len(), 44);
        assert_eq!(file.buffs[43], long[43]);
    }

    /// W4-f44 ph3: the piggy bank / safe / forge slots round-trip, the write
    /// span is byte-faithful at the `:55561-55578` offsets, and an over-count
    /// id airs id+prefix while the stack rides (no desync).
    #[test]
    fn the_banks_round_trip_and_stay_byte_faithful() {
        let mut bank = [(0i32, 0i32, 0u8); 40];
        bank[0] = (757, 1, 81); // a prefixed sword
        bank[39] = (2, 999, 0); // dirt at the last slot
        let mut bank2 = [(0i32, 0i32, 0u8); 40];
        bank2[7] = (-15, 3, 0); // a legacy id maps to 3507 on load
        let mut bank3 = [(0i32, 0i32, 0u8); 40];
        bank3[12] = (3507, 1, 57);
        let written = PlayerFileWrite { bank, bank2, bank3, ..sample() };
        let plain = serialize_plaintext(&written);
        // The bank span: 24 prologue + 87 header + 120 armor + 60 dye +
        // 580 inventory + 50 misc = 921; 3 x 40 x 9 = 1080 bytes.
        let mut r = Reader::new(&plain);
        r.skip(921).unwrap();
        for (id, stack, prefix) in bank.iter().chain(bank2.iter()).chain(bank3.iter()) {
            assert_eq!(r.i32().unwrap(), *id);
            assert_eq!(r.i32().unwrap(), *stack);
            assert_eq!(r.u8().unwrap(), *prefix);
        }
        // bank4 (all-air here) follows immediately.
        assert_eq!(r.take(10).unwrap(), &[0; 10]);
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.bank, bank);
        assert_eq!(file.bank2[7], (3507, 3, 0), "the legacy -15 maps to 3507 (D3-8)");
        assert_eq!(file.bank3, bank3);
        // An over-count id airs id+prefix, the stack rides (`SetDefaults`
        // `Item.cs:40853-40864` then `Prefix` no-ops on air `:509-512`); the
        // later slots stay aligned.
        let mut over = [(0i32, 0i32, 0u8); 40];
        over[0] = (ITEM_ID_COUNT + 5, 42, 9);
        over[1] = (8, 99, 0);
        let written = PlayerFileWrite { bank: over, ..sample() };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(file.bank[0], (0, 42, 0));
        assert_eq!(file.bank[1], (8, 99, 0));
        assert_eq!(file.bank3, [(0, 0, 0); 40]);
    }

    /// W4-g89 — `usedAegisFruit` round-trips through the vanilla `Serialize`
    /// slot (`Player.cs:55505` write / `:55980` read, the 260+ unlock block's
    /// SECOND bool): the permanent unlock survives a .plr save + load, and
    /// the surrounding five unlock bools stay aligned (the inventory and
    /// favourites after the block read unchanged).
    #[test]
    fn w4_g89_the_aegis_fruit_unlock_round_trips_the_plr() {
        let written = PlayerFileWrite {
            used_aegis_fruit: true,
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = read_player_bytes(&cbc_decrypt(&bytes)).expect("the unlock file reads");
        assert!(file.used_aegis_fruit, "the :55505 bool survived");
        // The walk stayed aligned through the unlock block — the fields
        // AFTER it match the sample's.
        assert_eq!(file.inventory, sample().inventory);
        assert_eq!(file.inv_favorites, sample().inv_favorites);
        // The fresh sample writes false and reads false.
        let plain_file =
            read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(!plain_file.used_aegis_fruit);
    }

    /// W4-g89 — `usedGummyWorm` round-trips through its `Serialize` slot
    /// (`Player.cs:55508` write / `:55983` read, the 260+ unlock block's
    /// FIFTH bool — after usedAegisCrystal/usedAegisFruit/usedArcaneCrystal/
    /// usedGalaxyPearl). The walk stays aligned: the Aegis Fruit bool before
    /// it and the inventory/favourites after the block read unchanged.
    #[test]
    fn w4_g89_the_gummy_worm_unlock_round_trips_the_plr() {
        let written = PlayerFileWrite {
            used_gummy_worm: true,
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = read_player_bytes(&cbc_decrypt(&bytes)).expect("the unlock file reads");
        assert!(file.used_gummy_worm, "the :55508 bool survived");
        assert!(!file.used_aegis_fruit, "the second bool stayed false");
        assert_eq!(file.inventory, sample().inventory);
        assert_eq!(file.inv_favorites, sample().inv_favorites);
        // Both flags together: the block's two kept bools are independent.
        let both = PlayerFileWrite {
            used_aegis_fruit: true,
            used_gummy_worm: true,
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&both))).unwrap();
        assert!(file.used_aegis_fruit && file.used_gummy_worm);
        // The fresh sample writes false and reads false.
        let plain_file =
            read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(!plain_file.used_gummy_worm);
    }

    /// W4-g89c — `usedAmbrosia` round-trips through its `Serialize` slot
    /// (`Player.cs:55509` write / `:55984` read, the 260+ unlock block's
    /// SIXTH and LAST bool). The walk stays aligned through the whole
    /// block: the two kept bools before it and the inventory/favourites
    /// after read unchanged.
    #[test]
    fn w4_g89c_the_ambrosia_unlock_round_trips_the_plr() {
        let written = PlayerFileWrite {
            used_ambrosia: true,
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = read_player_bytes(&cbc_decrypt(&bytes)).expect("the unlock file reads");
        assert!(file.used_ambrosia, "the :55509 bool survived");
        assert!(!file.used_aegis_fruit && !file.used_gummy_worm);
        assert_eq!(file.inventory, sample().inventory);
        assert_eq!(file.inv_favorites, sample().inv_favorites);
        // All three kept flags together: independent bools in block order.
        let all = PlayerFileWrite {
            used_aegis_fruit: true,
            used_gummy_worm: true,
            used_ambrosia: true,
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&all))).unwrap();
        assert!(file.used_aegis_fruit && file.used_gummy_worm && file.used_ambrosia);
        // The fresh sample writes false and reads false.
        let plain_file =
            read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(!plain_file.used_ambrosia);
    }

    /// W4-g89i — `usedAegisCrystal` round-trips through its `Serialize` slot
    /// (`Player.cs:55504` write / `:55979` read, the 260+ unlock block's
    /// FIRST bool — previously hardcoded false). The walk stays aligned:
    /// the fruit bool after it and the inventory/favourites read unchanged.
    #[test]
    fn w4_g89i_the_aegis_crystal_unlock_round_trips_the_plr() {
        let written = PlayerFileWrite {
            used_aegis_crystal: true,
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = read_player_bytes(&cbc_decrypt(&bytes)).expect("the unlock file reads");
        assert!(file.used_aegis_crystal, "the :55504 bool survived");
        assert!(!file.used_aegis_fruit && !file.used_gummy_worm && !file.used_ambrosia);
        assert_eq!(file.inventory, sample().inventory);
        assert_eq!(file.inv_favorites, sample().inv_favorites);
        // All four kept flags together: independent bools in block order
        // (crystal FIRST, then fruit/gummy/ambrosia).
        let all = PlayerFileWrite {
            used_aegis_crystal: true,
            used_aegis_fruit: true,
            used_gummy_worm: true,
            used_ambrosia: true,
            ..sample()
        };
        let file = read_player_bytes(&cbc_decrypt(&write_player_bytes(&all))).unwrap();
        assert!(
            file.used_aegis_crystal
                && file.used_aegis_fruit
                && file.used_gummy_worm
                && file.used_ambrosia
        );
        // The fresh sample writes false and reads false.
        let plain_file =
            read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(!plain_file.used_aegis_crystal);
    }

    /// The 322+ armour/dye favourited bytes are version-gated on read: a
    /// vanilla file below 322 carries no favourited bool per armour/dye pair,
    /// a >= 322 one does тАФ the walk must stay aligned either way.
    #[test]
    fn the_armor_and_dye_favorites_are_version_gated() {
        // The port's own release-329 file carries the 30 favourited bytes.
        let bytes = write_player_bytes(&sample());
        let plain = cbc_decrypt(&bytes);
        assert_eq!(
            i32::from_le_bytes(plain[..4].try_into().unwrap()),
            329,
            "InternalSavePlayerFile:55461 writes binaryWriter.Write(329)"
        );
        let file = match read_player_bytes(&plain) {
            Ok(f) => f,
            Err(e) => panic!("read err: {e:?}"),
        };
        assert_eq!(file.inventory[1], (3, 50, 0));
        // The same body restamped at 321 (below the favourite gate) with the
        // 30 armour/dye favourited bytes stripped must read to the same state.
        let mut r = Reader::new(&plain);
        r.skip(24).unwrap(); // version + FileMetadata
        let name = r.cs_string().unwrap();
        let mut w = Writer::new();
        w.i32(321);
        w.bytes(&plain[4..24]);
        w.cs_string(&name);
        // difficulty..hairDye: 1 + 8 + 4 + 1 = 14 bytes; then the 283+ team
        // byte is absent at 321? No тАФ 321 >= 283, so keep it: 15 bytes.
        let head = r.take(15).unwrap();
        w.bytes(head);
        // hide BitsBytes (2) + hideMisc (1) + skinVariant (1) + stats (16) +
        // the unlock block: 12 bools incl. the 324 slot? 321 < 324 тАФ strip it.
        w.bytes(r.take(2 + 1 + 1 + 16).unwrap());
        // extra, bt1, bt2, bread (4 bools) тАФ then the 324 dead bool is absent
        // at 321, then the six unlocks + dd2 (7 bools).
        w.bytes(r.take(4).unwrap());
        r.u8().unwrap(); // drop the 324 dead bool
        w.bytes(r.take(7).unwrap());
        // tax + deaths + colours: 12 + 21 bytes.
        w.bytes(r.take(12 + 21).unwrap());
        // armour 20 x (id, prefix[, fav]) + dye 10 x (id, prefix[, fav]):
        // strip the favourited byte of each pair.
        for _ in 0..30 {
            w.bytes(r.take(5).unwrap());
            r.u8().unwrap();
        }
        // The rest (inventory onward) is identical UP TO the loadouts: the
        // three EquipmentLoadouts also carry a favourited byte per item at
        // >= 322 (`EquipmentLoadout.Deserialize:51`/`:55`), so a genuine 321
        // file has none of those 90 bytes either тАФ strip them too.
        // inventory 58 x 10 + misc 5 x 10 + banks 120 x 9 + bank4 40 x 10 +
        // vault 1 + buffs 352 + spawn sentinel 4 + hbLocked 1 + hideInfo 13 +
        // angler 4 + dpad 16 + builder 48 + bartender 4 + dead 1 + stamp 8 +
        // golfer 4 + tracker flag 1 + tracker count 4 + temp bits 1 +
        // powers 16 + supercart 1 + loadout idx 4 = 2593 bytes to the loadouts.
        w.bytes(r.take(2593).unwrap());
        for _ in 0..3 {
            for _ in 0..30 {
                w.bytes(r.take(9).unwrap()); // (type, stack, prefix), no fav
                r.u8().unwrap(); // drop the loadout favourited byte
            }
            w.bytes(r.take(10).unwrap()); // Hide[10]
        }
        // voice + refunds + dialogues are identical.
        w.bytes(r.take(plain.len() - r.pos()).unwrap());
        let lo = w.into_inner();
        let file321 = match read_player_bytes(&lo) {
            Ok(f) => f,
            Err(e) => panic!("read err: {e:?}"),
        };
        assert_eq!(file321.name, file.name);
        assert_eq!(file321.inventory, file.inventory);
        assert_eq!(file321.inv_favorites, file.inv_favorites);
    }

    /// S1-J-5 golden layout: the plaintext through `hideInfo` matches the
    /// C# `Serialize` field order byte-for-byte at the documented offsets
    /// (`Player.cs:55475-55616`), with every unmodelled field at its fresh
    /// default. The inventory is the sample's; everything else is pinned.
    #[test]
    fn golden_layout_through_hide_info() {
        let plain = serialize_plaintext(&sample());
        // prologue: i32 release, u64 magic, u32 revision, u64 favorites.
        assert_eq!(&plain[0..4], &329i32.to_le_bytes()); // `Player.cs:55461`
        assert_eq!(
            u64::from_le_bytes(plain[4..12].try_into().unwrap()),
            FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56)
        );
        assert_eq!(&plain[12..16], &[0; 4]);
        assert_eq!(&plain[16..24], &[0; 8]);
        let mut r = Reader::new(&plain);
        r.skip(24).unwrap();
        assert_eq!(r.cs_string().unwrap(), "Belsin"); // `:55475`
        assert_eq!(r.u8().unwrap(), 0); // difficulty `:55476`
        assert_eq!(r.u64().unwrap(), 0); // playtime `:55477`
        assert_eq!(r.i32().unwrap(), 0); // hair `:55478`
        assert_eq!(r.u8().unwrap(), 0); // hairDye `:55479`
        assert_eq!(r.u8().unwrap(), 0); // team `:55480`
        assert_eq!(r.u8().unwrap(), 0); // hideVisible[0..8] `:55481-55486`
        assert_eq!(r.u8().unwrap(), 0); // hideVisible[8..10] `:55487-55492`
        assert_eq!(r.u8().unwrap(), 0); // hideMisc `:55493`
        assert_eq!(r.u8().unwrap(), 0); // skinVariant `:55494`
        assert_eq!(r.i32().unwrap(), 100); // statLife `:55495`
        assert_eq!(r.i32().unwrap(), 100); // statLifeMax `:55496`
        assert_eq!(r.i32().unwrap(), 20); // statMana `:55497`
        assert_eq!(r.i32().unwrap(), 20); // statManaMax `:55498`
        for _ in 0..12 {
            // `:55499-55510`: extra, torch pair, bread, dead-324, 6 unlocks, dd2.
            assert_eq!(r.u8().unwrap(), 0);
        }
        assert_eq!(r.i32().unwrap(), 0); // taxMoney `:55511`
        assert_eq!(r.i32().unwrap(), 0); // deathsPVE `:55512`
        assert_eq!(r.i32().unwrap(), 0); // deathsPVP `:55513`
        for expected in [
            [215, 90, 55],
            [255, 125, 90],
            [105, 90, 75],
            [175, 165, 140],
            [160, 180, 215],
            [255, 230, 175],
            [160, 105, 60],
        ] {
            assert_eq!(r.take(3).unwrap(), expected); // `:55514-55534`
        }
        for _ in 0..20 {
            // armor `:55535-55540`: (0, 0, false).
            assert_eq!(r.i32().unwrap(), 0);
            assert_eq!(r.u8().unwrap(), 0);
            assert_eq!(r.u8().unwrap(), 0);
        }
        for _ in 0..10 {
            // dye `:55541-55546`.
            assert_eq!(r.i32().unwrap(), 0);
            assert_eq!(r.u8().unwrap(), 0);
            assert_eq!(r.u8().unwrap(), 0);
        }
        let sample = sample();
        for (i, (id, stack, prefix)) in sample.inventory.iter().enumerate() {
            // inventory `:55547-55553`.
            assert_eq!(r.i32().unwrap(), *id);
            assert_eq!(r.i32().unwrap(), *stack);
            assert_eq!(r.u8().unwrap(), *prefix);
            assert_eq!(r.u8().unwrap(), u8::from(sample.inv_favorites & (1 << i) != 0));
        }
        for _ in 0..5 {
            // miscEquips/miscDyes `:55554-55560`: (0, 0, 0, 0).
            assert_eq!(r.take(10).unwrap(), &[0; 10]);
        }
        // banks 1-3 `:55561-55578`: 120 x (0, 0, 0) = 1080 zero bytes.
        assert_eq!(r.take(1080).unwrap(), vec![0u8; 1080].as_slice());
        for _ in 0..40 {
            // bank4 `:55579-55585`: (0, 0, 0, false) = 10 zero bytes.
            assert_eq!(r.take(10).unwrap(), &[0; 10]);
        }
        assert_eq!(r.u8().unwrap(), 0); // voidVaultInfo `:55586`
        // --- increment 2: buffs through hideInfo (`:55587-55616`) ---------
        // buffs `:55587-55599`: 44 (maxBuffs, `:1492`) x (0, 0) pairs.
        assert_eq!(r.take(44 * 8).unwrap(), vec![0u8; 44 * 8].as_slice());
        // spawn points `:55600-55611`: fresh spN[0] == null (`:2472`) writes
        // the -1 sentinel and breaks тАФ exactly one i32.
        assert_eq!(r.i32().unwrap(), -1);
        // hbLocked `:55612`: false (`:1420`).
        assert_eq!(r.u8().unwrap(), 0);
        // hideInfo[13] `:55613-55616`: fresh bool[13] (`:798`), all false.
        assert_eq!(r.take(13).unwrap(), &[0; 13]);
        // --- increment 3: the Serialize tail (`:55617-55656`) -------------
        assert_eq!(r.i32().unwrap(), 0); // anglerQuestsFinished `:55617`
        assert_eq!(r.take(16).unwrap(), &[0xFF; 16]); // DpadRadial -1 x4 `:55618-55621`
        assert_eq!(r.i32().unwrap(), 1); // builderAccStatus[0] `:56819`
        assert_eq!(r.take(44).unwrap(), &[0; 44]); // builderAccStatus[1..12]
        assert_eq!(r.i32().unwrap(), 0); // bartenderQuestLog `:55626`
        assert_eq!(r.u8().unwrap(), 0); // dead `:55627` (no respawnTimer)
        assert_eq!(r.u64().unwrap(), 0); // the sample's last_saved_binary `:55632`
        assert_eq!(r.i32().unwrap(), 0); // golferScoreAccumulated `:55634`
        assert_eq!(r.u8().unwrap(), 0); // creativeTracker flag `:55635`
        assert_eq!(r.i32().unwrap(), 0); // sacrifice count
        assert_eq!(r.u8().unwrap(), 0); // temp-slot BitsByte `:55636`
                                        // creative powers `:55637`: (true, 5, false) (true, 11, true)
                                        // (true, 14, 0.5f) then the false terminator. far_placement is
                                        // true after ResetDataForNewPlayer (`CreativePowers.cs:740`,
                                        // `:131-137`; `CreativePowerManager.cs:239-249`; c1446).
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.u16().unwrap(), 5);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.u16().unwrap(), 11);
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.u16().unwrap(), 14);
        assert_eq!(r.f32().unwrap(), 0.5); // Reset -> _sliderDefaultValue 0.5f
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.u8().unwrap(), 2); // superCart BitsByte `:55638-55642`
        assert_eq!(r.i32().unwrap(), 0); // CurrentLoadoutIndex `:55643`
        for _ in 0..3 {
            // EquipmentLoadout.Serialize `:55644-55647`: 30 x 10 zero bytes
            // + Hide[10] false = 310 zero bytes per loadout.
            assert_eq!(r.take(310).unwrap(), vec![0u8; 310].as_slice());
        }
        assert_eq!(r.u8().unwrap(), 1); // voiceVariant `:55648` (ctor `:56772`)
        assert_eq!(r.f32().unwrap(), 0.0); // voicePitchOffset `:55649`
        assert_eq!(r.i32().unwrap(), 0); // refunds `:55650`
        assert_eq!(r.i32().unwrap(), 0); // dialogues `:55651-55656`
        assert_eq!(r.pos(), plain.len());
        // The C#-written fixture (tools/WldFixtureHarness, real Serialize)
        // is byte-identical to the port over the owned tail block. In the
        // fixture the buffs start at 2402 (24 prologue + 87 header + 120
        // armor + 60 dye + 580 inventory + 50 misc + 1080 banks + 400 bank4
        // + 1 vault) and hideInfo ends at 2772 (+ 352 buffs + 4 sentinel
        // + 1 hbLocked + 13 hideInfo).
        let fixture = golden_plaintext();
        // buffs..hideInfo 370 + angler 4 + dpad 16 + builder 48 + bartender 4
        // + dead 1 + timestamp 8 + golfer 4 + tracker 5 + temp slots 1
        // + powers 16 + supercart 1 + loadout idx 4 + loadouts 930 + voice 5
        // + refunds 4 + dialogues 4 = 1425.
        let tail_len = 370 + 4 + 16 + 48 + 4 + 1 + 8 + 4 + 5 + 1 + 16 + 1 + 4 + 930 + 5 + 4 + 4;
        let mut port_tail = plain[plain.len() - tail_len..].to_vec();
        assert_eq!(port_tail.len(), 1425);
        // The one unowned field: the sample's timestamp is 0, the fixture's
        // is the pinned FixtureClock тАФ splice the fixture's 8 bytes in at
        // tail offset 443 (370 buffs..hideInfo + 4 angler + 16 dpad +
        // 48 builder + 4 bartender + 1 dead) before comparing.
        port_tail[443..451].copy_from_slice(&fixture[2845..2853]);
        assert_eq!(
            port_tail.as_slice(),
            &fixture[2402..3827],
            "buffs..dialogues byte parity with the C# fixture"
        );
    }

    /// S1-J-5 inc3: with the fixture's player values and the harness's pinned
    /// clock, the port's writer reproduces the normalized C# `golden.plr`
    /// plaintext byte-for-byte (release 329, far_placement true, spawn_rate
    /// 0.5f) and its PKCS7 envelope (13 bytes of 0x0D, `FlushFinalBlock`,
    /// `Player.cs:55465`). The envelope is checked against an AES-128-CBC
    /// reference computed in the test from `Aes128` directly, NOT by
    /// re-running the production `cbc_encrypt` (c13938).
    #[test]
    fn golden_plr_writer_matches_the_csharp_fixture_byte_for_byte() {
        // The harness's player (tools/WldFixtureHarness/Program.cs:289-307).
        let mut inventory = [(0i32, 0i32, 0u8); 58];
        inventory[0] = (3507, 1, 0); // copper shortsword
        inventory[1] = (3509, 1, 0); // copper pickaxe
        inventory[2] = (3506, 1, 0); // copper axe
        inventory[3] = (2, 50, 0); // dirt x50, favorited
        let file = PlayerFileWrite {
            name: "Golden".into(),
            difficulty: 0,
            skin_variant: 0,
            hair: 1,
            life: 100,
            life_max: 100,
            mana: 20,
            mana_max: 20,
            ate_artisan_bread: false, // the harness player never ate one
            // The harness player used no shimmer items either (the golden
            // fixture's unlock block is all false).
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
            inv_favorites: 1 << 3,
            used_aegis_fruit: false, // the harness player used no upgrade
            // FixtureClock.UtcNow.ToBinary() (Shims/FixtureClock.cs):
            // 2026-11-18T00:00:00Z, DateTimeKind.Utc тЖТ kind bits 01, no
            // offset: ticks 639305568000000000 | 0x4000000000000000.
            last_saved_binary: 0x48DF_4506_E391_C000,
            // The harness's player is fresh тАФ the per-player tail stays at
            // the vanilla defaults (all-air loadouts/bank4, vault off, no
            // research), which is what the C# fixture wrote.
            ..Default::default()
        };
        let plain = serialize_plaintext(&file);
        let fixture_raw = include_bytes!("../../../assets/test/golden.plr");
        let fixture = golden_plaintext();
        assert_eq!(plain.len(), 3827, "the full Serialize plaintext length");
        assert_eq!(
            plain.as_slice(),
            &fixture[..3827],
            "the full plaintext matches the C# Serialize (release prologue normalised to 329)"
        );
        // The envelope: PKCS7 with n = 16 - 3827 % 16 = 13.
        assert_eq!(
            &fixture[3827..],
            &[13u8; 13][..],
            "the fixture carries real PKCS7 padding"
        );
        let written = write_player_bytes(&file);
        assert_eq!(written.len(), fixture_raw.len());
        // Independent reference envelope: PKCS7 pad (13 x 0x0D) + AES-128-CBC
        // with IV = key, computed here straight from `Aes128` rather than
        // through `cbc_encrypt` (which is code under test), so the check is
        // not a restatement of `write_player_bytes` (c13938).
        let mut padded = fixture[..3827].to_vec();
        padded.extend_from_slice(&[13u8; 13]);
        let reference = {
            let cipher = Aes128::new((&ENCRYPTION_KEY).into());
            let mut out = vec![0u8; padded.len()];
            let mut prev = ENCRYPTION_KEY;
            for (i, chunk) in padded.chunks_exact(16).enumerate() {
                let mut block = Block::clone_from_slice(chunk);
                for (b, p) in block.iter_mut().zip(prev.iter()) {
                    *b ^= *p;
                }
                cipher.encrypt_block(&mut block);
                out[i * 16..(i + 1) * 16].copy_from_slice(&block);
                prev.copy_from_slice(&block);
            }
            out
        };
        assert_eq!(
            written.as_slice(),
            reference.as_slice(),
            "the encrypted .plr matches the normalized C# fixture plaintext under an independent AES-CBC/PKCS7 reference"
        );
        // And it reads back through the full Deserialize walk.
        let read = read_player_bytes(&cbc_decrypt(&written)).expect("the full-tail file must read");
        assert_eq!(read.name, "Golden");
        assert_eq!(read.inventory[3], (2, 50, 0));
        assert_eq!(read.inv_favorites, 1 << 3);
    }

    /// W4-g90: `ateArtisanBread` round-trips through the release-329
    /// sections — the write at `:55502`, the read at `:55969` (gate 256).
    /// The permanent 5326 unlock survives a `.plr` save/load.
    #[test]
    fn the_artisan_bread_bool_survives_a_save_and_a_load() {
        let written = PlayerFileWrite {
            ate_artisan_bread: true,
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = read_player_bytes(&cbc_decrypt(&bytes)).expect("the bread file must read");
        assert!(file.ate_artisan_bread, "the flag at `:55969` reads back");
        // The default sample carries false (the ctor, `:56804`).
        let plain = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample())))
            .expect("the plain file must read");
        assert!(!plain.ate_artisan_bread);
    }

    /// W4-g90 lane 7: the five shimmer unlocks round-trip through the
    /// release-329 sections — the writes at `:55504-55509` (the fruit slot
    /// `:55505` stays the g89 lane's false), the reads at `:55979-55984`
    /// (gate 260). The walk stays aligned: the inventory past the block
    /// reads back unchanged.
    #[test]
    fn w4_g90_the_shimmer_unlock_bools_survive_a_save_and_a_load() {
        let written = PlayerFileWrite {
            used_aegis_crystal: true,
            used_arcane_crystal: true,
            used_galaxy_pearl: true,
            used_gummy_worm: true,
            used_ambrosia: true,
            ..sample()
        };
        let bytes = write_player_bytes(&written);
        let file = read_player_bytes(&cbc_decrypt(&bytes)).expect("the unlock file must read");
        assert!(file.used_aegis_crystal, "`:55979` reads back");
        assert!(file.used_arcane_crystal, "`:55981`");
        assert!(file.used_galaxy_pearl, "`:55982`");
        assert!(file.used_gummy_worm, "`:55983`");
        assert!(file.used_ambrosia, "`:55984`");
        // The walk alignment: the slot past the unlock block is untouched.
        assert_eq!(file.inventory[1], (3, 50, 0));
        // The default sample carries all false (the ctor `:56805-56810`).
        let plain = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample())))
            .expect("the plain file must read");
        assert!(!plain.used_aegis_crystal);
        assert!(!plain.used_arcane_crystal);
        assert!(!plain.used_galaxy_pearl);
        assert!(!plain.used_gummy_worm);
        assert!(!plain.used_ambrosia);
    }

    /// PKCS7 itself: the pad is 1..16 bytes of value n, and an aligned
    /// plaintext gains a FULL block of 0x10 (`RijndaelManaged` default,
    /// `Player.cs:55457`; `FlushFinalBlock`, `:55465`).
    #[test]
    fn the_write_envelope_is_pkcs7() {
        for len in [0usize, 1, 15, 16, 17, 31, 32, 3827] {
            let data = vec![0xABu8; len];
            let enc = cbc_encrypt(&data);
            let dec = cbc_decrypt(&enc);
            let n = 16 - len % 16;
            assert_eq!(dec.len(), len + n);
            assert_eq!(&dec[..len], &data[..]);
            assert_eq!(&dec[len..], vec![n as u8; n].as_slice());
        }
    }

    /// The port's own S1-J-5 increment-1 files (stamped 326 by the
    /// pre-`6e93ec74a` writer, ending at `voidVaultInfo`, no buffs tail) still
    /// load through the retry in `read_player_bytes`.
    #[test]
    fn the_increment_one_files_still_load() {
        // The increment-1 layout is the current one minus the final 1425
        // bytes (the 370-byte buffs..hideInfo block + the 1055-byte inc3 tail).
        // The pre-`6e93ec74a` port writer (inc1 `1d64ade22`: `const RELEASE =
        // 326`, `padded.resize(aligned, 0)`) zero-padded to the 16-byte
        // alignment, so reproduce that REAL on-disk shape — a 326 header and
        // the legacy zero-pad envelope at the cut (c13890/c13891).
        let mut plain = serialize_plaintext(&sample());
        plain[..4].copy_from_slice(&326i32.to_le_bytes());
        let inc1 = cbc_decrypt(&cbc_encrypt_legacy(&plain[..plain.len() - 1425]));
        let file = match read_player_bytes(&inc1) {
            Ok(f) => f,
            Err(e) => panic!("inc1 read err: {e:?}"),
        };
        assert_eq!(file.name, "Belsin");
        assert_eq!(file.inventory, sample().inventory);
        assert_eq!(file.inv_favorites, sample().inv_favorites);
        assert_eq!(file.life_max, 100);
    }

    /// The port's own S1-J-5 increment-2 files (stamped 326 by the
    /// pre-`6e93ec74a` writer, ending at `hideInfo`, no angler/loadouts tail)
    /// still load through the depth-2 retry in `read_player_bytes`.
    #[test]
    fn the_increment_two_files_still_load() {
        // The increment-2 layout is the current one minus the final 1055
        // bytes (the inc3 Serialize tail, `:55617-55656`). The old writer
        // stamped 326 and zero-padded (`cbc_encrypt_legacy`), so feed that
        // envelope (c13890/c13891), not a re-wrapped PKCS7 one.
        let mut plain = serialize_plaintext(&sample());
        plain[..4].copy_from_slice(&326i32.to_le_bytes());
        let inc2 = cbc_decrypt(&cbc_encrypt_legacy(&plain[..plain.len() - 1055]));
        let file = match read_player_bytes(&inc2) {
            Ok(f) => f,
            Err(e) => panic!("inc2 read err: {e:?}"),
        };
        assert_eq!(file.name, "Belsin");
        assert_eq!(file.inventory, sample().inventory);
        assert_eq!(file.inv_favorites, sample().inv_favorites);
    }

    /// The port's own pre-S1-J-5 subset files (release 279, truncated after
    /// the inventory, no team/hideMisc/324-bool/armour-favourites) still load
    /// through [`read_legacy_port_subset`].
    ///
    /// This is a PORT-ONLY artifact shape, not a vanilla 279 layout: a real
    /// release-279 file is read for every release >= 119 incl. `hideMisc`
    /// (`Player.cs:55916-55919`), exactly like `body_279` in
    /// `the_voice_pair_round_trips_clamps_and_derives` (a15-tw05-7). Keeping
    /// the two shapes in separate witnesses stops a non-vanilla body being
    /// blessed as one.
    #[test]
    fn the_pre_s1_j_5_port_artifact_279_still_loads() {
        // Rebuild the old writer's exact byte layout (the pre-S1-J-5 shape).
        let s = sample();
        let mut w = Writer::new();
        w.i32(279);
        w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
        w.u32(0);
        w.u64(0);
        w.cs_string(&s.name);
        w.u8(s.difficulty);
        w.u64(0);
        w.i32(s.hair);
        w.u8(0); // hairDye тАФ no team byte at the old shape
        w.bytes(&[0, 0]); // hide BitsBytes тАФ no hideMisc
        w.u8(s.skin_variant);
        w.i32(s.life);
        w.i32(s.life_max);
        w.i32(s.mana);
        w.i32(s.mana_max);
        for _ in 0..11 {
            w.boolean(false); // extra, torch pair, bread, 6 unlocks, dd2
        }
        w.i32(0);
        w.i32(0);
        w.i32(0);
        for color in [
            s.hair_color,
            s.skin_color,
            s.eye_color,
            s.shirt_color,
            s.undershirt_color,
            s.pants_color,
            s.shoe_color,
        ] {
            w.bytes(&color);
        }
        for _ in 0..30 {
            w.i32(0); // armour + dye pairs, no favourited bool
            w.u8(0);
        }
        for (i, (id, stack, prefix)) in s.inventory.iter().enumerate() {
            w.i32(*id);
            w.i32(*stack);
            w.u8(*prefix);
            w.boolean(s.inv_favorites & (1 << i) != 0);
        }
        // The old writer finalized the subset with its ZERO-pad alignment
        // envelope, so wrap it that way before the byte walk.
        let legacy = cbc_decrypt(&cbc_encrypt_legacy(&w.into_inner()));
        let file = match read_player_bytes(&legacy) {
            Ok(f) => f,
            Err(e) => panic!("legacy read err: {e:?}"),
        };
        assert_eq!(file.name, "Belsin");
        assert_eq!(file.inventory, s.inventory);
        assert_eq!(file.inv_favorites, s.inv_favorites);
        assert_eq!(file.hair_color, s.hair_color);
        assert_eq!(file.shoe_color, s.shoe_color);
        assert_eq!(file.life_max, 100);
    }

    #[test]
    fn the_pre_s1_j_3_port_artifact_type_byte_one_is_rejected() {
        // Pre-S1-J-3 PORT saves stamped the type byte 1 (Map) by mistake.
        // `FileMetadata.Read(reader, FileType.Player)` (`IO/FileMetadata.cs:49-53`,
        // private `Read` `:56-82`) reads the whole 20-byte metadata first
        // (magic, Revision u32, favourite u64) and only then compares Type with
        // expectedType, throwing `FormatException` on any non-Player type
        // (`FileType.Player` is 3, `FileType.cs:8`); a Map-typed body is never
        // a character even when the remaining body validates as the 279 port
        // subset (audit c1449; the old a15-plr03-6 acceptance arm is removed).
        let s = sample();
        let mut w = Writer::new();
        w.i32(279);
        w.u64(FILE_METADATA_MAGIC | (1u64 << 56)); // the old mistaken Map byte
        w.u32(0);
        w.u64(0);
        w.cs_string(&s.name);
        w.u8(s.difficulty);
        w.u64(0);
        w.i32(s.hair);
        w.u8(0);
        w.bytes(&[0, 0]);
        w.u8(s.skin_variant);
        w.i32(s.life);
        w.i32(s.life_max);
        w.i32(s.mana);
        w.i32(s.mana_max);
        for _ in 0..11 {
            w.boolean(false);
        }
        w.i32(0);
        w.i32(0);
        w.i32(0);
        for color in [
            s.hair_color, s.skin_color, s.eye_color, s.shirt_color,
            s.undershirt_color, s.pants_color, s.shoe_color,
        ] {
            w.bytes(&color);
        }
        for _ in 0..30 {
            w.i32(0);
            w.u8(0);
        }
        for (i, (id, stack, prefix)) in s.inventory.iter().enumerate() {
            w.i32(*id);
            w.i32(*stack);
            w.u8(*prefix);
            w.boolean(s.inv_favorites & (1 << i) != 0);
        }
        assert!(matches!(
            read_player_bytes(&cbc_decrypt(&cbc_encrypt_legacy(&w.into_inner()))),
            Err(PlayerFileError::WrongFileType)
        ));
        // A non-279 file with the wrong type byte is rejected too. The full
        // 20-byte metadata is present: C# reads Revision + favourite before
        // comparing the type (`FileMetadata.cs:79-80`, then `:49-53`).
        let mut w2 = Writer::new();
        w2.i32(329); // the 1.4.6.2 release (`Player.cs:55461`) is also non-279
        w2.u64(FILE_METADATA_MAGIC | (1u64 << 56));
        w2.u32(0); // Revision
        w2.u64(0); // IsFavorite
        assert!(matches!(
            read_player_bytes(&w2.into_inner()),
            Err(PlayerFileError::WrongFileType)
        ));
        // A 12-byte header (version + magic only) fails while reading the
        // metadata (EndOfStream -> `Truncated`), before the type comparison:
        // the C# would throw EndOfStreamException in `ReadUInt32` (`:79`).
        let mut short_meta = Writer::new();
        short_meta.i32(329);
        short_meta.u64(FILE_METADATA_MAGIC | (1u64 << 56));
        assert!(matches!(
            read_player_bytes(&short_meta.into_inner()),
            Err(PlayerFileError::Truncated("revision"))
        ));
    }

    #[test]
    fn the_metadata_carries_the_player_type() {
        // `FileMetadata.Write` (`FileMetadata.cs:22-27`): the top byte of the
        // magic word is the FileType — a player file carries 3
        // (`FileType.cs:8`; the port once stamped 1 = Map, S1-J-3).
        // The expected values are numeric LITERALS, not the shared constants:
        // a wrong constant must fail this test, not move with it.
        let bytes = write_player_bytes(&sample());
        let plain = cbc_decrypt(&bytes);
        let magic = u64::from_le_bytes(plain[4..12].try_into().unwrap());
        assert_eq!((magic >> 56) & 0xFF, 3, "FileType.Player = 3");
        assert_eq!(magic & 0x00FF_FFFF_FFFF_FFFF, 0x0063_6967_6F6C_6572, "\"relogic\"");
    }

    /// a15-tw06-4 — the metadata's revision (u32) and favourite bit (u64)
    /// round-trip: `FileMetadata.Write` writes `Revision` verbatim and
    /// `(IsFavorite.ToInt() & 1)` (`FileMetadata.cs:22-27`), and
    /// `FileMetadata.Read` restores both (`:79-81`). Before this the test only
    /// re-asserted the writer's own constants, so a revision/favourite drop
    /// could not fail.
    #[test]
    fn the_metadata_revision_and_favourite_round_trip() {
        let written = PlayerFileWrite { revision: 7, is_favorite: true, ..sample() };
        let plain = cbc_decrypt(&write_player_bytes(&written));
        assert_eq!(&plain[12..16], &7u32.to_le_bytes()[..], "the revision u32");
        assert_eq!(&plain[16..24], &1u64.to_le_bytes()[..], "the favourite bit");
        let read = read_player_bytes(&plain).expect("the metadata file reads");
        assert_eq!(read.revision, 7);
        assert!(read.is_favorite);
        // A not-favourite file carries 0.
        let written = PlayerFileWrite { revision: 0, is_favorite: false, ..sample() };
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&written))).unwrap();
        assert_eq!(read.revision, 0);
        assert!(!read.is_favorite);
    }

    #[test]
    fn the_caps_clamp_on_read() {
        // LoadPlayer clamps: statLifeMax 500, statManaMax 200, statMana 400
        // (`Player.cs:55943-55958`).
        let mut file = sample();
        file.life_max = 900;
        file.mana_max = 900;
        file.mana = 900;
        let bytes = write_player_bytes(&file);
        let read = read_player_bytes(&cbc_decrypt(&bytes)).unwrap();
        assert_eq!(read.life_max, 500);
        assert_eq!(read.mana_max, 200);
        assert_eq!(read.mana, 400);
    }

    #[test]
    fn the_vanilla_key_is_the_utf16_of_h3y_guyz() {
        // Player.cs:782: `UnicodeEncoding().GetBytes("h3y_gUyZ")` тАФ UTF-16-LE,
        // 8 chars x 2 bytes = the 128-bit key.
        let expected: [u8; 16] = [
            b'h', 0, b'3', 0, b'y', 0, b'_', 0, b'g', 0, b'U', 0, b'y', 0, b'Z', 0,
        ];
        assert_eq!(ENCRYPTION_KEY, expected);
    }

    // --- W4-f44: the per-player payloads (loadouts / void vault / research) --

    /// A file carrying all three per-player payloads round-trips them: the
    /// loadout index + slots (`:55643-55647` / `:56444-56451`), the void
    /// vault's bank4 + info byte (`:55579-55586` / `:56212-56228`) and the
    /// Journey research pairs (`:55635` / `:56420-56423`).
    #[test]
    fn the_per_player_tail_round_trips() {
        let mut file = sample();
        file.current_loadout = 2;
        // 65 = `PrefixID.Warding` (`ID/PrefixID.cs:140`); the accessory table is
        // 62..80 (`PrefixLegacy.cs:58-62`), so `Item.FixAgainstExploit`
        // (`Item.cs:41691-41694`) keeps it (see the 81 case at the end).
        file.loadouts[2].armor[3] = (908, 1, 65, true); // Lava Waders, warding, starred
        file.loadouts[2].dye[0] = (1007, 1, 0, false);
        file.loadouts[2].hide[4] = true;
        file.loadouts[0].armor[0] = (89, 1, 0, false); // a second loadout keeps its own
        file.void_vault_info = 1; // IsVoidVaultEnabled (`Player.cs:3887-3897`)
        file.bank4[0] = (71, 250, 0, true); // copper coins, starred
        file.bank4[39] = (2, 999, 0, false);
        file.research = vec![("Torch".into(), 100), ("DirtBlock".into(), 37)];
        let bytes = write_player_bytes(&file);
        let read = read_player_bytes(&cbc_decrypt(&bytes)).expect("the tail file must read");
        assert_eq!(read.current_loadout, 2);
        assert_eq!(read.loadouts[2].armor[3], (908, 1, 65, true));
        assert_eq!(read.loadouts[2].dye[0], (1007, 1, 0, false));
        assert!(read.loadouts[2].hide[4]);
        assert!(!read.loadouts[2].hide[3]);
        assert_eq!(read.loadouts[0].armor[0], (89, 1, 0, false));
        assert_eq!(read.loadouts[1], LoadoutData::default(), "the untouched loadout stays fresh");
        assert_eq!(read.void_vault_info, 1);
        // `Item.FixAgainstExploit` (`Item.cs:41687-41690`): `if (stack >
        // maxStack) stack = maxStack` — copper coins cap at 100, so the read
        // clamps the file's 250 back to the legal stack (the write emits the
        // raw value, `Player.cs:56212-56228`).
        assert_eq!(read.bank4[0], (71, 100, 0, true));
        assert_eq!(read.bank4[39], (2, 999, 0, false));
        assert_eq!(read.bank4[1], (0, 0, 0, false));
        assert_eq!(read.research, vec![("Torch".into(), 100), ("DirtBlock".into(), 37)]);
        // The card state is unaffected by the tail.
        assert_eq!(read.inventory, file.inventory);
        assert_eq!(read.inv_favorites, file.inv_favorites);
        // An accessory cannot roll a weapon prefix: 81 is `PrefixID.Legendary`
        // (`ID/PrefixID.cs:172`), outside `PrefixLegacy.PrefixesForAccessories`
        // (`PrefixLegacy.cs:58-62`), so `Item.FixAgainstExploit`
        // (`Item.cs:41691-41694`) resets it on load through
        // `EquipmentLoadout.FixLoadedData` (`EquipmentLoadout.cs:94-105`,
        // called from `Player.FixLoadedData`, `Player.cs:56518-56521`).
        let mut weapon_prefix = sample();
        weapon_prefix.loadouts[2].armor[3] = (908, 1, 81, true);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&weapon_prefix))).unwrap();
        // `Item.Prefix(81)` on the Lava Waders (`Item.cs:498-613`): 81's
        // multipliers round back to the item's base damage (-1) with knockBack
        // 0, so `TryGetPrefixStatMultipliersForItem` (`:1058-1073`) rejects it
        // and the load re-rolls on the accessory table (62..80, or 0 via the
        // 1/4 `Next(4)` arm, `:538-568`) — never the 81 that was saved
        // (c13892-c13899).
        let rolled = read.loadouts[2].armor[3].2;
        assert_eq!((read.loadouts[2].armor[3].0, read.loadouts[2].armor[3].3), (908, true));
        assert!(
            rolled == 0 || (62..=80).contains(&rolled),
            "the rejected 81 re-rolls on the accessory table, got {rolled}"
        );
    }

    /// c13904/c13905 — `ItemsSacrificedUnlocksTracker.Load` (`:177-195`):
    /// the loaded pairs land in the `_sacrificeCountByItemPersistentId`
    /// dictionary, so duplicate keys collapse last-wins (first-insertion order
    /// kept) and a known key is re-keyed to the credited item's persistent id
    /// (`:182-193`; `CreativeResearchItemPersistentIdOverride`:
    /// ClosedVoidBag -> VoidLens, `ContentSamples.cs:904-916`).
    #[test]
    fn loaded_research_dedupes_and_canonicalizes_persistent_ids() {
        let mut file = sample();
        file.research = vec![
            ("Torch".into(), 100),
            ("DirtBlock".into(), 10),
            ("ClosedVoidBag".into(), 5), // alias -> VoidLens
            ("Torch".into(), 42),        // duplicate: last wins, slot kept
        ];
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(
            read.research,
            vec![
                ("Torch".into(), 42),
                ("DirtBlock".into(), 10),
                ("VoidLens".into(), 5),
            ]
        );
    }

    /// The write side is byte-faithful: with a non-default tail the plaintext
    /// differs from the fresh file ONLY inside the three payload spans, and
    /// the fresh-default write still reproduces the C# golden fixture
    /// byte-for-byte (the default-value policy holds).
    #[test]
    fn the_tail_write_is_byte_faithful() {
        let fresh = serialize_plaintext(&sample());
        let mut file = sample();
        file.void_vault_info = 1;
        let with_vault = serialize_plaintext(&file);
        assert_eq!(fresh.len(), with_vault.len(), "the info byte swaps in place");
        // voidVaultInfo's offset: hideInfo ends at 2772 (the golden-layout
        // witness), the inc2 tail is 1055 bytes and the buffs..hideInfo block
        // 370 тАФ so the inc1 cut is 2402 and the info byte sits at 2401.
        let diffs: Vec<usize> = fresh
            .iter()
            .zip(with_vault.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(diffs, vec![2401], "exactly the voidVaultInfo byte moved");
        // The read clamp: the writer emits the index RAW (`Player.cs:55643`),
        // and `Utils.Clamp(0, Loadouts.Length-1)` on load (`:56447`) brings an
        // out-of-range value back (a08-f05-2 / a15-plr07-6).
        file = sample();
        file.current_loadout = 9;
        let clamped = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(clamped.current_loadout, 2);
        file.current_loadout = -3;
        let clamped = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(clamped.current_loadout, 0);
    }

    /// Back-compat: the C# golden fixture (a fresh player) reads the tail as
    /// the fresh defaults тАФ all-air loadouts/bank4, vault off, no research тАФ
    /// through the same walk that now captures them.
    #[test]
    fn the_golden_fixture_tail_reads_fresh() {
        let plain = cbc_decrypt(include_bytes!("../../../assets/test/golden.plr"));
        let file = read_player_bytes(&plain).expect("the C# fixture must read");
        assert_eq!(file.current_loadout, 0);
        assert_eq!(file.loadouts, [LoadoutData::default(), LoadoutData::default(), LoadoutData::default()]);
        assert_eq!(file.void_vault_info, 0);
        assert_eq!(file.bank4, [(0, 0, 0, false); 40]);
        assert!(file.research.is_empty());
        // W4-f44 ph2: the equip/dye/hide tails + the powers read fresh too.
        assert_eq!(file.armor, [(0, 0, false); 20]);
        assert_eq!(file.dye, [(0, 0, false); 10]);
        assert_eq!(file.misc, [(0, 0, 0, 0); 5]);
        assert_eq!(file.hide_visible_accessory, [false; 10]);
        assert_eq!(file.hide_misc, 0);
        assert_eq!(file.hide_info, [false; 13]);
        // A Classic fixture (difficulty 0): the loaded (false, false, 0f)
        // is RESET by `LoadToPlayer` (`CreativePowerManager.cs:211-214`).
        assert_eq!(file.powers, CreativePowersSave::default());
        // W4-f44 ph3: the remainder reads fresh too.
        assert_eq!(file.play_time_ticks, 0);
        assert_eq!(file.hair_dye, 0);
        assert_eq!(file.team, 0);
        assert_eq!(file.bank, [(0, 0, 0); 40]);
        assert_eq!(file.bank2, [(0, 0, 0); 40]);
        assert_eq!(file.bank3, [(0, 0, 0); 40]);
        assert!(file.buffs.is_empty());
        assert!(file.spawn_points.is_empty());
        assert_eq!(file.angler_quests_finished, 0);
        assert_eq!(file.dpad_bindings, [-1; 4]);
        assert_eq!(file.builder_acc_status, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(file.bartender_quest_log, 0);
        assert!(!file.dead);
        assert_eq!(file.respawn_timer, 0);
        assert_eq!(file.golfer_score, 0);
        assert_eq!(file.temp_slots, [None; 4]);
        assert_eq!(file.super_cart, 2); // enabled true (`:2038`)
        assert_eq!(file.voice_variant, 1); // the ctor (`:56772`)
        assert_eq!(file.voice_pitch_offset, 0.0);
        assert!(file.refunds.is_empty());
        assert!(file.dialogues.is_empty());
        // The verify-sweep: the header's unlock/counter block reads fresh,
        // and the timestamp's READ side now surfaces the fixture's
        // FixtureClock stamp (the write default stays 0).
        assert!(!file.extra_accessory && !file.hb_locked);
        assert_eq!(file.used_upgrades, [false; 6]);
        assert_eq!((file.tax_money, file.deaths_pve, file.deaths_pvp), (0, 0, 0));
        assert_eq!(file.last_saved_binary, 0x48DF_4506_E391_C000u64 as i64);
    }

    /// Back-compat gates: the port-only shallow retries (inc1 at the vault
    /// byte, inc2 at hideInfo) still load, and carry the sections they reached
    /// тАФ inc1 has bank4 + the vault byte but no research/loadouts; inc2 the
    /// same; the legacy 279 subset has none of the tail.
    #[test]
    fn the_shallow_retries_keep_their_reached_tail() {
        let mut file = sample();
        file.void_vault_info = 1;
        file.bank4[7] = (8, 99, 0, true);
        file.research = vec![("Torch".into(), 100)];
        file.loadouts[1].armor[2] = (90, 1, 0, false);
        file.armor[0] = (89, 81, true);
        file.hide_info[2] = true;
        // W4-f44 ph3: fields before / between / after the two cuts.
        file.team = 2;
        file.bank[3] = (757, 1, 81);
        file.buffs = vec![(26, 3600)];
        file.spawn_points = vec![(100, 200, 7, "Alpha".into())];
        file.angler_quests_finished = 42;
        let plain = serialize_plaintext(&file);
        // D3-2 (review follow-up): `read_player_bytes`'s shim gate requires the
        // ON-DISK envelope, so a bare truncated slice is no longer a file the
        // walk can accept. A release-329 shim requires the real PKCS7 pad at
        // the cut (the zero-pad arm is the port-era 279/326 stamps only,
        // a15-tw06-3), so wrap each cut exactly like a current-writer file
        // would end there.
        // inc1: cut after the voidVaultInfo byte (offset 2402).
        let inc1_plain = cbc_decrypt(&cbc_encrypt(&plain[..2402]));
        let inc1 = read_player_bytes(&inc1_plain).expect("inc1 reads");
        assert_eq!(inc1.void_vault_info, 1);
        assert_eq!(inc1.bank4[7], (8, 99, 0, true));
        assert!(inc1.research.is_empty(), "inc1 never reached the research");
        assert_eq!(inc1.loadouts, [LoadoutData::default(), LoadoutData::default(), LoadoutData::default()]);
        // W4-f44 ph2: the armor/hide BitsBytes sit BEFORE the cut тАФ captured.
        // Armour is NOT prefixable (`Item.CanHavePrefixes`, `Item.cs:487-490`),
        // so the C# load's `netDefaults` + no-op `Prefix(81)` leaves the stored
        // prefix at 0 (`Item.cs:509-512`) — the id/favorited still ride.
        assert_eq!(inc1.armor[0], (89, 0, true));
        assert_eq!(inc1.hide_info, [false; 13], "inc1 never reached hideInfo");
        // W4-f44 ph3: team/bank sit before the cut; buffs/spawn/angler after.
        assert_eq!(inc1.team, 2);
        assert_eq!(inc1.bank[3], (757, 1, 81));
        assert!(inc1.buffs.is_empty(), "inc1 never reached the buffs");
        assert!(inc1.spawn_points.is_empty());
        assert_eq!(inc1.angler_quests_finished, 0);
        // inc2: cut after hideInfo. The fresh layout ends hideInfo at 2772
        // (2402 vault end + 352 buffs + 4 sentinel + 1 hbLocked + 13 hide),
        // but this file carries ONE spawn record before the sentinel:
        // (spX, spY, spI) 12 B + cs_string("Alpha") 6 B = 18 B, so the cut
        // moves to 2772 + 18 = 2790. (It must include the record: the test
        // asserts inc2.spawn_points reads it back.) Wrap it in the same PKCS7
        // envelope as inc1 above.
        let inc2_plain = cbc_decrypt(&cbc_encrypt(&plain[..2790]));
        let inc2 = read_player_bytes(&inc2_plain).expect("inc2 reads");
        assert_eq!(inc2.void_vault_info, 1);
        assert_eq!(inc2.bank4[7], (8, 99, 0, true));
        assert!(inc2.research.is_empty());
        assert_eq!(inc2.loadouts, [LoadoutData::default(), LoadoutData::default(), LoadoutData::default()]);
        assert_eq!(inc2.armor[0], (89, 0, true), "armour prefix airs (non-prefixable)");
        assert!(inc2.hide_info[2], "inc2 reached hideInfo");
        assert_eq!(
            inc2.powers,
            CreativePowersSave::default(),
            "inc2 never reached the powers; the non-Journey reset stands"
        );
        // W4-f44 ph3: buffs + spawn points sit between the cuts тАФ captured;
        // the angler counter sits after the inc2 cut тАФ fresh default.
        assert_eq!(inc2.buffs, vec![(26, 3600)]);
        assert_eq!(inc2.spawn_points, vec![(100, 200, 7, "Alpha".to_string())]);
        assert_eq!(inc2.angler_quests_finished, 0);
    }

    /// An over-count item type in bank4/loadouts airs id+prefix after the
    /// full record is consumed, while the STACK and FAVOURITED ride
    /// (`Item.DeserializeFrom`, `Item.cs:42113-42126` тАФ netDefaults airs,
    /// the stack read overwrites, Prefix no-ops on air, the final
    /// type >= Count check sees type 0 and no-ops; the verify-sweep audit).
    /// The walk stays aligned and the later sections still read.
    #[test]
    fn over_count_tail_items_air_without_desyncing() {
        let mut file = sample();
        file.bank4[0] = (ITEM_ID_COUNT, 5, 0, true); // >= Count тЖТ id+prefix air
        file.loadouts[0].dye[9] = (ITEM_ID_COUNT + 10, 1, 3, true); // тЖТ air
        file.loadouts[2].armor[19] = (89, 1, 0, false); // a real item AFTER the aired one
        file.research = vec![("Torch".into(), 100)];
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.bank4[0], (0, 5, 0, true), "stack + favorited ride the aired slot");
        assert_eq!(read.loadouts[0].dye[9], (0, 1, 0, true));
        assert_eq!(read.loadouts[2].armor[19], (89, 1, 0, false));
        assert_eq!(
            read.research,
            vec![("Torch".into(), 100)],
            "the tail past the loadouts still reads"
        );
    }

    // --- W4-f44 phase 2: the equip/dye tails + the Journey powers -----------

    /// The three equipment tails + the hide flags round-trip: armor[20] /
    /// dye[10] `(type, prefix, favorited)` (`:55535-55546` / `:56032-56063`),
    /// the interleaved misc pairs (`:55554-55560` / `:56146-56170`), the two
    /// hide BitsBytes (`:55481-55492` / `:55895-55907`), hideMisc (`:55493`)
    /// and hideInfo[13] (`:55613-55616` / `:56340-56347`).
    #[test]
    fn the_equip_and_hide_tails_round_trip() {
        let mut file = sample();
        file.armor[0] = (89, 81, true); // armor id/fav; prefix 81 airs on load
        file.armor[19] = (2326, 0, false); // the last slot rides too
        file.dye[0] = (1007, 0, true);
        file.dye[9] = (3041, 0, false);
        file.misc[0] = (3060, 0, 1121, 0); // pet + its dye
        file.misc[4] = (3224, 0, 0, 0); // the hook slot, no dye
        file.hide_visible_accessory =
            [true, false, true, false, false, false, false, true, true, false];
        file.hide_misc = 0b11; // pet + light-pet hidden (`:17445`/`:17454`)
        file.hide_info[0] = true;
        file.hide_info[12] = true;
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        // Armour takes no prefix: `netDefaults` resets it and `Prefix(81)`
        // no-ops (`Item.cs:487-512`), so the loaded prefix is 0.
        assert_eq!(read.armor[0], (89, 0, true));
        assert_eq!(read.armor[19], (2326, 0, false));
        assert_eq!(read.armor[1], (0, 0, false));
        assert_eq!(read.dye[0], (1007, 0, true));
        assert_eq!(read.dye[9], (3041, 0, false));
        assert_eq!(read.misc[0], (3060, 0, 1121, 0));
        assert_eq!(read.misc[4], (3224, 0, 0, 0));
        assert_eq!(read.misc[1], (0, 0, 0, 0));
        assert_eq!(read.hide_visible_accessory, file.hide_visible_accessory);
        assert_eq!(read.hide_misc, 0b11);
        assert!(read.hide_info[0] && read.hide_info[12] && !read.hide_info[1]);
        // The card state + the phase-1 tail are unaffected.
        assert_eq!(read.inventory, file.inventory);
        assert_eq!(read.loadouts, [LoadoutData::default(), LoadoutData::default(), LoadoutData::default()]);
    }

    /// `FixLoadedData`'s type-only half: a repeated accessory `type` in the
    /// `armor[3..10]` accessory slots airs the LATER slot on load
    /// (`Player.cs:56517`, body `:56524-56542`), and the loadout armour takes
    /// the same sweep (`EquipmentLoadout.cs:104`). Slots outside `3..10` (the
    /// head/body/legs and slot 19) are never touched (`:56526`).
    #[test]
    fn the_loaded_armor_drops_duplicate_accessories() {
        let mut file = sample();
        file.armor[3] = (908, 0, false); // Lava Waders
        file.armor[4] = (89, 0, false); // a different accessory survives
        file.armor[5] = (908, 0, true); // the same type again, starred
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.armor[3], (908, 0, false));
        assert_eq!(read.armor[4], (89, 0, false), "a distinct type is kept");
        assert_eq!(read.armor[5], (0, 0, false), "the later duplicate airs");
        // The loadout armour: `EquipmentLoadout.FixLoadedData` reuses the same
        // `Player.FixLoadedData_EliminiateDuplicateAccessories(Armor)`
        // (`EquipmentLoadout.cs:104`); `TurnToAir` zeroes stack too (`Item.cs:42076-42082`).
        file.loadouts[0].armor[3] = (908, 1, 0, false);
        file.loadouts[0].armor[4] = (908, 1, 0, false);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.loadouts[0].armor[3], (908, 1, 0, false));
        assert_eq!(read.loadouts[0].armor[4], (0, 0, 0, false));
        // c13913: `Item.IsAir` is `type > 0 ? stack <= 0 : true`
        // (`Item.cs:379-389`), so a loadout accessory with type 908 and
        // stack 0 is AIR and is skipped as the `held` row: the later slot
        // with the same type is NOT eliminated (the old type==0 test aired it).
        let mut file = sample();
        file.loadouts[0].armor[3] = (908, 0, 0, false);
        file.loadouts[0].armor[4] = (908, 1, 0, false);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.loadouts[0].armor[3], (908, 0, 0, false), "stack 0 is IsAir");
        assert_eq!(read.loadouts[0].armor[4], (908, 1, 0, false), "kept: the air row is not held");
    }

    /// c13902 — `Item.SetDefaults`'s epilogue (`Item.cs:41107-41115`):
    /// 1803..1807 remap to 1533..1537 (`:41107-41110`) and a
    /// `ItemID.Sets.Deprecated` id (2783, `ItemID.cs:1098`) airs through
    /// `TurnToAir()` (`:41112-41115`) while the file's stack still lands
    /// (`:42116`) and the favourited bool rides.
    #[test]
    fn loaded_items_canonicalize_old_keys_and_air_deprecated_ids() {
        let mut file = sample();
        file.inventory[0] = (1803, 1, 0);
        file.inventory[1] = (2783, 5, 0);
        file.armor[0] = (1804, 0, true);
        file.armor[1] = (2783, 7, true);
        file.bank[0] = (1805, 1, 0);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.inventory[0], (1533, 1, 0), "1803 -> 1533");
        assert_eq!(read.inventory[1], (0, 5, 0), "deprecated 2783 airs; stack rides");
        assert_eq!(read.armor[0], (1534, 0, true), "1804 -> 1534");
        assert_eq!(read.armor[1], (0, 0, true), "deprecated armour airs id+prefix; fav rides");
        assert_eq!(read.bank[0], (1535, 1, 0), "1805 -> 1535");
    }

    /// A10-0029 — `Item.netDefaults(226)` runs `SetDefaults(226)`, whose case
    /// body re-points `this.type = 227` (`Item.cs:3747-3749`): a 1.3-era .plr
    /// holding Restoration Potion 226 loads as 227 in every item triple, like
    /// C# (so it stacks with crafted 227 and hits the 227-keyed tables).
    #[test]
    fn a10_0029_loaded_items_canonicalize_restoration_potion_226() {
        let mut file = sample();
        file.inventory[0] = (226, 3, 0);
        file.armor[0] = (226, 0, true);
        file.bank[0] = (227, 2, 0);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.inventory[0], (227, 3, 0), "inventory 226 -> 227");
        assert_eq!(read.armor[0], (227, 0, true), "armour 226 -> 227, fav rides");
        assert_eq!(read.bank[0], (227, 2, 0), "227 stays 227");
    }

    /// The write side is byte-faithful: non-default equip/hide values move
    /// ONLY their documented byte spans, and the fresh-default write still
    /// reproduces the C# golden fixture byte-for-byte.
    #[test]
    fn the_equip_tail_write_is_byte_faithful() {
        let fresh = serialize_plaintext(&sample());
        let mut file = sample();
        file.hide_visible_accessory[9] = true; // the second BitsByte, bit 1
        let with_hide = serialize_plaintext(&file);
        // Offset walk (golden-layout witness): 24 prologue + 7 name + 1 diff
        // + 8 playtime + 4 hair + 1 hairDye + 1 team = 46, hide1 at 46,
        // hide2 at 47.
        let diffs: Vec<usize> = fresh
            .iter()
            .zip(with_hide.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(diffs, vec![47], "exactly hideVisibleAccessory[8..10]'s byte");
        assert_eq!(with_hide[47], 0b10);
        // hideMisc at 48.
        file = sample();
        file.hide_misc = 3;
        let with_misc = serialize_plaintext(&file);
        let diffs: Vec<usize> = fresh
            .iter()
            .zip(with_misc.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(diffs, vec![48]);
        // The golden parity is untouched (the defaults emit the old bytes).
        let golden = serialize_plaintext(&PlayerFileWrite {
            name: "Golden".into(),
            hair: 1,
            // Default::default() mana is 0 (fresh `new Player()`, c13921);
            // the golden fixture's harness player carries statMana 20.
            mana: 20,
            hair_color: [215, 90, 55],
            skin_color: [255, 125, 90],
            eye_color: [105, 90, 75],
            shirt_color: [175, 165, 140],
            undershirt_color: [160, 180, 215],
            pants_color: [255, 230, 175],
            shoe_color: [160, 105, 60],
            inventory: {
                let mut inv = [(0, 0, 0); 58];
                inv[0] = (3507, 1, 0);
                inv[1] = (3509, 1, 0);
                inv[2] = (3506, 1, 0);
                inv[3] = (2, 50, 0);
                inv
            },
            inv_favorites: 1 << 3,
            last_saved_binary: 0x48DF_4506_E391_C000,
            ..Default::default()
        });
        let fixture = golden_plaintext();
        assert_eq!(
            golden.as_slice(),
            &fixture[..3827],
            "the golden parity is untouched (release prologue normalised to 329)"
        );
    }

    /// Out-of-range equip ids air WITHOUT desyncing: the C# `netDefaults`
    /// airs the id, `Prefix` no-ops on air (`Item.cs:509-512`) but favorited
    /// is set unconditionally (`:56039`); the misc `>= ItemID.Count` arm
    /// drops the prefix byte (`:56149-56169`). The legacy -1..-48 ids ride
    /// verbatim (`Item.netDefaults`, `Item.cs:1213-1360`).
    #[test]
    fn over_count_equip_items_air_without_desyncing() {
        let mut file = sample();
        file.armor[0] = (ITEM_ID_COUNT, 81, true); // id+prefix air, fav rides
        file.armor[1] = (-48, 0, false); // legacy -48 maps to 3480 (D3-8)
        file.armor[2] = (-49, 5, false); // below the band тЖТ air
        file.dye[0] = (ITEM_ID_COUNT + 7, 0, false);
        file.misc[0] = (ITEM_ID_COUNT, 9, 1121, 0); // equip airs, dye rides
        file.armor[19] = (89, 0, false); // a real item AFTER the aired ones
        file.research = vec![("Torch".into(), 100)];
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.armor[0], (0, 0, true), "air id+prefix, favorited rides");
        assert_eq!(read.armor[1], (3480, 0, false));
        assert_eq!(read.armor[2], (0, 0, false));
        assert_eq!(read.dye[0], (0, 0, false));
        assert_eq!(read.misc[0], (0, 0, 1121, 0), "the misc arm drops the aired prefix");
        assert_eq!(read.armor[19], (89, 0, false));
        assert_eq!(read.research, vec![("Torch".into(), 100)], "the walk stayed aligned");
    }

    /// The Journey powers: a Journey character (difficulty 3) keeps the
    /// loaded Godmode/FarPlacement/SpawnRate (`CreativePowerManager.cs:197-210`);
    /// a non-Journey one has them RESET to the ctor defaults after the load
    /// (`:211-214` тАФ `ResetDataForNewPlayer`, `CreativePowers.cs:714-717`/
    /// `:754-757`/`:1746-1749`).
    #[test]
    fn the_creative_powers_load_and_reset_by_difficulty() {
        let mut file = sample();
        file.difficulty = 3; // Journey
        file.powers = CreativePowersSave { godmode: true, far_placement: false, spawn_rate: 0.25 };
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.powers, file.powers, "Journey keeps the loaded powers");
        file.difficulty = 0; // Classic тАФ the same bytes reset on load
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.powers, CreativePowersSave::default());
        assert_eq!(
            read.powers,
            CreativePowersSave { godmode: false, far_placement: true, spawn_rate: 0.5 }
        );
    }

    /// c1446 — a fresh save writes `far_placement = true`. The C# ctor sets
    /// `FarPlacementRangePower._defaultToggleState = true`
    /// (`CreativePowers.cs:740`), `APerPlayerTogglePower.Reset()` copies it
    /// into `_perPlayerIsEnabled[i]` (`:131-137`),
    /// `CreativePowerManager.ResetDataForNewPlayer` calls `Reset()`
    /// (`CreativePowerManager.cs:239-249`) before a new character's save
    /// (`UICharacterCreation.cs:1782-1783`), and `Save` writes
    /// `IsEnabledForPlayer(Main.myPlayer)` (`:748-752`) = true. Godmode stays
    /// false and the spawn-rate cache is reset to `_sliderDefaultValue` 0.5f
    /// (`CreativePowers.cs:354-370`, `:1603`), written by `Save` (`:1740-1744`).
    #[test]
    fn a_fresh_save_writes_far_placement_true() {
        let fresh = CreativePowersSave::written_fresh();
        assert_eq!(
            fresh,
            CreativePowersSave { godmode: false, far_placement: true, spawn_rate: 0.5 }
        );
        assert_eq!(PlayerFileWrite::default().powers, fresh);
        // c13921: a fresh `new Player()` leaves `statMana = 0` (`Player.cs:1914`,
        // only `statManaMax = 20` at `:56802`); only Journey sets statMana 20
        // (`UICharacterCreation.cs:1740-1744`).
        assert_eq!(PlayerFileWrite::default().mana, 0);
        assert_eq!(PlayerFileWrite::default().mana_max, 20);
        let plain = serialize_plaintext(&sample());
        // The powers span starts at 2863 (golden-layout witness): true, id 5
        // (u16 LE 5,0), godmode false, true, id 11 (u16 LE 11,0),
        // far_placement true, true, id 14 (u16 LE 14,0), f32 0.5 (00 00 00 3F),
        // terminator false. The write order is `CreativePowerManager.SaveToPlayer`
        // (`CreativePowerManager.cs`): `Write(true); Write((ushort)key);
        // Save(writer);` per persistent power, then `Write(false)`.
        assert_eq!(
            &plain[2863..2879],
            &[1u8, 5, 0, 0, 1, 11, 0, 1, 1, 14, 0, 0, 0, 0, 0x3F, 0][..],
            "the written far_placement byte is true and spawn_rate is 0.5f"
        );
    }

    /// c1455 — `Item.FixAgainstExploit` (`Item.cs:41680-41695`) has no early
    /// return for a type-0 (air) slot: `ResetStats` sets `maxStack =
    /// CommonMaxStack` 9999 (`Item.cs:41207`, `:82`), `SetDefaults(0)` leaves
    /// it, `DeserializeFrom` overwrites `stack` with the file's value
    /// (`:42116`) and the clamp `if (stack > maxStack) stack = maxStack;`
    /// (`:41687-41690`) runs for air too.
    #[test]
    fn fix_against_exploit_clamps_an_air_slots_stack_to_common_max_stack() {
        let mut file = sample();
        file.inventory[5] = (0, 50_000, 0);
        file.bank[0] = (0, 50_000, 0);
        file.bank4[0] = (0, 50_000, 0, true);
        file.loadouts[1].armor[4] = (0, 50_000, 0, true);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.inventory[5], (0, 9999, 0));
        assert_eq!(read.bank[0], (0, 9999, 0));
        assert_eq!(read.bank4[0], (0, 9999, 0, true), "favorited rides the clamp");
        assert_eq!(read.loadouts[1].armor[4], (0, 9999, 0, true));
        // A stack under the cap rides untouched.
        file.inventory[5] = (0, 5, 0);
        let read = read_player_bytes(&cbc_decrypt(&write_player_bytes(&file))).unwrap();
        assert_eq!(read.inventory[5], (0, 5, 0));
    }

    /// An unknown power id BREAKS the load loop (`CreativePowerManager.cs:203-206`)
    /// тАФ the remaining bytes belong to the next section, so the super-cart
    /// byte + loadouts still read at their own offsets.
    #[test]
    fn an_unknown_power_id_breaks_the_loop_like_the_csharp() {
        // Hand-splice the powers span: (true, 99) then STOP тАФ no payload for
        // the unknown id; the next byte is the super-cart BitsByte (2).
        let plain = serialize_plaintext(&sample());
        // The powers span starts after the temp-slot byte. Offsets from the
        // golden-layout witness: buffs at 2402, the inc3 tail 1425 bytes;
        // powers sit 370+4+16+48+4+1+8+4+5+1 = 461 into it тЖТ 2863.
        let powers_at = 2402 + 461;
        let mut w = Writer::new();
        w.bytes(&plain[..powers_at]);
        w.boolean(true);
        w.u16(99); // an id the manager never registered тЖТ break
        w.bytes(&plain[powers_at + 16..]); // skip the old 16-byte span, keep superCart onward
        let read = read_player_bytes(&w.into_inner()).expect("the break keeps the walk aligned");
        assert_eq!(read.powers, CreativePowersSave::default(), "nothing loaded, the reset stands");
        assert_eq!(read.current_loadout, 0);
        assert_eq!(read.loadouts, [LoadoutData::default(), LoadoutData::default(), LoadoutData::default()]);
        assert_eq!(read.inventory, sample().inventory);
    }

    /// The legacy 279 subset shim captures the armour/dye pairs + the hide
    /// BitsBytes it carries (W4-f44 ph2), with the fresh defaults for the
    /// sections the subset never wrote.
    #[test]
    fn the_legacy_subset_keeps_its_equip_and_hide_state() {
        let s = sample();
        let mut w = Writer::new();
        w.i32(279);
        w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
        w.u32(0);
        w.u64(0);
        w.cs_string(&s.name);
        w.u8(s.difficulty);
        w.u64(0);
        w.i32(s.hair);
        w.u8(0);
        w.bytes(&[0b101, 0b10]); // hide bits 0/2 + bit 9
        w.u8(s.skin_variant);
        w.i32(s.life);
        w.i32(s.life_max);
        w.i32(s.mana);
        w.i32(s.mana_max);
        for _ in 0..11 {
            w.boolean(false);
        }
        w.i32(0);
        w.i32(0);
        w.i32(0);
        for color in [
            s.hair_color,
            s.skin_color,
            s.eye_color,
            s.shirt_color,
            s.undershirt_color,
            s.pants_color,
            s.shoe_color,
        ] {
            w.bytes(&color);
        }
        // armour[0] = (89, 81), the rest air; dye[3] = (1007, 0).
        w.i32(89);
        w.u8(81);
        for _ in 0..19 {
            w.i32(0);
            w.u8(0);
        }
        for i in 0..10 {
            w.i32(if i == 3 { 1007 } else { 0 });
            w.u8(0);
        }
        for (i, (id, stack, prefix)) in s.inventory.iter().enumerate() {
            w.i32(*id);
            w.i32(*stack);
            w.u8(*prefix);
            w.boolean(s.inv_favorites & (1 << i) != 0);
        }
        // D3-2 (review follow-up): the subset must arrive in the old writer's
        // ZERO-pad envelope, like the real 279 `.plr` on disk. Red-before: the
        // bare `w.into_inner()` was refused with `Truncated` once
        // `envelope_ends_at` landed; the shim itself is unchanged.
        let file = read_player_bytes(&cbc_decrypt(&cbc_encrypt_legacy(&w.into_inner())))
            .expect("the legacy subset reads");
        // No favourited bool at 279, and the armour prefix airs (non-prefixable
        // `Item.cs:487-512` — `netDefaults` zeroes it, `Prefix(81)` no-ops).
        assert_eq!(file.armor[0], (89, 0, false), "no favourited bool at 279");
        assert_eq!(file.dye[3], (1007, 0, false));
        assert!(file.hide_visible_accessory[0] && file.hide_visible_accessory[2]);
        assert!(file.hide_visible_accessory[9] && !file.hide_visible_accessory[8]);
        assert_eq!(file.hide_misc, 0, "the subset never wrote hideMisc");
        assert_eq!(file.hide_info, [false; 13]);
        assert_eq!(file.powers, CreativePowersSave::default());
        assert_eq!(file.inventory, s.inventory);
    }

    /// c13917-c13919: the port-only legacy 279 subset shim runs the same
    /// `LoadPlayer_LastMinuteFixes` -> `FixLoadedData` normalisation as every
    /// other load (`Player.cs:56586`, `:56505-56522`): banned inventory items
    /// air (and lose the star, `TurnToAir`), over-stack clamps and duplicate
    /// accessories air.
    #[test]
    fn the_legacy_subset_runs_fix_loaded_data() {
        let mut w = Writer::new();
        w.i32(279);
        w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
        w.u32(0);
        w.u64(0);
        w.cs_string("Sub");
        w.u8(0); // difficulty
        w.u64(0); // playtime
        w.i32(0); // hair
        w.u8(0); // hairDye
        w.bytes(&[0, 0]); // hide bits
        w.u8(0); // skin
        w.i32(100);
        w.i32(100);
        w.i32(20);
        w.i32(20);
        for _ in 0..11 {
            w.boolean(false);
        }
        w.i32(0); // tax
        w.i32(0); // pve
        w.i32(0); // pvp
        w.bytes(&[0; 21]); // colours
        for i in 0..20 {
            w.i32(if i == 3 || i == 4 { 908 } else { 0 });
            w.u8(0); // armor pairs
        }
        for _ in 0..10 {
            w.i32(0);
            w.u8(0); // dye pairs
        }
        for i in 0..58 {
            let (id, stack) = match i {
                0 => (58, 1),     // banned in inventory -> air + star cleared
                1 => (2, 50_000), // over maxStack 9999 -> clamp
                _ => (0, 0),
            };
            w.i32(id);
            w.i32(stack);
            w.u8(0);
            w.boolean(i == 0);
        }
        let file = read_player_bytes(&cbc_decrypt(&cbc_encrypt_legacy(&w.into_inner())))
            .expect("the legacy subset reads");
        assert_eq!(file.inventory[0], (0, 0, 0), "banned id 58 airs");
        assert_eq!(file.inv_favorites & 1, 0, "TurnToAir clears the star");
        assert_eq!(file.inventory[1], (2, 9999, 0), "stack clamps to CommonMaxStack");
        assert_eq!(file.armor[3], (908, 0, false));
        assert_eq!(file.armor[4], (0, 0, false), "duplicate accessory airs");
    }

    // --- W4-f44 verify-sweep: the found-gap witnesses -----------------------
    // (docs/research/99-plr-complete-audit.md)

    /// The verify-sweep's newly-modelled header fields round-trip: the
    /// unlock/seed block (`Serialize:55499-55513`), hbLocked (`:55612`) and
    /// the save timestamp's read side (`:55632` / `:56411-56415`). They used
    /// to be read-dropped and written fresh тАФ a vanilla character's Demon
    /// Heart slot, torch unlock, upgrade flags, tax coin, death counters,
    /// hotbar lock and last-saved stamp were lost on a port re-save.
    #[test]
    fn the_unlock_and_counter_header_fields_round_trip() {
        let written = PlayerFileWrite {
            extra_accessory: true,
            unlocked_biome_torches: true,
            using_biome_torches: true,
            ate_artisan_bread: true,
            used_upgrades: [true, false, true, false, true, true],
            downed_dd2_any_difficulty: true,
            tax_money: 123456,
            deaths_pve: 7,
            deaths_pvp: 3,
            hb_locked: true,
            last_saved_binary: 0x48DF_4506_E391_C000,
            ..sample()
        };
        let plain = serialize_plaintext(&written);
        // The unlock block sits at offset 66 (24 prologue + 7 name + 1 diff
        // + 8 playtime + 4 hair + 1 hairDye + 1 team + 2 hide + 1 hideMisc
        // + 1 skin + 16 stats). Pin the bytes: extra, bt1, bt2, bread,
        // dead-324 false, the six upgrades, dd2, tax, deaths.
        assert_eq!(&plain[66..70], &[1, 1, 1, 1]);
        assert_eq!(plain[70], 0, "the dead 324 slot stays hardcoded false");
        assert_eq!(&plain[71..77], &[1, 0, 1, 0, 1, 1]);
        assert_eq!(plain[77], 1); // dd2
        assert_eq!(i32::from_le_bytes(plain[78..82].try_into().unwrap()), 123456);
        assert_eq!(i32::from_le_bytes(plain[82..86].try_into().unwrap()), 7);
        assert_eq!(i32::from_le_bytes(plain[86..90].try_into().unwrap()), 3);
        // hbLocked at 2758 (spawn sentinel ends 2758 per the golden layout:
        // buffs 2402..2754, sentinel 2754..2758).
        assert_eq!(plain[2758], 1);
        let file = read_player_bytes(&plain).unwrap();
        assert!(file.extra_accessory);
        // The :55966 read lands on the UsingBiomeTorches SETTER
        // (`Player.cs:3947-3950`): builderAccStatus[11] = !value тАФ the bool
        // byte does NOT ride a field of its own. The getter (:3939-3945)
        // recomputes unlocked && builderAccStatus[11] == 0.
        assert!(file.unlocked_biome_torches);
        assert_eq!(file.builder_acc_status[11], 0, "true maps to slot 0");
        assert!(file.ate_artisan_bread);
        assert_eq!(file.used_upgrades, [true, false, true, false, true, true]);
        assert!(file.downed_dd2_any_difficulty);
        assert_eq!(file.tax_money, 123456);
        assert_eq!((file.deaths_pve, file.deaths_pvp), (7, 3));
        assert!(file.hb_locked);
        assert_eq!(file.last_saved_binary, 0x48DF_4506_E391_C000);
        // The fresh defaults still read fresh (golden parity).
        let fresh = read_player_bytes(&cbc_decrypt(&write_player_bytes(&sample()))).unwrap();
        assert!(!fresh.extra_accessory && !fresh.hb_locked);
        assert_eq!(fresh.used_upgrades, [false; 6]);
        assert_eq!((fresh.tax_money, fresh.deaths_pve, fresh.deaths_pvp), (0, 0, 0));
        assert_eq!(fresh.last_saved_binary, 0);
    }

    /// The final re-diff fix тАФ `UsingBiomeTorches` is a PROPERTY over
    /// `builderAccStatus[11]` (`Player.cs:3937-3951`), not a persisted field.
    /// WRITE (`:55501`): the getter `unlocked && builderAccStatus[11] == 0`
    /// тАФ a locked character writes false even at the ctor's slot-11 == 0;
    /// an unlocked+disabled character (slot 11 == 1) writes false. READ
    /// (`:55966`): the setter `builderAccStatus[11] = !value`; the later
    /// builder-array read (`:56359-56377`) overwrites slot 11 from the file
    /// at >= 230 тАФ the C# order. The raw `using_biome_torches` field is the
    /// file-verbatim byte only.
    #[test]
    fn the_using_biome_torches_byte_is_the_slot11_property() {
        // 1. Locked + ctor slot 0: the getter is FALSE (the old writer
        //    would have written the raw bool verbatim тАФ here it must not).
        let locked = PlayerFileWrite {
            unlocked_biome_torches: false,
            using_biome_torches: true, // the raw field is IGNORED by the writer
            ..sample()
        };
        let plain = serialize_plaintext(&locked);
        assert_eq!(&plain[67..69], &[0, 0], "locked writes false at :55501");
        // 2. Unlocked + slot 11 == 0 (using): the getter is TRUE.
        let using = PlayerFileWrite {
            unlocked_biome_torches: true,
            ..sample()
        };
        let plain = serialize_plaintext(&using);
        assert_eq!(&plain[67..69], &[1, 1]);
        // builderAccStatus[11] sits at 2792 + 11*4 = 2836 (research/99 row
        // 55); slot 0 = 1 (the ctor ruler toggle), slot 11 = 0 here.
        assert_eq!(i32::from_le_bytes(plain[2836..2840].try_into().unwrap()), 0);
        // 3. Unlocked + slot 11 == 1 (disabled): the getter is FALSE while
        //    the unlock bool stays TRUE тАФ the pair decouples.
        let disabled = PlayerFileWrite {
            unlocked_biome_torches: true,
            builder_acc_status: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            ..sample()
        };
        let plain = serialize_plaintext(&disabled);
        assert_eq!(&plain[67..69], &[1, 0]);
        assert_eq!(i32::from_le_bytes(plain[2836..2840].try_into().unwrap()), 1);
        // The read restores the disabled state through the builder array
        // (the >= 230 overwrite) AND the raw byte rides verbatim.
        let file = read_player_bytes(&plain).unwrap();
        assert!(file.unlocked_biome_torches);
        assert!(!file.using_biome_torches, "the raw :55501 byte");
        assert_eq!(file.builder_acc_status[11], 1, "the file's slot 11 wins");
        // 4. The using file reads back with slot 11 == 0 and re-writes
        //    byte-identical (the property round-trip closes).
        let file = read_player_bytes(&serialize_plaintext(&using)).unwrap();
        assert!(file.using_biome_torches && file.builder_acc_status[11] == 0);
        let rewrite = PlayerFileWrite {
            unlocked_biome_torches: file.unlocked_biome_torches,
            using_biome_torches: file.using_biome_torches,
            builder_acc_status: file.builder_acc_status,
            ..sample()
        };
        assert_eq!(serialize_plaintext(&rewrite)[67..69], [1, 1]);
    }

    /// The playtime i64 is gated >= 138 (`Deserialize:55874-55881`): a
    /// genuine 135..137 file carries NONE тАФ `SetPlayTime(TimeSpan.Zero)` тАФ
    /// and the hair i32 follows the difficulty byte directly. The audit
    /// caught the unconditional read desyncing those files.
    #[test]
    fn a_pre_138_file_carries_no_playtime_i64() {
        for version in [135, 137, 138] {
            let mut w = Writer::new();
            w.i32(version);
            w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
            w.u32(0);
            w.u64(0);
            w.cs_string("Old");
            w.u8(0); // difficulty (gate 17)
            if version >= 138 {
                w.u64(639_000_000_000_000_000); // playtime (gate 138)
            }
            w.i32(7); // hair тАФ the alignment probe
            w.u8(0); // hairDye (gate 82) тАФ no team below 283
            w.bytes(&[0, 0]); // hide BitsBytes (gate 124)
            w.u8(0); // hideMisc (gate 119)
            w.u8(0); // skinVariant (gate 107)
            for v in [100, 100, 20, 20] {
                w.i32(v);
            }
            w.boolean(false); // extraAccessory (gate 125) тАФ no 229 block
            w.i32(0); // tax (gate 128) тАФ no dd2 (182), no deaths (254)
            w.bytes(&[0; 21]); // colors
            for _ in 0..30 {
                w.i32(0); // armor + dye pairs, no favourited (< 322)
                w.u8(0);
            }
            for _ in 0..58 {
                w.bytes(&[0; 10]); // inventory triples + favourited (114)
            }
            let misc_pairs = if version >= 136 { 5 } else { 4 };
            for _ in 0..misc_pairs {
                // misc pairs (gate 117); the < 136 arm skips slot 1
                // (`:56117`) тАФ four pairs, not five.
                w.bytes(&[0; 10]);
            }
            for _ in 0..80 {
                w.bytes(&[0; 9]); // bank + bank2 (gate 58) тАФ no bank3 (182)
            }
            // no bank4 (198), no vault (199); buffs: 22 pairs (< 252, >= 74)
            for _ in 0..22 {
                w.i32(0);
                w.i32(0);
            }
            w.i32(-1); // spawn sentinel
            w.boolean(false); // hbLocked (gate 16)
            w.bytes(&[0; 13]); // hideInfo (gate 115)
            w.i32(0); // angler (gate 98) тАФ the walk ends here (< 162)
            let file = read_player_bytes(&w.into_inner())
                .unwrap_or_else(|e| panic!("version {version}: {e:?}"));
            assert_eq!(file.hair, 7, "version {version} stays aligned");
            assert_eq!(
                file.play_time_ticks,
                if version >= 138 { 639_000_000_000_000_000 } else { 0 }
            );
        }
    }

    /// The verify-sweep air policy, hand-built into the file bytes (NOT via
    /// the port writer): `netDefaults` airs an out-of-band id, the stack read
    /// OVERWRITES the aired stack, `Prefix` no-ops on air, and the favourited
    /// bool rides (`Item.cs:42113-42126`). Covers all five triple families +
    /// the type-0-with-prefix no-op + the below-(-48) negative band (a
    /// `netDefaults` no-op: `maxStack` stays 0, so `FixAgainstExploit` clamps
    /// the stack to 0 for every `FixLoadedData` family, c13951/c13952; the
    /// refunds list is not fixed and keeps its stack).
    #[test]
    fn the_aired_slot_keeps_its_stack_and_favorited_from_the_file_bytes() {
        let plain = serialize_plaintext(&sample());
        // bank4 slot 0 at 2001 (24 + 87 header + 120 armor + 60 dye + 580
        // inventory + 50 misc + 1080 banks): (6300, 42, 9, true) тЖТ (0,42,0,true).
        let mut w = Writer::new();
        w.bytes(&plain[..2001]);
        w.i32(6300);
        w.i32(42);
        w.u8(9);
        w.boolean(true);
        w.bytes(&plain[2011..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.bank4[0], (0, 42, 0, true));
        // bank slot 0 at 921: a type-0 slot with prefix 7 тЖТ the prefix airs
        // (`Prefix` no-ops on the air item), the stack rides.
        let mut w = Writer::new();
        w.bytes(&plain[..921]);
        w.i32(0);
        w.i32(5);
        w.u8(7);
        w.bytes(&plain[930..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.bank[0], (0, 5, 0));
        // bank slot 1: a negative BELOW the -1..-48 band has no netDefaults
        // case тАФ the fresh air item stays with maxStack = 0, so
        // FixAgainstExploit clamps stack 3 to 0; prefix airs (c13951).
        let mut w = Writer::new();
        w.bytes(&plain[..930]);
        w.i32(-49);
        w.i32(3);
        w.u8(9);
        w.bytes(&plain[939..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.bank[1], (0, 0, 0));
        // loadout 0 armor 0 at 2884 (2880 idx + 4): (6300, 2, 81, true).
        let mut w = Writer::new();
        w.bytes(&plain[..2884]);
        w.i32(6300);
        w.i32(2);
        w.u8(81);
        w.boolean(true);
        w.bytes(&plain[2894..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.loadouts[0].armor[0], (0, 2, 0, true));
        // loadout 0 armor 1 at 2894: (-49, 3, 81, true) тАФ maxStack = 0, so
        // FixAgainstExploit clamps stack 3 to 0; id+prefix air, favorited rides.
        let mut w = Writer::new();
        w.bytes(&plain[..2894]);
        w.i32(-49);
        w.i32(3);
        w.u8(81);
        w.boolean(true);
        w.bytes(&plain[2904..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.loadouts[0].armor[1], (0, 0, 0, true));
        // temp slot 0 at 2862 (bits byte 0x01 + the triple): (6300, 7, 9).
        let mut w = Writer::new();
        w.bytes(&plain[..2862]);
        w.u8(1);
        w.i32(6300);
        w.i32(7);
        w.u8(9);
        w.bytes(&plain[2863..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.temp_slots[0], Some((0, 7, 0)));
        // temp slot 1 (bits 0x02 at 2862, the triple right after at 2863):
        // (-49, 6, 9) тАФ the below-band negative has maxStack 0, so
        // FixAgainstExploit clamps stack 6 to 0; id+prefix air.
        let mut w = Writer::new();
        w.bytes(&plain[..2862]);
        w.u8(2);
        w.i32(-49);
        w.i32(6);
        w.u8(9);
        w.bytes(&plain[2863..]); // the powers onward (the fresh file had no payload)
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.temp_slots[1], Some((0, 0, 0)));
        // refunds at 3819 (count + one triple): (6300, 4, 9) then a live one.
        let mut w = Writer::new();
        w.bytes(&plain[..3819]);
        w.i32(2);
        w.i32(6300);
        w.i32(4);
        w.u8(9);
        w.i32(8);
        w.i32(99);
        w.u8(0);
        w.bytes(&plain[3823..]); // the dialogue count tail
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.refunds, vec![(0, 4, 0), (8, 99, 0)]);
        // refund slot 1: (-49, 6, 9) тАФ the below-band negative airs id+prefix;
        // `_pendingRefunds` is not in FixLoadedData_Items (`Player.cs:56507-56522`),
        // so no FixAgainstExploit clamp runs and stack 6 rides.
        let mut w = Writer::new();
        w.bytes(&plain[..3819]);
        w.i32(2);
        w.i32(8);
        w.i32(99);
        w.u8(0);
        w.i32(-49);
        w.i32(6);
        w.u8(9);
        w.bytes(&plain[3823..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.refunds, vec![(8, 99, 0), (0, 6, 0)]);
        // inventory slot 0 at 291: (6300, 5, 9, true) тЖТ the >= Count arm
        // (`Player.cs:56070-56080`) drops stack AND prefix AND the star.
        let mut w = Writer::new();
        w.bytes(&plain[..291]);
        w.i32(6300);
        w.i32(5);
        w.u8(9);
        w.boolean(true);
        w.bytes(&plain[301..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.inventory[0], (0, 0, 0));
        assert_eq!(file.inv_favorites & 1, 0, "the over-count arm drops the star");
        // inventory slot 1 at 301: (-49, 5, 9, true) тЖТ the netDefaults no-op
        // air keeps maxStack 0: FixAgainstExploit clamps stack 5 to 0, the
        // star rides.
        let mut w = Writer::new();
        w.bytes(&plain[..301]);
        w.i32(-49);
        w.i32(5);
        w.u8(9);
        w.boolean(true);
        w.bytes(&plain[311..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.inventory[1], (0, 0, 0));
        assert_eq!(file.inv_favorites & 2, 2);
        // armor slot 0 at 111: (-49, 81, true) тЖТ id+prefix air, fav rides.
        let mut w = Writer::new();
        w.bytes(&plain[..111]);
        w.i32(-49);
        w.u8(81);
        w.boolean(true);
        w.bytes(&plain[117..]);
        let file = read_player_bytes(&w.into_inner()).unwrap();
        assert_eq!(file.armor[0], (0, 0, true));
    }

    // --- W4-f44 crosspersist: the timestamp residuals -----------------------

    /// The DateTime binary encoding pins: Unix epoch = ticks
    /// 621355968000000000 with kind bits 01 (Utc); the golden fixture's
    /// FixtureClock 2026-11-18T00:00:00Z encodes to 0x48DF4506E391C000
    /// (independently derived via .NET `DateTime.ToBinary`). The shared seam is
    /// `tr_core::clock` (a15-plr02-4 / a20-s03-5).
    #[test]
    fn the_utc_binary_encoding_pins_the_epoch_and_the_fixture_clock() {
        use tr_core::clock::{
            from_binary_ticks, to_binary_utc, unix_to_ticks, TICKS_AT_UNIX_EPOCH,
        };
        assert_eq!(to_binary_utc(unix_to_ticks(0, 0)), 0x489F_7FF5_F7B5_8000u64 as i64);
        // 2026-11-18T00:00:00Z = Unix 1794960000.
        assert_eq!(
            to_binary_utc(unix_to_ticks(1_794_960_000, 0)),
            0x48DF_4506_E391_C000u64 as i64
        );
        // utc_now_binary (the module wrapper) carries the Utc kind bits and a
        // real post-1970 wall-clock stamp. No fixed future date: the check
        // must hold on any machine clock (c1461).
        let now = utc_now_binary();
        assert_eq!(now as u64 >> 62, 1, "kind bits 01 = DateTimeKind.Utc");
        assert!(
            from_binary_ticks(now) > TICKS_AT_UNIX_EPOCH,
            "the wall clock sits after the Unix epoch"
        );
    }

    /// `LoadPlayer:55820-55823`: a zero lastTimePlayerWasSaved falls back to
    /// the FILE's last-write time тАФ the port's historical 0-stamp files
    /// surface a real stamp on the disk read. A disk save always re-stamps
    /// (the byte-level `read_player_bytes` keeps the raw 0 тАФ the fallback is
    /// the disk reader's, exactly like the C#'s placement inside LoadPlayer).
    #[test]
    fn a_zero_stamp_falls_back_to_the_file_mtime_on_the_disk_read() {
        let dir = crate::test_world_helpers::test_scratch("plr-stamp-fallback");
        let path = dir.join("Zero.plr");
        // `write_player_file` stamps a zero to the wall clock (C#'s
        // `Serialize` always writes `DateTime.UtcNow.ToBinary()`, `:55632`),
        // so the zero-stamp fixture has to be laid down at the BYTE level:
        // `write_player_bytes` keeps the caller's 0, exactly what the old
        // port-written files carry on disk.
        std::fs::write(&path, write_player_bytes(&sample())).unwrap();
        let file = read_player_file(&path).unwrap();
        assert_ne!(file.last_saved_binary, 0, "the mtime fallback fills the zero stamp");
        assert_eq!(file.last_saved_binary as u64 >> 62, 1, "kind Utc");
        // The expectation is derived INDEPENDENTLY from the file's mtime (not
        // from the function under test): `DateTime.ToBinary` = Unix ticks
        // (100 ns units, + the 1970 epoch tick) with kind bits 01 — the full
        // precision `File.GetLastWriteTimeUtc(...).ToBinary()` carries
        // (`:55822`, a15-tw06-7).
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        let since = modified.duration_since(std::time::UNIX_EPOCH).unwrap();
        let epoch_ticks: i64 = 621_355_968_000_000_000;
        let expected = epoch_ticks
            + since.as_secs() as i64 * 10_000_000
            + since.subsec_nanos() as i64 / 100;
        assert_eq!(file.last_saved_binary, expected | (1i64 << 62));
        // The raw byte walk keeps the file's 0 (no fallback below LoadPlayer).
        let raw = read_player_bytes(&cbc_decrypt(&std::fs::read(&path).unwrap())).unwrap();
        assert_eq!(raw.last_saved_binary, 0);
        // A nonzero caller stamp is REPLACED by the fresh wall clock on a disk
        // save (`Serialize` writes `DateTime.UtcNow.ToBinary()` on every call,
        // `Player.cs:55632-55633`; c1462). A pinned stamp survives only the
        // pure byte codec (`write_player_bytes`).
        let stamped = PlayerFileWrite {
            last_saved_binary: 0x48DF_4506_E391_C000,
            ..sample()
        };
        let fixed = read_player_bytes(&cbc_decrypt(&write_player_bytes(&stamped))).unwrap();
        assert_eq!(fixed.last_saved_binary, 0x48DF_4506_E391_C000);
        write_player_file(&path, &stamped).unwrap();
        let file = read_player_file(&path).unwrap();
        assert_ne!(file.last_saved_binary, 0x48DF_4506_E391_C000, "the disk save re-stamps");
        assert_eq!(file.last_saved_binary as u64 >> 62, 1, "kind Utc");
        assert!(
            tr_core::clock::from_binary_ticks(file.last_saved_binary)
                >= tr_core::clock::TICKS_AT_UNIX_EPOCH,
            "a real UTC stamp, not the pinned old value"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1447 — `File.GetLastWriteTimeUtc(path).ToBinary()` (`Player.cs:55820-55823`)
    /// returns real positive .NET ticks for a pre-1970 mtime (1601..1969), not
    /// the 1970 epoch floor. The `SystemTime::duration_since(UNIX_EPOCH)` `Err`
    /// arm carries the distance before the epoch; the tick delta is subtracted
    /// from `TICKS_AT_UNIX_EPOCH` (100 ns ticks since 0001-01-01).
    #[test]
    fn a_pre_epoch_mtime_is_a_positive_binary_stamp() {
        use std::time::{Duration, UNIX_EPOCH};
        use tr_core::clock::{from_binary_ticks, TICKS_AT_UNIX_EPOCH};
        // 1969-12-31T23:59:59Z = one second before the epoch.
        let stamp = mtime_to_binary(UNIX_EPOCH - Duration::from_secs(1));
        assert_eq!(from_binary_ticks(stamp), TICKS_AT_UNIX_EPOCH - 10_000_000);
        assert_eq!(stamp as u64 >> 62, 1, "Utc kind bits");
        assert!(stamp > 0, "never the 1970 epoch floor");
        // Sub-second pre-epoch precision: 500 ms before the epoch.
        let stamp = mtime_to_binary(UNIX_EPOCH - Duration::from_millis(500));
        assert_eq!(from_binary_ticks(stamp), TICKS_AT_UNIX_EPOCH - 5_000_000);
        // The Unix epoch itself is the epoch tick stamp.
        assert_eq!(from_binary_ticks(mtime_to_binary(UNIX_EPOCH)), TICKS_AT_UNIX_EPOCH);
    }

    /// D3-1 — `InternalSavePlayerFile:55453-55456`: an existing `.plr` is
    /// copied to `<path>.bak` before the overwrite. The first write has no
    /// previous file, so no `.bak`; the second leaves the first bytes there.
    #[test]
    fn d3_1_writing_a_plr_copies_the_previous_file_to_bak() {
        let dir = crate::test_world_helpers::test_scratch("plr-bak");
        let path = dir.join("Backup.plr");
        // No previous file on disk: nothing to copy.
        write_player_file(&path, &sample()).unwrap();
        assert!(
            !backup_path(&path).exists(),
            "the first write has no previous file"
        );
        let first = std::fs::read(&path).unwrap();
        // A second write must keep the first file as .bak; the disk save
        // re-stamps the timestamp to the wall clock (`Serialize:55632`), so
        // the caller's pinned stamp does not reach the file (c1462).
        let second = PlayerFileWrite {
            last_saved_binary: 0x48DF_4506_E391_C000,
            ..sample()
        };
        write_player_file(&path, &second).unwrap();
        assert_eq!(
            std::fs::read(backup_path(&path)).unwrap(),
            first,
            "the previous .plr becomes <path>.bak"
        );
        // The live file is the new write; its stamp is the fresh UtcNow.
        let file = read_player_file(&path).unwrap();
        assert_ne!(file.last_saved_binary, 0x48DF_4506_E391_C000, "the disk save re-stamps");
        assert_eq!(file.last_saved_binary as u64 >> 62, 1, "kind Utc");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c13884 - the C# `CryptoStream` (`PaddingMode.None`,
    /// `Player.cs:55797-55802`) decrypts lazily block-by-block: a ragged
    /// trailing partial block past the fields `Deserialize` consumes is never
    /// read, so the load succeeds; only a read that reaches the partial block
    /// fails. The port drops the partial block and fails only when the walk
    /// needs the missing bytes.
    #[test]
    fn d3_9_a_ragged_ciphertext_tail_matches_the_lazy_cryptostream() {
        let dir = crate::test_world_helpers::test_scratch("plr-ragged");
        let path = dir.join("Ragged.plr");
        let whole = write_player_bytes(&sample());
        assert_eq!(whole.len() % 16, 0, "the writer emits whole AES blocks");
        let mut bytes = whole.clone();
        bytes.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD, 0xEE]);
        std::fs::write(&path, &bytes).unwrap();
        let file = read_player_file_at(&path).expect("a ragged tail past the body loads");
        assert_eq!(file.name, sample().name);
        // A ragged cut INSIDE the body loses the partial block, so the walk
        // hits the missing bytes and fails (C# throws on that read).
        let mut mid = whole[..whole.len() - 32].to_vec();
        mid.extend_from_slice(&[0xAA, 0xBB, 0xCC]);
        std::fs::write(&path, &mid).unwrap();
        assert!(
            read_player_file_at(&path).is_err(),
            "a ragged cut inside the body fails"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// D3-2 — a genuine vanilla release file (the current 329 stamp and the
    /// 326 stamp the inc1/inc2 shim also accepts) whose CIPHERTEXT was chopped
    /// after `hideInfo` must not be accepted by the inc1/inc2 shim. The old
    /// shim keyed on the version alone, so the last ~1.05 KB of the character
    /// (loadouts/voice/refunds/dialogues/timestamp) silently defaulted; now the
    /// shim needs a completed write envelope at its exact stop (PKCS7 for a
    /// modern file), so the full walk's `Truncated` stands (and D3-3 restores the
    /// `.bak`). Both stamps are driven so the `version == RELEASE || version ==
    /// 326` arm runs for each (c13953).
    #[test]
    fn d3_2_a_truncated_vanilla_326_or_329_file_is_refused() {
        for version in [326, RELEASE] {
            // `serialize_plaintext` stamps RELEASE (329); re-stamp the
            // plaintext so the 326 arm is exercised too.
            let mut full_plain = serialize_plaintext(&sample());
            full_plain[..4].copy_from_slice(&version.to_le_bytes());
            let enc = cbc_encrypt(&full_plain);
            // 3827 plaintext bytes + a 13-byte pad = 3840. Cutting 208 bytes (13
            // whole blocks) leaves 3632 bytes of genuine vanilla data that end
            // inside the inc3 tail (`:55617-55656`) -- the audit's repro shape.
            let mut chopped = enc.clone();
            chopped.truncate(enc.len() - 208);
            let plain = cbc_decrypt(&chopped);
            // The two shim stops are the current layout's field boundaries; the
            // chopped buffer has no envelope at either one.
            let inc2_end = full_plain.len() - 1055;
            let inc1_end = full_plain.len() - 1425;
            assert!(
                !envelope_ends_at(&plain, inc2_end, version),
                "a chopped ciphertext has no inc2 envelope (version {version})"
            );
            assert!(
                !envelope_ends_at(&plain, inc1_end, version),
                "a chopped ciphertext has no inc1 envelope (version {version})"
            );
            assert!(
                matches!(
                    read_player_bytes(&plain),
                    Err(PlayerFileError::Truncated(_))
                ),
                "the shim must not accept a chopped vanilla file (version {version})"
            );
            // A full vanilla file still reads (the envelope only gates the shim).
            let full = read_player_bytes(&cbc_decrypt(&enc))
                .unwrap_or_else(|e| panic!("the intact {version} file reads: {e:?}"));
            assert_eq!(full.name, "Belsin");
        }
    }

    /// D3-2 / a15-tw06-3 — a chop that lands INSIDE the all-zero buff run
    /// (a fresh player's 44 (0,0) pairs start at 2402) used to satisfy the
    /// legacy zero-pad arm and load as an inc1 shim, silently dropping ~1.4 KB
    /// of the character. The zero-pad arm is now 279-only, so the 2416-byte
    /// chop must be refused.
    #[test]
    fn d3_2_a_chop_inside_the_zero_run_is_refused() {
        let full_plain = serialize_plaintext(&sample());
        let enc = cbc_encrypt(&full_plain);
        let mut chopped = enc.clone();
        chopped.truncate(2416); // 151 AES blocks: 2416 plaintext bytes, 14 past the inc1 stop
        let plain = cbc_decrypt(&chopped);
        assert_eq!(plain.len(), 2416);
        assert!(
            plain[2402..].iter().all(|&b| b == 0),
            "the chop lands in the all-zero buff run"
        );
        assert!(
            !envelope_ends_at(&plain, 2402, RELEASE),
            "14 zero bytes are not a completed modern write"
        );
        assert!(
            matches!(read_player_bytes(&plain), Err(PlayerFileError::Truncated(_))),
            "the zero-run chop must not load as inc1"
        );
    }

    /// D3-2 (review P1-1) — the discriminator accepts a completed write
    /// envelope: the pre-`6e93ec74a` port writers zero-padded to the 16-byte
    /// alignment (accepted ONLY for the 279 subset), the current one uses
    /// PKCS7. Any other tail (or a pad of the wrong length for the position,
    /// or a zero pad on a modern file) is a chop.
    #[test]
    fn d3_2_the_envelope_predicate_accepts_legacy_zero_and_pkcs7_pads() {
        // Aligned position: the legacy writer added NO block (0-byte tail).
        let aligned = vec![0xABu8; 32];
        assert!(
            envelope_ends_at(&aligned, 32, LEGACY_PORT_RELEASE),
            "legacy aligned: empty tail"
        );
        // A modern aligned stop still requires the full 0x10 PKCS7 block:
        // an empty tail there is a chopped file, never a completed write
        // (`FlushFinalBlock`, `Player.cs:55457-55465`; c1450).
        assert!(
            !envelope_ends_at(&aligned, 32, RELEASE),
            "modern aligned stop: empty tail is not a completed write"
        );
        assert!(
            envelope_ends_at(&aligned, 32, 326),
            "the 326 stamp is the old zero-pad writer's shape: aligned stop, no extra block"
        );
        // Unaligned: the legacy tail is exactly the alignment remainder, zeros.
        let mut legacy = vec![0xABu8; 36];
        legacy.extend_from_slice(&[0; 12]); // 36 -> aligned 48, 12 zero bytes
        assert!(
            envelope_ends_at(&legacy, 36, LEGACY_PORT_RELEASE),
            "legacy non-aligned zero pad"
        );
        // The current PKCS7 tail: n bytes of value n (12 here), at both the
        // 279 and the current release.
        let mut pkcs7 = vec![0xABu8; 36];
        pkcs7.extend_from_slice(&[12; 12]);
        assert!(envelope_ends_at(&pkcs7, 36, RELEASE), "PKCS7 pad of 12");
        assert!(envelope_ends_at(&pkcs7, 36, LEGACY_PORT_RELEASE));
        // The aligned PKCS7 case: a full block of 0x10 (a15-tw06-10).
        let mut aligned_pkcs7 = vec![0xABu8; 32];
        aligned_pkcs7.extend_from_slice(&[16; 16]);
        assert!(
            envelope_ends_at(&aligned_pkcs7, 32, RELEASE),
            "PKCS7 aligned: one 0x10 block"
        );
        // A zero pad is NOT a completed modern write: a chop inside the
        // all-zero buff pairs looks exactly like it (a15-tw06-3).
        assert!(
            !envelope_ends_at(&legacy, 36, RELEASE),
            "the legacy zero pad is 279-only"
        );
        assert!(
            !envelope_ends_at(&vec![0u8; 48], 32, RELEASE),
            "16 zero bytes at an aligned stop is not a completed modern write"
        );
        assert!(
            !envelope_ends_at(&vec![0xABu8; 32], 32, RELEASE),
            "an empty tail at an aligned stop is not a completed modern write"
        );
        // Wrong lengths / non-zero "zero" pads are not completed writes.
        assert!(
            !envelope_ends_at(&legacy, 32, LEGACY_PORT_RELEASE),
            "12 bytes is not the 0-byte pad"
        );
        let mut dirty = vec![0xABu8; 36];
        dirty.extend_from_slice(&[0; 12]);
        *dirty.last_mut().unwrap() = 1;
        assert!(!envelope_ends_at(&dirty, 36, LEGACY_PORT_RELEASE), "non-zero legacy tail");
        let mut bad_pkcs7 = vec![0xABu8; 36];
        bad_pkcs7.extend_from_slice(&[11; 12]);
        assert!(!envelope_ends_at(&bad_pkcs7, 36, RELEASE), "wrong PKCS7 value");
        // A ciphertext block cut (arbitrary bytes at an arbitrary block end).
        assert!(!envelope_ends_at(&legacy[..16], 36, RELEASE), "pos past the end");
    }

    /// c1450 — a chopped modern ciphertext that ends EXACTLY on the inc1 shim
    /// stop (aligned, empty tail) must be refused: the current writer always
    /// appends a full 16-byte 0x10 PKCS7 block when the plaintext is aligned
    /// (`Player.cs:55457-55465`). The shim stop is `2396 + len(name)`; a
    /// 4-character name puts it at 2400 (a 16-byte boundary), where the old
    /// empty-tail arm accepted the ~1 KB-truncated file (buffs/spawn/hideInfo/
    /// angler/loadouts/refunds/dialogues/timestamp lost).
    #[test]
    fn c1450_a_chop_on_the_aligned_inc1_stop_is_refused() {
        let mut file = sample();
        file.name = "Anon".into(); // 4 chars -> 2396 + 4 = 2400
        let full_plain = serialize_plaintext(&file);
        let enc = cbc_encrypt(&full_plain);
        let mut chopped = enc.clone();
        chopped.truncate(2400); // 150 AES blocks, aligned
        let plain = cbc_decrypt(&chopped);
        assert_eq!(plain.len(), 2400);
        // The depth-1 walk completes exactly at the cut (2400), but the
        // buffer carries no PKCS7 block there.
        let mut r = Reader::new(&plain);
        r.skip(4 + 20).unwrap();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let shim = read_player_fields(&mut r, RELEASE, 0, false, 1, &mut rng)
            .expect("the depth-1 walk stops at 2400");
        assert_eq!(shim.name, "Anon");
        assert_eq!(r.pos(), 2400, "the aligned shim stop");
        assert!(
            !envelope_ends_at(&plain, r.pos(), RELEASE),
            "an aligned chop has no 0x10 PKCS7 block"
        );
        assert!(
            matches!(read_player_bytes(&plain), Err(PlayerFileError::Truncated(_))),
            "the aligned chop must not load as an inc1 shim"
        );
        // The intact file still reads (the envelope only gates the shim).
        let full = read_player_bytes(&cbc_decrypt(&enc)).expect("the intact file reads");
        assert_eq!(full.name, "Anon");
    }

    /// D3-3 — `Player.GetFileData` (`:56596-56610`): a failed load promotes
    /// `<path>.bak` over the character and reloads it; a later-version file is
    /// NOT an error in the C# (`StatusID.LaterVersion`), so it must not eat the
    /// `.bak`; and with no backup the original error stands.
    #[test]
    fn d3_3_a_corrupt_plr_is_restored_from_its_bak() {
        let dir = crate::test_world_helpers::test_scratch("plr-restore-bak");
        let path = dir.join("Restore.plr");
        write_player_file(&path, &sample()).unwrap();
        // The second write rotates the first bytes into `<path>.bak` (D3-1).
        write_player_file(
            &path,
            &PlayerFileWrite {
                last_saved_binary: 1,
                ..sample()
            },
        )
        .unwrap();
        let bak = std::fs::read(backup_path(&path)).unwrap();
        // Corrupt the live character the way a bad disk write does: cut the
        // modern body mid-header (a port-written-short 329 file — the C# would
        // throw, and the .bak is the recovery net).
        let mut corrupt = serialize_plaintext(&sample());
        corrupt.truncate(100);
        std::fs::write(&path, cbc_encrypt(&corrupt)).unwrap();
        let file = read_player_file(&path).expect("the .bak restore succeeds");
        assert_eq!(file.name, "Belsin");
        // `FileUtilities.Move(file + ".bak", file)` consumes the backup and
        // replaces the corrupt bytes with it.
        assert_eq!(std::fs::read(&path).unwrap(), bak);
        assert!(!backup_path(&path).exists(), "the restore MOVES the .bak");
        // No backup left: the next corrupt load reports its own error.
        std::fs::write(&path, b"still corrupt").unwrap();
        assert!(
            read_player_file(&path).is_err(),
            "without a .bak the load error stands"
        );
        // A later-version file is not a corrupt file: the C# skips the
        // restore arm for it (`:56598`), so the .bak must survive.
        let mut body = serialize_plaintext(&sample());
        body[0..4].copy_from_slice(&(RELEASE + 1).to_le_bytes());
        std::fs::write(&path, cbc_encrypt(&body)).unwrap();
        let later = std::fs::read(&path).unwrap();
        let bak_bytes = cbc_encrypt(&serialize_plaintext(&sample()));
        std::fs::write(backup_path(&path), &bak_bytes).unwrap();
        assert!(matches!(
            read_player_file(&path),
            Err(PlayerFileError::LaterVersion(v)) if v == RELEASE + 1
        ));
        assert_eq!(
            std::fs::read(&path).unwrap(),
            later,
            "a later-version character is not overwritten"
        );
        assert_eq!(
            std::fs::read(backup_path(&path)).unwrap(),
            bak_bytes,
            "the .bak survives a later-version load"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c13885 - `Player.LoadPlayer:55812-55818` reads the name of a
    /// later-version file INSIDE the try: an unreadable name throws ->
    /// `UnknownError`, so `GetFileData` promotes `<path>.bak`; only a readable
    /// name returns `LaterVersion`.
    #[test]
    fn a_later_version_file_with_an_unreadable_name_restores_its_bak() {
        let dir = crate::test_world_helpers::test_scratch("plr-later-noname");
        let path = dir.join("Later.plr");
        write_player_file(&path, &sample()).unwrap();
        write_player_file(&path, &PlayerFileWrite { last_saved_binary: 1, ..sample() }).unwrap();
        let bak = std::fs::read(backup_path(&path)).unwrap();
        // version 330 + the 20-byte metadata, then EOF where the name starts.
        let mut body = serialize_plaintext(&sample());
        body.truncate(24);
        body[0..4].copy_from_slice(&(RELEASE + 1).to_le_bytes());
        std::fs::write(&path, cbc_encrypt(&body)).unwrap();
        let file = read_player_file(&path).expect("the unreadable name restores the .bak");
        assert_eq!(file.name, "Belsin");
        assert_eq!(std::fs::read(&path).unwrap(), bak, "the .bak was promoted");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A complete `release < 38` legacy string-item body for `version`, built
    /// field-for-field from `Player.Deserialize` (`Player.cs:55858-56489`,
    /// legacy branch `:56230-56293`). Item names are empty strings
    /// (`ItemID.FromLegacyName` returns 0 for an unknown name, never throws).
    fn legacy_pre_38_body(version: i32, name: &str) -> Vec<u8> {
        let mut w = Writer::new();
        w.i32(version);
        w.cs_string(name);
        if version >= 10 {
            if version >= 17 {
                w.u8(0); // difficulty (gate 17)
            } else {
                w.boolean(false); // difficulty (gate 10)
            }
        }
        w.i32(1); // hair (no playtime < 138)
        if version >= 18 {
            w.boolean(false); // Male (`:55931-55934`; <= 17 derives from hair)
        }
        for _ in 0..4 {
            w.i32(0); // statLife / statLifeMax / statMana / statManaMax
        }
        w.bytes(&[0; 21]); // the seven RGB colours
        let legacy = |w: &mut Writer, with_stack: bool| {
            w.cs_string(""); // item name
            if with_stack {
                w.i32(0); // stack
            }
            if version >= 36 {
                w.u8(0); // prefix
            }
        };
        for _ in 0..8 {
            legacy(&mut w, false); // armor[0..8]
        }
        if version >= 6 {
            for _ in 0..3 {
                legacy(&mut w, false); // armor[10..13]
            }
        }
        for _ in 0..44 {
            legacy(&mut w, true); // inventory[0..44]
        }
        if version >= 15 {
            for _ in 0..4 {
                legacy(&mut w, true); // inventory[44..48]
            }
        }
        for _ in 0..20 {
            legacy(&mut w, true); // bank[0..20]
        }
        if version >= 20 {
            for _ in 0..20 {
                legacy(&mut w, true); // bank2[0..20]
            }
        }
        if version >= 11 {
            for _ in 0..10 {
                w.i32(0); // buffType (count 10 below 74)
                w.i32(0); // buffTime
            }
        }
        w.i32(-1); // spawn-point sentinel (`:56324-56335`)
        if version >= 16 {
            w.boolean(false); // hbLocked (`:56336-56339`)
        }
        w.into_inner()
    }

    /// D3-3 (review P1-2, audit c1464), c13959 — a pre-38 file is a VALID
    /// vanilla character (`Player.cs:55804-55811`, legacy string-item body
    /// `:56230-56293`) the port loads through the legacy walk, so
    /// `GetFileData` never enters its restore arm. Only a buffer whose WHOLE
    /// pre-38 `Deserialize` walk is structurally readable is accepted. A
    /// 17-byte head-only buffer is `EndOfStream` in the C# (release 37 then
    /// reads the `Male` bool `:55931-55934`, the four stats `:55943-55958`,
    /// 21 colour bytes and the legacy item block) -> `UnknownError`
    /// (`:55830-55832`) -> `GetFileData` promotes the `.bak` (`:56598-56604`).
    #[test]
    fn d3_3_a_pre_135_file_does_not_promote_the_bak() {
        let dir = crate::test_world_helpers::test_scratch("plr-pre135-bak");
        let path = dir.join("Ancient.plr");
        // Full release-37 legacy body: no FileMetadata; all pre-38 gates walked.
        let body = legacy_pre_38_body(37, "Ancient");
        std::fs::write(&path, cbc_encrypt(&body)).unwrap();
        let ancient = std::fs::read(&path).unwrap();
        let bak_bytes = cbc_encrypt(&serialize_plaintext(&PlayerFileWrite {
            name: "Newer".into(),
            ..sample()
        }));
        std::fs::write(backup_path(&path), &bak_bytes).unwrap();
        let ancient_loaded =
            read_player_file(&path).expect("the valid pre-38 legacy character loads (c13959)");
        assert_eq!(ancient_loaded.name, "Ancient");
        assert_eq!(ancient_loaded.hair, 1);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            ancient,
            "the valid pre-38 character is untouched"
        );
        assert_eq!(
            std::fs::read(backup_path(&path)).unwrap(),
            bak_bytes,
            "the .bak is not promoted over a valid file"
        );
        // c1464: the 17-byte head-only shape is damaged, not the valid pre-38
        // shape — the restore arm promotes the .bak and reloads it.
        let mut short = Writer::new();
        short.i32(37);
        short.cs_string("Ancient");
        short.u8(0); // difficulty
        short.i32(1); // hair
        let short_plain = short.into_inner();
        assert_eq!(short_plain.len(), 17);
        assert!(!looks_like_legacy_player(&short_plain));
        std::fs::write(backup_path(&path), &bak_bytes).unwrap();
        std::fs::write(&path, cbc_encrypt(&short_plain)).unwrap();
        let recovered =
            read_player_file(&path).expect("the short pre-38 buffer restores from the .bak");
        assert_eq!(recovered.name, "Newer");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            bak_bytes,
            "the .bak replaced the truncated file"
        );
        // A release-<135 header that cannot deliver the legacy head is damage,
        // not a valid old character: the restore arm may run again.
        std::fs::write(backup_path(&path), &bak_bytes).unwrap();
        let mut bad = Writer::new();
        bad.i32(134);
        bad.u8(0x80); // an unterminated 7-bit string length
        std::fs::write(&path, cbc_encrypt(&bad.into_inner())).unwrap();
        let recovered =
            read_player_file(&path).expect("damaged pre-135 header restores from the .bak");
        assert_eq!(recovered.name, "Newer");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1451 / c13959 — `LoadPlayer` has NO lower release bound
    /// (`Player.cs:55803-55819`: it only compares `>= 135` and `> 329`), and
    /// `Deserialize`'s `release < 38` gates apply to every non-positive release
    /// too. A fully readable release-0 / negative legacy body loads (the
    /// legacy string-item walk); a truncated head is damage (`Truncated`).
    #[test]
    fn c1451_a_nonpositive_release_legacy_body_is_recognised() {
        for version in [0, -5] {
            let body = legacy_pre_38_body(version, "Zero");
            assert!(looks_like_legacy_player(&body), "release {version} full body");
            let loaded = read_player_bytes(&body)
                .expect("a valid non-positive-release legacy body loads (c13959)");
            assert_eq!(loaded.name, "Zero");
            assert_eq!(loaded.hair, 1);
            assert_eq!(loaded.super_cart, 2);
            let mut short = Writer::new();
            short.i32(version);
            short.cs_string("Zero");
            short.i32(1); // hair; stats/colors/legacy block missing
            let short = short.into_inner();
            assert!(!looks_like_legacy_player(&short), "release {version} short head");
            assert!(matches!(
                read_player_bytes(&short),
                Err(PlayerFileError::Truncated("pre-135"))
            ));
        }
    }

    /// c1456 — `PlayerFileData.Rename` (`IO/PlayerFileData.cs:210-217`) has no
    /// version gate: it trims the name and calls `SavePlayer`, whose
    /// `InternalSavePlayerFile` (`Player.cs:55461-55463`) writes release 329,
    /// the `FileMetadata` (a pre-135 load synthesises it via `FromCurrentSettings`:
    /// `LoadPlayer:55804-55811`) and the FULL `Serialize`. A renamed pre-135
    /// character is therefore re-saved as a release-329 file with the 20-byte
    /// metadata prologue (name at offset 24), never kept as a release-134
    /// splice (c13960/c13963/c13966).
    #[test]
    fn c1456_rename_resaves_a_pre_135_player_as_release_329() {
        let dir = crate::test_world_helpers::test_scratch("plr-rename-pre135");
        let path = dir.join("Old.plr");
        // A release-134 numeric-layout body (no FileMetadata; gates per
        // `Player.cs:55858-56489` as the port's `read_player_fields` walks them).
        let mut w = Writer::new();
        w.i32(134);
        w.cs_string("Oldtimer"); // 1 + 8 = 9 bytes (name at offset 4)
        w.u8(0); // difficulty
        w.i32(7); // hair (no playtime i64 below 138)
        w.u8(0); // hairDye (>= 82)
        w.bytes(&[0, 0]); // hideVisibleAccessory (>= 124)
        w.u8(0); // hideMisc (>= 119)
        w.u8(3); // skinVariant (>= 107)
        for v in [100, 100, 20, 20] {
            w.i32(v);
        }
        w.boolean(false); // extraAccessory (>= 125)
        w.i32(0); // taxMoney (>= 128, `:55991-55994`)
        w.bytes(&[0; 21]); // colours
        for _ in 0..20 {
            w.i32(0);
            w.u8(0); // armor (>= 124, no favorite < 322)
        }
        for _ in 0..10 {
            w.i32(0);
            w.u8(0); // dye (>= 124)
        }
        for _ in 0..58 {
            w.i32(0);
            w.i32(0);
            w.u8(0);
            w.boolean(false); // inventory (>= 58, favourite >= 114)
        }
        for _ in 0..4 {
            w.i32(0);
            w.u8(0);
            w.i32(0);
            w.u8(0); // misc (< 136 skips slot 1: four pairs)
        }
        for _ in 0..40 {
            w.i32(0);
            w.i32(0);
            w.u8(0); // bank (>= 58)
        }
        for _ in 0..40 {
            w.i32(0);
            w.i32(0);
            w.u8(0); // bank2 (>= 58)
        }
        for _ in 0..22 {
            w.i32(0);
            w.i32(0); // buffs (22 pairs at 74..251)
        }
        w.i32(-1); // spawn sentinel
        w.boolean(false); // hbLocked (>= 16)
        w.bytes(&[0; 13]); // hideInfo (>= 115)
        w.i32(0); // angler (>= 98); nothing higher is gated below 162
        let raw = cbc_encrypt(&w.into_inner());
        std::fs::write(&path, &raw).unwrap();
        rename_player_file(&path, "  Renamed  ").unwrap();
        // `InternalSavePlayerFile:55453-55456`: the previous bytes become .bak.
        assert_eq!(std::fs::read(backup_path(&path)).unwrap(), raw);
        let renamed_raw = std::fs::read(&path).unwrap();
        let renamed_plain = cbc_decrypt(&renamed_raw);
        let renamed = read_player_bytes(&renamed_plain).unwrap();
        assert_eq!(renamed.name, "Renamed");
        // `InternalSavePlayerFile:55461-55463`: release 329 + `FileMetadata.Write`
        // + the full `Serialize` — a rename is an ordinary save.
        assert_eq!(
            i32::from_le_bytes(renamed_plain[..4].try_into().unwrap()),
            RELEASE,
            "C# Rename re-saves the character as release 329, not release 134"
        );
        assert_eq!(
            u64::from_le_bytes(renamed_plain[4..12].try_into().unwrap()),
            FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56),
            "the re-save writes the 20-byte FileMetadata prologue"
        );
        assert_eq!(
            &renamed_plain[24..32],
            b"\x07Renamed".as_slice(),
            "Serialize's name field follows the release + metadata (`:55475`)"
        );
        assert_eq!(renamed.hair, 7);
        assert_eq!(renamed.skin_variant, 3);
        assert_eq!(renamed.life_max, 100);
        // Modern (release >= 135) rename still skips the 24-byte prologue.
        let modern_path = dir.join("Modern.plr");
        let modern = write_player_bytes(&PlayerFileWrite {
            name: "Old".into(),
            ..sample()
        });
        std::fs::write(&modern_path, &modern).unwrap();
        rename_player_file(&modern_path, "  New  ").unwrap();
        let renamed =
            read_player_bytes(&cbc_decrypt(&std::fs::read(&modern_path).unwrap())).unwrap();
        assert_eq!(renamed.name, "New");
        assert_eq!(renamed.inventory, sample().inventory);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1457 — a rename is a C# `SavePlayer` -> `Serialize` (`Player.cs:55632-
    /// 55633`), so `lastTimePlayerWasSaved` is re-stamped on every rename.
    /// The field is located by the serialized layout (not by searching for the
    /// old value), so an old stamp of 0 or one that also occurs elsewhere in
    /// the body is still replaced.
    #[test]
    fn c1457_rename_restamps_the_saved_timestamp_structurally() {
        use tr_core::clock::{from_binary_ticks, TICKS_AT_UNIX_EPOCH};
        let dir = crate::test_world_helpers::test_scratch("plr-rename-restamp");
        // 1. Zero old stamp (the fresh sample): the old value search returned
        // early; the structural walk must still stamp the field.
        let zero_path = dir.join("Zero.plr");
        let zero = write_player_bytes(&PlayerFileWrite {
            name: "Old".into(),
            ..sample()
        });
        std::fs::write(&zero_path, &zero).unwrap();
        rename_player_file(&zero_path, "New").unwrap();
        let zero_plain = cbc_decrypt(&std::fs::read(&zero_path).unwrap());
        let zero_renamed = read_player_bytes(&zero_plain).unwrap();
        assert_eq!(zero_renamed.name, "New");
        assert_ne!(zero_renamed.last_saved_binary, 0, "the zero stamp is replaced");
        assert_eq!(zero_renamed.last_saved_binary as u64 >> 62, 1, "kind Utc");
        assert!(
            from_binary_ticks(zero_renamed.last_saved_binary) >= TICKS_AT_UNIX_EPOCH,
            "the fresh stamp sits after the Unix epoch"
        );
        assert_eq!(zero_renamed.inventory, sample().inventory);
        // The stamp sits at the structural offset 2842 (the 3-byte name is 3
        // bytes shorter than "Belsin"'s 2845; `Serialize:55632-55633` is right
        // after the dead bool at 2841).
        assert_eq!(
            i64::from_le_bytes(zero_plain[2842..2850].try_into().unwrap()),
            zero_renamed.last_saved_binary,
            "the refreshed bytes are the file's lastTimePlayerWasSaved field"
        );
        // 2. Non-unique old stamp: the 8 bytes of the old stamp also appear in
        // a dialogue string, so the old windows() search bailed out. The
        // structural walk still restamps the real field and leaves the
        // dialogue untouched.
        let old_stamp: i64 = 0x0001_0000_0000_0100;
        let decoy = String::from_utf8(old_stamp.to_le_bytes().to_vec()).unwrap();
        let dup = PlayerFileWrite {
            name: "Old".into(),
            last_saved_binary: old_stamp,
            dialogues: vec![decoy.clone()],
            ..sample()
        };
        let dup_plain = serialize_plaintext(&dup);
        assert!(
            dup_plain.windows(8).filter(|w| *w == &old_stamp.to_le_bytes()[..]).count() >= 2,
            "the old stamp value occurs at least twice before the rename"
        );
        let dup_path = dir.join("Dup.plr");
        std::fs::write(&dup_path, write_player_bytes(&dup)).unwrap();
        rename_player_file(&dup_path, "New").unwrap();
        let dup_renamed =
            read_player_bytes(&cbc_decrypt(&std::fs::read(&dup_path).unwrap())).unwrap();
        assert_eq!(dup_renamed.name, "New");
        assert_ne!(dup_renamed.last_saved_binary, old_stamp, "the duplicate value does not block");
        assert_eq!(dup_renamed.last_saved_binary as u64 >> 62, 1, "kind Utc");
        assert_eq!(dup_renamed.dialogues, vec![decoy], "the decoy dialogue is untouched");
        assert_eq!(dup_renamed.inventory, sample().inventory);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A01-0025 — a genuine vanilla release-279 file chopped at the block
    /// boundary right after the inventory (`hideMisc` `Player.cs:55916-55919`
    /// present, only the two unlock bools the 279 gates read `:55959-55962`/
    /// `:55987-55990`) must NOT load through the port-only subset shim: its
    /// zero tail satisfies `envelope_ends_at` at the subset stop, but the
    /// one-byte shift (`hideMisc` read as `skinVariant`) turns the stats into
    /// garbage. The loader reports Truncated and `read_player_file` promotes
    /// `<path>.bak` (`Player.cs:56598-56604`).
    #[test]
    fn a01_0025_truncated_vanilla_279_is_not_taken_for_the_subset_shim() {
        let mut w = Writer::new();
        w.i32(279);
        w.u64(FILE_METADATA_MAGIC | (FILE_TYPE_PLAYER << 56));
        w.u32(0);
        w.u64(0);
        w.cs_string("Belsin");
        w.u8(0); // difficulty
        w.u64(0); // playtime
        w.i32(0); // hair
        w.u8(0); // hairDye
        w.bytes(&[0, 0]); // hide BitsBytes
        w.u8(0); // hideMisc (>= 119)
        w.u8(0); // skinVariant
        for v in [100, 100, 20, 20] {
            w.i32(v);
        }
        w.boolean(false); // extraAccessory (>= 125)
        w.boolean(false); // dd2 (>= 182)
        w.i32(0); // tax
        w.i32(0); // deathsPVE (>= 254)
        w.i32(0); // deathsPVP (>= 254)
        w.bytes(&[0; 21]); // colors
        for _ in 0..30 {
            w.i32(0); // armor + dye pairs, no favourited (< 322)
            w.u8(0);
        }
        for _ in 0..58 {
            w.bytes(&[0; 10]); // inventory triples + favourited
        }
        let mut plain = w.into_inner();
        assert_eq!(plain.len(), 830, "the vanilla 279 header ends after the inventory");
        plain.resize(848, 0); // the next 16-byte ciphertext block boundary
        assert!(
            matches!(read_player_bytes(&plain), Err(PlayerFileError::Truncated(_))),
            "a chopped vanilla 279 file must not load through the legacy subset shim"
        );
        // The disk wrapper restores the .bak instead of accepting the damage.
        let dir = crate::test_world_helpers::test_scratch("a01-0025-truncated-279");
        let path = dir.join("Vanilla.plr");
        std::fs::write(&path, cbc_encrypt_legacy(&plain)).unwrap();
        std::fs::write(
            backup_path(&path),
            write_player_bytes(&PlayerFileWrite { name: "Backup".into(), ..sample() }),
        )
        .unwrap();
        let restored = read_player_file(&path).expect("the .bak is promoted");
        assert_eq!(restored.name, "Backup");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A01-0058 — `Player.KillMeForGood` (`Player.cs:39168-39184`) deletes ONLY
    /// the `.plr` and `<path>.bak` and leaves the star in the central
    /// `FavoritesFile` (`IO/FileData.cs:35`); the hardcore deletion must not
    /// drop the `favorites.json` row or the legacy `.trfav` marker.
    #[test]
    fn a01_0058_hardcore_delete_keeps_the_favorite_entry_and_marker() {
        let dir = crate::test_world_helpers::test_scratch("a01-0058-hardcore-fav");
        let path = dir.join("Doomed.plr");
        std::fs::write(&path, b"x").unwrap();
        std::fs::write(backup_path(&path), b"y").unwrap();
        set_favorite_marker(&path, true).unwrap();
        std::fs::write(favorite_marker_path(&path), b"").unwrap(); // legacy marker
        assert!(is_favorite_marker(&path));
        kill_player_files(&path);
        assert!(!path.exists(), "the .plr is deleted");
        assert!(!backup_path(&path).exists(), "the .bak is deleted");
        assert!(is_favorite_marker(&path), "the favorites.json entry survives (C#)");
        assert!(favorite_marker_path(&path).exists(), "the legacy marker is not touched");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A08-0378 — the listing takes one [`FavoritesSnapshot`] of
    /// `favorites.json` per directory instead of re-reading and re-parsing the
    /// JSON for every card (`FavoritesFile.Load` once, `FileData.cs:35`).
    /// Removing the file after the snapshot proves the flag comes from memory;
    /// the legacy `.trfav` fallback still applies to files absent from the
    /// snapshot.
    #[test]
    fn a08_0378_favorites_snapshot_reads_the_store_once() {
        let dir = crate::test_world_helpers::test_scratch("a08-0378-fav-snapshot");
        let starred = dir.join("Starred.plr");
        let other = dir.join("Other.plr");
        std::fs::write(&starred, b"x").unwrap();
        std::fs::write(&other, b"y").unwrap();
        std::fs::write(
            dir.join("favorites.json"),
            br#"{"Player":{"Starred.plr":true}}"#,
        )
        .unwrap();
        std::fs::write(favorite_marker_path(&other), b"").unwrap(); // legacy marker
        let snapshot = FavoritesSnapshot::load_for_dir(&dir);
        std::fs::remove_file(dir.join("favorites.json")).unwrap();
        assert!(
            snapshot.is_favorite(&starred),
            "the snapshot answers from the JSON it loaded once"
        );
        assert!(
            snapshot.is_favorite(&other),
            "a file absent from the store still honours its .trfav marker"
        );
        assert!(
            !is_favorite_marker(&starred),
            "a fresh read no longer sees the removed favorites.json"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0345 — `FavoritesFile.Save` (`IO/FavoritesFile.cs:67-68`):
    /// `_ourEncoder.GetBytes` writes UTF-8 WITHOUT the BOM preamble; the
    /// old port BOM is still tolerated on read (`:90`).
    #[test]
    fn a5_c0345_favorites_json_is_saved_without_a_bom() {
        let dir = crate::test_world_helpers::test_scratch("a5-c0345-fav-bom");
        let path = dir.join("Hero.plr");
        std::fs::write(&path, b"x").unwrap();
        set_favorite_marker(&path, true).unwrap();
        let fav = dir.join("favorites.json");
        let bytes = std::fs::read(&fav).unwrap();
        assert!(
            !bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
            "C# GetBytes never emits the UTF-8 preamble"
        );
        assert_eq!(bytes[0], b'{', "the file starts directly with the JSON object");
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed["Player"]["Hero.plr"], serde_json::Value::Bool(true));
        assert!(is_favorite_marker(&path));
        // A legacy port file WITH BOM still loads (read-side tolerance kept).
        let bom = [
            &[0xEFu8, 0xBB, 0xBF][..],
            br#"{"Player":{"Old.plr":true}}"#,
        ]
        .concat();
        std::fs::write(&fav, bom).unwrap();
        assert!(
            is_favorite_marker(&dir.join("Old.plr")),
            "the BOM-prefixed legacy store is still readable"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0346 — `PlayerFileData.cs:57` / `FavoritesFile.cs:38-46`: clearing
    /// on character creation drops the legacy `.trfav` marker even when
    /// `favorites.json` does not exist yet, so a new same-name character
    /// does not inherit the star; the JSON row is removed too when present.
    #[test]
    fn a5_c0346_clear_favorite_entry_removes_legacy_trfav_without_json() {
        let dir = crate::test_world_helpers::test_scratch("a5-c0346-clear-fav");
        let path = dir.join("Twin.plr");
        std::fs::write(&path, b"x").unwrap();
        std::fs::write(favorite_marker_path(&path), b"").unwrap();
        assert!(!dir.join("favorites.json").exists(), "no JSON store yet");
        assert!(is_favorite_marker(&path), "legacy marker stars the file");
        clear_favorite_entry(&path);
        assert!(
            !favorite_marker_path(&path).exists(),
            "legacy marker removed regardless of favorites.json"
        );
        assert!(!dir.join("favorites.json").exists(), "no empty store created");
        assert!(!is_favorite_marker(&path), "the new character does not inherit the star");
        // With the store present: both the JSON row and the marker go.
        set_favorite_marker(&path, true).unwrap();
        std::fs::write(favorite_marker_path(&path), b"").unwrap();
        assert!(is_favorite_marker(&path));
        clear_favorite_entry(&path);
        assert!(!favorite_marker_path(&path).exists());
        assert!(!is_favorite_marker(&path), "JSON row removed");
        assert!(dir.join("favorites.json").exists(), "the store file stays");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A01-0059 — the rename load draws a rejected-prefix re-roll on the
    /// caller's `Main.rand` stream (`Player.cs:55789-55792`), not on a fresh
    /// `UnifiedRandom(0)` (`rename_player_file_with_rng`).
    #[test]
    fn a01_0059_rename_loads_on_the_caller_rng_stream() {
        let mut written = sample();
        // PrefixID.Legendary (81) on the Lava Waders (908): `Item.Prefix(81)`
        // rejects it and re-rolls on the accessory table (c13892-c13899).
        written.armor[3] = (908, 81, false);
        let plain = serialize_plaintext(&written);
        let dir = crate::test_world_helpers::test_scratch("a01-0059-rename-rng");
        let path = dir.join("Rng.plr");
        std::fs::write(&path, cbc_encrypt(&plain)).unwrap();
        let mut caller = tr_core::UnifiedRandom::new(424242);
        let mut twin = caller.clone();
        let expected = read_player_bytes_with_rng(&plain, &mut twin)
            .unwrap()
            .armor[3]
            .1;
        rename_player_file_with_rng(&path, "  New  ", &mut caller).unwrap();
        assert_ne!(
            caller,
            tr_core::UnifiedRandom::new(424242),
            "the caller stream advances on the re-roll"
        );
        assert_eq!(caller, twin, "the rename consumed the same draws as the load");
        let renamed = read_player_bytes(&cbc_decrypt(&std::fs::read(&path).unwrap())).unwrap();
        assert_eq!(renamed.name, "New");
        assert_eq!(renamed.armor[3], (908, expected, false));
        // The deterministic wrapper (no caller stream) still renames.
        let zero_path = dir.join("Zero.plr");
        std::fs::write(&zero_path, cbc_encrypt(&plain)).unwrap();
        rename_player_file(&zero_path, "Zero").unwrap();
        let zero = read_player_bytes(&cbc_decrypt(&std::fs::read(&zero_path).unwrap())).unwrap();
        assert_eq!(zero.name, "Zero");
        crate::test_world_helpers::remove_scratch(&dir);
    }
}
