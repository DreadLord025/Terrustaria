//! The App's settings/UI-preset glue — the `TR_UI` screen presets for
//! screenshots and the immediate renderer settings apply. (A6: extracted
//! from `main.rs`.)

use crate::app::flow::{FrontScreen, KeyboardTail, TrUiPreset};
use crate::app::App;
use crate::menu;
use crate::ui;

impl App {
    /// Applies a `TR_UI` preset (App init): the screens re-list through the
    /// real openers; the legacy pages park the front exactly as their vanilla
    /// entries do — modes 5/9 leave the delete-confirm screens (`menuMode == 5`
    /// -> 1, `Main.cs:50766-50785`; `menuMode == 9` -> 6, `Main.cs:51039-51056`),
    /// mode 40 parks the live screen in `front_backup`
    /// (`UICharacterCreation.BackupConfirmationState`, `UICharacterCreation.cs:1242`).
    pub(crate) fn preset_ui(&mut self, preset: TrUiPreset) {
        match preset {
            TrUiPreset::CharSelect => self.enter_front(FrontScreen::CharSelect),
            TrUiPreset::WorldSelect => self.enter_front(FrontScreen::WorldSelect),
            // Task 7's screen: `NewCharacterClick`'s fresh draft
            // (`UICharacterSelect.cs:108-114`).
            TrUiPreset::CharNew => {
                self.enter_front(FrontScreen::CharCreation(
                    ui::char_creation::CreationState::new(),
                ));
            }
            // Task 8's screen (`NewWorldClick`, `UIWorldSelect.cs:110-116`):
            // the stand-in name reads `Main.WorldList.Count + 1`, so the list
            // populates first; the Journey default reads the active player
            // card's difficulty (`UIWorldCreation.cs:320-323`).
            TrUiPreset::WorldNew => {
                self.enter_front(FrontScreen::WorldSelect);
                let count = self.worlds.len();
                let active = self.active_player_difficulty();
                self.enter_front(FrontScreen::WorldCreation(
                    ui::world_creation::NewWorldDraft::new(count, active),
                ));
            }
            TrUiPreset::Keyboard => {
                // The keyboard screenshot (`TR_UI=vk`): the naming request the
                // character creator opens with (`Click_Naming`,
                // `UICharacterCreation.cs:1681-1687`: `Lang.menu[45]`, empty
                // text — `Player.cs:812`'s fresh name, so the Shift state
                // seeds), submit and Cancel both returning to the creation
                // screen (`OnFinishedNaming`/`OnCanceledNaming`, `:1705-1715`).
                // `TR_VK_GRID=1` shows the 50-key grid layer instead
                // (Review Focus 6).
                self.open_keyboard_with_tail(
                    ui::keyboard::Request {
                        label: ui::keyboard::enter_character_name(),
                        initial: String::new(),
                        allow_empty: true,
                        max_length: 20,
                        context: ui::keyboard::Context::Text,
                    },
                    Some(FrontScreen::CharCreation(
                        ui::char_creation::CreationState::new(),
                    )),
                    KeyboardTail::Name,
                );
            }
            TrUiPreset::WorldLoad => {
                // The loading-screen screenshot (`TR_UI=worldload`): a
                // deterministic mid-generation snapshot — no worker thread
                // (the shot must be SHA256-stable), the progress latched at
                // 42.5% overall / 60% current with a real pass label. The
                // bar reads the corrupt-evil colour (the classic default).
                let mut state = ui::world_load::WorldLoadState::new();
                state.set_progress(Some(ui::world_load::GenerationProgress {
                    total_progress: 0.425,
                    value: 0.6,
                    message: crate::lang::text("LegacyWorldGen.11"),
                }));
                let (sw, sh) = self.screen_size();
                let _ = sw;
                state.update_layout(sh);
                self.front_backup = None;
                self.front = None;
                self.enter_front(FrontScreen::WorldLoad(Box::new(state)));
            }
            TrUiPreset::Reports => {
                // The reports-page screenshot (`TR_UI=reports`): the empty
                // log (the port has no issue-report pipeline — the
                // `Workshop.ReportLogsInitialMessage` row draws), Back
                // returning to the world select like the Workshop hub's
                // entry (`UIWorkshopHub.cs:294-298`).
                self.enter_front(FrontScreen::WorldSelect);
                self.open_reports();
            }
            TrUiPreset::WorldAdvanced => {
                // The Advanced-tab screenshot (`TR_UI=worldadvanced`): a
                // fresh draft through the base screen's opener, then the
                // seed icon's hop (`ClickAdvancedSeedMenu`).
                self.preset_ui(TrUiPreset::WorldNew);
                if let Some(front) = self.front.clone() {
                    self.apply_front_flow(front, crate::app::flow::FlowClick::WorldAdvancedOpen);
                }
            }
            TrUiPreset::SecretSeeds => {
                // The seeds-list screenshot (`TR_UI=secretseeds`): the
                // Advanced tab with the two known micro-seed plaintexts
                // entered (the game's own revealed words — `pumpkinseason`
                // and `arachnophobia`), then the secret cell's hop.
                self.preset_ui(TrUiPreset::WorldAdvanced);
                if let Some(FrontScreen::WorldCreationAdvanced(draft)) = self.front.as_mut() {
                    draft.add_seed_from_seedmenu("pumpkin season");
                    draft.add_seed_from_seedmenu("arachnophobia");
                }
                if let Some(front) = self.front.clone() {
                    self.apply_front_flow(front, crate::app::flow::FlowClick::SecretSeedsOpen);
                }
            }
            TrUiPreset::Packs => {
                // The pack-selection screenshot (`TR_UI=packs`): the menuMode
                // 11 row 4 entry (`Main.cs:50295-50303`, the no-Steam else
                // branch) — `OpenResourcePacksMenu(null)`, the config's
                // packs + the directory discovery.
                self.enter_front(FrontScreen::ResourcePackSelection(Box::new(
                    ui::resource_packs::PackSelectionState::new(),
                )));
            }
            TrUiPreset::PackInfo => {
                // The pack-info screenshot (`TR_UI=packinfo`): the default
                // state (`_pack` None, Back closing the front-end like the
                // null `_resourceMenu`).
                self.enter_front(FrontScreen::ResourcePackInfo(Box::new(
                    ui::resource_pack_info::PackInfoState::default(),
                )));
            }
            TrUiPreset::WsPublishPacks => {
                // `UIWorkshopSelectResourcePackToPublish` over the null back
                // target; `enter_front` re-lists (`PopulateEntries`).
                self.enter_front(FrontScreen::WorkshopPublishPacks(Box::new(
                    ui::workshop_publish::PublishPacksState::default(),
                )));
            }
            TrUiPreset::WsPublishWorlds => {
                // `UIWorkshopSelectWorldToPublish`; `enter_front` re-lists the
                // valid worlds (`PopulateEntries`).
                self.enter_front(FrontScreen::WorkshopPublishWorlds(Box::new(
                    ui::workshop_publish::PublishWorldsState::default(),
                )));
            }
            TrUiPreset::WsImportWorlds => {
                // `UIWorkshopWorldImport`; without Steam the re-list is empty
                // (`UpdateWorkshopWorldList` returns early).
                self.enter_front(FrontScreen::WorkshopImportWorlds(Box::new(
                    ui::workshop_publish::ImportWorldsState::default(),
                )));
            }
            TrUiPreset::WsPublishInfo => {
                // `AWorkshopPublishInfoState<T>`'s world twin with a null data
                // object and no `_previousUIState` (Back closes, menuMode 0).
                let kind = ui::workshop_publish_info::PublishedObjectKind::World;
                let state = ui::workshop_publish_info::WorkshopPublishInfoState::new(
                    kind,
                    None,
                    false,
                    ui::workshop_publish_info::supported_tags(kind),
                    None,
                );
                self.enter_front(FrontScreen::WorkshopPublishInfo {
                    state: Box::new(state),
                    back: None,
                });
            }
            TrUiPreset::WsHub => {
                // The workshop-hub screenshot (`TR_UI=wshub`): the menu row
                // constructs `new UIWorkshopHub(null)` (`Main.cs:50290`) —
                // the null back target closes to menuMode 0. The live row
                // needs Steam; this is the port's screenshot entry.
                self.enter_front(FrontScreen::WorkshopHub(Box::new(
                    ui::workshop_hub::HubState::default(),
                )));
            }
            TrUiPreset::Credits => {
                self.front = None;
                self.front_backup = None;
                self.menu = Some(menu::Menu::open_credits(self.settings.clone()));
            }
            TrUiPreset::DelPlayer => {
                self.enter_front(FrontScreen::CharSelect);
                let name =
                    self.players.first().map(|p| p.name.clone()).unwrap_or_default();
                self.front = None;
                self.menu = Some(menu::Menu::open_confirm_delete_player(
                    self.settings.clone(),
                    name,
                ));
            }
            TrUiPreset::DelWorld => {
                self.enter_front(FrontScreen::WorldSelect);
                let name = self.worlds.first().map(|w| w.name.clone()).unwrap_or_default();
                self.front = None;
                self.menu = Some(menu::Menu::open_confirm_delete_world(
                    self.settings.clone(),
                    name,
                ));
            }
            TrUiPreset::Discard => {
                // Mode 40's screenshot: the parked state is the character
                // creation — vanilla parks the live `UICharacterCreation`
                // (`BackupConfirmationState`, `UICharacterCreation.cs:1242`),
                // named so the header shows `Discard {0}?`.
                let mut state = ui::char_creation::CreationState::new();
                state.draft.name = "Zealot".into();
                state.draft.refresh_dirty();
                self.front = None;
                self.front_backup = Some(FrontScreen::CharCreation(state));
                self.menu = Some(menu::Menu::open_confirm_discard(
                    self.settings.clone(),
                    Some("Zealot".into()),
                ));
            }
        }
    }

    /// Applies the options the renderer reads right away.
    pub(crate) fn apply_settings(&mut self) {
        // `PlayerInput.CurrentProfile`'s `KeyStatus` re-seed (`Main.cs:4860-4879`):
        // the settings screen's edits become the live table.
        self.keybinds = self.settings.keybinds.clone();
        self.map_binds = self.settings.map_binds.clone();
        // `TR_LIGHT_MODE` pins the mode for screenshots (env.rs:761): like
        // `TR_ZOOM`'s `zoom_pinned` guard below, the config value must not
        // clobber the pin — the boot `apply_settings()` (main.rs:199) runs
        // after `App::new` seeded the pin.
        let new_mode = crate::env::light_mode().unwrap_or(
            tr_core::lighting::LightMode::ALL[(self.settings.light_mode as usize).min(3)],
        );
        if new_mode != self.light_mode {
            // The `Lighting.Mode` setter (`Lighting.cs:29-61`, reset at
            // `:58-59`) sets `Main.renderCount = 0` / `Main.renderNow = false`;
            // the settings path also clears the presented values so no
            // previous mode's light survives (S1-E-19).
            self.layer_render_count = 0;
            self.render_now = false;
            if let Some(engine) = self.legacy_light.as_mut() {
                engine.set_mode(new_mode);
                // `Lighting.NextLightMode` (`Lighting.cs:169-177`) / `Clear`
                // (`:179-182`) clear the ACTIVE engine: NewEngine when the
                // Color arm selected it, LegacyEngine otherwise.
                if new_mode != tr_core::lighting::LightMode::Color {
                    engine.clear();
                }
            }
            if new_mode == tr_core::lighting::LightMode::Color {
                self.light.clear();
            }
        }
        self.light_mode = new_mode;
        if !self.zoom_pinned {
            // `Main.GameViewMatrix.Zoom = new Vector2(ForcedMinimumZoom *
            // MathHelper.Clamp(GameZoomTarget, 1f, 2f))` (`Main.cs:63704`):
            // the applied zoom clamps to the 1..2 in-game range while
            // `settings.zoom` stays raw for the config write and UI label
            // (c0427 / a04-004).
            self.zoom = self.settings.zoom.clamp(1.0, 2.0);
        }
        // The light cache and the world range depend on the mode.
        self.world_key = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::lighting::LightMode;

    /// S1-E-19 wave B: `TR_LIGHT_MODE` survives `apply_settings`. The boot
    /// order is `App::new` (seeds the pin, `mod.rs:3361`) then
    /// `apply_settings` (`main.rs:199`); before the fix the settings read
    /// clobbered the pin back to the config's mode, so every per-mode
    /// screenshot came out Color-identical.
    #[test]
    fn s1_e_19b_light_mode_pin_survives_apply_settings() {
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.light_mode = 0; // the port ordinal for Color
        let _env = crate::app::tr_hooks::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Restores `TR_LIGHT_MODE` even when an assertion panics; drops before
        // `_env` (declared earlier), so the lock is still held on removal.
        struct EnvGuard(&'static str);
        impl Drop for EnvGuard {
            fn drop(&mut self) {
                // SAFETY: ENV_LOCK is held until after this guard drops.
                unsafe { std::env::remove_var(self.0) };
            }
        }
        let env_guard = EnvGuard("TR_LIGHT_MODE");
        // SAFETY: ENV_LOCK is held for the duration of the test; no other
        // thread reads or writes TR_LIGHT_MODE concurrently.
        unsafe { std::env::set_var("TR_LIGHT_MODE", "retro") };
        app.apply_settings();
        assert_eq!(app.light_mode, LightMode::Retro, "the pin wins");
        // A second apply (the settings-screen close path) keeps it too.
        app.settings.light_mode = 1;
        app.apply_settings();
        assert_eq!(app.light_mode, LightMode::Retro, "still pinned");
        drop(env_guard);
        // Without the pin the config value applies (port ordinal 1 = White).
        app.apply_settings();
        assert_eq!(app.light_mode, LightMode::White);
        app.settings.light_mode = 0;
        app.apply_settings();
        assert_eq!(app.light_mode, LightMode::Color, "config Color restores");
    }

    /// c0427 (a04-004) — `apply_settings` clamps the applied zoom to the C#
    /// `MathHelper.Clamp(GameZoomTarget, 1f, 2f)` (`Main.cs:63704`) while
    /// `settings.zoom` stays raw for the config write and the UI label.
    #[test]
    fn c0427_apply_settings_clamps_zoom_to_the_csharp_range() {
        let mut app = flow_app(None, vec![], vec![]);
        app.zoom_pinned = false;
        for (raw, applied) in [(0.5f32, 1.0f32), (1.0, 1.0), (1.5, 1.5), (2.0, 2.0), (3.0, 2.0)] {
            app.settings.zoom = raw;
            app.apply_settings();
            assert_eq!(app.zoom, applied, "clamped applied zoom for {raw}");
            assert_eq!(app.settings.zoom, raw, "settings.zoom stays raw");
        }
    }
}
