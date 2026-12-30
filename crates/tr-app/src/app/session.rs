//! The App's save-session glue — the creation tails (`FinishCreating-
//! Character`/`FinishCreatingWorld`), the implicit session character as a
//! card entry and the erase handlers. (A6: extracted from `main.rs`.)

use crate::app::App;
use crate::app::flow::FrontScreen;
use crate::ui;

impl App {
    /// `FinishCreatingCharacter` (`UICharacterCreation.cs:1725-1732`) minus
    /// the out-of-scope pieces: `TryAutoAssigningHair` (the cloth-style
    /// default, `:630-636`), then the stat/inventory setup is the fresh
    /// player the port already runs, and `Main.LoadPlayers` + `menuMode = 1`
    /// reopen the character select through the real opener. The draft also
    /// saves through `PlayerFileData.CreateAndSave` (`PlayerFileData.cs:50-60`)
    /// as a real `.plr`: the file carries the vanilla fresh-player defaults
    /// (life 100; `statMana` 0 for non-Journey and 20 only for Journey,
    /// `statManaMax` 20 — `Player.cs:1908-1916`/`:56802`,
    /// `UICharacterCreation.cs:1740-1743`) and the starter kit
    /// `SetupPlayerStatsAndInventoryBasedOnDifficulty` hands out
    /// (`UICharacterCreation.cs:1734-1784`), not the ctor's.
    pub(crate) fn finish_creating_character(&mut self) {
        let Some(FrontScreen::CharCreation(state)) = self.front.as_ref() else {
            return;
        };
        let mut draft = state.draft.clone();
        if !state.hair_picked {
            // `TryAutoAssigningHair` (`UICharacterCreation.cs:630-636`).
            if let Some(hair) =
                ui::char_creation::default_hairstyle_for_cloth_style(draft.skin_variant)
            {
                draft.hair = hair;
            }
        }
        draft.name = draft.name.trim().to_string();
        self.player_name = draft.name.clone();
        // A freshly created character has NO item favourites: the C# drafts
        // a bare `new Player()` whose every `Item.favorited` is false, so the
        // App's live `favorite_slots` must not leak into the new `.plr`
        // (L6-11). (`PlayerFileData.CreateAndSave`'s `ClearEntry` at
        // `PlayerFileData.cs:57-58` clears the separate file-favourites
        // list, not the `.plr` bits.)
        // The resolved path is the port's `PlayerFileData.Path` binding: the
        // duplicate-name walk may land on `Zealot2.plr`, and the in-world
        // re-save (`save_player_plr`) and the hardcore erase
        // (`kill_me_for_good`) must target that same file, not re-resolve
        // from the name.
        //
        // `CreateAndSave` -> `Player.SavePlayer` (`PlayerFileData.cs:58`)
        // surfaces a write failure (the error dialog + rethrow abort
        // `FinishCreatingCharacter` before `Main.LoadPlayers` / `menuMode = 1`,
        // `UICharacterCreation.cs:1729-1731`), so a failed save keeps the
        // creation screen with a notice.
        let created = match save_created_character(&draft, 0, self.rngs.global()) {
            Ok(path) => path,
            Err(e) => {
                log::warn!("character save failed: {e}");
                self.front_hint = Some(format!("character creation failed: {e}"));
                return;
            }
        };
        self.front_backup = None;
        self.front = None;
        self.enter_front(FrontScreen::CharSelect);
        // `enter_front(CharSelect)` resets the active-player stand-ins
        // (`UICharacterSelect.OnActivate`, `UICharacterSelect.cs:135-139`, F3)
        // for a plain re-entry; the freshly created draft must survive that
        // reset (this tail records it, BUG-06) and so must the path
        // `CreateAndSave` resolved (`PlayerFileData.Path`), so re-park both
        // after the hop — a plain Back re-entry still clears the stale draft.
        self.play_player = Some(created);
        self.session_draft = Some(draft);
    }

    /// `FinishCreatingWorld` (`UIWorldCreation.cs:977-1000`) →
    /// `WorldGen.CreateNewWorld` (`WorldGen.cs:6553-6571`): the generation
    /// runs on a worker task while `UIWorldLoad` draws the progress
    /// (`Main.MenuUI.SetState(new UIWorldLoad())`, `:6562`); the callback's
    /// `menuMode = 6` tail (`:6545-6548`) reopens the world select on the
    /// next frame (`Main.cs:50834-50837`). The port starts the job
    /// (`App.world_gen_job`) and enters the loading screen; the frame's
    /// `update_world_load` polls the result and hops.
    ///
    /// The metadata pieces the port's `.trwld` header has no fields for —
    /// GameMode/evil (`WorldFile.CreateMetadata`) — are the documented
    /// deviation the listing reads as Classic.
    pub(crate) fn finish_creating_world(&mut self, draft: ui::world_creation::NewWorldDraft) {
        // `CreateNewWorld`'s `UIWorldSelect.NewlyGeneratedWorld` latch
        // (`WorldGen.cs:6555`) is the world-select's "new" badge (K5-10); the
        // completion poll parks the saved path on `App.newly_generated_world`
        // and `enter_front` stamps the matching card.
        match crate::app::worldgen_job::WorldGenJob::start(&draft) {
            Some(job) => {
                // A08-0254 / `Main.cs:49719-49722`: `if (noTrapsWorld) boulderLogo = true;`
                // — `WorldGen.Reset` sets `Main.noTrapsWorld` for the NoTraps seed
                // (`WorldGen.cs:11143`), latching Logo5/Logo6 for the session.
                if job.seed_flags.contains(tr_core::seeds::SeedFlags::NO_TRAPS) {
                    crate::menu::set_boulder_logo(true);
                }
                // W4-g24 — `worldGenCallback`'s HEAD (`WorldGen.cs:6539`):
                // `SoundEngine.PlaySound(10)` before `GenerateWorld` runs.
                // Case 10 (`LegacySoundPlayer.cs:750-759`) is the
                // single-voice menu slot (Stop the old `Menu_Open` +
                // re-create) and draws NOTHING — the 2D menu play rides no
                // RNG stream. The completion tail (`:6549`) already plays in
                // `update_world_load`.
                self.audio.play_menu("Menu_Open");
                let mut state = ui::world_load::WorldLoadState::new();
                state.flags = job.flags;
                state.evil_crimson = job.crimson;
                state.random_evil = job.random_evil;
                self.world_gen_job = Some(job);
                self.front_backup = None;
                self.front = None;
                self.enter_front(FrontScreen::WorldLoad(Box::new(state)));
            }
            None => {
                // The worlds dir cannot resolve — the port's own failure
                // notice (the vanilla `Main.WorldPath` always resolves).
                self.front_hint =
                    Some("world creation failed: cannot resolve the worlds directory".into());
                self.front_backup = None;
                self.front = None;
                self.enter_front(FrontScreen::WorldSelect);
            }
        }
    }

    /// The implicit session character as a card entry: the fresh `Player`
    /// defaults — difficulty 0 (`Player.cs:1638`), life 100 (`:1908`/`:1912`),
    /// mana_max 20 (`:56802`) — with the live player's maxima taking over once it is
    /// loaded (the card's life/mana lines read `_data.Player.statLifeMax`/
    /// `statManaMax`, `UICharacterListItem.cs:338-342`), named by the port's
    /// seeded `player_name`, overridden by
    /// the recorded creation draft once one is created
    /// (`FinishCreatingCharacter`'s port). No `.plr` backs it directly, so it
    /// is not deletable (`Main.ErasePlayer` needs a file) and always
    /// playable; a same-named saved file replaces it in the list.
    pub(crate) fn session_entry(&self) -> ui::save_list::PlayerEntry {
        ui::save_list::PlayerEntry {
            name: self
                .session_draft
                .as_ref()
                .map_or_else(|| self.player_name.clone(), |d| d.name.clone()),
            difficulty: self.session_draft.as_ref().map_or(0, |d| d.difficulty),
            life_max: self.player.as_ref().map_or(100, |p| p.max_hp),
            mana_max: self.player.as_ref().map_or(20, |p| p.mana_max),
            is_favorite: false,
            playable: true,
            load_status: 0,
            deletable: false,
            path: None,
            // The session character's appearance: the creation draft's
            // colours when the session came out of character creation
            // (`Main.PendingPlayer` carries them, `UICharacterSelect.cs:110`),
            // else `new Player()`'s initializers (`Player.cs:2538-2550`).
            // The session character's favourites live on the `App`
            // (`favorite_slots`); the file's bitfield hydrates the disk
            // cards (`Main.PendingPlayer`'s slots), so the stand-in starts
            // empty here.
            inv_favorites: 0,
            // No `.plr` backs the session stand-in: `TimeSpan.Zero` and no
            // saved timestamp (`0` sorts it after the real saves).
            play_time_ticks: 0,
            last_played: 0,
            appearance: match &self.session_draft {
                Some(d) => ui::save_list::Appearance {
                    hair: d.hair,
                    skin_variant: d.skin_variant,
                    colors: [
                        [d.hair_color[0], d.hair_color[1], d.hair_color[2]],
                        [d.skin_color[0], d.skin_color[1], d.skin_color[2]],
                        [d.eye_color[0], d.eye_color[1], d.eye_color[2]],
                        [d.shirt_color[0], d.shirt_color[1], d.shirt_color[2]],
                        [d.undershirt_color[0], d.undershirt_color[1], d.undershirt_color[2]],
                        [d.pants_color[0], d.pants_color[1], d.pants_color[2]],
                        [d.shoe_color[0], d.shoe_color[1], d.shoe_color[2]],
                    ],
                    ..ui::save_list::Appearance::default()
                },
                None => ui::save_list::Appearance::default(),
            },
        }
    }

    /// W4-g66 gap-fill — the appearance producer: the session draft's look
    /// lands on the live player at world entry (`Main.ActivePlayerFileData.
    /// Player` carries the loaded/created character; the port's `CharPlay` is
    /// routing-only, spec §9.4, so the draft is the active player — the
    /// `active_player_difficulty` precedent). C0224: every draft colour
    /// (`hairColor`/`skinColor`/`eyeColor`/`shirtColor`/`underShirtColor`/
    /// `pantsColor`/`shoeColor`, `Player.cs:55517-55534`), plus `hair` and
    /// `skinVariant` (`:55478`/`:55494`), is copied — the live `Player` models
    /// all of them and `save_player_plr` serialises the live fields. No draft =
    /// the `new Player()` initializers already on the struct. The `.plr`-backed
    /// load rides the f44 save lane (`PlayerFile.eye_color` etc.).
    pub(crate) fn apply_session_appearance(&mut self) {
        // A played `.plr` is the look's source: `App::new` hydrated its
        // `hair`/`hairColor`/`skinVariant`/`eyeColor`/`underShirtColor` from
        // the file (`Player.cs:55158`/`:55213`/`:55279-55285`). The session draft is only the
        // stand-in for a file-less character (a debug/fake card, the boot
        // backdrop), which is why it may not overwrite a real card's colours.
        if self.play_player.is_some() {
            return;
        }
        let Some(d) = self.session_draft.as_ref() else {
            return;
        };
        let (hair, skin_variant) = (d.hair, d.skin_variant as u8);
        let (hair_color, skin_color) = (rgb(d.hair_color), rgb(d.skin_color));
        let (eye, shirt) = (d.eye_color, rgb(d.shirt_color));
        let (under, pants) = (d.undershirt_color, rgb(d.pants_color));
        let shoe = rgb(d.shoe_color);
        if let Some(p) = self.player.as_mut() {
            p.hair = hair;
            p.skin_variant = skin_variant;
            p.hair_color = hair_color;
            p.skin_color = skin_color;
            p.eye_color = eye;
            p.shirt_color = shirt;
            p.under_shirt_color = under;
            p.pants_color = pants;
            p.shoe_color = shoe;
        }
    }

    /// `Main.ErasePlayer` (`Main.cs:5032-5054`): a disk-backed card deletes
    /// its `.plr` (the `.bak` and the folder side ride along in
    /// `save_list::erase_player`); a disk-less entry (the session stand-in or
    /// a fake) drops in memory only - the reopen's re-list rebuilds from the
    /// (unchanged) disk state. The card is removed only when the delete
    /// succeeded, mirroring the C# `LoadPlayers` re-list (`Main.cs:5049`):
    /// a locked `.plr` keeps its card.
    pub(crate) fn erase_player_entry(&mut self, index: usize) {
        let path = self.players.get(index).and_then(|e| e.path.clone());
        match ui::save_list::erase_player(path.as_deref()) {
            Ok(()) => {
                if index < self.players.len() {
                    self.players.remove(index);
                }
            }
            Err(e) => log::warn!("player erase failed: {e:#}"),
        }
    }

    /// `Main.EraseWorld` (`Main.cs:5056-5078`): the `.trwld`, its sidecars and
    /// the `.bak`/`.bak2`..`.bak9` chain all go (`save_list::erase_world`,
    /// `Main.cs:5060-5067`). The C# then re-lists (`Main.LoadWorlds`, `:5073`),
    /// so the erased card leaves `self.worlds` immediately on a successful
    /// delete (a failed delete keeps the list, the C# catch skips the reload).
    pub(crate) fn erase_world_entry(&mut self, index: usize) {
        if let Some(path) = self.worlds.get(index).and_then(|w| w.path.clone()) {
            match ui::save_list::erase_world(&path) {
                Ok(()) => {
                    if index < self.worlds.len() {
                        self.worlds.remove(index);
                    }
                }
                Err(e) => log::warn!("world erase failed: {e:#}"),
            }
        }
    }

    /// `UICharacterListItem.OnFinishedSettingName`'s `_data.Rename(newName)`
    /// (`:209-215` -> `PlayerFileData.Rename`, `IO/PlayerFileData.cs:210-217`):
    /// the trimmed name lands on the card's `.plr` through the read-modify-
    /// write (`player_file::rename_player_file` — the port has no live
    /// `Player` per card, so the file IS the rename target, research/19 M1).
    /// The session stand-in IS the live player (`PlayerFileData.Rename` sets
    /// `Player.name`), so its rename lands on `player_name`/`session_draft`
    /// and survives the `OpenCharacterSelectUI` re-list. A `TR_FAKE_CHARS`
    /// fake renames in memory only — the re-list rebuilds it (the same shape
    /// as the fake erase). A failed write keeps the old name and notices
    /// (the port's `front_hint`, the vanilla `FancyErrorPrinter` dialog is
    /// out of scope).
    pub(crate) fn rename_player_entry(&mut self, index: Option<usize>, new_name: &str) {
        let Some(i) = index else {
            return;
        };
        let (path, old_name) = match self.players.get(i) {
            Some(e) => (e.path.clone(), e.name.clone()),
            None => return,
        };
        if let Some(path) = path {
            // C0714: C# `PlayerFileData.Rename` (`IO/PlayerFileData.cs:210-217`)
            // sets `Player.name` and calls `SavePlayer` — no load and no RNG
            // draw. A rejected saved prefix in this file still re-validates on
            // the rename parse, so that parse runs on its own deterministic
            // `UnifiedRandom(0)` (`rename_player_file`) and never perturbs
            // `rngs.global()`.
            if let Err(e) = crate::player_file::rename_player_file(&path, new_name) {
                log::warn!("character rename failed: {e}");
                self.front_hint = Some(format!("renaming failed: {e}"));
                return;
            }
            if let Some(entry) = self.players.get_mut(i) {
                entry.name = new_name.to_string();
            }
        } else if old_name == self.session_entry().name {
            // The live-player arm (`PlayerFileData.cs:210-217`): the session
            // character's name is the App's `player_name`/creation draft.
            self.player_name = new_name.to_string();
            if let Some(draft) = self.session_draft.as_mut() {
                draft.name = new_name.to_string();
            }
            if let Some(entry) = self.players.get_mut(i) {
                entry.name = new_name.to_string();
            }
        } else if let Some(entry) = self.players.get_mut(i) {
            entry.name = new_name.to_string();
        }
    }

    /// `UIWorldListItem.OnFinishedSettingName`'s `_data.Rename(newDisplayName)`
    /// (`:419-424` -> `WorldFileData.Rename` -> `WorldGen.RenameWorld`,
    /// `IO/WorldFileData.cs:447-456`, `WorldGen.cs:6673-6699`): the trimmed
    /// name lands in the world file's header (`save_list::rename_world` —
    /// the header splice + load→`SaveWorld` round-trip, the file keeps its
    /// stem). `RenameWorldCallBack` also stamps
    /// `UIWorldSelect.NewlyGeneratedWorld = Main.ActiveWorldFileData`
    /// (`:6697`), so the renamed world carries the "new" badge when the
    /// caller's `menuMode = 6` reopen re-lists. A failed write keeps the old
    /// name and notices (the C#'s `loadFailed` arm re-lists without writing,
    /// `WorldGen.cs:6681-6689`).
    pub(crate) fn rename_world_entry(&mut self, index: Option<usize>, new_name: &str) {
        let Some(i) = index else {
            return;
        };
        let path = match self.worlds.get(i) {
            Some(e) => e.path.clone(),
            None => return,
        };
        if let Some(path) = path {
            // a13-save-01-3 / a08-0018 — `Main.WorldRollingBackupsCountToKeep`
            // (`WorldFile.cs:984-991`), the same live setting `save_world`
            // passes; the rename's `SaveWorld` rotates the same `.bak` chain.
            let keep = self.settings.world_rollbacks_to_keep.clamp(1, 9) as usize;
            if !ui::save_list::rename_world(&path, new_name, keep) {
                log::warn!("world rename failed: {}", path.display());
                self.front_hint =
                    Some("renaming failed: the world file could not be rewritten".into());
                return;
            }
            // `UIWorldSelect.NewlyGeneratedWorld = Main.ActiveWorldFileData`
            // (`WorldGen.cs:6697`, the `RenameWorldCallBack` stamp).
            self.newly_generated_world = Some(path);
        }
        if let Some(entry) = self.worlds.get_mut(i) {
            entry.name = new_name.to_string();
        }
    }

    /// `UIWorldLoad.Update`'s Inventory-abort arm (`UIWorldLoad.cs:54-58`):
    /// `QueuedAbort = true` once (the `!QueuedAbort` gate) + sound 11. The
    /// key path calls this on the Inventory press edge; the flag reaches
    /// the worker through the job's atomic (`WorldGenerator.cs:433-437`).
    /// `UIWorldGenDebug.Open()`/`Close()` (`UIWorldLoad.cs:50-53`'s F5 arm →
    /// `UIWorldGenDebug.cs:847-872`): the debug pass-list overlay opens over
    /// the loading screen. The port lands the driver as an overlay (W4-f23
    /// closeout item 1), so the toggle flips `App.worldgen_debug_open`; the
    /// `DebugOptions.enableDebugCommands` gate is the caller's (`TR_DEBUG`).
    ///
    /// Deviation (a11-wgd-01-6): the C# F5 arm only ever **opens**
    /// (`UIWorldGenDebug.cs:847-857`), and `UIWorldLoad.Update` stops running
    /// once the state swaps, so a second F5 does nothing; the close is the
    /// generation-end `SetDebugWorldGenUIVisibility(false)`
    /// (`WorldGenerator.cs:462`), cleared in `update_world_load` below. The
    /// port keeps the flip as the menu stand-in for Open; the `flow.rs` F5
    /// call site is guarded by `!worldgen_debug_open`, so it is open-only.
    pub(crate) fn worldgen_debug_toggle(&mut self) {
        self.worldgen_debug_open = !self.worldgen_debug_open;
        // `UIWorldGenDebug.Open()` builds a fresh `new UIWorldGenDebug()`
        // (`UIWorldGenDebug.cs:851`): `searchText` starts null (`:739`), so
        // the search bar is empty and every pass shows (c23651/c23652).
        self.worldgen_debug_search.clear();
        // A fresh instance runs `OnActivate` → `Config.Load()` (`:1182-1184`):
        // the highlight set reloads from `dev-worldgen.json`, and the
        // range-click anchor / suppress latch start clean (A08-0020).
        self.worldgen_debug_ui = if self.worldgen_debug_open {
            ui::worldgen_debug::OverlayState::opened(
                ui::worldgen_debug::dev_worldgen_config_path().as_deref(),
            )
        } else {
            ui::worldgen_debug::OverlayState::default()
        };
    }

    /// Shared `!QueuedAbort` gate (`WorldGenerator.CurrentController.QueuedAbort`,
    /// `UIWorldLoad.cs:54`, `UIWorldGenDebug.cs:1241-1243`): returns whether
    /// this call newly queued the abort.
    fn queue_world_abort_if_needed(&mut self) -> bool {
        let Some(job) = self.world_gen_job.as_ref() else {
            return false;
        };
        if job.queued_abort() {
            return false; // `!WorldGenerator.CurrentController.QueuedAbort` (`:54`)
        }
        job.queue_abort();
        // The screen's own flag mirrors the controller's (`:86`'s read).
        if let Some(FrontScreen::WorldLoad(state)) = self.front.as_mut() {
            state.queued_abort = true;
        }
        true
    }

    pub(crate) fn world_load_queue_abort(&mut self) {
        if self.queue_world_abort_if_needed() {
            // `SoundEngine.PlaySound(11)` (`UIWorldLoad.cs:57`).
            self.audio.play_menu("Menu_Close");
        }
    }

    /// A08-0214 — `UIWorldGenDebug.Update`'s Inventory arm
    /// (`UIWorldGenDebug.cs:1241-1244`): once F5 has swapped to the debug
    /// overlay only `Controller.QueuedAbort = true` runs; `UIWorldLoad.Update`
    /// with its `SoundEngine.PlaySound(11)` (`UIWorldLoad.cs:54-58`) is inactive.
    pub(crate) fn worldgen_debug_queue_abort(&mut self) {
        self.queue_world_abort_if_needed();
    }

    /// The loading screen's per-frame update — `UIWorldLoad.Update`
    /// (`UIWorldLoad.cs:46-65`) + `Draw`'s progress latch (`:69`) + the
    /// `worldGenCallback` completion tail (`WorldGen.cs:6537-6551`). Runs
    /// from `frame_shared_setup` while `FrontScreen::WorldLoad` is live:
    ///
    /// - the screen-height lerp (`:60-61`),
    /// - the progress snapshot latch (`:69`, `:83-85`) + the abort-flag
    ///   mirror (`:86`),
    /// - the result poll: on completion the job drops and the world select
    ///   reopens (`menuMode = 6` → `Main.cs:50834-50837`); on abort the
    ///   partial world is discarded and the select reopens the same way
    ///   (`worldGenCallback`'s `:6545-6548` runs on both arms).
    pub(crate) fn update_world_load(&mut self) {
        if !matches!(self.front, Some(FrontScreen::WorldLoad(_))) {
            return;
        }
        let (sw, sh) = self.screen_size();
        // The result poll first — a finished job leaves the screen.
        let result = self.world_gen_job.as_ref().and_then(|j| j.take_result());
        if let Some(result) = result {
            use crate::app::worldgen_job::JobResult;
            // A09-0328 / `WorldGen.Finish` → `Main.NotifyOfEvent(GameNotificationType.WorldGen)`
            // (`WorldGen.cs:22717-22720`, `Main.cs:17092-17101`): the taskbar
            // icon flashes when generation ends while the window is unfocused
            // (`FocusHelper.AllowTaskbarFlash = !IsSelectedApplication`).
            // `Finish` runs on the completed and aborted arms (`GenerateWorld`
            // `:11113-11115`), not on the port's panic arm.
            if !matches!(&result, JobResult::Failed(_)) && !self.window_focused {
                if let Some(w) = &self.window {
                    w.request_user_attention(Some(
                        winit::window::UserAttentionType::Informational,
                    ));
                }
            }
            match result {
                JobResult::Saved(path) => {
                    log::info!("created world -> {}", path.display());
                    // `UIWorldSelect.NewlyGeneratedWorld = Main.ActiveWorldFileData`
                    // (`WorldGen.cs:6555`, restamped `:6697`) — K5-10's badge.
                    self.newly_generated_world = Some(path);
                }
                JobResult::Aborted => {
                    log::info!("world generation aborted");
                }
                JobResult::Failed(e) => {
                    self.front_hint = Some(format!("world creation failed: {e}"));
                }
            }
            // `worldGenCallback`'s tail (`WorldGen.cs:6545-6550`): the
            // menu hops to 6, which `UpdateMenu` turns into the world
            // select (`Main.cs:50834-50837`); `SoundEngine.PlaySound(10)`
            // (`:6549`).
            // `GenerateWorld`'s tail (`WorldGenerator.cs:462`) —
            // `SetDebugWorldGenUIVisibility(visible: false)` →
            // `UIWorldGenDebug.Close()` (`:483`) — tears the debug overlay
            // down and restores `UIWorldLoad`; the port clears the flag here
            // so the reopened select carries no stale F5 overlay
            // (a11-wgd-01-6).
            self.worldgen_debug_open = false;
            self.worldgen_debug_search.clear();
            self.worldgen_debug_ui = ui::worldgen_debug::OverlayState::default();
            self.world_gen_job = None;
            self.audio.play_menu("Menu_Open");
            self.front_backup = None;
            self.front = None;
            if self.menu_server {
                // `worldGenCallback`'s mode-6 tail → `Main.GoToWorldSelect`
                // (`Main.cs:49515-49524`): with `menuMultiplayer` live it calls
                // `OpenMPLobbyUI()` instead of the world select
                // (`Page::Multiplayer` stand-in, DEVIATION c0753).
                self.park_menu();
                let mut m = crate::menu::Menu::new(
                    self.settings.clone(),
                    self.player_name.clone(),
                );
                m.page = crate::menu::Page::Multiplayer;
                self.menu = Some(m);
            } else {
                self.enter_front(FrontScreen::WorldSelect);
            }
            return;
        }
        // Still generating: latch the snapshot + the layout lerp. With no
        // job (the `TR_UI=worldload` screenshot preset) the latched snapshot
        // stays — the C# reads the live `CurrentGenerationProgress` static,
        // which the preset stands in for.
        let snap = self.world_gen_job.as_ref().map(|j| j.snapshot());
        // A09-0326 / `WorldGenerator.cs:463`: the worker nulls
        // `CurrentGenerationProgress` before `SaveNewWorld`
        // (`WorldGen.cs:6541-6544`); `UIWorldLoad.Draw` then draws nothing
        // (`:69-73`).
        let saving = self.world_gen_job.as_ref().is_some_and(|j| j.saving());
        let aborted = self.world_gen_job.as_ref().is_some_and(|j| j.queued_abort());
        if let Some(FrontScreen::WorldLoad(state)) = self.front.as_mut() {
            state.update_layout(sw, sh);
            // `UILinkPointNavigator.Update`'s 0.3 lerp runs in the Update
            // phase (`Main.cs:18658` → `UILinkPointNavigator.cs:394-417`),
            // toward the link point the previous Draw's `UpdateGamepadSquiggle`
            // stored (`UIWorldLoad.cs:119-127`) — once per UI update, not in
            // the draw pass (c1146/c1147).
            state.tick_cursor_chase();
            if saving {
                // `CurrentGenerationProgress = null` while the save runs.
                state.set_progress(None);
            } else if let Some(snap) = snap {
                state.queued_abort = aborted;
                // c3750: `WorldGen.placingTraps` (`WorldGen.cs:18791-18913`)
                // is true while the Traps pass body runs (`"traps"`).
                state.flags.placing_traps = snap.current_step == "traps";
                state.set_progress(Some(ui::world_load::GenerationProgress {
                    total_progress: snap.total_progress,
                    value: snap.value,
                    message: snap.message,
                }));
            }
        }
        // `UIWorldGenDebug`'s OnUpdate pass-list auto-scroll
        // (`UIWorldGenDebug.cs:901-905`, `EnsurePassVisible` `:1079-1094`):
        // when the completed-pass count changes, scroll the next pass row into
        // view (A08-0419). Runs in the update phase, before the draw.
        if self.worldgen_debug_open {
            if let Some(feed) = self.worldgen_debug_feed() {
                let (fw, fh) = self.front_screen_size();
                self.front_scroll = ui::worldgen_debug::ensure_pass_visible(
                    glam::Vec2::new(fw, fh),
                    &feed,
                    &self.worldgen_debug_search,
                    self.front_scroll,
                    &mut self.worldgen_debug_ui.last_pass_index,
                );
            }
        }
    }
}

/// `UICharacterCreation.SetupPlayerStatsAndInventoryBasedOnDifficulty`
/// (`UICharacterCreation.cs:1734-1784`): the Journey character
/// (`_player.difficulty == 3`) gets its own starter kit — iron tools, the
/// Baby Bird Staff, 100 torches/rope, a magic mirror, a grappling hook, the
/// Creative Wings accessory and the 1-hour Creative buff — while every other
/// difficulty gets the copper trio (`:1771-1776`). `Prefix(-1)`'s natural
/// roll (`Item.cs:524-547`) rides the caller's `Main.rand` stand-in
/// (`NamedRngs::global`) once per prefixable starter item, in slot order,
/// then the Creative Wings (`:1760-1761`) — session_418.
fn starter_kit(
    difficulty: u8,
    name: &str,
    rng: &mut impl crate::prefix::PrefixRandom,
) -> (
    [(i32, i32, u8); 58],
    [(i32, u8, bool); 20],
    [(i32, u8, i32, u8); 5],
    Vec<(i32, i32)>,
) {
    // The inventory table is `Player::starter_inventory`'s (the same
    // difficulty split, a4 review P2 #3): widen the live 50-slot grid to the
    // 58-slot `.plr` array (a fresh character's coin/ammo rows stay empty).
    let live_inventory = crate::player::Player::starter_inventory(difficulty, rng);
    let mut inventory = [(0i32, 0i32, 0u8); 58];
    for (i, slot) in live_inventory.iter().enumerate() {
        if slot.kind != 0 && slot.count > 0 {
            inventory[i] = (i32::from(slot.kind), slot.count as i32, slot.prefix as u8);
        }
    }
    let mut armor = [(0i32, 0u8, false); 20];
    let mut misc = [(0i32, 0u8, 0i32, 0u8); 5];
    let mut buffs: Vec<(i32, i32)> = Vec::new();
    if difficulty == 3 {
        // `:1760-1761`: the Creative Wings in the first accessory slot, and
        // its `Prefix(-1)` natural roll.
        armor[3] = (4978, crate::prefix::roll_prefix(4978, -1, rng) as u8, false);
        // `:1762-1766`: the wolf-pet name easter egg — the wolf mount item.
        let lower = name.to_lowercase();
        if lower == "wolf pet" || lower == "wolfpet" {
            misc[3] = (5130, 0, 0, 0);
        }
        // `:1767`: the 1-hour Creative buff (216, 3600).
        buffs.push((216, 3600));
    }
    (inventory, armor, misc, buffs)
}

/// `PlayerFileData.CreateAndSave` (`PlayerFileData.cs:50-60`) — the finished
/// draft saves under `Main.PlayerPath` via `Main.GetPlayerPathFromName`
/// (`Main.cs:5080-5105`), which suffixes a taken name (`Zealot2.plr`, `Zealot3.plr`,
/// …) instead of overwriting the earlier character. `Ok` carries the resolved
/// path — the port's `PlayerFileData.Path` — so the session can re-save into
/// the same file; `Err` is `Player.SavePlayer`'s write failure, which the
/// caller surfaces instead of entering the select with an unsaved draft. The
/// session inventory stays as the port runs it; the file records the vanilla
/// fresh defaults.
fn save_created_character(
    draft: &ui::char_creation::NewPlayerDraft,
    favorites: u64,
    rng: &mut impl crate::prefix::PrefixRandom,
) -> Result<std::path::PathBuf, String> {
    // `SetupPlayerStatsAndInventoryBasedOnDifficulty` (`:1734-1784`): the
    // starter kit is difficulty-dependent (Journey vs the copper trio). The
    // file is the character's inventory source (`Player.LoadPlayer` reads all
    // 58 slots, `:55340-55362`), so a created character spawns in the world
    // with exactly this kit.
    let (inventory, armor, misc, buffs) = starter_kit(draft.difficulty, &draft.name, rng);
    let file = crate::player_file::PlayerFileWrite {
        name: draft.name.clone(),
        difficulty: draft.difficulty,
        skin_variant: draft.skin_variant as u8,
        hair: draft.hair,
        life: 100,     // `Player.cs:1912`
        life_max: 100, // `:1908`
        // `statMana` has no ctor initialiser (`Player.cs:1914` -> 0); only the
        // Journey branch writes 20 (`UICharacterCreation.cs:1743`), while the
        // Classic/Expert/Master branch leaves it 0 (`:1769-1777`).
        mana: if draft.difficulty == 3 { 20 } else { 0 },
        mana_max: 20, // `Player.cs:56802`
        ate_artisan_bread: false, // the ctor default (`Player.cs:56804`)
        // The five shimmer unlocks — fresh-character false (W4-g90 lane 7,
        // ctor `:56805-56810`).
        used_aegis_crystal: false,
        used_arcane_crystal: false,
        used_galaxy_pearl: false,
        used_gummy_worm: false,
        used_ambrosia: false,
        hair_color: rgb(draft.hair_color),
        skin_color: rgb(draft.skin_color),
        eye_color: rgb(draft.eye_color),
        shirt_color: rgb(draft.shirt_color),
        undershirt_color: rgb(draft.undershirt_color),
        pants_color: rgb(draft.pants_color),
        shoe_color: rgb(draft.shoe_color),
        inventory,
        // `Player.armor[3]` (the first accessory) carries the Journey wings;
        // `Player.miscEquips[3]` the wolf-pet mount (`:1760-1766`).
        armor,
        misc,
        // `Player.AddBuff(216, 3600)` (`:1767`) — the Journey Creative buff.
        buffs,
        // `Item.favorited`'s bitfield (`Player.cs:54820-54824`). A created
        // character passes 0 here (the bare `new Player()` has no item
        // favourites); the in-world re-save later writes the App's live
        // `favorite_slots` via `App::favorite_bits` (L6-11).
        inv_favorites: favorites,
        // `DateTime.UtcNow.ToBinary()` (`Player.cs:54909`) — the creation
        // save stamps the real clock (the C# writes UtcNow on EVERY save,
        // creation included); the port's fixture/golden writes still pass 0
        // ("unknown"), and the reader's mtime fallback (`LoadPlayer:55096`)
        // covers those (ANALYSIS "W4-f44 crosspersist").
        last_saved_binary: crate::player_file::utc_now_binary(),
        // W4-e10 (kept through the f44 fold): the char-creation picker's voice
        // rides the fresh `.plr` (the C# `Player.cs:54924` writes a byte;
        // e10's live field is i32, so cast at the file boundary — 132 §4's
        // keep-one transport).
        voice_variant: draft.voice_variant as u8,
        // `Player.Serialize` (`Player.cs:55649`): `fileIO.Write(newPlayer.voicePitchOffset)`
        // — the char-creation pitch slider writes `_player.voicePitchOffset`
        // (`UICharacterCreation.cs:673`/`:691`), so a newly created `.plr`
        // carries the draft's offset, not the `Default` 0.0 (c0426).
        voice_pitch_offset: draft.voice_pitch_offset,
        // a15-plr07-8: `SetupPlayerStatsAndInventoryBasedOnDifficulty` calls
        // `CreativePowerManager.Instance.ResetDataForNewPlayer(_player)`
        // UNCONDITIONALLY after both the Journey (`difficulty == 3`) and the
        // classic branches (`UICharacterCreation.cs:1783`), so a freshly
        // created character of ANY difficulty writes the reset defaults
        // (`CreativePowers.cs:714-717`/`:754-757`/`:1746-1749`, `:1603`: Godmode
        // false, FarPlacementRange true, SpawnRate 0.5) — the same reset
        // defaults `written_fresh` now writes (c13878-c13883); pass `default`
        // explicitly so char creation stays pinned to them.
        powers: crate::player_file::CreativePowersSave::default(),
        // The rest of the per-player tail (loadouts / void vault / research):
        // a fresh character carries the vanilla defaults.
        ..Default::default()
    };
    match tr_core::save::default_player_path(&draft.name) {
        Some(path) => {
            // `PlayerFileData.CreateAndSave` (`IO/PlayerFileData.cs:57`):
            // `LocalFavoriteData.ClearEntry(playerFileData)` — a fresh
            // character clears any stale `favorites.json` row for its path,
            // so a recreated same-name file cannot inherit the star.
            crate::player_file::clear_favorite_entry(&path);
            match crate::player_file::write_player_file(&path, &file) {
                Ok(()) => Ok(path),
                Err(e) => Err(format!("{e}")),
            }
        }
        None => Err(format!("no players dir; '{}' not saved", draft.name)),
    }
}

/// `Color.R/G/B` — the writer stores the three bytes, the draft carries RGBA.
fn rgb(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// W4-g24 — `worldGenCallback`'s HEAD (`WorldGen.cs:6539`): the
    /// generation-start `PlaySound(10)` plays when the job starts (before
    /// `GenerateWorld` runs on the worker); the failure arm (no worlds dir)
    /// plays nothing. Case 10 draws NOTHING — the 2D menu play rides no
    /// RNG stream. The completion tail (`:6549`) is `update_world_load`'s
    /// (already landed, S1-E-17).
    #[test]
    fn w4_g24_the_generation_start_plays_the_menu_open() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let mut draft = ui::world_creation::NewWorldDraft::new(0, 0);
        draft.name = format!("g24start{}", std::process::id());
        let before = app.audio.played_count();
        app.finish_creating_world(draft);
        if app.world_gen_job.is_some() {
            assert_eq!(
                app.audio.played_count(),
                before + 1,
                "the generation-start cue (:6539)"
            );
            // Tear the job down through the abort so no world file lands.
            app.world_gen_job.as_ref().unwrap().queue_abort();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
            while app.world_gen_job.is_some() {
                app.update_world_load();
                assert!(std::time::Instant::now() < deadline, "the abort must finish");
                std::thread::yield_now();
            }
            if let Some(dir) = tr_core::save::default_world_dir() {
                let _ = std::fs::remove_file(dir.join(format!("g24start{}.trwld", std::process::id())));
            }
        } else {
            // The worlds dir cannot resolve — no job, no cue.
            assert_eq!(app.audio.played_count(), before);
        }
    }

    /// a4 L6-3 — `SetupPlayerStatsAndInventoryBasedOnDifficulty`
    /// (`UICharacterCreation.cs:1734-1784`): a Journey card (`difficulty == 3`)
    /// gets the iron kit + Baby Bird Staff + 100 torches/rope + mirror +
    /// grappling hook + Creative Wings + the 1-hour Creative buff; every other
    /// difficulty keeps the classic copper trio (`:1771-1776`).
    #[test]
    fn l6_3_the_journey_difficulty_gets_the_journey_starter_kit() {
        let dir = crate::test_world_helpers::test_scratch("l6-3-journey-kit");
        let players = dir.join("Documents/My Games/Terrustaria/Players");
        std::fs::create_dir_all(&players).unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
            // The creation-time `Main.rand` stand-in (`NamedRngs::global`
            // in the app): the starter `Prefix(-1)` rolls draw from it.
            let mut rng = tr_core::UnifiedRandom::new(0);
            let journey = ui::char_creation::NewPlayerDraft {
                name: "Journey".into(),
                difficulty: 3,
                ..Default::default()
            };
            let path =
                save_created_character(&journey, 0, &mut rng).expect("the journey character writes");
            let file = crate::player_file::read_player_file(&path).expect("the .plr reads");
            let ids: Vec<i32> = file.inventory.iter().take(9).map(|s| s.0).collect();
            assert_eq!(
                ids,
                vec![6, 1, 10, 7, 4281, 8, 965, 50, 84],
                "the Journey kit (`UICharacterCreation.cs:1744-1759`)"
            );
            assert_eq!(file.inventory[5].1, 100, "torches ×100 (`:1754-1755`)");
            assert_eq!(file.inventory[6].1, 100, "rope ×100 (`:1756-1757`)");
            assert_eq!(file.armor[3].0, 4978, "Creative Wings (`:1760`)");
            assert_eq!(file.buffs, vec![(216, 3600)], "the Creative buff (`:1767`)");
            assert_eq!(
                (file.life, file.life_max, file.mana, file.mana_max),
                (100, 100, 20, 20),
                "the Journey stat pool (`:1742-1743`)"
            );
            // The classic difficulty keeps the copper trio, no extras.
            let classic = ui::char_creation::NewPlayerDraft {
                name: "Classic".into(),
                difficulty: 0,
                ..Default::default()
            };
            let path =
                save_created_character(&classic, 0, &mut rng).expect("the classic character writes");
            let file = crate::player_file::read_player_file(&path).expect("the .plr reads");
            assert_eq!(
                file.inventory.iter().take(3).map(|s| s.0).collect::<Vec<_>>(),
                vec![3507, 3509, 3506],
                "the copper trio (`:1771-1776`)"
            );
            for slot in file.inventory.iter().skip(3) {
                assert_eq!(slot.0, 0, "no extra items for a classic character");
            }
            assert_eq!(file.armor[3].0, 0, "no Creative Wings");
            assert!(file.buffs.is_empty(), "no starter buff");
            assert_eq!(
                (file.mana, file.mana_max),
                (0, 20),
                "non-Journey statMana keeps the ctor 0 (`UICharacterCreation.cs:1769-1777`)"
            );
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// The duplicate-name walk reaches the creation path
    /// (`Main.GetPlayerPathFromName`, `Main.cs:5095-5103`): a second character
    /// with the same name writes `Zealot2.plr` (and the third `Zealot3.plr`)
    /// instead of overwriting the first file.
    #[test]
    fn a_second_same_named_character_does_not_overwrite_the_first() {
        let dir = crate::test_world_helpers::test_scratch("dup-name-create");
        let players = dir.join("Documents/My Games/Terrustaria/Players");
        std::fs::create_dir_all(&players).unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
            let draft = ui::char_creation::NewPlayerDraft {
                name: "Zealot".into(),
                ..Default::default()
            };
            let mut rng = tr_core::UnifiedRandom::new(0);
            let first =
                save_created_character(&draft, 0, &mut rng).expect("the first character writes");
            let first_bytes = std::fs::read(&first).unwrap();
            let second =
                save_created_character(&draft, 0, &mut rng).expect("the second character writes");
            let third =
                save_created_character(&draft, 0, &mut rng).expect("the third character writes");
            assert_eq!(first.file_name().unwrap(), "Zealot.plr");
            assert_eq!(second.file_name().unwrap(), "Zealot2.plr");
            assert_eq!(third.file_name().unwrap(), "Zealot3.plr");
            assert!(second.exists() && third.exists(), "every duplicate lands");
            assert_eq!(
                std::fs::read(&first).unwrap(),
                first_bytes,
                "the first character's bytes survive the later creations"
            );
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0426 — `Player.Serialize` writes `voicePitchOffset` (`Player.cs:55649`)
    /// and the char-creation pitch slider writes `_player.voicePitchOffset`
    /// (`UICharacterCreation.cs:673`/`:691`); a newly created `.plr` must carry
    /// the draft's pitch offset instead of the `Default` 0.0.
    #[test]
    fn c0426_created_character_keeps_the_voice_pitch_offset() {
        let dir = crate::test_world_helpers::test_scratch("c0426-voice-pitch");
        let players = dir.join("Documents/My Games/Terrustaria/Players");
        std::fs::create_dir_all(&players).unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
            let draft = ui::char_creation::NewPlayerDraft {
                name: "Pitchy".into(),
                voice_variant: 3,
                voice_pitch_offset: -0.25,
                ..Default::default()
            };
            let mut rng = tr_core::UnifiedRandom::new(0);
            let path =
                save_created_character(&draft, 0, &mut rng).expect("the character writes");
            let file = crate::player_file::read_player_file(&path).expect("the .plr reads");
            assert_eq!(file.voice_variant, 3, "the draft's voice variant");
            assert_eq!(
                file.voice_pitch_offset, -0.25,
                "the draft's voicePitchOffset round-trips (Player.cs:55649)"
            );
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0328 / `WorldGen.Finish` → `Main.NotifyOfEvent(GameNotificationType.WorldGen)`
    /// (`WorldGen.cs:22717-22720`, `Main.cs:17092-17101`): the loading
    /// screen's completion tail flashes the taskbar icon while the window is
    /// unfocused (`FocusHelper.AllowTaskbarFlash = !IsSelectedApplication`).
    /// A headless test has no winit window, so the call site is pinned by a
    /// source scan: the request sits in `update_world_load`'s result block,
    /// ahead of the result match, and is skipped on the port-only Failed arm.
    #[test]
    fn a09_0328_world_gen_finish_flashes_taskbar_when_unfocused() {
        let src = include_str!("session.rs");
        let start = src
            .find("pub(crate) fn update_world_load(&mut self)")
            .expect("update_world_load");
        let body = &src[start..];
        let end = body.find("let snap = self.world_gen_job").expect("tail");
        let block = &body[..end];
        let req = block
            .find("request_user_attention(Some(")
            .expect("WorldGen notification requests attention");
        let match_pos = block.find("match result {").expect("result match");
        assert!(req < match_pos, "the notification sits in the result block");
        assert!(block.contains("!matches!(&result, JobResult::Failed(_)) && !self.window_focused"));
        assert!(block.contains("WorldGen.cs:22717-22720"));
    }

    /// C0224: `apply_session_appearance` copies the whole draft look — all
    /// seven colours plus `hair` and `skinVariant` (`Player.cs:55478`,
    /// `:55494`, `:55517-55534`) — onto the live player for a file-less
    /// session character.
    #[test]
    fn a5_c0224_session_appearance_copies_all_colours_hair_and_variant() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let mut draft = ui::char_creation::NewPlayerDraft::new();
        draft.hair = 47;
        draft.skin_variant = 5;
        draft.hair_color = [1, 2, 3, 4];
        draft.skin_color = [5, 6, 7, 8];
        draft.eye_color = [9, 10, 11, 12];
        draft.shirt_color = [13, 14, 15, 16];
        draft.undershirt_color = [17, 18, 19, 20];
        draft.pants_color = [21, 22, 23, 24];
        draft.shoe_color = [25, 26, 27, 28];
        app.session_draft = Some(draft);
        app.apply_session_appearance();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hair, 47);
        assert_eq!(p.skin_variant, 5);
        assert_eq!(p.hair_color, [1, 2, 3]);
        assert_eq!(p.skin_color, [5, 6, 7]);
        assert_eq!(p.eye_color, [9, 10, 11, 12]);
        assert_eq!(p.shirt_color, [13, 14, 15]);
        assert_eq!(p.under_shirt_color, [17, 18, 19, 20]);
        assert_eq!(p.pants_color, [21, 22, 23]);
        assert_eq!(p.shoe_color, [25, 26, 27]);
    }

    /// C0714: renaming a disk-backed character does not consume `rngs.global()`
    /// even when the saved file carries a rejected prefix that re-rolls on the
    /// port's rename load (C# `PlayerFileData.Rename` is no load, no RNG).
    #[test]
    fn a5_c0714_rename_player_does_not_perturb_global_rng() {
        let dir = crate::test_world_helpers::test_scratch("a5-c0714-rename-rng");
        let path = dir.join("Rng.plr");
        let mut file = crate::player_file::PlayerFileWrite::default();
        file.name = "Rng".into();
        // PrefixID.Legendary (81) on Lava Waders (908) is rejected and
        // re-rolls on the load-time RNG (`player_file.rs` a01_0059 test).
        file.armor[3] = (908, 81, false);
        crate::player_file::write_player_file(&path, &file).expect("the .plr writes");
        let mut app = flow_app(None, vec![], vec![]);
        let mut entry = app.session_entry();
        entry.name = "Rng".into();
        entry.path = Some(path.clone());
        app.players = vec![entry];
        let untouched = {
            let mut probe = app.rngs.global().clone();
            probe.next()
        };
        app.rename_player_entry(Some(0), "Renamed");
        assert_eq!(
            app.rngs.global().next(),
            untouched,
            "rename must not advance rngs.global() (C0714)"
        );
        assert_eq!(app.players[0].name, "Renamed");
        let back = crate::player_file::read_player_file(&path).expect("the .plr reads back");
        assert_eq!(back.name, "Renamed");
        crate::test_world_helpers::remove_scratch(&dir);
    }
}
