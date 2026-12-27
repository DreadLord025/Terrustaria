//! Sidecar save for the player state (`.trplayer` next to a `.trwld`).
//!
//! The world format stays tile-only; the player's position, HP, mana and hotbar counts live in a
//! small versioned text file. Loading validates that the saved position is not inside a
//! solid tile.
//!
//! ## The FINAL superset contract (W4-g88 fold — g89/g89b/g89c/g90/g55/f33/g90b/a6)
//!
//! Nine lanes touched the post-dye block (eight writers + a6's
//! use-arm-only lane): g89 (`920014cb`,
//! v7 aegis flag), g88 (`f1eb9b60`, v7 life pair), g90 (`1f1b88f0`, v7
//! bread flag), g55 (`cde865fc`, v7 loadout block), f33 (`8a000407`, v7
//! biome-torch pair line), g89b (`9bf03ede`,
//! v8 aegis+gummy unlock pair), g89c (`78766306`, v9 aegis+gummy+ambrosia
//! unlock triple), g90b (`e76ee133`, v7 bread + five one-token shimmer
//! flag lines) and a6 (`f23385e5`, the six shimmer use arms — no sidecar
//! writer; its pearl flag rides `LuckState`). The reconciled SUPERSET
//! (this branch's writer) is version **12**: the v11 layout below, plus
//! (c1222/a13-214) the armor line widened to the C# 20-slot `type prefix
//! favorited` triples (`Player.cs:55535-55540`) and the dye line to the
//! 10-slot triples (`:55541-55546`); a v4-v11 kind-only armor/dye line
//! back-reads with prefix 0 and unfavorited. The unlock line is widened to
//! SIX tokens (the crystal fold — g90b's flags, research/122 §3) plus
//! the appended biome-torch pair line (the f33 fold — research/103 §2b;
//! token 7 stays DD2-RESERVED, the torch pair is NOT an unlock token):
//!
//! 1. the unlock line — `usedAegisFruit usedGummyWorm usedAmbrosia
//!    usedAegisCrystal usedArcaneCrystal usedGalaxyPearl` 0/1 (tokens
//!    1-3 g89c's fruit-first positions kept; tokens 4/5/6 the crystal
//!    trio in the vanilla `.plr` relative order `Player.cs:55504`/
//!    `:55506`/`:55507`; token 7 RESERVED for DD2),
//! 2. the life-maxima pair — `statLifeMax statLifeMax2` (TWO tokens),
//! 3. the mana-maxima pair — `statManaMax statManaMax2` (TWO tokens),
//! 4. the artisan-bread flag line — `ateArtisanBread` 0/1 (ONE token,
//!    after the mana pair per the fold contract),
//! 5. the loadout index line — `currentLoadoutIndex equipShareFlags`
//!    (TWO tokens, g55's block after bread),
//! 6. three stored-set lines — each 20 armor kinds + 10 dye kinds +
//!    10 hide flags + the set's 30-bit share word + the 20 armor + 10 dye
//!    slot prefixes (71 tokens each; a pre-fix 41-token line loads every
//!    prefix 0),
//! 7. the biome-torch pair line — `unlockedBiomeTorches UsingBiomeTorches`
//!    0/1 (TWO tokens, f33's pair, the v11 bump; appended AFTER the
//!    loadout block per research/103 §6 rule 5 — the LAST post-dye line
//!    is its self-identifying position; the pair is NOT unlock tokens —
//!    `unlockedBiomeTorches` is the `:55500` `.plr` bool OUTSIDE the
//!    260+ unlock block, and `UsingBiomeTorches` is the
//!    `builderAccStatus[11]` toggle property, `Player.cs:3937-3951`).
//!
//! The reader tolerates every predecessor. v8/v9/v10/v11: the FIRST
//! post-dye line is positionally the unlock line (g89b/g89c's contract;
//! 1-6 tokens read — a v7 one-token line loads worm/ambrosia/crystals
//! false, a v8 two-token line loads ambrosia/crystals false, a v9
//! three-token line loads the crystal trio false — the v10 back-read;
//! token 7+ reserved); the
//! remaining lines dispatch on TOKEN COUNT/SHAPE
//! — a one-token line is the bread flag, the first two-token line the
//! life pair, the second the mana pair, the two-token line directly
//! BEFORE the first 41-token set line the loadout index line (g55's
//! block self-identifies by its set lines), the LAST two-token line
//! AFTER any set lines the biome-torch pair (the v11 append — a v10
//! file has no line there and loads the pair false). v7: two special
//! recognitions run BEFORE the shape walk — f33's torch-only block
//! (exactly ONE two-token line, both tokens 0/1, no set lines; a maxima
//! pair's permanent half is ≥100/≥20 so the 0/1 gate separates them)
//! and g90b's six-line block (exactly SIX lines, ALL one-token —
//! research/135 §2's rule, read positionally bread/crystal/arcane/pearl/
//! gummy/ambrosia). Otherwise the FIRST one-token line is the aegis
//! flag, the SECOND the bread flag; pairs/loadouts as above.
//! So every single-lane v7, g89b's v8, g89c's v9, the partial supersets
//! and this full superset all load; missing pieces keep their fresh
//! defaults. A LONE one-token v7 line is ambiguous (g90's bread-only file
//! vs g89's flag-only file — research/103 §3: the C# saves
//! `ateArtisanBread` at `Player.cs:55502` and `usedAegisFruit` at `:55505`
//! and loads them from separate positional fields `:55969`/`:55980`), so
//! it is REJECTED — both flags stay false (c1229/a13-224); g90b's
//! six-line block and f33's torch pair load LOSSLESSLY via the v7
//! recognitions. Any merge of the lanes keeps this reader (the superset).
//! Full layout + token reservations + back-compat matrix:
//! `docs/research/103-persist-v7-layout.md` (+ g89d's v9/v10 addendum,
//! `docs/research/122-persist-v9-addendum.md`; the cross-layer ownership:
//! f44c's `docs/research/132-persist-master-map.md` — the torch pair is
//! an L1 `.plr` G7 field with a deliberate L2 dual-carrier, §2c).
//! This file is the merged v12 canonical `.trplayer` writer/reader (the
//! reconciled superset; the v7-v11 back-readers above stay for older
//! sidecars). Version 12 writes/reads the C# 20-armor + 10-dye
//! `type prefix favorited` triples (`Player.cs:55535-55546`) and keeps
//! the post-dye block of v11; a v4-v11 kind-only armor/dye line
//! back-reads with prefix 0 and unfavorited (c12846). Version 13 added the
//! loadout-slot stack counts and the `dh` enabled token; version 14
//! (A09-0377) widens the inventory line to the C# `type stack prefix
//! favorited` quads (`Player.cs:55549-55552`); a v1-v13 `type stack` line
//! back-reads with prefix 0 and unfavorited.
//!
//! ## Scope: live-session mirror, not a full character file (A09-0376)
//!
//! The `.trplayer` sidecar is a live-session mirror of the fields the port
//! needs to resume a session without a readable `.plr` (position, hp/mana,
//! permanent and effective maxima, unlocks, loadouts, the inventory/coin
//! grid, armor/dye rows, kills, the `dh` pair and the biome-torch pair). It
//! is NOT a file-less persistence contract for the whole character: the C#
//! per-character file (`Player.Serialize`, `Player.cs:55481-55616`) also
//! owns `miscEquips`/`miscDyes`, `hideVisibleAccessory`, `hideMisc`, the 13
//! `hideInfo` toggles, active buffs and the four bank/coin/ammo blocks; none
//! of those are written here, so a file-less session (no parked `.plr`:
//! `TR_FAKE_CHARS`, a booted world with no card, or a failed `.plr` read)
//! resets them to defaults on reload. `.plr`-backed characters are
//! unaffected because the `.plr` owns that state (bank/ammo hydration is the
//! CRIT `.plr` gap lane).

use std::path::{Path, PathBuf};

use crate::player::Player;

/// One equipped armor/dye slot exactly as the C# `.plr` writer stores it:
/// `type`, `prefix`, `favorited` (`Player.cs:55535-55546` — 20 armor rows,
/// then 10 dye rows; no stack). Version 12 of the `.trplayer` sidecar;
/// older v4-v11 kind-only lines load with prefix 0 and unfavorited
/// (c1222/a13-214).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EquipSlotSave {
    pub kind: u16,
    pub prefix: u16,
    pub favorited: bool,
}

/// One `Player.inventory` slot exactly as the C# `.plr` writer stores it:
/// `type`, `stack`, `prefix`, `favorited` (`Player.cs:55549-55552`).
/// Version 14 of the `.trplayer` sidecar (A09-0377); older v1-v13
/// `type stack` lines load with prefix 0 and unfavorited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InvSlotSave {
    pub kind: u16,
    pub count: u32,
    pub prefix: u16,
    pub favorited: bool,
}

pub struct SavedPlayer {
    pub x: f32,
    pub y: f32,
    pub hp: i32,
    /// `Player.statMana` (`Player.cs:55497`'s write, `:55949`'s read
    /// with the `:55955-55958` 400 clamp) — the live mana pool, the
    /// header line's optional FOURTH token. `None` on files written
    /// before the token landed, so the loader leaves the live pool
    /// (hydrated from the `.plr`) untouched.
    pub mana: Option<i32>,
    /// `Player.statLifeMax` / `statLifeMax2` (`Player.cs:55496`'s write,
    /// `:55944-55948`'s read) — version 7 of the sidecar (W4-g88: the
    /// Life Fruit's permanent +5 and the crystals' +20, `life_fruit.rs`
    /// / `crystals.rs`). Older files load `None` and the loader keeps
    /// the fresh-default maxima. `(permanent, effective)`.
    pub life_max: Option<(i32, i32)>,
    /// `Player.statManaMax` / `statManaMax2` (`Player.cs:55498`'s write,
    /// `:55950-55954`'s read clamp 200) — the v7 superset's mana pair
    /// (W4-g88: the Mana Crystal's permanent +20). `None` on older
    /// files and on g89's flag-only v7. `(permanent, effective)`.
    pub mana_max: Option<(i32, i32)>,
    /// `Player.usedAegisFruit` (`Player.cs:840`, save `:55505` / load
    /// `:55980`) — version 7 of the sidecar (W4-g89's flag, g88's
    /// superset carries it at the SAME post-dye position); older files
    /// load with the unlock absent.
    pub used_aegis_fruit: bool,
    /// `Player.usedGummyWorm` (`Player.cs:846`, save `:55508` / load
    /// `:55983`) — version 8 of the sidecar (W4-g89b `9bf03ede`), the
    /// SECOND token on the unlock line (the superset keeps g89b's
    /// position). The permanent +3 fishing skill (`:12940`).
    pub used_gummy_worm: bool,
    /// `Player.usedAmbrosia` (`Player.cs:848`, save `:55509` / load
    /// `:55984`) — version 9 of the sidecar (W4-g89c `78766306`), the
    /// THIRD token on the unlock line (the superset keeps g89c's
    /// position). The permanent mining/placement speed
    /// (`:12944`).
    pub used_ambrosia: bool,
    /// `Player.usedAegisCrystal` (`Player.cs:838`, save `:55504` / load
    /// `:55979`) — version 10 of the sidecar (the crystal fold: g90b
    /// `e76ee133`'s flag, a6 `f23385e5`'s 5337 use arm), the FOURTH
    /// token on the unlock line (the vanilla `.plr` relative order among
    /// the crystal trio). The permanent +0.2 life-regen ramp
    /// (`:19214`). Older files load false (ctor `:56805`).
    pub used_aegis_crystal: bool,
    /// `Player.usedArcaneCrystal` (`Player.cs:842`, save `:55506` / load
    /// `:55981`) — version 10 (g90b/a6), the FIFTH token on the unlock
    /// line. The permanent mana-regen rows (`:19538` delay −0.05 +
    /// `:19561` regen +statManaMax2/50). Older files load false
    /// (ctor `:56807`).
    pub used_arcane_crystal: bool,
    /// `Player.usedGalaxyPearl` (`Player.cs:844`, save `:55507` / load
    /// `:55982`) — version 10 (g90b/a6), the SIXTH token on the unlock
    /// line. The permanent +0.03 luck (`:29385`). g90b's shape
    /// kept: the Player field is the persistence owner; `update_luck`
    /// mirrors it into `LuckState.used_galaxy_pearl` (a6's use arm sets
    /// the LuckState field directly — the merger reconciles per
    /// research/138). Older files load false (ctor `:56808`).
    pub used_galaxy_pearl: bool,
    /// `Player.ateArtisanBread` (`Player.cs:2032`) — version 7 (W4-g90,
    /// folded into the superset as the FOURTH post-dye line); older files
    /// load false (the ctor default, `Player.cs:56804`). The vanilla
    /// persists it in the `.plr` (`Serialize:55502`, `Deserialize:55969`,
    /// gate 256); the port's live-session sidecar carries it so the
    /// permanent +4 crafting reach survives a `.trwld` reload.
    pub ate_artisan_bread: bool,
    /// `Player.unlockedBiomeTorches` (`Player.cs:2030`, save `:55500` /
    /// load `:55965`, gate 229) — the Torch God's Favor permanent unlock
    /// (W4-f33 `8a000407`'s pair, folded as the v11 torch line AFTER the
    /// loadout block — research/103 §2b). NOT an unlock-line token: the
    /// `.plr` writes it OUTSIDE the 260+ block. Older files load false.
    /// The use arm (5043) + the conversion consumers stay f33's lane.
    pub unlocked_biome_torches: bool,
    /// `Player.UsingBiomeTorches` (`Player.cs:3937-3951` — the
    /// `unlockedBiomeTorches && builderAccStatus[11] == 0` property,
    /// save `:55501` / load `:55966`) — the builder-toggle half of the
    /// f33 pair (v11). The restore writes the toggle through the
    /// property setter (`builder_acc_status[11]`), never a second
    /// field. Older files load false.
    pub using_biome_torches: bool,
    /// `Player.CurrentLoadoutIndex` (`Player.cs:3194`) — version 7
    /// (W4-g55 `cde865fc`, folded AFTER the bread line per the superset
    /// contract); older files load on loadout 0. The active set rides the
    /// `armor`/`dye` lines; this is which of the three sets is live.
    pub current_loadout_index: usize,
    /// `Player.Loadouts[3]` (`Player.cs:3187-3192`) — version 7 (W4-g55);
    /// older files load three empty sets. Each stored set is 20 armor
    /// kinds + 10 dye kinds + 10 hide flags + the 30-bit share word, plus
    /// (a15-persist01-3) the 20 armor + 10 dye slot prefixes — the C#
    /// `EquipmentLoadout.Serialize` writes each slot through
    /// `Item.Serialize(writer, writeFavorite: true)`
    /// (`EquipmentLoadout.cs:31-45`, `Item.cs:42102-42111`: type, stack,
    /// prefix, favorited). A pre-fix 41-token line loads every prefix 0.
    pub loadouts: [crate::loadout::EquipmentLoadout; 3],
    /// The LIVE equip set's share flags (`Item.favorited` over armor[0..20]
    /// then dye[0..10]) — version 7 (W4-g55); older files load 0.
    pub equip_share_flags: u32,
    /// The `(kind, count)` view of the 50-slot grid (kept for all versions).
    pub inventory: [(u16, u32); 50],
    /// `Player.inventory[0..50]`'s full v14 `type stack prefix favorited`
    /// rows (`Player.cs:55549-55552`, A09-0377). Older v1-v13 `type stack`
    /// lines load with prefix 0 and unfavorited.
    pub inventory_slots: [InvSlotSave; 50],
    pub coins: u64,
    /// `Player.armor[0..3]` item ids — head, body, legs (0 = empty), the
    /// vanilla `type, prefix, favorited` triple per slot
    /// (`Player.cs:55535-55540`). Version 4 of the sidecar; older files load
    /// with all three empty. The full 20-row shape rides [`Self::armor_slots`].
    pub armor: [u16; 3],
    /// `Player.armor[0..20]`'s full `type`/`prefix`/`favorited` rows
    /// (`Player.cs:55535-55540`), version 12 (c1222/a13-214): 3 armor + 7
    /// accessory (+2 hidden) rows, then the 10 vanity/social rows. Older
    /// files (v4-v11) load the first three kinds here with prefix 0,
    /// unfavorited.
    pub armor_slots: [EquipSlotSave; 20],
    /// `Player.dye[0..10]` item ids (0 = empty) — version 6; older files load
    /// with all ten empty. The vanilla writes the dye array straight after
    /// the armor, `type, prefix, favorited` per slot without a stack
    /// (`Player.cs:55541-55546`); the full rows ride [`Self::dye_slots`].
    pub dye: [u16; 10],
    /// `Player.dye[0..10]`'s full `type`/`prefix`/`favorited` rows
    /// (`Player.cs:55541-55546`), version 12 (c1222/a13-214). Older files
    /// (v6-v11) load the ten kinds here with prefix 0, unfavorited.
    pub dye_slots: [EquipSlotSave; 10],
    /// `Main.BestiaryTracker.Kills`' pairs — version 5; older files load
    /// with none. Vanilla keeps the same pairs in world-file section 11
    /// (`NPCKillsTracker.Save`, M6-SAVE-1's scope).
    pub kills: Vec<(String, i32)>,
    /// `Player.extraAccessory` (`Player.cs:852`, the Demon Heart's permanent
    /// sixth accessory slot, use-grant `:45669`) — version 7 of the sidecar
    /// (W4-g87). The `.plr` half (`Serialize:55499`) is the f44 verify-sweep's
    /// lane; this is the live-session `.trplayer` carrier. Older files load
    /// false. Rides the self-identifying `dh` line (the g88 research/103 §6
    /// rule-5 contract — a sentinel prefix, never a bare numeric line), which
    /// the writer re-emits from the live pair (c1227/a13-215).
    pub extra_accessory: bool,
    /// `Player.unlockedSuperCart` (`Player.cs:2036`, the Minecart Powerup's
    /// permanent Super Cart unlock, use-grant `:45681`) — version 7 (W4-g87),
    /// the second token of the `dh` line. The `.plr` half is the super-cart
    /// BitsByte (`Serialize:55638-55642`, load `:56436-56438`; f44's lane).
    /// Older files load false.
    pub unlocked_super_cart: bool,
    /// `Player.enabledSuperCart` (`Player.cs:2038`, ctor default true; the
    /// `UsingSuperCart` getter `:3953-3967` gates it on `unlockedSuperCart`) —
    /// the THIRD token of the `dh` line (v13; C# BitsByte bit 1, save
    /// `:55638-55642` / load `:56436-56438`). A legacy 2-token `dh` line or a
    /// pre-`dh` sidecar loads true (the ctor default).
    pub enabled_super_cart: bool,
}

pub fn player_path(world: &Path) -> PathBuf {
    world.with_extension("trplayer")
}

/// The character-scoped player-state sidecar:
/// `<plr-folder>/<world-stem>.trplayer` (the [`map_path_for_player`]
/// derivation). C# keeps the whole player state inside the per-character
/// `.plr` (`Player.InternalSavePlayerFile`, `Player.cs:55440-55471`:
/// `playerFile.Path`, no world-keyed player file), so the world-adjacent
/// [`player_path`] stays only as the file-less session fallback — two
/// characters on one world must not share one state file. Callers pass the
/// active character's `.plr` path.
pub fn player_path_for_player(world: &Path, player_path: &Path) -> PathBuf {
    map_path_for_player(world, player_path).with_extension("trplayer")
}

/// `Item.netDefaults`' id normalisation (`Item.cs:42122-42125`, the
/// `type >= ItemID.Count` branch of `Item.DeserializeFrom` via
/// `netDefaults(int type)` at `Item.cs:1206`; the inventory load loop
/// mirrors it at `Player.cs:56067-56079`, branch `:56070-56079`): a kind
/// the registry does not know (a foreign or future-file id) turns to air
/// instead of a phantom `"Item"` slot. Also applies `FixAgainstExploit`'s
/// banned-set gate (`Item.cs:41682-41686`:
/// `ItemsThatShouldNotBeInInventory[type]` -> `TurnToAir()`).
fn sanitize_kind(kind: u16) -> u16 {
    if crate::registry::get(kind).is_some()
        && !tr_core::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&kind)
    {
        kind
    } else {
        0
    }
}

/// One stored loadout slot from its kind: a single-stack item (the sidecar
/// carries kinds + prefixes, like the `armor`/`dye` lines — no stack), or
/// air for kind 0 (W4-g55 `d2210b91`'s helper, folded verbatim).
fn loadout_item(kind: u16) -> crate::item::ItemSlot {
    loadout_item_with_prefix(kind, 0)
}

/// [`loadout_item`] with the stored slot's prefix (a15-persist01-3): the C#
/// `EquipmentLoadout.Serialize` writes each slot through
/// `Item.Serialize(writer, writeFavorite: true)` (`EquipmentLoadout.cs:31-45`),
/// and `Item.cs:42102-42111` writes `type, stack, prefix, favorited` — the
/// prefix and the stack are part of the persisted slot. `FixAgainstExploit`
/// (`Item.cs:41688-41695`) resets a prefix the item cannot roll and clamps a
/// stack over `maxStack` (`:41687-41690`).
fn loadout_item_with_prefix(kind: u16, prefix: u16) -> crate::item::ItemSlot {
    loadout_item_with_count(kind, prefix, 1)
}

/// [`loadout_item_with_prefix`] carrying the stored slot's stack count
/// (c12882): `Item.DeserializeFrom` restores `stack` after `netDefaults`
/// (`Item.cs:42113-42120`) and `EquipmentLoadout.Swap` swaps the whole
/// `ItemSlot` including its count (`EquipmentLoadout.cs:63-80`), so the
/// sidecar's 30 appended count tokens (`type`-less kind rows + count rows)
/// restore a stacked armor/dye loadout slot; legacy 41/71-token lines pass 1.
fn loadout_item_with_count(kind: u16, prefix: u16, count: u32) -> crate::item::ItemSlot {
    let kind = sanitize_kind(kind);
    if kind == 0 {
        crate::item::EMPTY_SLOT
    } else {
        crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: count.min(crate::registry::max_stack(kind)),
            prefix: sanitize_prefix(kind, prefix),
        }
    }
}

/// `Item.FixAgainstExploit`'s prefix reset (`Item.cs:41688-41695`): a prefix
/// the kind cannot roll resets to 0 (`ResetPrefix`).
fn sanitize_prefix(kind: u16, prefix: u16) -> u16 {
    if prefix == 0 {
        return 0;
    }
    match crate::prefix::rollable_prefixes(kind) {
        Some(set) if set.contains(&prefix) => prefix,
        _ => 0,
    }
}
/// W4-g56 — the void-vault favorites sidecar: `<world>.trvault` beside the
/// `.trwld`/`.trplayer`. The C# rides `bank4.item[i].favorited` in the `.plr`
/// (`Player.cs:55579-55585`, the favourited bool at release >= 255,
/// `Deserialize:56212-56222`; research/99 row 47) plus the `voidVaultInfo` BitsByte
/// (`:55586`, gate 199, row 48). The port's `.plr` writer (`player_file.rs`)
/// emits those rows at fresh-ctor defaults and its reader drops them — the
/// full bank4 byte-shape is W4-f44's lane (`task/W4-f44-save-plr-2`, the
/// `PlayerFile.bank4` model + the verify-sweep), and the live-session
/// `.trplayer` superset is W4-g88's lane (v7-v11). Until those land the vault
/// favorites persist in this self-contained sidecar (the `.trfav` marker
/// precedent, `player_file.rs:1058`): a 40-char `0`/`1` string, one per bank4
/// slot, index 0 first. The `.plr` contract is documented in
/// `docs/ANALYSIS.md` ("W4-g56 void-vault favorites sidecar contract") and
/// `docs/research/274-void-family-bible.md` §1 (the RETIRE verdict): the
/// sidecar COEXISTS through the f44/g88 folds — f44's `.plr` writers emit
/// bank4 at fresh defaults (no live-session re-save on any tip), so this
/// write retires only when character-load hydration AND the exit-save both
/// land; restore `.plr` first, sidecar second (f44 research/132 §2c).
pub fn vault_favorites_path(world: &Path) -> PathBuf {
    world.with_extension("trvault")
}

/// W4-g56 character-scoped vault-favorites path:
/// `<player-folder>/vault.trvault` (the `.plr` folder, NO world stem).
/// C# stores `bank4.item[i].favorited` inside the character file
/// (`Player.cs:55579-55585`), never the world, so one character has ONE
/// 40-bit mask regardless of which world it plays; the world-adjacent
/// [`vault_favorites_path`] is only the no-character fallback. (c12852: the
/// old world-stem name split a character's favorites per world.)
pub fn vault_favorites_path_for_player(_world: &Path, player_path: &Path) -> PathBuf {
    player_path.with_extension("").join("vault.trvault")
}

fn write_vault_favorites(
    path: &Path,
    favorites: &[bool; crate::bank::BANK_SLOTS],
) -> std::io::Result<()> {
    let mut s = String::with_capacity(crate::bank::BANK_SLOTS);
    for f in favorites {
        s.push(if *f { '1' } else { '0' });
    }
    // One previous generation is kept and the live file is replaced
    // atomically (`Player.cs:55453-55456`: the `.plr` writer copies the old
    // file to `path + ".bak"` before truncating it), so a torn write can
    // never leave the only copy half-written. c12853: only a valid live mask
    // is rotated over the `.bak` — a damaged live file must not clobber the
    // good previous generation.
    if parse_vault_favorites(path).is_some() {
        // c12862: propagate a failed backup copy (the C# `FileUtilities.Copy`
        // rethrows) instead of silently saving with no previous generation.
        std::fs::copy(path, path.with_extension("trvault.bak"))?;
    }
    // A09-0182/A09-0183 (`MapHelper.cs:3059-3062` creates the character
    // folder only on the map-save path, which the port skips when
    // `MapEnabled` is off): create the parent folder here so the per-character
    // sidecar write cannot fail with `NotFound` (idempotent).
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("trvault.tmp");
    std::fs::write(&tmp, s)?;
    std::fs::rename(&tmp, path)
}

/// Parse ONE vault-favorites file (no fallback): `Some` only for a mask that
/// is exactly `BANK_SLOTS` of `0`/`1`.
fn parse_vault_favorites(path: &Path) -> Option<[bool; crate::bank::BANK_SLOTS]> {
    // a15-persist01-9: the mask is fixed-width, so cap the read BEFORE
    // slurping the file — a corrupted/huge file must not allocate unbounded.
    // The writer emits exactly `BANK_SLOTS` bytes; a hand-edited file may add
    // a CRLF.
    const MAX_BYTES: u64 = crate::bank::BANK_SLOTS as u64 + 4;
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let s = std::fs::read_to_string(path).ok()?;
    // Reject anything that is not exactly `BANK_SLOTS` of `0`/`1`: a
    // truncated/garbled line is damage, not an all-false mask (the writer
    // always emits the full row set).
    let line = s.trim();
    if line.len() != crate::bank::BANK_SLOTS || !line.chars().all(|c| c == '0' || c == '1') {
        return None;
    }
    let mut out = [false; crate::bank::BANK_SLOTS];
    for (slot, ch) in out.iter_mut().zip(line.chars()) {
        *slot = ch == '1';
    }
    Some(out)
}

fn read_vault_favorites(path: &Path) -> Option<[bool; crate::bank::BANK_SLOTS]> {
    // c12853: a malformed/oversized live mask is damage, not "absent". Try
    // the previous generation `<path>.trvault.bak` (the writer rotates it,
    // `Player.cs:55453-55456`; the C# promotes `.plr.bak` back on a failed
    // load, `:56598-56604`) before returning `None`.
    parse_vault_favorites(path)
        .or_else(|| parse_vault_favorites(&path.with_extension("trvault.bak")))
}

/// Write the vault favorites sidecar (`Player.vault_favorites`, the 40 bank4
/// favourited bools). A missing/empty vault writes all-`0` (the fresh default).
pub fn save_vault_favorites(world: &Path, favorites: &[bool; crate::bank::BANK_SLOTS]) -> std::io::Result<()> {
    write_vault_favorites(&vault_favorites_path(world), favorites)
}

/// Character-scoped half of [`save_vault_favorites`] (see
/// [`vault_favorites_path_for_player`]); the caller passes the active
/// character's `.plr` path.
pub fn save_vault_favorites_for_player(
    world: &Path,
    player_path: &Path,
    favorites: &[bool; crate::bank::BANK_SLOTS],
) -> std::io::Result<()> {
    write_vault_favorites(
        &vault_favorites_path_for_player(world, player_path),
        favorites,
    )
}

/// Read the vault favorites sidecar; `None` when absent (a fresh world keeps
/// the all-false default). A malformed live line (not exactly `BANK_SLOTS`
/// `0`/`1` chars) is damage, not an all-false mask: the previous generation
/// `<path>.trvault.bak` is tried before returning `None` (c12853).
pub fn load_vault_favorites(world: &Path) -> Option<[bool; crate::bank::BANK_SLOTS]> {
    read_vault_favorites(&vault_favorites_path(world))
}

/// Character-scoped half of [`load_vault_favorites`] (see
/// [`vault_favorites_path_for_player`]); the caller passes the active
/// character's `.plr` path.
pub fn load_vault_favorites_for_player(
    world: &Path,
    player_path: &Path,
) -> Option<[bool; crate::bank::BANK_SLOTS]> {
    read_vault_favorites(&vault_favorites_path_for_player(world, player_path))
}

/// The explored-map sidecar (`<world>.map`) next to the world file. Vanilla names
/// it `<worldName>.map` under the player directory (`Map/MapHelper.cs:3059-3064`);
/// the save half now prefers the per-player vanilla path when a `.plr` is parked
/// (`saveglue::save_map`, D4-A1) and keeps this world-adjacent file as the
/// no-player fallback (and the load-side's first attempt).
/// The legacy explored-map sidecar (`<world>.map`) next to the world file.
/// Vanilla names the map after the *active player* (`WorldMap.TryGetMapPath`,
/// `Map/WorldMap.cs:234-243`); this shared file is the pre-K5-7 carrier and stays
/// only as the no-player fallback (see [`map_path_for_player`]).
pub fn map_path(world: &Path) -> PathBuf {
    world.with_extension("map")
}

/// K5-7 — the explored-map sidecar for the **active player**:
/// `<Players>/<plr-stem>/<world-stem>.map` (the `.plr` folder plus the world
/// file stem). The C# name is `playerFileData.Path` minus `.plr` +
/// `WorldFileData.MapFileName` (`Map/WorldMap.cs:234-243`), where `MapFileName` is
/// the world's `UniqueId`/`WorldId` (`WorldFileData.cs:105-117`). The port
/// DOES hold both ids (`World::world_id`/`unique_id`) and already writes the
/// vanilla name on the save side (`tr_core::map::map_file_name`,
/// `saveglue.rs:1091-1094`); this stem-keyed path is the `has_been_played`
/// listing carrier and the no-player listing fallback, kept for the save-list
/// probe (`ui/save_list.rs:304`). `player_path` is the `.plr`/`.trplayer` path,
/// matching the C# `Substring(0, Length - 4)` folder derivation.
pub fn map_path_for_player(world: &Path, player_path: &Path) -> PathBuf {
    let folder = player_path.with_extension("");
    let stem = world
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    folder.join(format!("{stem}.map"))
}

/// One v14 inventory row from the legacy `(kind, count)` pair: the pair-only
/// callers and the pre-v14 back-read carry no prefix/favorited (A09-0377).
fn legacy_inventory_slot(pair: (u16, u32)) -> InvSlotSave {
    InvSlotSave {
        kind: pair.0,
        count: pair.1,
        prefix: 0,
        favorited: false,
    }
}

fn legacy_inventory_slots(inventory: [(u16, u32); 50]) -> [InvSlotSave; 50] {
    std::array::from_fn(|i| legacy_inventory_slot(inventory[i]))
}

pub fn save(
    world: &Path,
    player: &Player,
    inventory: [(u16, u32); 50],
    coins: u64,
    armor: [u16; 3],
    dye: &[u16; 10],
    kills: &[(String, i32)],
    equip_share_flags: u32,
) -> std::io::Result<()> {
    let slots = legacy_inventory_slots(inventory);
    write_player_state(
        &player_path(world),
        player,
        &slots,
        coins,
        armor,
        dye,
        kills,
        equip_share_flags,
    )
}

/// [`save`] with the full v14 inventory rows (`type stack prefix favorited`,
/// `Player.cs:55549-55552`, A09-0377): a file-less session keeps reforged
/// prefixes and inventory favorite bits across save/reload. The pair-only
/// [`save`] writes prefix 0 / unfavorited for every slot.
pub fn save_with_inventory(
    world: &Path,
    player: &Player,
    inventory: &[InvSlotSave; 50],
    coins: u64,
    armor: [u16; 3],
    dye: &[u16; 10],
    kills: &[(String, i32)],
    equip_share_flags: u32,
) -> std::io::Result<()> {
    write_player_state(
        &player_path(world),
        player,
        inventory,
        coins,
        armor,
        dye,
        kills,
        equip_share_flags,
    )
}

/// Character-scoped half of [`save`] (see [`player_path_for_player`]); the
/// caller passes the active character's `.plr` path so two characters on one
/// world keep separate state files (`Player.cs:55440-55471` keys the whole
/// player state on `playerFile.Path`).
pub fn save_for_player(
    world: &Path,
    player_path: &Path,
    player: &Player,
    inventory: [(u16, u32); 50],
    coins: u64,
    armor: [u16; 3],
    dye: &[u16; 10],
    kills: &[(String, i32)],
    equip_share_flags: u32,
) -> std::io::Result<()> {
    let slots = legacy_inventory_slots(inventory);
    write_player_state(
        &player_path_for_player(world, player_path),
        player,
        &slots,
        coins,
        armor,
        dye,
        kills,
        equip_share_flags,
    )
}

/// [`save_for_player`] with the full v14 inventory rows (A09-0377): the
/// character-scoped twin of [`save_with_inventory`].
pub fn save_for_player_with_inventory(
    world: &Path,
    player_path: &Path,
    player: &Player,
    inventory: &[InvSlotSave; 50],
    coins: u64,
    armor: [u16; 3],
    dye: &[u16; 10],
    kills: &[(String, i32)],
    equip_share_flags: u32,
) -> std::io::Result<()> {
    write_player_state(
        &player_path_for_player(world, player_path),
        player,
        inventory,
        coins,
        armor,
        dye,
        kills,
        equip_share_flags,
    )
}

/// The current `.trplayer` format version: 14 = the v13 layout plus the
/// inventory line widened to the C# `type stack prefix favorited` quads
/// (`Player.cs:55549-55552`, A09-0377; a v1-v13 `type stack` line back-reads
/// prefix 0 / unfavorited). v13 was the v12 layout plus the per-slot stack
/// counts appended to the 20-armor + 10-dye loadout set lines (101 tokens;
/// 41/71-token lines back-read count 1, `Item.cs:42102-42120`) and the
/// `enabledSuperCart` third token on the `dh` line (`Player.cs:55638-55642`).
const SIDECAR_VERSION: u32 = 14;

/// A09-0185: safety ceiling for the sidecar's derived effective caps
/// (`statLifeMax2`/`statManaMax2`). C# never reads these from a file — they
/// are rebased from the permanent caps in `ResetEffects` (`Player.cs:18388-
/// 18389`) and raised only by gear/buffs (life at most 500 + Life Force's
/// +100 = 600, `:10275`; mana stays below 500 with every armor/accessory
/// row), so 1000 is above every reachable value while keeping a hand-edited
/// sidecar from driving an unbounded HUD star loop (`mana_star_count`) or
/// overflowing `28 * mana_max` / `26 * stat_life_max2`.
const MAX_SIDECAR_EFFECTIVE_CAP: i32 = 1000;

/// c1223 (a13-213): bounded probe of an existing sidecar's first line before
/// the writer overwrites it. This is a **deliberate port-side fail-closed
/// safeguard** (recorded in `docs/ANALYSIS.md`), not a C# save rule: the C#
/// `InternalSavePlayerFile` copies the old file to `.bak` and overwrites it
/// with `FileMode.Create` without inspecting its version
/// (`Player.cs:55453-55461`). The C# load path (`Player.GetFileData`) reads
/// ONE fixed-width `int` release (`Player.cs:55803`) and returns
/// `StatusID.LaterVersion` above the supported release (`:55812-55818`) — it
/// never reads the whole file to learn the version and never truncates it; the
/// port's writer refuses the same newer sidecar so a save cannot destroy it.
/// `Ok(None)` = no file yet (first save) OR a damaged /
/// foreign header (non-UTF-8, empty, unparseable): c12857 — a corrupt header
/// is not a later version, the C# writer never inspects the old content, it
/// copies it to `.bak` and rewrites (`Player.cs:55453-55458`), so the save
/// proceeds instead of failing closed forever. `Ok(Some(v))` = a recognised
/// version (only `v > SIDECAR_VERSION` refuses). `Err` = a real I/O error.
/// Only the first 64 bytes are read.
fn existing_sidecar_version(file: &Path) -> std::io::Result<Option<u32>> {
    use std::io::Read;
    const HEADER_CAP: u64 = 64;
    let f = match std::fs::File::open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut buf = Vec::with_capacity(HEADER_CAP as usize);
    f.take(HEADER_CAP).read_to_end(&mut buf)?;
    let line_end = buf.iter().position(|&b| b == b'\n').unwrap_or(buf.len());
    let Ok(header) = std::str::from_utf8(&buf[..line_end]) else {
        // Not UTF-8: damaged/foreign — treat as corrupt (overwrite), not newer.
        return Ok(None);
    };
    let header = header.trim();
    let version = match header.split_once(' ') {
        Some((magic, v)) if magic == "TRPLAYER" => v.trim(),
        _ => header,
    };
    // No recognised version number: corrupt/foreign header, overwrite it.
    Ok(version.parse::<u32>().ok())
}

fn write_player_state(
    file: &Path,
    player: &Player,
    inventory: &[InvSlotSave; 50],
    coins: u64,
    armor: [u16; 3],
    dye: &[u16; 10],
    kills: &[(String, i32)],
    equip_share_flags: u32,
) -> std::io::Result<()> {
    // a15-persist02-2 / c1223 (a13-213): never overwrite a sidecar written by
    // a NEWER port. `read_player_state` returns `None` for an unknown version,
    // so the caller treats such a file as absent — this version-blind writer
    // would then truncate it on the next exit-save. Refuse instead and keep
    // the newer file intact. This refusal is a deliberate port-side safeguard
    // (docs/ANALYSIS.md), not C# save-path behaviour: C# only reads the
    // release on load and returns `StatusID.LaterVersion` (`Player.cs:55803`,
    // `:55812-55818`), while its writer copies to `.bak` and overwrites
    // (`:55453-55461`). The probe reads only line 1, bounded, and fails closed
    // on a read error or an unrecognised header (`existing_sidecar_version`).
    if let Some(v) = existing_sidecar_version(file)? {
        if v > SIDECAR_VERSION {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("refusing to overwrite newer player sidecar v{v}"),
            ));
        }
    }
    // Version 12 SUPERSET (the module header's contract): the unlock
    // line first (`usedAegisFruit usedGummyWorm usedAmbrosia
    // usedAegisCrystal usedArcaneCrystal usedGalaxyPearl`,
    // `Player.cs:55505`/`:55508`/`:55509` + the crystal trio
    // `:55504`/`:55506`/`:55507` in the vanilla relative order), then
    // the pairs, the bread flag, the loadout block and the f33
    // biome-torch pair line LAST (the v11 append); the armor/dye lines
    // are the C# triples (c1222).
    // a15-persist02-3: line 1 carries the `TRPLAYER` magic before the bare
    // version — a random text file that happens to start with a number is
    // no longer indistinguishable from a player sidecar. The reader still
    // accepts the bare legacy version as an explicitly marked fallback.
    let mut s = format!(
        "TRPLAYER {}\n{} {} {} {}\n",
        SIDECAR_VERSION, player.x, player.y, player.hp, player.mana
    );
    // Version 14 (A09-0377): `Player.inventory[0..50]` as the C#
    // `type stack prefix favorited` quads (`Player.cs:55549-55552`); a
    // v1-v13 `type stack` line back-reads prefix 0 / unfavorited.
    for slot in inventory {
        s.push_str(&format!(
            "{} {} {} {} ",
            slot.kind,
            slot.count,
            slot.prefix,
            u8::from(slot.favorited)
        ));
    }
    s.push_str(&format!("\n{coins}\n"));
    // Version 12 (c1222/a13-214): `Player.armor[0..20]` as the C#
    // `type prefix favorited` triples (`Player.cs:55535-55540`) on one
    // 60-token line (v4-v11 wrote the 3 head/body/legs kinds only). Slots
    // 0..3 take the caller's kinds; slots 3..20 (7 accessory + 2 hidden +
    // 10 social rows) come from the live `Player.armor_items` snapshot
    // (`world_sim/player.rs` copies `App.equip.armor` per tick). A slot's
    // prefix rides `Player.armor_items[i].prefix` when its kind matches;
    // `favorited` is the live share word's bit i (`Item.favorited` — the
    // same bit `saveglue.rs:981-985` writes to the `.plr`).
    for i in 0..crate::inv::ARMOR {
        let kind = if i < armor.len() {
            armor[i]
        } else {
            player.armor_items[i].kind
        };
        let prefix = if kind != 0 && player.armor_items[i].kind == kind {
            player.armor_items[i].prefix
        } else {
            0
        };
        let favorited = kind != 0 && (equip_share_flags >> i) & 1 != 0;
        s.push_str(&format!("{kind} {prefix} {} ", u8::from(favorited)));
    }
    s.push('\n');
    // The bestiary kill pairs (`NPCKillsTracker.Save`'s `count`, then a
    // `string key` + `int value` per pair, `NPCKillsTracker.cs:60-71` /
    // load `:73-81`) on their own line in `count id value …` order.
    s.push_str(&format!("{} ", kills.len()));
    for (id, count) in kills {
        s.push_str(&format!("{id} {count} "));
    }
    s.push_str("\n");
    // Version 12 (c1222/a13-214): `Player.dye[0..10]` as the C#
    // `type prefix favorited` triples (`Player.cs:55541-55546`) on one
    // 30-token line (v6-v11 wrote the ten kinds only; the vanilla order —
    // dye directly after armor). The prefix rides the live `Player.dye_items`
    // snapshot when its kind matches; `favorited` is bit `ARMOR + j` of the
    // live share word (`saveglue.rs:986-993`).
    for (j, &kind) in dye.iter().enumerate() {
        let prefix = if kind != 0 && player.dye_items[j].kind == kind {
            player.dye_items[j].prefix
        } else {
            0
        };
        let favorited = kind != 0 && (equip_share_flags >> (crate::inv::ARMOR + j)) & 1 != 0;
        s.push_str(&format!("{kind} {prefix} {} ", u8::from(favorited)));
    }
    s.push('\n');
    // Version 10 SUPERSET (the module header's contract, the
    // g88⨉g89⨉g89b⨉g89c⨉g90⨉g55⨉g90b⨉a6 fold): the unlock line FIRST
    // (g89c's fruit-first tokens 1-3 kept, `Player.cs:55505`/`:55508`/
    // `:55509`; the crystal trio appends as tokens 4/5/6 in the vanilla
    // `.plr` relative order `:55504`/`:55506`/`:55507` — the v10 bump
    // per research/122 §3; token 7 reserved for DD2), then the
    // life pair (`statLifeMax statLifeMax2`, `:55496`), then the mana pair
    // (`statManaMax statManaMax2`, `:55498`), then the artisan-bread flag
    // (`Player.ateArtisanBread`, `:55502`, W4-g90). Vanilla rides them all
    // in the .plr; the port's live-session sidecar appends them after dye.
    s.push_str(&format!(
        "{} {} {} {} {} {}\n",
        u8::from(player.used_aegis_fruit),
        u8::from(player.used_gummy_worm),
        u8::from(player.used_ambrosia),
        u8::from(player.used_aegis_crystal),
        u8::from(player.used_arcane_crystal),
        u8::from(player.used_galaxy_pearl)
    ));
    s.push_str(&format!("{} {}\n", player.life_max_base, player.max_hp));
    s.push_str(&format!("{} {}\n", player.mana_max_base, player.mana_max));
    s.push_str(&format!("{}\n", u8::from(player.ate_artisan_bread)));
    // Version 7 SUPERSET, the g55 fold (`d2210b91`): the loadout block
    // AFTER the bread line (`Player.cs:3187-3194`). The index, the live
    // set's share word, then each stored set as 20 armor kinds + 10 dye
    // kinds + 10 hide flags + its share word, and (a15-persist01-3) the 20
    // armor prefixes + 10 dye prefixes appended after the share word
    // (71 tokens) so a reforged accessory in a stored set returns with its
    // prefix (`EquipmentLoadout.cs:31-45`, `Item.cs:42102-42111`).
    s.push_str(&format!("{} {}\n", player.current_loadout_index, equip_share_flags));
    for loadout in &player.loadouts {
        for item in loadout.armor {
            s.push_str(&format!("{} ", item.kind));
        }
        for item in loadout.dye {
            s.push_str(&format!("{} ", item.kind));
        }
        for hide in loadout.hide {
            s.push_str(&format!("{} ", hide as u8));
        }
        s.push_str(&format!("{} ", loadout.favorited));
        // The slot prefixes (a15-persist01-3): 20 armor, then 10 dye, the
        // same order as the kind rows above.
        for item in loadout.armor {
            s.push_str(&format!("{} ", item.prefix));
        }
        for item in loadout.dye {
            s.push_str(&format!("{} ", item.prefix));
        }
        // c12882: the slot stack counts (20 armor, then 10 dye) — the C#
        // `EquipmentLoadout.Serialize` writes each slot's `stack` through
        // `Item.Serialize` (`EquipmentLoadout.cs:31-45`, `Item.cs:42102-42111`),
        // so a stacked loadout slot must survive the round trip (101 tokens).
        for item in loadout.armor {
            s.push_str(&format!("{} ", item.count));
        }
        for item in loadout.dye {
            s.push_str(&format!("{} ", item.count));
        }
        s.push('\n');
    }
    // W4-g87 (c1227/a13-215): the Demon Heart / Super Cart live flags ride
    // the self-identifying `dh` sentinel (research/103 §6 rule 5: a sentinel
    // prefix, never a bare numeric line). The C# saves `extraAccessory`
    // (`Player.cs:55499`) and the super-cart BitsByte (`:55638-55642`, load
    // `:56436-56438`: bit 0 `unlockedSuperCart`, bit 1 `enabledSuperCart`,
    // ctor default true `:2038`), so all three must persist; placed BEFORE
    // the v11 torch pair so the torch pair stays the LAST post-dye line.
    s.push_str(&format!(
        "dh {} {} {}\n",
        u8::from(player.extra_accessory),
        u8::from(player.unlocked_super_cart),
        u8::from(player.enabled_super_cart)
    ));
    // Version 11 SUPERSET, the f33 fold (`8a000407`): the Torch God's
    // Favor biome-torch pair (`Player.unlockedBiomeTorches` /
    // `UsingBiomeTorches`, `Player.cs:55500-55501` writes /
    // `:55965-55966` reads, gate 229) appended AFTER the loadout block —
    // the LAST post-dye line is its self-identifying position
    // (research/103 §6 rule 5's append rule; f33's own writer parked it
    // FIRST after dye, the superset reader's v7 torch-only recognition
    // loads that shape). The pair is NOT an unlock-line token — token 7
    // stays DD2-RESERVED; the toggle half rides the property getter
    // (`builderAccStatus[11]`, `:3937-3951`).
    s.push_str(&format!(
        "{} {}\n",
        u8::from(player.unlocked_biome_torches),
        u8::from(player.using_biome_torches())
    ));
    // c1224 (a13-212): keep one previous generation and replace the live
    // sidecar atomically. The C# `InternalSavePlayerFile` copies the old
    // character to `path + ".bak"` before truncation (`Player.cs:55453-55456`)
    // and `GetFileData` promotes that `.bak` back on a failed load
    // (`:56598-56604`); the vault favorites writer above uses the same
    // tmp+rename shape, so a torn write never truncates the only copy.
    if file.exists() {
        // c12862: a failed backup copy aborts the save (`FileUtilities.Copy`
        // rethrows and aborts `InternalSavePlayerFile`, `Player.cs:55453-55456`)
        // instead of silently replacing the live file with no `.bak`.
        std::fs::copy(file, file.with_extension("trplayer.bak"))?;
    }
    // A09-0182/A09-0183: the per-character folder `<Players>/<Name>/` is
    // otherwise created only by the map save (`MapHelper.cs:3059-3062`),
    // which is skipped when `MapEnabled` is off; create it before the write
    // (as `write_player_file` does) so the sidecar never fails with `NotFound`.
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("trplayer.tmp");
    std::fs::write(&tmp, s)?;
    std::fs::rename(&tmp, file)
}

/// c12861/c12863-c12868 (`Player.GetFileData`, `Player.cs:56595-56606`): a
/// live `.trplayer` that is missing, unreadable, truncated or malformed is
/// not silently dropped while the previous generation `<file>.trplayer.bak`
/// (rotated by `write_player_state`, c1224) is valid. Mirrors the C#
/// recovery — promote the `.bak` over the failed live file
/// (`FileUtilities.Move`, `FileUtilities.cs:75-86`) and retry the parse.
/// A recognised NEWER version is the C# `StatusID.LaterVersion` (a valid
/// load status: the `.bak` is NOT promoted over it, and the writer refuses
/// to overwrite it too).
fn read_player_state_recovered(file: &Path) -> Option<SavedPlayer> {
    // A recognised newer version is not damage: never promote `.bak` over it.
    if matches!(existing_sidecar_version(file), Ok(Some(v)) if v > SIDECAR_VERSION) {
        return read_player_state(file);
    }
    // A truncated live file that still parses its header/position (missing
    // the mandatory lines for its version) is damage, not an empty save.
    if sidecar_has_mandatory_lines(file) {
        if let Some(saved) = read_player_state(file) {
            return Some(saved);
        }
    }
    let bak = file.with_extension("trplayer.bak");
    let saved = read_player_state(&bak)?;
    // `FileUtilities.Move` deletes the destination and moves `.bak` into
    // place; a failed rename falls back to a copy so the next save cannot
    // rotate the damaged live file over the good generation.
    let _ = std::fs::remove_file(file);
    if std::fs::rename(&bak, file).is_err() && std::fs::copy(&bak, file).is_ok() {
        let _ = std::fs::remove_file(&bak);
    }
    Some(saved)
}

/// c12861: every version's writer emits the header, the position line, the
/// inventory line and the coin line, then the armor line (v4+), the kills
/// line (v5+) and the dye line (v6+) (`write_player_state`); a file that
/// ends before them is truncated and must fail the load (and fall back to
/// the `.bak`) rather than load with `unwrap_or` defaults.
fn sidecar_has_mandatory_lines(file: &Path) -> bool {
    // c12869: bound the read like `read_player_state` (a corrupted/huge
    // sidecar must not allocate unbounded).
    if !std::fs::metadata(file).ok().is_some_and(|m| m.len() <= 1 << 20) {
        return false;
    }
    let Ok(s) = std::fs::read_to_string(file) else {
        return false;
    };
    let mut lines = s.lines();
    let Some(header) = lines.next() else {
        return false;
    };
    let header = header.trim();
    let version = match header.split_once(' ') {
        Some((magic, v)) if magic == "TRPLAYER" => v.trim(),
        _ => header,
    };
    let required = match version {
        "1" | "2" | "3" => 4,
        "4" => 5,
        "5" => 6,
        _ => 7,
    };
    1 + lines.count() >= required
}

/// `Player.FixLoadedData_EliminiateDuplicateAccessories` (`Player.cs:56524-56542`,
/// called for the active armor array at `:56517`): a duplicate accessory kind
/// in the seven accessory rows `3..10` turns to air; the social rows
/// `10..20` are NOT deduplicated.
fn dedupe_accessories<T: Clone>(slots: &mut [T], kind: impl Fn(&T) -> u16, empty: T) {
    let end = slots.len().min(10);
    for i in 3..end {
        if kind(&slots[i]) == 0 {
            continue;
        }
        for j in i + 1..end {
            if kind(&slots[j]) == kind(&slots[i]) {
                slots[j] = empty.clone();
            }
        }
    }
}

pub fn load(world: &Path) -> Option<SavedPlayer> {
    read_player_state_recovered(&player_path(world))
}

/// Character-scoped half of [`load`] (see [`player_path_for_player`]).
pub fn load_for_player(world: &Path, player_path: &Path) -> Option<SavedPlayer> {
    read_player_state_recovered(&player_path_for_player(world, player_path))
}

fn read_player_state(file: &Path) -> Option<SavedPlayer> {
    // c12869: cap the read before slurping the whole sidecar (like
    // `parse_vault_favorites`): the writer's text format is a few KiB at
    // most (50 inventory slots + 3 loadout sets), so a huge/corrupt file is
    // rejected instead of allocated unbounded.
    if std::fs::metadata(file).ok()?.len() > 1 << 20 {
        return None;
    }
    let s = std::fs::read_to_string(file).ok()?;
    let mut lines = s.lines();
    let header = lines.next()?.trim();
    // a15-persist02-3 — line 1 is `TRPLAYER <version>`; a file without the
    // magic is only read when the bare legacy version number is the whole
    // line (an explicitly marked fallback for the pre-magic fixtures).
    let version = match header.split_once(' ') {
        Some((magic, v)) if magic == "TRPLAYER" => v.trim(),
        _ => header,
    };
    // v13 extends v12 (loadout set lines carry 30 appended stack counts; the
    // `dh` line carries the `enabledSuperCart` third token); v14 (A09-0377)
    // widens the inventory line to `type stack prefix favorited` quads
    // (`Player.cs:55549-55552`). Every structural version gate below is
    // identical to v12 and the extensions are recognised by shape/version,
    // so normalise v13/v14 to "12" for those gates.
    let v14_inventory = version == "14";
    let version = if version == "13" || version == "14" {
        "12"
    } else {
        version
    };
    let migrate = match version {
        // Version 4 adds the equipped armor line; 5 the bestiary kills; 6 the
        // dye kinds; 7 the SUPERSET post-dye block (the module header's
        // contract — W4-g88 ⨉ W4-g89 ⨉ W4-g90 ⨉ W4-g55); 8 the g89b
        // unlock line (aegis + gummy, `9bf03ede`) atop the same block;
        // 9 the g89c ambrosia token (`78766306`) on that line; 10 the
        // crystal trio (g90b `e76ee133` / a6 `f23385e5`) as tokens 4/5/6;
        // 11 the f33 biome-torch pair line (`8a000407`) appended AFTER
        // the loadout block (research/103 §2b); 12 (c1222/a13-214) the
        // armor/dye lines widened to the C# 20-armor + 10-dye
        // `type prefix favorited` triples (`Player.cs:55535-55546`), the
        // post-dye block unchanged from v11.
        // Versions 3-12 store vanilla `ItemID`s in the format the reader
        // below expects; 1 and 2 stored the ad-hoc tile/wall/weapon/coin
        // ranges and are converted on load.
        "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10" | "11" | "12" => false,
        "1" | "2" => true,
        _ => return None,
    };
    // The three core header tokens are mandatory: a garbled/truncated header
    // fails the whole load instead of inventing a `(0, 0, 0)` spawn. The C#
    // reader wraps the whole read in try/catch and returns a fresh Player
    // with `StatusID.UnknownError` on any malformed read (`Player.cs:55795-
    // 55845`); it never fabricates a position.
    let mut pos = lines.next()?.split_whitespace();
    let x: f32 = pos.next()?.parse().ok()?;
    let y: f32 = pos.next()?.parse().ok()?;
    // c1225 (a13-221): `f32::from_str` accepts `NaN`/`inf` (and overflows to
    // `inf`), while the C# binary reader only yields finite floats and a
    // malformed read throws to the fresh-Player `UnknownError` arm
    // (`Player.cs:55830-55845`). A non-finite position must fail the load:
    // `collides_player` would cast NaN to `i32` 0, probe tile (0,0) and
    // accept `p.x = NaN`.
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let hp: i32 = pos.next()?.parse().ok()?;
    // `Player.statMana` (`Player.cs:55949`, clamped to 400 at `:55955-55958`)
    // — the optional FOURTH header token; older files (the v1-v11 3-token
    // `x y hp` line) load `None` and keep the `.plr`-hydrated pool.
    let mana = pos
        .next()
        .and_then(|t| t.parse::<i32>().ok())
        .map(|m| m.min(400));
    // Version 1 stored up to ten hotbar slots; version 2 stores all fifty. Accept
    // any number up to the version's cap and leave the remaining slots empty.
    // v14 (A09-0377): `type stack prefix favorited` quads
    // (`Player.cs:55549-55552`), sanitised like the armor/dye rows; a v1-v13
    // `type stack` line back-reads prefix 0 and unfavorited.
    let inv_text = lines.next().unwrap_or("");
    let mut inv_line = inv_text.split_whitespace();
    let mut inventory = [(0u16, 0u32); 50];
    let mut inventory_slots = [InvSlotSave::default(); 50];
    if v14_inventory {
        for slot in &mut inventory_slots {
            let Some(kind) = inv_line.next() else { break };
            let Some(count) = inv_line.next() else { break };
            let Some(prefix) = inv_line.next() else { break };
            let Some(fav) = inv_line.next() else { break };
            let kind = sanitize_kind(kind.parse().unwrap_or(0));
            let count: u32 = count.parse().unwrap_or(0);
            // `FixAgainstExploit` (`Item.cs:41680-41696`): a stack over the
            // item's `maxStack` is clamped on load; air keeps count 0.
            let count = if kind == 0 {
                0
            } else {
                count.min(crate::registry::max_stack(kind))
            };
            *slot = InvSlotSave {
                kind,
                count,
                prefix: if kind == 0 {
                    0
                } else {
                    sanitize_prefix(kind, prefix.parse().unwrap_or(0))
                },
                favorited: kind != 0 && fav == "1",
            };
        }
        for (i, slot) in inventory_slots.iter().enumerate() {
            inventory[i] = (slot.kind, slot.count);
        }
    } else {
        for slot in &mut inventory {
            let Some(kind) = inv_line.next() else { break };
            let mut kind: u16 = kind.parse().unwrap_or(0);
            if migrate {
                kind = crate::registry::migrate_kind(kind);
            }
            let count: u32 = inv_line.next().and_then(|c| c.parse().ok()).unwrap_or(0);
            // `FixAgainstExploit` (`Item.cs:41680-41696`): a stack over the
            // item's `maxStack` is clamped on load.
            let kind = sanitize_kind(kind);
            // A banned/unknown kind is air (`TurnToAir`), so its stack is 0 too.
            let count = if kind == 0 {
                0
            } else {
                count.min(crate::registry::max_stack(kind))
            };
            *slot = (kind, count);
        }
        for (i, &pair) in inventory.iter().enumerate() {
            inventory_slots[i] = legacy_inventory_slot(pair);
        }
    }
    // The coin line was added after the original format; older files default to 0.
    let coins = lines
        .next()
        .and_then(|l| l.trim().parse::<u64>().ok())
        .unwrap_or(0);
    // The armor line is version 4+; older files load with every slot empty.
    // Version 12 (c1222/a13-214): 20 `type prefix favorited` triples
    // (`Player.cs:55535-55540`), sanitised like `FixLoadedData_Items(armor)`
    // (`Player.cs:56507`, `Item.cs:41680-41696`). v4-v11 carry the old
    // 3-kind head/body/legs line: prefix 0, unfavorited.
    let mut armor = [0u16; 3];
    let mut armor_slots = [EquipSlotSave::default(); 20];
    if matches!(
        version,
        "4" | "5" | "6" | "7" | "8" | "9" | "10" | "11" | "12"
    ) {
        let armor_line = lines.next().unwrap_or("");
        if version == "12" {
            let mut toks = armor_line.split_whitespace();
            for slot in &mut armor_slots {
                let Some(t) = toks.next() else { break };
                let Some(p) = toks.next() else { break };
                let Some(f) = toks.next() else { break };
                let kind = sanitize_kind(t.parse().unwrap_or(0));
                if kind != 0 {
                    *slot = EquipSlotSave {
                        kind,
                        prefix: sanitize_prefix(kind, p.parse().unwrap_or(0)),
                        favorited: f == "1",
                    };
                }
            }
        } else {
            let mut armor_line = armor_line.split_whitespace();
            for slot in &mut armor_slots[..3] {
                let kind = armor_line.next().and_then(|t| t.parse().ok()).unwrap_or(0);
                *slot = EquipSlotSave {
                    kind: sanitize_kind(kind),
                    prefix: 0,
                    favorited: false,
                };
            }
        }
        for i in 0..3 {
            armor[i] = armor_slots[i].kind;
        }
        // `FixLoadedData_EliminiateDuplicateAccessories(armor)`
        // (`Player.cs:56517`, `:56524-56542`): the ACTIVE armor array is
        // deduplicated too, not only the stored loadout sets (c12873/
        // c12875/c12876).
        dedupe_accessories(&mut armor_slots, |s| s.kind, EquipSlotSave::default());
    }
    // Version 5 adds the bestiary kill pairs.
    let mut kills = Vec::new();
    if matches!(
        version,
        "5" | "6" | "7" | "8" | "9" | "10" | "11" | "12"
    ) {
        let kill_line = lines.next().unwrap_or("");
        let mut parts = kill_line.split_whitespace();
        // c1226: the C# `NPCKillsTracker.Load` reads `count` then `string key`
        // + `int value` pairs positionally with no per-pair recovery
        // (`NPCKillsTracker.cs:73-81`); a malformed/truncated pair throws and
        // the whole player load fails (`Player.cs:55830-55845`,
        // `StatusID.UnknownError`), so a bad pair rejects the sidecar instead
        // of skipping itself and keeping the tail.
        let count: usize = parts.next()?.parse().ok()?;
        for _ in 0..count {
            let id = parts.next()?;
            let value: i32 = parts.next()?.parse().ok()?;
            kills.push((id.to_string(), value));
        }
    }
    // Version 6 adds the dye slot kinds; older files load with every slot
    // empty. Version 12 (c1222/a13-214): 10 `type prefix favorited` triples
    // (`Player.cs:55541-55546`), sanitised like `FixLoadedData_Items(dye)`
    // (`Player.cs:56508`); v6-v11 carry the old 10-kind line (prefix 0,
    // unfavorited).
    let mut dye = [0u16; 10];
    let mut dye_slots = [EquipSlotSave::default(); 10];
    if matches!(
        version,
        "6" | "7" | "8" | "9" | "10" | "11" | "12"
    ) {
        let dye_line = lines.next().unwrap_or("");
        if version == "12" {
            let mut toks = dye_line.split_whitespace();
            for slot in &mut dye_slots {
                let Some(t) = toks.next() else { break };
                let Some(p) = toks.next() else { break };
                let Some(f) = toks.next() else { break };
                let kind = sanitize_kind(t.parse().unwrap_or(0));
                if kind != 0 {
                    *slot = EquipSlotSave {
                        kind,
                        prefix: sanitize_prefix(kind, p.parse().unwrap_or(0)),
                        favorited: f == "1",
                    };
                }
            }
        } else {
            for (slot, kind) in dye_slots[..10]
                .iter_mut()
                .zip(dye_line.split_whitespace())
            {
                *slot = EquipSlotSave {
                    kind: sanitize_kind(kind.parse().unwrap_or(0)),
                    prefix: 0,
                    favorited: false,
                };
            }
        }
        for j in 0..10 {
            dye[j] = dye_slots[j].kind;
        }
    }
    // Version 7/8/9/10 SUPERSET (the module header's contract).
    // v8/v9/v10/v11: the FIRST post-dye line is POSITIONALLY the unlock
    // line — every token 0/1 (c1228/c12904; a line like the `405 405` life
    // pair fails the load) — token 1 the
    // aegis flag (`Player.cs:55980`), token 2 the gummy worm (`:55983`),
    // token 3 the ambrosia (`:55984`), token 4 the aegis crystal
    // (`:55979`), token 5 the arcane crystal (`:55981`), token 6 the
    // galaxy pearl (`:55982`); short lines back-read (a v7 one-token line
    // loads worm/ambrosia/crystals false, a v8 two-token line loads
    // ambrosia/crystals false, a v9 three-token line loads the crystal
    // trio false — the v10 back-read), token 7+ is RESERVED (DD2) and
    // skipped. The remaining lines dispatch on TOKEN COUNT/SHAPE as
    // below.
    // v7 (the tolerant predecessor walk): two LOSSLESS recognitions run
    // first — f33's torch-only block (exactly one non-empty line, a
    // two-token 0/1 pair: no maxima pair can be all-0/1, the permanent
    // halves start at 100/20) and g90b's six-line block (exactly six
    // lines, ALL one-token — research/135 §2's rule, positional
    // bread/crystal/arcane/pearl/gummy/ambrosia). Otherwise the FIRST
    // one-token line is the aegis flag (g89's line), the SECOND is the
    // artisan-bread flag (g90's line, `:55969`); a LONE one-token v7
    // line is ambiguous between the two and grants neither (c1229).
    // Both versions: the FIRST two-token line after the unlock walk is
    // the life pair (`:55944-55948`, permanent half clamps to 500), the
    // SECOND the mana pair (`:55950-55954`, clamps to 200); the g55
    // loadout block adds a THIRD two-token shape — the index/share line —
    // identified by the set lines that follow it (20 armor + 10 dye + 10
    // hide + the share word, 41 tokens; the current writer appends the 30
    // slot prefixes, 71 tokens,
    // `EquipmentLoadout.cs:31-45`): the two-token line directly BEFORE
    // the first set line is the index line, NOT a maxima pair
    // (`Utils.Clamp` index to 0..2, `Player.cs:56447`).
    // v11 adds a FOURTH: the LAST non-empty two-token 0/1 line of the
    // post-dye block is the f33 biome-torch pair (the writer appends it
    // after the loadout block; a v10 file ends at the sets and loads
    // the pair false — the v11 back-read). The pair is also recognised
    // when no 41-token set line survives (a truncated/hand-edited v11
    // block), so it is never fed to the maxima walk as a stray pair.
    // So every single-lane v7, g89b's v8, g89c's v9, the partial
    // supersets AND the full superset load; missing pieces keep
    // None/false/empty defaults.
    let mut life_max = None;
    let mut mana_max = None;
    // W4-g87 — the Demon Heart / Super Cart sidecar carrier: the
    // self-identifying `dh <extraAccessory> <unlockedSuperCart>` line
    // (`Player.cs:55499`, `:55638-55642`; c1227/a13-215 re-emits the live
    // pair so a file-less session round-trips it). The back-read arm below
    // also accepts a legacy v7 `dh` line so older saves load losslessly.
    let mut extra_accessory = false;
    let mut unlocked_super_cart = false;
    // `Player.enabledSuperCart` ctor default is true (`Player.cs:2038`); old
    // sidecars without the third `dh` token keep it.
    let mut enabled_super_cart = true;
    let mut used_aegis_fruit = false;
    let mut used_gummy_worm = false;
    let mut used_ambrosia = false;
    let mut used_aegis_crystal = false;
    let mut used_arcane_crystal = false;
    let mut used_galaxy_pearl = false;
    let mut ate_artisan_bread = false;
    let mut unlocked_biome_torches = false;
    let mut using_biome_torches = false;
    let mut current_loadout_index = 0usize;
    let mut loadouts = [crate::loadout::EquipmentLoadout::default(); 3];
    let mut equip_share_flags = 0u32;
    if matches!(version, "7" | "8" | "9" | "10" | "11" | "12") {
        // One stored-set line: ARMOR + DYE + HIDE kinds/flags + the word.
        const SET_TOKENS: usize = crate::inv::ARMOR + crate::inv::DYE + crate::loadout::HIDE + 1;
        // a15-persist01-3 — the current writer appends the 20 armor + 10 dye
        // slot prefixes AFTER the share word (71 tokens); a pre-fix line has
        // 41 tokens and loads every prefix 0.
        const SET_TOKENS_WITH_PREFIX: usize = SET_TOKENS + crate::inv::ARMOR + crate::inv::DYE;
        let mut post: Vec<Vec<&str>> = lines
            .map(|l| l.split_whitespace().collect::<Vec<_>>())
            .collect();
        // v8/v9/v10/v11: the unlock line is REQUIRED positionally — at
        // least two tokens, every token 0/1, at most 7 tokens (the six
        // flags + the reserved DD2 token) (c1228/c12904; c12877: every v8+
        // writer emits 2/3/6 tokens, so a lone 1-token 0/1 line is the
        // bread flag, never the unlock line). The C# reads the six flags
        // positionally (`Player.cs:55979-55984`) and a missing field throws
        // the whole load to `UnknownError` (`:55830-55845`), so a v8-v11
        // sidecar without the unlock line is rejected by the `?` below
        // instead of swallowing the `405 405` life pair as "all flags
        // false". Its token 7+ is a reserved future unlock flag (DD2) — skip it.
        let v7_flags = version == "7";
        if matches!(version, "8" | "9" | "10" | "11" | "12") {
            // A09-0184: skip leading blank lines in ONE pass — the old
            // `while post.remove(0) {}` was O(n^2) on a ~1 MiB sidecar padded
            // with empty lines (~1M shifts, minutes on load).
            let blank = post.iter().take_while(|t| t.is_empty()).count();
            post.drain(..blank);
            let unlock = post.first().filter(|t| {
                (2..=7).contains(&t.len()) && t.iter().all(|tok| *tok == "0" || *tok == "1")
            })?;
            used_aegis_fruit = unlock.first().is_some_and(|t| *t == "1");
            used_gummy_worm = unlock.get(1).is_some_and(|t| *t == "1");
            used_ambrosia = unlock.get(2).is_some_and(|t| *t == "1");
            // The v10 crystal trio (g90b/a6): tokens 4/5/6 in the
            // vanilla `.plr` relative order (`:55504`/`:55506`/
            // `:55507`). A v9 three-token line back-reads all three
            // false (research/122 §3.1/§4.4).
            used_aegis_crystal = unlock.get(3).is_some_and(|t| *t == "1");
            used_arcane_crystal = unlock.get(4).is_some_and(|t| *t == "1");
            used_galaxy_pearl = unlock.get(5).is_some_and(|t| *t == "1");
            post.remove(0);
        }
        // The v7 lossless recognitions (research/135 §2 + the f33 fold).
        // No other pushed v7 writer produces either shape: g89 flag-only
        // / g90 bread-only = one 1-token line; g88 life-only = one
        // 2-token pair (halves ≥100); the 3-line superset = 1+2+2; the
        // 4-line = 1+2+2+1; g55 loadout-only = 2+41+41+41.
        let nonempty: Vec<&Vec<&str>> = post.iter().filter(|t| !t.is_empty()).collect();
        let v7_six_line = v7_flags
            && nonempty.len() == 6
            && nonempty.iter().all(|t| t.len() == 1);
        let v7_torch_only = v7_flags
            && nonempty.len() == 1
            && nonempty[0].len() == 2
            && nonempty[0].iter().all(|t| *t == "0" || *t == "1");
        if v7_six_line {
            // g90b lane-7 (`e76ee133`): the `.plr` write order
            // `:55504-55509` minus the g89 fruit, bread (`:55502`)
            // leading — 135 §1's table, read positionally.
            ate_artisan_bread = nonempty[0][0] == "1";
            used_aegis_crystal = nonempty[1][0] == "1";
            used_arcane_crystal = nonempty[2][0] == "1";
            used_galaxy_pearl = nonempty[3][0] == "1";
            used_gummy_worm = nonempty[4][0] == "1";
            used_ambrosia = nonempty[5][0] == "1";
            // aegis-fruit false: g90b never wrote it (g89's lane).
            post.clear();
        } else if v7_torch_only {
            // f33 torch-only (`8a000407`): unlockedBiomeTorches /
            // UsingBiomeTorches (`Player.cs:55965-55966`). A maxima
            // pair's permanent half starts at 100/20 — an all-0/1
            // two-token lone line is unambiguously the torch pair.
            unlocked_biome_torches = nonempty[0][0] == "1";
            using_biome_torches = nonempty[0][1] == "1";
            post.clear();
        }
        let set_start = post.iter().position(|t| {
            t.len() == SET_TOKENS
                || t.len() == SET_TOKENS_WITH_PREFIX
                || t.len() == SET_TOKENS_WITH_PREFIX + crate::inv::ARMOR + crate::inv::DYE
        });
        // c12878: a truncated v11/v12 block with no 41/71/101-token set line
        // still carries the writer's `… bread | index/share pair | torch
        // pair` tail (`Player.cs:56444-56451` reads `CurrentLoadoutIndex`
        // from its own positional field). Recognise the first two-token line
        // after the 1-token bread flag as the index/share pair so the maxima
        // walk below never binds it as a life/mana maximum.
        let post_bread_idx = post.iter().position(|t| t.len() == 1).and_then(|bread| {
            post.iter()
                .enumerate()
                .skip(bread + 1)
                .find(|(_, t)| t.len() == 2)
                .map(|(n, _)| n)
        });
        let idx_line = match set_start {
            Some(i) if i > 0 && post[i - 1].len() == 2 => Some(i - 1),
            None if version == "11" || version == "12" => post_bread_idx,
            _ => None,
        };
        // v11: the superset writer appends the f33 torch pair as the LAST
        // post-dye line (`Player.cs:55500-55501` writes / `:55965-55966`
        // reads). Anchor it STRUCTURALLY — the last all-0/1 two-token line
        // that is not the loadout index/share pair — not by "the final
        // line": a legacy v7 `dh <extra> <superCart>` sentinel (or any
        // other trailing line) can follow the pair, and a bare
        // `rposition(|t| !t.is_empty())` then missed the pair and fed it to
        // the maxima walk. An all-0/1 pair cannot be a maxima pair (the
        // permanent halves start at 100/20, the v7 torch-only rule), so the
        // only collision is the index/share pair, excluded via `idx_line`.
        let torch_line = if version == "11" || version == "12" {
            let is_bool_pair =
                |t: &[&str]| t.len() == 2 && t.iter().all(|tok| *tok == "0" || *tok == "1");
            let mut candidate = None;
            for n in (0..post.len()).rev() {
                if Some(n) != idx_line && !post[n].is_empty() && is_bool_pair(&post[n]) {
                    candidate = Some(n);
                    break;
                }
            }
            if set_start.is_some() {
                // With the 41-token set lines present the index pair is
                // already excluded, so the trailing bool pair is the torch.
                candidate
            } else {
                // No set line (a truncated/hand-edited v11): the writer's
                // order is `… bread | index pair | torch pair`; the index
                // pair can itself be all-0/1 (`0 0`), so only a pair AFTER
                // the first two-token line following the bread flag is the
                // torch line.
                let idx = post_bread_idx;
                match (candidate, idx) {
                    (Some(last), Some(idx)) => (last > idx).then_some(last),
                    // No bread flag at all (a hand-truncated v11): an
                    // all-0/1 pair cannot be a maxima pair, so the trailing
                    // one is the torch line.
                    (Some(last), None) => Some(last),
                    (None, _) => None,
                }
            }
        } else {
            None
        };
        // c1229 (a13-224): a LONE one-token v7 post-dye flag line cannot
        // self-identify — g89's flag-only file wrote it as `usedAegisFruit`
        // (`Player.cs:55505`) while g90's bread-only file wrote it as
        // `ateArtisanBread` (`:55502`), and the C# loads the two from
        // SEPARATE positional fields (`:55969`/`:55980`). An ambiguous lone
        // line must not silently grant the aegis fruit: neither unlock is
        // applied (both stay false).
        let v7_lone_flag = v7_flags
            && post.iter().filter(|t| !t.is_empty()).count() == 1
            && post.iter().any(|t| t.len() == 1);
        let mut flag_seen = false;
        let mut set_no = 0usize;
        for (n, toks) in post.iter().enumerate() {
            if Some(n) == idx_line {
                current_loadout_index = toks[0].parse::<usize>().unwrap_or(0).min(2);
                equip_share_flags = toks[1].parse().unwrap_or(0);
                continue;
            }
            if Some(n) == torch_line {
                unlocked_biome_torches = toks[0] == "1";
                using_biome_torches = toks[1] == "1";
                continue;
            }
            match toks.len() {
                0 => continue,
                1 => {
                    // c12881: a one-token flag line is only the bread/aegis
                    // flag when it is the 0/1 shape the writer emits (like
                    // the unlock and torch-pair shape gates); a stray or
                    // truncated one-token line is ignored, never a silent
                    // `ate_artisan_bread = false`.
                    if toks[0] != "0" && toks[0] != "1" {
                        continue;
                    }
                    if !v7_lone_flag {
                        if !v7_flags || flag_seen {
                            ate_artisan_bread = toks[0] == "1";
                        } else {
                            used_aegis_fruit = toks[0] == "1";
                            flag_seen = true;
                        }
                    }
                }
                2 => {
                    let Ok(base) = toks[0].parse::<i32>() else {
                        continue;
                    };
                    let Ok(effective) = toks[1].parse::<i32>() else {
                        continue;
                    };
                    // The permanent `statLifeMax`/`statManaMax` half clamps to
                    // the C# read bound (`Player.cs:55944-55948`,
                    // `:55950-55954`); the derived effective half
                    // (`statLifeMax2`/`statManaMax2`) is never read from a file
                    // or clamped by C# - it is reset to the permanent value in
                    // ResetEffects (`:18388-18389`) and then legitimately
                    // raised past 500/200 by gear and buffs (the Mana Crystal
                    // gates `statManaMax < 200` then does `statManaMax2 += 20`
                    // `:45276-45280`; armor rows `:11890`/`:13350`/`:13724`/
                    // `:13973` add another +20; Life Force `:10200` adds up to
                    // +100 life; `:25925` writes 400 mana), so it rides through
                    // unchanged - clamping it to 500/200 would drop real
                    // reloaded caps. A09-0185: only a safety ceiling far above
                    // the reachable C# range (`MAX_SIDECAR_EFFECTIVE_CAP`)
                    // bounds a hand-edited/corrupt value.
                    if life_max.is_none() {
                        life_max = Some((
                            base.min(500),
                            effective.clamp(1, MAX_SIDECAR_EFFECTIVE_CAP),
                        ));
                    } else if mana_max.is_none() {
                        mana_max = Some((
                            base.min(200),
                            effective.clamp(1, MAX_SIDECAR_EFFECTIVE_CAP),
                        ));
                    }
                }
                len if len == SET_TOKENS
                    || len == SET_TOKENS_WITH_PREFIX
                    || len == SET_TOKENS_WITH_PREFIX + crate::inv::ARMOR + crate::inv::DYE =>
                {
                    if set_no < loadouts.len() {
                        let l = &mut loadouts[set_no];
                        // a15-persist01-3: the 71-token shape appends the
                        // armor/dye prefixes after the share word; c12882:
                        // the 101-token shape appends the 20 armor + 10 dye
                        // stack counts after the prefixes (`Item.cs:42102-42120`).
                        let prefixed = toks.len() >= SET_TOKENS_WITH_PREFIX;
                        let counted = toks.len() > SET_TOKENS_WITH_PREFIX;
                        for (i, item) in l.armor.iter_mut().enumerate() {
                            let kind = toks[i].parse().unwrap_or(0);
                            let prefix = if prefixed {
                                toks[SET_TOKENS + i].parse().unwrap_or(0)
                            } else {
                                0
                            };
                            let count = if counted {
                                toks[SET_TOKENS_WITH_PREFIX + i].parse().unwrap_or(1)
                            } else {
                                1
                            };
                            *item = loadout_item_with_count(kind, prefix, count);
                        }
                        for (j, item) in l.dye.iter_mut().enumerate() {
                            let kind = toks[crate::inv::ARMOR + j].parse().unwrap_or(0);
                            let prefix = if prefixed {
                                toks[SET_TOKENS + crate::inv::ARMOR + j].parse().unwrap_or(0)
                            } else {
                                0
                            };
                            let count = if counted {
                                toks[SET_TOKENS_WITH_PREFIX + crate::inv::ARMOR + j]
                                    .parse()
                                    .unwrap_or(1)
                            } else {
                                1
                            };
                            *item = loadout_item_with_count(kind, prefix, count);
                        }
                        // `EquipmentLoadout.FixLoadedData`'s
                        // `FixLoadedData_EliminiateDuplicateAccessories`
                        // (`Player.cs:56524-56542`, called at
                        // `EquipmentLoadout.cs:104`): a duplicate accessory in
                        // the seven accessory slots armor[3..10] turns to air.
                        // c1230 (a13-220): the loop ends at 10 — the C# is
                        // `for (int i = 3; i < 10; i++)` /
                        // `for (int j = i + 1; j < 10; j++)`
                        // (`Player.cs:56526`, `:56533`), so the social rows
                        // armor[10..20] are NOT deduplicated.
                        dedupe_accessories(
                            &mut l.armor,
                            |s| s.kind,
                            crate::item::EMPTY_SLOT,
                        );
                        for (k, hide) in l.hide.iter_mut().enumerate() {
                            *hide = toks[crate::inv::ARMOR + crate::inv::DYE + k]
                                .parse::<u8>()
                                .unwrap_or(0)
                                != 0;
                        }
                        l.favorited = toks[SET_TOKENS - 1].parse().unwrap_or(0);
                        set_no += 1;
                    }
                }
                _ => {
                    // W4-g87 back-read: a `dh <extraAccessory>
                    // <unlockedSuperCart>` sentinel left by an older v7 file
                    // (the 3-token shape) and the current 4-token
                    // `dh <extra> <unlockedSuperCart> <enabledSuperCart>`
                    // line (v13, `Player.cs:55638-55642` / `:56436-56438`).
                    // Self-identifying — never a numeric maxima/flag misparse
                    // (research/103 §6 rule 5). An absent third flag is the
                    // ctor default true (`:2038`).
                    if toks.first() == Some(&"dh") {
                        extra_accessory = toks.get(1).is_some_and(|t| *t == "1");
                        unlocked_super_cart = toks.get(2).is_some_and(|t| *t == "1");
                        enabled_super_cart = toks.get(3).map_or(true, |t| *t == "1");
                    }
                }
            }
        }
    }
    Some(SavedPlayer {
        x,
        y,
        hp,
        mana,
        life_max,
        mana_max,
        used_aegis_fruit,
        used_gummy_worm,
        used_ambrosia,
        used_aegis_crystal,
        used_arcane_crystal,
        used_galaxy_pearl,
        ate_artisan_bread,
        unlocked_biome_torches,
        using_biome_torches,
        current_loadout_index,
        loadouts,
        equip_share_flags,
        inventory,
        inventory_slots,
        coins,
        armor,
        armor_slots,
        dye,
        dye_slots,
        kills,
        extra_accessory,
        unlocked_super_cart,
        enabled_super_cart,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::World;

    #[test]
    fn round_trips_player_state() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.x = 123.5;
        p.y = 45.25;
        p.hp = 73;
        // W4-g88: a fruit-upgraded character's permanent + effective caps.
        p.life_max_base = 405;
        p.max_hp = 405;
        // W4-g88 crystals: a crystal-upgraded mana pair + the g89 flag.
        p.mana_max_base = 40;
        p.mana_max = 40;
        p.used_aegis_fruit = true;
        p.used_gummy_worm = true;
        p.used_ambrosia = true;
        // The v10 crystal trio (g90b/a6): all three unlocked.
        p.used_aegis_crystal = true;
        p.used_arcane_crystal = true;
        p.used_galaxy_pearl = true;
        p.ate_artisan_bread = true;
        // The v11 torch pair (f33): the unlock + the builder toggle.
        p.unlocked_biome_torches = true;
        p.set_using_biome_torches(true);
        let dir = crate::test_world_helpers::test_scratch("persist-player-state");
        let path = dir.join("tr-persist-test.trwld");
        let mut inv = [(0u16, 0u32); 50];
        inv[0] = (2, 12);
        inv[1] = (3, 3);
        inv[2] = (8, 9);
        inv[3] = (12, 1);
        inv[4] = (71, 40);
        let mut dye = [0u16; 10];
        dye[0] = 1007;
        dye[5] = 1015;
        save(
            &path,
            &p,
            inv,
            123_456,
            [89, 80, 76],
            &dye,
            &[("BlueSlime".into(), 7)],
            0,
        )
        .unwrap();
        let s = load(&path).expect("sidecar");
        assert_eq!((s.x, s.y, s.hp), (123.5, 45.25, 73));
        assert_eq!(s.life_max, Some((405, 405)), "the v7 life-maxima pair");
        assert_eq!(s.mana_max, Some((40, 40)), "the v7 mana-maxima pair");
        assert!(s.used_aegis_fruit, "the g89 flag at its post-dye position");
        assert!(s.used_gummy_worm, "the g89b token on the unlock line");
        assert!(s.used_ambrosia, "the g89c token on the unlock line");
        assert!(s.used_aegis_crystal, "the v10 token 4 on the unlock line");
        assert!(s.used_arcane_crystal, "the v10 token 5 on the unlock line");
        assert!(s.used_galaxy_pearl, "the v10 token 6 on the unlock line");
        assert!(s.ate_artisan_bread, "the g90 flag after the mana pair");
        assert!(s.unlocked_biome_torches, "the f33 unlock on the v11 torch line");
        assert!(s.using_biome_torches, "the f33 toggle half");
        assert_eq!(s.inventory[0], (2, 12));
        assert_eq!(s.inventory[3], (12, 1));
        assert_eq!(s.inventory[49], (0, 0));
        assert_eq!(s.armor, [89, 80, 76]);
        assert_eq!(s.dye, dye);
        // c1226 (a13-223): the writer emits `count id value …`
        // (`NPCKillsTracker.cs:60-71`) and the reader parses the same pair
        // order (`:73-81`); the round trip must carry the kills, not drop them.
        assert_eq!(
            s.kills,
            vec![("BlueSlime".to_string(), 7)],
            "the kill pairs round-trip (`NPCKillsTracker.Save/Load`)"
        );
        // W4-g87: a fresh player carries neither permanent unlock.
        assert!(!s.extra_accessory, "fresh Demon Heart flag false");
        assert!(!s.unlocked_super_cart, "fresh Super Cart flag false");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g87 (c1227/a13-215) — the Demon Heart / Super Cart `dh` triple
    /// round-trips through the self-identifying sentinel line: the C#
    /// saves `extraAccessory` (`Player.cs:55499`) and the super-cart
    /// BitsByte (`:55638-55642`, load `:56435-56438`: bit 0
    /// `unlockedSuperCart`, bit 1 `enabledSuperCart`, ctor default true
    /// `:2038`), so the live flags must persist instead of being clobbered
    /// on the next restore. A legacy 3-token `dh 1 1` line in an otherwise
    /// modern file still loads through the same arm (c12884: the modern
    /// `dh` line is removed first so the legacy line is the only one).
    #[test]
    fn w4_g87_the_demon_heart_and_super_cart_dh_line_back_reads() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.extra_accessory = true; // the Demon Heart use-grant (`:45669`)
        p.unlocked_super_cart = true; // the Minecart Powerup grant (`:45681`)
        p.enabled_super_cart = false; // the UsingSuperCart toggle (`:3953-3967`)
        let dir = crate::test_world_helpers::test_scratch("persist-g87-dh");
        let path = dir.join("tr-persist-g87.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(
            text.starts_with("TRPLAYER 14\n"),
            "the merged writer emits the v14 superset"
        );
        assert!(
            text.lines().any(|l| l == "dh 1 1 0"),
            "the live demon-heart/super-cart triple is written (`Player.cs:55499`, `:55638-55642`)"
        );
        let s = load(&path).expect("sidecar");
        assert!(s.extra_accessory, "the Demon Heart flag round-trips");
        assert!(s.unlocked_super_cart, "the Super Cart flag round-trips");
        assert!(!s.enabled_super_cart, "the enabled toggled off round-trips");
        // A fresh player writes the true defaults (enabledSuperCart = true),
        // and a legacy 3-token `dh 1 1` line — with the modern `dh` line
        // removed so it is the ONLY dh line — still loads through the same
        // arm, the absent third token defaulting true.
        let fresh = Player::spawn(&world);
        save(&path, &fresh, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let fresh_text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(
            fresh_text.lines().any(|l| l == "dh 0 0 1"),
            "the fresh flags are false with the ctor's enabled=true"
        );
        let fresh_saved = load(&path).expect("fresh sidecar");
        assert!(!fresh_saved.extra_accessory);
        assert!(!fresh_saved.unlocked_super_cart);
        assert!(fresh_saved.enabled_super_cart);
        let mut legacy: String = fresh_text
            .lines()
            .filter(|l| !l.starts_with("dh "))
            .map(|l| format!("{l}\n"))
            .collect();
        assert!(
            !legacy.lines().any(|l| l.starts_with("dh ")),
            "the modern dh line is gone before the legacy one is added"
        );
        legacy.push_str("dh 1 1\n");
        std::fs::write(player_path(&path), legacy).unwrap();
        let old = load(&path).expect("legacy dh sidecar");
        assert!(old.extra_accessory, "the v7 Demon Heart flag survives");
        assert!(old.unlocked_super_cart, "the v7 Super Cart flag survives");
        assert!(
            old.enabled_super_cart,
            "a legacy 2-token dh line defaults enabledSuperCart to the ctor true"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1224 (a13-212): the writer keeps one previous generation in
    /// `<path>.bak` and replaces the live `.trplayer` through a `.tmp`
    /// rename — `InternalSavePlayerFile` copies the old character to
    /// `path + ".bak"` before truncation (`Player.cs:55453-55456`), so a
    /// torn write can never leave the only copy half-written.
    #[test]
    fn c1224_the_player_sidecar_keeps_a_bak_and_replaces_atomically() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.x = 10.0;
        let dir = crate::test_world_helpers::test_scratch("persist-atomic");
        let path = dir.join("tr-persist-atomic.trwld");
        let live = player_path(&path);
        let bak = live.with_extension("trplayer.bak");
        let tmp = live.with_extension("trplayer.tmp");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        assert!(live.exists());
        assert!(!bak.exists(), "no previous generation on the first save");
        assert!(!tmp.exists(), "the tmp file is renamed into place");
        let first = std::fs::read_to_string(&live).unwrap();
        // A second save copies the previous file to `.bak` and swaps the
        // live file atomically.
        p.x = 25.0;
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        assert!(bak.exists(), "the previous generation is kept as .bak");
        assert_eq!(
            std::fs::read_to_string(&bak).unwrap(),
            first,
            "the .bak holds the previous save"
        );
        assert!(!tmp.exists(), "the tmp file is gone after the rename");
        let second = std::fs::read_to_string(&live).unwrap();
        assert_ne!(second, first);
        assert_eq!(load(&path).expect("sidecar").x, 25.0);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g87 — a v6 sidecar (no `dh` line) loads both unlocks false (the
    /// back-compat default; the Demon Heart / Super Cart are new in v7).
    #[test]
    fn w4_g87_a_v6_sidecar_loads_the_unlocks_false() {
        let dir = crate::test_world_helpers::test_scratch("persist-g87-v6");
        let path = dir.join("tr-persist-g87-v6.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // c1226 (a13-223): the kill line is the writer's `count id value`
        // form (`NPCKillsTracker.cs:60-71` / load `:73-81`); the old
        // `(BlueSlime 7)` fixture was not a shape any writer emitted.
        line.push_str("\n0\n89 80 76\n1 BlueSlime 7 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push('\n');
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v6 sidecar");
        assert!(!s.ate_artisan_bread, "the fresh player never ate one");
        assert_eq!(
            s.kills,
            vec![("BlueSlime".to_string(), 7)],
            "the v6 kill line parses the id + value pair"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g90: the v7 artisan-bread line round-trips — the permanent 5326
    /// unlock (`Player.ateArtisanBread`, `Player.cs:2032`) survives the
    /// sidecar save/load.
    #[test]
    fn the_artisan_bread_flag_round_trips() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.ate_artisan_bread = true;
        let dir = crate::test_world_helpers::test_scratch("persist-bread");
        let path = dir.join("tr-persist-bread.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("sidecar");
        assert!(s.ate_artisan_bread, "the flag survives the round trip");
        assert!(!s.used_aegis_fruit, "the aegis slot stays clear");
        // The fresh player never ate one: the flag loads false.
        let fresh = Player::spawn(&world);
        save(&path, &fresh, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        assert!(!load(&path).expect("sidecar").ate_artisan_bread);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c12881: a stray single-token post-dye line that is not `0`/`1` (a
    /// truncated/hand-edited line) must not overwrite `ate_artisan_bread`
    /// — only the 0/1 flag shape writes the bread bool, like the unlock
    /// and torch-pair shape gates.
    #[test]
    fn a_stray_single_token_post_dye_line_does_not_overwrite_the_bread_flag() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.ate_artisan_bread = true;
        let dir = crate::test_world_helpers::test_scratch("persist-bread-stray");
        let path = dir.join("tr-persist-bread-stray.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let mut text = std::fs::read_to_string(player_path(&path)).unwrap();
        text.push_str("x\n");
        std::fs::write(player_path(&path), text).unwrap();
        let s = load(&path).expect("sidecar");
        assert!(
            s.ate_artisan_bread,
            "a stray non-0/1 one-token line must not clear the bread flag"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g90: a v6 sidecar (no bread line) loads false — the ctor default
    /// (`Player.cs:56804`), the same version-gate shape as the dye line.
    #[test]
    fn version_6_loads_with_no_bread() {
        let dir = crate::test_world_helpers::test_scratch("persist-v6-bread");
        let path = dir.join("tr-persist-v6.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // c1226 (a13-223): the kill line is the writer's `count id value`
        // form (`NPCKillsTracker.cs:60-71` / load `:73-81`); the old
        // `(BlueSlime 7)` fixture was not a shape any writer emitted.
        line.push_str("\n0\n89 80 76\n1 BlueSlime 7 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push('\n');
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v6 sidecar");
        assert!(!s.extra_accessory, "v6 has no Demon Heart flag");
        assert!(!s.unlocked_super_cart, "v6 has no Super Cart flag");
        assert!(!s.ate_artisan_bread);
        assert_eq!(
            s.kills,
            vec![("BlueSlime".to_string(), 7)],
            "the v6 kill line parses the id + value pair"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g90 lane 7: the five shimmer unlocks round-trip through the v7
    /// flag block (`Player.cs:55504-55509` minus the g89-owned fruit).
    #[test]
    fn w4_g90_the_shimmer_unlocks_round_trip() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.used_aegis_crystal = true;
        p.used_galaxy_pearl = true;
        p.used_ambrosia = true;
        let dir = crate::test_world_helpers::test_scratch("persist-shimmer");
        let path = dir.join("tr-persist-shimmer.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v7 sidecar");
        assert!(s.used_aegis_crystal, "the crystal persisted");
        assert!(!s.used_arcane_crystal, "the unused arcane stays false");
        assert!(s.used_galaxy_pearl);
        assert!(!s.used_gummy_worm);
        assert!(s.used_ambrosia);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g90 lane 7: a v7 sidecar written BEFORE the unlock extension (the
    /// bread line only, the g90 first-pass shape) loads with all five
    /// unlocks absent — each flag reads its own optional line.
    #[test]
    fn w4_g90_a_bread_only_v7_loads_without_the_unlocks() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-bread-only");
        let path = dir.join("tr-persist-v7.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n1007 0 0 0 0 1015 0 0 0 0 \n1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the bread-only v7 still reads");
        // c1229 (a13-224): a lone one-token v7 flag line cannot self-identify
        // — g90 wrote it as `ateArtisanBread` (`Player.cs:55502`), g89 as
        // `usedAegisFruit` (`:55505`), read from separate positional fields
        // (`:55969`, `:55980`). The ambiguous line grants neither.
        assert!(!s.ate_artisan_bread, "the lone flag is not read as bread");
        assert!(
            !s.used_aegis_fruit,
            "nor silently granted as the aegis fruit"
        );
        assert!(!s.used_aegis_crystal, "the absent lines load false");
        assert!(!s.used_arcane_crystal);
        assert!(!s.used_galaxy_pearl);
        assert!(!s.used_gummy_worm);
        assert!(!s.used_ambrosia);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g89 — the permanent Aegis Fruit unlock round-trips through the
    /// sidecar's unlock line (v7 wrote it; save `Player.cs:55505` / load
    /// `:55980`): the flag survives the world reload, so the +4 booster
    /// (`:12853-12856`) resumes with the character.
    #[test]
    fn w4_g89_the_aegis_fruit_unlock_round_trips() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.used_aegis_fruit = true;
        let dir = crate::test_world_helpers::test_scratch("persist-aegis");
        let path = dir.join("tr-persist-aegis.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the sidecar");
        assert!(s.used_aegis_fruit, "the unlock persisted");
        // The fresh player loads false.
        let fresh = Player::spawn(&world);
        save(&path, &fresh, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        assert!(!load(&path).expect("the sidecar").used_aegis_fruit);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g89 — the Gummy Worm unlock rides the v8 unlock line's SECOND
    /// token (`Player.usedGummyWorm`, save `Player.cs:55508` / load
    /// `:55983`); a lone one-token v7 post-dye flag line is ambiguous —
    /// it could be `ateArtisanBread` (`Player.cs:55502`/`:55969`) or
    /// `usedAegisFruit` (`:55505`/`:55980`), loaded from SEPARATE
    /// positional fields in C# — so the v7 back-read loads both the fruit
    /// and the worm absent (c1229/a13-224).
    #[test]
    fn w4_g89_the_gummy_worm_unlock_round_trips_and_v7_back_reads() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.used_gummy_worm = true;
        let dir = crate::test_world_helpers::test_scratch("persist-gummy");
        let path = dir.join("tr-persist-gummy.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v8 sidecar");
        assert!(s.used_gummy_worm, "the unlock persisted");
        assert!(!s.used_aegis_fruit, "the first token stayed false");
        // Both flags round-trip independently.
        p.used_aegis_fruit = true;
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v8 sidecar");
        assert!(s.used_aegis_fruit && s.used_gummy_worm);
        // A v7 file with a lone one-token flag line: the line is ambiguous
        // (c1229/a13-224 — g89's `usedAegisFruit` `Player.cs:55505` vs g90's
        // `ateArtisanBread` `:55502`, separate positional fields
        // `:55980`/`:55969`), so the fruit stays false and the worm absent.
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n1007 0 0 0 0 1015 0 0 0 0 \n1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the v7 sidecar still reads");
        assert!(!s.used_aegis_fruit, "a lone v7 flag line is ambiguous — not granted");
        assert!(!s.used_gummy_worm, "a v7 line carries no worm token");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g89c — the Ambrosia unlock rides the v9 unlock line's THIRD
    /// token (`Player.usedAmbrosia`, save `Player.cs:55509` / load
    /// `:55984`); a v8 two-token line loads with the ambrosia absent while
    /// both earlier halves still read.
    #[test]
    fn w4_g89c_the_ambrosia_unlock_round_trips_and_v8_back_reads() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.used_ambrosia = true;
        let dir = crate::test_world_helpers::test_scratch("persist-ambrosia");
        let path = dir.join("tr-persist-ambrosia.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v9 sidecar");
        assert!(s.used_ambrosia, "the unlock persisted");
        assert!(!s.used_aegis_fruit && !s.used_gummy_worm);
        // All three flags round-trip independently.
        p.used_aegis_fruit = true;
        p.used_gummy_worm = true;
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v9 sidecar");
        assert!(s.used_aegis_fruit && s.used_gummy_worm && s.used_ambrosia);
        // A v8 file: the unlock line carries two tokens.
        let mut line = String::from("8\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n1007 0 0 0 0 1015 0 0 0 0 \n0 1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the v8 sidecar still reads");
        assert!(!s.used_aegis_fruit && s.used_gummy_worm, "the v8 tokens read");
        assert!(!s.used_ambrosia, "a v8 line carries no ambrosia token");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g89i — the Aegis Crystal unlock rides the v10 unlock line's
    /// FOURTH token (`Player.usedAegisCrystal`, save `Player.cs:55504` /
    /// load `:55979`; the binding g88-v10 order crystal=4/arcane=5/pearl=6,
    /// research/138 §6); a v9 three-token line loads with the crystal
    /// absent while all three earlier halves still read.
    #[test]
    fn w4_g89i_the_aegis_crystal_unlock_round_trips_and_v9_back_reads() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.used_aegis_crystal = true;
        let dir = crate::test_world_helpers::test_scratch("persist-aegis-crystal");
        let path = dir.join("tr-persist-aegis-crystal.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v10 sidecar");
        assert!(s.used_aegis_crystal, "the unlock persisted (token 4)");
        assert!(!s.used_aegis_fruit && !s.used_gummy_worm && !s.used_ambrosia);
        // All four flags round-trip independently.
        p.used_aegis_fruit = true;
        p.used_gummy_worm = true;
        p.used_ambrosia = true;
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v10 sidecar");
        assert!(
            s.used_aegis_fruit && s.used_gummy_worm && s.used_ambrosia && s.used_aegis_crystal
        );
        // A v9 file: the unlock line carries three tokens (no crystal).
        let mut line = String::from("9\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n1007 0 0 0 0 1015 0 0 0 0 \n1 1 1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the v9 sidecar still reads");
        assert!(
            s.used_aegis_fruit && s.used_gummy_worm && s.used_ambrosia,
            "the v9 tokens read"
        );
        assert!(!s.used_aegis_crystal, "a v9 line carries no crystal token");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g89 — a v6 sidecar (no unlock line) loads with the Aegis Fruit
    /// unlock absent; the version gate keeps the old files readable.
    #[test]
    fn w4_g89_version_6_loads_without_the_unlock() {
        let dir = crate::test_world_helpers::test_scratch("persist-v6-aegis");
        let path = dir.join("tr-persist-v6.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n1007 0 0 0 0 1015 0 0 0 0 \n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the v6 sidecar still reads");
        assert!(!s.used_aegis_fruit, "older files carry no unlock");
        assert!(!s.used_gummy_worm, "older files carry no worm either");
        assert!(!s.used_ambrosia, "nor ambrosia");
        assert_eq!(s.dye[0], 1007, "the v6 dye line still parses");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-f33 — the Torch God's Favor biome-torch pair round-trips the
    /// current TRPLAYER v13 writer (`Player.unlockedBiomeTorches` /
    /// `UsingBiomeTorches`, save `Player.cs:55500-55501` / load
    /// `:55965-55966`): the permanent unlock survives the world reload, so
    /// the biome torches resume with the character.
    #[test]
    fn w4_f33_the_biome_torch_pair_round_trips_the_sidecar() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.unlocked_biome_torches = true;
        p.set_using_biome_torches(true);
        let dir = crate::test_world_helpers::test_scratch("persist-torch-favor");
        let path = dir.join("tr-persist-torch-favor.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the current sidecar");
        assert!(s.unlocked_biome_torches, "the unlock persisted");
        assert!(s.using_biome_torches, "the toggle persisted");
        // The fresh player loads false.
        let fresh = Player::spawn(&world);
        save(&path, &fresh, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the current sidecar");
        assert!(!s.unlocked_biome_torches);
        assert!(!s.using_biome_torches);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-f33 — a v6 sidecar (no biome-torch line) loads with the Torch God
    /// unlock absent; the version gate keeps the old files readable.
    #[test]
    fn w4_f33_version_6_loads_without_the_torch_unlock() {
        let dir = crate::test_world_helpers::test_scratch("persist-v6-torch");
        let path = dir.join("tr-persist-v6-torch.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // c1226 (a13-223): the kill line is the writer's `count id value`
        // form (`NPCKillsTracker.cs:60-71` / load `:73-81`); the old
        // `(BlueSlime 7)` fixture was not a shape any writer emitted.
        line.push_str("\n0\n89 80 76\n1 BlueSlime 7 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push('\n');
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the v6 sidecar");
        assert_eq!(s.armor, [89, 80, 76]);
        assert!(!s.unlocked_biome_torches, "the unlock is absent pre-v7");
        assert!(!s.using_biome_torches);
        assert_eq!(
            s.kills,
            vec![("BlueSlime".to_string(), 7)],
            "the v6 kill line parses the id + value pair"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-f33 — the g90 v7 collision tolerance: W4-g90's pushed branch writes
    /// a v7 line with ONE token (the artisan-bread flag). f33's reader is
    /// token-count tolerant — a 1-token v7 line loads the torch pair false
    /// (the correct default for a character that never used the favor), no
    /// error. The current superset writer carries both shapes on
    /// separate lines (the biome-torch pair is the LAST post-dye line).
    #[test]
    fn w4_f33_a_one_token_v7_line_loads_the_torch_pair_false() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-g90");
        let path = dir.join("tr-persist-v7-g90.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // c1226 (a13-223): the kill line is the writer's `count id value`
        // form (`NPCKillsTracker.cs:60-71` / load `:73-81`); the old
        // `(BlueSlime 7)` fixture was not a shape any writer emitted.
        line.push_str("\n0\n89 80 76\n1 BlueSlime 7 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        // The g90 bread flag (one token), NOT the torch pair.
        line.push_str("\n1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the g90 v7 sidecar loads");
        assert!(!s.unlocked_biome_torches, "no torch unlock in a bread-only file");
        assert!(!s.using_biome_torches);
        // c1229 (a13-224): the lone one-token flag line is ambiguous between
        // g90's `ateArtisanBread` (`Player.cs:55502`/`:55969`) and g89's
        // `usedAegisFruit` (`:55505`/`:55980`), so neither unlock is granted.
        assert!(!s.ate_artisan_bread, "the lone flag is not read as bread");
        assert!(
            !s.used_aegis_fruit,
            "the lone flag is not silently granted as aegis fruit"
        );
        assert_eq!(
            s.kills,
            vec![("BlueSlime".to_string(), 7)],
            "the v7 kill line parses the id + value pair"
        );
        assert_eq!(s.life_max, None);
        assert_eq!(s.mana_max, None);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn version_3_loads_with_empty_armor() {
        let dir = crate::test_world_helpers::test_scratch("persist-v3");
        let path = dir.join("tr-persist-v3.trwld");
        let mut line = String::from("3\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v3 sidecar");
        assert_eq!(s.armor, [0, 0, 0]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-4.2 (dirty): a v5 sidecar (no dye line) loads with every dye slot
    /// empty — the version-6 dye read is gated on the file version.
    #[test]
    fn version_5_loads_with_empty_dye() {
        let dir = crate::test_world_helpers::test_scratch("persist-v5");
        let path = dir.join("tr-persist-v5.trwld");
        let mut line = String::from("5\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // c1226 (a13-223): the kill line is the writer's `count id value`
        // form (`NPCKillsTracker.cs:60-71` / load `:73-81`); the old
        // `(BlueSlime 7)` fixture was not a shape any writer emitted.
        line.push_str("\n0\n89 80 76\n1 BlueSlime 7 \n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v5 sidecar");
        assert_eq!(s.armor, [89, 80, 76]);
        assert_eq!(s.dye, [0; 10]);
        assert_eq!(
            s.kills,
            vec![("BlueSlime".to_string(), 7)],
            "the v5 kill line parses the id + value pair"
        );
        assert_eq!(s.life_max, None, "pre-v7 files carry no life maxima");
        assert_eq!(s.mana_max, None, "pre-v7 files carry no mana maxima");
        assert!(!s.used_aegis_fruit, "pre-v7 files carry no unlock");
        assert!(!s.used_gummy_worm, "pre-v8 files carry no worm unlock");
        assert!(!s.used_ambrosia, "pre-v9 files carry no ambrosia unlock");
        assert!(!s.used_aegis_crystal, "pre-v10 files carry no crystal unlock");
        assert!(!s.used_arcane_crystal, "pre-v10 files carry no arcane unlock");
        assert!(!s.used_galaxy_pearl, "pre-v10 files carry no pearl unlock");
        assert!(!s.ate_artisan_bread, "pre-v7 files carry no loaf unlock");
        assert!(!s.unlocked_biome_torches, "pre-v7 files carry no torch unlock");
        assert!(!s.using_biome_torches);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g88: a v6 sidecar (dye, no v7 block) loads with `None`/false —
    /// the loader keeps the fresh-default maxima for pre-upgrade saves.
    #[test]
    fn version_6_loads_without_life_maxima() {
        let dir = crate::test_world_helpers::test_scratch("persist-v6");
        let path = dir.join("tr-persist-v6.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push('\n');
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v6 sidecar");
        assert_eq!(s.armor, [89, 80, 76]);
        assert_eq!(s.dye, [0; 10]);
        assert_eq!(s.life_max, None);
        assert_eq!(s.mana_max, None);
        assert!(!s.used_aegis_fruit);
        assert!(!s.used_gummy_worm);
        assert!(!s.used_ambrosia);
        assert!(!s.used_aegis_crystal);
        assert!(!s.used_arcane_crystal);
        assert!(!s.used_galaxy_pearl);
        assert!(!s.ate_artisan_bread, "v6 loads false — the ctor default");
        assert!(!s.unlocked_biome_torches, "pre-v7 files carry no torch unlock");
        assert!(!s.using_biome_torches);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g88: the v7 read clamps the permanent life cap at 500
    /// (`Player.cs:55944-55948`) and the permanent mana cap at 200
    /// (`:55950-55954`) — the superset block's both pairs.
    #[test]
    fn version_7_clamps_the_permanent_caps() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-clamp");
        let path = dir.join("tr-persist-v7.trwld");
        let mut line = String::from("7\n1.0 2.0 500\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n0\n900 900\n900 900\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v7 sidecar");
        assert_eq!(s.life_max, Some((500, 900)), "the life permanent half clamps");
        assert_eq!(s.mana_max, Some((200, 900)), "the mana permanent half clamps");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The reconciliation witness: g89's FLAG-ONLY v7 (one post-dye line,
    /// `920014cb`'s writer) still loads (no error, maxima at None); its
    /// lone one-token flag line is ambiguous (c1229/a13-224 — g89's
    /// `usedAegisFruit` `Player.cs:55505` vs g90's `ateArtisanBread`
    /// `:55502`, loaded from separate positional fields `:55980`/`:55969`),
    /// so neither permanent unlock is granted.
    #[test]
    fn w4_g89s_flag_only_v7_still_loads() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-g89");
        let path = dir.join("tr-persist-v7-g89.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1\n"); // g89's single flag line
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("g89's v7 sidecar");
        assert!(!s.used_aegis_fruit, "the lone flag is not granted unchecked");
        assert_eq!(s.life_max, None, "no life pair in g89's writer");
        assert_eq!(s.mana_max, None, "no mana pair in g89's writer");
        assert!(!s.ate_artisan_bread, "no bread line in g89's writer");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The reconciliation witness: the pre-reconciliation LIFE-ONLY v7
    /// (`f1eb9b60`'s writer — the first post-dye line is a TWO-token
    /// pair) still loads: the pair dispatches to life, mana stays None,
    /// the flag stays false.
    #[test]
    fn the_life_only_v7_still_loads() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-life-only");
        let path = dir.join("tr-persist-v7-life.trwld");
        let mut line = String::from("7\n1.0 2.0 405\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n405 405\n"); // f1eb9b60's single life line
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the life-only v7 sidecar");
        assert_eq!(s.life_max, Some((405, 405)));
        assert_eq!(s.mana_max, None);
        assert!(!s.used_aegis_fruit);
        assert!(!s.ate_artisan_bread);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The fold witness: g90's BREAD-ONLY v7 (`1f1b88f0`'s writer — one
    /// post-dye flag line) still loads without error, but a lone one-token
    /// flag line cannot self-identify (c1229/a13-224): the C# saves
    /// `ateArtisanBread` at `Player.cs:55502` and `usedAegisFruit` at
    /// `:55505`, loading them from separate positional fields
    /// (`:55969`/`:55980`). Neither unlock is granted; the maxima stay None.
    #[test]
    fn g90s_bread_only_v7_lone_flag_grants_neither_unlock() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-g90");
        let path = dir.join("tr-persist-v7-g90.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1\n"); // g90's single flag line
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("g90's v7 sidecar");
        assert!(
            !s.used_aegis_fruit,
            "the ambiguous lone flag grants no aegis fruit"
        );
        assert!(!s.ate_artisan_bread, "the ambiguous lone flag grants no bread");
        assert_eq!(s.life_max, None);
        assert_eq!(s.mana_max, None);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The fold witness: the three-line g88⨉g89 superset (`717e0640`'s
    /// writer — flag, life pair, mana pair, NO bread line) still loads; with
    /// the maxima pairs present the single one-token line is positionally the
    /// aegis flag (c12879/c12880: C# saves `usedAegisFruit` `Player.cs:55505`
    /// and `ateArtisanBread` `:55502` and loads them from separate fields
    /// `:55980`/`:55969`), so the fruit is restored and the bread stays false.
    #[test]
    fn the_three_line_superset_still_loads_without_bread() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-3line");
        let path = dir.join("tr-persist-v7-3line.trwld");
        let mut line = String::from("7\n1.0 2.0 420\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1\n420 420\n60 80\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the three-line superset sidecar");
        assert!(
            s.used_aegis_fruit,
            "the 1+2+2 block's one-token line is the aegis flag"
        );
        assert_eq!(s.life_max, Some((420, 420)));
        assert_eq!(s.mana_max, Some((60, 80)));
        assert!(!s.ate_artisan_bread, "the pre-fold writer had no bread line");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The FULL superset round-trip: all post-dye lines survive a
    /// save/load, in the contract order (v11 six-token unlock line, life
    /// pair, mana pair, bread flag, loadout index + 3 stored sets, the
    /// f33 biome-torch pair LAST).
    #[test]
    fn the_superset_round_trips_the_full_block() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.used_aegis_fruit = true;
        p.used_gummy_worm = true;
        p.used_ambrosia = true;
        p.used_aegis_crystal = true;
        p.used_arcane_crystal = true;
        p.used_galaxy_pearl = true;
        p.life_max_base = 420;
        p.max_hp = 420;
        p.mana_max_base = 60;
        p.mana_max = 80; // an Arcane-inflated effective half rides verbatim
        p.ate_artisan_bread = true;
        p.current_loadout_index = 1;
        p.loadouts[2].armor[0] = loadout_item(90);
        // The f33 torch pair (v11): the unlock + the builder toggle.
        p.unlocked_biome_torches = true;
        p.set_using_biome_torches(true);
        let dir = crate::test_world_helpers::test_scratch("persist-v11-superset");
        let path = dir.join("tr-persist-v11-superset.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 1 << 5).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(text.starts_with("TRPLAYER 14\n"), "the superset writer emits v14");
        let post_dye: Vec<&str> = text.lines().skip(7).collect();
        assert_eq!(
            post_dye.len(),
            10,
            "unlock/life/mana/bread/index + 3 sets + dh + torch"
        );
        assert_eq!(
            &post_dye[..5],
            ["1 1 1 1 1 1", "420 420", "60 80", "1", "1 32"]
        );
        assert_eq!(
            post_dye[8], "dh 0 0 1",
            "the g87 live sentinel (extra/unlocked/enabled) rides before the torch pair"
        );
        assert_eq!(post_dye[9], "1 1", "the f33 torch pair rides LAST");
        let s = load(&path).expect("the superset v11 sidecar");
        assert!(s.used_aegis_fruit);
        assert!(s.used_gummy_worm);
        assert!(s.used_ambrosia);
        assert!(s.used_aegis_crystal);
        assert!(s.used_arcane_crystal);
        assert!(s.used_galaxy_pearl);
        assert_eq!(s.life_max, Some((420, 420)));
        assert_eq!(s.mana_max, Some((60, 80)));
        assert!(s.ate_artisan_bread);
        assert_eq!(s.current_loadout_index, 1);
        assert_eq!(s.equip_share_flags, 1 << 5);
        assert_eq!(s.loadouts[2].armor[0].kind, 90);
        assert!(s.unlocked_biome_torches, "the f33 unlock rides the v11 line");
        assert!(s.using_biome_torches, "the toggle half rides with it");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The g89b fold witness: g89b's OWN v8 (`9bf03ede`'s writer — the
    /// two-token unlock line ONLY, no pairs/bread/loadouts) loads: both
    /// unlocks read positionally, everything else keeps fresh defaults.
    #[test]
    fn g89bs_unlock_only_v8_still_loads() {
        let dir = crate::test_world_helpers::test_scratch("persist-v8-g89b");
        let path = dir.join("tr-persist-v8-g89b.trwld");
        let mut line = String::from("8\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n0 1\n"); // g89b's unlock line: no fruit, worm eaten
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("g89b's v8 sidecar");
        assert!(!s.used_aegis_fruit);
        assert!(s.used_gummy_worm, "the second token reads");
        assert!(!s.used_ambrosia, "the v8 line carries no third token");
        assert_eq!(s.life_max, None);
        assert_eq!(s.mana_max, None);
        assert!(!s.ate_artisan_bread);
        assert_eq!(s.current_loadout_index, 0);
        assert_eq!(s.loadouts, [crate::loadout::EquipmentLoadout::default(); 3]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c12877/c12904: every v8+ writer emits at least TWO unlock tokens (v8 2,
    /// v9 3, v10+ 6) and the C# reads the unlock block positionally
    /// (`Player.cs:55979-55984`); a lone 1-token 0/1 line AFTER the valid
    /// unlock line is the bread flag (`Player.cs:55969` is a separate
    /// positional boolean from the fruit `:55980`), never the unlock line.
    #[test]
    fn a_one_token_v8_line_reads_as_bread_not_the_unlock_line() {
        let dir = crate::test_world_helpers::test_scratch("persist-v8-1tok");
        let path = dir.join("tr-persist-v8-1tok.trwld");
        let mut line = String::from("8\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n0 1\n1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v8 sidecar");
        assert!(
            !s.used_aegis_fruit,
            "a 1-token line is not the unlock line under v8+"
        );
        assert!(s.used_gummy_worm, "the v8 two-token unlock line reads");
        assert!(s.ate_artisan_bread, "the 1-token 0/1 line is the bread flag");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The reservation witness: unlock-line token 7+ is RESERVED (DD2 —
    /// the layout doc's token map) and skipped, never misparsed as maxima
    /// pairs; the block behind it still reads. Tokens 4-6 are now LIVE
    /// (the v10 crystal trio — g90b/a6).
    #[test]
    fn reserved_unlock_tokens_are_skipped() {
        let dir = crate::test_world_helpers::test_scratch("persist-v10-reserved");
        let path = dir.join("tr-persist-v10-reserved.trwld");
        let mut line = String::from("10\n1.0 2.0 420\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        // A future writer's unlock line: six vanilla used flags (Player.cs:55977-55985)
        // + the port-reserved token 7 (DD2; the release>=324 bool at :55971-55974
        // is a separate discarded field, not an unlock token).
        line.push_str("\n1 1 1 1 1 1 1\n420 420\n60 80\n1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v10 sidecar");
        assert!(s.used_aegis_fruit);
        assert!(s.used_gummy_worm);
        assert!(s.used_ambrosia, "token 3 reads — the g89c fold");
        assert!(s.used_aegis_crystal, "token 4 reads — the v10 crystal fold");
        assert!(s.used_arcane_crystal, "token 5 reads");
        assert!(s.used_galaxy_pearl, "token 6 reads");
        assert_eq!(s.life_max, Some((420, 420)), "the pairs read past the line");
        assert_eq!(s.mana_max, Some((60, 80)));
        assert!(s.ate_artisan_bread);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The g89c fold witness: g89c's OWN v9 (`78766306`'s writer — the
    /// three-token unlock line ONLY, no pairs/bread/loadouts) loads: all
    /// three unlocks read positionally, everything else keeps fresh
    /// defaults.
    #[test]
    fn g89cs_unlock_only_v9_still_loads() {
        let dir = crate::test_world_helpers::test_scratch("persist-v9-g89c");
        let path = dir.join("tr-persist-v9-g89c.trwld");
        let mut line = String::from("9\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n0 0 1\n"); // g89c's unlock line: only the ambrosia
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("g89c's v9 sidecar");
        assert!(!s.used_aegis_fruit);
        assert!(!s.used_gummy_worm);
        assert!(s.used_ambrosia, "the third token reads");
        assert_eq!(s.life_max, None);
        assert_eq!(s.mana_max, None);
        assert!(!s.ate_artisan_bread);
        assert_eq!(s.current_loadout_index, 0);
        assert_eq!(s.loadouts, [crate::loadout::EquipmentLoadout::default(); 3]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The g89c fold witness: a v8 TWO-token unlock line under version 9
    /// (g89c's own back-read shape) still reads fruit + worm; the
    /// ambrosia keeps false.
    #[test]
    fn a_two_token_unlock_line_reads_under_v9() {
        let dir = crate::test_world_helpers::test_scratch("persist-v9-2tok");
        let path = dir.join("tr-persist-v9-2tok.trwld");
        let mut line = String::from("9\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1 1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v9 sidecar");
        assert!(s.used_aegis_fruit && s.used_gummy_worm, "the v8 tokens read");
        assert!(!s.used_ambrosia, "no third token — the ambrosia absent");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The fold witness: the pre-v9 superset writer's OWN v8 (fold 3's
    /// `a07c83a0` — the two-token unlock line + pairs + bread + loadout
    /// block) still loads under the v9 reader: the unlock back-read keeps
    /// ambrosia false, everything behind it reads unchanged.
    #[test]
    fn the_v8_superset_still_loads_without_ambrosia() {
        let dir = crate::test_world_helpers::test_scratch("persist-v8-superset-back");
        let path = dir.join("tr-persist-v8-superset-back.trwld");
        let mut line = String::from("8\n1.0 2.0 420\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1 1\n420 420\n60 80\n1\n1 32\n");
        for _ in 0..3 {
            for _ in 0..41 {
                line.push_str("0 ");
            }
            line.push('\n');
        }
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the pre-v9 superset sidecar");
        assert!(s.used_aegis_fruit && s.used_gummy_worm);
        assert!(!s.used_ambrosia, "the v8 unlock line carries no third token");
        assert_eq!(s.life_max, Some((420, 420)));
        assert_eq!(s.mana_max, Some((60, 80)));
        assert!(s.ate_artisan_bread);
        assert_eq!(s.current_loadout_index, 1);
        assert_eq!(s.equip_share_flags, 32);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v10 fold witness: this branch's OWN pre-v10 superset (the v9
    /// writer — the three-token unlock line + pairs + bread + loadout
    /// block) still loads under the v10 reader: the unlock back-read
    /// keeps the crystal trio false, everything behind it reads
    /// unchanged (research/122 §3.1/§4.4's 3-token v9 back-read).
    #[test]
    fn the_v9_superset_still_loads_without_the_crystals() {
        let dir = crate::test_world_helpers::test_scratch("persist-v9-superset-back");
        let path = dir.join("tr-persist-v9-superset-back.trwld");
        let mut line = String::from("9\n1.0 2.0 420\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1 1 1\n420 420\n60 80\n1\n1 32\n");
        for _ in 0..3 {
            for _ in 0..41 {
                line.push_str("0 ");
            }
            line.push('\n');
        }
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the pre-v10 superset sidecar");
        assert!(s.used_aegis_fruit && s.used_gummy_worm && s.used_ambrosia);
        assert!(!s.used_aegis_crystal, "the v9 line carries no token 4");
        assert!(!s.used_arcane_crystal, "no token 5");
        assert!(!s.used_galaxy_pearl, "no token 6");
        assert_eq!(s.life_max, Some((420, 420)));
        assert_eq!(s.mana_max, Some((60, 80)));
        assert!(s.ate_artisan_bread);
        assert_eq!(s.current_loadout_index, 1);
        assert_eq!(s.equip_share_flags, 32);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v10 fold witness: a v9 THREE-token unlock line under version
    /// 10 (the back-read shape) still reads fruit + worm + ambrosia; the
    /// crystal trio keeps false.
    #[test]
    fn a_three_token_unlock_line_reads_under_v10() {
        let dir = crate::test_world_helpers::test_scratch("persist-v10-3tok");
        let path = dir.join("tr-persist-v10-3tok.trwld");
        let mut line = String::from("10\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1 1 1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v10 sidecar");
        assert!(
            s.used_aegis_fruit && s.used_gummy_worm && s.used_ambrosia,
            "the v9 tokens read"
        );
        assert!(!s.used_aegis_crystal, "no fourth token — the crystal absent");
        assert!(!s.used_arcane_crystal);
        assert!(!s.used_galaxy_pearl);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v10 fold witness: a SIX-token unlock line under version 10
    /// reads all six flags positionally — the crystal trio in the
    /// vanilla `.plr` relative order (token 4 aegis-crystal `:55504`,
    /// token 5 arcane `:55506`, token 6 pearl `:55507`).
    #[test]
    fn the_six_token_unlock_line_reads_under_v10() {
        let dir = crate::test_world_helpers::test_scratch("persist-v10-6tok");
        let path = dir.join("tr-persist-v10-6tok.trwld");
        let mut line = String::from("10\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        // Only the crystal trio eaten: tokens 4/5/6 set, 1-3 clear.
        line.push_str("\n0 0 0 1 1 1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v10 sidecar");
        assert!(!s.used_aegis_fruit && !s.used_gummy_worm && !s.used_ambrosia);
        assert!(s.used_aegis_crystal, "token 4 — the aegis crystal");
        assert!(s.used_arcane_crystal, "token 5 — the arcane crystal");
        assert!(s.used_galaxy_pearl, "token 6 — the galaxy pearl");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v11 fold witness (research/135 §2's rule, landed): g90b's OWN
    /// v7 block (`e76ee133`'s writer — the bread line then five one-token
    /// shimmer flag lines in the `.plr` order crystal/arcane/pearl/
    /// gummy/ambrosia) loads LOSSLESSLY: exactly six lines, all
    /// one-token, is unambiguously the lane-7 shape — read positionally
    /// per 135 §1's table. The pre-135 bounded misread (bread→aegis,
    /// last-line→bread) is gone; aegis stays false (g90b never wrote it).
    #[test]
    fn g90bs_six_line_v7_loads_positionally() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-g90b");
        let path = dir.join("tr-persist-v7-g90b.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        // g90b's block: bread=1, then crystal=1, arcane=0, pearl=1,
        // gummy=0, ambrosia=1 (each its own line).
        line.push_str("\n1\n1\n0\n1\n0\n1\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("g90b's v7 sidecar");
        assert!(s.ate_artisan_bread, "line 8 — the bread flag (135 §1)");
        assert!(s.used_aegis_crystal, "line 9 — the aegis crystal");
        assert!(!s.used_arcane_crystal, "line 10 — arcane clear");
        assert!(s.used_galaxy_pearl, "line 11 — the galaxy pearl");
        assert!(!s.used_gummy_worm, "line 12 — worm clear");
        assert!(s.used_ambrosia, "line 13 — the ambrosia");
        assert!(!s.used_aegis_fruit, "g90b never wrote the g89 fruit");
        assert_eq!(s.life_max, None, "no pairs in the lane-7 writer");
        assert_eq!(s.mana_max, None);
        assert!(!s.unlocked_biome_torches, "no torch pair either");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v11 fold witness: f33's OWN torch-only v7 (`8a000407`'s
    /// writer — ONE two-token 0/1 pair directly after dye) loads
    /// losslessly: no maxima pair can be all-0/1 (the permanent halves
    /// start at 100/20), so the lone all-boolean pair is unambiguously
    /// the biome-torch pair (`Player.cs:55965-55966`).
    #[test]
    fn f33s_torch_only_v7_loads_positionally() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-f33");
        let path = dir.join("tr-persist-v7-f33.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1 1\n"); // f33's pair: unlocked + using
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("f33's v7 sidecar");
        assert!(s.unlocked_biome_torches, "the :55500 unlock reads");
        assert!(s.using_biome_torches, "the :55501 toggle reads");
        assert_eq!(s.life_max, None, "NOT misparsed as the life pair");
        assert_eq!(s.mana_max, None);
        assert!(!s.used_aegis_fruit);
        assert!(!s.ate_artisan_bread);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v11 fold witness: this branch's OWN pre-v11 superset (the v10
    /// writer — six-token unlock + pairs + bread + loadout block, NO
    /// torch line) still loads under the v11 reader: everything reads
    /// unchanged, the torch pair keeps false (the v11 back-read).
    #[test]
    fn the_v10_superset_still_loads_without_the_torch_pair() {
        let dir = crate::test_world_helpers::test_scratch("persist-v10-superset-back");
        let path = dir.join("tr-persist-v10-superset-back.trwld");
        let mut line = String::from("10\n1.0 2.0 420\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n1 1 1 1 1 1\n420 420\n60 80\n1\n1 32\n");
        for _ in 0..3 {
            for _ in 0..41 {
                line.push_str("0 ");
            }
            line.push('\n');
        }
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the pre-v11 superset sidecar");
        assert!(s.used_aegis_fruit && s.used_gummy_worm && s.used_ambrosia);
        assert!(s.used_aegis_crystal && s.used_arcane_crystal && s.used_galaxy_pearl);
        assert_eq!(s.life_max, Some((420, 420)));
        assert_eq!(s.mana_max, Some((60, 80)));
        assert!(s.ate_artisan_bread);
        assert_eq!(s.current_loadout_index, 1);
        assert_eq!(s.equip_share_flags, 32);
        assert!(!s.unlocked_biome_torches, "the v10 block ends at the sets");
        assert!(!s.using_biome_torches);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v11 fold witness: the f33 torch pair round-trips alone on the
    /// superset writer (the fresh player is locked; the pair survives,
    /// everything else defaults) — f33's own round-trip re-pinned to v11.
    #[test]
    fn w4_f33_the_biome_torch_pair_round_trips_the_sidecar_union_b() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.unlocked_biome_torches = true;
        p.set_using_biome_torches(true);
        // A distinct scratch dir: the sibling torch test owns
        // `persist-torch-favor`, and both run in parallel in one pid.
        let dir = crate::test_world_helpers::test_scratch("persist-torch-favor-union");
        let path = dir.join("tr-persist-torch-favor-union.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v11 sidecar");
        assert!(s.unlocked_biome_torches, "the unlock persisted");
        assert!(s.using_biome_torches, "the toggle persisted");
        // The fresh player loads false.
        let fresh = Player::spawn(&world);
        save(&path, &fresh, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("the v11 sidecar");
        assert!(!s.unlocked_biome_torches);
        assert!(!s.using_biome_torches);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The v11 fold witness: the toggle half rides the PROPERTY, not a
    /// second field — unlocked with the builder toggle OFF writes
    /// `1 0` (the getter's `builderAccStatus[11] == 0` gate,
    /// `Player.cs:3937-3951`), and a locked player writes `0 0` even
    /// with slot 11 at 0 (the getter's unlock gate).
    #[test]
    fn the_torch_toggle_half_rides_the_property_getter() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.unlocked_biome_torches = true;
        p.set_using_biome_torches(false); // builderAccStatus[11] = 1
        let dir = crate::test_world_helpers::test_scratch("persist-torch-toggle");
        let path = dir.join("tr-persist-torch-toggle.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(text.lines().last() == Some("1 0"), "unlocked, toggle off");
        let s = load(&path).expect("the v11 sidecar");
        assert!(s.unlocked_biome_torches);
        assert!(!s.using_biome_torches);
        // Locked + slot 11 at 0: the getter still says false.
        let mut locked = Player::spawn(&world);
        locked.set_using_biome_torches(true);
        save(&path, &locked, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(text.lines().last() == Some("0 0"), "the unlock gate wins");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g90 fold: the artisan-bread flag round-trips alone (the fresh
    /// player never ate one; the flag survives, everything else defaults).
    // (c12891: the `_union_b` duplicate was removed; the original test now
    // carries its `!used_aegis_fruit` and fresh-player assertions.)

    /// W4-g55 fold — the loadout block round-trips: the index, the live
    /// share word, and each stored set's armor/dye kinds + hide flags +
    /// share word (`d2210b91`'s witness, the superset's block order).
    #[test]
    fn w4_g55_the_loadout_block_round_trips() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.current_loadout_index = 1;
        p.loadouts[2].armor[0] = loadout_item(90); // Iron Helmet stored in set 2
        let mut red_dye = loadout_item(1007); // Red Dye — a stackable dye
        red_dye.count = 7;
        p.loadouts[2].dye[1] = red_dye;
        p.loadouts[2].hide[4] = true;
        p.loadouts[2].set_shared(0, true);
        let dir = crate::test_world_helpers::test_scratch("persist-loadout");
        let path = dir.join("tr-persist-loadout.trwld");
        let inv = [(0u16, 0u32); 50];
        save(&path, &p, inv, 0, [0, 0, 0], &[0; 10], &[], 1 << 5).unwrap();
        let s = load(&path).expect("the current sidecar");
        assert_eq!(s.current_loadout_index, 1);
        assert_eq!(s.equip_share_flags, 1 << 5);
        assert_eq!(s.loadouts[2].armor[0].kind, 90);
        assert_eq!(s.loadouts[2].dye[1].kind, 1007);
        // c12882: the stored slot's stack count round-trips
        // (`EquipmentLoadout.cs:31-45`, `Item.cs:42102-42120`).
        assert_eq!(s.loadouts[2].dye[1].count, 7, "the stored dye stack survives");
        assert!(s.loadouts[2].hide[4]);
        assert!(s.loadouts[2].is_shared(0));
        assert_eq!(s.loadouts[0], crate::loadout::EquipmentLoadout::default());
        assert_eq!(s.loadouts[1], crate::loadout::EquipmentLoadout::default());
        // A legacy 71-token set line (kinds/hide/share/prefixes, no counts)
        // still loads with count 1.
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        let legacy = text
            .lines()
            .map(|l| {
                let toks: Vec<&str> = l.split_whitespace().collect();
                if toks.len() == 101 {
                    toks[..71].join(" ")
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(player_path(&path), format!("{legacy}\n")).unwrap();
        let old = load(&path).expect("the 71-token set line loads");
        assert_eq!(old.loadouts[2].dye[1].kind, 1007);
        assert_eq!(old.loadouts[2].dye[1].count, 1, "a 71-token line carries no count");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g55 fold — a v6 sidecar (no loadout block) loads on loadout 0
    /// with three empty sets and no live shares — the v7 read is gated.
    #[test]
    fn w4_g55_a_v6_sidecar_loads_empty_loadouts() {
        let dir = crate::test_world_helpers::test_scratch("persist-v6-loadout");
        let path = dir.join("tr-persist-v6-loadout.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n0 \n1007 0 0 0 0 0 0 0 0 0 \n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v6 sidecar");
        assert_eq!(s.current_loadout_index, 0);
        assert_eq!(s.equip_share_flags, 0);
        assert_eq!(s.loadouts, [crate::loadout::EquipmentLoadout::default(); 3]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The fold witness: g55's LOADOUT-ONLY v7 (`cde865fc`'s writer — the
    /// index line + 3 set lines directly after dye, no flag/pair lines)
    /// still loads: the index line is recognised by its set lines, NOT
    /// misparsed as the life pair; the maxima keep None, flags false.
    #[test]
    fn g55s_loadout_only_v7_still_loads() {
        let dir = crate::test_world_helpers::test_scratch("persist-v7-g55");
        let path = dir.join("tr-persist-v7-g55.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n2 4\n"); // g55's index/share line
        for _ in 0..3 {
            for _ in 0..41 {
                line.push_str("0 ");
            }
            line.push('\n');
        }
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("g55's v7 sidecar");
        assert_eq!(s.current_loadout_index, 2, "the index rides, NOT the life pair");
        assert_eq!(s.equip_share_flags, 4);
        assert_eq!(s.life_max, None, "no maxima in g55's writer");
        assert_eq!(s.mana_max, None);
        assert!(!s.used_aegis_fruit);
        assert!(!s.ate_artisan_bread);
        assert_eq!(s.loadouts, [crate::loadout::EquipmentLoadout::default(); 3]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The fold witness: the index read clamps to 0..2 (`Utils.Clamp`,
    /// `Player.cs:56447`'s .plr read) — a corrupt index 9 loads 2.
    #[test]
    fn the_loadout_index_clamps_on_read() {
        let dir = crate::test_world_helpers::test_scratch("persist-loadout-clamp");
        let path = dir.join("tr-persist-loadout-clamp.trwld");
        let mut line = String::from("7\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n9 0\n");
        for _ in 0..3 {
            for _ in 0..41 {
                line.push_str("0 ");
            }
            line.push('\n');
        }
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v7 sidecar");
        assert_eq!(s.current_loadout_index, 2, "the index clamps to 2");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The same gate one version down: a v4 sidecar (armor, no kills, no dye).
    #[test]
    fn version_4_loads_with_empty_dye() {
        let dir = crate::test_world_helpers::test_scratch("persist-v4");
        let path = dir.join("tr-persist-v4.trwld");
        let mut line = String::from("4\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n91 82 78\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v4 sidecar");
        assert_eq!(s.armor, [91, 82, 78]);
        assert_eq!(s.dye, [0; 10]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    // (c12891: the `w4_g55_the_loadout_block_round_trips_union_b` duplicate
    // was removed; the original test above owns the loadout round trip.)


    #[test]
    fn migrates_version_2_kinds_to_item_ids() {
        let dir = crate::test_world_helpers::test_scratch("persist-v2");
        let path = dir.join("tr-persist-v2.trwld");
        // Version 2: tile kinds and the wall/weapon/coin ranges. (The fixture
        // previously glued the version and position into one line — "210 20
        // 100" — so the version match failed and the test could never load.)
        let mut line = String::from("2\n10 20 100\n");
        for kind in [0u16, 1, 10_002, 20_001, 30_002] {
            line.push_str(&format!("{kind} 5 "));
        }
        line.push_str(
            "
0
",
        );
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("v2 sidecar");
        assert_eq!(s.inventory[0], (2, 5));
        assert_eq!(s.inventory[1], (3, 5));
        assert_eq!(s.inventory[2], (30, 5));
        assert_eq!(s.inventory[3], (42, 5));
        assert_eq!(s.inventory[4], (73, 5));
        assert_eq!(s.armor, [0, 0, 0]);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// Task 9: the `.map` sidecar shares the world's stem, one directory up from
    /// the player sidecar.
    #[test]
    fn map_path_sits_next_to_the_world() {
        assert_eq!(map_path(Path::new("a/b.trwld")), PathBuf::from("a/b.map"));
    }

    /// W4-g56 — the void-vault favorites sidecar round-trips: the 40 bank4
    /// favourited bools write to `<world>.trvault` and read back; a fresh world
    /// (no sidecar) loads `None` (the all-false default). The `.plr` bank4 rows
    /// are f44's lane — this is the interim carrier (ANALYSIS contract).
    #[test]
    fn w4_g56_the_vault_favorites_sidecar_round_trips() {
        let dir = crate::test_world_helpers::test_scratch("persist-vault-fav");
        let path = dir.join("tr-vault-fav.trwld");
        assert_eq!(vault_favorites_path(&path), dir.join("tr-vault-fav.trvault"));
        // No sidecar yet: the load answers None (fresh default).
        assert!(load_vault_favorites(&path).is_none());
        let mut favs = [false; crate::bank::BANK_SLOTS];
        favs[0] = true;
        favs[7] = true;
        favs[39] = true;
        save_vault_favorites(&path, &favs).unwrap();
        let back = load_vault_favorites(&path).expect("the sidecar reads");
        assert_eq!(back, favs, "the 40 bools round-trip");
        // An all-false vault writes a readable all-0 line.
        save_vault_favorites(&path, &[false; crate::bank::BANK_SLOTS]).unwrap();
        assert_eq!(
            load_vault_favorites(&path).unwrap(),
            [false; crate::bank::BANK_SLOTS]
        );
        // c12853: a garbled live mask is damage, not an all-false mask: the
        // previous generation `.trvault.bak` (the favs save above) is
        // recovered; with no `.bak` the load answers `None`.
        std::fs::write(vault_favorites_path(&path), "10").unwrap();
        assert_eq!(
            load_vault_favorites(&path),
            Some(favs),
            "a garbled live mask recovers the .bak generation"
        );
        std::fs::remove_file(vault_favorites_path(&path).with_extension("trvault.bak")).unwrap();
        assert!(
            load_vault_favorites(&path).is_none(),
            "a short line with no .bak is damage, not an all-false mask"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a15-persist02-11: a garbled header fails the load instead of inventing
    /// a `(0, 0, 0)` spawn (`Player.cs:55795-55845`: the C# aborts on a
    /// malformed read and never fabricates a position).
    #[test]
    fn a_garbled_header_fails_the_load() {
        let dir = crate::test_world_helpers::test_scratch("persist-bad-header");
        let path = dir.join("tr-persist-bad-header.trwld");
        std::fs::write(player_path(&path), "11\nnot a position\n").unwrap();
        assert!(
            load(&path).is_none(),
            "a garbled header is not a (0,0,0) spawn"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a15-persist02-12: a trailing legacy `dh` sentinel must not hide the
    /// v11 biome-torch pair — the reader anchors the pair structurally (the
    /// last all-0/1 two-token line), not as the literal last line.
    #[test]
    fn a_trailing_dh_line_does_not_hide_the_v11_torch_pair() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.unlocked_biome_torches = true;
        p.set_using_biome_torches(true);
        let dir = crate::test_world_helpers::test_scratch("persist-torch-dh-tail");
        let path = dir.join("tr-persist-torch-dh-tail.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        let mut legacy = std::fs::read_to_string(player_path(&path)).unwrap();
        legacy.push_str("dh 1 1\n");
        std::fs::write(player_path(&path), legacy).unwrap();
        let s = load(&path).expect("the dh-tailed v11 sidecar");
        assert!(s.unlocked_biome_torches, "the torch unlock survives the tail");
        assert!(s.using_biome_torches, "the toggle survives the tail");
        assert!(s.extra_accessory, "the legacy dh sentinel still reads");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a15-persist01-3: a stored loadout slot keeps its prefix through the
    /// sidecar — `EquipmentLoadout.Serialize` writes `type/stack/prefix/
    /// favorited` per slot (`EquipmentLoadout.cs:31-45`,
    /// `Item.cs:42102-42111`); the pre-fix line carried kinds only, so a
    /// reforged accessory in a stored set returned to base quality.
    #[test]
    fn a15_persist01_3_the_stored_loadout_keeps_its_prefix() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        // Armor slots 3.. are the accessory/vanity slots — the loadout family
        // that actually rolls prefixes. Pick any registered accessory kind
        // plus one of its legal prefixes.
        let kind = (1u16..5000)
            .find(|&k| {
                crate::prefix::rollable_prefixes(k)
                    == Some(crate::prefix::PREFIXES_FOR_ACCESSORIES)
            })
            .expect("a prefixable accessory kind");
        let prefix = crate::prefix::PREFIXES_FOR_ACCESSORIES[3];
        p.loadouts[1].armor[3] = loadout_item_with_prefix(kind, prefix);
        // A prefix the kind cannot roll resets on read (FixAgainstExploit).
        let bad = loadout_item_with_prefix(kind, u16::MAX);
        assert_eq!(bad.prefix, 0, "an unrollable prefix resets to 0");
        let dir = crate::test_world_helpers::test_scratch("persist-loadout-prefix");
        let path = dir.join("tr-persist-loadout-prefix.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("v11 sidecar");
        assert_eq!(s.loadouts[1].armor[3].kind, kind);
        assert_eq!(s.loadouts[1].armor[3].prefix, prefix);
        // A pre-fix 41-token set line still loads (every prefix 0).
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        let mut legacy = text
            .lines()
            .map(|l| {
                let toks: Vec<&str> = l.split_whitespace().collect();
                if toks.len() == 71 || toks.len() == 101 {
                    toks[..41].join(" ")
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        legacy.push('\n');
        std::fs::write(player_path(&path), legacy).unwrap();
        let old = load(&path).expect("the 41-token set line loads");
        assert_eq!(old.loadouts[1].armor[3].kind, kind);
        assert_eq!(
            old.loadouts[1].armor[3].prefix, 0,
            "a 41-token line carries no prefix"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a15-persist02-3: line 1 carries the `TRPLAYER` magic, so a random text
    /// file that happens to start with a number is no longer read as a player
    /// sidecar. The bare legacy version stays a fallback (the pre-fix files).
    #[test]
    fn a15_persist02_3_the_header_carries_the_magic() {
        let world = World::new("t".into(), 32, 32);
        let p = Player::spawn(&world);
        let dir = crate::test_world_helpers::test_scratch("persist-magic");
        let path = dir.join("tr-persist-magic.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(text.starts_with("TRPLAYER 14\n"), "the magic rides line 1");
        // A magic line naming an unsupported version fails the load.
        std::fs::write(player_path(&path), "TRPLAYER 99\n1.0 2.0 100\n").unwrap();
        assert!(load(&path).is_none(), "an unknown version is rejected");
        // a15-persist02-2: the writer must not truncate that newer file — it
        // refuses instead. Port-side safeguard (docs/ANALYSIS.md), not C#
        // save logic: C# reads the release on load and returns
        // `StatusID.LaterVersion` (`Player.cs:55803-55818`) but its writer
        // overwrites after copying to `.bak` (`Player.cs:55453-55461`).
        let newer = "TRPLAYER 99\n1.0 2.0 100\n".to_string();
        let refused = save(&path, &p, [(0, 0); 50], 0, [0, 0, 0], &[0; 10], &[], 0);
        assert!(refused.is_err(), "a newer sidecar is not overwritten");
        assert_eq!(
            std::fs::read_to_string(player_path(&path)).unwrap(),
            newer,
            "the newer file survives the refused save",
        );
        // The bare legacy version still loads (the marked fallback).
        let mut legacy = String::from("11\n1.0 2.0 100\n");
        for _ in 0..50 {
            legacy.push_str("0 0 ");
        }
        legacy.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            legacy.push_str("0 ");
        }
        legacy.push_str("\n0 0 0 0 0 0\n100 100\n20 20\n0\n0 0\n");
        for _ in 0..3 {
            for _ in 0..41 {
                legacy.push_str("0 ");
            }
            legacy.push('\n');
        }
        legacy.push_str("0 0\n");
        std::fs::write(player_path(&path), legacy).unwrap();
        assert_eq!(load(&path).expect("the legacy bare version").x, 1.0);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1226 (a13-223): a malformed kill pair rejects the sidecar — the C#
    /// `NPCKillsTracker.Load` reads `count` then `string key` + `int value`
    /// pairs positionally with no per-pair recovery (`NPCKillsTracker.cs:
    /// 73-81`), so a bad token throws and the whole player load fails
    /// (`Player.cs:55830-55845`, `StatusID.UnknownError`).
    #[test]
    fn c1226_a_malformed_kill_pair_rejects_the_sidecar() {
        let dir = crate::test_world_helpers::test_scratch("persist-kills-tail");
        let path = dir.join("tr-persist-kills-tail.trwld");
        let mut line = String::from("6\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // Two pairs: the first has a non-numeric value (`oops`), the second
        // is well-formed.
        line.push_str("\n0\n89 80 76\n2 BlueSlime oops Pinky 4 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push('\n');
        std::fs::write(player_path(&path), line).unwrap();
        assert!(
            load(&path).is_none(),
            "the malformed kill pair fails the whole load, the tail is not kept"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1228/c12904 (a13-222): a v8-v11 sidecar WITHOUT the unlock line is
    /// rejected — the C# reads the six flags positionally
    /// (`Player.cs:55979-55984`) and a missing field fails the whole load
    /// (`:55830-55845`), so the reader requires the unlock line for v8+ and
    /// never consumes the `405 405` life pair as "all flags false".
    #[test]
    fn c1228_a_v11_sidecar_without_the_unlock_line_is_rejected() {
        let dir = crate::test_world_helpers::test_scratch("persist-v11-no-unlock");
        let path = dir.join("tr-persist-v11-no-unlock.trwld");
        let mut line = String::from("11\n1.0 2.0 405\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        // No unlock line: life pair, mana pair, bread, index pair, torch pair.
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        line.push_str("\n405 405\n40 80\n0\n0 0\n0 0\n");
        std::fs::write(player_path(&path), line).unwrap();
        assert!(
            load(&path).is_none(),
            "a v8-v11 sidecar missing the positional unlock line fails the load"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c12878: a truncated v11/v12 sidecar with no set lines keeps its
    /// `… bread | index/share pair | torch pair` tail: the first two-token
    /// line after the bread flag is the loadout index/share pair
    /// (`Player.cs:56444-56451`), never a stray maxima pair for the missing
    /// mana slot.
    #[test]
    fn c12878_a_truncated_v11_index_pair_never_binds_as_maxima() {
        let dir = crate::test_world_helpers::test_scratch("persist-v11-truncated");
        let path = dir.join("tr-persist-v11-truncated.trwld");
        let mut line = String::from("11\n1.0 2.0 405\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n0 0 0\n0 \n");
        for _ in 0..10 {
            line.push_str("0 ");
        }
        // Unlock line, no set lines: life pair, bread, index/share pair.
        line.push_str("\n0 0 0 0 0 0\n405 405\n0\n1 32\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the truncated v11 sidecar still loads");
        assert_eq!(s.life_max, Some((405, 405)));
        assert_eq!(
            s.mana_max, None,
            "the index/share pair is not a mana maximum"
        );
        assert_eq!(s.current_loadout_index, 1);
        assert_eq!(s.equip_share_flags, 32);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1222 (a13-214): the C# `Player.Serialize` writes `type, prefix,
    /// favorited` for all 20 armor rows then all 10 dye rows
    /// (`Player.cs:55535-55546`); version 12 writes the same triples on the
    /// armor/dye sidecar lines, with the live snapshot's prefixes and the
    /// share word's favorited bits.
    #[test]
    fn c1222_armor_and_dye_lines_persist_type_prefix_favorited() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        let acc = (1u16..5000)
            .find(|&k| {
                crate::prefix::rollable_prefixes(k) == Some(crate::prefix::PREFIXES_FOR_ACCESSORIES)
            })
            .expect("a prefixable accessory kind");
        let prefix = crate::prefix::PREFIXES_FOR_ACCESSORIES[3];
        // The live items (`world_sim/player.rs` copies `App.equip.armor` /
        // `dye` into these snapshots each tick): slot 3 is a reforged
        // accessory, slot 11 a social-row copy of the same kind.
        p.armor_items[3] = crate::item::ItemSlot {
            kind: acc,
            name: crate::registry::name(acc),
            count: 1,
            prefix,
        };
        p.armor_items[11] = p.armor_items[3];
        p.dye_items[0] = crate::item::ItemSlot {
            kind: 1007,
            name: crate::registry::name(1007),
            count: 1,
            prefix: 0,
        };
        let dir = crate::test_world_helpers::test_scratch("persist-c1222-slots");
        let path = dir.join("tr-persist-c1222-slots.trwld");
        let mut dye = [0u16; 10];
        dye[0] = 1007;
        // The live share word (`Item.favorited`): armor slot 0, armor slot 3,
        // dye slot 0 (bit ARMOR + 0).
        let share = (1u32 << 0) | (1u32 << 3) | (1u32 << crate::inv::ARMOR);
        save(&path, &p, [(0, 0); 50], 0, [89, 80, 76], &dye, &[], share).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "TRPLAYER 14", "the v14 header");
        assert_eq!(
            lines[4].split_whitespace().count(),
            crate::inv::ARMOR * 3,
            "20 armor `type prefix favorited` triples"
        );
        assert_eq!(
            lines[6].split_whitespace().count(),
            crate::inv::DYE * 3,
            "10 dye `type prefix favorited` triples"
        );
        let s = load(&path).expect("v12 sidecar");
        assert_eq!(s.armor, [89, 80, 76], "the legacy 3-kind mirror stays");
        assert_eq!(
            s.armor_slots[0],
            EquipSlotSave { kind: 89, prefix: 0, favorited: true }
        );
        assert_eq!(
            s.armor_slots[3],
            EquipSlotSave { kind: acc, prefix, favorited: true },
            "the accessory kind, prefix and favorited round-trip"
        );
        assert_eq!(
            s.armor_slots[11],
            EquipSlotSave { kind: acc, prefix, favorited: false },
            "the social row keeps its kind and prefix"
        );
        assert_eq!(
            s.dye_slots[0],
            EquipSlotSave { kind: 1007, prefix: 0, favorited: true }
        );
        assert_eq!(s.dye_slots[5], EquipSlotSave::default(), "an empty dye row");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1222 (a13-214) back-read: a v11 kind-only armor line (`3` tokens)
    /// and dye line (`10` tokens) load with prefix 0 and unfavorited into the
    /// v12 rows, and the legacy `armor`/`dye` mirrors keep their kinds.
    #[test]
    fn c1222_v11_kind_only_armor_and_dye_lines_back_read_with_zero_prefix() {
        let dir = crate::test_world_helpers::test_scratch("persist-c1222-v11");
        let path = dir.join("tr-persist-c1222-v11.trwld");
        let mut line = String::from("11\n1.0 2.0 100\n");
        for _ in 0..50 {
            line.push_str("0 0 ");
        }
        line.push_str("\n0\n89 80 76\n1 BlueSlime 7 \n1007 0 0 0 0 0 0 0 0 0 \n");
        line.push_str("0 0 0 0 0 0\n100 100\n20 20\n0\n0 0\n");
        for _ in 0..3 {
            for _ in 0..41 {
                line.push_str("0 ");
            }
            line.push('\n');
        }
        line.push_str("dh 0 0\n0 0\n");
        std::fs::write(player_path(&path), line).unwrap();
        let s = load(&path).expect("the v11 kind-only sidecar loads");
        assert_eq!(s.armor, [89, 80, 76]);
        assert_eq!(s.dye[0], 1007);
        assert_eq!(
            s.armor_slots[0],
            EquipSlotSave { kind: 89, prefix: 0, favorited: false }
        );
        assert_eq!(
            s.armor_slots[2],
            EquipSlotSave { kind: 76, prefix: 0, favorited: false }
        );
        assert_eq!(
            s.armor_slots[3],
            EquipSlotSave::default(),
            "v11 carried no accessory rows"
        );
        assert_eq!(
            s.dye_slots[0],
            EquipSlotSave { kind: 1007, prefix: 0, favorited: false }
        );
        assert_eq!(s.dye_slots[1], EquipSlotSave::default());
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1223 (a13-213) / c12857: the newer-version guard reads only line 1
    /// (bounded) and refuses only a RECOGNISED version above `SIDECAR_VERSION`
    /// — a deliberate port-side fail-closed safeguard (docs/ANALYSIS.md): the
    /// C# save path has no version/header probe (`Player.cs:55453-55461`
    /// copies to `.bak` and overwrites); only its load path reads the fixed
    /// release and returns `LaterVersion` (`Player.cs:55803-55818`) without
    /// truncating. A damaged/foreign header is corrupt and gets overwritten
    /// after the `.bak` copy.
    #[test]
    fn c1223_the_newer_version_guard_is_bounded_and_fails_closed() {
        let world = World::new("t".into(), 32, 32);
        let p = Player::spawn(&world);
        let dir = crate::test_world_helpers::test_scratch("persist-c1223-guard");
        let path = dir.join("tr-persist-c1223-guard.trwld");
        let side = player_path(&path);
        // A valid newer header followed by a payload far larger than the
        // header cap: the guard still refuses from line 1 alone.
        let mut huge = String::from("TRPLAYER 99\n");
        huge.push_str(&"x".repeat(1 << 20));
        std::fs::write(&side, &huge).unwrap();
        assert!(save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).is_err());
        assert_eq!(std::fs::read_to_string(&side).unwrap(), huge);
        // c12857: a non-UTF-8 / foreign / damaged header is CORRUPT, not a
        // later version — the save proceeds like the C# writer
        // (`Player.cs:55453-55458` copies the old file to `.bak` and
        // rewrites), keeping the old bytes in `.trplayer.bak`.
        let bad = b"TRPLAYER \xff\xfe\n".to_vec();
        std::fs::write(&side, &bad).unwrap();
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        assert!(
            std::fs::read_to_string(&side).unwrap().starts_with("TRPLAYER 14\n"),
            "a non-UTF-8 sidecar does not block saving"
        );
        assert_eq!(
            std::fs::read(side.with_extension("trplayer.bak")).unwrap(),
            bad,
            "the damaged bytes are kept in .bak"
        );
        // A header without the magic/version is corrupt too (overwritten).
        std::fs::write(&side, b"not a sidecar\n").unwrap();
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        assert!(
            std::fs::read_to_string(&side).unwrap().starts_with("TRPLAYER 14\n"),
            "a foreign header does not block saving"
        );
        // An older (v11) header is still overwritten by the v14 writer.
        std::fs::write(&side, "TRPLAYER 11\nstale\n").unwrap();
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        assert!(
            std::fs::read_to_string(&side).unwrap().starts_with("TRPLAYER 14\n"),
            "an older sidecar is replaced by v14"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1225 (a13-221): `f32::from_str` accepts `NaN`/`inf`; the C# read
    /// throws on malformed data to a fresh Player (`Player.cs:55830-55845`),
    /// so a non-finite position fails the whole load instead of passing
    /// `collides_player` (a NaN cast to i32 is 0 and probes tile (0,0)).
    #[test]
    fn c1225_a_non_finite_position_fails_the_load() {
        let dir = crate::test_world_helpers::test_scratch("persist-c1225-nan");
        let path = dir.join("tr-persist-c1225-nan.trwld");
        for pos in ["NaN 2.0 100", "1.0 inf 100", "-inf 2.0 100", "1e40 2.0 100"] {
            std::fs::write(player_path(&path), format!("TRPLAYER 12\n{pos}\n")).unwrap();
            assert!(
                load(&path).is_none(),
                "a non-finite position is rejected: {pos}"
            );
        }
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c1230 (a13-220): `FixLoadedData_EliminiateDuplicateAccessories` only
    /// walks the seven accessory slots armor[3..10] (`for (int i = 3; i < 10;
    /// i++)` / `for (int j = i + 1; j < 10; j++)`, `Player.cs:56526`/`:56533`,
    /// `EquipmentLoadout.cs:104`) — a social-row (armor[10..20]) copy of an
    /// accessory stays.
    #[test]
    fn c1230_loadout_dedup_stops_at_the_accessory_slots() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.loadouts[0].armor[3] = loadout_item(90);
        p.loadouts[0].armor[5] = loadout_item(90);
        p.loadouts[0].armor[11] = loadout_item(90);
        let dir = crate::test_world_helpers::test_scratch("persist-c1230-dedup");
        let path = dir.join("tr-persist-c1230-dedup.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("v12 sidecar");
        assert_eq!(s.loadouts[0].armor[3].kind, 90, "the first accessory stays");
        assert_eq!(
            s.loadouts[0].armor[5].kind, 0,
            "the duplicate accessory is aired"
        );
        assert_eq!(
            s.loadouts[0].armor[11].kind, 90,
            "the social-row copy is NOT deduplicated"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c12873/c12874/c12875/c12876: the v12 ACTIVE armor parser runs
    /// `FixLoadedData_EliminiateDuplicateAccessories(armor)` (`Player.cs:56517`,
    /// `:56524-56542`) just like the stored loadout sets — a duplicate
    /// accessory in rows 3..10 turns to air, the social row 11 stays.
    #[test]
    fn c12873_active_armor_slots_dedupe_accessories() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        let acc = (1u16..5000)
            .find(|&k| {
                crate::prefix::rollable_prefixes(k) == Some(crate::prefix::PREFIXES_FOR_ACCESSORIES)
            })
            .expect("a prefixable accessory kind");
        p.armor_items[3] = crate::item::ItemSlot {
            kind: acc,
            name: crate::registry::name(acc),
            count: 1,
            prefix: 1,
        };
        p.armor_items[5] = p.armor_items[3];
        p.armor_items[11] = p.armor_items[3];
        let dir = crate::test_world_helpers::test_scratch("persist-c12873-dedup");
        let path = dir.join("tr-persist-c12873-dedup.trwld");
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        let s = load(&path).expect("v13 sidecar");
        assert_eq!(s.armor_slots[3].kind, acc, "the first accessory stays");
        assert_eq!(
            s.armor_slots[5],
            EquipSlotSave::default(),
            "the duplicate active accessory is aired"
        );
        assert_eq!(
            s.armor_slots[11].kind, acc,
            "the social-row copy is NOT deduplicated"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c12861/c12863-c12868 (`Player.cs:56598-56604`): a corrupt/truncated
    /// live `.trplayer` promotes the previous `.trplayer.bak` generation
    /// (the writer rotates it, c1224) instead of loading empty defaults; a
    /// recognised newer version is `StatusID.LaterVersion` and keeps its
    /// file (no `.bak` promotion).
    #[test]
    fn c12868_a_corrupt_live_sidecar_promotes_the_bak_generation() {
        let world = World::new("t".into(), 32, 32);
        let mut p = Player::spawn(&world);
        p.x = 42.0;
        let dir = crate::test_world_helpers::test_scratch("persist-bak-promote");
        let path = dir.join("tr-persist-bak-promote.trwld");
        let live = player_path(&path);
        let bak = live.with_extension("trplayer.bak");
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        p.x = 99.0;
        save(&path, &p, [(0, 0); 50], 0, [0; 3], &[0; 10], &[], 0).unwrap();
        assert!(bak.exists(), "the previous generation is kept as .bak");
        // Truncated live file (header only): the .bak (x = 42.0) is promoted.
        std::fs::write(&live, "TRPLAYER 12\n").unwrap();
        assert_eq!(load(&path).expect("the .bak generation is recovered").x, 42.0);
        assert!(
            live.exists(),
            "the .bak is promoted onto the live path (`FileUtilities.Move`)"
        );
        assert_eq!(load(&path).expect("promoted live sidecar").x, 42.0);
        // A newer version is not damaged — no .bak promotion over it.
        std::fs::write(&live, "TRPLAYER 99\n1.0 2.0 100\n").unwrap();
        assert!(load(&path).is_none(), "a newer version is not replaced");
        assert_eq!(
            std::fs::read_to_string(&live).unwrap(),
            "TRPLAYER 99\n1.0 2.0 100\n",
            "the newer file survives"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0182 / A09-0183 (`MapHelper.cs:3059-3064`): the character folder
    /// `<Players>/<Name>/` used to be created only by the map save (skipped
    /// when `MapEnabled` is off), so `.trplayer`/`.trvault` writes failed with
    /// `NotFound`. Both writers now create their parent folder.
    #[test]
    fn a09_0182_sidecar_writers_create_the_character_folder() {
        let world = World::new("t".into(), 32, 32);
        let p = Player::spawn(&world);
        let dir = crate::test_world_helpers::test_scratch("persist-a09-0182");
        let plr = dir.join("Players").join("Alice.plr");
        let folder = dir.join("Players").join("Alice");
        assert!(!folder.exists(), "the character folder does not exist yet");
        let world_path = dir.join("Worlds").join("W.trwld");
        save_for_player(
            &world_path,
            &plr,
            &p,
            [(0, 0); 50],
            0,
            [0; 3],
            &[0; 10],
            &[],
            0,
        )
        .expect("the .trplayer write creates the character folder");
        assert!(player_path_for_player(&world_path, &plr).exists());
        assert!(load_for_player(&world_path, &plr).is_some());
        let mut favs = [false; crate::bank::BANK_SLOTS];
        favs[0] = true;
        favs[crate::bank::BANK_SLOTS - 1] = true;
        save_vault_favorites_for_player(&world_path, &plr, &favs)
            .expect("the .trvault write creates the character folder");
        assert_eq!(
            load_vault_favorites_for_player(&world_path, &plr),
            Some(favs)
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0184: a crafted `TRPLAYER 12` sidecar padded with 100k leading
    /// blank lines must skip them in one pass (the old `while remove(0)` was
    /// O(n^2): ~5e9 element shifts on this ~100 KiB input). The old code
    /// takes minutes; the drain takes milliseconds (the generous 5 s bound
    /// is not flaky on the linear path).
    #[test]
    fn a09_0184_leading_blank_lines_skip_in_one_pass() {
        let dir = crate::test_world_helpers::test_scratch("persist-a09-0184");
        let path = dir.join("tr-persist-a09-0184.trwld");
        let mut s = String::from("TRPLAYER 12\n1.0 2.0 100\n");
        for _ in 0..50 {
            s.push_str("0 0 ");
        }
        s.push_str("\n0\n");
        for _ in 0..20 {
            s.push_str("0 0 0 ");
        }
        s.push_str("\n0\n");
        for _ in 0..10 {
            s.push_str("0 0 0 ");
        }
        s.push('\n');
        for _ in 0..100_000 {
            s.push('\n');
        }
        s.push_str("0 0 0 0 0 0\n");
        s.push_str("405 405\n");
        s.push_str("200 200\n");
        s.push_str("0\n0 0\n");
        for _ in 0..3 {
            for _ in 0..40 {
                s.push_str("0 ");
            }
            s.push_str("0\n");
        }
        s.push_str("0 0\ndh 0 0 1\n");
        assert!(s.len() < (1 << 20), "under the 1 MiB sidecar read cap");
        std::fs::write(player_path(&path), &s).unwrap();
        let started = std::time::Instant::now();
        let saved = load(&path).expect("the blank-padded v12 sidecar loads");
        let elapsed = started.elapsed();
        assert_eq!(
            saved.life_max,
            Some((405, 405)),
            "the unlock line after the blanks is the unlock line"
        );
        assert_eq!(saved.mana_max, Some((200, 200)));
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "leading blank lines must be skipped in one pass, took {elapsed:?}"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0185: a hand-edited `.trplayer` carrying `2_000_000_000` as the
    /// derived effective cap (`statLifeMax2`/`statManaMax2`) must be clamped
    /// to the safety ceiling — C# never reads the effective halves from a
    /// file and legitimately reaches at most 600 life / < 500 mana. Without
    /// the clamp `mana_star_count(2e9)` = 100M HUD sprites.
    #[test]
    fn a09_0185_huge_effective_caps_are_clamped() {
        let dir = crate::test_world_helpers::test_scratch("persist-a09-0185");
        let path = dir.join("tr-persist-a09-0185.trwld");
        let mut s = String::from("TRPLAYER 12\n1.0 2.0 100\n");
        for _ in 0..50 {
            s.push_str("0 0 ");
        }
        s.push_str("\n0\n");
        for _ in 0..20 {
            s.push_str("0 0 0 ");
        }
        s.push_str("\n0\n");
        for _ in 0..10 {
            s.push_str("0 0 0 ");
        }
        s.push_str("\n0 0 0 0 0 0\n");
        s.push_str("500 2000000000\n");
        s.push_str("200 2000000000\n");
        s.push_str("0\n0 0\n");
        for _ in 0..3 {
            for _ in 0..40 {
                s.push_str("0 ");
            }
            s.push_str("0\n");
        }
        s.push_str("0 0\ndh 0 0 1\n");
        std::fs::write(player_path(&path), &s).unwrap();
        let saved = load(&path).expect("the v12 sidecar loads");
        assert_eq!(saved.life_max, Some((500, MAX_SIDECAR_EFFECTIVE_CAP)));
        assert_eq!(saved.mana_max, Some((200, MAX_SIDECAR_EFFECTIVE_CAP)));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0377 (`Player.cs:55549-55552`): the v14 inventory line carries the
    /// C# `type stack prefix favorited` quads — a reforged prefix and a
    /// favorite bit survive the write/read round trip, an unrollable prefix
    /// resets to 0, and a v13 `type stack` line back-reads prefix 0 /
    /// unfavorited.
    #[test]
    fn a09_0377_inventory_line_carries_prefix_and_favorited_bits() {
        let world = World::new("t".into(), 32, 32);
        let p = Player::spawn(&world);
        let dir = crate::test_world_helpers::test_scratch("persist-a09-0377");
        let path = dir.join("tr-persist-a09-0377.trwld");
        let (kind, prefix) = {
            let kind = (1u16..5000)
                .find(|&k| {
                    crate::prefix::rollable_prefixes(k)
                        == Some(crate::prefix::PREFIXES_FOR_ACCESSORIES)
                })
                .expect("a prefixable accessory kind");
            (kind, crate::prefix::PREFIXES_FOR_ACCESSORIES[3])
        };
        let mut slots = [InvSlotSave::default(); 50];
        slots[0] = InvSlotSave {
            kind,
            count: 1,
            prefix,
            favorited: true,
        };
        slots[1] = InvSlotSave {
            kind: 2,
            count: 7,
            prefix: 0,
            favorited: false,
        };
        // An unrollable prefix is reset on read (`Item.FixAgainstExploit`,
        // `Item.cs:41688-41695`).
        slots[2] = InvSlotSave {
            kind,
            count: 3,
            prefix: u16::MAX,
            favorited: false,
        };
        save_with_inventory(&path, &p, &slots, 0, [0; 3], &[0; 10], &[], 0).unwrap();
        let text = std::fs::read_to_string(player_path(&path)).unwrap();
        assert!(text.starts_with("TRPLAYER 14\n"), "the v14 header");
        let s = load(&path).expect("v14 sidecar");
        assert_eq!(
            s.inventory_slots[0], slots[0],
            "prefix + favorited round-trip"
        );
        assert_eq!(s.inventory[0], (kind, 1), "the (kind, count) view still loads");
        assert_eq!(
            s.inventory_slots[1], slots[1],
            "an unfavorited row with no prefix"
        );
        assert_eq!(
            s.inventory_slots[2].prefix, 0,
            "an unrollable prefix resets to 0"
        );
        assert_eq!(s.inventory_slots[2].count, 3);
        assert_eq!(s.inventory_slots[49], InvSlotSave::default(), "empty tail");

        // v13 back-read: the legacy `type stack` inventory line loads prefix 0 /
        // unfavorited (the rest of the layout is identical to v12/v13).
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        lines[0] = "TRPLAYER 13".to_string();
        lines[2] = format!("2 12 {} ", "0 0 ".repeat(49));
        let old_path = dir.join("tr-persist-a09-0377-old.trwld");
        std::fs::write(player_path(&old_path), lines.join("\n") + "\n").unwrap();
        let old = load(&old_path).expect("a v13 sidecar back-reads");
        assert_eq!(old.inventory[0], (2, 12));
        assert_eq!(
            old.inventory_slots[0],
            InvSlotSave {
                kind: 2,
                count: 12,
                prefix: 0,
                favorited: false,
            },
            "v13 rows have no prefix/favorited"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }
}
