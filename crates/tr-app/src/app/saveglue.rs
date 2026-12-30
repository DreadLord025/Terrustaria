//! The App's save glue — the world/player autosave, the explored-map write
//! and its load-side twin. (A6: extracted from `main.rs`.)

use crate::app::{App, is_native_trwld};
use crate::chest;
use crate::map;
use crate::persist;
use tr_core::save::{self, BannerKill, ChestItem, ChestRecord};
use tr_core::wld::sections::SectionData;

/// `Main.WorldRollingBackupsCountToKeep`'s shipped default — the vanilla
/// settings file's `WorldRollbacksToKeep` (`Main.cs:1206`); the live value
/// rides `Settings::world_rollbacks_to_keep` and is passed into
/// [`finish_world_write`] by `App::save_world`.
const WORLD_ROLLING_BACKUPS_TO_KEEP: usize = 2;

/// `WorldFile.ValidateWorld`'s port analogue (`WorldFile.cs:962`; the
/// validator itself is `:3041`): the written bytes re-read through the full
/// parser — the port's loaders are the validators (`save::parse` for
/// `.trwld`, `wld::parse` for `.wld`).
fn validate_world_bytes(path: &std::path::Path, is_valid: impl Fn(&[u8]) -> bool) -> bool {
    std::fs::read(path)
        .map(|bytes| is_valid(&bytes))
        .unwrap_or(false)
}

/// `InternalSaveWorld`'s post-write walk (`WorldFile.cs:951-979`): the bytes
/// read back through the parser decide the outcome — a valid write rotates
/// the captured previous world into the `.bak` chain (`DoRollingBackups`,
/// `:964-969`), a failed one restores the pre-save bytes into the world path
/// (`text = Main.worldPathName` + `FileUtilities.WriteAllBytes(text, array2)`,
/// `:971-979`). Both format branches share this step so a corrupt/truncated
/// write can never silently replace a good file (L6-1).
///
/// Returns whether the written bytes validated.
pub(crate) fn finish_world_write(
    path: &std::path::Path,
    keep: usize,
    old_world: Option<&[u8]>,
    is_valid: impl Fn(&[u8]) -> bool,
) -> bool {
    if validate_world_bytes(path, is_valid) {
        if let Err(e) = rolling_backups(path, keep, old_world) {
            // `FileUtilities.Move`/`WriteAllBytes` throw out of
            // `InternalSaveWorld` (`WorldFile.cs:978`, `:1017`): a failed
            // backup chain surfaces as a save failure, never silently.
            log::warn!("rolling backup failed: {e}");
            return false;
        }
        log::info!("saved {}", path.display());
        true
    } else {
        // `:971-979`: only a captured previous file can be restored; a
        // first-ever save has no source (the C# `array2 != null` gate).
        if let Some(bytes) = old_world {
            if let Err(e) = std::fs::write(path, bytes) {
                log::warn!("save rollback failed: {e:#}");
            }
        }
        log::warn!("save failed validation: {}", path.display());
        false
    }
}

/// The `.bak` chain's slot names — the C#'s own numbering: slot 1 is the
/// bare `.bak` (`DoRollingBackups`'s `i == 1` override, `WorldFile.cs:997-1000`)
/// and slots 2..=9 are `.bak2`..`.bak9` (the destinations are
/// `backupWorldWritePath + (num3 + 1)`, `:1014` — the `.bak1` name never
/// occurs in the vanilla rotation).
fn backup_path(path: &std::path::Path, i: usize) -> std::path::PathBuf {
    // a13-save-01-2 — build the suffix on the raw `OsStr` (the
    // `player_file::backup_path` shape): `Path::display()` is lossy for
    // non-UTF-8 bytes / unpaired UTF-16 surrogates, which would re-encode to
    // U+FFFD. The C# concatenates onto the string `Main.worldPathName`
    // (`WorldFile.cs:966/996/1009-1014`), lossless.
    let mut s = path.as_os_str().to_os_string();
    s.push(".bak");
    if i > 1 {
        s.push(i.to_string());
    }
    std::path::PathBuf::from(s)
}

/// The v18 identity block's `LastPlayed` byte offset inside a written
/// `.trwld` (`save.rs`'s writer order): the 115-byte head ends at
/// [.. 115] with [107..115] the stamp, and the tail after the head is the
/// 8-byte dungeon anchor, the packed `variants` block (v18..v23 only), the
/// banner-claimable section (u32 count + 6 bytes per entry), the v20 creative-powers section
/// (u32 count + per record: u16 id, kind byte, 1-byte bool or 4-byte f32) and
/// the v21 Angler section (u32 name count + u32-length strings + 2 bools), the
/// v22 saved/unlocked-seller tail (13 booleans, T21-2) and the v23
/// length-footered world tail (T21-3/T21-4).
#[cfg(test)]
fn last_played_offset(
    len: usize,
    variants: usize,
    claimable: usize,
    creative_bytes: usize,
    angler_bytes: usize,
    v23_bytes: usize,
) -> usize {
    // The v22 tail (`save.rs::V22_FLAGS_LEN`): five `saved*` + eight
    // `unlocked*Spawn` bytes, written after v21.
    const V22_TAIL_BYTES: usize = 5 + 8;
    len - 8
        - variants
        - 4
        - claimable * 6
        - creative_bytes
        - angler_bytes
        - V22_TAIL_BYTES
        - v23_bytes
        - 115
        + 107
}

/// `WorldFile.cs:1267-1268`'s listing-date copy: the v23 fixed header writes
/// `creation_time` then `last_played` BEFORE the tiles (`save.rs::write_world`),
/// so a `.trwld` carries TWO wall-clock `LastPlayed` longs — this header copy
/// and the v18 identity block's (`last_played_offset`). Magic(8) + version(4)
/// + seed(8) + name_len(4) + name + width(4) + height(4) + game_mode(4) +
/// `seeds.sum` u16(2) + the three header bools(3) + `creation_time`(8).
#[cfg(test)]
fn header_last_played_offset(name_len: usize) -> usize {
    49 + name_len
}

/// The v23 world-tail length for `world` (`save.rs::write_flags_v23`): the
/// consolidated fixed fields, the two dynamic lists, the manifest string, the
/// optional seed text (`write_flags_v23` writes a u32 length + UTF-8 bytes
/// when `seed_text_known`) and the u32 total-length footer (fixed 153 bytes
/// when the lists/manifest are empty).
///
/// The fixed part is 153 on the v25 stream the writer emits now:
/// `WorldFile.cs:1344` writes `writer.Write((short)Main.numClouds)` (read
/// back as `reader.ReadInt16()` at `:2171`), so the `numClouds` slot is two
/// bytes, not the four the v24 files kept
/// (`save.rs::V23_MIN_LEN` — "the v25 field widths (the `numClouds` `short`,
/// 153 B) make the floor 153"). The old 155 made the locator land two bytes
/// before the v18 `LastPlayed`.
#[cfg(test)]
fn v23_section_bytes(world: &tr_core::World) -> usize {
    // v28: the five empty side counts (shimmered, towers, town rooms,
    // bestiary sights, bestiary chats - 5 * u32 = 20 B) always ride the v23
    // tail before the seed text. v30 adds the 1-byte `no_spiders_seed`
    // trailer (`save.rs` `write_flags_v23`).
    174 + world.party_celebrants.len() * 4
        + world.extra_spawn_points.len() * 4
        + world.manifest_json.len()
        // a20-002: `write_flags_v23` writes the optional seed text before the
        // length footer (save.rs:1691-1695), so the offset must include it.
        + if world.seed_text_known {
            4 + world.seed_text.len()
        } else {
            0
        }
}

/// The payload bytes of the v28 side block inside the v23 tail (beyond the
/// five empty u32 counts `v23_section_bytes` already accounts for): the
/// shimmered indices, the `SavesAndLoads` towers, the town rooms and the
/// bestiary sight/chat credit-id strings.
#[cfg(test)]
fn v28_side_bytes(app: &App) -> usize {
    let shimmered = app.shimmered_npcs.to_wld_indices().len();
    let towers = app
        .npcs
        .iter()
        .filter(|n| tr_core::wld::sections::npcs::SAVES_AND_LOADS.contains(&n.kind.net_id()))
        .count();
    let rooms = app.town_rooms.to_wld_rooms().len();
    let mut bytes = 4 * shimmered + 10 * towers + 12 * rooms;
    for id in app.bestiary.sight_ids() {
        bytes += 4 + id.len();
    }
    for id in app.bestiary.chat_ids() {
        bytes += 4 + id.len();
    }
    bytes
}

/// The exact v21 Angler section length the `.trwld` writer emits for a world's
/// daily Angler state (`save.rs`'s writer order): the u32 name count, each
/// name's u32 byte length + UTF-8 bytes, then the two SP booleans.
#[cfg(test)]
fn angler_section_bytes(world: &tr_core::World) -> usize {
    4 + world
        .angler_who_finished_today
        .iter()
        .map(|name| 4 + name.len())
        .sum::<usize>()
        + 2
}

/// The exact v20 creative-powers section length the `.trwld` writer emits for
/// the live powers (`crate::creative::persistent_powers`'s records).
#[cfg(test)]
fn creative_power_bytes(powers: &crate::creative::CreativePowers) -> usize {
    use tr_core::wld::sections::creative_powers::WldCreativeValue;
    let records = crate::creative::persistent_powers(powers);
    4 + records
        .records
        .iter()
        .map(|(_, v)| match v {
            WldCreativeValue::Bool(_) => 4,
            WldCreativeValue::F32(_) => 7,
        })
        .sum::<usize>()
}

/// `FileUtilities.Move` (`FileUtilities.cs:75-94`) — the rolling-backup
/// shift's move primitive: delete the destination, `File.Move`, and on an
/// `IOException` fall back to `Copy` + `Delete` (a cross-volume or locked
/// destination). The C# `DoRollingBackups` shifts each `.bakN` slot through
/// this helper (`WorldFile.cs:1017`); the port's bare `std::fs::rename`
/// discarded every error, silently losing the backup chain (a13-save-01-1).
fn move_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    if to.exists() {
        std::fs::remove_file(to)?;
    }
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(from, to)?;
            std::fs::remove_file(from)?;
            Ok(())
        }
    }
}

/// `WorldFile.DoRollingBackups` (`WorldFile.cs:982-1020`) plus its caller's
/// `.bak` write (`InternalSaveWorld:976-979`): `.bak` shifts into `.bak2`,
/// `.bak2` into `.bak3`, ... up to `keep.min(9)` slots (slot 1 is the bare
/// `.bak`; `.bak1` never occurs), then the caller writes the previous world
/// file into the freed `.bak`.
///
/// The C# splits the two halves: `DoRollingBackups` only *rotates* (and
/// returns early when `keep <= 1`, `:984-987`), while the old-world write is
/// `FileUtilities.WriteAllBytes(text, array2)` (`:976-979`), gated only on
/// `text != null && array2 != null` — so with `keep <= 1` the rotation is
/// skipped but the single `.bak` is still (over)written. The port keeps both
/// halves here, so the `.bak` write must sit outside the `keep` guard (a4
/// review P2 #6). Every shift/write error propagates (C#'s
/// `FileUtilities.Move`/`WriteAllBytes` throw), aborting the rotation before
/// the fresh `.bak` overwrites the old one.
fn rolling_backups(
    path: &std::path::Path,
    keep: usize,
    old_world: Option<&[u8]>,
) -> std::io::Result<()> {
    // `InternalSaveWorld` passes `backupWorldWritePath = null` when the world
    // file did not exist (`array2 == null`): `DoRollingBackups` then breaks at
    // its first `File.Exists` probe and moves nothing, and the caller's
    // `array2 != null` gate skips the `.bak` write (`WorldFile.cs:951-955`,
    // `:976-979`, `:994-1004`). L6-1: a first-ever save must not shift the
    // surviving backups of a deleted world — and writes no `.bak`.
    let Some(old_bytes) = old_world else {
        return Ok(());
    };
    let bak = backup_path(path, 0);
    // `:984-987`: `DoRollingBackups` returns before rotating when the count is
    // <= 1, but the caller still writes the previous world into the one `.bak`
    // (`:976-979`).
    if keep <= 1 {
        std::fs::write(&bak, old_bytes)?;
        return Ok(());
    }
    let num = keep.min(9);
    // The chain's first missing slot (`:993-1006`; `i == 1` reads the bare
    // `.bak`).
    let mut num2 = 1;
    for i in 1..num {
        if !backup_path(path, i).exists() {
            break;
        }
        num2 = i + 1;
    }
    // The shift walk (`:1007-1019`): slot `num3` moves into `num3 + 1`, the
    // top slot first (`.bak` is slot 1). A failed move aborts the walk (the
    // C# `FileUtilities.Move` throws out of `DoRollingBackups`), so the old
    // `.bak` is not overwritten below.
    for num3 in (1..num2).rev() {
        let from = backup_path(path, num3);
        let to = backup_path(path, num3 + 1);
        if from.exists() {
            move_file(&from, &to)?;
        }
    }
    // The previous world file becomes the fresh `.bak` (`:976-979`).
    std::fs::write(&bak, old_bytes)?;
    Ok(())
}

/// C0223 (AUDIT-5) — keeps `<path>.plr.bak` out of
/// `read_player_file_with_rng`'s reach while a SAVE reads the old `.plr` as
/// its preserved-row base. That reader owns `Player.GetFileData`'s LOAD-time
/// `.bak` promotion (`Player.cs:56600-56602`); on a save a corrupt `.plr`
/// must not swap the stale backup in as a side effect (`InternalSavePlayerFile`
/// only copies the old file to `.bak`, `:55453-55456`). `Drop` restores the
/// backup before `write_player_file` runs.
struct BackupHold {
    paths: Option<(std::path::PathBuf, std::path::PathBuf)>,
}

impl BackupHold {
    fn take(path: &std::path::Path) -> Self {
        let bak = crate::player_file::backup_path(path);
        if !bak.exists() {
            return Self { paths: None };
        }
        let mut tmp = bak.as_os_str().to_os_string();
        tmp.push(".savehold");
        let tmp = std::path::PathBuf::from(tmp);
        if std::fs::rename(&bak, &tmp).is_ok() {
            Self {
                paths: Some((bak, tmp)),
            }
        } else {
            Self { paths: None }
        }
    }
}

impl Drop for BackupHold {
    fn drop(&mut self) {
        if let Some((bak, tmp)) = self.paths.take() {
            if let Err(e) = std::fs::rename(&tmp, &bak) {
                log::warn!("could not restore {}: {e}", bak.display());
            }
        }
    }
}

impl App {
    /// `WorldGen.saveToonWhilePlaying` (`Main.cs:20028`/:20042, the client
    /// 5-min toon save): achievements + the explored map + the character `.plr`,
    /// no world write.
    pub(crate) fn save_toon(&mut self) {
        self.achievements.save();
        // a13-save-02-1 — `Player.InternalSavePlayer` (`Player.cs:55423-55424`)
        // runs `Main.Achievements.Save()` then `InternalSaveMap(...)` before
        // the `.plr` write; `InternalSaveMap` is `Main.Map.Save()`
        // (`:55760-55771`).
        self.save_map();
        self.save_player_plr();
    }

    /// `WorldGen.SaveWorld` (`WorldFile.cs:873`'s entry) over the loaded file:
    /// the port writes its native `.trwld` (`save::save`, whose v7-v11 side
    /// records carry the chests/banners/bestiary/NPCs/ore-tiers), a retail
    /// `.wld` writes every section the port carries (`wld::save`), and nothing
    /// else is written for either (a `.wld`'s player state has no port format
    /// yet — the `.trplayer` sidecar stays the `.trwld` path's; the explored
    /// `.map` is written for both formats, `Player.cs:55424`; recorded in
    /// `docs/ANALYSIS.md`).
    ///
    /// The autosave tick (`frame.rs`, `Main.cs:20037-20045`'s 600 s) and the
    /// single-player Save & Exit (`save_and_quit`, `WorldGen.cs:6620`) drive
    /// this funnel — the dispatch below is the one place a world save path is
    /// decided. (The window's close request and the other quit routes do not
    /// save the world: a13-save-02-2. A09-0023: a `NetRole::Host` quit still
    /// writes the world, the C# Host & Play server's `SaveOnServerExit`.)
    pub(crate) fn save_world(&mut self) {
        // `WorldFile.cs:935-938`: `InternalSaveWorld` returns before it
        // writes anything when `Main.worldPathName == null` — no world file,
        // no world save. (a13-save-02-2: the quit routes no longer drive this
        // funnel, but a front-end state with no bound world must still never
        // reach the write / `.bak` rotation.)
        if self.world_path.as_os_str().is_empty() {
            return;
        }
        // Screenshot/benchmark runs are read-only: a TR_SHOT or TR_BENCH pass
        // may point TR_WORLD at assets/test/golden.wld, and saving would
        // overwrite the C# fixture (and rotate its .bak copies). Never write
        // in those deterministic modes.
        if crate::env::var_raw("TR_SHOT").is_some() || crate::env::bench_frames().is_some() {
            return;
        }
        // a20-005 — `_SaveWorld` (`WorldFile.cs:892-895`): an empty world name
        // becomes "World" before `InternalSaveWorld` writes the header. The
        // native `.trwld` writer carries a private fallback, but the `.wld`
        // header writes `world.name` verbatim and the C# mutates `Main.worldName`
        // itself.
        if self.world.name.is_empty() {
            self.world.name = "World".into();
        }
        // a13-save-02-6 — `Main.cs:20040-20044`: the 600 s arm is
        // `if (netMode != 2) { WorldGen.saveToonWhilePlaying(); }
        //  WorldGen.saveAndPlay();` — the in-process server half world-saves
        // ONLY, so the achievements / `.map` / `.plr` trio that
        // `saveToonWhilePlaying` carries (`Player.InternalSavePlayer`,
        // `Player.cs:55419-55431`) is skipped inside this funnel for
        // `NetRole::Host`; `frame.rs` runs the local client's 300 s
        // `save_toon()` cadence for the host player instead (c3628). Single-
        // player keeps it, and every quit route writes the trio through its
        // own arm (`save_and_quit`).
        let host = matches!(self.net, crate::app::NetRole::Host(_));
        if !host {
            // a20-001 — `Player.InternalSavePlayer` (`Player.cs:55423-55429`):
            // `Main.Achievements.Save(); InternalSaveMap(playerFile.IsCloudSave);
            // ... InternalSavePlayerFile(playerFile);` — achievements first,
            // then the explored map, then the `.plr`. The map is written for
            // both world formats and before the `.plr` (the old funnel wrote it
            // after the world and the `.plr`).
            self.achievements.save();
            self.save_map();
            // `Player.SavePlayer` (`Player.cs:55396-55417`): the active
            // character's `.plr` — the Journey research pairs ride its
            // creativeTracker block (`Serialize` `:55635`), the per-player
            // powers its SaveToPlayer block (`:55637`). The port's session
            // character is the `session_draft` (the created character's name);
            // a disk-backed card's file is re-saved under its own path. The
            // W4-f44 seam's `PlayerFileWrite` carries the research/powers
            // fields.
            self.save_player_plr();
        }
        // `SetTempToOngoing` (`WorldFile.cs:1056-1082`, called from
        // `InternalSaveWorld` `:929` before the write): the save snapshots the
        // live weather state into the world's file payload — `SetOngoingToTemps`
        // (`:153-180`) restores it on load. The `.trwld` v14 block carries the
        // rain triple (S1-J-7); the `.wld` flags block now carries the same
        // triple (`:1329-1331`) plus the sandstorm quad (`:1386-1389`).
        self.world.raining = self.rain.is_raining();
        self.world.rain_time = self.rain.rain_time();
        self.world.max_raining = self.rain.max_raining();
        self.world.sandstorm_happening = self.sandstorm.happening;
        self.world.sandstorm_time_left = self.sandstorm.time_left;
        self.world.sandstorm_severity = self.sandstorm.severity;
        self.world.sandstorm_intended_severity = self.sandstorm.intended_severity;
        // `WorldGen.SavedOreTiers` (`WorldFile.cs:1332-1334` + `:1405-1408`):
        // the altar smash advances the App's runtime copy (`editing.rs`'s
        // `smash_altar`), so the save snapshots it into the world payload —
        // the `.trwld` v11 section and the `.wld` flags block both read it
        // from `World.ore_tiers` (S1-J-3b).
        self.world.ore_tiers = self.ore_tiers;
        // W4-f45 — `SetTempToOngoing` (`WorldFile.cs:1056-1082`): the event
        // schedulers' live state (`App.world_events`) snapshots into the
        // world's file payload — the cultist delay (`:1063`), the party
        // quad + celebrant list (`:1064-1068`) and the lantern quad
        // (`:1076-1079`). The wind target (`Main.windSpeedTarget`, `:1345`)
        // snapshots from `App.wind`. The celebrant list is format-dependent:
        // the native `.trwld` carries the live `Npc.uid` ids verbatim
        // (world_events.rs), while a `.wld` must carry the C# `Main.npc` slot
        // (`BirthdayParty.CelebratingNPCs` stores `whoAmI`,
        // `BirthdayParty.cs:125`), so the `.wld` arm maps each uid back to its
        // live roster position (c2338).
        self.world.cultist_delay = self.world_events.cultist_delay;
        self.world.party_manual = self.world_events.manual_party;
        self.world.party_genuine = self.world_events.genuine_party;
        self.world.party_cooldown = self.world_events.party_days_on_cooldown;
        self.world.party_celebrants = if is_native_trwld(&self.world_path) {
            self.world_events
                .celebrating_npcs
                .iter()
                .map(|&i| i as i32)
                .collect()
        } else {
            self.world_events
                .celebrating_npcs
                .iter()
                .filter_map(|&uid| {
                    self.npcs
                        .iter()
                        .position(|n| n.uid as usize == uid)
                        .map(|slot| slot as i32)
                })
                .collect()
        };
        self.world.lantern_night_cooldown = self.world_events.lantern_nights_on_cooldown;
        self.world.lantern_night_genuine = self.world_events.genuine_lanterns;
        self.world.lantern_night_manual = self.world_events.manual_lanterns;
        self.world.lantern_night_next_night_is_genuine =
            self.world_events.next_night_is_lantern_night;
        self.world.wind_speed_target = self.wind.speed_target;
        // D5-15 — `SaveWorldFlags:1326-1328` writes the LIVE cloud machine
        // (`Main.cloudBGActive`/`numClouds`), not the last loaded defaults. The
        // live owner is `App.cloud_field`; the `World` fields are the file
        // snapshot the load restores (and `cloud.rs::load_from_world` re-rolls).
        self.world.num_clouds = self.cloud_field.num_clouds;
        self.world.cloud_bg_active = self.cloud_field.cloud_bg_active as i32;
        // W4-f45 Ph4 — `BannerSystem.Save` (`BannerSystem.cs:172-186`): both
        // sparse banner maps densify into the C#'s 293-entry arrays (the
        // banner ids ARE the array indices — `bestiary::npc_to_banner`
        // mirrors `NPCtoBanner`).
        for (banner, kills) in self.banners.pairs() {
            if banner >= 0 && (banner as usize) < self.world.banner_kill_counts.len() {
                self.world.banner_kill_counts[banner as usize] = kills;
            }
        }
        // `BannerSystem.Save`'s claimable half (`:180-185`): the sparse pool
        // densifies into the C#'s 293-entry array the `.wld` flags block
        // writes (L1-10); a claimed-to-zero entry is still a pair, so the
        // dense slot clears with it.
        for (banner, count) in self.banners.claimable_pairs() {
            if banner >= 0 && (banner as usize) < self.world.banner_claimable.len() {
                self.world.banner_claimable[banner as usize] = count;
            }
        }
        // `Main.anglerWhoFinishedToday` (`WorldFile.cs:1346-1350`): the C# writes
        // the whole live list. The port's turn-in path, the net `case 75`
        // handler (`netglue.rs`) and the day rollover all maintain it; the
        // single-player bool stand-in only seeds the list when it is still
        // empty, so a host's list (filled by `case 75`, which never sets the
        // bool) survives verbatim instead of being clobbered by a re-save.
        if self.world.angler_who_finished_today.is_empty()
            && self.world.angler_quest_turned_in
        {
            self.world
                .angler_who_finished_today
                .push(self.player_name.clone());
        }
        // `SaveWorldFlags` (`WorldFile.cs:1268`): the LastPlayed slot is
        // `DateTime.UtcNow.ToBinary()` at save time — the loaded file's value
        // is never the writer's source. Both format branches below read the
        // field, so stamp it once here (the `.trwld` v18 block, the `.wld`
        // flags).
        self.world.last_played = tr_core::clock::utc_now_binary();
        // `InternalSaveWorld`'s `array2` (`WorldFile.cs:951-955`): the previous
        // world file, captured before the write — the `.bak` source and the
        // failed-write restore source (S1-J-4). a20-003: the C#
        // `FileUtilities.ReadAllBytes` throws on an existing-but-unreadable
        // file, aborting the save before `FileUtilities.Write` (`:956`); only a
        // genuinely absent file is a first-ever save.
        let old_world = match std::fs::read(&self.world_path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                log::warn!(
                    "save aborted: could not read previous world {}: {e}",
                    self.world_path.display()
                );
                return;
            }
        };
        // a13-save-01-3 — `Main.WorldRollingBackupsCountToKeep`, the live
        // settings value (`Main.cs:4686`), clamped to the 1..=9 chain the port
        // writes (`DoRollingBackups`'s `.bak`..`.bak9` numbering).
        let keep = self.settings.world_rollbacks_to_keep.clamp(1, 9) as usize;
        if is_native_trwld(&self.world_path) {
            // `SaveChests` (`WorldFile.cs:1632-1702`): the world chests ride the
            // same stream as the world itself — a u32 count, then per chest the
            // anchor, the name and the slots, an unwritten `itemType`/`prefix`
            // pair standing in for an air (`stack == 0`) slot.
            // `SaveChests`'s first pass (`WorldFile.cs:1635-1668`): a chest
            // whose anchor cells are no longer all active container tiles is
            // destroyed *before* the write — the same pre-pass the `.wld` path
            // runs in `wld_sections`, so both formats agree.
            crate::chest::destroy_invalid_anchors(&mut self.world_chests, &self.world);
            let mut chests: Vec<ChestRecord> = Vec::with_capacity(self.world_chests.len());
            for chest in self.world_chests.iter() {
                // The C# walks the whole `Main.chest` array and skips the null
                // slots (`WorldFile.cs:1637-1641`, `:1672-1676`); the port's
                // removed-tile tombstone is the null slot (`chest::to_wld`
                // filters on the same predicate). A live survivor whose
                // `FindChest` key was deleted by a duplicate anchor is still a
                // non-null `Main.chest[i]` in the C# and IS written.
                if chest.tile == crate::chest::removed_tile() {
                    continue;
                }
                chests.push(ChestRecord {
                    x: chest.tile.0,
                    y: chest.tile.1,
                    // The stored `Chest.name`: the rename submit's name, or the
                    // empty string a never-renamed chest carries — the tile
                    // default is derived, never stored (M6-SAVE-1 phase 3's
                    // fold put the name on the entity).
                    name: chest.name.clone(),
                    // v28: `SaveChests` writes the live `chest.maxItems`
                    // (`WorldFile.cs:1680-1681`); the port used to freeze it
                    // to 40.
                    max_items: chest.max_items as u32,
                    // The store's implicit-air compression survives verbatim:
                    // the trailing airs are already dropped and the interior
                    // ones are explicit `stack == 0` entries (`Item.IsAir`'s
                    // type-0/stack-0 pair, `Item.cs:380-389`).
                    slots: chest
                        .slots
                        .iter()
                        .map(|slot| {
                            // a13-save-02-4 — `SaveChests` writes air for a
                            // null slot or `ItemID.Sets.
                            // ItemsThatShouldNotBeInInventory` (`WorldFile.cs:
                            // 1684-1687`); there is NO `kind == 0` term (the
                            // banned set's index 0 is false, and a type-0 slot
                            // with a positive stack writes `stack` + `(0,
                            // prefix)`, `:1693-1698`; same as
                            // `chest::slot_to_wld`).
                            if slot.count == 0 || crate::chest::banned_in_inventory(slot.kind) {
                                ChestItem {
                                    stack: 0,
                                    kind: 0,
                                    prefix: 0,
                                }
                            } else {
                                ChestItem {
                                    // The stack cap is `Item.maxStack`
                                    // (9999 for stackables, `Item.cs:156`),
                                    // far inside the widened `i32` — the port's
                                    // `u32` counts saturate at the top.
                                    stack: slot.count.min(i32::MAX as u32) as i32,
                                    kind: slot.kind,
                                    // `Item.prefix` is a `byte` in the C#
                                    // (`Item.cs:302`); the port's widened `u16`
                                    // is clamped back.
                                    prefix: slot.prefix.min(u8::MAX as u16) as u8,
                                }
                            }
                        })
                        .collect(),
                });
            }
            // `BannerSystem.Save` (`BannerSystem.cs:172-186`): the per-banner
            // kill counts. The vanilla rides the world-flags block; the port's
            // sparse map gets its own v8 section, so each record carries its
            // banner id.
            let banners: Vec<BannerKill> = self
                .banners
                .pairs()
                .map(|(banner, kills)| BannerKill { banner, kills })
                .collect();
            // `BannerSystem.Save`'s `claimableBanners` half
            // (`BannerSystem.cs:180-185`): the claimable-banner pool the
            // milestone fills (W4-e24) — the v18 section, sparse like the
            // kill counts.
            let banner_claimable: Vec<save::BannerClaimable> = self
                .banners
                .claimable_pairs()
                .map(|(banner, count)| save::BannerClaimable { banner, count })
                .collect();
            // `NPCKillsTracker.Save` (`NPCKillsTracker.cs:60-71`): the bestiary
            // kill counts ride the world file's section 10 in vanilla; the port
            // had them on the `.trplayer` sidecar, whose line stays written
            // below for builds that read it (the back-compat fallback).
            let bestiary: Vec<save::BestiaryKill> = self
                .bestiary
                .kills
                .pairs()
                .map(|(id, kills)| save::BestiaryKill {
                    credit_id: id.to_string(),
                    kills,
                })
                .collect();
            // `SaveNPCs`'s block B (`WorldFile.cs:1740-1763`): the live town
            // NPCs — the kind, the given name, the pixel position, the
            // homelessness and the home tile. The shimmered-town block A
            // (`WorldFile.cs:1731-1739`) rides `side.shimmered` below for the
            // `.trwld` (v28) and `data.npcs.shimmered` for the `.wld`; the
            // `SavesAndLoads` passives (block C) ride `side.towers` for the
            // `.trwld` (v28, mirrored from `npc::to_wld`'s tower arm).
            let npcs: Vec<save::NpcRecord> = self
                .npcs
                .iter()
                // `SaveNPCs:1743`'s `active && townNPC && type != 368` filter.
                // `is_town_npc_flag` is the `townNPC` set (the pets included,
                // the Skeleton Merchant excluded); the Travelling Merchant
                // (368) is the one town kind the vanilla never persists — its
                // `.wld` record has no `LoadNPCs` arm — so it is dropped
                // exactly as the `.wld` writer (`npc::to_wld`) does. OldMan
                // (37) and Pirate (229) are town kinds and stay.
                .filter(|n| {
                    n.kind.is_town_npc_flag()
                        && n.kind != crate::npc::NpcKind::TravellingMerchant
                })
                .map(|n| save::NpcRecord {
                    kind: n.kind.to_u16(),
                    given_name: n.given_name.clone(),
                    x: n.x,
                    y: n.y,
                    // A09-0157 / `SaveNPCs:1750-1752`: `homeless` is its own
                    // C# field, written raw (not derived from the home pair —
                    // a housed-but-no-home record stays false, a homeless one
                    // with stale tiles stays true, like `npc::to_wld`).
                    homeless: n.homeless,
                    // A03-0022 / `SaveNPCs:1750-1752`: the raw `homeTileX/Y`
                    // pair survives on `home_anchor` while `home` is None.
                    home_x: n.home.or(n.home_anchor).map_or(-1, |(hx, _)| hx),
                    home_y: n.home.or(n.home_anchor).map_or(-1, |(_, hy)| hy),
                    // W4-f43b: `SaveNPCs:1758`'s variation payload — the
                    // license pets' rolled variant persists (the v18
                    // per-record tail byte).
                    variation_index: n.variation_index,
                    // v27: `SaveNPCs:1760` `homelessDespawn`.
                    homeless_despawn: n.homeless_despawn,
                    // v29: the stable NPC uid (A09-0156) — the native
                    // `party_celebrants` list holds these uids.
                    uid: n.uid,
                })
                .collect();
            // `WorldGen.SavedOreTiers` (`WorldGen.cs:3221-3236`): the seven
            // metal tiers in the field order (the C# rides them in the world
            // flags block, `WorldFile.cs:1332-1334` + `:1405-1408`).
            let ore = &self.ore_tiers;
            let ore_tiers = [
                ore.copper,
                ore.iron,
                ore.silver,
                ore.gold,
                ore.cobalt,
                ore.mythril,
                ore.adamantite,
            ];
            let side = save::WorldSide {
                chests,
                banners,
                banner_claimable,
                bestiary,
                npcs,
                ore_tiers: Some(ore_tiers),
                // v20: the per-world Journey powers (the `.wld` section 11
                // equivalent; the `.trwld` used to drop them — L1-6).
                creative_powers: crate::creative::persistent_powers(&self.creative_powers),
                // v28: `SaveNPCs` block A (`WorldFile.cs:1731-1739`) — the
                // shimmered town-NPC truth indices, the same list the `.wld`
                // path carries in `data.npcs.shimmered`.
                shimmered: self.shimmered_npcs.to_wld_indices(),
                // v28: `SaveNPCs` block C (`WorldFile.cs:1763-1774`) — the
                // `SavesAndLoads` passives (the lunar towers), mirroring
                // `npc::to_wld`'s tower arm for the `.wld` path.
                towers: self
                    .npcs
                    .iter()
                    .filter(|n| {
                        tr_core::wld::sections::npcs::SAVES_AND_LOADS.contains(&n.kind.net_id())
                    })
                    .map(|n| save::TowerRecord {
                        kind: n.kind.to_u16(),
                        x: n.x,
                        y: n.y,
                    })
                    .collect(),
                // v28: `SaveTownManager` (`WorldFile.cs:3447-3451`) — the town
                // rooms, the same triples `data.town_rooms` carries for `.wld`.
                town_rooms: self.town_rooms.to_wld_rooms(),
                // v28: `SaveBestiary` (`WorldFile.cs:3458-3462`) — the sight and
                // chat credit-id sets beside the kill counts (same as the
                // `.wld` codec's `bestiary::to_wld`).
                bestiary_sights: self.bestiary.sight_ids().map(str::to_string).collect(),
                bestiary_chats: self.bestiary.chat_ids().map(str::to_string).collect(),
            };
            match save::save(&self.world_path, &self.world, &side) {
                Ok(()) => {
                    // `InternalSaveWorld`'s post-write walk (`WorldFile.cs:956-979`):
                    // re-read the written bytes and validate them through the full
                    // parser; a broken write restores the previous world file, a
                    // good one rotates it into the `.bak` chain (S1-J-4, L6-1).
                    // C0713: a false result (backup rotation failure / restore
                    // write failure) aborts the save like the C# exception out of
                    // `InternalSaveWorld` — sidecars are not written over it.
                    if !finish_world_write(&self.world_path, keep, old_world.as_deref(), |b| {
                        save::parse(b).is_ok()
                    }) {
                        log::warn!(
                            "save aborted: world validation/backup failed: {}",
                            self.world_path.display()
                        );
                        return;
                    }
                }
                Err(e) => log::warn!("save failed: {e:#}"),
            }
            // a13-save-02-6 — the host's world-only tick skips the whole toon
            // half (`Main.cs:20040-20044`), so the `.trplayer`/vault sidecars
            // (the skipped `Player.SavePlayer` write) are not written either.
            let player = if host { None } else { self.player.as_ref() };
            if let Some(p) = player {
                // A09-0377 (`Player.cs:55549-55552`): the v14 sidecar carries
                // the full inventory row `type stack prefix favorited` — the
                // live reforge prefix and the grid favorite bit (`Item.favorited`
                // lives positionally in `App.favorite_slots`, `favorite_bits`).
                let inv: [persist::InvSlotSave; 50] = std::array::from_fn(|i| {
                    let s = self.inventory[i];
                    persist::InvSlotSave {
                        kind: s.kind,
                        count: s.count,
                        prefix: if s.kind != 0 { s.prefix } else { 0 },
                        favorited: s.kind != 0 && self.favorite_slots.contains(&i),
                    }
                });
                // `Player.armor[0..3]`'s kinds — the equipped armor persists
                // with the rest of the character (vanilla `Player.SavePlayer`).
                let armor: [u16; 3] = std::array::from_fn(|i| self.equip.armor[i].kind);
                // `Player.dye[0..10]`'s kinds — version 6 of the sidecar (the
                // vanilla writes the dye array straight after the armor,
                // `Player.cs:55541-55546`).
                let dye: [u16; 10] = std::array::from_fn(|i| self.equip.dye[i].kind);
                let kills: Vec<(String, i32)> = self
                    .bestiary
                    .kills
                    .pairs()
                    .map(|(id, count)| (id.to_string(), count))
                    .collect();
                // a15-persist01-1/02-7 — the sidecar is character-scoped: the
                // active `.plr` folder keys it (`Player.cs:55440-55471`), the
                // world-adjacent file stays only as the file-less fallback.
                let save_result = match self.play_player.as_deref() {
                    Some(plr) => persist::save_for_player_with_inventory(
                        &self.world_path,
                        plr,
                        p,
                        &inv,
                        self.coins,
                        armor,
                        &dye,
                        &kills,
                        // The live equip set's share flags ride the v7 loadout
                        // block (`EquipmentLoadout.cs:31-45`, the g55 fold).
                        self.equip_share_flags,
                    ),
                    None => persist::save_with_inventory(
                        &self.world_path,
                        p,
                        &inv,
                        self.coins,
                        armor,
                        &dye,
                        &kills,
                        self.equip_share_flags,
                    ),
                };
                if let Err(e) = save_result {
                    log::warn!("player save failed: {e}");
                }
                // W4-g56 — the void-vault favorites ride their own character
                // sidecar (the `.plr` bank4-favourited rows are f44's lane, the
                // `.trplayer` superset g88's; the contract is in ANALYSIS).
                // a15-persist01-2 — keyed on the active `.plr` like the player
                // state, never the shared world file.
                let vault_result = match self.play_player.as_deref() {
                    Some(plr) => persist::save_vault_favorites_for_player(
                        &self.world_path,
                        plr,
                        &p.vault_favorites,
                    ),
                    None => persist::save_vault_favorites(&self.world_path, &p.vault_favorites),
                };
                if let Err(e) = vault_result {
                    log::warn!("vault favorites save failed: {e}");
                }
            }
        } else {
            let sections = self.wld_sections();
            match tr_core::wld::save(&self.world_path, &mut self.world, &sections) {
                Ok(()) => {
                    // C0713: same abort on a false finish result as the `.trwld`
                    // arm above (the C# `InternalSaveWorld` exception shape).
                    if !finish_world_write(&self.world_path, keep, old_world.as_deref(), |b| {
                        tr_core::wld::parse(b).is_ok()
                    }) {
                        log::warn!(
                            "save aborted: world validation/backup failed: {}",
                            self.world_path.display()
                        );
                        return;
                    }
                }
                Err(e) => log::warn!("save failed: {e:#}"),
            }
            // c3644 - the void-vault favourites sidecar is format-independent
            // (the load restores it for `.wld` too); the `.wld` branch used to
            // skip it, so toggled stars were lost on reload. Same host gate as
            // the `.trwld` block above (`Main.cs:20040-20044`).
            if let Some(p) = self.player.as_ref().filter(|_| !host) {
                let vault_result = match self.play_player.as_deref() {
                    Some(plr) => persist::save_vault_favorites_for_player(
                        &self.world_path,
                        plr,
                        &p.vault_favorites,
                    ),
                    None => persist::save_vault_favorites(&self.world_path, &p.vault_favorites),
                };
                if let Err(e) = vault_result {
                    log::warn!("vault favorites save failed: {e}");
                }
            }
        }
    }

    /// The `.wld` save halves of every section, from the live state — the
    /// C#'s "read into the globals, then write them back out" chain
    /// (`SaveWorld_Version2:1167-1185`). Each owner module's seam is called in the
    /// section order so the records land in the file the same way the C#'
    /// writers walk their globals; the only pre-pass is the chest anchor
    /// destruction (`SaveChests:1635-1668`), which mutates the live store
    /// exactly as the C# mutates `Main.chest`.
    fn wld_sections(&mut self) -> SectionData {
        let mut data = SectionData::default();
        // `SaveChests:1635-1668`: a chest whose four anchor cells are no longer
        // all active container tiles is destroyed *before* the write.
        crate::chest::destroy_invalid_anchors(&mut self.world_chests, &self.world);
        data.chests = crate::chest::to_wld(&self.world_chests);
        data.signs = tr_core::wld::sections::signs::from_world(&self.world);
        // `SaveNPCs` (`WorldFile.cs:1729-1776`, block B `:1740-1763`) over the
        // live NPCs, in `Main.npc` order.
        data.npcs = crate::npc::to_wld(&self.npcs);
        data.npcs.shimmered = self.shimmered_npcs.to_wld_indices();
        data.tile_entities = tr_core::wld::sections::tile_entities::from_world(&self.world);
        data.pressure_plates = tr_core::wld::sections::pressure_plates::from_world(&self.world);
        data.town_rooms = self.town_rooms.to_wld_rooms();
        // The bestiary kills ride the world file for a `.wld` (owner decision
        // 2026-11-08); the sights/chats ride with them, as in vanilla.
        data.bestiary = tr_core::wld::sections::bestiary::to_wld(&self.bestiary);
        data.creative_powers = crate::creative::persistent_powers(&self.creative_powers);
        data
    }

    /// `Player.SavePlayer` (`Player.cs:55396-55417`) — the active character's
    /// `.plr` write. The journey research pairs (`research::save_pairs`, the
    /// `ItemsSacrificedUnlocksTracker.Save` shape) and the per-player powers
    /// (the `CreativePowersSave` shape) ride the W4-f44 seam's
    /// `PlayerFileWrite`. The target is the bound file — the port's
    /// `Main.ActivePlayerFileData.Path` (`App::play_player`): the created
    /// character's `CreateAndSave` path (the duplicate-name walk may have
    /// resolved `Zealot2.plr`) or the card `CharPlay` parked. Re-resolving
    /// from the name would re-run `GetPlayerPathFromName`'s existence walk
    /// and could jump onto a *different* same-named character. A session
    /// stand-in with no parked file falls back to the unsuffixed name path.
    /// The live inventory is written back too: `App::new` now reads the
    /// character file as the inventory/look source (the world `.trplayer`
    /// mirror is no longer authoritative), so the grid + coin/ammo slots and
    /// the favourite bits must ride this save or session pickups would be
    /// lost on the next Play (`Player.SavePlayer`, `Player.cs:55396-55417`).
    pub(crate) fn save_player_plr(&mut self) {
        // No active character (the boot backdrop, a front screen between
        // selections) — nothing to write. A disk-backed card has no
        // `session_draft`; it still saves under its bound `.plr` so the file
        // stays the character's live inventory source.
        if self.play_player.is_none() && self.session_draft.is_none() {
            return;
        }
        // A09-0159 / `Player.cs:55425-55430`: `InternalSavePlayer` skips
        // `InternalSavePlayerFile` when `Main.ServerSideCharacter` is set — the
        // server owns the character, so the local `.plr` keeps its pre-join
        // state instead of being overwritten with the server slots.
        if self.world.server_side_character {
            return;
        }
        // A09-0160 / `Player.cs:55475`: the serialised name is the active
        // `PlayerFileData.Player.name` (`player_name`, hydrated from the chosen
        // `.plr` by `apply_loaded_character`), not a creation draft; the draft
        // names only the file-less session stand-in.
        let name = if self.play_player.is_some() && !self.player_name.is_empty() {
            self.player_name.clone()
        } else {
            self.session_draft
                .as_ref()
                .map_or_else(|| self.player_name.clone(), |d| d.name.clone())
        };
        let Some(path) = self
            .play_player
            .clone()
            .or_else(|| tr_core::save::player_path_for_name(&name))
        else {
            // a15-save02-6 — the path chain ends in
            // `default_players_dir()` (`save.rs`), which is `None` when the
            // shell query fails and `USERPROFILE` is unset. The C# save funnel
            // never drops the path silently; log like the sibling creation path
            // (`session.rs`'s "no players dir" warning).
            log::warn!("no players dir; '{}' not saved", name);
            return;
        };
        // The existing file's stats/inventory halves are preserved (the
        // port's writer is the created-character one); only the
        // research/powers fields are refreshed from the live state.
        // C0223 (AUDIT-5): C# `InternalSavePlayerFile` serialises the live
        // `Player` (`Player.cs:55440-55471`); it never re-reads the `.plr`
        // and never draws `Main.rand` on save. The port's base read only
        // supplies the preserved rows the live App does not model, so:
        // - a missing `.plr` must not hit the reader (which would promote a
        //   stale `.plr.bak` over it as a save side effect);
        // - the read gets a local deterministic stream, so a rejected saved
        //   prefix cannot advance the shared `Main.rand` on every save
        //   (load-time re-rolls stay on the load path, A01-0059).
        // TODO(cross-file): cache the loaded `PlayerFile` on `App`
        // (`app/mod.rs` / `apply_loaded_character`) and use that snapshot here
        // instead of touching the disk at all.
        let backup_hold = if path.exists() {
            BackupHold::take(&path)
        } else {
            BackupHold { paths: None }
        };
        let read = if path.exists() {
            let mut local_rng = tr_core::UnifiedRandom::new(0);
            crate::player_file::read_player_file_with_rng(&path, &mut local_rng)
        } else {
            Err(crate::player_file::PlayerFileError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "player file not created yet",
            )))
        };
        // Restore the old `.bak` BEFORE the write re-copies the old `.plr`
        // into it (`write_player_file`).
        drop(backup_hold);
        let mut file = match read {
            Ok(f) => crate::player_file::PlayerFileWrite {
                // W4-f44 SEAL: the whole read `.plr` rides the re-save so the
                // full codec's fields (banks, buffs, spawn points, temp slots,
                // refunds, dialogues, the six used-upgrade flags, the
                // super-cart BitsByte, ...) survive a play-session save —
                // the `'drop on re-save'` bug the f44 lane closes. Only the
                // name/difficulty/research/powers halves are refreshed below.
                name: f.name,
                difficulty: f.difficulty,
                revision: f.revision,
                is_favorite: f.is_favorite,
                play_time_ticks: self.play_time_base_ticks
                    + self
                        .play_time_started
                        .map_or(0, |t| (t.elapsed().as_nanos() / 100) as i64),
                hair_dye: f.hair_dye,
                // c3646/c3648 - `Player.Serialize` writes the LIVE
                // `(byte)newPlayer.team` (`Player.cs:55480`), not the stale
                // re-read `.plr`; `p.team` is 0..=5 (`PlayerTeamID`), the cast
                // mirrors the C# byte truncation, and `hydrate_from_file`
                // reads the byte back (`player.rs`).
                team: self.player.as_ref().map_or(f.team, |p| p.team as u8),
                extra_accessory: f.extra_accessory,
                unlocked_biome_torches: f.unlocked_biome_torches,
                using_biome_torches: f.using_biome_torches,
                ate_artisan_bread: f.ate_artisan_bread,
                used_upgrades: f.used_upgrades,
                used_aegis_crystal: f.used_aegis_crystal,
                used_aegis_fruit: f.used_aegis_fruit,
                used_arcane_crystal: f.used_arcane_crystal,
                used_galaxy_pearl: f.used_galaxy_pearl,
                used_gummy_worm: f.used_gummy_worm,
                used_ambrosia: f.used_ambrosia,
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
                hair_color: f.hair_color,
                // c3647 - `Player.Serialize` writes the live body colours
                // (`Player.cs:55517-55534` skinColor/eyeColor/shirtColor/
                // underShirtColor/pantsColor/shoeColor), not the stale read
                // `.plr`; the live `Player.eye_color`/`under_shirt_color`
                // carry an alpha byte (`[r, g, b, a]`), so only RGB lands in
                // the file's `[u8; 3]` rows. (`downed_dd2_any_difficulty` is
                // latched from the live world tiers in the live block below, c3649.)
                skin_color: self.player.as_ref().map_or(f.skin_color, |p| p.skin_color),
                eye_color: self.player.as_ref().map_or(f.eye_color, |p| {
                    [p.eye_color[0], p.eye_color[1], p.eye_color[2]]
                }),
                shirt_color: self.player.as_ref().map_or(f.shirt_color, |p| p.shirt_color),
                undershirt_color: self.player.as_ref().map_or(f.undershirt_color, |p| {
                    [
                        p.under_shirt_color[0],
                        p.under_shirt_color[1],
                        p.under_shirt_color[2],
                    ]
                }),
                pants_color: self.player.as_ref().map_or(f.pants_color, |p| p.pants_color),
                shoe_color: self.player.as_ref().map_or(f.shoe_color, |p| p.shoe_color),
                inventory: f.inventory,
                inv_favorites: f.inv_favorites,
                // The writer stamps a fresh UtcNow; the read value is not
                // reused (the C# `SavePlayer` re-stamps on every save).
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
            },
            // A genuine first save: the path does not exist yet, so the
            // created-character default is the correct base.
            Err(crate::player_file::PlayerFileError::Io(e))
                if e.kind() == std::io::ErrorKind::NotFound =>
            {
                crate::player_file::PlayerFileWrite::default()
            }
            // C0223 (AUDIT-5): C# saves the already-loaded `Player` and never
            // re-reads the file (`Player.cs:55440-55471`), so a re-read
            // failure is not a vanilla path. A silent skip would lose the
            // whole session's progress; fall back to the created-character
            // base and still write the LIVE fields over it (the error is
            // logged, and `write_player_file` keeps the old bytes as `.bak`).
            Err(e) => {
                log::error!("could not re-read {} before saving: {e}", path.display());
                crate::player_file::PlayerFileWrite::default()
            }
        };
        file.name = name;
        // A09-0160: a disk-backed card's difficulty is the live body's
        // (`apply_loaded_character` hydrated it from the card), never a stale
        // creation draft; the draft arm is the file-less stand-in only.
        file.difficulty = if self.play_player.is_some() {
            self.player.as_ref().map_or(file.difficulty, |p| p.difficulty)
        } else {
            self.session_draft
                .as_ref()
                .map_or(file.difficulty, |d| d.difficulty)
        };
        file.research = self.research.save_pairs();
        file.powers = crate::player_file::CreativePowersSave {
            godmode: self.creative_powers.god_mode(),
            far_placement: self.creative_powers.far_placement_range(),
            spawn_rate: self.creative_powers.slider(crate::creative::PowerId::SpawnRate),
        };
        // `Player.LoadPlayer`'s 58-slot walk (`Player.cs:56065-56090`'s read
        // twin; the write order is `Serialize:55547-55553`): the live
        // grid is `App.inventory` (50) and the port keeps coin/ammo slots in
        // `EquipSlots`, matching the vanilla indices 50..54 / 54..58.
        let mut live_inventory = [(0i32, 0i32, 0u8); 58];
        for (i, slot) in self.inventory.iter().enumerate().take(crate::item::INV) {
            if slot.kind != 0 && slot.count > 0 {
                live_inventory[i] =
                    (slot.kind as i32, slot.count as i32, slot.prefix as u8);
            }
        }
        // A09-0006: `App.coins` is the live aggregate purse (the shop, the
        // forge, the nurse and the Stylist charge it directly) while the coin
        // stacks in `EquipSlots::coins` can be stale after those transactions.
        // The `.plr` stores money ONLY as inventory slots 50..53
        // (`Player.cs:55547-55553`, `:56082-56083`), so materialise the purse
        // with `Utils.CoinsSplit` before the write; a reload otherwise
        // recomputes the wallet from the stale stacks (purchases refunded,
        // sale proceeds lost).
        let coin_split =
            crate::map_player_icons::coins_split(self.coins.min(i64::MAX as u64) as i64);
        for (k, &count) in coin_split.iter().enumerate() {
            let i = crate::item::INV + k;
            if count > 0 {
                live_inventory[i] = (
                    crate::registry::coin_id(k) as i32,
                    count.min(i32::MAX as i64) as i32,
                    0,
                );
            }
        }
        for (k, slot) in self.equip.ammo.iter().enumerate() {
            let i = crate::item::INV + crate::inv::COINS + k;
            if slot.kind != 0 && slot.count > 0 {
                live_inventory[i] =
                    (slot.kind as i32, slot.count as i32, slot.prefix as u8);
            }
        }
        file.inventory = live_inventory;
        // `Item.favorited`'s bitfield (`Player.cs:55547-55553`): the live
        // `favorite_slots` (grid + coins + ammo numbering) is the source.
        file.inv_favorites = self.favorite_bits();
        // F2: the equip/bank/buff/loadout halves are LIVE state, not the stale
        // values the read file carried. The C# `SavePlayer` serializes the
        // `Player` object (armor/dye/misc, the four banks, `buffType/Time`,
        // the loadout sets, `CurrentLoadoutIndex`) — a play session that
        // equipped an accessory or filled a bank must write that state.
        if let Some(p) = self.player.as_ref() {
            // `Player.Serialize` writes the live `statLife`/`statLifeMax`/
            // `statMana`/`statManaMax` (`Player.cs:55495-55498`): override the
            // read file's creation-time halves so an in-session Life Crystal /
            // mana star save carries the live values. The maxima are the
            // permanent `.plr` caps (`life_max_base`/`mana_max_base`), not the
            // effective `max_hp`/`mana_max` the C# does not serialize.
            file.life = p.hp;
            file.life_max = p.life_max_base;
            file.mana = p.mana;
            file.mana_max = p.mana_max_base;
            // a20-006/007/008/010 — `Player.Serialize` writes the LIVE
            // `hairDye` (`Player.cs:55479`), `extraAccessory` (`:55499`),
            // `unlockedBiomeTorches` (`:55500`) and the `UsingBiomeTorches`
            // getter (`:55501`, `:3937-3946`), not the stale read `.plr`
            // copies: a session that applied a Hair Dye / used the Demon
            // Heart or Torch God's Favor must persist it. The writer derives
            // the `:55501` byte from `builder_acc_status[11]` (overridden
            // live below), so the raw field mirrors the same getter.
            file.hair_dye = p.hair_dye;
            file.extra_accessory = p.extra_accessory;
            file.unlocked_biome_torches = p.unlocked_biome_torches;
            file.using_biome_torches = p.using_biome_torches();
            // a20-009/011 — `Player.Serialize` writes the LIVE `hair`
            // (`Player.cs:55478`), `hairColor` (`:55514-55516`) and `hbLocked`
            // (`:55612`), not the stale read `.plr`: the Stylist window's
            // `p.hair`/`p.hair_color` and the hotbar lock must persist.
            file.hb_locked = p.hb_locked;
            file.hair = p.hair;
            file.hair_color = p.hair_color;
            // A09-0323 - `Player.Serialize` writes the LIVE
            // `(byte)newPlayer.skinVariant` (`Player.cs:55494`),
            // `(byte)newPlayer.voiceVariant` (`:55648`) and
            // `newPlayer.voicePitchOffset` (`:55649`), not the stale re-read
            // `.plr`; the live variant is clamped 1..=4 (`:56558`).
            file.skin_variant = p.skin_variant;
            file.voice_variant = p.voice_variant.clamp(1, 4) as u8;
            file.voice_pitch_offset = p.voice_pitch_offset;
            // A09-0324 - `Player.Serialize` writes the LIVE
            // `newPlayer.hideInfo[]` (`Player.cs:55613-55616`), not the stale
            // read copy. (The Dpad bindings, bartenderQuestLog, refunds and
            // oneTimeDialoguesSeen have no live port owner yet and keep the
            // read-back rows.)
            file.hide_info = p.hide_info;
            // a15-plr07-1 - `Player.Serialize` writes the LIVE one-use unlock
            // flags (`Player.cs:55504-55509`, after the dead `false` at
            // `:55503`) and `newPlayer.ateArtisanBread` (`:55502`), not the
            // read file's copies: a session that used an
            // Aegis Fruit / Arcane Crystal / Galaxy Pearl / Gummy Worm /
            // Ambrosia or ate an Artisan Loaf must persist it. The writer
            // emits each flag exactly once and ORs the two views
            // (`used_upgrades` and the six individual fields), so seed both
            // from the live player.
            file.ate_artisan_bread = p.ate_artisan_bread;
            file.used_aegis_crystal = p.used_aegis_crystal;
            file.used_aegis_fruit = p.used_aegis_fruit;
            file.used_arcane_crystal = p.used_arcane_crystal;
            file.used_galaxy_pearl = p.used_galaxy_pearl;
            file.used_gummy_worm = p.used_gummy_worm;
            file.used_ambrosia = p.used_ambrosia;
            file.used_upgrades = [
                p.used_aegis_crystal,
                p.used_aegis_fruit,
                p.used_arcane_crystal,
                p.used_galaxy_pearl,
                p.used_gummy_worm,
                p.used_ambrosia,
            ];
            // a15-plr07-2 - `fileIO.Write(newPlayer.taxMoney);`
            // (`Player.cs:55511`). The port's owner of that purse is the
            // world (`World::tax_money`, `tr-core/src/world.rs:913`, the
            // collector's tick and the shop payout), which the load seeds
            // from the `.plr` (`app/mod.rs`'s `world.tax_money =
            // file.tax_money`), so the save must write the live purse back
            // instead of the read file's stale creation-time copy.
            file.tax_money = self.world.tax_money;
            // c3649 - `Player.Update` latches `downedDD2EventAnyDifficulty = true`
            // once `DD2Event.DownedInvasionAnyDifficulty` (`Player.cs:24629-24632`,
            // the OR of DownedInvasionT1/T2/T3, `DD2Event.cs:90-100`), and
            // `Serialize` writes the live field (`Player.cs:55510`). The port tracks
            // the tiers on the world (`World::downed_dd2_any`, latched at
            // `world_sim/npcs.rs:6637-6639`); OR it with the read file's latch so
            // the flag stays sticky once earned.
            file.downed_dd2_any_difficulty = file.downed_dd2_any_difficulty
                || p.downed_dd2_any_difficulty
                || self.world.downed_dd2_any();
            // c3651 - `Serialize` writes the live `voidVaultInfo` (`Player.cs:55586`)
            // whose bit 0 is `IsVoidVaultEnabled` (`Player.cs:3887-3896`), refreshed
            // every tick from `HasItem(4131)` (`Player.cs:24730`); the port's live
            // twin is `Player::void_vault_enabled` (`world_sim/player.rs:1592`).
            // Keep the read file's other bits.
            file.void_vault_info =
                (file.void_vault_info & !1) | u8::from(p.void_vault_enabled);
            // c3652 - `Player.Serialize` writes the live `spX/spY/spI/spN` rows
            // (`Player.cs:55600-55611`); the port's live bed spawn is
            // `World::bed_spawn` (set/cleared by `BedInteract`, `doors.rs:1047-1060`),
            // so sync the current world's row into `file.spawn_points` in the
            // `ChangeSpawn` (`Player.cs:55358-55394`) / `RemoveSpawn` (`:55334-55356`)
            // shape: a bed spawn updates/inserts `(bx, by, world_id, name)` at
            // index 0 (cap 200); no bed spawn drops the current world's row.
            let cur_id = self.world.world_id;
            let cur_name = self.world.name.as_str();
            let mut rows = std::mem::take(&mut file.spawn_points);
            if let Some(i) = rows
                .iter()
                .position(|(_, _, id, name)| *id == cur_id && name.as_str() == cur_name)
            {
                rows.remove(i);
            }
            if let Some((bx, by)) = self.world.bed_spawn {
                rows.insert(0, (bx, by, cur_id, cur_name.to_owned()));
                rows.truncate(200);
            }
            file.spawn_points = rows;
            let arm = |i: usize| {
                let s = self.equip.armor[i];
                (s.kind as i32, s.prefix as u8, self.equip_share_flags & (1 << i) != 0)
            };
            file.armor = std::array::from_fn(arm);
            let dye = |i: usize| {
                let s = self.equip.dye[i];
                (
                    s.kind as i32,
                    s.prefix as u8,
                    self.equip_share_flags & (1 << (20 + i)) != 0,
                )
            };
            file.dye = std::array::from_fn(dye);
            file.misc = std::array::from_fn(|i| {
                let eq = self.equip.misc_equips[i];
                let d = self.equip.misc_dyes[i];
                (eq.kind as i32, eq.prefix as u8, d.kind as i32, d.prefix as u8)
            });
            // a13-save-03-2 — `Player.Serialize` writes the LIVE hide arrays
            // (`Player.cs:55481-55493`): the equipment page's accessory tick
            // flips `hide_visible_accessory` and the misc page's pet/light
            // toggles flip `hide_misc` (`Player.cs:17445`/`:17454`), so the
            // read file's rows are stale. The live 8-bit hideMisc byte is
            // written whole.
            file.hide_visible_accessory = p.hide_visible_accessory;
            file.hide_misc = p
                .hide_misc
                .iter()
                .enumerate()
                .fold(0u8, |acc, (i, &b)| acc | if b { 1 << i } else { 0 });
            // a13-save-03-6 — `Player.Serialize` writes the LIVE
            // `newPlayer.dead` and, only when dead, `newPlayer.respawnTimer`
            // (`Player.cs:55627-55631`); the read file's pair is stale after a
            // session death/respawn tick.
            file.dead = p.dead;
            if p.dead {
                file.respawn_timer = p.respawn_timer;
            }
            // The compacted live buff pairs (`Serialize:55587-55599`).
            file.buffs = p
                .buffs
                .buff_type
                .iter()
                .zip(p.buffs.buff_time.iter())
                .filter(|(t, time)| **t > 0 && **time > 0)
                .map(|(&t, &time)| (t, time))
                .collect();
            file.current_loadout = p.current_loadout_index as i32;
            file.loadouts = std::array::from_fn(|i| {
                let l = &p.loadouts[i];
                crate::player_file::LoadoutData {
                    armor: std::array::from_fn(|j| {
                        let s = l.armor[j];
                        (s.kind as i32, s.count as i32, s.prefix as u8, l.is_shared(j))
                    }),
                    dye: std::array::from_fn(|j| {
                        let s = l.dye[j];
                        (
                            s.kind as i32,
                            s.count as i32,
                            s.prefix as u8,
                            l.is_shared(20 + j),
                        )
                    }),
                    hide: l.hide,
                }
            });
            let bank = |src: &[crate::item::ItemSlot; crate::bank::BANK_SLOTS]| {
                std::array::from_fn(|i| {
                    let s = src[i];
                    (s.kind as i32, s.count as i32, s.prefix as u8)
                })
            };
            file.bank = bank(&p.banks[0]);
            file.bank2 = bank(&p.banks[1]);
            file.bank3 = bank(&p.banks[2]);
            // c3658/c3659/c3660/c3661/c3662 - `Player.Serialize` writes the LIVE
            // `newPlayer.bank4.item[num4].favorited` (`Player.cs:55579-55585`); the
            // live flags are `Player::vault_favorites` (toggled in `clicks.rs`,
            // restored from the `.trvault` sidecar), not the stale read `.plr` row.
            file.bank4 = std::array::from_fn(|i| {
                let s = p.banks[3][i];
                (
                    s.kind as i32,
                    s.count as i32,
                    s.prefix as u8,
                    p.vault_favorites[i],
                )
            });
            // `Player.Serialize`'s tail (`Player.cs:55512-55513`: the death
            // counters, `:55617` the angler quests, `:55622-55625` the builder
            // accessibility array, `:55634` the golfer score): the live values
            // ride the re-save — the read file's creation-time halves are
            // stale after a session. Overriding `builder_acc_status` also
            // fixes the `:55501` `using_biome_torches` byte, which the writer
            // derives from `[11]` (`player_file.rs:2348`).
            file.angler_quests_finished = p.angler_quests_finished;
            file.golfer_score = p.golfer_score;
            file.deaths_pve = p.deaths_pve as i32;
            file.deaths_pvp = p.deaths_pvp as i32;
            file.builder_acc_status = p.builder_acc_status;
            // `SaveTemporaryItemSlotContents` (`Player.cs:55659-55684`): the
            // temp block is serialized from the LIVE cursor slots, not the
            // read file's copy — a held cursor/reforge/sacrifice item must
            // survive the save instead of vanishing into the stale block.
            // `Main.mouseItem` / the creative-menu slot 0 /
            // `Main.reforgeItem`; slot 2 is `Main.guideItem` (c3663), carried
            // by the App's `guide_item` twin.
            let live_slot = |s: &crate::item::ItemSlot| {
                if s.kind != 0 && s.count > 0 {
                    Some((s.kind as i32, s.count as i32, s.prefix as u8))
                } else {
                    None
                }
            };
            file.temp_slots[0] = live_slot(&self.mouse_item);
            file.temp_slots[1] = live_slot(&self.journey.sacrifice);
            file.temp_slots[2] = live_slot(&self.guide_item);
            file.temp_slots[3] = live_slot(&self.reforge_slot);
            // `Player.cs:55638-55642`: the super-cart BitsByte is the live
            // `unlockedSuperCart`/`enabledSuperCart` pair.
            file.super_cart = (file.super_cart & !0b11)
                | u8::from(p.unlocked_super_cart)
                | (u8::from(p.enabled_super_cart) << 1);
        }
        if let Err(e) = crate::player_file::write_player_file(&path, &file) {
            log::warn!("player save failed: {e}");
        }
        // c3658/c3660/c3661 - persist the live Void Bag favourites sidecar from
        // this funnel too: `Player.SavePlayer` runs on every quit arm
        // (`WorldGen.cs:6616`), while the `.trvault` write lives only in
        // `save_world`; Save&Quit's net arm and `save_toon` reach only here.
        if let Some(p) = self.player.as_ref() {
            let vault_result = match self.play_player.as_deref() {
                Some(plr) => persist::save_vault_favorites_for_player(
                    &self.world_path,
                    plr,
                    &p.vault_favorites,
                ),
                None => persist::save_vault_favorites(&self.world_path, &p.vault_favorites),
            };
            if let Err(e) = vault_result {
                log::warn!("vault favorites save failed: {e}");
            }
        }
    }

    /// Binds `AchievementManager._savePath` (`AchievementManager.cs:25`,
    /// `:53`): the C# constructor resolves `Main.SavePath/achievements.dat`
    /// when the manager is created, so the port's production bootstrap
    /// (`main` and the world swap) calls this. A headless test App — built
    /// through the same `App::new` — keeps `None` and therefore never writes
    /// the developer's real `achievements.trdat`.
    pub(crate) fn bind_achievements_save_path(&mut self) {
        self.achievements.save_path = tr_core::save::achievements_path();
    }

    /// `WorldGen.SaveAndQuit` (`WorldGen.cs:6647-6665`) + its
    /// `SaveAndQuitCallBack` (`WorldGen.cs:6610-6633`), run synchronously —
    /// the Settings window's Save & Exit row (`IngameOptions.cs:307-317`:
    /// `Close()` + `Main.menuMode = 10` + `Main.gameMenu = true` +
    /// `WorldGen.SaveAndQuit()`). The C# queues the callback on the thread
    /// pool behind the mode-10 "saving" screen; the port saves inline and
    /// lands straight on `menuMode = 0` (the main menu), the same menu-reopen
    /// shape `net_disconnect` uses. `CaptureInterface.ResetFocus` is not
    /// modelled; the frame's audio listener flips to menu mode off
    /// `menu.is_some()` (`frame.rs:256`), covering the ¼ s ambience tick —
    /// the IMMEDIATE `StopWaterfallAmbienceAudio`/`StopTrackedSounds` halves
    /// are wired below (the W4-g24/g73 quit-stop keep-one: ONE `:6650`
    /// call site, the g24 seam set + this branch's tracked drain).
    pub(crate) fn save_and_quit(&mut self) {
        // `WorldGen.cs:6649`: `SoundEngine.PlaySound(11)` — through the menu
        // single-voice route (`LegacySoundPlayer.cs:760-768` case 11 stops
        // the old instance and re-creates it; c3664).
        self.audio.play_menu("Menu_Close");
        // `WorldGen.cs:6650`: `StopWaterfallAmbienceAudio()` — the 34/35
        // sentinel pair stops both liquid loops at the quit moment
        // (`WorldGen.cs:6635-6645`, the `LegacySoundPlayer.cs:1266`/:1298
        // `x == -1 || y == -1` stop arms).
        self.audio.stop_waterfall_ambience();
        // The C# plays cue 11 exactly ONCE here (`WorldGen.cs:6649`); the
        // callback's later cue is 10 (`:6622`). L6-10: the second
        // `Menu_Close` play is gone.
        // `WorldGen.cs:6651-6654`: the invasion bar resets.
        self.invasion_progress = -1;
        self.invasion_progress_display_left = 0;
        self.invasion_progress_alpha = 0.0;
        self.invasion_progress_icon = 0;
        // `WorldGen.cs:6655`: `bool item = Main.netMode == 0` — captured BEFORE
        // the netMode drop below, so a net client quit takes the player-only
        // callback arm (no world write, no sound 10; L6-2). A09-0023: the
        // Host & Play host is the C# netMode 1 client PLUS the `-autoshutdown`
        // server that saves the world on exit (`Netplay.SaveOnServerExit`,
        // `Main.cs:6046-6050`), so its role gets the world write before the drop.
        let single = matches!(self.net, crate::app::NetRole::Off);
        let host = matches!(self.net, crate::app::NetRole::Host(_));
        // `WorldGen.cs:6660`: `InGameNotificationsTracker.Clear()` — the
        // unlock toasts never survive onto the menu (S1-E-26 wave A).
        self.notifications.clear();
        // `WorldGen.cs:6661`: `SoundEngine.StopTrackedSounds()` — the
        // tracked pool empties (`SoundPlayer.StopAll`, `SoundPlayer.cs:
        // 79-86`). The legacy one-shot cues already playing ride out their
        // tails (the C# does not stop those either).
        self.audio.stop_tracked_sounds();
        // `WorldGen.cs:6658-6659`: `Netplay.Disconnect = true; Main.netMode = 0`
        // — the port's role drop (the same shape `just_quit` uses; the callback
        // has already captured `single` above). The C# quit shows no reason
        // banner, so `net_disconnect` is not the right seam here.
        // A09-0023: `Main.cs:6046-6050` (`if (Netplay.SaveOnServerExit)
        // WorldFile.SaveWorld();`) runs when the Host & Play server loop ends
        // after the host client disconnects (`Netplay.cs:409-430`, `:101`;
        // `Main.cs:53362` `-autoshutdown`). `save_world` reads the role to skip
        // the toon trio for a Host (the callback's `Player.SavePlayer` half
        // runs below), so the server half fires before the role drop.
        if host {
            self.save_world();
        }
        self.net_dropped = true;
        self.net_state = crate::net::client_state::NOT_CONNECTED;
        self.remote_players.clear();
        self.local_id = 0;
        self.net = crate::app::NetRole::Off;
        // `SaveAndQuitCallBack` (`WorldGen.cs:6616-6622`): StopPlayTimer +
        // `Player.SavePlayer` + `WorldFile.SaveWorld` (single-player's
        // `Main.netMode == 0` arm) — the port's one save funnel writes the
        // world, the player sidecar and the explored map together. In a net
        // session the callback still runs `Player.SavePlayer` (`:6616`) but
        // SKIPS the world write and its sound (`:6620-6622`; L6-2); a Host
        // already wrote the world above, so its `item` flag stays false and
        // no sound 10 plays (A09-0023).
        // `Rain.ClearRain` (`WorldGen.cs:6618`, g67b `5c9398ea` fold): the
        // C# deactivates every drop between the player save and the world
        // write. It touches only the visual `Main.rain[]` field — the event
        // triple (`raining`/`rainTime`/`maxRaining`) is untouched, so the
        // save funnel below still snapshots the live event.
        self.rain.clear_rain();
        if single {
            self.save_world();
        } else {
            // `Player.InternalSavePlayer` (`Player.cs:55423-55424`): the
            // achievement file and the explored map still save for a net
            // client; the `.plr` write is `Player.SavePlayer`'s own half.
            // The `.trplayer`/world sidecars ride the skipped world write.
            // a20-001: the C# order is achievements -> map -> `.plr`.
            self.achievements.save();
            self.save_map();
            self.save_player_plr();
        }
        // `Player.ClearPlayerTempInfo` (`Player.cs:55750-55758`, called at
        // `WorldGen.cs:6617`): the held cursor item, the reforge slot, the
        // creative sacrifice slot and the fake cursor item return to air, so
        // nothing survives onto the menu / next world (L6-12).
        self.clear_player_temp_info();
        // `WorldGen.cs:6622`: `SoundEngine.PlaySound(10)` after the world write
        // — the net arm never plays it (L6-2).
        if single {
            self.audio.play_menu("Menu_Open");
        }
        // `WorldGen.cs:6624-6625`: both fast-forward flags drop.
        self.world.fast_forward_to_dawn = false;
        self.world.fast_forward_to_dusk = false;
        // `WorldGen.cs:6627`: `Main.QueueMainThreadAction(Main.ClearVisualPostProcessEffects)`
        // — the full `Main.ClearVisualPostProcessEffects` (`Main.cs:53515-53653`)
        // runs on the return to the menu (c3665/c3666/c3667): filters off,
        // slime triple zeroed, party/lantern/sandstorm/credits/rain/seed flags
        // cleared, with NO `Main.rand` draw. The saved world above already
        // snapshotted the live event, so `DrawMenu`'s
        // `menuMode <= 1 && slimeRain -> StopSlimeRain()` (`Main.cs:49562-49565`)
        // sees `slimeRain == false` and never runs.
        self.clear_visual_post_process_effects();
        // `WorldGen.cs:6628`: `Main.menuMode = 0` — back to the main menu
        // (`Main.gameMenu` stays true; the port's `menu.is_some()` is that
        // flag, `frame.rs:256`).
        if self.menu.is_none() {
            self.menu = Some(crate::menu::Menu::new(
                self.settings.clone(),
                self.player_name.clone(),
            ));
        }
    }

    /// `Main.ClearVisualPostProcessEffects` (`Main.cs:53515-53653`), queued
    /// by `SaveAndQuitCallBack` (`WorldGen.cs:6627`) and `JustQuit` (`:6598`)
    /// and drained by `ConsumeAllMainThreadActions` in `Main.Update` before
    /// the next `Draw` (so it runs ahead of `DrawMenu`'s
    /// `menuMode <= 1 && slimeRain -> StopSlimeRain()` gate, `Main.cs:49562`).
    /// No RNG: every reset is a plain field clear.
    fn clear_visual_post_process_effects(&mut self) {
        // `Main.cs:53515-53634`: every active scene filter/sky/overlay
        // deactivates. The port's board carries the M1 subset; the
        // tower/monolith/MoonLord/test rows have no activation reader.
        for id in tr_core::scene::FilterId::ALL {
            self.filter_driver.board.deactivate(id);
        }
        // `Main.cs:53635-53637`: `SkyManager.Instance["Ambience"].Deactivate()`
        // — the quit clear drops the ambience sky (any netMode), so it leaves
        // `_activeSkies` and stops drawing (c0143).
        self.ambience.deactivate();
        // `Main.cs:53643-53645`: the slime triple zeroes unconditionally.
        self.world.slime_rain = false;
        self.world.slime_rain_time = 0.0;
        self.world.slime_warning_time = 0;
        // `Main.cs:53646-53647`: `BirthdayParty.WorldClear` +
        // `LanternNight.WorldClear` (`BirthdayParty.cs:174-181`,
        // `LanternNight.cs:119-125`).
        crate::world_events::clear_visual_world_events(&mut self.world_events);
        // `Main.cs:53648`: `Sandstorm.WorldClear` (`Sandstorm.cs:27-30`).
        self.sandstorm.world_clear();
        self.world.sandstorm_happening = false;
        // `Main.cs:53649`: `CreditsRollEvent.Reset` (`CreditsRollEvent.cs:40-43`).
        self.world.credits_roll_remaining_time = 0;
        // `Main.cs:53650-53651`: `maxRaining = 0f; raining = false;`.
        self.rain.clear_raining_state();
        self.world.raining = false;
        self.world.max_raining = 0.0;
        // `Main.cs:53652`: `ClearWorldSeedFlags` (`Main.cs:53655-53673`) — the
        // classic seed flags drop (the micro seeds are a separate registry),
        // and the variant table follows (`registry::install_variant_flags`).
        self.world.seeds = tr_core::seeds::SeedFlags::none();
        // `Main.cs:53666-53672`: the micro-seed mirror bools
        // (`vampireSeed`..`noLightningSeed`, plus the derived
        // `Main.noSpidersSeed` at `:53672`) drop too. The port reads the six
        // off `world.micro_seeds`; the raw SecretSeed enables stay (the C#
        // clears the Main mirrors, not `SecretSeed.*.Enabled`).
        self.world.micro_seeds = tr_core::seeds::MicroSeedFlags::from(
            self.world.micro_seeds.bits()
                & !(tr_core::seeds::MicroSeedFlags::VAMPIRISM
                    | tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED
                    | tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS
                    | tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS
                    | tr_core::seeds::MicroSeedFlags::MORE_LIGHTNING
                    | tr_core::seeds::MicroSeedFlags::NO_LIGHTNING),
        );
        self.world.no_spiders_seed = false;
        crate::registry::install_variant_flags(crate::variants::SeedFlags::none());
    }

    /// `Player.ClearPlayerTempInfo` (`Player.cs:55750-55758`): `Main.mouseItem`,
    /// `Main.reforgeItem`, `Main.CreativeMenu.GetItemByIndex(0)`,
    /// `Main.guideItem` (`:55753`) and `FakeCursorItem` turn to air;
    /// `CraftingRequests.Clear()` has no port store. L6-12.
    pub(crate) fn clear_player_temp_info(&mut self) {
        self.mouse_item = crate::item::EMPTY_SLOT;
        self.mouse_favorited = false;
        self.reforge_slot = crate::item::EMPTY_SLOT;
        self.reforge_favorite = false;
        self.journey.sacrifice = crate::item::EMPTY_SLOT;
        self.guide_item = crate::item::EMPTY_SLOT;
        self.fake_cursor.reset();
    }

    /// `WorldGen.JustQuit` (`WorldGen.cs:6573-6608`) — exit the world WITHOUT
    /// saving — the `/quit` debug chat command (`ToolkitDebugCommands.cs:
    /// 232-237`, `CommandRequirement.Client`: single-player or a net client)
    /// is the ONLY vanilla caller; the port's F3 debug panel is the chat
    /// dispatcher's stand-in (the S1-E-29 recorded deviation), so the World
    /// tab's quit row drives this. The C# body in C# order: the inline
    /// `StopWaterfallAmbienceAudio` pair (`:6577-6578`), the invasion reset
    /// (`:6583-6586`), the mode-10/gameMenu/Disconnect/netMode-0 block
    /// (`:6587-6591` — the port's `net_disconnect` drop shape), the tracked
    /// stop (`:6592`), the fast-forward clears (`:6595-6596`), then the
    /// single-player arm's `GoToWorldSelect` + the player-position reset
    /// (`:6599-6603`) or the multiplayer arm's mode 0 (`:6606`).
    /// `CaptureInterface.ResetFocus`/`StopPlayTimer`/`UpdateTimeRate` are
    /// engine-side (not modelled — the port keeps no play timer and the
    /// frame's listener flip covers the menu transition);
    /// `ClearVisualPostProcessEffects` is modelled below (the full clear,
    /// c3666/c3669).
    // The only production caller is the F3 debug panel's quit row (the
    // `debug` feature, OFF by default); the test module exercises it in
    // every build. The allow keeps the default build warning-clean
    // (the g24 `7ca8b087` fold, kept by the quit-stop keep-one).
    // every build. The allow keeps the default build warning-clean.
    #[allow(dead_code)]
    pub(crate) fn just_quit(&mut self) {
        // `WorldGen.cs:6577-6578`: the inlined 34/35 sentinel pair (the
        // `StopWaterfallAmbienceAudio` body, `:6635-6645`).
        self.audio.stop_waterfall_ambience();
        // `WorldGen.cs:6583-6586`: the invasion bar resets.
        self.invasion_progress = -1;
        self.invasion_progress_display_left = 0;
        self.invasion_progress_alpha = 0.0;
        self.invasion_progress_icon = 0;
        // `WorldGen.cs:6587`: `flag = Main.netMode == 0` — read BEFORE the
        // netMode drop, so a client quit takes the main-menu arm.
        let single = matches!(self.net, crate::app::NetRole::Off);
        // A09-0023: `Main.cs:6046-6050` — the Host & Play server started with
        // `-autoshutdown` (`:53362`) saves the world once the host client
        // disconnects (`Netplay.SaveOnServerExit = true`, `Netplay.cs:101`,
        // `:409-430`). `NetRole::Host` folds that server, so a host quit writes
        // the world (world-only: `save_world` skips the toon trio for Host);
        // single-player's `JustQuit` still saves no world (`:6573-6608`).
        if matches!(self.net, crate::app::NetRole::Host(_)) {
            self.save_world();
        }
        // `WorldGen.cs:6590-6591`: `Netplay.Disconnect = true; Main.netMode
        // = 0` — the port's role drop (the `net_disconnect` shape, without
        // its reason banner: the C# quit shows none).
        self.net_dropped = true;
        self.net_state = crate::net::client_state::NOT_CONNECTED;
        self.remote_players.clear();
        self.local_id = 0;
        self.net = crate::app::NetRole::Off;
        // `WorldGen.cs:6592`: `SoundEngine.StopTrackedSounds()`.
        self.audio.stop_tracked_sounds();
        // `WorldGen.cs:6595-6596`: both fast-forward flags drop.
        self.world.fast_forward_to_dawn = false;
        self.world.fast_forward_to_dusk = false;
        // a13-save-03-5 / c3666 / c3669 — `JustQuit` queues
        // `Main.ClearVisualPostProcessEffects` (`WorldGen.cs:6598`, same as
        // `SaveAndQuitCallBack:6627`): the full clear (filters, slime trip
        // zeroed, party/lantern/sandstorm/credits/rain/seed flags) runs BEFORE
        // the menu arm, so the just_quit landing never keeps slime rain up.
        self.clear_visual_post_process_effects();
        if single {
            // `WorldGen.cs:6601`: `Main.GoToWorldSelect()` (`Main.cs:
            // 49515-49524`: menuMode 888 + the world-select UIState) — the
            // port's front-screen hop re-lists the worlds.
            self.enter_front(crate::app::flow::FrontScreen::WorldSelect);
            // `WorldGen.cs:6602`: the local player parks at the origin.
            if let Some(p) = self.player.as_mut() {
                p.x = 0.0;
                p.y = 0.0;
            }
        } else {
            // `WorldGen.cs:6606`: `Main.menuMode = 0` — the main menu.
            if self.menu.is_none() {
                self.menu = Some(crate::menu::Menu::new(
                    self.settings.clone(),
                    self.player_name.clone(),
                ));
            }
        }
    }

    /// `MapHelper.SaveMap` (`MapHelper.cs:3031`): write `<world>.map` next to the
    /// world. Gated on `Main.mapEnabled` (`MapHelper.cs:3033`).
    ///
    /// D4-A1: the vanilla path is per-player — `InternalSaveMap`
    /// (`MapHelper.cs:3054-3064`) takes `playerPath[..-4]` (the `.plr` stem,
    /// `TryCreatingDirectory`s it, and writes
    /// `<that folder>/ActiveWorldFileData.MapFileName.map`. The port used to
    /// always write `<world>.map` beside the `.trwld`, so a retail-named world
    /// never produced the per-player file the C# load side reads first.
    /// `MapHelper.SaveMap` (`MapHelper.cs:3031`): write the explored map into
    /// the ACTIVE player's folder (`WorldMap.TryGetMapPath`, `WorldMap.cs:
    /// 234-243` — K5-7), and — like `Player.InternalSaveMap`'s
    /// empty-`playerPathName` early return (`Player.cs:55762-55765`) — write
    /// nothing when no `.plr` is parked (`play_player == None`). Gated on
    /// `Main.mapEnabled` (`MapHelper.cs:3033`). A07-0182: the save goes through
    /// `WorldMap::save_map`, which increments the in-memory
    /// `Main.MapFileMetadata` revision (no read of the existing `.map`).
    pub(crate) fn save_map(&mut self) {
        if !self.settings.map_enabled {
            return;
        }
        let Some(map) = self.map.as_mut() else { return };
        // A09-0325 - `MapHelper.SaveMap`'s catch (`MapHelper.cs:3039-3047`):
        // a failed map write appends `DateTime.Now`, the error and a blank
        // line to `client-crashlog.txt` (the `WorldMap.Load` catch twin).
        let crash_log = |e: &std::io::Error| {
            let msg = format!("MapHelper.SaveMap: {e}");
            let entry = crate::crash_log_entry(crate::crash_log_now_unix_secs(), &msg);
            let _ = crate::append_crash_log(
                std::path::Path::new("client-crashlog.txt"),
                &entry,
            );
        };
        match self.play_player.as_deref() {
            Some(player) => {
                // D4-A1: `InternalSaveMap` (`MapHelper.cs:3054-3064`):
                // `playerPath[..-4]` (the `.plr` stem folder) +
                // `ActiveWorldFileData.MapFileName.map`.
                let folder = player.with_extension("");
                let name = tr_core::map::map_file_name(
                    self.world.world_id,
                    self.world.generator_version,
                    &self.world.unique_id,
                );
                if let Err(e) = std::fs::create_dir_all(&folder) {
                    log::warn!("map folder create failed: {e}");
                }
                let vanilla = folder.join(format!("{name}.map"));
                // C0712: one revision bump per `save_map` call, like the single
                // C# `MapHelper.SaveMap` -> `IncrementAndWrite` (`MapHelper.cs:
                // 3039`, `:3079`). The vanilla write increments the in-memory
                // metadata once; the port-only K5-7 world-stem carrier below is
                // then a byte copy of that freshly written file (same revision,
                // same favourite bit) instead of a second `save_map` call that
                // bumped the counter again.
                let vanilla_ok = match map.save_map(&self.world, &vanilla) {
                    Ok(()) => true,
                    Err(e) => {
                        log::warn!("map save failed: {e}");
                        crash_log(&e);
                        false
                    }
                };
                // K5-7: the listing cannot parse the v6 ids from its 8 KiB
                // header slice, so the world-stem sidecar is also written as
                // the `has_been_played` carrier (documented port stand-in).
                let stem = persist::map_path_for_player(&self.world_path, player);
                if stem != vanilla {
                    if vanilla_ok {
                        tr_core::save::remove_read_only(&stem);
                        if let Err(e) = std::fs::copy(&vanilla, &stem) {
                            log::warn!("map save failed: {e}");
                            crash_log(&e);
                        }
                    } else if let Err(e) = map.save_map(&self.world, &stem) {
                        log::warn!("map save failed: {e}");
                        crash_log(&e);
                    }
                }
            }
            // No parked character: C# `Player.InternalSaveMap` returns on an
            // empty `playerPathName` (`Player.cs:55762-55765`) — no map write.
            None => {}
        }
    }

    /// `MapHelper.LoadMap`: load the explored map at world load. The wiped-map
    /// symptom (the map resetting on every restart) came from never calling this.
    pub(crate) fn load_map(&mut self) {
        if !self.settings.map_enabled {
            return;
        }
        let Some(m) = self.map.as_mut() else { return };
        // D4-A2 / K5-7: `WorldMap.TryGetMapPath` (`WorldMap.cs:234-243`) reads
        // the map from the ACTIVE PLAYER's folder under the C#
        // `WorldFileData.MapFileName` (numeric `WorldId`, or the `UniqueId`
        // GUID for `UseGuidAsMapName` worlds, with the `<WorldId>.map`
        // fallback when the GUID file is absent). This is the PRIMARY name; the
        // port's K5-7 stem sidecar and the legacy shared `<world>.map` are the
        // fallbacks for pre-K5-7 saves. The C# only falls back when the
        // candidate is ABSENT (`FileUtilities.Exists`), so an existing corrupt
        // primary is `.bad`-copied by `Map::load` rather than silently skipped.
        if let Some(player) = self.play_player.as_deref() {
            let candidates = tr_core::map::vanilla_map_paths(
                player,
                self.world.world_id,
                self.world.generator_version,
                &self.world.unique_id,
            );
            for candidate in &candidates {
                // The second candidate is the GUID-name fallback and only
                // applies when the first is absent (`FileUtilities.Exists`).
                if !candidate.exists() {
                    continue;
                }
                if m.load(&self.world, candidate) {
                    log::info!("map: loaded {}", candidate.display());
                }
                // `TryGetMapPath` returned this path: a corrupt file becomes
                // `<path>.bad` inside `Map::load`; do not fall through.
                return;
            }
            let path = persist::map_path_for_player(&self.world_path, player);
            if m.load(&self.world, &path) {
                log::info!("map: loaded {}", path.display());
                return;
            }
        }
        let path = persist::map_path(&self.world_path);
        if m.load(&self.world, &path) {
            log::info!("map: loaded {}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    // W4-f39 census witness (written-not-run, code-only lane): the
    // menu-return StopSlimeRain (Main.cs:49562-49565).
    #[path = "../../saveglue_w4_f39.rs"]
    mod saveglue_w4_f39;

    use super::*;
    use crate::app::WorldSections;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::craft::WorldChest;
    use crate::item::ItemSlot;
    use crate::registry;
    use crate::test_world_helpers::{build_furnished_room, ground};
    use tr_core::World;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A per-test scratch dir under the system temp dir (the shared
    /// `test_world_helpers` helper — unique per pid + test name, so parallel
    /// gates in sibling worktrees never share a path).
    fn scratch(name: &str) -> std::path::PathBuf {
        crate::test_world_helpers::test_scratch(&format!("saveglue-p7-{name}"))
    }

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    /// A 2×2 anchor tile at the corner with the style-0 frames (`chest.rs`'s
    /// fixture shape: the 0/18 corners of `Chest.cs`'s frame layout).
    fn put_anchor(world: &mut World, x: i32, y: i32, kind: u16) {
        for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
            let i = world.index(x + dx, y + dy);
            world.tiles[i] = Tile {
                kind,
                frame_x: if dx == 1 { 18 } else { 0 },
                frame_y: if dy == 1 { 18 } else { 0 },
                ..Default::default()
            };
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
    }

    /// A world that can carry every section: the ground, a chest quad, a sign
    /// tile, an item frame and a kite anchor on the surface, a pressure-plate
    /// point, and one furnished room for a town NPC's home.
    fn section_world() -> World {
        let mut w = ground();
        put_anchor(&mut w, 20, 20, 21); // chest — `Main.tileContainer`
        put_anchor(&mut w, 30, 20, 55); // sign tile
        put_anchor(&mut w, 40, 20, 395); // item frame (TE)
        put_anchor(&mut w, 50, 20, 723); // kite anchor (TE)
        build_furnished_room(&mut w, 60, 100, 12, 9);
        w
    }

    /// A full-live-state App over [`section_world`]: every App-owned section's
    /// source has content, so no save lane can be empty by accident.
    fn stocked_app() -> App {
        let world = section_world();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = world;
        // Chests: one named, stocked chest with a non-default slot count.
        app.world_chests = vec![WorldChest {
            tile: (20, 20),
            slots: vec![slot(9, 6), slot(71, 3)],
            name: "Loot".into(),
            max_items: 20,
            ..Default::default()
        }];
        // NPCs: a housed Merchant and a homeless Nurse (the re-validation's
        // two arms), both named, one carrying the shimmer payload.
        let mut merchant = crate::npc::Npc::new(
            crate::npc::NpcKind::Merchant,
            65.0 * 16.0,
            130.0 * 16.0,
            1,
            0.0,
        );
        merchant.given_name = "Hal".into();
        merchant.home = Some((65, 105));
        merchant.variation_index = 3;
        let mut nurse =
            crate::npc::Npc::new(crate::npc::NpcKind::Nurse, 70.0 * 16.0, 90.0 * 16.0, 1, 0.0);
        nurse.given_name = "Nurse".into();
        nurse.home = None; // homeless
        nurse.homeless = true; // `NPC.homeless` (`SaveNPCs:1750`) is its own flag
        nurse.homeless_despawn = true;
        app.npcs = vec![merchant, nurse];
        app.shimmered_npcs.set_shimmered(17, true);
        app.town_rooms.set_room(17, 65, 105);
        // Signs (world state) and pressure plates.
        app.world.signs = vec![Some(tr_core::wld::sections::WldSign {
            text: "hello".into(),
            x: 30,
            y: 20,
        })];
        app.world.pressure_plates = vec![tr_core::wld::sections::WldPressurePlate { x: 33, y: 21 }];
        // Tile entities: the item frame's item and the kite anchor's item type.
        let frame_id = app
            .world
            .tile_entities
            .place(
                &app.world.clone(),
                tr_core::tile_entities::TeKind::ItemFrame,
                40,
                20,
            )
            .expect("the item frame anchor is valid");
        app.world.tile_entities.set_item(
            frame_id,
            Some(tr_core::tile_entities::TeItem {
                kind: 9,
                prefix: 0,
                stack: 1,
            }),
        );
        let world_for_te = app.world.clone();
        app.world
            .tile_entities
            .place(
                &world_for_te,
                tr_core::tile_entities::TeKind::KiteAnchor,
                50,
                20,
            )
            .expect("the kite anchor is valid");
        // Bestiary: all three halves.
        app.bestiary.kills.set_kill_count_directly("BlueSlime", 7);
        app.bestiary.set_was_seen_directly("GreenSlime");
        app.bestiary.set_was_chat_with_directly("Pinky");
        // Creative powers: the toggle and the slider.
        app.creative_powers.set(
            crate::creative::PowerId::FreezeTime,
            crate::creative::PowerState::Toggle(true),
        );
        app.creative_powers.set(
            crate::creative::PowerId::TimeRate,
            crate::creative::PowerState::Slider(12.0),
        );
        // The weather freezes + the difficulty strength ride the section too
        // (W4-c24 phase 4): the rain freeze on, the wind freeze off, the
        // difficulty at the x1 seam (cache 0.33 → strength 1.0).
        app.creative_powers.set(
            crate::creative::PowerId::FreezeRain,
            crate::creative::PowerState::Toggle(true),
        );
        app.creative_powers.set(
            crate::creative::PowerId::Difficulty,
            crate::creative::PowerState::Slider(1.0),
        );
        app
    }

    /// The live books' tile entities as `(kind, x, y)` triples in id order —
    /// the ids themselves are reassigned on load (`LoadTileEntities:3377`,
    /// the id write at `:3385`),
    /// so they are not a persisted field.
    fn te_triples(app: &App) -> Vec<(tr_core::tile_entities::TeKind, i16, i16)> {
        app.world
            .tile_entities
            .live_entities()
            .map(|e| (e.kind, e.x, e.y))
            .collect()
    }

    #[test]
    fn test_DW_7_1_a_full_world_round_trips_every_section() {
        // DW-7.1: synthesize a full `World` + App state, write it as a `.wld`,
        // reload, and assert every persisted field is equal — all eleven
        // sections exercised (chests/signs/NPCs/TEs/plates/town rooms/bestiary/
        // creative powers beside the header, flags and tiles).
        let dir = scratch("round-trip");
        let path = dir.join("full.wld");
        let mut app = stocked_app();
        app.world_path = path.clone();
        app.save_world();

        let loaded = tr_core::wld::load_with_sections(&path).expect("the saved file reads back");
        let sections = loaded.sections;
        // --- chests (section 4): the file's records are the live store -----
        let chests = crate::chest::from_wld(&sections.chests);
        assert_eq!(chests.len(), 1, "one live chest in, one record out");
        assert_eq!(chests[0].tile, (20, 20));
        assert_eq!(chests[0].name, "Loot");
        assert_eq!(chests[0].max_items, 20);
        assert_eq!(chests[0].slots[0], slot(9, 6));
        assert_eq!(chests[0].slots[1], slot(71, 3));
        assert_eq!(chests[0].slots.len(), 20, "`maxItems` real slots on load");
        // --- signs (section 5): the text and its tile ----------------------
        assert_eq!(
            sections.signs,
            vec![tr_core::wld::sections::WldSign {
                text: "hello".into(),
                x: 30,
                y: 20
            }]
        );
        // The world-state halves are the app's load job (`load_world`), so
        // call them the way the startup does and compare the store.
        let mut world = loaded.world;
        tr_core::wld::sections::signs::apply_loaded(&mut world, &sections.signs);
        assert_eq!(
            tr_core::wld::sections::signs::from_world(&world),
            sections.signs,
            "applied on load"
        );
        tr_core::wld::sections::pressure_plates::apply_loaded(
            &mut world,
            &sections.pressure_plates,
        );
        assert_eq!(world.pressure_plates, sections.pressure_plates);
        // --- NPCs (section 6): both records, the town rooms, the bitmap ----
        assert_eq!(sections.npcs.town.len(), 2, "both town NPCs");
        assert_eq!(sections.npcs.shimmered, vec![17], "the shimmer truth index");
        assert_eq!(sections.npcs.town[0].given_name, "Hal");
        assert_eq!(
            (sections.npcs.town[0].home_x, sections.npcs.town[0].home_y),
            (65, 105)
        );
        assert_eq!(sections.npcs.town[1].given_name, "Nurse");
        assert!(
            sections.npcs.town[1].homeless,
            "the homeless record says so"
        );
        assert!(sections.npcs.town[1].homeless_despawn);
        assert_eq!(
            sections.town_rooms,
            app.town_rooms.to_wld_rooms(),
            "the stored room rides section 9"
        );
        let npcs = crate::npc::from_wld(&sections.npcs);
        assert_eq!(npcs.len(), 2);
        assert_eq!(npcs[0].given_name, "Hal");
        assert_eq!(npcs[0].home, Some((65, 105)), "the room still fits");
        assert_eq!(npcs[0].variation_index, 3);
        assert_eq!(npcs[1].home, None, "the homeless record stays homeless");
        // --- tile entities (section 7): both payloads ----------------------
        assert_eq!(
            sections.tile_entities.len(),
            2,
            "the two entities survive the removal pass"
        );
        let kinds: Vec<u8> = sections.tile_entities.iter().map(|e| e.ty).collect();
        assert!(kinds.contains(&(tr_core::tile_entities::TeKind::ItemFrame as u8)));
        assert!(kinds.contains(&(tr_core::tile_entities::TeKind::KiteAnchor as u8)));
        // Rebase on a world WITHOUT tile entities (the load rebuilds the
        // books, `apply_loaded` -> `TileEntity.Clear()`), so a no-op load
        // cannot pass by keeping the stocked pair, then compare the payloads
        // too — `SaveTileEntities:3371`/`LoadTileEntities:3384` round-trip
        // each `TileEntity.Write`/`Read` extra data, not just (kind, x, y).
        let mut reloaded = stocked_app();
        reloaded.world.tile_entities = tr_core::tile_entities::TileEntities::default();
        tr_core::wld::sections::tile_entities::apply_loaded(
            &mut reloaded.world,
            &sections.tile_entities,
        );
        assert_eq!(
            te_triples(&reloaded),
            te_triples(&app),
            "the anchored pair is restored by the load, not kept from the fixture"
        );
        let frame = reloaded
            .world
            .tile_entities
            .get_at(40, 20)
            .expect("the item frame lands back at its anchor");
        assert_eq!(frame.kind, tr_core::tile_entities::TeKind::ItemFrame);
        assert_eq!(
            frame.data,
            tr_core::tile_entities::TeData::Item(Some(tr_core::tile_entities::TeItem {
                kind: 9,
                prefix: 0,
                stack: 1,
            })),
            "the item frame's item payload survives the round-trip"
        );
        let kite = reloaded
            .world
            .tile_entities
            .get_at(50, 20)
            .expect("the kite anchor lands back at its anchor");
        assert_eq!(kite.kind, tr_core::tile_entities::TeKind::KiteAnchor);
        assert_eq!(
            kite.data,
            tr_core::tile_entities::TeData::Anchor(0),
            "the kite anchor's payload survives the round-trip"
        );
        // --- pressure plates (section 8) ----------------------------------
        assert_eq!(
            sections.pressure_plates,
            vec![tr_core::wld::sections::WldPressurePlate { x: 33, y: 21 }]
        );
        assert_eq!(world.pressure_plates, sections.pressure_plates);
        // --- bestiary (section 10): kills, sights and chats ----------------
        assert_eq!(sections.bestiary.kills, vec![("BlueSlime".to_string(), 7)]);
        assert_eq!(sections.bestiary.sights, vec!["GreenSlime".to_string()]);
        assert_eq!(sections.bestiary.chats, vec!["Pinky".to_string()]);
        // --- creative powers (section 11): the toggle + the slider cache ---
        let by_id = |id: u16| {
            sections
                .creative_powers
                .records
                .iter()
                .find(|(i, _)| *i == id)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(
            by_id(0),
            Some(tr_core::wld::sections::WldCreativeValue::Bool(true)),
            "the freeze toggle"
        );
        assert_eq!(
            by_id(8),
            Some(tr_core::wld::sections::WldCreativeValue::F32(11.0 / 23.0)),
            "the raw cache is written verbatim (c5074): Slider(12.0) set
             directly keeps the canonical inverse 11/23 (x12)"
        );
        assert_eq!(
            by_id(13),
            Some(tr_core::wld::sections::WldCreativeValue::Bool(false)),
            "the biome-spread freeze"
        );
        // The weather freezes + the difficulty strength (W4-c24 phase 4).
        assert_eq!(
            by_id(9),
            Some(tr_core::wld::sections::WldCreativeValue::Bool(true)),
            "the rain freeze"
        );
        assert_eq!(
            by_id(10),
            Some(tr_core::wld::sections::WldCreativeValue::Bool(false)),
            "the wind freeze"
        );
        assert_eq!(
            by_id(12),
            Some(tr_core::wld::sections::WldCreativeValue::F32(0.33)),
            "the raw cache verbatim: Slider(1.0) set directly keeps the
             canonical inverse 0.33 (the segment seam)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_DW_7_3_a_wld_save_writes_every_section_and_increments_the_revision() {
        // DW-7.3: a `.wld`-loaded world survives autosave/F9/quit without the
        // "not saving" log — the save writes the file, and `FileMetadata`'s
        // revision counter increments as vanilla's `IncrementAndWrite` does.
        let dir = scratch("revision");
        let path = dir.join("auto.wld");
        let mut app = stocked_app();
        app.world_path = path.clone();
        app.save_world();
        assert!(path.exists(), "the first save wrote the world file");

        let first = std::fs::read(&path).expect("read back");
        let table = tr_core::wld::SectionTable::open(&first).expect("opens");
        assert_eq!(table.metadata().revision, 1, "a first save starts at 1");
        assert_eq!(table.metadata().ty, 2, "FileType.World");
        // The written sections hold the live state (the autosave path saved
        // them, not just the header/tiles).
        let sections = tr_core::wld::load_sections(&table).expect("walks its sections");
        assert_eq!(sections.chests.len(), 1);
        assert_eq!(sections.npcs.town.len(), 2);
        assert_eq!(sections.signs.len(), 1);
        assert_eq!(sections.tile_entities.len(), 2);

        // The second save (F9) writes the same state with the revision bumped
        // and LastPlayed re-stamped (`SaveWorldFlags:1268` writes
        // `DateTime.UtcNow.ToBinary()` on every save, called at `:1251`, W4-c43) — the two
        // wall-moving fields are the metadata revision (bytes 12..16) and
        // the flags block's LastPlayed long; everything else is identical.
        app.save_world();
        let second = std::fs::read(&path).expect("read back");
        let table2 = tr_core::wld::SectionTable::open(&second).expect("opens");
        assert_eq!(table2.metadata().revision, 2, "increments per save");
        let first_loaded = tr_core::wld::parse(&first).expect("first parses");
        let second_loaded = tr_core::wld::parse(&second).expect("second parses");
        assert!(
            second_loaded.last_played >= first_loaded.last_played,
            "LastPlayed re-stamps at save time"
        );
        assert_ne!(
            second_loaded.last_played & (0x4000_0000_0000_0000u64 as i64),
            0,
            "the stamp carries the Utc kind bit"
        );
        // Locate the LastPlayed slot in the flags block by its own bytes and
        // pin it as the only moved field past the metadata head.
        let at = second
            .windows(8)
            .position(|w| w == second_loaded.last_played.to_le_bytes())
            .expect("the LastPlayed long is in the file");
        let mut normalized = second.clone();
        normalized[12..16].copy_from_slice(&first[12..16]); // the revision
        normalized[at..at + 8].copy_from_slice(&first_loaded.last_played.to_le_bytes());
        assert_eq!(
            normalized[24..],
            first[24..],
            "the revision and LastPlayed are the only things that moved"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_world_saves_every_section_at_its_empty_encoding() {
        // The dirty arm of DW-7.1: a world with zero chests/NPCs/signs/TEs and
        // default state saves its empty sections and reads them back as the
        // defaults — no section claims a record it did not write.
        let dir = scratch("empty");
        let path = dir.join("empty.wld");
        let mut app = flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.save_world();
        let loaded = tr_core::wld::load_with_sections(&path).expect("the empty world writes");
        assert!(loaded.sections.chests.is_empty(), "no chests");
        assert!(loaded.sections.signs.is_empty(), "no signs");
        assert!(loaded.sections.npcs.town.is_empty(), "no town NPCs");
        assert!(
            loaded.sections.npcs.shimmered.is_empty(),
            "no shimmered NPCs"
        );
        assert!(loaded.sections.tile_entities.is_empty(), "no tile entities");
        assert!(loaded.sections.pressure_plates.is_empty(), "no plates");
        assert!(loaded.sections.town_rooms.is_empty(), "no town rooms");
        assert!(loaded.sections.bestiary.is_empty(), "no bestiary state");
        // The creative section is never empty in the port: the registry holds
        // the six per-world powers at their defaults, and the C# writes every
        // `IPersistentPerWorldContent` power regardless (`SaveToWorld:127-136`).
        let ids: Vec<u16> = loaded
            .sections
            .creative_powers
            .records
            .iter()
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(ids, [0, 8, 9, 10, 12, 13], "the six per-world powers, ascending");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_pointer_table_is_rejected_instead_of_defaulted() {
        // `LoadWorld_Version2` dereferences `positions[6]`/`[7]`/`[8]`/`[9]`/
        // `[10]` behind the v116/170/189/210/220 gates and compares
        // `reader.BaseStream.Position` with each one (`WorldFile.cs:1822-1876`,
        // and `:1841-1855` for `positions[7]`/`[8]` right after the
        // tile-entity/pressure-plate/TownManager loads).
        // A file whose section table stops early therefore indexes past the
        // end of `positions` — an `IndexOutOfRangeException` that the outer
        // `LoadWorld` catches into a failed load (`WorldFile.cs:789`). It is
        // never a lenient walk that leaves the absent sections at their
        // defaults: a section may only be "missing" when the *version gate*
        // skips it, and the table must always be long enough for every pointer
        // that version dereferences (`load_sections_impl`, `wld/mod.rs:907-925`).
        //
        // Built from the port's own v329 output with the table truncated to
        // six pointers and the bodies past the NPCs section dropped, then
        // handed to the app's load entry: `load_with_sections` must REFUSE it.
        // (The legal defaults case — a well-formed table whose sections were
        // written empty — stays pinned by
        // `an_empty_world_saves_every_section_at_its_empty_encoding`, and the
        // version-gated "not read at all" case by `wld/mod.rs`.)
        let dir = scratch("short-table");
        let world = World::new("Legacy".into(), 8, 6);
        let buf = tr_core::wld::to_bytes(&world, &SectionData::default(), 1).expect("writes");
        // `pointers[i]` is section i's end offset, in the prologue's table at
        // `26 + 4 * i` (4 version + 20 metadata + 2 count).
        let pointer = |i: usize| {
            u32::from_le_bytes(buf[26 + 4 * i..26 + 4 * i + 4].try_into().unwrap()) as usize
        };
        const KEEP: usize = 6; // header, tiles, chests, signs, NPCs
        // The prologue, rebuilt with a six-pointer table: version + metadata +
        // the shorter pointer table + the importance bitmap the table's own
        // `pointers[0]` lands on. In the modern buffer the bitmap sits after
        // the 44-byte eleven-pointer table (`26 + 44 .. points[0]`).
        const TABLE: usize = 26 + 4 * 11; // the eleven-pointer table's extent
        let mut file = Vec::new();
        file.extend_from_slice(&buf[..24]); // version + FileMetadata
        file.extend_from_slice(&(KEEP as i16).to_le_bytes()); // the count
        let ptr_at = file.len();
        file.extend_from_slice(&[0u8; 4 * KEEP]); // the six pointer placeholders
        file.extend_from_slice(&buf[TABLE..pointer(0)]); // the importance bitmap
        // Bodies 1..=5 verbatim (world header through the NPCs), then the
        // footer.
        file.extend_from_slice(&buf[pointer(0)..pointer(KEEP - 1)]);
        // Every offset shifts down by the 20 pointer slots the shorter table
        // dropped (`4 * (11 - KEEP)`), so the section end offsets stay true.
        let shift = 4 * (11 - KEEP) as isize;
        for i in 0..KEEP {
            let at = ptr_at + 4 * i;
            let value = pointer(i) as isize - shift;
            file[at..at + 4].copy_from_slice(&(value as i32).to_le_bytes());
        }
        file.push(1); // the footer's leading `true`
        let name = b"Legacy";
        file.push(name.len() as u8);
        file.extend_from_slice(name);
        file.extend_from_slice(&0i32.to_le_bytes());

        let path = dir.join("short-table.wld");
        std::fs::write(&path, &file).expect("write the short-table file");
        // A v329 table needs pointer 10 (`sections::DEFS`); stopping at the
        // NPCs section means the walk's first v329 read (pointer 6, the tile
        // entities) is already past the table. The load fails there — the
        // town-rooms/bestiary/creative sections are never defaulted.
        let err = tr_core::wld::load_with_sections(&path)
            .expect_err("a v329 table short of its gated pointers is rejected, not defaulted");
        let err = format!("{err:#}");
        assert!(
            err.contains("6 pointers") && err.contains("tile entities"),
            "the load fails on the pointer the table lacks, got: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_DW_7_2_the_trwld_path_is_unchanged() {
        // DW-7.2: the native `.trwld` branch keeps its exact behaviour — the
        // world and its sidecar round-trip. Since W4-c43 the v18 tail's
        // LastPlayed is the save-time `UtcNow` stamp (`SaveWorldFlags:1268`,
        // called at `:1251`),
        // so a double-run pair is equal apart from that one long (the C# is
        // wall-clock-bearing there too); the pair is pinned with the stamp
        // normalized, strictly stronger than SHA256 equality for every other
        // byte. The branch's body is the pre-phase code verbatim; the only
        // changes are the `&mut self` receiver and the field rename (see the
        // discovery file's diff note).
        let dir = scratch("trwld");
        let path = dir.join("native.trwld");
        let mut app = stocked_app();
        app.world_path = path.clone();
        // A deterministic player so the sidecar's bytes are stable too.
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.save_world();
        let one = std::fs::read(&path).expect("world written");
        let sidecar_one = std::fs::read(crate::persist::player_path(&path))
            .expect("the .trplayer sidecar written");
        let stamp_one = app.world.last_played;
        app.save_world();
        let two = std::fs::read(&path).expect("world written");
        let sidecar_two = std::fs::read(crate::persist::player_path(&path))
            .expect("the .trplayer sidecar written");
        // Since v23 the file carries TWO wall-clock `LastPlayed` longs — the
        // fixed header's listing copy (`WorldFileData`/`SaveWorldFlags:1267-
        // 1268`, called at `:1251`) and the v18 identity block's — so normalise both, then demand
        // byte equality. The head's [107..115] sits 115 bytes before the tail
        // (the dungeon anchor, the packed variants block and the
        // banner-claimable section ride after it in `save.rs`'s writer order),
        // so the v18 stamp is not the file's final long.
        let claimable = app.banners.claimable_pairs().count();
        let stamp_at = last_played_offset(
            one.len(),
            // v24 dropped the dense variants block from the native file.
            0,
            claimable,
            creative_power_bytes(&app.creative_powers),
            angler_section_bytes(&app.world),
            v23_section_bytes(&app.world) + v28_side_bytes(&app),
        );
        assert_eq!(
            &one[stamp_at..stamp_at + 8],
            &stamp_one.to_le_bytes(),
            "the locator finds the first save's v18 LastPlayed long"
        );
        // v23 also writes the listing copy in the fixed header; normalise both
        // wall-clock longs (neither is a tile/world-body byte).
        let header_at = header_last_played_offset(app.world.name.len());
        assert_eq!(
            &one[header_at..header_at + 8],
            &stamp_one.to_le_bytes(),
            "the header listing LastPlayed long"
        );
        let mut two_norm = two.clone();
        two_norm[stamp_at..stamp_at + 8].copy_from_slice(&stamp_one.to_le_bytes());
        two_norm[header_at..header_at + 8].copy_from_slice(&stamp_one.to_le_bytes());
        assert_eq!(one, two_norm, "the world pair is byte-equal modulo LastPlayed");
        assert_eq!(sidecar_one, sidecar_two, "the sidecar pair is byte-equal");
        // The world round-trips through the native reader, and no `.wld`-only
        // write appeared beside it.
        let (world, native) = tr_core::save::load(&path).expect("reads back");
        assert_eq!(world.name, "t", "the `ground()` fixture world");
        // v28: the native `.trwld` keeps `chest.maxItems` (`WorldFile.cs:1680`),
        // the shimmered block A, the `homelessDespawn` flag, the town rooms
        // and the bestiary sight/chat sets.
        assert_eq!(native.chests[0].max_items, 20);
        assert_eq!(native.shimmered, vec![17]);
        assert!(native.npcs[1].homeless_despawn);
        assert_eq!(native.town_rooms, app.town_rooms.to_wld_rooms());
        assert_eq!(native.bestiary_sights, vec!["GreenSlime".to_string()]);
        assert_eq!(native.bestiary_chats, vec!["Pinky".to_string()]);
        assert!(
            !dir.join("native.wld").exists(),
            "no `.wld` beside a `.trwld`"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The quit paths' audio stops (the W4-g24/g73 quit-stop keep-one):
    /// `SaveAndQuit` (`WorldGen.cs:6650`/:6661) calls
    /// `StopWaterfallAmbienceAudio` then `StopTrackedSounds`; `JustQuit`
    /// (`:6577-6578`/:6592) inlines the same pair. Both drain the tracked
    /// pool; the sentinel-stop counter pins the immediate liquid-loop stop
    /// (the frame's ¼ s tick is NOT the seam under test).
    /// W4-g24 doc-sweep — the quit paths' audio stops: `SaveAndQuit`
    /// (`WorldGen.cs:6650`/:6661) calls `StopWaterfallAmbienceAudio` then
    /// `StopTrackedSounds`; `JustQuit` (`:6577-6578`/:6592) inlines the same
    /// pair. Both drain the tracked pool; the sentinel-stop counter pins
    /// the immediate liquid-loop stop (the frame's ¼ s tick is NOT the
    /// seam under test).
    #[test]
    fn w4_g24_the_quit_paths_stop_the_ambience_and_the_tracked_pool() {
        let style = crate::audio::menu_accept_style();
        // Save & Quit: the world write runs, then the menu reopens.
        let dir = scratch("quit-stop");
        let mut app = stocked_app();
        app.world_path = dir.join("native.trwld");
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.audio.insert_test_cue("menu_accept");
        let _ = app.audio.play_tracked_global(style.clone());
        assert_eq!(app.audio.tracked_count_for(&style), 1);
        app.save_and_quit();
        assert_eq!(app.audio.liquid_ambience_stop_count(), 1, "the :6650 stop");
        assert_eq!(app.audio.tracked_count_for(&style), 0, "the :6661 drain");
        assert!(app.menu.is_some(), "the main menu reopened");
        let _ = std::fs::remove_dir_all(&dir);
        // Just Quit (single-player): no save, the world-select hop, the
        // player parked at the origin (`:6602`).
        let mut app = stocked_app();
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.audio.insert_test_cue("menu_accept");
        let _ = app.audio.play_tracked_global(style.clone());
        app.world.fast_forward_to_dawn = true;
        app.just_quit();
        assert_eq!(app.audio.liquid_ambience_stop_count(), 1, "the :6577 pair");
        assert_eq!(app.audio.tracked_count_for(&style), 0, "the :6592 drain");
        assert!(matches!(
            app.front,
            Some(crate::app::flow::FrontScreen::WorldSelect)
        ), "GoToWorldSelect (:6601)");
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (0.0, 0.0), "the position reset (:6602)");
        assert!(!app.world.fast_forward_to_dawn, "the :6595 clear");
        assert!(matches!(app.net, crate::app::NetRole::Off), "netMode 0");
    }

    /// L6-2 — `WorldGen.SaveAndQuit`'s net arm (`WorldGen.cs:6655`):
    /// `bool item = Main.netMode == 0` is captured before the netMode drop; the
    /// callback (`:6616-6622`) still saves the player but SKIPS both
    /// `WorldFile.SaveWorld` and the post-save sound 10. That is the plain net
    /// client (`Main.netMode == 1`) only: A09-0023 — the Host & Play host is a
    /// netMode 1 client plus the `-autoshutdown` server that DOES write the
    /// world on exit (`Main.cs:6046-6050`), pinned by
    /// `a09_0023_host_exit_routes_write_the_world` below.
    #[test]
    fn l6_2_net_save_and_quit_skips_the_world_write_and_sound() {
        let dir = scratch("l6-2-mp");
        let path = dir.join("mp.trwld");
        let mut app = flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.player = None;
        // The callback's positive halves: achievements (`Player.cs:55423`) and
        // the explored map (`:55424`, `Main.mapEnabled` gated) still save.
        app.achievements.save_path = Some(dir.join("achievements.trdat"));
        app.settings.map_enabled = true;
        app.map = Some(crate::map::WorldMap::new(&app.world));
        // A parked `.plr` so `Player.InternalSaveMap` does not take its
        // empty-`playerPathName` early return (`Player.cs:55762-55765`).
        let player = dir.join("Players").join("Alice.plr");
        app.play_player = Some(player.clone());
        // A plain net client role (`Main.netMode == 1`), loopback only: `single`
        // is false and it is not the Host & Play host.
        let server = crate::net::Server::start(0, String::new()).expect("the host starts");
        app.net = crate::app::NetRole::Client(
            crate::net::Client::connect(server.addr()).expect("the client starts"),
        );
        let before = app.audio.played_count();
        app.save_and_quit();
        assert!(
            !path.exists(),
            "a client quit writes no world (WorldGen.cs:6620-6622)"
        );
        assert!(
            !crate::persist::player_path(&path).exists(),
            "the .trplayer sidecar rides the skipped world write"
        );
        assert!(
            dir.join("achievements.trdat").exists(),
            "`Achievements.Save` still runs for a net client (Player.cs:55423)"
        );
        assert!(
            tr_core::map::vanilla_map_paths(
                &player,
                app.world.world_id,
                app.world.generator_version,
                &app.world.unique_id,
            )
            .into_iter()
            .next()
            .expect("a vanilla path candidate")
            .exists(),
            "`InternalSaveMap` still runs for a net client (Player.cs:55424)"
        );
        assert!(
            player.exists(),
            "`Player.SavePlayer` still runs for a net client (:6616)"
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "only the pre-callback cue 11 plays, never the world-save 10"
        );
        assert!(
            matches!(app.net, crate::app::NetRole::Off),
            "netMode dropped (:6659)"
        );
        assert!(app.menu.is_some(), "the main menu reopens (:6628)");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0023 / `Main.cs:6046-6050` (`if (Netplay.SaveOnServerExit)
    /// WorldFile.SaveWorld();`), `Netplay.cs:101` (`SaveOnServerExit = true`),
    /// `:409-430` (host disconnect → autoshutdown), `Main.cs:53362`
    /// (`-autoshutdown`): the C# Host & Play server writes the world when the
    /// host client disconnects, while the host client's own `SaveAndQuit` arm
    /// (`netMode == 1`) saves only the player. The port folds client+server
    /// into `NetRole::Host`, so every host quit route (Save & Exit, JustQuit,
    /// window close) writes the world; the single-player JustQuit/window-close
    /// arms still write nothing (`WorldGen.cs:6573-6608`, `Main.cs:49184-49193`).
    #[test]
    fn a09_0023_host_exit_routes_write_the_world() {
        // --- Save & Exit (`save_and_quit`) as Host ---
        let dir = scratch("a09-0023-host");
        let path = dir.join("host.trwld");
        let mut app = flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.player = None;
        app.achievements.save_path = Some(dir.join("achievements.trdat"));
        app.settings.map_enabled = true;
        app.map = Some(crate::map::WorldMap::new(&app.world));
        let player = dir.join("Players").join("Alice.plr");
        app.play_player = Some(player.clone());
        app.net = crate::app::NetRole::Host(
            crate::net::Server::start(0, String::new()).expect("the host starts"),
        );
        let before = app.audio.played_count();
        app.save_and_quit();
        assert!(
            path.exists(),
            "Host & Play Save & Exit writes the world (SaveOnServerExit, Main.cs:6046-6050)"
        );
        assert!(
            !crate::persist::player_path(&path).exists(),
            "the host's server half is world-only; the .trplayer sidecar rides the skipped client world write"
        );
        assert!(
            dir.join("achievements.trdat").exists(),
            "the host client's Achievements.Save still runs (Player.cs:55423)"
        );
        assert!(
            tr_core::map::vanilla_map_paths(
                &player,
                app.world.world_id,
                app.world.generator_version,
                &app.world.unique_id,
            )
            .into_iter()
            .next()
            .expect("a vanilla path candidate")
            .exists(),
            "the host client's InternalSaveMap still runs (Player.cs:55424)"
        );
        assert!(
            player.exists(),
            "the host client's Player.SavePlayer still runs (:6616)"
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "a host client is netMode 1 in C#: only cue 11 plays, never the single-player world-save 10"
        );
        assert!(
            matches!(app.net, crate::app::NetRole::Off),
            "netMode dropped (:6659)"
        );
        assert!(app.menu.is_some(), "the main menu reopens (:6628)");
        let (world, _native) = tr_core::save::load(&path).expect("the host world reads back");
        assert_eq!(world.name, app.world.name, "the host's world body wrote");
        crate::test_world_helpers::remove_scratch(&dir);

        // --- JustQuit (`/quit`) as Host: the world is still written ---
        let dir = scratch("a09-0023-host-quit");
        let path = dir.join("host-quit.trwld");
        let mut app = flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.player = None;
        app.settings.map_enabled = false;
        app.achievements.save_path = Some(dir.join("achievements.trdat"));
        app.net = crate::app::NetRole::Host(
            crate::net::Server::start(0, String::new()).expect("the host starts"),
        );
        app.just_quit();
        assert!(
            path.exists(),
            "Host & Play /quit saves the world through the -autoshutdown server (Main.cs:6046-6050)"
        );
        assert!(
            !dir.join("achievements.trdat").exists(),
            "JustQuit never runs the save trio; only the host's world half writes"
        );
        assert!(
            matches!(app.net, crate::app::NetRole::Off),
            "netMode dropped (:6591)"
        );
        assert!(app.menu.is_some(), "the host quit lands on the main menu (:6606)");
        crate::test_world_helpers::remove_scratch(&dir);

        // --- CloseRequested (window close) in loop.rs saves the host world ---
        // The winit event loop cannot run in a unit test (no window), so the
        // CloseRequested arm is source-scanned (same style as the loop.rs
        // source witnesses): the host save sits between the settings save and
        // `event_loop.exit()`.
        let src = include_str!("loop.rs").replace("\r\n", "\n");
        let at = src
            .find("WindowEvent::CloseRequested => {")
            .expect("the CloseRequested arm exists");
        let arm = &src[at..at
            + src[at..]
                .find("WindowEvent::Resized(_size) => {")
                .expect("the next arm follows")];
        let host_gate = arm
            .find("matches!(self.net, crate::app::NetRole::Host(_))")
            .expect("CloseRequested gates the save on NetRole::Host");
        let save_at = arm[host_gate..]
            .find("self.save_world();")
            .map(|i| host_gate + i)
            .expect("CloseRequested writes the host world");
        assert!(
            save_at < arm.find("event_loop.exit()").expect("the exit call"),
            "the host world write precedes the exit"
        );
        assert_eq!(
            arm.matches("save_world()").count(),
            1,
            "only the Host arm saves in CloseRequested (a13-save-02-2 keeps single-player silent)"
        );
    }

    /// D4-A2 - `WorldMap.Load`/`TryGetMapPath` (`WorldMap.cs:177-243`): the
    /// port now attempts the vanilla per-player `.map`, not only its own
    /// world-adjacent sidecar for `.trwld` worlds.
    #[test]
    fn d4_a2_load_map_reads_the_vanilla_per_player_sidecar() {
        use tr_core::map::{color_table, MapTile};
        let dir = scratch("d4-a2-vanilla");
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.map_enabled = true;
        // A retail-named world (not `.trwld`): the old `is_native_trwld` gate
        // returned before ever attempting the vanilla `.map` (D4-A2).
        // `WorldMap.ClearEdges` walks the literal 40-tile border bands
        // (`WorldMap.cs:261-291`), so the map needs at least a 40x40 world;
        // the 8x8 flow fixture is below the border (the C# would throw into
        // `WorldMap.Load`'s catch, the port asserts).
        app.world = tr_core::World::new("flow".into(), 64, 64);
        app.world_path = dir.join("Imported.wld");
        app.world.world_id = 4242;
        app.world.generator_version = 0;
        let player = dir.join("Alice.plr");
        app.play_player = Some(player.clone());
        let (w, h) = (app.world.width as usize, app.world.height as usize);
        let t = color_table();
        let mut tiles = vec![MapTile::default(); w * h];
        tiles[0] = MapTile::create(t.tile_position + 1, 255, 0);
        let vanilla = tr_core::map::vanilla_map_paths(&player, 4242, 0, &app.world.unique_id)
            .into_iter()
            .next()
            .expect("a vanilla path candidate");
        std::fs::create_dir_all(vanilla.parent().unwrap()).unwrap();
        crate::map::save_map_file(&app.world, &tiles, &vanilla).unwrap();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        if let Some(m) = app.map.as_mut() {
            m.clear_map = false;
            m.load_map = false;
        }
        app.load_map();
        let loaded = app.map.as_ref().expect("the map stays owned");
        assert!(
            loaded.clear_map && loaded.load_map,
            "the per-player `.map` loaded and staged its upload, not the empty sidecar"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// D4-A1 - `MapHelper.InternalSaveMap` (`MapHelper.cs:3054-3064`): the
    /// save side writes the vanilla per-player `.map`
    /// (`playerPath[..-4]/MapFileName.map`), not only the world-adjacent
    /// `<world>.map` sidecar.
    #[test]
    fn d4_a1_save_map_writes_the_per_player_vanilla_path() {
        let dir = scratch("d4-a1-save");
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.map_enabled = true;
        app.world_path = dir.join("World.wld");
        app.world.world_id = 4242;
        app.world.generator_version = 0;
        let player = dir.join("Players").join("Alice.plr");
        app.play_player = Some(player.clone());
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.save_map();
        let expected =
            tr_core::map::vanilla_map_paths(&player, 4242, 0, &app.world.unique_id)
                .into_iter()
                .next()
                .expect("a vanilla path candidate");
        assert!(
            expected.exists(),
            "InternalSaveMap writes <player folder>/<MapFileName>.map"
        );
        assert_eq!(expected.file_name().unwrap().to_string_lossy(), "4242.map");
        // The player folder must hold exactly the vanilla per-player map plus
        // the port's K5-7 world-stem carrier (`persist::map_path_for_player`,
        // the `has_been_played` listing stand-in, documented deviation — the
        // C# `InternalSaveMap` writes only `<MapFileName>.map`,
        // `MapHelper.cs:3054-3064`). Enumerating the folder catches any extra
        // non-vanilla map write.
        let folder = player.with_extension("");
        let mut files: Vec<String> = std::fs::read_dir(&folder)
            .expect("the player folder exists")
            .map(|e| e.expect("a dir entry").file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        assert_eq!(
            files,
            vec!["4242.map".to_string(), "World.map".to_string()],
            "only the vanilla map and the K5-7 stem carrier are written"
        );
        assert!(
            !crate::persist::map_path(&app.world_path).exists(),
            "the per-player write does not also drop the world-adjacent sidecar"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// D4-A1: with no parked `.plr` (`play_player == None`) the save writes no
    /// map at all — C# `Player.InternalSaveMap` returns on an empty
    /// `playerPathName` (`Player.cs:55762-55765`); there is no world-adjacent
    /// `<world>.map` write in vanilla.
    #[test]
    fn d4_a1_save_map_writes_nothing_without_a_player() {
        let dir = scratch("d4-a1-save-no-player");
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.map_enabled = true;
        app.world_path = dir.join("World.trwld");
        app.play_player = None;
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.save_map();
        assert!(
            !crate::persist::map_path(&app.world_path).exists(),
            "no player: InternalSaveMap returns early, no map file is written"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The single-player control for L6-2: `single` is true, so the callback's
    /// `WorldFile.SaveWorld` arm writes the world (and plays sound 10).
    #[test]
    fn l6_2_single_player_save_and_quit_still_writes_the_world() {
        let dir = scratch("l6-2-sp");
        let path = dir.join("sp.trwld");
        let mut app = flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.player = None;
        app.settings.map_enabled = false;
        app.achievements.save_path = Some(dir.join("achievements.trdat"));
        assert!(matches!(app.net, crate::app::NetRole::Off));
        app.save_and_quit();
        assert!(
            path.exists(),
            "single-player Save & Exit writes the world (:6621-6622)"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }
}

#[cfg(test)]
mod chest_save_tests {
    use super::*;
    use crate::app::WorldSections;
    use crate::assets;
    use crate::item::{EMPTY_SLOT, ItemSlot};
    use crate::npc::{Npc, NpcKind};
    use crate::player::Player;
    use crate::registry;
    use crate::settings;
    use std::path::PathBuf;
    use tr_core::World;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A per-test scratch dir under the system temp dir (the shared
    /// `test_world_helpers` helper — unique per pid + test name, so parallel
    /// gates in sibling worktrees never share a path).
    fn scratch(name: &str) -> std::path::PathBuf {
        crate::test_world_helpers::test_scratch(&format!("saveglue-{name}"))
    }

    /// The `chest_gen` test rig's world: a floor row at y = 200, so the anchors
    /// on y = 197/198 sit on it and inside the surface band.
    fn chest_rig() -> World {
        let mut w = World::new("chests".into(), 200, 300);
        w.world_surface = 200.0;
        w.rock_layer = 240.0;
        w.seed = 42;
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        // `Main.tileFrameImportant[21] = true` (`Main.cs:7942`): the framer
        // keeps the chest object's own 2x2 frames — without the bit the load's
        // `frame_world` pass rewrites the anchor cell and the roll cannot see
        // it.
        w.frame_important[21] = true;
        for x in 0..200 {
            let i = w.index(x, 200);
            w.tiles[i] = Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        // The NPC spawners' surface read ('s
        // ) needs the column cache —  does not
        // compute it and the load path computes it before .
        w.compute_column_surface();
        w
    }

    /// The 2x2 chest tile object (`chest_gen`'s `put_chest`): the anchor cell
    /// carries frames 0/0, the pair `generate_world_chests` scans for.
    fn put_chest(world: &mut World, x: i32, y: i32) {
        for (dx, dy, fx, fy) in [
            (0i32, 0i32, 0i16, 0i16),
            (1, 0, 18, 0),
            (0, 1, 0, 18),
            (1, 1, 18, 18),
        ] {
            let i = world.index(x + dx, y + dy);
            world.tiles[i] = Tile {
                kind: 21,
                frame_x: fx,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
    }

    /// A headless `App` over the world and its loaded records — the real
    /// constructor, with an empty atlas and blank lookups (all the headless
    /// path reads).
    fn app_for(world: World, sections: WorldSections, path: PathBuf) -> App {
        App::new(
            settings::Settings::default(),
            world,
            sections,
            path,
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            None,
            crate::audio::Audio::default(),
            crate::audio::MusicSystem::default(),
        )
    }

    /// W4-f44 SEAL — the character-load hydration through the real
    /// `App::new`: the parked `.plr` hydrates the live Player FIRST, then the
    /// `.trplayer` sidecar restore supplies only the fields the `.plr` lacks
    /// (position/session bits). The `.plr` stays authoritative for
    /// `statLife`/`statLifeMax`/`statMana` (`Player.cs:55943-55950`: the C#
    /// has no sidecar, the `.plr` is the only carrier). A `None` park keeps
    /// the fresh session spawn untouched.
    #[test]
    fn w4_f44_the_played_character_hydrates_before_the_sidecar_restore() {
        let dir = scratch("seal-hydration-precedence");
        let plr = dir.join("Hydra.plr");
        let world_path = dir.join("w.trwld");
        let file = crate::player_file::PlayerFileWrite {
            name: "Hydra".into(),
            life: 300,
            life_max: 300,
            mana: 40,
            mana_max: 60,
            extra_accessory: true,
            unlocked_biome_torches: true,
            using_biome_torches: true,
            used_upgrades: [false, true, false, true, false, false],
            voice_variant: 2,
            voice_pitch_offset: -0.25,
            inv_favorites: 1 << 4,
            ..Default::default()
        };
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
        // The vanilla per-player sidecar lives in the `<plr-stem>/` folder
        // (`<player folder>/<world>.trplayer`, `player_path_for_player` /
        // `MapHelper`'s `playerPath[..-4]` derivation); the real save tree has
        // that folder, so create it like the game's character create does.
        std::fs::create_dir_all(plr.with_extension("")).expect("the player folder");
        // The sidecar: hp 250 (stale session state) + a position. The sidecar
        // is port-only (C# keeps the whole player state in the `.plr`,
        // `Player.cs:55943-55950`, written by `InternalSavePlayerFile`), so a
        // played character's hp must come from the `.plr`, not this line.
        let p = Player::spawn(&chest_rig());
        crate::persist::save_for_player(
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
        .expect("the sidecar writes");
        // Overwrite the sidecar's hp line: the writer stamped the fresh
        // spawn's 100; the session state we test is 250.
        let side = crate::persist::player_path_for_player(&world_path, &plr);
        let text = std::fs::read_to_string(&side).unwrap();
        let mut lines = text.lines();
        let version = lines.next().unwrap();
        let mut pos: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let rest: Vec<&str> = lines.collect();
        pos[2] = "250";
        let mut rebuilt = format!("{version}\n{}\n", pos.join(" "));
        for line in rest {
            rebuilt.push_str(line);
            rebuilt.push('\n');
        }
        std::fs::write(&side, rebuilt).unwrap();

        let app = App::new(
            settings::Settings::default(),
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            world_path.clone(),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(plr.clone()),
            crate::audio::Audio::default(),
            crate::audio::MusicSystem::default(),
        );
        let live = app.player.as_ref().expect("the player spawns");
        // The character-load halves landed.
        assert_eq!(live.max_hp, 300);
        assert_eq!((live.mana, live.mana_max), (40, 60));
        assert!(live.extra_accessory && live.unlocked_biome_torches);
        assert_eq!(live.builder_acc_status[11], 0, "the setter's using-true");
        assert!(live.used_aegis_fruit && live.used_galaxy_pearl);
        assert!(live.luck_state.used_galaxy_pearl);
        assert_eq!(live.voice_variant, 2);
        assert_eq!(live.voice_pitch_offset, -0.25);
        assert_eq!(app.player_name, "Hydra", "the file's name is active");
        assert!(app.is_favorite(4), "the .plr bitfield hydrates the stars");
        // The `.plr` wins on hp: `Player.Deserialize` restores statLife from
        // the character file (`Player.cs:55943-55950`); the stale sidecar hp
        // does not override it.
        assert_eq!(live.hp, 300, "the .plr life wins over the sidecar hp");
        assert_eq!(app.play_player.as_deref(), Some(plr.as_path()));
        // The None park: the fresh session character stands.
        let plain = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            dir.join("plain.trwld"),
        );
        let fresh = plain.player.as_ref().unwrap();
        assert_eq!((fresh.hp, fresh.max_hp), (100, 100));
        assert_eq!(fresh.voice_variant, 1, "the ctor default stands");
        assert!(!fresh.extra_accessory);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.2: the save → load round-trip through the App path — a stocked
    /// chest, an interior air and a prefixed item plus a renamed chest survive
    /// `save_world`/`load_world`/`App::new`. S1-A-4: the store is the file's
    /// own records (the gen-time loot the save carried) — the fixture plays
    /// the generated world's records with empty slots.
    #[test]
    fn dw_2_2_a_saved_chest_round_trips_through_the_app() {
        let (ax, ay) = (55, 197); // the stocked chest
        let (bx, by) = (120, 197); // the renamed chest
        let mut world = chest_rig();
        put_chest(&mut world, ax, ay);
        put_chest(&mut world, bx, by);
        let dir = scratch("dw-2-2-chest-roundtrip");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide {
                chests: vec![
                    save::ChestRecord {
                        x: ax,
                        y: ay,
                        name: String::new(),
                        slots: Vec::new(),
                        max_items: 40,
                    },
                    save::ChestRecord {
                        x: bx,
                        y: by,
                        name: String::new(),
                        slots: Vec::new(),
                        max_items: 40,
                    },
                ],
                ..Default::default()
            }),
            path.clone(),
        );
        // The gen-time record is the store entry (nothing rolls at load),
        // written through `set_chest_slot` — including the interior air at
        // slot 1 (the store keeps it explicit, `SaveChests`'s
        // unwritten-pair arm covers it).
        let stocked =
            chest::find_chest(&app.world_chests, ax, ay).expect("the anchor's record materialised");
        // The roll's own rows are wiped first (a chest the player emptied,
        // `ItemSlot.SetDefaults(0)`), so the saved stock is exactly what the
        // three writes below leave.
        app.world_chests[stocked].slots.clear();
        for (slot, item) in [
            (
                0usize,
                ItemSlot {
                    kind: 9,
                    name: registry::name(9),
                    count: 6,
                    prefix: 0,
                },
            ),
            (1, EMPTY_SLOT),
            (
                2,
                ItemSlot {
                    kind: 3507,
                    name: registry::name(3507),
                    count: 1,
                    prefix: 81,
                },
            ),
        ] {
            assert!(chest::set_chest_slot(
                &mut app.world_chests,
                stocked,
                slot,
                item
            ));
        }
        // The renamed chest takes the entry down and re-creates it, the
        // `CreateChest` call the open path makes for a tile the roll missed.
        let rolled_b =
            chest::find_chest(&app.world_chests, bx, by).expect("the second anchor rolled");
        chest::remove_chest(&mut app.world_chests, rolled_b);
        let renamed = chest::create_chest(&mut app.world_chests, bx, by);
        assert!(chest::set_chest_slot(
            &mut app.world_chests,
            renamed,
            0,
            ItemSlot {
                kind: 71,
                name: registry::name(71),
                count: 3,
                prefix: 0
            },
        ));
        // `ChestUI.RenameChestSubmit`'s write (`:853-860`) into the entity's
        // name (M6-SAVE-1 phase 3's fold).
        app.world_chests[renamed].name = "Gold Stash".into();
        // Keep the scratch save clean: no player sidecar and no map sidecar.
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            sections.native.chests.len(),
            2,
            "one record per live store entry"
        );
        let saved_b = sections
            .native
            .chests
            .iter()
            .find(|r| (r.x, r.y) == (bx, by))
            .expect("the renamed chest's record");
        assert_eq!(
            &saved_b.name, "Gold Stash",
            "the effective name rides the record"
        );
        assert_eq!(saved_b.slots[0].kind, 71);

        // S1-A-4: nothing re-rolls at load — the store IS the file's records
        // (the seeded store wins by construction), so the old "the roll
        // stocks the anchor" control is structural now.

        let back = app_for(world, sections, path);
        let stocked =
            chest::find_chest(&back.world_chests, ax, ay).expect("the saved anchor survives");
        assert_eq!(
            back.world_chests[stocked].slots,
            vec![
                ItemSlot {
                    kind: 9,
                    name: registry::name(9),
                    count: 6,
                    prefix: 0
                },
                EMPTY_SLOT, // the interior air
                ItemSlot {
                    kind: 3507,
                    name: registry::name(3507),
                    count: 1,
                    prefix: 81
                },
            ],
            "the seeded slots replace the roll exactly — no band rows appended"
        );
        let renamed =
            chest::find_chest(&back.world_chests, bx, by).expect("the renamed chest survives");
        assert_eq!(
            chest::chest_slot(&back.world_chests, renamed, 0),
            Some(ItemSlot {
                kind: 71,
                name: registry::name(71),
                count: 3,
                prefix: 0
            })
        );
        assert_eq!(chest::chest_name(&back, renamed as i32), "Gold Stash");
        assert_eq!(
            back.world_chests[renamed].name, "Gold Stash",
            "the name rides the entity (the old side map is gone)"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.2: C# 1.4.6.2 `LoadChests` (`WorldFile.cs:2754-2839`) reads
    /// x/y/name/maxItems and the slots and drops only duplicate `(x, y)`
    /// records (`:2815-2830`) — it never reads the tile under the anchor, and
    /// `FixAgainstExploits` (`WorldFile.cs:1890-1926`) runs only
    /// `Chest.FixLoadedData` (`Chest.cs:3698-3705`, `Item.FixAgainstExploit`
    /// per slot) and the NPC room checks. `chest_gen::store_from_records`
    /// mirrors that (no anchor cull on load): a record whose anchor tile is
    /// gone survives with its name and slots; only the save-side `SaveChests`
    /// pre-pass (`WorldFile.cs:1642-1663` -> `chest::destroy_invalid_anchors`)
    /// removes the dead anchor.
    #[test]
    fn dw_2_2_a_record_with_a_missing_anchor_survives_load() {
        let (ax, ay) = (55, 197);
        let (bx, by) = (120, 197);
        let mut world = chest_rig();
        put_chest(&mut world, ax, ay);
        put_chest(&mut world, bx, by);
        // The stale record's anchor: the tile is gone (a broken chest's cell
        // after an explosion, say).
        let i = world.index(bx, by);
        world.tiles[i] = Tile::default();

        let records = vec![
            ChestRecord {
                x: ax,
                y: ay,
                name: "Vault".into(),
                slots: vec![ChestItem {
                    stack: 12,
                    kind: 166,
                    prefix: 0,
                }],
                max_items: 40,
            },
            ChestRecord {
                x: bx,
                y: by,
                name: "Ghost".into(),
                slots: vec![ChestItem {
                    stack: 5,
                    kind: 9,
                    prefix: 0,
                }],
                max_items: 40,
            },
        ];
        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide {
                chests: records,
                banners: Vec::new(),
                bestiary: Vec::new(),
                npcs: Vec::new(),
                ore_tiers: None,
                creative_powers: Default::default(),
                ..Default::default()
            }),
            PathBuf::new(),
        );

        let idx =
            chest::find_chest(&app.world_chests, ax, ay).expect("the valid record seeds the store");
        assert_eq!(
            chest::chest_slot(&app.world_chests, idx, 0),
            Some(ItemSlot {
                kind: 166,
                name: registry::name(166),
                count: 12,
                prefix: 0
            })
        );
        assert_eq!(chest::chest_name(&app, idx as i32), "Vault");
        // `LoadChests` reads no tile: the record over the dead anchor keeps
        // its entity, name and slots.
        let ghost = chest::find_chest(&app.world_chests, bx, by)
            .expect("LoadChests keeps a record whose anchor tile is gone");
        assert_eq!(chest::chest_name(&app, ghost as i32), "Ghost");
        assert_eq!(
            chest::chest_slot(&app.world_chests, ghost, 0),
            Some(ItemSlot {
                kind: 9,
                name: registry::name(9),
                count: 5,
                prefix: 0
            })
        );
        assert_eq!(
            app.world_chests
                .iter()
                .filter(|c| !c.name.is_empty())
                .count(),
            2,
            "both records' names ride their entities"
        );
        // The dead anchor is removed by the SAVE-side pre-pass
        // (`SaveChests` `WorldFile.cs:1642-1663` ->
        // `chest::destroy_invalid_anchors`), not at load.
        chest::destroy_invalid_anchors(&mut app.world_chests, &app.world);
        assert!(
            chest::find_chest(&app.world_chests, bx, by).is_none(),
            "the save-time pre-pass removes the dead anchor"
        );
        assert!(
            chest::find_chest(&app.world_chests, ax, ay).is_some(),
            "the valid anchor survives the save-time pre-pass"
        );
    }

    /// DW-2.3: the save → load round-trip of the banner tally through the App
    /// path — the `BannerSystem.Save` counts (`BannerSystem.cs:172-186`) the
    /// kill pass accumulates survive `save_world`/`load_world`/`App::new`, and
    /// an empty tally loads none.
    #[test]
    fn dw_2_3_a_saved_banner_tally_round_trips_through_the_app() {
        let mut world = chest_rig();
        let dir = scratch("dw-2-3-banner-roundtrip");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // Two NPC families (the Blue Slime 1 → the banner 69, the Pinky
        // -4 → the banner 151, `bestiary::npc_to_banner`) — the production
        // call the death pass makes (`world_sim/npcs.rs`'s kill hook). The
        // counts stay below the milestone (50 / 25), so no announcement
        // fires and the lang singleton is untouched.
        for _ in 0..7 {
            app.banners.add_npc_kill_by(1, 0, "Tester");
        }
        for _ in 0..3 {
            app.banners.add_npc_kill_by(-4, 0, "Tester");
        }
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            sections.native.banners.len(),
            2,
            "one record per tallied banner"
        );
        let back = app_for(world, sections, path);
        let pairs: Vec<(i32, i32)> = back.banners.pairs().collect();
        assert_eq!(pairs, vec![(69, 7), (151, 3)], "the counts ride the store");

        // The control: a fresh App over the same world starts empty — the
        // records above are what carried the tally, not a re-derived one.
        let mut world2 = chest_rig();
        let control = app_for(
            world2.clone(),
            WorldSections::native(save::WorldSide::default()),
            PathBuf::new(),
        );
        assert_eq!(control.banners.pairs().count(), 0, "no records — no tally");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-e24: the claimable pool's save → load round-trip through the App
    /// path — `BannerSystem.Save`'s `claimableBanners` half
    /// (`BannerSystem.cs:180-185`) rides the v18 section, and the loaded side
    /// seeds the pool (`BannerSystem.Load`'s `version >= 289` arm `:203-211`).
    /// The pool is seeded through `load_claimable_pairs` (the Load path
    /// itself), so no milestone fires and the lang singleton stays untouched.
    #[test]
    fn w4_e24_a_saved_claimable_pool_round_trips_through_the_app() {
        let world = chest_rig();
        let dir = scratch("w4-e24-claimable-roundtrip");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // Two banners in the pool (the Slime 69 and the Pinky 151), one
        // fully claimed (0 stays in the map — the sparse-record contract).
        app.banners.load_claimable_pairs([(69, 2), (151, 0)]);
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            sections.native.banner_claimable.len(),
            2,
            "one record per pooled banner — the zeroed entry rides too"
        );
        let back = app_for(world, sections, path);
        let pairs: Vec<(i32, u16)> = back.banners.claimable_pairs().collect();
        assert_eq!(pairs, vec![(69, 2), (151, 0)], "the pool rides the store");
        assert_eq!(back.banners.claimable(69), 2);
        // The Load does NOT arm the new-banner shine (the C# `Load` only
        // fills claimableBanners; newBanner stays cleared).
        assert!(!back.banners.is_new_banner(69));
        assert!(!back.banners.any_new_claimable);

        // The control: a fresh App over the same world starts with no pool.
        let world2 = chest_rig();
        let control = app_for(
            world2,
            WorldSections::native(save::WorldSide::default()),
            PathBuf::new(),
        );
        assert_eq!(control.banners.claimable_pairs().count(), 0);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.4: the bestiary tally's save → load round-trip through the App
    /// path — the `NPCKillsTracker.Save` counts the kill pass accumulates ride
    /// the world file now (the vanilla's section-10 home; the port had them on
    /// the `.trplayer` sidecar), and the loaded side seeds the tracker.
    #[test]
    fn dw_2_4_a_saved_bestiary_tally_round_trips_through_the_app() {
        let world = chest_rig();
        let dir = scratch("dw-2-4-bestiary-roundtrip");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // The kill pass's registration (`world_sim/npcs.rs`'s death hook):
        // two credit ids, one of them past the 999999999 clamp range's floor.
        for _ in 0..9 {
            app.bestiary.kills.register_kill("BlueSlime");
        }
        app.bestiary.kills.register_kill("KingSlime");
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            sections.native.bestiary.len(),
            2,
            "one record per tallied credit id"
        );
        let back = app_for(world, sections, path);
        assert_eq!(back.bestiary.kills.get_kill_count("BlueSlime"), 9);
        assert_eq!(back.bestiary.kills.get_kill_count("KingSlime"), 1);

        // The control: a fresh App starts empty — the records carried the tally.
        let control = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            PathBuf::new(),
        );
        assert_eq!(control.bestiary.kills.get_kill_count("BlueSlime"), 0);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// S1-J-7: the rain event's save → load round-trip through the App path —
    /// the C#'s `SetTempToOngoing` (`WorldFile.cs:1073-1075`) snapshots the
    /// live state before the write and `SetOngoingToTemps` (`:160-163`)
    /// restores it on load, `Main.cloudAlpha` := `maxRaining`. The port's
    /// `save_world` syncs the live `Rain` into the world's file payload and
    /// the loaded world re-seeds the `Rain` (`enter_loaded_world`).
    #[test]
    fn s1_j_7_a_saved_rain_event_round_trips_through_the_app() {
        let world = chest_rig();
        let dir = scratch("s1-j-7-rain-roundtrip");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // The load-time restore shape (S1-J-7's own seam) doubles as the
        // event setup: an active rain event at 0.75 target.
        app.rain.restore_saved(true, 12_345, 0.75);
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        // The file payload carried the snapshot.
        assert!(world.raining && world.rain_time == 12_345, "the file block");
        assert!((world.max_raining - 0.75).abs() < f32::EPSILON);
        // The reload applies it (`SetOngoingToTemps`'s effect).
        let back = app_for(world, sections, path);
        assert!(back.rain.is_raining(), "the event survives the reload");
        assert_eq!(back.rain.rain_time(), 12_345);
        assert!((back.rain.max_raining() - 0.75).abs() < f32::EPSILON);
        assert!(
            (back.rain.visual_alpha() - 0.75).abs() < f32::EPSILON,
            "cloudAlpha := maxRaining (WorldFile.cs:163)"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-f39 (folded, co-lane compose; c3665/c3666/c3667) — the menu-return
    /// `Main.ClearVisualPostProcessEffects` (`Main.cs:53643-53645`, queued at
    /// `WorldGen.cs:6627`): `save_and_quit` zeroes the slime triple AFTER the
    /// save — the saved world keeps the running event, the menu-side state
    /// lands on `slimeRain=false`, `slimeRainTime=0.0`, `slimeWarningTime=0`
    /// with NO `Main.rand` draw (`DrawMenu`'s `StopSlimeRain` gate sees
    /// `slimeRain == false` when the menu opens).
    #[test]
    fn w4_f39_compose_the_menu_return_stops_the_slime_rain_after_the_save() {
        let world = chest_rig();
        let dir = scratch("w4-f39-menu-return-slime-stop");
        let path = dir.join("world.trwld");
        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.world.slime_rain = true;
        app.world.slime_rain_time = 30_000.0;
        // The quit clear draws nothing on the bare global stream.
        let state = app.rngs.global().clone();
        app.save_and_quit();
        assert!(!app.world.slime_rain, "the menu clear stopped the event");
        assert_eq!(
            app.world.slime_rain_time, 0.0,
            "ClearVisualPostProcessEffects zeroes the clock"
        );
        assert_eq!(app.world.slime_warning_time, 0, "no 420-tick warning armed");
        assert_eq!(*app.rngs.global(), state, "no Main.rand draw on the quit clear");
        // The SAVED world kept the live event (the clear ran after the write).
        let (saved, _) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        assert!(saved.slime_rain, "the save snapshotted the running event");
        assert_eq!(saved.slime_rain_time, 30_000.0);
        // A second quit (no live slime rain) draws nothing on the global.
        let state = app.rngs.global().clone();
        app.save_and_quit();
        assert_eq!(*app.rngs.global(), state, "the !slimeRain guard draws nothing");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn s1_j_7_the_wld_weather_snapshot_round_trips_through_the_app() {
        // The `.wld` flags block: `SaveWorldFlags:1329-1331` (rain) and
        // `:1386-1389` (sandstorm) write the save-time temps, filled by
        // `SetTempToOngoing:1056-1082`; the loader restores them through
        // `SetOngoingToTemps:153-180` (rain `:160-163`, sandstorm `:170-173`).
        // Both events are ported (`App.rain`,
        // `App.sandstorm`), so a `.wld` save must not reset the weather.
        let world = chest_rig();
        let dir = scratch("s1-j-7-wld-weather-roundtrip");
        let path = dir.join("world.wld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.rain.restore_saved(true, 12_345, 0.75);
        app.sandstorm.happening = true;
        app.sandstorm.time_left = 4_321;
        app.sandstorm.severity = 0.5;
        app.sandstorm.intended_severity = 0.625;
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        // The file carried the snapshot (the `.wld` on disk, not the live App).
        let file = tr_core::wld::load(&path).expect("the saved .wld reads back");
        assert!(file.raining && file.rain_time == 12_345, "the rain block");
        assert!((file.max_raining - 0.75).abs() < f32::EPSILON);
        assert!(file.sandstorm_happening, "the sandstorm block");
        assert_eq!(file.sandstorm_time_left, 4_321);
        assert!((file.sandstorm_severity - 0.5).abs() < f32::EPSILON);
        assert!((file.sandstorm_intended_severity - 0.625).abs() < f32::EPSILON);

        // The reload applies it (`SetOngoingToTemps`'s effect).
        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        let back = app_for(world, sections, path);
        assert!(back.rain.is_raining(), "the rain event survives the reload");
        assert_eq!(back.rain.rain_time(), 12_345);
        assert!(back.sandstorm.happening, "the sandstorm survives the reload");
        assert_eq!(back.sandstorm.time_left, 4_321);
        assert!((back.sandstorm.severity - 0.5).abs() < f32::EPSILON);
        assert!((back.sandstorm.intended_severity - 0.625).abs() < f32::EPSILON);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn s1_j_4_two_saves_rotate_the_previous_world_into_the_bak_chain() {
        // `DoRollingBackups` (`WorldFile.cs:982-1020`) + the `.bak` write
        // (`:976-979`): the previous save's bytes land in `.bak` and the
        // chain shifts into `.bak2` (the C#'s own slot numbering — the bare
        // `.bak` is slot 1 and the numbered slots start at 2).
        let world = chest_rig();
        let dir = scratch("s1-j-4-rotation");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        let first = std::fs::read(&path).unwrap();

        // The second save mutates the world (the flag flip rides the file) —
        // the first save's bytes become `.bak`.
        app.world.downed_queen_slime = true;
        app.save_world();
        let second = std::fs::read(&path).unwrap();
        assert_ne!(first, second, "the two saves differ");
        assert_eq!(
            std::fs::read(backup_path(&path, 0)).unwrap(),
            first,
            ".bak carries the previous save"
        );
        // The third save shifts `.bak` into `.bak2` (the C#'s numbering) and
        // writes the second save into `.bak`. The fresh file differs from the
        // second only in the two `LastPlayed` stamps (W4-c43: every save
        // re-stamps `UtcNow`, `WorldFile.cs:1268`; v23 carries the fixed
        // header copy as well as the v18 block's).
        let stamp_second = app.world.last_played;
        app.save_world();
        let third = std::fs::read(&path).unwrap();
        let claimable = app.banners.claimable_pairs().count();
        let stamp_at = last_played_offset(
            second.len(),
            // v24 dropped the dense variants block from the native file.
            0,
            claimable,
            creative_power_bytes(&app.creative_powers),
            angler_section_bytes(&app.world),
            v23_section_bytes(&app.world) + v28_side_bytes(&app),
        );
        assert_eq!(
            &second[stamp_at..stamp_at + 8],
            &stamp_second.to_le_bytes(),
            "the locator finds the second save's v18 LastPlayed long"
        );
        let header_at = header_last_played_offset(app.world.name.len());
        assert_eq!(
            &second[header_at..header_at + 8],
            &stamp_second.to_le_bytes(),
            "the header listing LastPlayed long"
        );
        let mut third_norm = third.clone();
        third_norm[stamp_at..stamp_at + 8].copy_from_slice(&stamp_second.to_le_bytes());
        third_norm[header_at..header_at + 8].copy_from_slice(&stamp_second.to_le_bytes());
        assert_eq!(
            third_norm,
            second,
            "the fresh file carries the latest save (modulo LastPlayed)"
        );
        assert_eq!(
            std::fs::read(backup_path(&path, 0)).unwrap(),
            second,
            ".bak carries the previous save"
        );
        assert_eq!(
            std::fs::read(backup_path(&path, 2)).unwrap(),
            first,
            ".bak2 carries the two-saves-ago bytes"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a4 review P2 #5 — the `old_world == None` first-ever save driven
    /// through the real [`App::save_world`] funnel (the existing rotation
    /// test only proves the helper rotates on a *second* save). The C#
    /// `InternalSaveWorld` only captures a backup source when the world file
    /// already existed (`array2 != null`, `WorldFile.cs:951-955`), so a
    /// first-ever save must write no `.bak` and shift no chain
    /// (`:976-979`); the funnel's failure arm likewise has nothing to restore.
    #[test]
    fn a4_p2_a_first_save_writes_no_bak() {
        let dir = scratch("a4-p2-first-save");
        let path = dir.join("fresh.trwld");
        assert!(!path.exists(), "the rig starts with no world file");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        assert!(path.exists(), "the first save writes the world");
        assert!(validate_world_bytes(&path, |b| tr_core::save::parse(b).is_ok()));
        assert!(
            !backup_path(&path, 0).exists(),
            "a first-ever save has no previous world to back up (:976 `array2 != null`)"
        );
        assert!(!backup_path(&path, 2).exists(), "and no rotation target");
        // The funnel's failure arm with no captured previous bytes restores
        // nothing and returns false — the path stays byte-for-byte as-is.
        let garbage = dir.join("garbage.trwld");
        std::fs::write(&garbage, b"garbage").unwrap();
        assert!(!finish_world_write(&garbage, WORLD_ROLLING_BACKUPS_TO_KEEP, None, |b| {
            tr_core::save::parse(b).is_ok()
        }));
        assert_eq!(std::fs::read(&garbage).unwrap(), b"garbage");
        assert!(!backup_path(&garbage, 0).exists());
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a4 review P2 #6 — with `keep <= 1` the C# skips the rotation
    /// (`DoRollingBackups:984-987`) but the caller still writes the previous
    /// world into the one `.bak` (`InternalSaveWorld:976-979`). Pinned on the
    /// helper directly because `WORLD_ROLLING_BACKUPS_TO_KEEP` is 2 (the C#
    /// default, `Main.cs:1206`), so production never takes this branch.
    #[test]
    fn a4_p2_keep_one_still_writes_the_single_bak() {
        let dir = scratch("a4-p2-keep-one");
        let path = dir.join("w.trwld");
        std::fs::write(&path, b"new").unwrap();
        let old: &[u8] = b"old";
        rolling_backups(&path, 1, Some(old));
        assert_eq!(
            std::fs::read(backup_path(&path, 0)).unwrap(),
            old,
            "keep <= 1 still writes the single .bak"
        );
        assert!(
            !backup_path(&path, 2).exists(),
            "but nothing rotates into .bak2"
        );
        // No rotation means an existing `.bak` is simply overwritten.
        let older: &[u8] = b"older";
        rolling_backups(&path, 1, Some(older));
        assert_eq!(std::fs::read(backup_path(&path, 0)).unwrap(), older);
        // A first-ever save (`None`) has no source, so no `.bak`.
        let fresh = dir.join("fresh.trwld");
        rolling_backups(&fresh, 1, None);
        assert!(!backup_path(&fresh, 0).exists());
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a13-save-05-1 (was a4 review P2 #1) — the native `.trwld` v23 payload
    /// CARRIES the event schedulers (`save.rs` writes `cultist_delay`, the
    /// party quad + celebrant list and the lantern quad; `saveglue.rs:278-292`
    /// snapshots them from the live `WorldEvents`), and the C# load restores
    /// exactly the saved values: `SetOngoingToTemps` (`WorldFile.cs:153-180`)
    /// copies `_tempCultistDelay`/`_tempParty*`/`_tempLanternNight*` into the
    /// live schedulers. `ResetTempsToDayTime` — the seed-mask table that
    /// derives `cultist_delay = 86400` and the anniversary party — runs only
    /// under `SaveNewWorld`'s `resetTime: true` (`WorldFile.cs:867-871`), never
    /// on a load. So a `.trwld` reload keeps what the file says; it must NOT
    /// re-derive the schedulers from the stored seed masks. The load-time
    /// `reset_event_schedulers` arm that `App::new` used to run is gone
    /// (`App::new`'s `world_events.* = world.*` assignment block now restores
    /// the read `_temp*` values instead);
    /// this witness pins the survival (a13-save-05-1).
    #[test]
    fn a4_p2_a_trwld_load_keeps_the_saved_event_schedulers() {
        use tr_core::seeds::SeedFlags;
        let dir = scratch("a4-p2-schedulers");
        let path = dir.join("sched.trwld");
        // A tenth-anniversary SKYBLOCK world: the creation table would derive
        // `cultist_delay = 86400`, no manual party and NO genuine party
        // (`WorldFile.cs:1038-1041` cancels it on skyblock) — every value
        // saved below is the opposite or a different number.
        let mut world = chest_rig();
        world.seeds = SeedFlags::from(SeedFlags::TENTH_ANNIVERSARY | SeedFlags::SKYBLOCK);
        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // Save-time scheduler state that cannot come from those masks.
        app.world_events.cultist_delay = 1234;
        app.world_events.manual_party = true;
        app.world_events.genuine_party = true;
        app.world_events.party_days_on_cooldown = 77;
        app.world_events.celebrating_npcs = vec![3, 7];
        app.world_events.lantern_nights_on_cooldown = 5;
        app.world_events.genuine_lanterns = true;
        app.world_events.manual_lanterns = true;
        app.world_events.next_night_is_lantern_night = true;
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        // The payload itself carries them (`SetTempToOngoing`,
        // `WorldFile.cs:1056-1082`).
        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        assert_eq!(world.cultist_delay, 1234, "the v23 payload stores the delay");
        assert!(
            world.party_manual && world.party_genuine,
            "the party quad rides the payload"
        );
        assert_eq!(world.party_cooldown, 77);
        assert_eq!(world.party_celebrants, vec![3, 7]);

        // ...and `App::new` RESTORES them (`SetOngoingToTemps:153-180`)
        // instead of re-deriving the creation table from the seed masks.
        let back = app_for(world, sections, path.clone());
        assert_eq!(
            back.world_events.cultist_delay, 1234,
            "the load restores the saved cultist delay"
        );
        assert!(
            back.world_events.manual_party,
            "the saved manual party survives the load"
        );
        assert!(
            back.world_events.genuine_party,
            "the saved genuine party is not cancelled by a load-time re-derive"
        );
        assert_eq!(back.world_events.party_days_on_cooldown, 77);
        assert_eq!(back.world_events.celebrating_npcs, vec![3, 7]);
        assert_eq!(back.world_events.lantern_nights_on_cooldown, 5);
        assert!(back.world_events.genuine_lanterns && back.world_events.manual_lanterns);
        assert!(back.world_events.next_night_is_lantern_night);
        // The live `World` snapshot stays the file's too — a load-time
        // `reset_event_schedulers` would overwrite both halves.
        assert_eq!(back.world.cultist_delay, 1234, "the live world keeps it");
        assert_eq!(back.world.party_cooldown, 77);
        // Anti-regression: 86400 is exactly what the mask table derives for
        // this world, so a returning load-time reset fails here first.
        assert_ne!(
            back.world_events.cultist_delay, 86400,
            "a load-time reset would re-derive 86400 from the seed mask"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn w4_c43_save_world_stamps_last_played_in_both_formats() {
        // `SaveWorldFlags` (`WorldFile.cs:1268`) — LastPlayed is
        // `DateTime.UtcNow.ToBinary()` at save time in both format branches
        // (the `.wld` flags block and the `.trwld` v18 tail); a never-played world's zero stamp is
        // replaced, the Utc kind bit rides, and the stamp survives the load.
        let dir = scratch("w4-c43-lastplayed");
        for name in ["a.wld", "b.trwld"] {
            let path = dir.join(name);
            let mut app = app_for(
                chest_rig(),
                WorldSections::native(save::WorldSide::default()),
                path.clone(),
            );
            app.player = None;
            app.settings.map_enabled = false;
            assert_eq!(app.world.last_played, 0, "the rig starts unstamped");
            app.save_world();
            assert!(app.world.last_played > tr_core::clock::TICKS_AT_UNIX_EPOCH);
            let (world, _) = crate::app::load_world(&path).expect("the save reloads");
            assert_eq!(world.last_played, app.world.last_played, "{name}");
            assert_ne!(
                world.last_played & (0x4000_0000_0000_0000u64 as i64),
                0,
                "{name}: the Utc kind bit"
            );
            let _ = std::fs::remove_file(&path);
        }
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn s1_j_4_the_written_world_passes_the_post_write_validation() {
        // `InternalSaveWorld`'s post-write walk (`WorldFile.cs:956-979`): the
        // written bytes re-read through the full parser — a real save
        // validates and a corrupted file does not. a4 L6-1: the failure arm
        // now lives in `finish_world_write` (the same helper `save_world`
        // calls), so this drives the funnel with an artificial validation
        // failure and asserts the captured previous bytes return
        // byte-for-byte (`:951-979`).
        let world = chest_rig();
        let dir = scratch("s1-j-4-validate");
        let path = dir.join("world.trwld");
        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        let old_world = std::fs::read(&path).unwrap();
        assert!(validate_world_bytes(&path, |b| tr_core::save::parse(b).is_ok()));
        // The valid write rotates the previous world into `.bak`.
        assert!(finish_world_write(&path, WORLD_ROLLING_BACKUPS_TO_KEEP, Some(&old_world), |b| {
            tr_core::save::parse(b).is_ok()
        }));
        // A corrupted post-write payload fails the walk and the helper
        // restores the pre-save bytes (the L6-1 regression pin).
        std::fs::write(&path, b"garbage").unwrap();
        assert!(!validate_world_bytes(&path, |b| tr_core::save::parse(b).is_ok()));
        assert!(!finish_world_write(&path, WORLD_ROLLING_BACKUPS_TO_KEEP, Some(&old_world), |b| {
            tr_core::save::parse(b).is_ok()
        }));
        assert_eq!(
            std::fs::read(&path).unwrap(),
            old_world,
            "a failed validation restores the pre-save world byte-for-byte (:971-979)"
        );
        assert!(validate_world_bytes(&path, |b| tr_core::save::parse(b).is_ok()));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.4 (the back-compat fallback): a world saved before v9 (the
    /// version field patched) carries no bestiary section, and the player
    /// sidecar's kill line still seeds the tracker — the deviation's original
    /// home stays the fallback for migrated builds.
    #[test]
    fn dw_2_4_a_v8_world_falls_back_to_the_sidecar_kills() {
        let dir = scratch("dw-2-4-sidecar-fallback");
        let path = dir.join("world.trwld");
        // A v8 payload: the current writer's stream with the version patched.
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        let mut bytes = std::fs::read(&path).expect("the v9 payload on disk");
        crate::test_world_helpers::downgrade_trwld_to(&mut bytes, 8);
        std::fs::write(&path, &bytes).expect("the v8 payload rewritten");

        // The sidecar with the vintage kill line (`persist::save`'s kills arg).
        let player = Player::spawn(&chest_rig());
        let inv: [(u16, u32); 50] = std::array::from_fn(|_| (0, 0));
        let kills = vec![("Pinky".to_string(), 4), ("BlueSlime".to_string(), 25)];
        persist::save(&path, &player, inv, 0, [0, 0, 0], &[0; 10], &kills, 0)
            .expect("the sidecar writes");

        let (world, sections) = crate::app::load_world(&path).expect("the v8 world reloads");
        let _ = std::fs::remove_file(&path);
        assert!(sections.native.bestiary.is_empty(), "no section below v9");
        let back = app_for(world, sections, path);
        assert_eq!(
            back.bestiary.kills.get_kill_count("Pinky"),
            4,
            "the sidecar's line seeds the tracker"
        );
        assert_eq!(back.bestiary.kills.get_kill_count("BlueSlime"), 25);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.5: the town roster's save → load round-trip through the App path —
    /// `SaveNPCs`'s block-B records (`WorldFile.cs:1740-1763`) restore the
    /// town NPC with its given name, its home and its position, and a fresh
    /// world (no records) keeps the vanilla-gen Guide arrival.
    #[test]
    fn dw_2_5_a_town_npc_round_trips_through_the_app() {
        let dir = scratch("dw-2-5-npc-roundtrip");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // A Merchant with a given name and a home over the room-less rig (only
        // the floor row at y=200): the load's `FixAgainstExploits` home
        // re-validation (`WorldFile.cs:1877-1925`) fails `StartRoomCheck` and
        // kicks the home out (no stored room to offer).
        let x_tile = 100;
        let mut merchant = Npc::spawn_town(&app.world, x_tile, NpcKind::Merchant)
            .expect("the town spawner's surface scan");
        merchant.given_name = "Bsmith".into();
        merchant.home = Some((x_tile, 190));
        app.npcs.push(merchant);
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            sections.native.npcs.len(),
            2,
            "the seeded Merchant plus the vanilla-gen Guide both ride the save"
        );
        let record = sections
            .native
            .npcs
            .iter()
            .find(|r| r.kind == NpcKind::Merchant.to_u16())
            .expect("the given-name record is the Merchant");
        assert_eq!(record.given_name, "Bsmith");
        assert!(!record.homeless);
        assert_eq!((record.home_x, record.home_y), (x_tile, 190));

        let back = app_for(world, sections, path);
        let restored = back
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Merchant)
            .expect("the merchant rides the load");
        assert_eq!(restored.given_name, "Bsmith", "the given name survives");
        // A03-0098 / `WorldFile.cs:1921-1922`: `KickOut(nPC)` + `homeless = true`
        // leaves the raw `homeTileX/Y` pair in place.
        assert_eq!(
            restored.home, Some((x_tile, 190)),
            "a room-less rig fails StartRoomCheck: kicked out, home tiles kept"
        );
        assert!(restored.homeless, "the home re-validation made the Merchant homeless");
        // The reload's roster starts from the saved records — the home-less
        // Guide rides its record (the arrival pass's absence check never
        // spawns a second one), and the other town kinds still arrive on
        // their gates. Exactly one Guide and one Merchant exist either way.
        let guides = back
            .npcs
            .iter()
            .filter(|n| n.kind == NpcKind::Guide)
            .count();
        assert_eq!(guides, 1, "the saved Guide blocks the second arrival");
        let merchants = back
            .npcs
            .iter()
            .filter(|n| n.kind == NpcKind::Merchant)
            .count();
        assert_eq!(merchants, 1, "the saved Merchant blocks the second arrival");
        let guide = back
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Guide)
            .expect("the saved Guide rides the record");
        assert!(guide.home.is_none(), "the Guide's recorded homelessness");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A03-0022 / `WorldFile.cs:2944-2946,1750-1752`: a homeless NPC whose
    /// raw `homeTileX/Y` lives in `home_anchor` keeps that pair through the
    /// `.trwld` save/load — the record carries (65, 105) beside `homeless=true`
    /// and the reloaded NPC folds it back to `home` like `npc::from_wld`.
    #[test]
    fn a03_0022_a_homeless_npc_keeps_its_home_pair_through_the_trwld_round_trip() {
        let dir = scratch("a03-0022-homeless-home");
        let path = dir.join("world.trwld");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        let mut anchor = Npc::new(NpcKind::Guide, 65.0 * 16.0, 108.0 * 16.0, 1, 0.0);
        anchor.given_name = "Anchor".into();
        anchor.hp = anchor.max_hp;
        anchor.home = None;
        anchor.home_anchor = Some((65, 105));
        anchor.homeless = true;
        app.npcs.push(anchor);
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        let record = sections
            .native
            .npcs
            .iter()
            .find(|r| r.given_name.as_str() == "Anchor")
            .expect("the anchor record is saved");
        assert!(record.homeless, "the flag rides beside the pair");
        assert_eq!((record.home_x, record.home_y), (65, 105));

        let back = app_for(world, sections, path);
        let restored = back
            .npcs
            .iter()
            .find(|n| n.given_name.as_str() == "Anchor")
            .expect("the anchor NPC rides the load");
        assert!(restored.homeless);
        assert_eq!(
            restored.home,
            Some((65, 105)),
            "the .trwld loader keeps the raw pair of a homeless record"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.5 (the back-compat arm): a world without NPC records (a fresh
    /// world, or a pre-v10 save) still spawns the vanilla-gen homeless Guide
    /// at the spawn point.
    #[test]
    fn dw_2_5_a_recordless_world_spawns_the_guide() {
        let mut world = chest_rig();
        world.spawn_x = 50;
        let path = PathBuf::new();
        let app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path,
        );
        let guide = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Guide)
            .expect("the vanilla-gen Guide arrival");
        assert!(guide.home.is_none(), "the arrival Guide is homeless");
    }

    /// DW-2.6: the saved ore tiers' save → load round-trip through the App
    /// path — the altar smash's hardmode tiers (`WorldGen.SavedOreTiers`,
    /// `WorldGen.cs:3221-3236`) survive, where the static defaults would have
    /// reset them (the recorded pre-fix loss).
    #[test]
    fn dw_2_6_the_ore_tiers_round_trip_through_the_app() {
        let dir = scratch("dw-2-6-ore-tiers");
        let path = dir.join("world.trwld");

        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // The altar smash's outcome (the App's runtime copy `smash_altar`
        // advances): the hardmode trio flips off the -1 sentinels.
        app.ore_tiers.cobalt = 107;
        app.ore_tiers.mythril = 108;
        app.ore_tiers.adamantite = 111;
        app.ore_tiers.copper = 166; // the alternate-metal flip
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let tiers = sections
            .native
            .ore_tiers
            .expect("the v11 section rides the tiers");
        assert_eq!(tiers, [166, 6, 9, 8, 107, 108, 111]);
        assert_eq!(world.ore_tiers.cobalt, 107);

        let back = app_for(world, sections, path);
        assert_eq!(back.ore_tiers.copper, 166, "the alternate flip survives");
        assert_eq!(
            back.ore_tiers.cobalt, 107,
            "the smashed hardmode tier survives"
        );
        assert_eq!(back.ore_tiers.mythril, 108);
        assert_eq!(back.ore_tiers.adamantite, 111);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// DW-2.6 (the back-compat arm): a world whose save carries no ore section
    /// (pre-v11) gets the C# `WorldFile.cs:2376-2381` reset (Copper..Gold =
    /// -1) and `CheckSavedOreTiers` (`:746`, `:810-864`) re-derives the four
    /// metals from the tiles, so a tile-less rig lands on the alternate
    /// metals 166/167/168/169 (not the static defaults 7/6/9/8).
    #[test]
    fn dw_2_6_a_v10_world_starts_at_the_static_defaults() {
        let mut world = chest_rig();
        world.ore_tiers.copper = 166; // a generation-time roll the old save dropped
        let dir = scratch("dw-2-6-defaults");
        let path = dir.join("world.trwld");
        let mut app = app_for(
            world,
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        let mut bytes = std::fs::read(&path).expect("the v11 payload on disk");
        crate::test_world_helpers::downgrade_trwld_to(&mut bytes, 10);
        std::fs::write(&path, &bytes).expect("the v10 payload rewritten");

        let (world, sections) = crate::app::load_world(&path).expect("the v10 world reloads");
        let _ = std::fs::remove_file(&path);
        assert!(sections.native.ore_tiers.is_none());
        let expected = tr_core::ores::SavedOreTiers {
            copper: 166,
            iron: 167,
            silver: 168,
            gold: 169,
            cobalt: -1,
            mythril: -1,
            adamantite: -1,
        };
        assert_eq!(world.ore_tiers, expected);
        let back = app_for(world, sections, PathBuf::new());
        assert_eq!(
            back.ore_tiers.copper, 166,
            "the CheckSavedOreTiers re-derive, not the dropped roll"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0413 (a20-002): `v23_section_bytes` includes the optional seed text
    /// (`write_flags_v23` writes a u32 length + UTF-8 bytes when
    /// `seed_text_known`, save.rs:1691-1695) so the `LastPlayed` locator stays
    /// exact for a world that carries one.
    #[test]
    fn c0413_v23_section_bytes_counts_the_optional_seed_text() {
        let mut world = World::new("seeds".into(), 8, 6);
        // +1 byte for the v30 `no_spiders_seed` flag (A09-0130).
        let base = 174
            + world.party_celebrants.len() * 4
            + world.extra_spawn_points.len() * 4
            + world.manifest_json.len();
        assert!(!world.seed_text_known);
        assert_eq!(v23_section_bytes(&world), base);
        world.seed_text = "abc123".into();
        world.seed_text_known = true;
        assert_eq!(v23_section_bytes(&world), base + 4 + 6);
    }

    /// c0415 (a20-003): an unreadable previous world aborts the save before the
    /// write instead of treating it as a first-ever save and skipping the
    /// backup/rollback path.
    ///
    /// The directory fixture below is NOT the C# `ReadAllBytes` abort:
    /// `FileUtilities.Exists` is `File.Exists` (`FileUtilities.cs:14-21`), which
    /// is FALSE for a directory, so `InternalSaveWorld` (`WorldFile.cs:952-954`)
    /// skips `ReadAllBytes` and the throw comes from `FileUtilities.Write` ->
    /// `File.Open(path, FileMode.Create)` (`:956`, `FileUtilities.cs:146`). The
    /// port's `std::fs::read` hits the same non-NotFound error and aborts before
    /// either step. The existing-but-unreadable regular file witness below
    /// covers the `ReadAllBytes` (`WorldFile.cs:954`) half.
    #[test]
    fn c0415_an_unreadable_previous_world_aborts_the_save() {
        let dir = scratch("unreadable-old-world");
        let path = dir.join("blocked.trwld");
        // A directory at the world path makes `std::fs::read` fail with a
        // non-NotFound error (Windows: access denied; Unix: IsADirectory).
        std::fs::create_dir_all(&path).unwrap();
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        assert!(path.is_dir(), "the blocked path is untouched");
        assert!(!backup_path(&path, 0).exists(), "no backup was written");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0415 (a20-003), the `ReadAllBytes` half: an existing regular world file
    /// that cannot be read aborts the save before any write, like the C#
    /// `FileUtilities.ReadAllBytes` (`WorldFile.cs:954`) throwing before
    /// `FileUtilities.Write` (`:956`).
    #[cfg(windows)]
    #[test]
    fn c0415_an_existing_but_unreadable_world_aborts_before_the_write() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = scratch("unreadable-file-world");
        let path = dir.join("locked.trwld");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();
        let before = std::fs::read(&path).expect("the seeded world on disk");
        // Hold the file with no sharing: `std::fs::read` fails with a sharing
        // violation (the `FileUtilities.ReadAllBytes` throw).
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("the exclusive handle");
        app.save_world();
        drop(lock);
        assert_eq!(
            std::fs::read(&path).expect("the world after the aborted save"),
            before,
            "the unreadable previous world aborts before the write"
        );
        assert!(!backup_path(&path, 0).exists(), "no backup was written");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0416 (a20-005): `_SaveWorld` normalises an empty `Main.worldName` to
    /// "World" (`WorldFile.cs:892-895`) before `InternalSaveWorld`; the `.wld`
    /// header no longer writes an empty name.
    #[test]
    fn c0416_save_world_normalises_an_empty_name_to_world() {
        let dir = scratch("empty-world-name");
        for name in ["a.wld", "b.trwld"] {
            let path = dir.join(name);
            let mut app = app_for(
                chest_rig(),
                WorldSections::native(save::WorldSide::default()),
                path.clone(),
            );
            app.world.name.clear();
            app.player = None;
            app.settings.map_enabled = false;
            app.save_world();
            assert_eq!(app.world.name, "World", "{name}: Main.worldName mutated");
            let (saved, _) = crate::app::load_world(&path).expect("the save reloads");
            assert_eq!(saved.name, "World", "{name}: header carries the fallback");
            let _ = std::fs::remove_file(&path);
        }
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A per-test scratch dir for the achievements writes (the sibling `tests`
    /// module's pattern).
    fn ach_scratch(name: &str) -> std::path::PathBuf {
        crate::test_world_helpers::test_scratch(&format!("saveglue-ach-{name}"))
    }

    /// S1-E-18 (the documented fold, `docs/ANALYSIS.md` "Save-wire audit"):
    /// `Main.Achievements.Save()` is `Player.InternalSavePlayer`'s first
    /// statement (`Player.cs:55423`), NOT part of `WorldFile.SaveWorld` /
    /// `InternalSaveWorld` (`WorldFile.cs:924-980`). The port's single-player
    /// `save_world` folds the C# autosave pair (`Main.cs:20040-20044`:
    /// `saveToonWhilePlaying` -> `Player.SavePlayer` -> `InternalSavePlayer`,
    /// then `saveAndPlay` -> `WorldFile.SaveWorld`) and the quit pair
    /// (`WorldGen.cs:6616-6621`) into one funnel, so a `player = None`
    /// `save_world` still writes the manager's file — partial condition
    /// progress included. This witness pins that documented fold; the
    /// `save_and_quit` route is pinned separately
    /// (`w4_c36_save_and_quit_writes_the_achievement_state`).
    ///
    /// a20-015 — partial progress must NOT close any achievement row: every
    /// NPC id on SLAYER_OF_WORLDS (13/14/15 included) also closes a
    /// single-condition row (`WORM_FODDER`, `AchievementInitializer.cs:52-54`),
    /// whose `OnCompleted` fires `AchievementManager.AchievementCompleted`
    /// (`AchievementManager.cs:200-207` -> `Save()`), writing the file during
    /// `notify` — so a witness using `NpcKilled(13)` proves nothing about
    /// `save_world`. The fishing "Finish" ladder (`AchievementInitializer.cs:
    /// 272-283`; the same partial-progress rig as
    /// `w4_c36_save_and_quit_writes_the_achievement_state`) closes no row.
    #[test]
    fn save_world_writes_the_achievement_condition_state() {
        use crate::achievements::{self, AchievementManager};
        let dir = ach_scratch("achievements-save");
        let path = dir.join("world.trwld");
        let ach_path = dir.join("achievements.trdat");
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.player = None;
        app.settings.map_enabled = false;
        app.achievements.save_path = Some(ach_path.clone());
        // Partial progress only — one fishing quest counts toward the
        // 10/25/50/200 "Finish" rows, none of them closes, so NO completion
        // save fires; only the save_world call site can persist this.
        app.achievements.notify_custom_int("Finish", 1);
        assert!(!ach_path.exists(), "no completion save fired");
        app.save_world();
        assert!(
            ach_path.exists(),
            "the folded save_world (saveToonWhilePlaying -> SaveWorld) wrote the achievements file"
        );
        let mut fresh = AchievementManager::registry();
        achievements::load(&ach_path, &mut fresh);
        let trout = fresh
            .list
            .iter()
            .find(|a| a.name == "TROUT_MONKEY")
            .unwrap();
        assert_eq!(
            trout.conditions[0].value, 1,
            "the partial condition rode the save"
        );
        assert!(!trout.conditions[0].completed, "one of 25 is not a quest");
        assert!(!trout.completed, "the row stays open");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// `AchievementManager.AchievementCompleted` (`AchievementManager.cs:200-207`)
    /// saves on the completion event itself — the second vanilla call site.
    #[test]
    fn completing_an_achievement_writes_the_file_immediately() {
        use crate::achievements::{self, AchievementManager, CondKind};
        let dir = ach_scratch("achievements-completion");
        let ach_path = dir.join("achievements.trdat");
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.achievements.save_path = Some(ach_path.clone());
        assert_eq!(
            app.achievements.notify(CondKind::NpcKilled(4)),
            Some("EYE_ON_YOU")
        );
        assert!(ach_path.exists(), "the completion hook wrote the file");
        let mut fresh = AchievementManager::registry();
        achievements::load(&ach_path, &mut fresh);
        assert!(
            fresh
                .list
                .iter()
                .any(|a| a.name == "EYE_ON_YOU" && a.completed),
            "the completed row is on disk"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-c36 — the row-targeted `complete_condition` saves on completion
    /// too (`AchievementManager.cs:200-207` — the `AchievementCompleted`
    /// event fires from `Achievement.OnConditionComplete` regardless of
    /// which hook closed the last condition).
    #[test]
    fn w4_c36_the_row_targeted_completion_writes_the_file() {
        use crate::achievements::{self, AchievementManager};
        let dir = ach_scratch("achievements-row-targeted");
        let ach_path = dir.join("achievements.trdat");
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.achievements.save_path = Some(ach_path.clone());
        assert_eq!(
            app.achievements.complete_condition("I_AM_LOOT", "Peek"),
            Some("I_AM_LOOT")
        );
        assert!(ach_path.exists(), "the completion hook wrote the file");
        let mut fresh = AchievementManager::registry();
        achievements::load(&ach_path, &mut fresh);
        assert!(
            fresh.list.iter().any(|a| a.name == "I_AM_LOOT" && a.completed),
            "the completed row is on disk"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-c36 — the save-route audit: `Player.InternalSavePlayer`'s first
    /// statement (`Player.cs:55423`) is the ONLY external `Save()` call site
    /// in the C# (the others are the manager's own completion/Clear paths).
    /// The port's `save_and_quit` funnels through `save_world`
    /// (`WorldGen.cs:6610-6633`'s `Player.SavePlayer` `:6616` + `WorldFile.SaveWorld`
    /// `:6621` pair), so the quit route writes the achievements file too.
    ///
    /// The partial-progress witness is the fishing "Finish" ladder, NOT an
    /// `NpcKilled` id: every NPC id on `SLAYER_OF_WORLDS` also closes its own
    /// single-condition row (13/14/15 close `WORM_FODDER`, `Achievement
    /// Initializer.cs:52-54`; 4 closes `EYE_ON_YOU`; ... — the same table the
    /// slayer row's 15 conditions reuse, `:287-291`), and
    /// `Achievement.OnConditionComplete` fires `OnCompleted` the moment a
    /// row's LAST condition closes (`Achievement.cs:93-108`), which saves
    /// through `AchievementManager.AchievementCompleted`
    /// (`AchievementManager.cs:200-207`). The four "Finish" rows (10/25/50/200)
    /// share the counter but none is
    /// reachable from one increment, so the row set stays open.
    #[test]
    fn w4_c36_save_and_quit_writes_the_achievement_state() {
        use crate::achievements::{self, AchievementManager};
        let dir = ach_scratch("achievements-quit");
        let path = dir.join("world.trwld");
        let ach_path = dir.join("achievements.trdat");
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world_path = path.clone();
        app.player = None;
        app.settings.map_enabled = false;
        app.achievements.save_path = Some(ach_path.clone());
        // Partial progress only — one fishing quest counts toward the
        // 10/25/50/200 "Finish" rows, none of them closes, so NO completion
        // event fires; only the quit route's save call can persist this.
        app.achievements.notify_custom_int("Finish", 1);
        assert!(!ach_path.exists(), "no completion save fired");
        app.save_and_quit();
        assert!(ach_path.exists(), "the quit route wrote the achievements file");
        let mut fresh = AchievementManager::registry();
        achievements::load(&ach_path, &mut fresh);
        let row = |name: &str| {
            fresh
                .list
                .iter()
                .find(|a| a.name == name)
                .unwrap_or_else(|| panic!("{name} in the registry"))
        };
        let trout = row("TROUT_MONKEY");
        assert_eq!(trout.conditions[0].value, 1, "the partial count rode the quit save");
        assert!(!trout.conditions[0].completed, "one of 25 is not a quest");
        assert!(!trout.completed, "the row stays open");
        // The far rungs share the counter and stay far from their maxima.
        assert_eq!(row("SUPREME_HELPER_MINION").conditions[0].value, 1);
        assert!(!row("SUPREME_HELPER_MINION").completed);
        crate::test_world_helpers::remove_scratch(&dir);
    }
    /// W4-g47 — the world-load settle hook (`WorldFile.cs:746-776`) rides
    /// `App::new` (the shared boot + `swap_world` construction). A suspended
    /// water blob settles to the floor through the real constructor, and the
    /// load context drops back to the runtime state. Written, NOT run
    /// (code-only mode).
    #[test]
    fn w4_g47_app_new_settles_a_suspended_blob() {
        let mut w = World::new("settle".into(), 40, 80);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        // A walled shaft at x=20 (walls x=19/21) down to a floor row at y=70,
        // so only the down arm runs and the blob lands whole at (20, 69) —
        // the row-averaging cannot spread it past the walls.
        for y in 0..=70 {
            for x in [19, 21] {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
            }
        }
        for x in 0..40 {
            let i = w.index(x, 70);
            w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        }
        let b = w.index(20, 10);
        w.tiles[b].liquid = 200;
        w.compute_column_surface();
        w.compute_chunks();
        let app = app_for(
            w,
            WorldSections::native(tr_core::save::WorldSide::default()),
            PathBuf::from("settle.trwld"),
        );
        assert_eq!(app.world.tiles[app.world.index(20, 10)].liquid, 0, "the origin drained");
        assert_eq!(app.world.tiles[app.world.index(20, 69)].liquid, 200, "the blob landed");
        assert!(!app.liquids.quick_settle(), "the load flag dropped");
        let total: i32 = app.world.tiles.iter().map(|t| t.liquid as i32).sum();
        assert_eq!(total, 200, "the load settle conserves the mass");
    }

    /// W4-g47 — the dry-world round-trip guarantee: a dry world's settle is a
    /// byte no-op, so the save/load pins (`chest_rig` is dry) do not move when
    /// the hook runs. The constructor leaves the tile grid and the caller-pinned
    /// `frame_rng` exactly as loaded. Written, NOT run (code-only mode).
    #[test]
    fn w4_g47_app_new_on_a_dry_world_moves_no_liquid_bytes() {
        let w = chest_rig(); // dry — the chest fixture carries no liquid
        let tiles_before = w.tiles.clone();
        let app = app_for(
            w,
            WorldSections::native(tr_core::save::WorldSide::default()),
            PathBuf::from("dry.trwld"),
        );
        assert_eq!(app.world.tiles, tiles_before, "the dry settle mutated no tile");
        assert_eq!(app.liquids.active_len(), 0, "nothing woke");
        assert!(!app.liquids.quick_settle());
    }

    /// `Player.SavePlayer` writes `Main.ActivePlayerFileData.Path`, not a
    /// fresh `GetPlayerPathFromName` resolution: a character created as
    /// `Zealot2.plr` (the duplicate-name walk) re-saves into that file and
    /// never onto `Zealot.plr` — a new walk would skip to `Zealot3.plr` once
    /// the bound file exists, or overwrite the first character.
    #[test]
    fn the_session_resave_targets_the_bound_plr_not_a_fresh_name_walk() {
        let dir = scratch("resave-bound-path");
        let bound = dir.join("Zealot2.plr");
        let file = crate::player_file::PlayerFileWrite {
            name: "Zealot".into(),
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &file).expect("the bound .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            name: "Zealot".into(),
            ..Default::default()
        });
        app.save_player_plr();
        assert!(bound.exists(), "the bound file is the re-save target");
        assert!(
            !dir.join("Zealot.plr").exists(),
            "no fresh name resolution wrote a second same-named file"
        );
        let back =
            crate::player_file::read_player_file(&bound).expect("the bound file still reads");
        assert_eq!(back.name, "Zealot");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0419 (AUDIT a20-009/011): `Player.Serialize` writes the LIVE `hair`
    /// (`Player.cs:55478`), `hairColor` (`:55514-55516`) and `hbLocked`
    /// (`:55612`), not the stale re-read `.plr` copies (the Stylist window
    /// edits `p.hair`/`p.hair_color`; the hotbar lock edits `p.hb_locked`).
    #[test]
    fn resave_writes_the_live_hair_and_hb_lock_not_the_stale_plr() {
        let dir = scratch("live-hair-hb");
        let bound = dir.join("Hair.plr");
        let stale = crate::player_file::PlayerFileWrite {
            name: "Hair".into(),
            hair: 1,
            hair_color: [1, 2, 3],
            hb_locked: false,
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &stale).expect("the stale .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        {
            let p = app.player.as_mut().expect("the fresh spawn");
            p.hair = 7;
            p.hair_color = [10, 20, 30];
            p.hb_locked = true;
        }
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("reads back");
        assert_eq!(back.hair, 7, "live hair style");
        assert_eq!(back.hair_color, [10, 20, 30], "live hairColor R/G/B");
        assert!(back.hb_locked, "live hbLocked");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0323: `Player.Serialize` writes the LIVE `(byte)skinVariant`
    /// (`Player.cs:55494`), `(byte)voiceVariant` (`:55648`) and
    /// `voicePitchOffset` (`:55649`), not the stale re-read `.plr` copies.
    #[test]
    fn a09_0323_resave_writes_live_skin_and_voice_not_stale_plr() {
        let dir = scratch("live-skin-voice");
        let bound = dir.join("Voice.plr");
        let stale = crate::player_file::PlayerFileWrite {
            name: "Voice".into(),
            skin_variant: 0,
            voice_variant: 1,
            voice_pitch_offset: 0.0,
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &stale).expect("the stale .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        {
            let p = app.player.as_mut().expect("the fresh spawn");
            p.skin_variant = 4;
            p.voice_variant = 2;
            p.voice_pitch_offset = -0.25;
        }
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("reads back");
        assert_eq!(back.skin_variant, 4, "live skinVariant");
        assert_eq!(back.voice_variant, 2, "live voiceVariant");
        assert_eq!(back.voice_pitch_offset, -0.25, "live voicePitchOffset");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0324: `Player.Serialize` writes the LIVE `newPlayer.hideInfo[]`
    /// (`Player.cs:55613-55616`), not the stale read copy. (The remaining
    /// fields of the finding have no live port field yet and stay on the
    /// read-back rows.)
    #[test]
    fn a09_0324_resave_writes_live_hide_info_not_stale_plr() {
        let dir = scratch("live-hide-info");
        let bound = dir.join("Info.plr");
        let stale = crate::player_file::PlayerFileWrite {
            name: "Info".into(),
            hide_info: [false; 13],
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &stale).expect("the stale .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        {
            let p = app.player.as_mut().expect("the fresh spawn");
            p.hide_info[3] = true;
            p.hide_info[12] = true;
        }
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("reads back");
        assert!(
            back.hide_info[3] && back.hide_info[12],
            "live hideInfo rows"
        );
        assert!(!back.hide_info[0], "unchanged slot stays off");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0325: `MapHelper.SaveMap`'s catch (`MapHelper.cs:3039-3047`)
    /// appends the failure to `client-crashlog.txt`; both `.map` write arms
    /// (player folder + world-stem sidecar) route their error through the
    /// crash log, not only `log::warn!`. Source-scanned in the loop.rs witness
    /// style (the crash log is the CWD file, so a live failure test would
    /// pollute the test runner's working directory).
    #[test]
    fn a09_0325_map_save_failure_appends_crashlog() {
        let src = include_str!("saveglue.rs").replace("\r\n", "\n");
        let at = src
            .find("pub(crate) fn save_map(&mut self)")
            .expect("save_map exists");
        let body = &src[at..at + src[at..].find("pub(crate) fn load_map").expect("next fn")];
        assert!(
            body.contains("crate::append_crash_log(")
                && body.contains("\"client-crashlog.txt\""),
            "save_map writes the crash log like MapHelper.cs:3043"
        );
        let vanilla = body
            .find("map.save_map(&self.world, &vanilla)")
            .expect("the player-folder arm exists");
        let stem = body
            .find("map.save_map(&self.world, &stem)")
            .expect("the stem arm exists");
        let stem_let = body
            .find("let stem = persist::map_path_for_player")
            .expect("the stem path");
        assert!(
            body[vanilla..stem_let].contains("crash_log(&e);"),
            "the player-folder Err arm appends client-crashlog.txt"
        );
        assert!(
            body[stem..].contains("crash_log(&e);"),
            "the stem Err arm appends client-crashlog.txt"
        );
    }

    /// c0418 (AUDIT a20-006/007/008/010): `Player.Serialize` writes the LIVE
    /// `hairDye` (`Player.cs:55479`), `extraAccessory` (`:55499`),
    /// `unlockedBiomeTorches` (`:55500`) and `UsingBiomeTorches` (`:55501`),
    /// not the stale re-read `.plr` copies.
    #[test]
    fn resave_writes_the_live_unlocks_not_the_stale_plr() {
        let dir = scratch("live-unlocks");
        let bound = dir.join("Live.plr");
        // The stale file: all four off.
        let stale = crate::player_file::PlayerFileWrite {
            name: "Live".into(),
            hair_dye: 0,
            extra_accessory: false,
            unlocked_biome_torches: false,
            builder_acc_status: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &stale).expect("the stale .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        {
            let p = app.player.as_mut().expect("the fresh spawn");
            p.hair_dye = 15;
            p.extra_accessory = true;
            p.unlocked_biome_torches = true;
            p.set_using_biome_torches(true);
        }
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("reads back");
        assert_eq!(back.hair_dye, 15, "live hairDye");
        assert!(back.extra_accessory, "live extraAccessory");
        assert!(back.unlocked_biome_torches, "live unlockedBiomeTorches");
        assert!(back.using_biome_torches, "live UsingBiomeTorches getter");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0006: the live `App.coins` purse is materialised into the `.plr`
    /// coin stacks 50..53 on save (`Utils.CoinsSplit`, `Player.cs:55547-55553`);
    /// a purchase that only debited the aggregate purse stays debited on the
    /// next load instead of being refunded from the stale stacks.
    #[test]
    fn a09_0006_resave_materialises_the_live_purse_into_coin_stacks() {
        let dir = scratch("live-purse");
        let bound = dir.join("Purse.plr");
        let stale = crate::player_file::PlayerFileWrite {
            name: "Purse".into(),
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &stale).expect("the stale .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.coins = 1_234_567;
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("reads back");
        assert_eq!(back.inventory[50], (71, 67, 0), "copper");
        assert_eq!(back.inventory[51], (72, 45, 0), "silver");
        assert_eq!(back.inventory[52], (73, 23, 0), "gold");
        assert_eq!(back.inventory[53], (74, 1, 0), "platinum");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0002: the `.plr` bank/bank2/bank3/bank4 blocks (`Player.cs:56175-56224`)
    /// hydrate `Player.banks` at `App::new`; a save then keeps the items
    /// instead of overwriting the file with the live empty banks.
    #[test]
    fn a09_0002_app_new_hydrates_the_plr_banks_and_resaves_them() {
        let dir = scratch("bank-hydration");
        let plr = dir.join("Banker.plr");
        let mut file = crate::player_file::PlayerFileWrite {
            name: "Banker".into(),
            ..Default::default()
        };
        file.bank[0] = (9, 5, 0);
        file.bank2[1] = (3, 7, 0);
        file.bank3[2] = (4, 2, 0);
        file.bank4[3] = (5, 1, 0, true);
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
        let world_path = dir.join("w.trwld");
        let mut app = App::new(
            settings::Settings::default(),
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            world_path,
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(plr.clone()),
            crate::audio::Audio::default(),
            crate::audio::MusicSystem::default(),
        );
        let p = app.player.as_ref().expect("the player");
        assert_eq!((p.banks[0][0].kind, p.banks[0][0].count), (9, 5));
        assert_eq!((p.banks[1][1].kind, p.banks[1][1].count), (3, 7));
        assert_eq!((p.banks[2][2].kind, p.banks[2][2].count), (4, 2));
        assert_eq!((p.banks[3][3].kind, p.banks[3][3].count), (5, 1));
        assert!(p.vault_favorites[3], "bank4 favorited bit");
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&plr).expect("reads back");
        assert_eq!(back.bank[0], (9, 5, 0));
        assert_eq!(back.bank2[1], (3, 7, 0));
        assert_eq!(back.bank3[2], (4, 2, 0));
        assert_eq!(back.bank4[3], (5, 1, 0, true));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// f2 L1-6 — a native `.trwld` load applies the v20 per-world Journey
    /// powers to `App.creative_powers` (the `.wld` section-11 twin). The old
    /// path only called `apply_persistent` for `from_wld`, so a reload reset
    /// every freeze/time-rate/biome-spread setting.
    #[test]
    fn f2_l1_6_a_native_trwld_restores_the_per_world_powers() {
        use crate::creative::PowerId;
        use tr_core::wld::sections::creative_powers::{WldCreativePowers, WldCreativeValue};
        let side = tr_core::save::WorldSide {
            creative_powers: WldCreativePowers {
                records: vec![
                    (0, WldCreativeValue::Bool(true)),     // FreezeTime
                    (8, WldCreativeValue::F32(0.5)),       // ModifyTimeRate cache 0.5 → x12
                    (13, WldCreativeValue::Bool(true)),    // StopBiomeSpread
                ],
            },
            ..Default::default()
        };
        let app = app_for(
            World::new("Journey".into(), 32, 32),
            WorldSections::native(side),
            PathBuf::from("journey.trwld"),
        );
        assert!(
            app.creative_powers.toggle(PowerId::FreezeTime),
            "FreezeTime restored"
        );
        assert_eq!(
            app.creative_powers.slider(PowerId::TimeRate),
            12.0,
            "time rate restored"
        );
        assert!(
            app.creative_powers.stop_biome_spread(),
            "StopBiomeSpread restored"
        );
    }

    /// c3649/c3650/c3651/c3652/c3655/c3658/c3659/c3660/c3661/c3662 — the re-save
    /// writes the LIVE dd2-any latch, `voidVaultInfo` bit 0, bed spawn row and
    /// bank4 favourited flags, not the stale re-read `.plr` copies
    /// (`Player.cs:55510`, `:55586`, `:55600-55611`, `:55579-55585`).
    #[test]
    fn resave_writes_live_dd2_vault_spawn_and_bank4_favorites() {
        let dir = scratch("live-dd2-vault-spawn");
        let bound = dir.join("Vault.plr");
        let stale = crate::player_file::PlayerFileWrite {
            name: "Vault".into(),
            void_vault_info: 0xFE, // bit 0 off, other bits on
            spawn_points: vec![(1, 2, 999, "Other".into())],
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &stale).expect("the stale .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        let wid = app.world.world_id;
        let wname = app.world.name.clone();
        app.world.dd2_downed_t2 = true;
        app.world.bed_spawn = Some((14, 32));
        {
            let p = app.player.as_mut().expect("the fresh spawn");
            p.void_vault_enabled = true;
            p.vault_favorites[0] = true;
            p.banks[3][0] = ItemSlot {
                kind: 1,
                name: registry::name(1),
                count: 1,
                prefix: 0,
            };
        }
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("reads back");
        assert!(back.downed_dd2_any_difficulty, "live dd2-any latch persisted");
        assert_eq!(back.void_vault_info, 0xFF, "bit 0 live, other bits kept");
        assert_eq!(back.spawn_points[0], (14, 32, wid, wname), "live bed spawn at index 0");
        assert_eq!(back.spawn_points.len(), 2, "other worlds' rows kept");
        assert!(back.bank4[0].3, "live bank4 favorited flag");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0156: the native `.trwld` writes the party-celebrant list as stable
    /// `Npc.uid`s and v29 persists each town record's uid, so a roster whose
    /// uids shifted (an earlier NPC died / a later one arrived) keeps the
    /// celebrants pointing at the same NPCs after the load (no first-tick
    /// renumbering to 1..k loses them).
    #[test]
    fn a09_0156_trwld_native_party_celebrants_keep_uid_across_roster_shift() {
        let dir = scratch("a09-0156-party-uid");
        let path = dir.join("party.trwld");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        let mut first = Npc::new(NpcKind::Guide, 65.0 * 16.0, 108.0 * 16.0, 1, 0.0);
        first.given_name = "First".into();
        first.homeless = true;
        first.home_anchor = Some((65, 105));
        first.uid = 3;
        let mut party = Npc::new(NpcKind::Merchant, 70.0 * 16.0, 108.0 * 16.0, 1, 0.0);
        party.given_name = "Party".into();
        party.homeless = true;
        party.home_anchor = Some((70, 105));
        party.uid = 9;
        app.npcs.push(first);
        app.npcs.push(party);
        app.world_events.genuine_party = true;
        app.world_events.celebrating_npcs = vec![9];
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        let rec = sections
            .native
            .npcs
            .iter()
            .find(|r| r.given_name == "Party")
            .expect("the party NPC record");
        assert_eq!(rec.uid, 9, "the v29 record persists the stable uid");
        assert_eq!(world.party_celebrants, vec![9]);

        let back = app_for(world, sections, path);
        let restored = back
            .npcs
            .iter()
            .find(|n| n.given_name == "Party")
            .expect("the party NPC rides the load");
        assert_eq!(restored.uid, 9, "the restored roster keeps the saved uid");
        assert_eq!(
            back.world_events.celebrating_npcs,
            vec![9],
            "the celebrant list still names the same NPC"
        );
        assert!(
            back.next_npc_uid > 9,
            "new spawns get fresh uids past the saved ones"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0157 / `SaveNPCs:1750-1752`: `homeless` and the raw
    /// `homeTileX/homeTileY` pair are independent fields — `.trwld` writes
    /// the raw flag, not `homeless || home.is_none()`, and the stale pair
    /// survives beside `homeless = true`.
    #[test]
    fn a09_0157_trwld_saves_raw_homeless_flag_not_derived_from_home() {
        let dir = scratch("a09-0157-homeless-raw");
        let path = dir.join("raw.trwld");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(save::WorldSide::default()),
            path.clone(),
        );
        // Housed flag false with no home tile: the raw flag stays false.
        let mut housed_no_home = Npc::new(NpcKind::Merchant, 65.0 * 16.0, 108.0 * 16.0, 1, 0.0);
        housed_no_home.given_name = "NoHomeHoused".into();
        housed_no_home.home = None;
        housed_no_home.homeless = false;
        housed_no_home.uid = 11;
        // Homeless flag true with a stale home pair: the pair survives.
        let mut homeless_stale = Npc::new(NpcKind::Nurse, 70.0 * 16.0, 108.0 * 16.0, 1, 0.0);
        homeless_stale.given_name = "StaleHomeless".into();
        homeless_stale.home = Some((70, 105));
        homeless_stale.homeless = true;
        homeless_stale.uid = 12;
        app.npcs.push(housed_no_home);
        app.npcs.push(homeless_stale);
        app.player = None;
        app.settings.map_enabled = false;
        app.save_world();

        let (world, sections) = crate::app::load_world(&path).expect("the saved world reloads");
        let _ = std::fs::remove_file(&path);
        let raw = sections
            .native
            .npcs
            .iter()
            .find(|r| r.given_name == "NoHomeHoused")
            .expect("the housed record");
        assert!(
            !raw.homeless,
            "homeless is written raw, not derived from home == None"
        );
        assert_eq!((raw.home_x, raw.home_y), (-1, -1));
        let stale = sections
            .native
            .npcs
            .iter()
            .find(|r| r.given_name == "StaleHomeless")
            .expect("the homeless record");
        assert!(stale.homeless);
        assert_eq!(
            (stale.home_x, stale.home_y),
            (70, 105),
            "the stale home pair survives beside homeless = true"
        );
        let back = app_for(world, sections, path);
        let restored_raw = back
            .npcs
            .iter()
            .find(|n| n.given_name == "NoHomeHoused")
            .expect("the record rides the load");
        assert!(!restored_raw.homeless, "the raw false flag survives the reload");
        assert_eq!(restored_raw.home, None);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0159 / `Player.cs:55425-55430`: `InternalSavePlayer` skips
    /// `InternalSavePlayerFile` under `Main.ServerSideCharacter` — the local
    /// `.plr` must stay byte-identical when the server owns the character.
    #[test]
    fn a09_0159_ssc_skips_the_local_plr_save() {
        let dir = scratch("a09-0159-ssc");
        let bound = dir.join("Ssc.plr");
        let file = crate::player_file::PlayerFileWrite {
            name: "Ssc".into(),
            life: 200,
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &file).expect("seed .plr");
        let before = std::fs::read(&bound).expect("seed bytes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.player = Some(crate::player::Player::spawn(&app.world));
        if let Some(p) = app.player.as_mut() {
            p.hp = 37;
        }
        app.world.server_side_character = true;
        app.save_player_plr();
        let after = std::fs::read(&bound).expect("bytes after");
        assert_eq!(
            before, after,
            "the SSC server owns the character; the local .plr is untouched"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0160 / `Player.cs:55475`: the serialised name is the active card's
    /// `Player.name` (`player_name`), never a stale creation draft; the draft's
    /// difficulty cannot bleed into B's `.plr` either.
    #[test]
    fn a09_0160_stale_session_draft_does_not_rename_another_cards_plr() {
        let dir = scratch("a09-0160-stale-draft");
        let bound = dir.join("B.plr");
        let file_b = crate::player_file::PlayerFileWrite {
            name: "B".into(),
            difficulty: 0,
            ..Default::default()
        };
        crate::player_file::write_player_file(&bound, &file_b).expect("B.plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.player = Some(crate::player::Player::spawn(&app.world));
        let loaded_b = crate::player_file::read_player_file(&bound).expect("B.plr reads back");
        app.apply_loaded_character(&loaded_b);
        // A stale draft for the freshly created "A" (hardcore stand-in).
        app.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            name: "A".into(),
            difficulty: 2,
            ..Default::default()
        });
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("B.plr reads back");
        assert_eq!(back.name, "B", "B's .plr keeps its own name");
        assert_eq!(back.difficulty, 0, "B's difficulty is not overwritten by A's draft");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0223 (AUDIT-5): saving must not silently drop the session when the
    /// old `.plr` cannot be re-read — C# serialises the already-loaded
    /// `Player` (`Player.cs:55440-55471`); the live fields still land over the
    /// created-character base and the corrupt bytes are kept as `.bak`.
    #[test]
    fn a5_c0223_save_keeps_progress_when_plr_is_unreadable() {
        let dir = scratch("c0223-corrupt");
        let bound = dir.join("Broken.plr");
        std::fs::write(&bound, b"not a player file").expect("seed corrupt bytes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.player_name = "Broken".into();
        if let Some(p) = app.player.as_mut() {
            p.hp = 77;
        }
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound)
            .expect("the live save replaced the unreadable file");
        assert_eq!(back.name, "Broken");
        assert_eq!(back.life, 77, "the session's live life was written");
        assert!(
            crate::player_file::backup_path(&bound).exists(),
            "the old corrupt bytes stay in .bak"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0223 (AUDIT-5): a rejected saved prefix in the old `.plr` must not
    /// draw `Main.rand` on every save (`Player.Serialize` never loads or
    /// re-rolls prefixes; that draw belongs to `LoadPlayer` only).
    #[test]
    fn a5_c0223_save_does_not_advance_global_rng_on_rejected_prefix() {
        use tr_core::UnifiedRandom;
        let kind = 3507u16;
        let rejected = (1u8..=120)
            .find(|&p| {
                let mut rng = UnifiedRandom::new(1234);
                let before = rng.clone();
                let _ = crate::prefix::apply_loaded_prefix(kind, p, &mut rng);
                rng != before
            })
            .expect("a prefix rejected by the sword");
        let dir = scratch("c0223-rng");
        let bound = dir.join("Prefix.plr");
        let mut seeded = crate::player_file::PlayerFileWrite {
            name: "Prefix".into(),
            ..Default::default()
        };
        seeded.inventory[0] = (kind as i32, 1, rejected);
        crate::player_file::write_player_file(&bound, &seeded).expect("seed .plr writes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.player = None; // no live block: the read base would be written back
        app.player_name = "Prefix".into();
        *app.rngs.global() = UnifiedRandom::new(424242);
        let before = app.rngs.global().clone();
        app.save_player_plr();
        assert_eq!(
            *app.rngs.global(),
            before,
            "saving must not draw Main.rand for a rejected saved prefix"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0223 (AUDIT-5): a missing `.plr` with a stale `.plr.bak` is a first
    /// save, not a load — the save must not promote/consume the `.bak` as a
    /// side effect of re-reading the file (`Player.cs:55453-55456` copies the
    /// old file to `.bak` only when it exists).
    #[test]
    fn a5_c0223_missing_plr_does_not_promote_backup_on_save() {
        let dir = scratch("c0223-missing-bak");
        let bound = dir.join("Fresh.plr");
        let bak = crate::player_file::backup_path(&bound);
        let backup = crate::player_file::PlayerFileWrite {
            name: "Backup".into(),
            life: 222,
            ..Default::default()
        };
        crate::player_file::write_player_file(&bak, &backup).expect("stale .bak writes");
        let bak_bytes = std::fs::read(&bak).expect("bak bytes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.player = None;
        app.player_name = "Fresh".into();
        app.save_player_plr();
        assert_eq!(
            std::fs::read(&bak).expect("bak still present"),
            bak_bytes,
            "save must leave the stale .bak untouched"
        );
        let back = crate::player_file::read_player_file(&bound).expect("fresh .plr reads");
        assert_eq!(back.name, "Fresh");
        assert_eq!(back.life, 100, "first save uses the fresh base, not the .bak");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0223 (AUDIT-5): a corrupt `.plr` must not promote its stale `.bak` as
    /// a save side effect (`Player.GetFileData`'s `.bak` promotion is a LOAD
    /// step; `InternalSavePlayerFile` copies the old `.plr` to `.bak`). The
    /// live save still lands instead of aborting silently.
    #[test]
    fn a5_c0223_corrupt_plr_save_does_not_promote_backup() {
        let dir = scratch("c0223-corrupt-bak");
        let bound = dir.join("Corrupt.plr");
        let bak = crate::player_file::backup_path(&bound);
        let backup = crate::player_file::PlayerFileWrite {
            name: "Backup".into(),
            life: 222,
            ..Default::default()
        };
        crate::player_file::write_player_file(&bak, &backup).expect("stale .bak writes");
        std::fs::write(&bound, b"corrupt-bytes").expect("seed corrupt .plr");
        let corrupt_bytes = std::fs::read(&bound).expect("corrupt bytes");
        let mut app = app_for(
            chest_rig(),
            WorldSections::native(tr_core::save::WorldSide::default()),
            dir.join("w.trwld"),
        );
        app.play_player = Some(bound.clone());
        app.player = None;
        app.player_name = "Live".into();
        app.save_player_plr();
        let back = crate::player_file::read_player_file(&bound).expect("live save is readable");
        assert_eq!(back.name, "Live");
        assert_eq!(back.life, 100, "the stale .bak was not promoted as the base");
        assert_eq!(
            std::fs::read(&bak).expect("bak bytes"),
            corrupt_bytes,
            "InternalSavePlayerFile copies the previous .plr bytes into .bak"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0712: one `save_map` call increments the map-file revision ONCE (the
    /// single C# `IncrementAndWrite`, `MapHelper.cs:3079`); the K5-7 world-stem
    /// carrier mirrors the vanilla bytes and shares the same revision.
    #[test]
    fn a5_c0712_save_map_increments_revision_once() {
        let dir = scratch("a5-c0712-map-rev");
        let mut app =
            crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.settings.map_enabled = true;
        app.world_path = dir.join("RevWorld.wld");
        app.world.world_id = 4242;
        app.world.generator_version = 0;
        let player = dir.join("Players").join("Alice.plr");
        app.play_player = Some(player.clone());
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.save_map();
        let vanilla = tr_core::map::vanilla_map_paths(&player, 4242, 0, &app.world.unique_id)
            .into_iter()
            .next()
            .expect("a vanilla path candidate");
        let stem = crate::persist::map_path_for_player(&app.world_path, &player);
        assert_ne!(vanilla, stem, "the stem carrier is a distinct file");
        let v = std::fs::read(&vanilla).expect("vanilla .map written");
        let s = std::fs::read(&stem).expect("stem carrier written");
        assert_eq!(v, s, "the K5-7 carrier is a byte copy of the vanilla .map");
        let meta = |b: &[u8]| tr_core::map::read_map_metadata(b).expect("map metadata");
        assert_eq!(meta(&v), (1, false), "first save: revision 1, not 2");
        assert_eq!(meta(&s), (1, false), "carrier shares the single revision");
        app.save_map();
        let v2 = std::fs::read(&vanilla).expect("vanilla .map re-written");
        assert_eq!(meta(&v2), (2, false), "second save: revision 2, not 4");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// C0713: `save_world` checks the `finish_world_write` result at both
    /// format branches and aborts (returns) when the write did not validate or
    /// the backup rotation failed, instead of discarding the bool.
    #[test]
    fn a5_c0713_save_world_checks_finish_world_write_result() {
        let src = include_str!("saveglue.rs").replace("\r\n", "\n");
        let at = src
            .find("pub(crate) fn save_world(&mut self)")
            .expect("save_world");
        let end = src[at..]
            .find("fn wld_sections(&mut self)")
            .map(|i| at + i)
            .expect("wld_sections follows save_world");
        let body = &src[at..end];
        assert_eq!(
            body.matches("finish_world_write(").count(),
            2,
            "two world format call sites"
        );
        assert_eq!(
            body.matches("if !finish_world_write(").count(),
            2,
            "both call sites check the result (C0713)"
        );
    }
}
