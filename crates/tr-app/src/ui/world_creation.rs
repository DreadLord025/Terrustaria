//! The world creation screen (`Main.menuMode == 888`'s `UIWorldCreation` +
//! `UIWorldCreationPreview`): the 500x452 root, the name/seed plates with their
//! randomize icons, the three `GroupOptionButton` option rows, the 84x84
//! preview stack, the description panel and the Back/Create pair — a faithful
//! immediate port, the same `layout()` + `draw()` shape as `ui/char_creation.rs`
//! (plan §"Screen-model ruling").
//!
//! The Advanced seed tab (`ClickAdvancedSeedMenu` -> `UIWorldCreationAdvanced`)
//! is ported by W4-d85 (`ui/world_creation_advanced.rs` +
//! `ui/secret_seeds_list.rs`): the seed icon opens it. The special-seed
//! ring effect (`DrawSpecialSeedRingCallback`) is still not drawn — a
//! documented deviation.
//!
//! Every draw reads the sheets from `Lookups` `Option`s: a missing sheet draws
//! nothing, so `Lookups::default()` renders blank chrome and panics nowhere
//! (plan Review Focus 7).

use anyhow::Context;
use glam::Vec2;
use std::path::{Path, PathBuf};
use tr_core::unified_random::UnifiedRandom;
use tr_render::SpriteRenderer;

use super::cards::{fat_button_style, fat_button_style_after_hover_out};
use super::color;
use super::in_rect;
use super::panel;
use super::text::{
    BORDER_STRING_SHADOW, BorderFont, border_string, draw_border_string, draw_border_string_faded,
    hud_text_width, large_text_width,
};
use super::uistate;
use crate::assets;

// --- The draft (Main.ActiveWorldFileData's creation options) -------------------

/// `UIWorldCreation.MAX_NAME_LENGTH` (`UIWorldCreation.cs:81`) — the naming
/// keyboard's cap (`Click_SetName`'s 27, `:693`) and the display trim
/// (`TrimDisplayIfOverElementDimensions(27)`, `:737` — ported in
/// `draw_plate`'s [`trim_plate_display`]).
pub const MAX_NAME_LENGTH: usize = 27;

/// `Main.ActiveWorldFileData`'s creation defaults (`SetDefaultOptions`,
/// `UIWorldCreation.cs:314-327`): a stand-in random name, a blank seed
/// (`ClearSeed` -> `""`, `:318`), the Medium size (`:319`), Normal difficulty
/// — Journey only when the active player is Journey (`:320-323`) — and Random
/// evil (`:324`). The size/difficulty/evil ids follow the source's private
/// enums (`WorldSizeId` :27-32, `WorldDifficultyId` :34-40, `WorldEvilId`
/// :42-47): difficulty is `Main.GameMode`'s 0 Normal / 1 Expert / 2 Master /
/// 3 Creative.
#[derive(Clone, Debug, PartialEq)]
pub struct NewWorldDraft {
    /// `_optionwWorldName` — `AssignRandomWorldName` (`:1007-1028`) composes
    /// one from the `RandomWorldName_Composition/Adjective/Location/Noun`
    /// localization pools (`Lang.CreateDialogFilter` over the
    /// `RandomWorldName_*` keys). [`assign_random_world_name_with`] draws a fresh
    /// name through the same four `SelectRandom` calls and the 1-in-10000
    /// `SpecialWorldName.TheConstant` roll; the default at
    /// `SetDefaultOptions` (`:314-327`) is the same composition.
    ///
    /// [`assign_random_world_name_with`]: NewWorldDraft::assign_random_world_name_with
    pub name: String,
    /// `_optionSeed` — blank means random (`FinishCreatingWorld`'s
    /// `SetSeedToRandomWithCurrentEvents` branch, `:987-989`).
    pub seed: String,
    /// `_optionSize` (`WorldSizeId`): 0 Small / 1 Medium / 2 Large.
    pub size: u8,
    /// `_optionDifficulty` (`WorldDifficultyId` = `Main.GameMode`): 0 Normal /
    /// 1 Expert / 2 Master / 3 Creative.
    pub difficulty: u8,
    /// `_optionEvil` (`WorldEvilId`): 0 Random / 1 Corruption / 2 Crimson.
    pub evil: u8,
    /// W4-d85: the Advanced tab's `WorldGenerationOptions` enabled state
    /// (`AWorldGenerationOption.Enabled`, the registration order of
    /// `WorldGenerationOptions.cs:30-39` — index 0 is Normal). The UI
    /// path starts Normal-on: `SetDefaultOptions` → `ClearSeed` →
    /// `WorldGenerationOptions.Reset()` (`UIWorldCreation.cs:318/:530`,
    /// `WorldGenerationOptions.cs:52-55`). The `Normal`/`Everything`
    /// event cascades live in [`NewWorldDraft::toggle_seed_option`].
    pub options_enabled: [bool; 10],
    /// `_isSpecialSeedText` (`UIWorldCreation.cs:55`) — the seed
    /// text names a classic option (`OnFinishedSettingSeed`, `:833-834`).
    pub is_special_seed_text: bool,
    /// `_secretSeedTextsEntered` (`:57`) — the micro-seed plaintexts the
    /// Advanced tab / seed keyboard enabled (`AddSeedFromSeedmenu`,
    /// `:1372-1375`).
    pub secret_texts: Vec<String>,
    /// `_disabledSecretSeedTextsEntered` (`:59`) — the texts parked by
    /// `EnableSecretSeedOptions(false)` (`:781-787`).
    pub disabled_secret_texts: Vec<String>,
    /// `FadedMouseOut`'s latch for the Back panel (`UIWorldCreation.cs:
    /// 687-691`): the ctor's `TEXT_PANEL_BG * 0.7` until the first hover-out,
    /// then the restore `*0.8` (`TEXT_PANEL_BG_AFTER_HOVER_OUT`). Mirrors
    /// `char_creation`'s `back_hovered_ever`.
    pub back_hovered_ever: bool,
    /// The Create panel's [`NewWorldDraft::back_hovered_ever`] twin.
    pub create_hovered_ever: bool,
    /// The Advanced tab's persisted hover latches (`a11-wca-01-1`): the Apply
    /// panel's `FadedMouseOut` restore (`UIWorldCreationAdvanced.cs:496`) and
    /// the description title's first-hover-out swap (`:397-400`). Kept on the
    /// shared draft so they survive the tab hops like the C# state object.
    pub advanced_hover: super::world_creation_advanced::HoverLatch,
}

impl Default for NewWorldDraft {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl NewWorldDraft {
    /// `SetDefaultOptions` (`UIWorldCreation.cs:314-327`) over the port's own
    /// inputs: `world_count` is `Main.WorldList.Count` at `NewWorldClick`
    /// (`UIWorldSelect.cs:113`), `active_difficulty` is
    /// `Main.ActivePlayerFileData.Player.difficulty` (`:320`).
    ///
    /// K5-6: the body's first line replaces `Main.ActiveWorldFileData` with a
    /// fresh `WorldFileData` (`:316`), whose `GameMode` is a plain int
    /// initialised to 0 (`WorldFileData.cs:45`). `_optionDifficulty`'s getter
    /// (`:121-131`) proxies `Main.GameMode` → `ActiveWorldFileData.GameMode`
    /// (`Main.cs:2814-2831`), so it reads **Normal** at that point even when a
    /// world from another mode was just loaded; the body's only difficulty
    /// write is the Creative arm for a difficulty-3 player (`:320-323`).
    /// `if active_difficulty == 3 { 3 } else { 0 }` is therefore faithful to
    /// `SetDefaultOptions`, not a stand-in for a session `Main.GameMode`.
    pub fn new(world_count: usize, active_difficulty: u8) -> Self {
        Self {
            name: Self::random_name_for_default(world_count),
            seed: String::new(), // `ClearSeed` (`:318`)
            size: 1,             // `WorldSizeId.Medium` (`:319`)
            // `if (Main.ActivePlayerFileData.Player.difficulty == 3)
            // this._optionDifficulty = WorldDifficultyId.Creative;` (`:320-323`).
            difficulty: if active_difficulty == 3 { 3 } else { 0 },
            evil: 0, // `WorldEvilId.Random` (`:324`)
            // `WorldGenerationOptions.Reset` — Normal enabled, the rest
            // off (`WorldGenerationOptions.cs:52-55`).
            options_enabled: [true, false, false, false, false, false, false, false, false, false],
            is_special_seed_text: false,
            secret_texts: Vec::new(),
            disabled_secret_texts: Vec::new(),
            back_hovered_ever: false,
            create_hovered_ever: false,
            advanced_hover: super::world_creation_advanced::HoverLatch::default(),
        }
    }

    /// `HasEnteredSpecialSeed` (`UIWorldCreation.cs:145`).
    pub fn has_entered_special_seed(&self) -> bool {
        !self.secret_texts.is_empty()
    }

    /// `HasDisabledSecretSeed` (`:147`).
    pub fn has_disabled_secret_seed(&self) -> bool {
        !self.disabled_secret_texts.is_empty()
    }

    /// `FinishCreatingWorld`'s exact seed resolution (`UIWorldCreation.cs:
    /// 981-1005`):
    ///
    /// - a blank base or a classic special-seed text takes
    ///   `SetSeedToRandomWithCurrentEvents` (`:987-989`) → a fresh
    ///   `new UnifiedRandom().Next()` decimal text (`WorldFileData.cs:402-405`)
    ///   from the clock-seeded `wld::identity_rng` stream;
    /// - otherwise the base is the typed text, trimmed to
    ///   `MAX_USER_SEED_TEXT_LENGTH = 40` (`Utils.TrimUserString`,
    ///   `:832`/`WorldFileData.cs:18`);
    /// - entered micro-seeds prepend the base with `|` (`:995-999`), so a
    ///   blank base randomises BEFORE the join (no trailing `|`).
    ///
    /// Inside the Halloween window `SetSeedToRandomWithCurrentEvents` writes
    /// `pumpkinseason|<random>` (A10-7b, `WorldFileData.cs:407-415`).
    pub fn finish_seed_text(&self, name: &str) -> String {
        // `Main.isHalloweenDateNow` (`Main.cs:13410-13424`) is the season
        // seam, read here at the one production call site and injected into
        // the pure resolver so witnesses pin the date.
        let (month, day) = tr_core::season::now_month_day();
        self.finish_seed_text_on(name, tr_core::season::is_halloween_date(month, day))
    }

    /// [`Self::finish_seed_text`] with the Halloween window injected — the
    /// test seam (a `true` matches `Main.isHalloweenDateNow` during Oct 10-31
    /// / Nov 1).
    pub fn finish_seed_text_on(&self, _name: &str, halloween: bool) -> String {
        // `if (_optionSeed.Length == 0 || _isSpecialSeedText)` →
        // `SetSeedToRandomWithCurrentEvents` (`UIWorldCreation.cs:987-989`):
        // a fresh `new UnifiedRandom().Next()` (`WorldFileData.cs:402-405`),
        // one draw per creation.
        let base = if self.seed.is_empty() || self.is_special_seed_text {
            let mut rng = tr_core::wld::identity_rng();
            halloween_random_base(&mut rng, halloween)
        } else {
            truncate_user_string(&self.seed, MAX_USER_SEED_TEXT_LENGTH)
        };
        if self.secret_texts.is_empty() {
            base
        } else {
            format!("{}|{}", self.secret_texts.join("|"), base)
        }
    }

    /// `OnFinishedSettingSeed`'s state write (`UIWorldCreation.cs:821-902`):
    /// the trimmed text first goes through `TryApplyingCopiedSeed`
    /// (`WorldFileData.cs:222-277`), which — on success — writes the world
    /// size/game mode/evil/options and replaces the entered micro-seeds;
    /// otherwise the C# stores `Utils.TrimUserString(..., 40)`. The keyboard
    /// callers store the returned text through this, so the draft itself (and
    /// a later keyboard reopen) carries the C#-trimmed value (K5-11 review).
    /// Returns the copied-seed branch's answer so the caller can play the
    /// enables' one `MenuAccept` (`WorldFileData.cs:271-275`).
    pub fn set_seed_text(&mut self, seed: &str) -> bool {
        if self.try_applying_copied_seed(seed.trim()) {
            return true;
        }
        self.seed = truncate_user_string(seed.trim(), MAX_USER_SEED_TEXT_LENGTH);
        false
    }

    /// `WorldFileData.TryApplyingCopiedSeed` (`WorldFileData.cs:222-277`): the
    /// world-select `size.difficulty.evil.seedOptionsSum[.seedText]` copy
    /// string. Parses the three option values (`value - 1` for size and
    /// difficulty; the evil value IS the UI enum, `_optionEvil`'s
    /// `WorldGenParam_Evil + 1` getter, `UIWorldCreation.cs:133-143`), the
    /// optional serialized-options bitmask, and the `|`-separated leading
    /// micro-seed plaintexts; then `WorldGenerationOptions.Reset` +
    /// `EnableSeedOptions` and a `SecretSeed.ClearAllSeeds` followed by the
    /// parsed enables. Returns whether the text was a copied seed (the caller
    /// then keeps it as the base text, `:826`).
    fn try_applying_copied_seed(&mut self, input: &str) -> bool {
        if input.trim().is_empty() {
            return false; // `string.IsNullOrWhiteSpace` (`:227`)
        }
        let mut rest = input;
        let Some(size) = take_seed_option_value(&mut rest) else {
            return false;
        };
        let Some(difficulty) = take_seed_option_value(&mut rest) else {
            return false;
        };
        let Some(evil) = take_seed_option_value(&mut rest) else {
            return false;
        };
        // `value <= 0 || value > 3` / `> 4` / `> 2` (`:235-246`).
        if !(1..=3).contains(&size) || !(1..=4).contains(&difficulty) || !(1..=2).contains(&evil) {
            return false;
        }
        // The fourth value is optional: a missing dot leaves `rest` untouched
        // and reads 0 (`:247-250`).
        let option_sum = take_seed_option_value(&mut rest).unwrap_or(0);
        // `while (TryParseSecretSeed(...))` (`:256-260`) — a non-secret
        // segment stops the walk without consuming it.
        let mut secret_texts = Vec::new();
        while let Some(text) = take_secret_seed(&mut rest) {
            secret_texts.push(text);
        }
        // `processedSeed.Length > MAX_USER_SEED_TEXT_LENGTH` (`:261-264`).
        if rest.encode_utf16().count() > MAX_USER_SEED_TEXT_LENGTH {
            return false;
        }
        // `WorldGen.SetWorldSize(value - 1)` (`:265`).
        self.size = (size - 1) as u8;
        // `Main.GameMode = value2 - 1` (`:266`).
        self.difficulty = (difficulty - 1) as u8;
        // `WorldGen.WorldGenParam_Evil = value3 - 1` (`:267`); the draft keeps
        // the UI enum, whose getter adds the 1 back (`:137`).
        self.evil = evil as u8;
        // `WorldGenerationOptions.Reset()` (`:268`) — Normal on, the rest off.
        self.set_option_enabled(0, true);
        // `EnableSeedOptions(value4)` (`:211-220`, `:269`) over
        // `seedOptionsInOrder` (`WorldFileData.cs:70-81`). The C# shifts a
        // SIGNED int, so a negative sum sign-extends into every tested bit.
        for (bit, id) in COPIED_SEED_OPTION_ORDER.iter().enumerate() {
            if ((option_sum >> bit) & 1) == 1 {
                self.set_option_enabled(Self::option_index(*id), true);
            }
        }
        // `WorldGen.SecretSeed.ClearAllSeeds()` + the enables (`:270-275`).
        self.secret_texts = secret_texts;
        // `_disabledSecretSeedTextsEntered.Clear()` (`UIWorldCreation.cs:828`).
        self.disabled_secret_texts.clear();
        // `this._optionSeed = processedSeed` (`:826`).
        self.seed = rest.to_string();
        true
    }

    /// `AddSeedFromSeedmenu` (`:1372-1375`).
    pub fn add_seed_from_seedmenu(&mut self, seed: &str) {
        self.secret_texts.push(seed.to_string());
    }

    /// `RemoveSeedFromSeedMenu` (`:1377-1380`) — the first matching text.
    pub fn remove_seed_from_seed_menu(&mut self, seed: &str) {
        if let Some(i) = self.secret_texts.iter().position(|s| s == seed) {
            self.secret_texts.remove(i);
        }
    }

    /// The `OPTION_TABLE` index of a `SeedOptionId` (the registration
    /// order both tables share, `WorldGenerationOptions.cs:30-39`).
    pub fn option_index(id: tr_core::seeds::SeedOptionId) -> usize {
        tr_core::seeds::OPTION_TABLE
            .iter()
            .position(|o| o.id == id)
            .expect("every option is registered")
    }

    /// The enabled classic flags the Advanced tab's toggles carry — the
    /// `WorldGen.Reset()` read (`WorldGen.cs:11135-11149`) over the live
    /// `Enabled` states, plus the Everything dependency mix.
    pub fn option_flags(&self) -> tr_core::seeds::SeedFlags {
        let mut flags = tr_core::seeds::SeedFlags::none();
        for (i, opt) in tr_core::seeds::OPTION_TABLE.iter().enumerate() {
            if self.options_enabled[i] {
                flags |= tr_core::seeds::flags_for_option(opt.id);
            }
        }
        flags
    }

    /// `FinishCreatingWorld`'s creation-time seed identity — what
    /// `WorldGen.Reset` reads (`WorldGen.cs:11141-11149`): the live
    /// `WorldGenerationOptions` Enabled states ([`Self::option_flags`]) and
    /// the enabled `SecretSeed`s ([`Self::secret_texts`]), never a re-parse
    /// of the joined seed text. In the Halloween window the random-seed arm
    /// (`_optionSeed.Length == 0 || _isSpecialSeedText`,
    /// `UIWorldCreation.cs:987-989` → `SetSeedToRandomWithCurrentEvents`)
    /// additionally enables `SecretSeed.halloweenGen`
    /// (`WorldFileData.cs:407-415`).
    pub fn creation_seed_identity(
        &self,
        halloween: bool,
    ) -> (tr_core::seeds::SeedFlags, tr_core::seeds::MicroSeedFlags) {
        let classic = self.option_flags();
        let mut micro = tr_core::seeds::micro_flags_for_texts(
            self.secret_texts.iter().map(String::as_str),
        );
        if halloween && (self.seed.is_empty() || self.is_special_seed_text) {
            micro.insert(tr_core::seeds::MicroSeedFlags::HALLOWEEN_GEN);
        }
        (classic, micro)
    }

    /// `AWorldGenerationOption.Enabled`'s setter (`AWorldGenerationOption.
    /// cs:16-31`) for one option: the state flips, then
    /// `OnEnabledStateChanged` (the option's own cascade) and the static
    /// `OnOptionStateChanged` subscribers (Normal's all-off read,
    /// Everything's dependency read) run. The subscriber order is the
    /// registration order — Normal (index 0) subscribes first, Everything
    /// (index 8) second (`WorldSeedOption_Normal.cs:15`,
    /// `WorldSeedOption_Everything.cs:41`).
    fn set_option_enabled(&mut self, index: usize, enabled: bool) {
        if self.options_enabled[index] == enabled {
            return; // `if (this._enabled != value)` (`:24`)
        }
        self.options_enabled[index] = enabled;
        // `OnEnabledStateChanged` — the option's own cascade.
        match index {
            // Normal: enabling clears every other option
            // (`WorldSeedOption_Normal.cs:23-36`). Each clear is itself a
            // setter call (the cascades recurse, as in the C#).
            0 if enabled => {
                for i in 1..10 {
                    self.set_option_enabled(i, false);
                }
            }
            // Everything: enabling sets all seven dependencies, disabling
            // clears them — but a disable with any dependency already off
            // returns early (`WorldSeedOption_Everything.cs:52-61`).
            8 => {
                const DEPS: [usize; 7] = [7, 2, 1, 6, 4, 3, 5]; // registration indices: Remix, Drunk, NotTheBees, NoTraps, DontStarve, Anniversary, ForTheWorthy
                if !enabled && DEPS.iter().any(|&d| !self.options_enabled[d]) {
                    // the early return (`:54-57`) — the subscribers still run
                } else {
                    for d in DEPS {
                        self.set_option_enabled(d, enabled);
                    }
                }
            }
            _ => {}
        }
        // `OnOptionStateChanged(this)` — the static subscribers.
        // Normal's `UpdateDependentState` (`WorldSeedOption_Normal.cs:
        // 18-21`): Normal is enabled iff every other option is off.
        let normal = self.options_enabled[1..].iter().all(|&e| !e);
        self.set_option_enabled(0, normal);
        // Everything's `UpdateDependentState` (`WorldSeedOption_
        // Everything.cs:44-50`): a changed dependency re-derives
        // Everything = all seven on.
        const DEPS: [usize; 7] = [7, 2, 1, 6, 4, 3, 5];
        if DEPS.contains(&index) && self.options_enabled[index] != self.options_enabled[8] {
            let all = DEPS.iter().all(|&d| self.options_enabled[d]);
            self.set_option_enabled(8, all);
        }
    }

    /// `ToggleSeedOption` (`UIWorldCreation.cs:754-765`): a special seed
    /// text clears first (`ClearSeedText`'s field writes, `:517-522`),
    /// then the option flips through the cascade setter.
    pub fn toggle_seed_option(&mut self, id: tr_core::seeds::SeedOptionId) {
        if self.is_special_seed_text {
            self.seed.clear();
            self.is_special_seed_text = false;
        }
        let index = Self::option_index(id);
        let next = !self.options_enabled[index];
        self.set_option_enabled(index, next);
    }

    /// `WorldGenerationOptions.SelectOption` (`WorldGenerationOptions.cs:
    /// 57-64`): `Reset()` (Normal on) then the option enable — the
    /// `OnFinishedSettingSeed` classic-text arm (`UIWorldCreation.cs:837`).
    pub fn select_option(&mut self, id: tr_core::seeds::SeedOptionId) {
        self.set_option_enabled(0, true);
        self.set_option_enabled(Self::option_index(id), true);
    }

    /// `OnFinishedSettingSeed`'s classic-option half (`UIWorldCreation.cs:
    /// 832-839`): `WorldGenerationOptions.GetOptionFromSeedText(this._optionSeed)`,
    /// then `SelectOption(option)` and `_isSpecialSeedText = true`; when no
    /// option matches, `_isSpecialSeedText = false`. Returns whether a
    /// classic option matched.
    ///
    /// A10-2: the C# runs this for EVERY text. The numeric aliases live in
    /// `SpecialSeedValues` (`5162020` → Drunk, `5162021`/`5162011` →
    /// Anniversary), so `option_for_seed_text`'s `TranslateSeed` walk matches
    /// them; the retired `!numeric` gate sent a bare all-digit alias down the
    /// plain arm and left the Advanced tab + `_isSpecialSeedText` untouched.
    pub fn resolve_seed_option_from_text(&mut self) -> bool {
        match tr_core::seeds::option_for_seed_text(&self.seed) {
            Some(option) => {
                self.is_special_seed_text = true;
                self.select_option(option);
                true
            }
            None => {
                self.is_special_seed_text = false;
                false
            }
        }
    }

    /// `EnableSecretSeedOptions` (`UIWorldCreation.cs:767-788`): enabling
    /// re-adds the parked texts whose seeds are not already enabled;
    /// disabling parks every entered text and clears the entered list.
    /// The `!secretSeed.Enabled` gate (`:773`) is keyed by the resolved
    /// `SecretSeed` identity (`CheckInputForSecretSeed`), not raw text
    /// equality: a parked spelling whose seed is already enabled (by a
    /// different spelling in the entered list, or earlier in this parked
    /// walk) is dropped; the entered-text list is the port's `Enabled`
    /// state.
    pub fn enable_secret_seed_options(&mut self, enabled: bool) {
        if enabled {
            let parked = std::mem::take(&mut self.disabled_secret_texts);
            for text in parked {
                let Some(id) = tr_core::seeds::check_input_for_secret_seed(&text) else {
                    continue;
                };
                let already_enabled = self.secret_texts.iter().any(|active| {
                    tr_core::seeds::check_input_for_secret_seed(active) == Some(id)
                });
                if !already_enabled {
                    self.secret_texts.push(text);
                }
            }
        } else {
            self.disabled_secret_texts.clear();
            self.disabled_secret_texts
                .extend(self.secret_texts.drain(..));
        }
    }

    /// The port's `AssignRandomWorldName` (`UIWorldCreation.cs:1007-1028`):
    /// four `Language.SelectRandom(Lang.CreateDialogFilter(prefix))` draws —
    /// the composition row plus one adjective/location/noun — formatted into
    /// the composition's `{Adjective}`/`{Location}`/`{Noun}` placeholders,
    /// then the `Main.rand.Next(10000) == 0`
    /// `SpecialWorldName.TheConstant` override, retried while the UTF-16
    /// length exceeds `MAX_NAME_LENGTH` (`:1027`).
    ///
    /// The C# draws from `Main.rand`; the caller owns the port's shared
    /// `Main.rand` stand-in (`App::rngs.global()`), so `ClickRandomizeName`
    /// and the live `WorldNew` redraw (`app/flow.rs`) advance the session
    /// stream, while `TR_SHOT` pins a deterministic seed
    /// (`pinned_world_name_rng`).
    ///
    /// `AssignRandomWorldName`'s `do/while` always assigns the formatted
    /// string (`UIWorldCreation.cs:1015-1027`), even when the pools are empty
    /// (the result is then `""`, whose length is not `> 27`).
    pub fn assign_random_world_name_with(&mut self, rng: &mut UnifiedRandom) {
        self.name = random_world_name(rng);
    }

    /// `SetDefaultOptions`'s `AssignRandomWorldName` (`:317`). The pure draft
    /// ctor seeds the deterministic composition (`world_count + 1`, the
    /// `TR_SHOT` pin — two identical captures stay SHA256-equal); the live
    /// `WorldNew` flow re-draws the name from the shared `Main.rand` stream
    /// (`App::rngs.global()`) right after the screen opens (`app/flow.rs`,
    /// c1160). The clock-seeded `identity_rng` is never a world-name source.
    fn random_name_for_default(world_count: usize) -> String {
        let mut rng = UnifiedRandom::new(world_count as i32 + 1);
        let name = random_world_name(&mut rng);
        if name.is_empty() && crate::env::shot_set() {
            // A08-0401 / `UIWorldCreation.cs:1027`: with missing
            // `RandomWorldName_*` pools vanilla assigns `""` and the Create
            // path prompts via the name keyboard; only the TR_SHOT capture
            // keeps the stand-in so two shots stay SHA-equal.
            Self::stand_in_name(world_count)
        } else {
            name
        }
    }

    /// `Lang.gen[57] + " " + (Main.WorldList.Count + 1)` (`UIWorldSelect.cs:
    /// 113`) as `"World {n+1}"` — only the no-localization fallback now, not
    /// the displayed default.
    pub fn stand_in_name(world_count: usize) -> String {
        format!("World {}", world_count + 1)
    }
}

/// `WorldFileData.seedOptionsInOrder` (`WorldFileData.cs:70-81`) — the
/// `EnableSeedOptions` bit order. Registration indices differ (this list is
/// Drunk first, Normal absent), so the enable goes through
/// [`NewWorldDraft::option_index`].
const COPIED_SEED_OPTION_ORDER: [tr_core::seeds::SeedOptionId; 9] = [
    tr_core::seeds::SeedOptionId::Drunk,
    tr_core::seeds::SeedOptionId::NotTheBees,
    tr_core::seeds::SeedOptionId::ForTheWorthy,
    tr_core::seeds::SeedOptionId::Anniversary,
    tr_core::seeds::SeedOptionId::DontStarve,
    tr_core::seeds::SeedOptionId::Remix,
    tr_core::seeds::SeedOptionId::NoTraps,
    tr_core::seeds::SeedOptionId::Everything,
    tr_core::seeds::SeedOptionId::Skyblock,
];

/// `WorldFileData.TryParseSeedOptionValue` (`WorldFileData.cs:279-293`): the
/// text before the first `.`, parsed as a C# `int` (`NumberStyles.Integer`
/// tolerates surrounding whitespace; a failed parse must NOT consume the text).
fn take_seed_option_value(rest: &mut &str) -> Option<i32> {
    let (head, tail) = rest.split_once('.')?;
    // A08-0402 / `WorldFileData.cs:287`: `int.TryParse` (`NumberStyles.Integer`)
    // trims ASCII whitespace only (U+0009..U+000D, U+0020), like
    // `tr_core::seeds::translate_seed`; non-ASCII spaces make the parse fail.
    let value = head
        .trim_matches(|c: char| c.is_ascii_whitespace())
        .parse::<i32>()
        .ok()?;
    *rest = tail;
    Some(value)
}

/// `WorldFileData.TryParseSecretSeed` (`WorldFileData.cs:295-311`): the text
/// before the first `|`, kept only when `CheckInputForSecretSeed` accepts it —
/// an invalid segment stops the walk without consuming it.
fn take_secret_seed(rest: &mut &str) -> Option<String> {
    let (head, tail) = rest.split_once('|')?;
    tr_core::seeds::check_input_for_secret_seed(head)?;
    *rest = tail;
    Some(head.to_string())
}

/// `Lang.CreateDialogFilter` prefixes for `AssignRandomWorldName`
/// (`UIWorldCreation.cs:1011-1014`).
const RANDOM_NAME_COMPOSITION: &str = "RandomWorldName_Composition.";
const RANDOM_NAME_ADJECTIVE: &str = "RandomWorldName_Adjective.";
const RANDOM_NAME_LOCATION: &str = "RandomWorldName_Location.";
const RANDOM_NAME_NOUN: &str = "RandomWorldName_Noun.";

/// `Language.SelectRandom(Lang.CreateDialogFilter(prefix))`
/// (`LanguageManager.cs:404-421`): one `Main.rand.Next(num)` draw, then the
/// reverse-index row pick. The composition template is the C#
/// `checkConditions: false` filter (`UIWorldCreation.cs:1011`) — its
/// `{Adjective}`/`{Location}`/`{Noun}` placeholders are formatting
/// substitutions, not dialog conditions — while the other three calls use the
/// default `checkConditions: true` (`Lang.cs:422-425`), so conditional rows
/// only join their pools while `ConditionsMet` holds. `lang::text` leaves
/// unresolved placeholders intact for [`format_world_name`]. `next_max(0)`
/// pays the C# `Next(0)` draw on an empty category.
fn select_random_text(rng: &mut UnifiedRandom, prefix: &str, check_conditions: bool) -> String {
    let keys = crate::lang::dialog_prefix_keys(prefix, check_conditions);
    let index = rng.next_max(keys.len() as i32);
    // `Language.SelectRandom`'s `--num == index` walk returns the row at the
    // REVERSE position (`LanguageManager.cs:415-420`).
    keys.get(keys.len().wrapping_sub(1).wrapping_sub(index as usize))
        .map(|key| crate::lang::text(key))
        .unwrap_or_default()
}

/// `LocalizedText.FormatWith(new { Adjective, Location, Noun })`
/// (`UIWorldCreation.cs:1015-1021` → `LocalizedText.cs:100-107,195-207`): the
/// template is a `VariableText` (`VariableText.cs:29-118`). Reuse tr-core's
/// port (`LocalizedText::value_with`: .NET `\w` matcher, `{{`/`}}` escapes and
/// the `string.Format` pass) so the placeholder grammar and the final formatting
/// match C# exactly (A08-0403). A name the anonymous object lacks falls back to
/// `Lang.GetGlobalSubstitution(name)` (`LocalizedText.cs:205`, A08-0405): a
/// global bool feeds `{?Name}`/`{?!Name}`, a global string/boxed value
/// substitutes `{Name}`. A lookup that still resolves null fails `TryFormat`,
/// so `FormatWith` falls back to the raw template; `{?Name}` requires a true
/// bool lookup (a string is not a bool), `{?!Name}` passes on the same false
/// result and is stripped. All-or-nothing, never partial.
fn format_world_name(composition: &str, adjective: &str, location: &str, noun: &str) -> String {
    let text = tr_core::localization::LocalizedText::new("", composition, false);
    text.value_with(&|name| {
        let value = match name {
            "Adjective" => adjective.to_string(),
            "Location" => location.to_string(),
            "Noun" => noun.to_string(),
            _ => return crate::lang::substitution(name),
        };
        Some(tr_core::localization::Substitution::Text(value))
    })
}

/// One `AssignRandomWorldName` iteration (`UIWorldCreation.cs:1009-1027`) —
/// separated so the draw order is testable without the localization manager.
fn random_world_name(rng: &mut UnifiedRandom) -> String {
    loop {
        let composition = select_random_text(rng, RANDOM_NAME_COMPOSITION, false);
        let adjective = select_random_text(rng, RANDOM_NAME_ADJECTIVE, true);
        let location = select_random_text(rng, RANDOM_NAME_LOCATION, true);
        let noun = select_random_text(rng, RANDOM_NAME_NOUN, true);
        let mut name = format_world_name(&composition, &adjective, &location, &noun);
        // `if (Main.rand.Next(10000) == 0)` (`:1022-1025`) — the draw happens
        // on every iteration, before the override.
        if rng.next_max(10000) == 0 {
            name = crate::lang::text("SpecialWorldName.TheConstant");
        }
        // `while (this._optionwWorldName.Length > 27)` (`:1027`) — C#
        // `string.Length` counts UTF-16 code units.
        if name.encode_utf16().count() <= MAX_NAME_LENGTH {
            return name;
        }
    }
}

// --- The row tables (`AddWorld*Options`, `UIWorldCreation.cs:360-499`) --------

/// The size row's display ids (`WorldSizeId.Small/Medium/Large`, `:362-366`)
/// — row index == draft id.
pub const SIZE_ROW_IDS: [u8; 3] = [0, 1, 2];

/// The difficulty row's display order (`:407-413`): `WorldDifficultyId`.
/// Creative, Normal, Expert, Master — the enum ids 3, 0, 1, 2.
pub const DIFFICULTY_ROW_IDS: [u8; 4] = [3, 0, 1, 2];

/// The evil row's display ids (`WorldEvilId.Random/Corruption/Crimson`,
/// `:458-463`) — row index == draft id.
pub const EVIL_ROW_IDS: [u8; 3] = [0, 1, 2];

/// (label, title tint) per size button (`UIWorldCreation.cs:368-385`):
/// `Lang.menu[92..94]` ("Small"/"Medium"/"Large") with `Color.Cyan`,
/// `Color.Lerp(Cyan, LimeGreen, 0.5)`, `Color.LimeGreen`. The lerp is XNA's
/// byte-space `Color.Lerp` (`color::lerp`): `(0, 255, 255)` -> `(25, 230, 152)`.
pub fn size_row_label(k: usize) -> String {
    crate::lang::menu(92 + k as usize)
}
pub const SIZE_ROWS: [([u8; 4]); 3] = [
    [0, 255, 255, 255],   // Color.Cyan (`:382`)
    [25, 230, 152, 255],  // Lerp(Cyan, LimeGreen, 0.5) (`:383`)
    [50, 205, 50, 255],   // Color.LimeGreen (`:384`)
];

/// (label, title tint) per difficulty button (`:414-434`): `UI.Creative`
/// "Journey" / `UI.Normal` "Classic" / `UI.Expert` / `UI.Master` with
/// `Main.creativeModeColor` / White / `Main.mcColor` / `Main.hcColor`.
pub fn difficulty_row_label(k: usize) -> String {
    match k {
        0 => crate::lang::text("UI.Creative"),
        1 => crate::lang::text("UI.Normal"),
        2 => crate::lang::text("UI.Expert"),
        _ => crate::lang::text("UI.Master"),
    }
}
pub const DIFFICULTY_ROWS: [[u8; 4]; 4] = [
    uistate::CREATIVE_MODE_COLOR, // (`:430`)
    [255, 255, 255, 255],         // Color.White (`:431`)
    uistate::MC_COLOR,            // (`:432`)
    uistate::HC_COLOR,            // (`:433`)
];

/// `AddWorldDifficultyOptions`'s row-0 `UIText` size (`UIWorldCreation.cs:
/// 437-441`): `bool flag = Russian || Japanese active`, then
/// `textSize = ((i == 0) & flag) ? 0.75f : 1f`. Only the Journey
/// (`WorldDifficultyId.Creative`, `UI.Creative`) row shrinks — the other three
/// keep 1.
pub fn journey_title_scale() -> f32 {
    let flag = matches!(
        crate::lang::active_culture(),
        tr_core::localization::GameCulture::Russian
            | tr_core::localization::GameCulture::Japanese
    );
    if flag { 0.75 } else { 1.0 }
}

/// (label, title tint) per evil button (`:464-481`): `Lang.misc[103]` "Random"
/// / `Lang.misc[101]` "Corruption" / `Lang.misc[102]` "Crimson" with White /
/// `Color.MediumPurple` / `Color.IndianRed` (the XNA named colours,
/// #9370DB / #CD5C5C).
///
/// The row reads **`Lang.misc`** (`Lang.cs:484` → `LegacyMisc.*`), not
/// `Lang.menu`: `LegacyMenu.101/102/103` are "Background Off" / "Select
/// language" / "Language", which is what this row used to show.
pub fn evil_row_label(k: usize) -> String {
    match k {
        1 => crate::lang::misc(101),
        2 => crate::lang::misc(102),
        _ => crate::lang::misc(103),
    }
}
pub const EVIL_ROWS: [[u8; 4]; 3] = [
    [255, 255, 255, 255],      // Color.White (`:478`)
    [147, 112, 219, 255],      // Color.MediumPurple (`:479`)
    [205, 92, 92, 255],        // Color.IndianRed (`:480`)
];

/// `GroupOptionButton._color` (`GroupOptionButton.cs:133`) — every
/// `UIWorldCreation` button keeps the ctor default
/// `Colors.InventoryDefaultColor`; the row tints above colour the title text
/// and nothing else (the panels and icons derive from `_color`).
pub const OPTION_BUTTON_COLOR: [u8; 4] = uistate::INVENTORY_DEFAULT_COLOR;

/// The `GroupOptionButton` layer colours (`GroupOptionButton.cs:210-260`),
/// returned as `(fill, accent)`:
///
/// * `fill` — the `PanelGrayscale` spliced-panel colour, always drawn:
///   `Color.Lerp(Color.Black, color, FadeFromBlack = 1) * _opacity = 0.7`
///   (`:233`).
/// * `accent` — the topmost layer: the hovered `CategoryPanelBorder`'s plain
///   white (`:240`) when `hovered`, otherwise the `Lerp(color, White,
///   _whiteLerp = 0.7) * 0.7` rim (`:236`), which is also the 32x32
///   option-row icons' idle tint (`:247`). The rim and the hover border are
///   **separate** C# passes — the selected rim is not recoloured by hover —
///   so `draw_option_button` reads the rim from the `hovered = false` call
///   and draws the border from the plain white. The 40x40 icon buttons are
///   always selected (`option: true`), so their icons stay White (see
///   `draw_icon_button`).
pub fn option_button_colors(selected: bool, hovered: bool, color: [u8; 4]) -> ([u8; 4], [u8; 4]) {
    // `Color.Lerp(Color.Black, color, this.FadeFromBlack) * num` (`:233`) —
    // the lerp with 1.0 is `color` itself.
    let fill = super::color::mul(color, 0.7);
    // `Color.Lerp(color, Color.White, this._whiteLerp) * num` (`:236`/`:247`).
    // XNA `Color.Lerp` is byte-space (`color::lerp`, 1.4.6.2 semantics):
    // (63,65,151) -> (197,198,223) -> `* 0.7` truncates to [137,138,156,178].
    let rim = super::color::mul(super::color::lerp(color, [255, 255, 255, 255], 0.7), 0.7);
    let accent = match (selected, hovered) {
        // `:240` — the hovered border is `_borderColor` = White; it is a
        // separate pass over the rim, not a recolour of it.
        (_, true) => [255, 255, 255, 255],
        // `:236` — the selected rim; `(false, false)` reads the same formula
        // back for the idle icon tint (`:247`).
        (true, false) | (false, false) => rim,
    };
    (fill, accent)
}

// --- The layout ------------------------------------------------------------------

/// Every static rect, resolved through `uistate::resolve` in the source's
/// construction order (`BuildPage` -> `MakeInfoMenu` -> the option builders).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// (550, 152, 500, 452) (`UIWorldCreation.cs:166-176`).
    pub root: [f32; 4],
    /// (550, 202, 500, 298) (`:177-185`).
    pub panel: [f32; 4],
    /// The right column: the panel's full rect; its children resolve against
    /// the PaddingTop 8 / Bottom 12 inner (`:187-197`).
    pub right: [f32; 4],
    /// The info container's inner rect (560, 210, 480, 278) — the
    /// `SetPadding(10)` container every info child resolves against
    /// (`:208-218`).
    pub info: [f32; 4],
    /// The `IconRandomName` button, 40x40 (`:223-234`).
    pub random_name_icon: [f32; 4],
    /// The name plate: `UICharacterNameButton`, W `(-132, 1)`, Left 44
    /// (`:236-248`).
    pub name_button: [f32; 4],
    /// The `IconRandomSeed` button, 40x40 (`:250-263`).
    pub seed_button: [f32; 4],
    /// The seed plate (`:264-277`).
    pub seed_plate: [f32; 4],
    /// The 84x84 preview, HAlign 1 (`:278-286`).
    pub preview: [f32; 4],
    /// The four separators at `Top = accumulated - 8` (`:288-299`,
    /// `:303-311`).
    pub separators: [[f32; 4]; 4],
    /// The size row, three buttons of W `(-4*(n-1), 1/n)` (`:360-403`).
    pub size_buttons: [[f32; 4]; 3],
    /// The difficulty row, four buttons of W `(-1*(n-1), 1/n)` (`:405-454`).
    pub difficulty_buttons: [[f32; 4]; 4],
    /// The evil row (`:456-499`).
    pub evil_buttons: [[f32; 4]; 3],
    /// The 40-tall description panel (`:328-356`).
    pub description: [f32; 4],
    /// (550, 509, 240, 50) (`:637-648`; the `MakeBackAndCreatebuttons` twin
    /// of Task 7's — the plan's 559 was the button bottom, not its top).
    pub back: [f32; 4],
    /// (810, 509, 240, 50) (`:650-662`).
    pub create: [f32; 4],
}

/// `layout(screen, plate_w)` — the whole page through the shared pass.
/// `plate_w` is the font-measured plate title width, the plan's font-free
/// convention parameter; every *rect* here is style-driven and font-free
/// (the plates resolve `Width (-132, 1)` against the 480 info inner), so —
/// exactly like Task 7's `name_w` — it feeds only the draw's text placement.
pub fn layout(screen: Vec2, plate_w: f32) -> Layout {
    let _ = plate_w; // the plate rect chain is `(-132, 1)` of the info inner; see `draw`.
    let full = super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]); // `UIState.cs:9-11`
    // The root: `Width 500, Height 434+18, Top 170-18, HAlign .5, VAlign 0`
    // (`:166-176`), `SetPadding(0)` (`:175`).
    let root = uistate::resolve(
        full,
        uistate::Style::px(0.0),
        uistate::Style::px(170.0 - 18.0),
        uistate::Style::px(500.0),
        uistate::Style::px(434.0 + 18.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let root_inner = uistate::inner(root, [0.0; 4]);
    // The panel: `Width 100%, Height 280+18, Top 50` (`:177-185`), padding 0.
    let panel = uistate::resolve(
        root_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(50.0),
        uistate::Style::pct(1.0),
        uistate::Style::px(280.0 + 18.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let panel_inner = uistate::inner(panel, [0.0; 4]);
    // The right column: `Top 0, Width (0, 1), Height (0, 1), HAlign 1` with
    // `PaddingTop 8 / PaddingBottom 12` (`:187-197`).
    let right = uistate::resolve(
        panel_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::new(0.0, 1.0),
        uistate::Style::new(0.0, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0, 8.0, 0.0, 12.0],
    );
    let right_inner = uistate::inner(right, [0.0, 8.0, 0.0, 12.0]);
    // The info container: `Width/Height (0, 1), HAlign .5, SetPadding(10),
    // PaddingBottom/Top = 0` (`:208-218`) — the field carries its INNER rect.
    let info_outer = uistate::resolve(
        right_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::new(0.0, 1.0),
        uistate::Style::new(0.0, 1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [10.0, 0.0, 10.0, 0.0],
    );
    let info = uistate::inner(info_outer, [10.0, 0.0, 10.0, 0.0]);

    // `num = 0` (`:219`) — the two plate rows (`:223-277`).
    let row1_top = 0.0;
    // The randomize-name button: 40x40, `HAlign 0`, `Top num` (`:223-234`).
    let random_name_icon = uistate::resolve(
        info,
        uistate::Style::px(0.0),
        uistate::Style::px(row1_top),
        uistate::Style::px(40.0),
        uistate::Style::px(40.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The name plate: `Width (-num3, 1)`, `Left num2 = 44`, `Top num`
    // (`:236-248`); `num3 = 88 + num2 = 132` (`:220-221`).
    let name_button = uistate::resolve(
        info,
        uistate::Style::px(44.0), // `pixels = num2` (`:222`)
        uistate::Style::px(row1_top),
        uistate::Style::new(-132.0, 1.0),
        uistate::Style::px(40.0), // `UICharacterNameButton.cs:41`
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // `num += plate height + 4` (`:249`).
    let row2_top = row1_top + 40.0 + 4.0;
    // The seed (advanced) button: 40x40 at `Top num` (`:250-263`).
    let seed_button = uistate::resolve(
        info,
        uistate::Style::px(0.0),
        uistate::Style::px(row2_top),
        uistate::Style::px(40.0),
        uistate::Style::px(40.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The seed plate (`:264-277`).
    let seed_plate = uistate::resolve(
        info,
        uistate::Style::px(44.0),
        uistate::Style::px(row2_top),
        uistate::Style::new(-132.0, 1.0),
        uistate::Style::px(40.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The preview: `84x84, HAlign 1, VAlign 0` (`:278-286`).
    let preview = uistate::resolve(
        info,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::px(84.0),
        uistate::Style::px(84.0),
        1.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // `num += plate height + 10` (`:287`) — 94. The separators:
    // `AddHorizontalSeparator(container, num + 2)` first (`:288`), then one
    // per `num += 48` step (`:291-298`), each at `Top = accumulated - 8`
    // (`:308`) with the separator sheet's 4 px height
    // (`UIHorizontalSeparator.cs:23-27`).
    let sep_tops = [94.0 + 2.0, 142.0, 190.0, 238.0];
    let separators = sep_tops.map(|acc| {
        uistate::resolve(
            info,
            uistate::Style::px(0.0),
            uistate::Style::px(acc - 8.0),
            uistate::Style::pct(1.0),
            uistate::Style::px(4.0),
            0.0,
            0.0,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });

    // The option rows (`AddWorldSizeOptions` :360-403, `AddWorldDifficulty-
    // Options` :405-454, `AddWorldEvilOptions` :456-499): each button keeps
    // the ctor's 34 px height (`GroupOptionButton.cs:125`), `Left (0, 0)`,
    // `HAlign i/(n-1)`, `Top = accumulated` (`:394-398`, `:445-449`,
    // `:490-494`), and `Width (-pitch*(n-1), 1/n)` (`:391`, `:442`, `:487`).
    fn row_rects<const N: usize>(info: [f32; 4], top: f32, pitch: f32) -> [[f32; 4]; N] {
        std::array::from_fn(|i: usize| {
            uistate::resolve(
                info,
                uistate::Style::px(0.0), // `Left = (1 - usable) = 0%` (`:392`)
                uistate::Style::px(top),
                uistate::Style::new(-pitch * (N as f32 - 1.0), 1.0 / N as f32),
                uistate::Style::px(34.0), // `GroupOptionButton.cs:125`
                i as f32 / (N as f32 - 1.0),
                0.0,
                0.0,
                0.0,
                f32::MAX,
                [0.0; 4],
            )
        })
    }
    // The rows sit at the accumulated `num`s 94 / 142 / 190 (`:290`, `:293`,
    // `:296`); the 48 px pitch is the builder tail (`:291`, `:294`, `:297`).
    let size_buttons = row_rects::<3>(info, 94.0, 4.0);
    let difficulty_buttons = row_rects::<4>(info, 142.0, 1.0);
    let evil_buttons = row_rects::<3>(info, 190.0, 4.0);

    // The description panel: `HAlign .5, VAlign 1, Width (0, 1), Height 40,
    // Top 2` (`:328-339`) — 278 - 40 + 2 below the info top.
    let description = uistate::resolve(
        info,
        uistate::Style::px(0.0),
        uistate::Style::px(2.0),
        uistate::Style::new(0.0, 1.0),
        uistate::Style::px(40.0),
        0.5,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );

    // Back / Create: `Width (-10, 0.5), Height 50, VAlign 1, HAlign 0/1,
    // Top -45` of the ROOT (`MakeBackAndCreatebuttons`, `:635-663`).
    let back = uistate::resolve(
        root_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(-45.0),
        uistate::Style::new(-10.0, 0.5),
        uistate::Style::px(50.0),
        0.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let create = uistate::resolve(
        root_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(-45.0),
        uistate::Style::new(-10.0, 0.5),
        uistate::Style::px(50.0),
        1.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );

    Layout {
        root,
        panel,
        right,
        info,
        random_name_icon,
        name_button,
        seed_button,
        seed_plate,
        preview,
        separators,
        size_buttons,
        difficulty_buttons,
        evil_buttons,
        description,
        back,
        create,
    }
}

// --- Clicks -----------------------------------------------------------------------

/// What a click does — the `OnLeftMouseDown` subscriptions of
/// `UIWorldCreation.cs:231, 243, 258, 272, 393, 439, 484, 647, 660`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// The `IconRandomName` button (`ClickRandomizeName` -> `AssignRandomWorldName`,
    /// `:497-503`).
    RandomName,
    /// The seed row: the plate's `Click_SetSeed` -> `OpenSeedInputMenu`
    /// (`:697-708`).
    Seed,
    /// The seed icon's `ClickAdvancedSeedMenu` (`:505-511`) — W4-d85
    /// ports the Advanced tab, so the icon opens it. The handler itself has
    /// no `PlaySound`; the icon is a `GroupOptionButton` whose
    /// `LeftMouseDown` plays 12 (`GroupOptionButton.cs:255`) — K5-5.
    AdvancedSeed,
    /// Legacy alias of [`Click::AdvancedSeed`] kept for the flow's old
    /// degraded arm; [`click_at`] no longer produces it.
    SeedIcon,
    /// A size option (`ClickSizeOption`, `:541-551`) — the `WorldSizeId`.
    Size(u8),
    /// A difficulty option (`ClickDifficultyOption`, `:553-563`) — the
    /// `WorldDifficultyId` (display order Journey/Classic/Expert/Master).
    Difficulty(u8),
    /// An evil option (`ClickEvilOption`, `:565-575`).
    Evil(u8),
    /// The name plate (`Click_SetName` -> `UIVirtualKeyboard`, `:689-695`).
    Name,
    /// The Create panel (`Click_NamingAndCreating` -> `FinishCreatingWorld`,
    /// `:710-724`).
    Create,
    /// The Back panel (`Click_GoBack` -> `GoBack` -> `OpenWorldSelectUI`,
    /// `:665-674`).
    Back,
    None,
}

/// W4-g22 DOC-SWEEP — the per-site click cue of the world creator's
/// handlers (the 888 inline-cue census, `UIWorldCreation.cs`). The option
/// rows and the two plate icons are `GroupOptionButton`s whose
/// `LeftMouseDown` plays 12 (`GroupOptionButton.cs:255`) before the
/// handler runs; the naming/seed/create handlers play 10 themselves.
/// `Back` answers `None` here: its `GoBack` 11 (`:672`) already rides the
/// flow hop (`FlowClick::WorldCreateBack` → `handle_front_click`'s
/// Menu_Close, Bug 17) — a second play would double the cue.
pub fn click_cue(click: Click) -> Option<u32> {
    Some(match click {
        // `ClickRandomizeName` (`:497-503`) and the seed icon's
        // `ClickAdvancedSeedMenu` (`:505-511`) both ride their
        // `GroupOptionButton`'s own 12 (`GroupOptionButton.cs:255`);
        // the icon's handler itself plays nothing, so the flow must not add
        // the generic 10 (K5-5, `app/flow.rs`'s no-cue list).
        Click::RandomName | Click::AdvancedSeed | Click::SeedIcon => 12,
        // `ClickSizeOption`/`ClickDifficultyOption`/`ClickEvilOption`
        // (`:541-575`) — the `GroupOptionButton.LeftMouseDown` 12.
        Click::Size(_) | Click::Difficulty(_) | Click::Evil(_) => 12,
        // `Click_SetName` (`:691`), `OpenSeedInputMenu` (`:704`),
        // `Click_NamingAndCreating` (`:712`) play 10 before the keyboard
        // opens / the creation finishes.
        Click::Name | Click::Seed | Click::Create => 10,
        _ => return None,
    })
}

/// W4-g22 DOC-SWEEP — the hover-sounding element under the pointer: the
/// two `GroupOptionButton` plate icons + the ten option rows
/// (`GroupOptionButton.cs:212-223`'s DrawSelf latch, 12 once per enter),
/// the two `UICharacterNameButton` plates (`UICharacterNameButton.cs:65-76`,
/// same latch) and the Back/Create `FadedMouseOver` panels (`:678`).
/// Ids are stable per element for the App's Bug-17 edge latch.
pub fn hover_element(l: &Layout, mouse: Vec2) -> Option<u32> {
    if in_rect(mouse, l.random_name_icon) {
        return Some(0); // `GroupOptionButton.cs:216`
    }
    if in_rect(mouse, l.seed_button) {
        return Some(1); // `GroupOptionButton.cs:216`
    }
    if in_rect(mouse, l.name_button) {
        return Some(2); // `UICharacterNameButton.cs:69`
    }
    if in_rect(mouse, l.seed_plate) {
        return Some(3); // `UICharacterNameButton.cs:69`
    }
    for (k, _) in l.size_buttons.iter().enumerate() {
        if in_rect(mouse, l.size_buttons[k]) {
            return Some(10 + k as u32); // `GroupOptionButton.cs:216`
        }
    }
    for (k, _) in l.difficulty_buttons.iter().enumerate() {
        if in_rect(mouse, l.difficulty_buttons[k]) {
            return Some(20 + k as u32); // `GroupOptionButton.cs:216`
        }
    }
    for (k, _) in l.evil_buttons.iter().enumerate() {
        if in_rect(mouse, l.evil_buttons[k]) {
            return Some(30 + k as u32); // `GroupOptionButton.cs:216`
        }
    }
    if in_rect(mouse, l.back) {
        return Some(40); // `FadedMouseOver` (`:678`)
    }
    if in_rect(mouse, l.create) {
        return Some(41); // `FadedMouseOver` (`:678`)
    }
    None
}

/// The click table over the live geometry, in append order: the two 40x40
/// icons, the two plates, the three option rows, then Back/Create. Nothing
/// overlaps (the info rows end 19 px above the description, and the pair sits
/// 9 px below the panel), so the order only mirrors the C#'s tree.
pub fn click_at(l: &Layout, mouse: Vec2) -> Click {
    if in_rect(mouse, l.random_name_icon) {
        return Click::RandomName; // `:497-503`
    }
    if in_rect(mouse, l.seed_button) {
        return Click::AdvancedSeed; // `:505-511` — the Advanced tab (W4-d85)
    }
    if in_rect(mouse, l.name_button) {
        return Click::Name; // `:689-695`
    }
    if in_rect(mouse, l.seed_plate) {
        return Click::Seed; // `:697-708`
    }
    for (k, id) in SIZE_ROW_IDS.iter().enumerate() {
        if in_rect(mouse, l.size_buttons[k]) {
            return Click::Size(*id); // `:541-551`
        }
    }
    for (k, id) in DIFFICULTY_ROW_IDS.iter().enumerate() {
        if in_rect(mouse, l.difficulty_buttons[k]) {
            return Click::Difficulty(*id); // `:553-563`
        }
    }
    for (k, id) in EVIL_ROW_IDS.iter().enumerate() {
        if in_rect(mouse, l.evil_buttons[k]) {
            return Click::Evil(*id); // `:565-575`
        }
    }
    if in_rect(mouse, l.back) {
        return Click::Back; // `:665-668`
    }
    if in_rect(mouse, l.create) {
        return Click::Create; // `:710-724`
    }
    Click::None
}

// --- The preview (`UIWorldCreationPreview.cs`) -------------------------------------

/// `UpdateOption`'s layer mapping (`UIWorldCreationPreview.cs:64-69` +
/// `DrawSelf`'s switches, `:71-132`), returned as
/// `(background, size, evil, bunny)` — indices into `Lookups::wc_preview_bg`
/// (Normal1/Expert1/Master1), `wc_preview_size`, `wc_preview_evil` and
/// `wc_preview_bunny` (Normal2/Creative2/Expert2/Master2 in the Lookups'
/// build order). The bg switch: difficulty 0 and 3 both draw Normal1 (`:76-82`),
/// 1 Expert1, 2 Master1; the bunny switch adds Creative2 for difficulty 3
/// (`:116-130`). None of the C# switches has a `default`, so a byte outside
/// the listed cases draws that layer not at all; the mapping returns an index
/// one past the sheet array (3 for bg/size/evil, 4 for the bunny), which
/// [`draw_preview`]'s `.get()` turns into "draw nothing".
pub fn preview_layers(draft: &NewWorldDraft) -> (usize, usize, usize, usize) {
    let bg = match draft.difficulty {
        1 => 1,     // `_BackgroundExpertTexture` (`:83-86`)
        2 => 2,     // `_BackgroundMasterTexture` (`:87-90`)
        0 | 3 => 0, // `_BackgroundNormalTexture` (`:76-82`)
        _ => 3,     // no `default`: nothing is drawn (`:76-90`)
    };
    let bunny = match draft.difficulty {
        0 => 0, // `_BunnyNormalTexture` (`:118-120`)
        1 => 2, // `_BunnyExpertTexture` (`:121-123`)
        2 => 3, // `_BunnyMasterTexture` (`:124-126`)
        3 => 1, // `_BunnyCreativeTexture` (`:127-129`)
        _ => 4, // no `default` (`:116-130`)
    };
    let size = if draft.size <= 2 {
        draft.size as usize
    } else {
        3
    };
    let evil = if draft.evil <= 2 {
        draft.evil as usize
    } else {
        3
    };
    (bg, size, evil, bunny)
}

/// XNA `Color.DarkGray` — the size/evil/bunny tint under Expert/Master
/// (`UIWorldCreationPreview.cs:85,89`).
const DARK_GRAY: [u8; 4] = [169, 169, 169, 255];

/// `UIWorldCreationPreview.DrawSelf` (`:71-132`): the 76x76 layer stack at
/// `dimensions + (4, 4)` (`:74`), then the 84x84 `PreviewBorder` at the
/// element origin (`:131`). The bg layer draws White; the size/evil layers
/// and the bunny draw the difficulty tint (`color`, `:75-91`), the Master
/// bunny multiplied `* 1.2` (`:125`) through the XNA `Color * float` clamp — e.g.
/// White → (255, 255, 255, 255), DarkGray → (202, 202, 202, 255): the vanilla
/// Master bunny stays opaque.
pub fn draw_preview(r: &mut SpriteRenderer, lookups: &assets::Lookups, l: &Layout, draft: &NewWorldDraft) {
    let (bg, size, evil, bunny) = preview_layers(draft);
    let pos = [l.preview[0] + 4.0, l.preview[1] + 4.0]; // `:74`
    let frame = [76.0, 76.0];
    let color = match draft.difficulty {
        1 | 2 => DARK_GRAY,          // `:85`, `:89`
        _ => [255, 255, 255, 255],   // `:81`
    };
    // The sheet lookups are indexed through `.get()`: an out-of-range byte
    // maps past the array in [`preview_layers`] and draws nothing, matching
    // the C# switches' absent `default` arms (`UIWorldCreationPreview.cs:76-130`).
    let sheet = |layers: &[Option<tr_render::SheetRect>], index: usize| {
        layers.get(index).copied().flatten()
    };
    // The background: White (`:80`, `:84`, `:88`).
    push_whole(
        r,
        lookups,
        sheet(&lookups.wc_preview_bg, bg),
        pos,
        frame,
        [1.0; 4],
    );
    // The size and evil overlays (`:92-115`).
    push_whole(
        r,
        lookups,
        sheet(&lookups.wc_preview_size, size),
        pos,
        frame,
        color::tint(color),
    );
    push_whole(
        r,
        lookups,
        sheet(&lookups.wc_preview_evil, evil),
        pos,
        frame,
        color::tint(color),
    );
    // The bunny (`:116-130`), the Master one `* 1.2` (`:125`) — XNA
    // `Color * float` truncates then clamps (`color::mul`).
    let bunny_tint = if draft.difficulty == 2 {
        color::mul(color, 1.2)
    } else {
        color
    };
    push_whole(
        r,
        lookups,
        sheet(&lookups.wc_preview_bunny, bunny),
        pos,
        frame,
        color::tint(bunny_tint),
    );
    // The border at the element origin (`:131`), the element's own 84x84.
    push_whole(
        r,
        lookups,
        lookups.wc_preview_border,
        [l.preview[0], l.preview[1]],
        [l.preview[2], l.preview[3]],
        [1.0; 4],
    );
}

// --- World creation (`FinishCreatingWorld`) ------------------------------------------

/// The `(width, height)` pair per size row (`WorldSizeId`), mirroring
/// `WorldGen.SetWorldSize` (`WorldGen.cs:6518-6535`): `case 0` Small
/// 4200x1200 (`:6522-6525`), `case 1` Medium 6400x1800 (`:6526-6529`),
/// `default` Large 8400x2400 (`:6530-6533`). The legacy `menuMode == 16`
/// table's `maxTilesX/maxTilesY` (`Main.cs:5143-5161`, `:52367-52381`) carries
/// the same three pairs — the tile counts the modern Create button generates
/// with (`_optionSize` setter -> `WorldGen.SetWorldSize`, `UIWorldCreation.cs:
/// 109-119`).
pub fn size_dimensions(size: u8) -> (i32, i32) {
    match size {
        0 => (4200, 1200),
        1 => (6400, 1800),
        _ => (8400, 2400),
    }
}

/// `ReLogic.Utilities.Crc32.Calculate(string)` (`Crc32.cs`): the standard
/// reflected CRC-32 — poly `0xEDB88320`, init `0xFFFFFFFF`, final complement —
/// returning `(int)(~num)`. M5-SEED-1 moves the codec into the engine
/// (`tr_core::seeds::crc32` — the same table, the same UTF-16 low-byte walk)
/// so the worldgen, save and UI layers share one copy; the re-export keeps
/// this module's spelling (and its tests) unchanged.
#[cfg(test)]
fn crc32(text: &str) -> i32 {
    tr_core::seeds::crc32(text)
}

/// `WorldFileData.TranslateSeed` (`WorldFileData.cs:389-400`): a numeric text
/// parses i32 and takes `Math.Abs` (`"-5"` -> 5; `int.MinValue` clamps to
/// `int.MaxValue`); everything else — non-numeric, out-of-i32, or empty —
/// goes through [`crc32`]. (`int.TryParse`'s `NumberStyles.Integer` also
/// tolerates surrounding whitespace, mimicked with the trim; the CRC still
/// hashes the raw text.) The engine twin is `tr_core::seeds::translate_seed`.
fn translate_seed(seed_text: &str) -> i32 {
    tr_core::seeds::translate_seed(seed_text)
}

/// `FinishCreatingWorld`'s seed step (`UIWorldCreation.cs:981-1005`): a blank
/// seed takes `SetSeedToRandomWithCurrentEvents` (`:987-989`), a filled one
/// `SetSeed(text)` (`:993-994`) whose translation is `translate_seed`.
/// [`NewWorldDraft::finish_seed_text`] resolves the blank/special case to a
/// fresh non-negative `new UnifiedRandom().Next().ToString()` text
/// (`WorldFileData.cs:402-405`, `0..int.MaxValue`) that `SetSeed` parses back
/// through `TranslateSeed` (`:383-400`), so the stored decimal `seed_text`
/// reloads to the same seed. An empty `seed_text` goes through the same
/// `TranslateSeed` CRC (`Crc32.Calculate("") = 0`, AUDIT 4 c23524; the
/// creation path never stores an empty text since `finish_seed_text_on`
/// randomises blank/special seeds). The i32 widens zero-extended to the
/// pipeline's u64 (`as u32 as u64` — the 32-bit pattern the vanilla seed
/// carries). `_name` stays in the signature for the callers.
pub fn seed_value(_name: &str, seed_text: &str) -> u64 {
    translate_seed(seed_text) as u32 as u64
}

/// `WorldGenerationOptions.GetOptionFromSeedText`'s UI half
/// (`UIWorldCreation.cs:829-842` `OnFinishedSettingSeed` → `SelectOption` +
/// `SecretSeed.CheckInputForSecretSeed`): the draft's seed text resolves the
/// classic secret-seed flags. W4-d85 ports the `WorldGenerationOptions` UI
/// state (the Advanced tab); the option ring stays a documented deviation.
/// The *resolution* itself is pure (`tr_core::seeds`), so the created
/// world carries the flags a vanilla world would — the worldgen branches and
/// the runtime condition readers both key off them. The 38 BCrypt micro
/// seeds arrive with M5-SEED-2.
///
/// The blank case: `SetSeedToRandomWithCurrentEvents`
/// (`UIWorldCreation.cs:987-989`) picks a fresh random numeric text, so a
/// blank draft resolves to a classic world, except in the Halloween window,
/// where `finish_seed_text_on` prepends `pumpkinseason|` (A10-7b) and turns
/// the `halloweenGen` micro seed on. This function reads only the classic
/// flags; the micro half is [`seed_identity`].
pub fn seed_flags(seed_text: &str) -> tr_core::seeds::SeedFlags {
    if seed_text.is_empty() {
        return tr_core::seeds::SeedFlags::none();
    }
    tr_core::seeds::SeedFlags::from_seed_text(seed_text)
}

/// M5-SEED-2: the pure seed-text splitter — the micro seeds the
/// `|`-separated leading plaintexts unlock (`TryApplyingCopiedSeed`'s tail
/// loop, `WorldFileData.cs:295-311`) plus the base seed text itself. The
/// classic half is ALWAYS `SeedFlags::none()`: `resolve_seed_text` never
/// derives the classic options from the text (c3140 — `TryApplyingCopiedSeed`
/// fills them only from the serialized sum via `EnableSeedOptions(value4)`,
/// `WorldFileData.cs:268-269`), so callers take classic flags from the option
/// toggles/sum (`NewWorldDraft::option_flags`/`creation_seed_identity`). The
/// creation path no longer hashes the raw typed text: `create_world_in` /
/// `WorldGenJob::start` run [`NewWorldDraft::finish_seed_text`] first (the
/// 40-unit trim and the blank/special random base, K5-11/K5-12), and
/// [`seed_value`] hashes that resolved join. This helper stays for the `.wld`
/// load path, the music flags and the Advanced-tab preview, returning
/// `(SeedFlags::none(), micro)`.
pub fn seed_identity(seed_text: &str) -> (tr_core::seeds::SeedFlags, tr_core::seeds::MicroSeedFlags) {
    let (micro, classic, _) = tr_core::seeds::resolve_seed_text(seed_text);
    (classic, micro)
}

/// The gen-time starter-NPC ledger decoded into the save's `NpcRecord` shape —
/// W4-g38 C5 / a01-s64-1. The `SpawnStarterNPCs` pass (`WorldGen.cs:19847-20059`)
/// writes its spawns into `world.gen_npcs` as VANILLA netIDs
/// (`starter_npcs.rs:168`), while the save persists the town roster as
/// `WorldSide.npcs` (`SaveNPCs`, `WorldFile.cs:1729`) whose records carry the
/// port's internal kind id (`NpcKind::to_u16`, `save.rs:198`) and the NPC's
/// top-left position. The App's load path performs the same decode when it
/// materialises the ledger (`app/mod.rs:5934-5966`; the background creation
/// path mirrors it in `app/worldgen_job.rs`). Kinds the bestiary lacks are
/// skipped — the load path skips them too.
fn starter_npc_records(
    ledger: &[tr_core::worldgen::starter_npcs::StarterNpc],
) -> Vec<tr_core::save::NpcRecord> {
    ledger
        .iter()
        .filter_map(|rec| {
            let (kind, _) = crate::npc::kind_from_net_id(rec.kind as i32)?;
            let (w, h) = kind.size();
            // `NPC.getNewNPCName` (`NPC.cs:7310-7313`): a fixed key (the
            // anniversary arms) resolves through the language table; otherwise
            // the ledger's raw category draw word picks the name
            // (`LanguageManager.cs:419`), leaving "" for a kind with no
            // category (the C# `_ => ""` arm). The one starter variant profile
            // (the bunny 656) names from `BunnyNames_<rolled variant>`
            // (`Profiles.cs:219-222`); the ledger records the rolled index.
            let variant_category = if rec.kind == 656 && rec.name_variation >= 0 {
                crate::town_arrival_pets::name_category_for(rec.kind as i32, rec.name_variation)
            } else {
                None
            };
            let category: Option<&str> = variant_category
                .as_deref()
                .or_else(|| crate::npc_names::name_category(rec.kind as i32));
            let given_name = if !rec.given_name_key.is_empty() {
                crate::lang::text(rec.given_name_key)
            } else if let Some(category) = category {
                let count = crate::lang::category_size(category);
                if count == 0 {
                    String::new()
                } else {
                    // `Next(count) = floor(raw / 2147483647 * count)`, NOT
                    // `raw % count` (`UnifiedRandom.cs:134-141`, A7-18). The
                    // bunny variant profile suffers the same `Next(count)`
                    // (`Profiles.cs:221`).
                    let idx = ((rec.name_roll as f64 / 2147483647.0) * count as f64) as usize;
                    crate::lang::random_from_category(category, idx.min(count - 1))
                }
            } else {
                String::new()
            };
            Some(tr_core::save::NpcRecord {
                kind: kind.to_u16(),
                given_name,
                // `NPC.NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`): the ledger
                // carries the bottom-centre anchor; the port's `Npc.x/y` is the
                // top-left position.
                x: rec.x - w * 0.5,
                y: rec.y - h,
                // The ledger carries the C# `NPC.homeless` bit (A08-0171):
                // `SpawnStarterNPCs` and the frozen-finish / error-world
                // rewrites set it true; only the default dungeon's Old Man
                // (`DungeonUtils.cs:1677`) is housed (`false`).
                homeless: rec.homeless,
                home_x: rec.home_x,
                home_y: rec.home_y,
                // -1 is the ledger's untouched sentinel; `SaveNPCs` writes 0 (the
                // C# `townNpcVariationIndex` default).
                variation_index: rec.variation.max(0),
                // Starter records are never `homelessDespawn`.
                homeless_despawn: false,
                // A09-0156: the gen-time ledger has no assigned uids.
                uid: 0,
            })
        })
        .collect()
}

/// `FinishCreatingWorld` (`UIWorldCreation.cs:845-863`) through the port's
/// pipeline: the trimmed name, the size row's tile counts, the seed, then
/// `worldgen::generate` + `tr_core::save::save` into `worlds_dir`. The world's
/// difficulty now rides the v19 `.trwld` header (`World.game_mode`, K5-1); the
/// evil choice stays a generation-time input (the C# also stores no evil byte —
/// it is re-derived from the tiles). The file name goes through
/// `Main.GetWorldPathFromName`'s sanitizer + duplicate walk
/// (`tr_core::save::world_path_in_dir`, K5-2/D1-1). The seed text goes
/// through [`NewWorldDraft::finish_seed_text`] — the 40-unit trim plus the
/// random base for blank/special texts (K5-11/K5-12). Returns the saved
/// `.trwld` path.
pub fn create_world_in(worlds_dir: &Path, draft: &NewWorldDraft) -> anyhow::Result<PathBuf> {
    let name = draft.name.trim();
    let (width, height) = size_dimensions(draft.size);
    // W4-d85: the entered micro-seed texts join the base seed
    // (`FinishCreatingWorld`, `UIWorldCreation.cs:991-995`); the Advanced
    // tab's toggled options carry the classic flags.
    let (month, day) = tr_core::season::now_month_day();
    let halloween = tr_core::season::is_halloween_date(month, day);
    let seed_text = draft.finish_seed_text_on(name, halloween);
    let seed = seed_value(name, &seed_text);
    // c2616: `WorldGen.Reset` reads the live `WorldGenerationOptions` and
    // `SecretSeed` Enabled states (`WorldGen.cs:11141-11150`), not the
    // joined seed text: a typed `pumpkinseason|...` or a copied
    // `1.2.1.0.fortheworthy` never enables options/flags the creation flow
    // did not (`UIWorldCreation.cs:821-843`, `WorldFileData.cs:222-277`).
    let (flags, micro_flags) = draft.creation_seed_identity(halloween);
    // The chest loot stocks at GENERATION time (S1-A-4): the hook rolls
    // `AddBuriedChest`'s block at each placement site, and the records ride
    // the save's native v7 section (`SaveChests`, `WorldFile.cs:1606-1676`).
    let remix = flags.contains(tr_core::seeds::SeedFlags::REMIX);
    let mut chest_stock = crate::chest_gen::chest_stock_hook(seed, remix);
    let mut chest_prefix_sweep = crate::chest_gen::chest_prefix_sweep_hook();
    // c0429 (sync path, follow-up of F383): `WorldFile.CreateMetadata`
    // (`WorldFile.cs:600-608`) stamps `CreationTime = DateTime.Now` (`:604`),
    // the generator version and the GUID at creation start —
    // `FinishCreatingWorld` calls it at `UIWorldCreation.cs:985` BEFORE
    // `WorldGen.CreateNewWorld` (`:1004`) starts generation. Capture that
    // stamp here through the shared `stamp_created_identity` on a throwaway
    // 1x1 world (the `capture_created_identity` shape `WorldGenJob` uses);
    // the generated world receives it below. The identity stream is the fresh
    // clock-seeded `identity_rng`, never a frozen worldgen contract stream
    // (ANALYSIS "The world identity stamp").
    let mut identity = tr_core::wld::identity_rng();
    let mut created = tr_core::world::World::new(String::new(), 1, 1);
    tr_core::wld::stamp_created_identity(&mut created, &mut identity);
    let mut world = tr_core::worldgen::generate_with_chest_sweep(
        &tr_core::worldgen::GenOptions {
            name: name.to_string(),
            width,
            height,
            seed,
            // `FinishCreatingWorld` (`UIWorldCreation.cs:852+`): the `_optionEvil`
            // choice feeds `WorldGen.crimson` — 0 Random rolls from the seed.
            crimson: match draft.evil {
                1 => false,
                2 => true,
                _ => tr_core::worldgen::roll_crimson(seed, flags, micro_flags),
            },
            // `_optionDifficulty` (`UIWorldCreation.cs:129`): Main.GameMode.
            game_mode: draft.difficulty as i32,
            flags,
            micro_flags,
        },
        Some(&mut chest_stock),
        Some(&mut chest_prefix_sweep),
        Some(crate::registry::item_rare),
    );
    // `generate` seeds its noise/RNG but leaves `World::new`'s `seed: 0` —
    // the header records the draft's (`save.rs:61`'s `world.seed` write).
    world.seed = seed;
    // D1-2: keep the entered text so a `.wld` write carries it verbatim; the
    // native `.trwld` stores only the derived u64 (a blank seed falls back to
    // the numeric form).
    world.set_seed_text(if seed_text.is_empty() {
        seed.to_string()
    } else {
        seed_text.clone()
    });
    // `WorldFile.CreateMetadata` (`WorldFile.cs:600-604`): the generated
    // world takes the creation-start identity captured before the pipeline
    // ran (c0429 sync path) — CreationTime (Local-kind `DateTime.Now`,
    // `clock::local_now_binary`), the generator
    // version literal and the GUID. The WorldId rides the pipeline's Reset
    // `genRand.Next(int.MaxValue)` draw (`WorldGen.cs:11364`, c3751/c3754).
    world.creation_time = created.creation_time;
    world.generator_version = created.generator_version;
    world.unique_id = created.unique_id;
    // `WorldFile.SaveNewWorld` → `SaveWorld(resetTime: true)`
    // (`WorldFile.cs:851-855`): the new-world save applies
    // `ResetTempsToDayTime` (`:1006-1038`) before the write.
    world.reset_temps_to_day_time();
    // `WorldFile.SaveWorldFlags` (`WorldFile.cs:1268`) writes
    // `DateTime.UtcNow.ToBinary()` on EVERY save — not the loaded value — so a
    // freshly created world must stamp `LastPlayed` before the write
    // (a11-save-01-8; the listing's mtime fallback then never fires).
    world.last_played = tr_core::clock::utc_now_binary();
    // K5-2/D1-1: `Main.GetWorldPathFromName` sanitises the stem and appends
    // `2..n` so two same-named worlds never overwrite each other.
    let path = tr_core::save::world_path_in_dir(worlds_dir, name);
    // a01-s64-1: the save-side town roster is decoded from the single gen-time
    // starter ledger (`world.gen_npcs`, vanilla netIDs) right here at the save
    // boundary — `app/mod.rs` and `app/worldgen_job.rs` do the same decode. A
    // freshly created world then persists its starter NPC and the load restores
    // it from the file's roster instead of re-running the ledger path.
    let starter_npcs = starter_npc_records(&world.gen_npcs);
    // `SaveChests`'s v7 section carries the gen-time loot (S1-A-4) — a load
    // reads it as the store, nothing re-rolls.
    let side = tr_core::save::WorldSide {
        chests: world.chests.clone(),
        // W4-g38 C5: the gen-time starter town NPCs ride the save's native
        // section (the SpawnStarterNPCs pass).
        npcs: starter_npcs,
        // `WorldGen.SavedOreTiers` (`WorldGen.cs:3283-3297`): the generation
        // rolls (`:11266-11297`) ride the save's flags block
        // (`WorldFile.cs:1315-1317` + `:1388-1391`) - the default `WorldSide`
        // dropped them (worldgen_job_281). Same layout as `saveglue.rs`.
        ore_tiers: Some([
            world.ore_tiers.copper,
            world.ore_tiers.iron,
            world.ore_tiers.silver,
            world.ore_tiers.gold,
            world.ore_tiers.cobalt,
            world.ore_tiers.mythril,
            world.ore_tiers.adamantite,
        ]),
        ..Default::default()
    };
    tr_core::save::save(&path, &world, &side)?;
    Ok(path)
}

/// [`create_world_in`] into `tr_core::save::default_world_dir` — the App's
/// Create tail. The dir resolves through the `USERPROFILE` stand-in for
/// `Main.WorldPath` (`save.rs:20-29`).
pub fn create_world(draft: &NewWorldDraft) -> anyhow::Result<PathBuf> {
    let dir = tr_core::save::default_world_dir()
        .context("cannot resolve Documents/My Games/Terrustaria/Worlds")?;
    create_world_in(&dir, draft)
}

// --- Draw ----------------------------------------------------------------------------

/// One atlas sprite stretched over `pos`/`size` from the whole `sheet`. `None`
/// draws nothing (`Lookups::default()` stays blank, Review Focus 7) — the
/// Option-guarded adapter over `ui::push_whole`, which carries the shared UV
/// maths.
fn push_whole(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<tr_render::SheetRect>,
    pos: [f32; 2],
    size: [f32; 2],
    tint: [f32; 4],
) {
    if let Some(sheet) = sheet {
        super::push_whole(r, lookups, &sheet, [pos[0], pos[1], size[0], size[1]], tint);
    }
}

/// The Mouse-font width of `text` at scale 1 — the `UIText` metric the plate
/// value offsets read (`UICharacterNameButton.cs:98`).
fn mouse_text_width(r: &SpriteRenderer, lookups: &assets::Lookups, text: &str) -> f32 {
    hud_text_width(r, lookups, text, 1.0)
}

// The 0.7-large fat panel style of Back/Create (`MakeBackAndCreatebuttons`,
// `:637-662`) is `ui::cards::fat_button_style` — the `UICharacterSelect`
// twin's shared copy.

/// The Back/Create labels (`:637` / `:650`): `Language.GetText("UI.Back")` /
/// `Language.GetText("UI.Create")` on the `UITextPanel<LocalizedText>` ctors
/// (`MakeBackAndCreatebuttons`).
fn back_label() -> String { crate::lang::text("UI.Back") }
fn create_label() -> String { crate::lang::text("UI.Create") }

/// The plate strings (`UICharacterNameButton`'s ctor args, `:236` and `:264`).
fn name_title() -> String { crate::lang::text("UI.WorldCreationName") }
fn seed_title() -> String { crate::lang::text("UI.WorldCreationSeed") }
fn name_empty() -> String { crate::lang::text("UI.WorldCreationNameEmpty") }
fn seed_empty() -> String { crate::lang::text("UI.WorldCreationSeedEmpty") }

/// `WorldFileData.MAX_USER_SEED_TEXT_LENGTH` (`WorldFileData.cs:18`) -
/// the seed plate's trim padding (`FillSeedContent`, `UIWorldCreation.cs:746`).
pub const MAX_USER_SEED_TEXT_LENGTH: usize = 40;

/// `Utils.TrimUserString(s, length)` (`Utils.cs:3002-3013`): keep the first
/// `length` UTF-16 code units, backing off one when that would split a
/// surrogate pair. K5-11: `OnFinishedSettingSeed` applies this to the typed
/// seed (`UIWorldCreation.cs:832`).
pub(crate) fn truncate_user_string(s: &str, length: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= length {
        return s.to_string();
    }
    let mut len = length;
    if len > 0 && (0xD800..=0xDBFF).contains(&units[len - 1]) {
        len -= 1;
    }
    String::from_utf16_lossy(&units[..len])
}

/// `SetSeedToRandom`'s `new UnifiedRandom().Next().ToString()`
/// (`WorldFileData.cs:402-405`): one fresh draw from the clock-seeded
/// `UnifiedRandom` (`wld::identity_rng`, the `new UnifiedRandom()` ctor
/// stand-in), formatted as the non-negative decimal text the C# stores
/// (`0..int.MaxValue`, `TranslateSeed`). K5-12: a classic special-seed text
/// (`fortheworthy`, …) generates from this random base, not from the typed text.
fn random_base_seed_text(rng: &mut UnifiedRandom) -> String {
    rng.next().to_string()
}

/// `SetSeedToRandomWithCurrentEvents`'s Halloween prefix
/// (`WorldFileData.cs:407-415`, A10-7b): inside the window `SecretSeed.Enable`
/// turns `halloweenGen` on (`:412`) and the seed text becomes
/// `pumpkinseason|<random>` (`:413`), the plaintext the `.wld` stores and
/// `ParseSecretSeedCodes` splits on load. Outside the window the plain random
/// base is returned.
fn halloween_random_base(rng: &mut UnifiedRandom, halloween: bool) -> String {
    if halloween {
        format!("pumpkinseason|{}", random_base_seed_text(rng))
    } else {
        random_base_seed_text(rng)
    }
}

/// `Utils.TrimLastCharacter` (`Utils.cs:3015-3018`) → `TrimUserString(s,
/// s.Length - 1)` (`:3002-3013`): drop the last UTF-16 code unit, and one
/// more when the new tail is a high surrogate (the C# never splits a pair).
/// Deviation (AUDIT 4 c23518): C#'s `TrimLastCharacter("")` passes -1 and
/// throws `ArgumentOutOfRangeException` on `Substring(0, -1)`; the Rust guard
/// saturates the length and returns `""` (deliberate robustness, unreachable
/// for a real plate — see docs/ANALYSIS.md).
fn trim_last_character(s: &str) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut len = units.len().saturating_sub(1);
    if len > 0 && (0xD800..=0xDBFF).contains(&units[len - 1]) {
        len -= 1;
    }
    String::from_utf16_lossy(&units[..len])
}

/// `UICharacterNameButton.TrimDisplayIfOverElementDimensions(padding)`
/// (`UICharacterNameButton.cs:106-131`): while the value text's right edge
/// passes the plate's right edge minus `padding`, drop one character
/// (`Utils.TrimLastCharacter`); if anything was dropped, drop ONE MORE and
/// append "…" (`:127-130`). The C# compares int-truncated rectangle edges;
/// the value's left is the title's own width + `DistanceFromTitleToOption`
/// (`SetContents` `:98` — the title's `Left 10` is not re-added) and its width
/// the Mouse-font measure at scale 1. `measure` is the caller's font-width fn
/// (the draw's `hud_text_width`, the tests' oracle).
pub(crate) fn trim_plate_display(
    value: &str,
    plate: [f32; 4],
    title_w: f32,
    distance: f32,
    padding: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    // The C# compares int-truncated rectangle edges (`:109-115`):
    // `right = (int)text.X + (int)text.Width`, the plate's right likewise.
    // K5-3: `SetContents` sets the value's Left to `titleWidth + distance`
    // (`:98`) — no extra `+10` for the title's own `Left`.
    let text_left = (plate[0] + title_w + distance) as i32;
    let limit = (plate[0] as i32 + plate[2] as i32) - padding as i32;
    let mut text = value.to_string();
    let mut trimmed = false;
    while text_left + measure(&text) as i32 > limit {
        text = trim_last_character(&text);
        trimmed = true;
        if text.is_empty() {
            break; // the C# loop would spin on "" — unreachable for a real plate
        }
    }
    if trimmed {
        text = trim_last_character(&text);
        text.push('…');
    }
    text
}

/// `UICharacterNameButton.DrawSelf` (`UICharacterNameButton.cs:63-83`) plus
/// the title/value text (`:44-59`, `SetContents` `:85-99`): the spliced
/// `CategoryPanel` at `White * 0.5`, the hovered `CategoryPanelBorder` white,
/// the title at `Left 10` and the value at `titleWidth +
/// DistanceFromTitleToOption` (`:98`; 20 default `:32`, 29 for the seed,
/// `:270`). The value's `Left` is the title's inner width plus the distance —
/// the title element's own `Left 10` is not part of it (K5-3). An empty value
/// shows the empty text in Gray (`:88-91`), and that placeholder is trimmed
/// like a typed value (`SetContents("")` runs before the trim,
/// `UIWorldCreation.cs:733-747`). Both `UIText`s are `VAlign 0.5`
/// with the 16 px line box and `DrawSelf`'s `-2*scale` shift, so their glyph
/// tops sit at `rect.y + (40-16)/2 - 2 = rect.y + 10` (`UIText.cs:130-139`,
/// `:186`). The displayed value trims to fit through
/// [`trim_plate_display`] — `TrimDisplayIfOverElementDimensions(27)` for
/// the name (`UIWorldCreation.cs:737`), `(40)` for the seed (`:746`);
/// `padding` is the caller's per-plate constant.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_plate(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    title: &str,
    value: &str,
    empty_text: &str,
    distance: f32,
    padding: f32,
    mouse: Vec2,
) {
    let hovered = in_rect(mouse, rect);
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(color::mul([255, 255, 255, 255], 0.5)), // `Color.White * 0.5f` (`UICharacterNameButton.cs:82`) = (127,127,127,127)
    );
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            [1.0; 4], // `Color.White` (`:81`)
        );
    }
    let title_w = mouse_text_width(r, lookups, title);
    // The title `UIText`: `HAlign 0, VAlign 0.5, Left 10` (`:44-49`).
    border_string(r, lookups, rect[0] + 10.0, rect[1] + 10.0, [1.0; 4], title);
    let (display, tint) = if value.is_empty() {
        (empty_text, color::tint([128, 128, 128, 255])) // `Color.Gray` (`:90`)
    } else {
        (value, [1.0; 4]) // `Color.White` (`:95`)
    };
    // `UpdateInputFields`/`FillSeedContent` run the trim after `SetContents`
    // (`UIWorldCreation.cs:735-747`). `SetContents("")` swaps in the
    // empty-content placeholder first (`UICharacterNameButton.cs:85-99`), so
    // the trim operates on the placeholder too, not just a typed value.
    let text = trim_plate_display(display, rect, title_w, distance, padding, |s| {
        mouse_text_width(r, lookups, s)
    });
    border_string(
        r,
        lookups,
        rect[0] + title_w + distance,
        rect[1] + 10.0,
        tint,
        &text,
    );
}

/// One `GroupOptionButton` (`GroupOptionButton.cs:210-260`): the
/// `PanelGrayscale` fill, the selected `CategoryPanelHighlight` rim inset by
/// `InnerHighlightRim = 7` (`:32`), the hovered `CategoryPanelBorder` white,
/// then the 32x32 icon at `+1, +1` (`:249`) — tinted White while
/// hovered/selected, the rim formula otherwise (`:244-248`). `title` draws at
/// the row tint, centred 8px right of the button's centre: the rows build the
/// title UIText with `titleAlignmentX = 1f, titleWidthReduction = 16f`
/// (`UIWorldCreation.cs:388, 437, 482`) — `Width (-16, 1)`, `HAlign 1`.
///
/// The selected rim and the hovered border are two separate C# passes
/// (`GroupOptionButton.cs:234-241`): the `CategoryPanelHighlight` rim keeps
/// `Lerp(color, White, 0.7) * 0.7` whatever `_hovered` says, and the
/// `CategoryPanelBorder` after it is the plain `_borderColor` = White (`:120`).
///
/// `title_scale` is the `UIText` text size the ctor got (`:136`): 1 for every
/// row except the Journey (Creative) difficulty button, which
/// `AddWorldDifficultyOptions` builds at 0.75 under Russian/Japanese
/// (`UIWorldCreation.cs:437-441`). It scales the measure, the 16 px line box
/// and `DrawSelf`'s `-2*scale` lift.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_option_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    title: &str,
    title_color: [u8; 4],
    title_scale: f32,
    icon: Option<tr_render::SheetRect>,
    selected: bool,
    hovered: bool,
) {
    let (fill, rim_color) = option_button_colors(selected, false, OPTION_BUTTON_COLOR);
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(fill),
    );
    if selected {
        let rim = 7.0; // `InnerHighlightRim` (`GroupOptionButton.cs:32`)
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_highlight,
            [
                rect[0] + rim,
                rect[1] + rim,
                rect[2] - rim * 2.0,
                rect[3] - rim * 2.0,
            ],
            10.0,
            10.0,
            10.0,
            10.0,
            color::tint(rim_color),
        );
    }
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            color::tint([255, 255, 255, 255]), // `_borderColor` = White (`:120`)
        );
    }
    // The icon at `+1, +1` (`:249`), 32x32 as decoded (`UIWorldCreation.cs:
    // 384, 433, 478`). The tint: White while hovered/selected (`:245`), the
    // rim formula otherwise (`:247`).
    let icon_tint = if hovered || selected {
        [255, 255, 255, 255]
    } else {
        option_button_colors(false, false, OPTION_BUTTON_COLOR).1
    };
    push_whole(
        r,
        lookups,
        icon,
        [rect[0] + 1.0, rect[1] + 1.0],
        [32.0, 32.0],
        color::tint(icon_tint),
    );
    // The title `UIText` (`:136-144`): `title_scale`, V-centred, with `UIText`'s
    // 4x1.5 black shadow pass before the colour (`UIText.cs:156-159`,
    // `ChatManager.DrawColorCodedStringShadow` spread 1.5). The rows build it
    // `titleAlignmentX = 1f, titleWidthReduction = 16f` (`UIWorldCreation.cs:
    // 388, 437, 482`) — `Width (-16, 1)`, `HAlign 1` — so the box ends 16px
    // short of the button's right edge and `UIText` centres the text on it
    // (`TextOriginX = 0.5`): the centre sits 8px right of the button's.
    // The `16*scale` line box V-centred in 34 px, then `DrawSelf`'s
    // `position.Y -= 2*scale` (`UIText.cs:130-139`, `:186`) puts the glyph
    // top at `rect.y + (34-16*scale)/2 - 2*scale` (`+7` at scale 1, K5-3).
    let w = hud_text_width(r, lookups, title, title_scale);
    let box_w = (rect[2] - 16.0).max(w);
    // The run draws at the row's `title_scale` (see above); `box_w` is the
    // `max(Width(-16,1), MinWidth)` element the HAlign 1 pins to the right.
    draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        rect[0] + rect[2] - (box_w + w) * 0.5,
        rect[1] + (rect[3] - 16.0 * title_scale) * 0.5 - 2.0 * title_scale,
        title_scale,
        &BORDER_STRING_SHADOW,
        color::tint(title_color),
        title,
    );
}

/// The 40x40 `GroupOptionButton<bool>` icon pair (`:223-234`, `:250-263`):
/// the same `GroupOptionButton` chrome with `ShowHighlightWhenSelected =
/// false` (no rim even selected, `:229`/`:256`) and the icon drawn at the
/// texture's natural size (`GroupOptionButton.cs:249` draws with
/// `_iconScale = 1` and no source frame; the retail
/// `IconRandomName`/`IconRandomSeed` sheets are 38x38). Both construct
/// `option: true` (`:223`, `:250`) and are never re-optioned, so `IsSelected`
/// always holds (`GroupOptionButton.cs:68`) and the icon keeps `IconColor` =
/// White in every state.
pub(crate) fn draw_icon_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    icon: Option<tr_render::SheetRect>,
    hovered: bool,
) {
    // The fill only ever reads `_color` (`:233` — the same
    // `Colors.InventoryDefaultColor` as the option rows).
    let (fill, _) = option_button_colors(false, false, OPTION_BUTTON_COLOR);
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(fill),
    );
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            [1.0; 4], // `_borderColor` = White (`GroupOptionButton.cs:120`)
        );
    }
    // The icon keeps `IconColor` = White in every state: constructed
    // `option: true` (`UIWorldCreation.cs:223, 250`) and never re-optioned,
    // `IsSelected` always holds (`GroupOptionButton.cs:68`), so the
    // `!hovered && !isSelected` recolour (`:245-247`) never fires;
    // `ShowHighlightWhenSelected = false` mutes only the rim.
    let icon_tint = [255, 255, 255, 255];
    // `GroupOptionButton.cs:249`: scale 1, no source frame, so the sprite
    // draws at its own size (the 38x38 retail sheets, not the 40x40 element).
    let icon_size = icon
        .map(|sheet| [sheet.width as f32, sheet.height as f32])
        .unwrap_or([38.0, 38.0]);
    push_whole(
        r,
        lookups,
        icon,
        [rect[0] + 1.0, rect[1] + 1.0],
        icon_size,
        color::tint(icon_tint),
    );
}

/// The hovered element's description (`ShowOptionDescription`/`ClearOption-
/// Description`, `UIWorldCreation.cs:601-633`): the option's own
/// `WorldDescription*` string, or the default when nothing hovers.
fn hover_description(l: &Layout, mouse: Vec2) -> String {
    const SIZE_DESCRIPTIONS: [&str; 3] = [
        // `UI.WorldDescriptionSizeSmall/Medium/Large`
        "UI.WorldDescriptionSizeSmall",
        "UI.WorldDescriptionSizeMedium",
        "UI.WorldDescriptionSizeLarge",
    ];
    const DIFFICULTY_DESCRIPTIONS: [&str; 4] = [
        // `UI.WorldDescriptionCreative/Normal/Expert/Master`
        "UI.WorldDescriptionCreative",
        "UI.WorldDescriptionNormal",
        "UI.WorldDescriptionExpert",
        "UI.WorldDescriptionMaster",
    ];
    const EVIL_DESCRIPTIONS: [&str; 3] = [
        // `UI.WorldDescriptionEvilRandom/Corrupt/Crimson`
        "UI.WorldDescriptionEvilRandom",
        "UI.WorldDescriptionEvilCorrupt",
        "UI.WorldDescriptionEvilCrimson",
    ];
    for (k, text) in SIZE_DESCRIPTIONS.into_iter().enumerate() {
        if in_rect(mouse, l.size_buttons[k]) {
            return crate::lang::text(text);
        }
    }
    for (k, text) in DIFFICULTY_DESCRIPTIONS.into_iter().enumerate() {
        if in_rect(mouse, l.difficulty_buttons[k]) {
            return crate::lang::text(text);
        }
    }
    for (k, text) in EVIL_DESCRIPTIONS.into_iter().enumerate() {
        if in_rect(mouse, l.evil_buttons[k]) {
            return crate::lang::text(text);
        }
    }
    // The plates and icons (`:616-623`'s `UICharacterNameButton`/
    // `GroupOptionButton<bool>` arms).
    if in_rect(mouse, l.name_button) {
        return crate::lang::text("UI.WorldDescriptionName");
    }
    if in_rect(mouse, l.seed_plate) {
        return crate::lang::text("UI.WorldDescriptionSeed");
    }
    if in_rect(mouse, l.random_name_icon) {
        return crate::lang::text("UI.WorldCreationRandomizeNameDescription");
    }
    if in_rect(mouse, l.seed_button) {
        // UI.WorldCreationSeedMenuDescription — the Advanced tab's entry
        // point (the tab is ported by W4-d85).
        return crate::lang::text("UI.WorldCreationSeedMenuDescription");
    }
    crate::lang::text("UI.WorldDescriptionDefault") // UI.WorldDescriptionDefault
}

/// `UIText`'s description box (`AddDescriptionPanel`, `UIWorldCreation.cs:
/// 328-356`): scale 0.82 (`:343`), `PaddingLeft/Right 5` and the
/// `Top 5 + PaddingTop 6` text origin (`:347-355`). The C# `UIText` leaves
/// `IsWrapped = false` (`UIText.cs:82-90`), so the draw is one unwrapped line
/// (`UIText.cs:178`), centred over the 470 px inner width (`:154`) and shrunk
/// by `DynamicallyScaleDownToWidth` when the localized row is wider
/// (`UIText.cs:143-153`) — no clamp, no scissor, no wrap (see
/// [`description_render_scale`]).
pub const DESCRIPTION_TEXT_SCALE: f32 = 0.82;

/// `UIText.DrawSelf`'s `DynamicallyScaleDownToWidth` shrink (`UIText.cs:
/// 143-153`): the description keeps 0.82 unless its measured width `w`
/// (already at 0.82) exceeds the inner box, then it shrinks by
/// `inner_w / w` — `textSize *= num` (`:152`) — so the drawn run lands exactly
/// on the `480 - PaddingLeft 5 - PaddingRight 5 = 470` px box
/// (`UIWorldCreation.cs:351-353`).
pub(crate) fn description_render_scale(inner_w: f32, w: f32) -> f32 {
    if w > inner_w && w > 0.0 {
        DESCRIPTION_TEXT_SCALE * inner_w / w
    } else {
        DESCRIPTION_TEXT_SCALE
    }
}

/// The whole screen in the source's z-order (`UIElement.Draw` draws self, then
/// the children in append order): the panel, the info subtree (the two icon
/// buttons, the two plates, the preview, the four separators, the three option
/// rows, the description), then Back/Create — root-level siblings appended
/// right after the panel (`:186`) whose subtree still draws first; the pair
/// overlaps nothing, so the port draws it last like Task 7 does.
/// The Back/Create style with its first-hover-out latch: the ctor's
/// `TEXT_PANEL_BG * 0.7` until the panel has been hovered once, then
/// `FadedMouseOut`'s `new Color(63, 82, 151) * 0.8f` restore
/// (`UIWorldCreation.cs:683-687`). The `char_creation` pair is the same helper.
fn fat_style_for_hover_latch(
    ever_hovered: &mut bool,
    hovered: bool,
) -> uistate::TextPanelStyle {
    if hovered {
        *ever_hovered = true;
    }
    if *ever_hovered {
        fat_button_style_after_hover_out()
    } else {
        fat_button_style()
    }
}

pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    draft: &mut NewWorldDraft,
    screen: Vec2,
    mouse: Vec2,
) {
    let l = layout(screen, 0.0);

    // The panel: bg `(33, 43, 79) * 0.8` (`:182`), border the `UIPanel`
    // default black (`UIPanel.cs:18`).
    let panel_bg = color::mul([33, 43, 79, 255], 0.8);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(panel_bg));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        l.panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );

    // The info subtree, in `MakeInfoMenu`'s append order (`:223-356`).
    draw_icon_button(r, lookups, l.random_name_icon, lookups.wc_icons[0], in_rect(mouse, l.random_name_icon));
    draw_plate(
        r,
        lookups,
        l.name_button,
        &name_title(),
        &draft.name,
        &name_empty(),
        20.0, // `DistanceFromTitleToOption` default (`UICharacterNameButton.cs:32`)
        MAX_NAME_LENGTH as f32, // `TrimDisplayIfOverElementDimensions(27)` (`:737`)
        mouse,
    );
    draw_icon_button(r, lookups, l.seed_button, lookups.wc_icons[1], in_rect(mouse, l.seed_button));
    // K5-11: the plate shows `_optionSeed` after `OnFinishedSettingSeed`'s
    // `Utils.TrimUserString(..., 40)` (`UIWorldCreation.cs:828`); the draft
    // stores the raw keyboard text, so trim at the draw like the source's
    // state write would.
    let seed_display = truncate_user_string(&draft.seed, MAX_USER_SEED_TEXT_LENGTH);
    draw_plate(
        r,
        lookups,
        l.seed_plate,
        &seed_title(),
        &seed_display,
        &seed_empty(),
        29.0, // `DistanceFromTitleToOption = 29f` (`UIWorldCreation.cs:270`)
        MAX_USER_SEED_TEXT_LENGTH as f32, // `FillSeedContent`'s trim (`:746`)
        mouse,
    );
    draw_preview(r, lookups, &l, draft);

    // The separators (`:303-311`): `Color.Lerp(White, (63,65,151), 0.85) * 0.9`
    // — the shared `CREATION_SEPARATOR_COLOR`.
    for sep in l.separators {
        panel::draw_horizontal_separator(
            r,
            lookups,
            sep[0],
            sep[1],
            sep[2],
            color::tint(uistate::CREATION_SEPARATOR_COLOR),
        );
    }

    // The option rows (`:358-495`), each button against the live draft.
    for (k, tint) in SIZE_ROWS.iter().enumerate() {
        let rect = l.size_buttons[k];
        draw_option_button(
            r,
            lookups,
            rect,
            &size_row_label(k),
            *tint,
            1.0, // `GroupOptionButton` ctor `textSize = 1f` (`:390`)
            lookups.wc_size_icons[k],
            draft.size == SIZE_ROW_IDS[k],
            in_rect(mouse, rect),
        );
    }
    for (k, tint) in DIFFICULTY_ROWS.iter().enumerate() {
        let rect = l.difficulty_buttons[k];
        draw_option_button(
            r,
            lookups,
            rect,
            &difficulty_row_label(k),
            *tint,
            // `textSize` (`:437-441`): the Journey row is 0.75 under RU/JA.
            if k == 0 { journey_title_scale() } else { 1.0 },
            lookups.wc_difficulty_icons[k],
            draft.difficulty == DIFFICULTY_ROW_IDS[k],
            in_rect(mouse, rect),
        );
    }
    for (k, tint) in EVIL_ROWS.iter().enumerate() {
        let rect = l.evil_buttons[k];
        draw_option_button(
            r,
            lookups,
            rect,
            &evil_row_label(k),
            *tint,
            1.0, // `GroupOptionButton` ctor `textSize = 1f` (`:482`)
            lookups.wc_evil_icons[k],
            draft.evil == EVIL_ROW_IDS[k],
            in_rect(mouse, rect),
        );
    }

    // The description panel (`AddDescriptionPanel`, `:328-356`): the
    // `CategoryPanelHighlight` sliced panel at `LightGray * 0.7` with the
    // hovered description at 0.82 (`:343`), the `PaddingLeft/Right 5` inner box
    // and `Top 5 + PaddingTop 6` (`:347-355`). The description is a plain
    // `UIText`: `IsWrapped = false` (`UIText.cs:86`), so vanilla lays out ONE
    // run (`:178`), centres it via `TextOriginX = 0.5` (`:154`) and, because
    // `DynamicallyScaleDownToWidth = true` (`:355`), shrinks it by
    // `inner.Width / measured.X` when the run is wider than the box
    // (`UIText.cs:143-153`) — no wrap, no clamp, no scissor. The glyphs get the
    // `UIText` 4x1.5 black shadow pass before the white colour (`:156-159`).
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_highlight,
        l.description,
        10.0,
        10.0,
        10.0,
        10.0, // `SetSliceDepths(10)` (`:340`)
        color::tint(color::mul([211, 211, 211, 255], 0.7)), // `Color.LightGray * 0.7f` (`:341`)
    );
    let desc = hover_description(&l, mouse);
    // `UIText` centres over the `480 - PaddingLeft 5 - PaddingRight 5 = 470`
    // inner box (`:351-353`, `:154`); the `Top 5 + PaddingTop 6` origin
    // (`:349`) then `DrawSelf`'s `position.Y -= 2*scale` (`UIText.cs:130-139`)
    // — K5-4r's 2*0.82 px lift (that `scale` is `_textScale`, not the shrunk
    // draw scale).
    let inner_left = l.description[0] + 5.0;
    let inner_w = l.description[2] - 10.0;
    let w = hud_text_width(r, lookups, &desc, DESCRIPTION_TEXT_SCALE);
    // `DynamicallyScaleDownToWidth` (`:355`): `scale *= inner.Width /
    // textSize.X` when the run overflows (`UIText.cs:143-153`).
    let scale = description_render_scale(inner_w, w);
    let w = hud_text_width(r, lookups, &desc, scale);
    draw_border_string(
        r,
        lookups,
        BorderFont::Ui,
        inner_left + (inner_w - w) * 0.5,
        l.description[1] + 11.0 - 2.0 * DESCRIPTION_TEXT_SCALE,
        scale,
        &BORDER_STRING_SHADOW,
        [1.0; 4],
        &desc,
    );

    // Back / Create (`:635-663`): the hover pair swaps inside
    // `uistate::draw_text_panel` (`FadedMouseOver`, `:676-687`). The panels are
    // `large: true` at 0.7 (`:637`/`:650`), so `UITextPanel.SetText` measures
    // `FontAssets.DeathText` (`UITextPanel.cs:126-134`) — using the Mouse-font
    // width here shifted each centred label right (bug 14). The world-select
    // twin already passes `large_text_width`.
    // `FadedMouseOut` replaces the ctor's `*0.7` with `*0.8` after the first
    // hover-out (`:683-687`), so the idle panel brightens once the pointer has
    // left it; the hover pair still swaps inside `draw_text_panel`.
    let back_hovered = in_rect(mouse, l.back);
    let back = back_label();
    let back_style = fat_style_for_hover_latch(&mut draft.back_hovered_ever, back_hovered);
    uistate::draw_text_panel(
        r,
        lookups,
        l.back,
        &back_style,
        &back,
        large_text_width(r, lookups, &back),
        back_hovered,
    );
    let create_hovered = in_rect(mouse, l.create);
    let create = create_label();
    let create_style =
        fat_style_for_hover_latch(&mut draft.create_hovered_ever, create_hovered);
    uistate::draw_text_panel(
        r,
        lookups,
        l.create,
        &create_style,
        &create,
        large_text_width(r, lookups, &create),
        create_hovered,
    );
}

// --- Tests ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use super::uistate;

    // Expected values hand-derived from the C# (`UIWorldCreation.cs:163-663`,
    // `UIWorldCreationPreview.cs:44-132`, `GroupOptionButton.cs:118-260`,
    // `UICharacterNameButton.cs:34-99`) — never from this code.

    /// `TrimDisplayIfOverElementDimensions` (`UICharacterNameButton.cs:
    /// 106-131`): a fitting value passes through untouched; an overflowing
    /// one drops characters until it fits, then ONE MORE plus "…"
    /// (`:127-130`). The oracle measures 8 px per char (the bitmap
    /// fallback): plate [0,0,200,40], title 40, distance 20 → text left
    /// 60, limit 200-27 = 173 → 14 chars (112) fit at 172; 15 chars
    /// (120) overflow at 180.
    #[test]
    fn the_plate_trim_drops_to_fit_then_one_more_plus_ellipsis() {
        let plate = [0.0, 0.0, 200.0, 40.0];
        let measure = |s: &str| s.chars().count() as f32 * 8.0;
        // 14 chars fit — untouched.
        assert_eq!(
            trim_plate_display("abcdefghijklmn", plate, 40.0, 20.0, 27.0, measure),
            "abcdefghijklmn"
        );
        // 20 chars overflow: the loop drops to 14, then one more + "…".
        assert_eq!(
            trim_plate_display("abcdefghijklmnopqrst", plate, 40.0, 20.0, 27.0, measure),
            "abcdefghijklm…"
        );
        // The seed plate's padding is 40 (`FillSeedContent`): limit 160,
        // 12 chars (96) fit at 156, 13 overflow → drop to 12, one more + "…".
        assert_eq!(
            trim_plate_display("abcdefghijklmnopqrst", plate, 40.0, 20.0, 40.0, measure),
            "abcdefghijk…"
        );
        // An empty value never reaches the trim (the draw's empty arm).
        assert_eq!(trim_plate_display("", plate, 40.0, 20.0, 27.0, measure), "");
    }

    /// `Utils.TrimLastCharacter` (`Utils.cs:3015-3018`) never splits a
    /// surrogate pair (`TrimUserString`'s high-surrogate guard, `:3008-3011`).
    /// The empty-string case is the deliberate Rust robustness guard (C#
    /// `TrimUserString("", -1)` throws on `Substring(0, -1)`; AUDIT 4 c23518).
    #[test]
    fn the_trim_keeps_surrogate_pairs_whole() {
        assert_eq!(trim_last_character("abc"), "ab");
        assert_eq!(trim_last_character("a"), "");
        assert_eq!(trim_last_character(""), ""); // non-C# guard: C# throws
        // "a😀" = [a, D83D, DE00]: dropping the low surrogate leaves a high
        // surrogate tail, so the pair drops together.
        assert_eq!(trim_last_character("a\u{1F600}"), "a");
        assert_eq!(trim_last_character("\u{1F600}\u{1F600}"), "\u{1F600}");
    }

    /// W4-d85 — the option cascades (`AWorldGenerationOption.Enabled`'s
    /// setter + the Normal/Everything subscribers): enabling any option
    /// clears Normal; clearing the last option re-enables Normal;
    /// Everything carries its seven dependencies both ways.
    #[test]
    fn w4_d85_the_option_cascades_match_the_subscribers() {
        use tr_core::seeds::SeedOptionId as O;
        let mut d = NewWorldDraft::new(0, 0);
        let idx = |id: O| NewWorldDraft::option_index(id);
        // The default: Normal on, everything else off.
        assert!(d.options_enabled[idx(O::Normal)]);
        // Enable Drunk → Normal clears (`WorldSeedOption_Normal.cs:18-21`).
        d.toggle_seed_option(O::Drunk);
        assert!(d.options_enabled[idx(O::Drunk)]);
        assert!(!d.options_enabled[idx(O::Normal)]);
        // Disable Drunk → Normal returns (every other option off).
        d.toggle_seed_option(O::Drunk);
        assert!(d.options_enabled[idx(O::Normal)]);
        // Everything enables its seven dependencies
        // (`WorldSeedOption_Everything.cs:52-61`).
        d.toggle_seed_option(O::Everything);
        for dep in [O::Remix, O::Drunk, O::NotTheBees, O::NoTraps, O::DontStarve, O::Anniversary, O::ForTheWorthy] {
            assert!(d.options_enabled[idx(dep)], "{dep:?} rides Everything");
        }
        assert!(!d.options_enabled[idx(O::Skyblock)], "skyblock is NOT a dependency");
        // Disabling one dependency clears Everything
        // (`UpdateDependentState`, `:44-50`).
        d.toggle_seed_option(O::Drunk);
        assert!(!d.options_enabled[idx(O::Everything)]);
        // Re-enabling it restores Everything (all seven on again).
        d.toggle_seed_option(O::Drunk);
        assert!(d.options_enabled[idx(O::Everything)]);
        // Disabling Everything clears all seven (`OnEnabledStateChanged`).
        d.toggle_seed_option(O::Everything);
        for dep in [O::Remix, O::Drunk, O::NotTheBees, O::NoTraps, O::DontStarve, O::Anniversary, O::ForTheWorthy] {
            assert!(!d.options_enabled[idx(dep)]);
        }
        assert!(d.options_enabled[idx(O::Normal)], "Normal returns");
        // Enabling Normal clears every other option
        // (`WorldSeedOption_Normal.cs:23-36`).
        d.toggle_seed_option(O::Skyblock);
        d.set_option_enabled(idx(O::Normal), true);
        assert!(!d.options_enabled[idx(O::Skyblock)]);
    }

    /// W4-d85 — `ToggleSeedOption` clears a special seed text first
    /// (`UIWorldCreation.cs:750-759`); `EnableSecretSeedOptions` parks and
    /// restores the entered texts (`:763-784`).
    #[test]
    fn w4_d85_the_seed_text_and_park_rules() {
        use tr_core::seeds::SeedOptionId as O;
        let mut d = NewWorldDraft::new(0, 0);
        d.seed = "fortheworthy".into();
        d.is_special_seed_text = true;
        d.toggle_seed_option(O::Drunk);
        assert!(d.seed.is_empty(), "the special text cleared");
        assert!(!d.is_special_seed_text);
        // The park round-trip.
        d.secret_texts = vec!["pumpkinseason".into(), "arachnophobia".into()];
        d.enable_secret_seed_options(false);
        assert!(d.secret_texts.is_empty());
        assert_eq!(d.disabled_secret_texts.len(), 2);
        d.enable_secret_seed_options(true);
        assert_eq!(d.secret_texts, ["pumpkinseason", "arachnophobia"]);
        assert!(d.disabled_secret_texts.is_empty());
        // The join (`FinishCreatingWorld`, `:991-995`).
        d.seed = "12345".into();
        assert_eq!(
            d.finish_seed_text_on("W", false),
            "pumpkinseason|arachnophobia|12345"
        );
    }

    /// c2613 — `EnableSecretSeedOptions(true)` (`UIWorldCreation.cs:771-779`)
    /// re-adds a parked text only while its resolved `SecretSeed` is not
    /// already enabled (`!secretSeed.Enabled`), not by raw text membership.
    #[test]
    fn c2613_enable_secret_seed_options_gates_by_seed_identity() {
        let mut d = NewWorldDraft::new(0, 0);
        d.secret_texts = vec!["Pumpkin Season".into(), "arachnophobia".into()];
        d.enable_secret_seed_options(false);
        assert_eq!(d.disabled_secret_texts, ["Pumpkin Season", "arachnophobia"]);

        // A different spelling of the same seed is entered while the first
        // is parked: the parked twin is dropped, the other parked seed is
        // restored (`CheckInputForSecretSeed` resolves both to halloweenGen).
        d.secret_texts.push("pumpkinseason".into());
        d.enable_secret_seed_options(true);
        assert_eq!(d.secret_texts, ["pumpkinseason", "arachnophobia"]);
        assert!(d.disabled_secret_texts.is_empty());

        // The C# walks the parked list in order and `Enable` flips the
        // shared registry object in the same loop: two parked spellings of
        // one seed collapse to the first.
        d.secret_texts.clear();
        d.disabled_secret_texts = vec!["pumpkinseason".into(), "Pumpkin Season".into()];
        d.enable_secret_seed_options(true);
        assert_eq!(d.secret_texts, ["pumpkinseason"]);
    }

    /// K5-11/K5-12 — `FinishCreatingWorld`'s seed resolution
    /// (`UIWorldCreation.cs:983-995`): the typed base is trimmed to 40 UTF-16
    /// units; a blank base with entered micro-seeds randomises before the join
    /// (no trailing `|`); a classic special-seed text uses a random base.
    #[test]
    fn k5_11_12_finish_seed_text_trims_and_randomises() {
        // The keyboard submit stores the C#-trimmed value on the draft
        // itself (K5-11 review): trim + cap 40 (`:819-828`).
        let mut stored = NewWorldDraft::new(0, 0);
        stored.set_seed_text(&format!("  {}  ", "x".repeat(50)));
        assert_eq!(stored.seed, "x".repeat(40));

        // A 50-char seed trims to exactly 40 (`Utils.TrimUserString`).
        let mut d = NewWorldDraft::new(0, 0);
        d.seed = "x".repeat(50);
        assert_eq!(d.finish_seed_text_on("W", false).chars().count(), 40);
        assert_eq!(d.finish_seed_text_on("W", false), "x".repeat(40));

        // A blank base with micro-seeds gets a random base before the join:
        // no trailing `|`, and the base is non-empty.
        let mut d = NewWorldDraft::new(0, 0);
        d.seed.clear();
        d.secret_texts = vec!["pumpkinseason".into()];
        let joined = d.finish_seed_text_on("W", false);
        assert!(joined.starts_with("pumpkinseason|"), "{joined}");
        let base = joined.trim_start_matches("pumpkinseason|");
        assert!(!base.is_empty(), "the blank base was randomised: {joined}");
        assert!(base.chars().all(|c| c.is_ascii_digit()), "{base}");

        // A special-seed text (`_isSpecialSeedText`) also randomises: the
        // generation seed no longer hashes the typed text (K5-12).
        let mut special = NewWorldDraft::new(0, 0);
        special.seed = "fortheworthy".into();
        special.is_special_seed_text = true;
        let random_text = special.finish_seed_text_on("W", false);
        assert_ne!(random_text, "fortheworthy");
        assert!(random_text.chars().all(|c| c.is_ascii_digit()), "{random_text}");
        assert_ne!(
            seed_value("W", &random_text),
            seed_value("W", "fortheworthy"),
            "the created seed is no longer the typed-text hash"
        );

        // A plain non-special text is untouched (under the cap).
        let mut plain = NewWorldDraft::new(0, 0);
        plain.seed = "12345".into();
        assert_eq!(plain.finish_seed_text_on("W", false), "12345");
    }

    /// A10-7b — `SetSeedToRandomWithCurrentEvents` (`WorldFileData.cs:407-415`):
    /// inside the Halloween window a random base is `pumpkinseason|<random>`
    /// (`:413`) while `SecretSeed.Enable(halloweenGen)` turns the micro seed on
    /// (`:412`, the draft state read by `creation_seed_identity`); outside the
    /// window the base stays a plain random decimal text.
    #[test]
    fn a10_7b_halloween_prepends_pumpkinseason() {
        let mut blank = NewWorldDraft::new(0, 0);
        blank.seed.clear();
        // Outside the window the blank/no-seed base is a fresh random decimal.
        let off_blank = blank.finish_seed_text_on("W", false);
        assert!(
            !off_blank.is_empty()
                && off_blank.chars().all(|c| c.is_ascii_digit())
                && !off_blank.starts_with("pumpkinseason|"),
            "{off_blank}"
        );
        // Inside: even the blank base becomes `pumpkinseason|<random>`.
        let on = blank.finish_seed_text_on("W", true);
        assert!(on.starts_with("pumpkinseason|"), "{on}");
        let base = on.trim_start_matches("pumpkinseason|");
        assert!(
            !base.is_empty() && base.chars().all(|c| c.is_ascii_digit()),
            "{base}"
        );
        // `SetSeedToRandomWithCurrentEvents` enables the micro seed through
        // the registry state (`SecretSeed.Enable(halloweenGen)`,
        // `WorldFileData.cs:410-413`) and only then writes the
        // `pumpkinseason|` prefix into the seed text (`:413`). The creation
        // authority is that draft state (`creation_seed_identity`, c2616),
        // not a re-parse of the joined text (c3140 follow-up: the raw-text
        // leading-`|` split in `resolve_seed_text` is not the C# creation
        // path; the remaining caller is `worldgen_job.rs`, not F419).
        let (_classic, micro) = blank.creation_seed_identity(true);
        assert!(
            micro.contains(tr_core::seeds::MicroSeedFlags::HALLOWEEN_GEN),
            "the Halloween window enables halloweenGen"
        );
        // A special-seed text also gets the prefix.
        let mut special = NewWorldDraft::new(0, 0);
        special.seed = "fortheworthy".into();
        special.is_special_seed_text = true;
        assert!(special
            .finish_seed_text_on("W", true)
            .starts_with("pumpkinseason|"));
        // Outside the window the special base is a plain numeric random base.
        let off = special.finish_seed_text_on("W", false);
        assert!(!off.starts_with("pumpkinseason|"), "{off}");
        assert!(off.chars().all(|c| c.is_ascii_digit()), "{off}");
    }

    /// A10-2 — `GetOptionFromSeedText` runs for EVERY seed text
    /// (`UIWorldCreation.cs:829`): a bare numeric alias resolves through
    /// `WorldSeedOption_Drunk`/`_Anniversary`'s `SpecialSeedValues`
    /// (`5162020`/`5162021`/`5162011`), sets `_isSpecialSeedText`, and
    /// `SelectOption` resets the Advanced tab to that one option.
    #[test]
    fn a10_2_numeric_seed_aliases_resolve_to_their_options() {
        use tr_core::seeds::{SeedFlags, SeedOptionId as O};
        let idx = NewWorldDraft::option_index;

        // Red-before: the retired `!numeric` gate skipped this text, so
        // `resolve` returned false and the toggles were untouched.
        let mut drunk = NewWorldDraft::new(0, 0);
        drunk.seed = "5162020".into();
        assert!(drunk.resolve_seed_option_from_text());
        assert!(drunk.is_special_seed_text);
        assert!(drunk.options_enabled[idx(O::Drunk)]);
        assert_eq!(drunk.option_flags(), SeedFlags::from(SeedFlags::DRUNK));

        // The 2021/2011 anniversary aliases.
        for text in ["5162021", "5162011"] {
            let mut d = NewWorldDraft::new(0, 0);
            d.seed = text.into();
            assert!(d.resolve_seed_option_from_text(), "{text}");
            assert!(d.options_enabled[idx(O::Anniversary)], "{text}");
        }

        // A plain numeric seed is NOT an alias: no option, no special flag.
        let mut plain = NewWorldDraft::new(0, 0);
        plain.seed = "42".into();
        assert!(!plain.resolve_seed_option_from_text());
        assert!(!plain.is_special_seed_text);
        assert_eq!(plain.option_flags(), SeedFlags::none());

        // A named option still resolves (the pre-existing path).
        let mut worthy = NewWorldDraft::new(0, 0);
        worthy.seed = "for the worthy".into();
        assert!(worthy.resolve_seed_option_from_text());
        assert!(worthy.is_special_seed_text);
        assert!(worthy.options_enabled[idx(O::ForTheWorthy)]);
    }

    /// The full 1600x900 layout, asserted against the C#-derived table.
    #[test]
    fn layout_matches_the_source_geometry() {
        let l = layout(Vec2::new(1600.0, 900.0), 40.0);
        // `:166-176` — 500 x (434+18) at Top 170-18, HAlign .5 of 1600.
        assert_eq!(l.root, [550.0, 152.0, 500.0, 452.0]);
        // `:177-185` — 100% x (280+18) at Top 50.
        assert_eq!(l.panel, [550.0, 202.0, 500.0, 298.0]);
        // `:187-197` — the full-panel rect (HAlign 1 of an equal width).
        assert_eq!(l.right, [550.0, 202.0, 500.0, 298.0]);
        // `:208-218` — the `SetPadding(10)` container's inner.
        assert_eq!(l.info, [560.0, 210.0, 480.0, 278.0]);
        // `:223-234` — the 40x40 icon at HAlign 0.
        assert_eq!(l.random_name_icon, [560.0, 210.0, 40.0, 40.0]);
        // `:236-248` — `Width (-132, 1)` = 348, `Left num2 = 44`.
        assert_eq!(l.name_button, [604.0, 210.0, 348.0, 40.0]);
        // `:250-263` — `num += 40 + 4` after the name row (`:249`).
        assert_eq!(l.seed_button, [560.0, 254.0, 40.0, 40.0]);
        assert_eq!(l.seed_plate, [604.0, 254.0, 348.0, 40.0]);
        // `:278-286` — 84x84, HAlign 1 of the 480 inner.
        assert_eq!(l.preview, [956.0, 210.0, 84.0, 84.0]);
        // `:288-299` + `:303-311` — `num` 94+2/142/190/238, each `Top - 8`.
        assert_eq!(l.separators[0], [560.0, 298.0, 480.0, 4.0]);
        assert_eq!(l.separators[1], [560.0, 344.0, 480.0, 4.0]);
        assert_eq!(l.separators[2], [560.0, 392.0, 480.0, 4.0]);
        assert_eq!(l.separators[3], [560.0, 440.0, 480.0, 4.0]);
        // `:358-401` — W `(-8, 1/3)` = 152, H 34 (`GroupOptionButton.cs:125`),
        // `HAlign i/2` over the 480 inner.
        assert_eq!(l.size_buttons[0], [560.0, 304.0, 152.0, 34.0]);
        assert_eq!(l.size_buttons[1], [724.0, 304.0, 152.0, 34.0]);
        assert_eq!(l.size_buttons[2], [888.0, 304.0, 152.0, 34.0]);
        // `:403-450` — W `(-3, 1/4)` = 117, `HAlign i/3`.
        assert_eq!(l.difficulty_buttons[0], [560.0, 352.0, 117.0, 34.0]);
        assert_eq!(l.difficulty_buttons[1], [681.0, 352.0, 117.0, 34.0]);
        assert_eq!(l.difficulty_buttons[2], [802.0, 352.0, 117.0, 34.0]);
        assert_eq!(l.difficulty_buttons[3], [923.0, 352.0, 117.0, 34.0]);
        // `:452-495` — the size row's geometry at `num = 190`.
        assert_eq!(l.evil_buttons[0], [560.0, 400.0, 152.0, 34.0]);
        assert_eq!(l.evil_buttons[1], [724.0, 400.0, 152.0, 34.0]);
        assert_eq!(l.evil_buttons[2], [888.0, 400.0, 152.0, 34.0]);
        // `:328-356` — `VAlign 1, Top 2` of the 278 inner: 210 + 278 - 40 + 2.
        assert_eq!(l.description, [560.0, 450.0, 480.0, 40.0]);
        // `:637-662` — the pair at `VAlign 1, Top -45` of the root:
        // 152 + 452 - 50 - 45 = 509; W `(-10, 0.5)` = 240.
        assert_eq!(l.back, [550.0, 509.0, 240.0, 50.0]);
        assert_eq!(l.create, [810.0, 509.0, 240.0, 50.0]);
    }

    /// The layout is screen-derived, not hard-coded: a 1280x720 frame scales
    /// the alignment halves (the literals stay).
    #[test]
    fn layout_derives_from_the_screen() {
        let l = layout(Vec2::new(1280.0, 720.0), 40.0);
        assert_eq!(l.root, [390.0, 152.0, 500.0, 452.0]); // 0.5*(1280-500)
        assert_eq!(l.back, [390.0, 509.0, 240.0, 50.0]);
        assert_eq!(l.create, [650.0, 509.0, 240.0, 50.0]);
    }

    /// `MakeBackAndCreatebuttons` (`UIWorldCreation.cs:639-667`): each panel is
    /// `Width (-10, 0.5)` = 240 on the 500 px root, `HAlign 0`/`1` — flush with
    /// the root's left/right edges, a 20 px gutter between them, `VAlign 1`
    /// with `Top -45` leaving a 45 px bottom margin.
    #[test]
    fn back_and_create_use_the_vanilla_root_anchors() {
        let l = layout(Vec2::new(1600.0, 900.0), 40.0);
        assert_eq!(l.back[0], l.root[0]);
        assert_eq!(l.create[0] + l.create[2], l.root[0] + l.root[2]);
        assert_eq!(l.back[2], l.create[2]);
        assert_eq!(l.create[0] - (l.back[0] + l.back[2]), 20.0);
        assert_eq!(l.root[1] + l.root[3] - (l.back[1] + l.back[3]), 45.0);
        assert_eq!(l.back[1], l.create[1]);
    }

    /// `FadedMouseOut` (`UIWorldCreation.cs:683-687`) restores
    /// `TEXT_PANEL_BG * 0.8` after the first hover-out; before it the ctor's
    /// `*0.7` stands. The latch is per button and survives unhovering.
    #[test]
    fn w5_back_and_create_latch_the_hover_out_style() {
        let mut back = false;
        let before = fat_style_for_hover_latch(&mut back, false);
        assert_eq!(before.bg, uistate::TEXT_PANEL_BG);
        assert!(!back);
        // Hovering latches it; the hover draw itself swaps its pair upstream.
        let _ = fat_style_for_hover_latch(&mut back, true);
        assert!(back);
        let after = fat_style_for_hover_latch(&mut back, false);
        assert_eq!(after.bg, uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT);
        assert_eq!(uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT, [50, 65, 120, 204]);
        // The two buttons are independent.
        let mut create = false;
        let create_before = fat_style_for_hover_latch(&mut create, false);
        assert_eq!(create_before.bg, uistate::TEXT_PANEL_BG);
        assert!(!create);
    }

    /// Bug 13 / a11-wc-02-3 (`UIText.DrawSelf`, `UIText.cs:143-153`): the
    /// description is ONE run at 0.82 centred on the `PaddingLeft/Right 5`
    /// inner box (`480 - 5 - 5 = 470`, `UIWorldCreation.cs:351-353`), and
    /// `DynamicallyScaleDownToWidth` (`:355`) shrinks it to fit instead of
    /// wrapping or clamping.
    #[test]
    fn description_scales_down_to_the_470_px_inner_box() {
        let inner_w = 480.0 - 5.0 - 5.0; // `:351-353`
        assert_eq!(inner_w, 470.0);
        // A short row keeps the 0.82 scale and is centred by the caller.
        assert_eq!(
            description_render_scale(inner_w, 400.0),
            DESCRIPTION_TEXT_SCALE
        );
        // A wide row shrinks by `inner.Width / textSize.X` (`:145`): the drawn
        // run (`base * scale`) lands exactly on the 470 px box.
        let base = 800.0; // 100 chars of the flat 8 px test font
        let measured = base * DESCRIPTION_TEXT_SCALE;
        let scale = description_render_scale(inner_w, measured);
        assert!(scale < DESCRIPTION_TEXT_SCALE);
        assert!((base * scale - inner_w).abs() < 0.01);
    }

    /// `AddWorldDifficultyOptions`'s row-0 `textSize` (`UIWorldCreation.cs:
    /// 437-441`): 1 under English, 0.75 while Russian/Japanese is active.
    #[test]
    fn journey_title_scale_is_075_only_for_russian_and_japanese() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(journey_title_scale(), 1.0);
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        assert_eq!(journey_title_scale(), 0.75);
        crate::lang::init(tr_core::localization::GameCulture::Japanese);
        assert_eq!(journey_title_scale(), 0.75);
        crate::lang::init(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn draft_defaults_follow_set_default_options() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `:314-327` with `WorldList.Count = 0` and a Classic active player.
        let d = NewWorldDraft::new(0, 0);
        // `AssignRandomWorldName` (`:316`, `:1002-1022`): a pool composition,
        // not the old `"World {n+1}"` stand-in.
        assert!(!d.name.is_empty());
        assert_ne!(d.name, "World 1");
        assert!(
            d.name.encode_utf16().count() <= MAX_NAME_LENGTH,
            "27 UTF-16 code units: {:?}",
            d.name
        );
        assert!(!d.name.contains('{'), "placeholders resolved: {:?}", d.name);
        assert_eq!(d.seed, "");        // `ClearSeed` (`:317`)
        assert_eq!(d.size, 1);         // `WorldSizeId.Medium` (`:318`)
        assert_eq!(d.difficulty, 0);   // not Journey -> Normal (`:319-322`)
        assert_eq!(d.evil, 0);         // `WorldEvilId.Random` (`:323`)
        // A Journey active player seeds Creative (`:319-322`).
        let journey = NewWorldDraft::new(2, 3);
        assert_eq!(journey.difficulty, 3);
        assert_ne!(journey.name, "World 3");
        assert!(journey.name.encode_utf16().count() <= MAX_NAME_LENGTH);
        // The no-localization fallback still has the `NewWorldClick` shape
        // (`UIWorldSelect.cs:113`); it is not the displayed default.
        assert_eq!(NewWorldDraft::stand_in_name(5), "World 6");
    }

    /// `AssignRandomWorldName` (`UIWorldCreation.cs:1007-1028`): the second
    /// call draws fresh `SelectRandom` rows, so the button rerolls instead of
    /// re-deriving the same name. The draw order is the C#'s four pools
    /// (Composition -> Adjective -> Location -> Noun) then `Next(10000)`, the
    /// `0` hit swaps in `SpecialWorldName.TheConstant` (`:1022-1025`), and a
    /// name longer than 27 UTF-16 units rerolls (`:1027`); AUDIT 4 c23523
    /// pins all three by replaying the draws on a clone.
    #[test]
    fn assign_random_world_name_uses_the_vanilla_pools_and_rerolls() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        fn consume_iterations(seed: i32, iterations: usize) -> UnifiedRandom {
            let mut rng = UnifiedRandom::new(seed);
            for _ in 0..iterations {
                // `:1011-1014`: Composition (conditions off), then the other
                // three pools (conditions on), then `Next(10000)` (`:1022`).
                for (prefix, check_conditions) in [
                    (RANDOM_NAME_COMPOSITION, false),
                    (RANDOM_NAME_ADJECTIVE, true),
                    (RANDOM_NAME_LOCATION, true),
                    (RANDOM_NAME_NOUN, true),
                ] {
                    let count = crate::lang::dialog_prefix_keys(prefix, check_conditions).len();
                    let _ = rng.next_max(count as i32);
                }
                let _ = rng.next_max(10000);
            }
            rng
        }
        let mut d = NewWorldDraft::new(0, 0);
        let mut rng = UnifiedRandom::new(3); // `NewWorldDraft::new(2, 0)`'s seed
        d.assign_random_world_name_with(&mut rng);
        let first = d.name.clone();
        assert_eq!(first, "Fragile Cosmos");
        assert!(!first.is_empty());
        assert_ne!(first, "World 1");
        assert!(first.encode_utf16().count() <= MAX_NAME_LENGTH);
        assert!(!first.contains('{') && !first.contains('}'), "{first:?}");
        assert_eq!(
            rng,
            consume_iterations(3, 1),
            "exactly the four pool draws then Next(10000)"
        );
        d.assign_random_world_name_with(&mut rng);
        assert_ne!(d.name, first, "the second draw rerolls the name");
        assert!(d.name.encode_utf16().count() <= MAX_NAME_LENGTH);
        assert!(!d.name.contains('{') && !d.name.contains('}'), "{:?}", d.name);
        assert_eq!(
            rng,
            consume_iterations(3, 2),
            "five draws per accepted iteration"
        );
        // Seed 4: the first draw is 38 UTF-16 units (> 27) -> the `while` retries
        // (`:1027`), consuming a second pass of five draws.
        let mut retry = NewWorldDraft::new(0, 0);
        let mut retry_rng = UnifiedRandom::new(4);
        retry.assign_random_world_name_with(&mut retry_rng);
        assert_eq!(retry.name, "Roost of Pad Thai");
        assert_ne!(retry_rng, consume_iterations(4, 1), "length > 27 rerolls");
        assert_eq!(
            retry_rng,
            consume_iterations(4, 2),
            "the retry consumes a second pass"
        );
        // Seed 6693: `Next(10000) == 0` on the first pass -> TheConstant
        // (`:1022-1025`), and the 12-char override fits in one pass.
        let mut probe = UnifiedRandom::new(6693);
        for (prefix, check_conditions) in [
            (RANDOM_NAME_COMPOSITION, false),
            (RANDOM_NAME_ADJECTIVE, true),
            (RANDOM_NAME_LOCATION, true),
            (RANDOM_NAME_NOUN, true),
        ] {
            let count = crate::lang::dialog_prefix_keys(prefix, check_conditions).len();
            let _ = probe.next_max(count as i32);
        }
        assert_eq!(probe.next_max(10000), 0, "seed 6693 hits the 1-in-10000 roll");
        let mut constant = NewWorldDraft::new(0, 0);
        let mut constant_rng = UnifiedRandom::new(6693);
        constant.assign_random_world_name_with(&mut constant_rng);
        assert_eq!(
            constant.name,
            crate::lang::text("SpecialWorldName.TheConstant")
        );
        assert_eq!(constant_rng, consume_iterations(6693, 1));
    }

    /// Golden pin of the C# `AssignRandomWorldName` draw order: the English
    /// `RandomWorldName_*` pools, four `Next(n)` draws (composition, adjective,
    /// location, noun), then `Next(10000)` on every iteration, retrying while
    /// the UTF-16 length exceeds 27 (`UIWorldCreation.cs:1007-1028`). The
    /// literals were computed independently from the C# algorithm, so a wrong
    /// pool order or draw count fails here.
    #[test]
    fn random_world_name_matches_independent_goldens() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `NewWorldDraft::new(world_count, _)` seeds `world_count + 1`.
        assert_eq!(NewWorldDraft::new(2, 0).name, "Fragile Cosmos");
        assert_eq!(NewWorldDraft::new(1, 0).name, "The Repugnant Slice of Ale");
        // Seed 4: the first draw is 38 UTF-16 units (> 27) -> one reroll.
        assert_eq!(NewWorldDraft::new(3, 0).name, "Roost of Pad Thai");
        // Seed 6693: `Next(10000) == 0` on the first iteration.
        assert_eq!(NewWorldDraft::new(6692, 0).name, "The Constant");
    }

    /// The composition template's `LocalizedText.FormatWith` substitution
    /// (`UIWorldCreation.cs:1015-1021`, `LocalizedText.cs:100-107`): every
    /// placeholder is a `VariableText` lookup (`VariableText.cs:29,85-95`), so
    /// an unknown name fails `TryFormat` and `FormatWith` returns `Value` —
    /// the raw template (`LocalizedText.cs:17-27`, `VariableText.cs:115-118`).
    #[test]
    fn random_world_name_format_replaces_the_composition_placeholders() {
        assert_eq!(
            format_world_name(
                "The {Adjective} {Location} of {Noun}",
                "Ancient",
                "Acropolis",
                "Doom"
            ),
            "The Ancient Acropolis of Doom"
        );
        assert_eq!(
            format_world_name("{Adjective} {Location}", "Ancient", "Acropolis", "Doom"),
            "Ancient Acropolis"
        );
        // `{Other}` has no property on the anonymous object -> `FormatWith`
        // returns the raw template: no partial substitution.
        assert_eq!(
            format_world_name("{Adjective} of {Noun} {Other}", "A", "L", "N"),
            "{Adjective} of {Noun} {Other}"
        );
        // Replacement text is not re-scanned for placeholders (the template's
        // variables become `{0}`..`{n}` before `AppendFormat`,
        // `VariableText.cs:49-69,109`).
        assert_eq!(
            format_world_name("{Adjective} of {Noun}", "{Noun}", "L", "N"),
            "{Noun} of N"
        );
        // Conditional prefixes (`VariableText.cs:29,55-60,80`): only `?` / `?!`
        // match the regex. A lone `{!Noun}` stays literal while the rest
        // formats; `{?!Noun}` is a passing RequiredValue=false condition and is
        // stripped; `{?Adjective}` fails its RequiredValue=true check on a
        // string lookup and falls back to the raw template.
        assert_eq!(
            format_world_name("{!Noun} {Location}", "A", "L", "N"),
            "{!Noun} L"
        );
        assert_eq!(
            format_world_name("{?!Noun} {Location}", "A", "L", "N"),
            " L"
        );
        assert_eq!(
            format_world_name("{?!Unknown} {Adjective}", "A", "L", "N"),
            " A"
        );
        assert_eq!(
            format_world_name("{?Adjective} {Location}", "A", "L", "N"),
            "{?Adjective} {Location}"
        );
        // .NET `\w` is Unicode-aware after the ASCII first letter, so
        // `{AИмя}` is a variable lookup that fails and forces the raw template
        // (the old ASCII-only check left it literal and substituted Adjective).
        assert_eq!(
            format_world_name("{Adjective} {AИмя}", "A", "L", "N"),
            "{Adjective} {AИмя}"
        );
    }

    /// A08-0403 / `VariableText.cs:29,49-69,109`: `format_world_name` goes
    /// through tr-core's VariableText + `string.Format` port, so `{{`/`}}`
    /// escapes run the format pass (`{{Adjective}}` becomes `{0}`, the
    /// argument is not substituted), a literal `{0}` in the template is a
    /// format item for arg 0, and `\w` is the .NET class (Mn/Pc allowed,
    /// No excluded).
    #[test]
    fn a08_0403_format_world_name_uses_variable_text_dotnet_rules() {
        assert_eq!(
            format_world_name("{{Adjective}}", "Great", "L", "N"),
            "{0}"
        );
        // `{0}` is not a VariableText token (its first char is a digit), so it
        // survives into `AppendFormat` and prints arg 0 (Adjective).
        assert_eq!(format_world_name("{0} {Adjective}", "A", "L", "N"), "A A");
        // Mn (combining acute) is a .NET `\w` char: `{A\u{0301}}` is a
        // variable lookup that fails and forces the raw template.
        assert_eq!(
            format_world_name("{Adjective} {A\u{0301}}", "A", "L", "N"),
            "{Adjective} {A\u{0301}}"
        );
        // No (superscript two) is not `\w`: the token stays literal and the
        // valid placeholder still substitutes.
        assert_eq!(
            format_world_name("{Adjective} {A\u{00B2}}", "A", "L", "N"),
            "A {A\u{00B2}}"
        );
    }

    /// A08-0405 / `LocalizedText.cs:202-206`, `VariableText.cs:80,85-93`:
    /// `FormatWith`'s lookup falls back to `Lang.GetGlobalSubstitution` for a
    /// name the anonymous object lacks — a global bool feeds `{?Name}` /
    /// `{?!Name}`, a global string substitutes `{Name}` (a string is not a
    /// bool for `?`), and an unknown name still fails `TryFormat`.
    #[test]
    fn a08_0405_format_world_name_falls_back_to_global_substitutions() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_set_substitution("BloodMoon", true);
        crate::lang::test_set_substitution("WorldName", "Terra");
        assert_eq!(
            format_world_name("{Adjective} of {WorldName}{?BloodMoon}", "A", "L", "N"),
            "A of Terra"
        );
        assert_eq!(
            format_world_name("{Adjective}{?!BloodMoon}", "A", "L", "N"),
            "{Adjective}{?!BloodMoon}"
        );
        assert_eq!(
            format_world_name("{?WorldName}{Adjective}", "A", "L", "N"),
            "{?WorldName}{Adjective}"
        );
        crate::lang::test_remove_substitution("BloodMoon");
        crate::lang::test_remove_substitution("WorldName");
        assert_eq!(
            format_world_name("{?BloodMoon}{Adjective}", "A", "L", "N"),
            "{?BloodMoon}{Adjective}"
        );
    }

    /// A08-0406 / `WorldFileData.cs:268-269,295-311`, c3140: `seed_identity`
    /// splits the leading micro plaintexts only; the classic half is always
    /// `SeedFlags::none()` (classic options never come from the text).
    #[test]
    fn a08_0406_seed_identity_classic_half_is_always_none() {
        use tr_core::seeds::{MicroSeedFlags as M, SeedFlags};
        assert_eq!(
            seed_identity("fortheworthy"),
            (SeedFlags::none(), M::none())
        );
        assert_eq!(
            seed_identity("pumpkinseason|12345"),
            (SeedFlags::none(), M::from_sum(M::HALLOWEEN_GEN))
        );
    }

    /// A08-0407 / `UICharacterNameButton.cs:82`: XNA `Color.White * 0.5f`
    /// truncates to (127,127,127,127) = 127/255 per channel, not 0.5.
    #[test]
    fn a08_0407_plate_tint_is_xna_white_half() {
        assert_eq!(
            color::tint(color::mul([255, 255, 255, 255], 0.5)),
            [127.0 / 255.0; 4]
        );
    }

    #[test]
    fn preview_layers_map_the_difficulty_switches() {
        // `UIWorldCreationPreview.cs:76-91` (bg) and `:116-130` (bunny, over
        // the Lookups' Normal2/Creative2/Expert2/Master2 order).
        let mut d = NewWorldDraft::new(0, 0);
        d.size = 1;
        d.evil = 2;
        // Difficulty 0 (Normal): the Normal bg and the Normal bunny.
        assert_eq!(preview_layers(&d), (0, 1, 2, 0));
        // Difficulty 3 (Creative): the *Normal* bg (`:76-82`) and Creative2.
        d.difficulty = 3;
        assert_eq!(preview_layers(&d), (0, 1, 2, 1));
        // Difficulty 1 (Expert): Expert1 + Expert2.
        d.difficulty = 1;
        assert_eq!(preview_layers(&d), (1, 1, 2, 2));
        // Difficulty 2 (Master): Master1 + Master2.
        d.difficulty = 2;
        assert_eq!(preview_layers(&d), (2, 1, 2, 3));
    }

    #[test]
    fn option_button_colors_recompute_the_xna_chain() {
        let inv = OPTION_BUTTON_COLOR; // `GroupOptionButton.cs:133`
        // The fill: `Lerp(Black, color, 1) * 0.7` = `color * 0.7` (`:233`).
        let (fill, _) = option_button_colors(false, false, inv);
        assert_eq!(fill, [44, 45, 105, 178]);
        // The selected rim: `Lerp(color, White, 0.7) * 0.7` (`:236`), through
        // XNA's byte-space `Color.Lerp` (`color::lerp`): (63,65,151) ->
        // (197,198,223), `* 0.7` -> [137,138,156,178]. The G byte is 138 —
        // the old vector-space `lerp_rgb` got 197.99998 and truncated to 197.
        let (_, rim) = option_button_colors(true, false, inv);
        assert_eq!(rim, color::mul(color::lerp(inv, [255, 255, 255, 255], 0.7), 0.7));
        assert_eq!(rim, [137, 138, 156, 178]);
        // The hovered border: `_borderColor` White (`:120`, `:240`).
        let (_, hover) = option_button_colors(false, true, inv);
        assert_eq!(hover, [255, 255, 255, 255]);
        // Both states: the helper still reports the hover border's White
        // (`:240`), but it is a separate pass — the draw takes the selected
        // rim from the `hovered = false` call, so hover does not recolour it.
        let (_, both) = option_button_colors(true, true, inv);
        assert_eq!(both, [255, 255, 255, 255]);
        assert_eq!(option_button_colors(true, false, inv).1, rim);
        // The 32x32 option-row idle icon tint reads the rim formula (`:247`;
        // the always-selected 40x40 icons stay White — `draw_icon_button`).
        let (_, idle) = option_button_colors(false, false, inv);
        assert_eq!(idle, rim);
        // A row tint through the same formula (Cyan, had a button used it).
        let (fill, rim) = option_button_colors(false, false, [0, 255, 255, 255]);
        assert_eq!(fill, [0, 178, 178, 178]);
        assert_eq!(rim, [124, 178, 178, 178]);
    }

    #[test]
    fn row_tables_carry_the_source_labels_and_tints() {
        // `:366-383` (Lang.menu[92..94] + Cyan/LimeGreen lerps).
        assert_eq!(SIZE_ROWS[0], [0, 255, 255, 255]);
        assert_eq!(SIZE_ROWS[1], [25, 230, 152, 255]); // Lerp(Cyan, LimeGreen, 0.5)
        assert_eq!(SIZE_ROWS[2], [50, 205, 50, 255]);  // LimeGreen
        // `:412-432` (the labels resolve UI.*; the tints are the Main colours).
        assert_eq!(DIFFICULTY_ROWS[0], [255, 120, 187, 255]); // creativeModeColor
        assert_eq!(DIFFICULTY_ROWS[1], [255, 255, 255, 255]);
        assert_eq!(DIFFICULTY_ROWS[2], [255, 153, 0, 255]); // mcColor
        assert_eq!(DIFFICULTY_ROWS[3], [255, 38, 25, 255]); // hcColor
        // The display order maps to the enum ids (`:405-411`, `:454-459`).
        assert_eq!(SIZE_ROW_IDS, [0, 1, 2], "WorldSizeId.Small/Medium/Large");
        assert_eq!(DIFFICULTY_ROW_IDS, [3, 0, 1, 2]);
        assert_eq!(EVIL_ROW_IDS, [0, 1, 2], "WorldEvilId.Random/Corruption/Crimson");
        // `:460-477` (Lang.misc[103/101/102] + the XNA named colours).
        assert_eq!(EVIL_ROWS[1], [147, 112, 219, 255]); // Color.MediumPurple
        assert_eq!(EVIL_ROWS[2], [205, 92, 92, 255]); // Color.IndianRed
    }

    /// The evil row's labels (`UIWorldCreation.cs:454-464`): `WorldEvilId.
    /// Random/Corruption/Crimson` over `Lang.misc[103]`/`[101]`/`[102]`. The row
    /// used to read `Lang.menu`, whose 101..103 are the *language* options
    /// ("Background Off"/"Select language"/"Language") — the values below are
    /// pinned by hand from the en-US resource, never from this code.
    #[test]
    fn evil_row_labels_read_the_misc_table_in_display_order() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(evil_row_label(0), "Random");
        assert_eq!(evil_row_label(1), "Corruption");
        assert_eq!(evil_row_label(2), "Crimson");
        // The key source, not just the value: `Lang.misc` (`Lang.cs:484`), never
        // the neighbouring menu table (`LegacyMenu.101..103` = "Background
        // Off"/"Select language"/"Language").
        assert_eq!(evil_row_label(0), crate::lang::misc(103));
        assert_eq!(evil_row_label(1), crate::lang::misc(101));
        assert_eq!(evil_row_label(2), crate::lang::misc(102));
        assert_ne!(evil_row_label(0), crate::lang::menu(103));
        assert_ne!(evil_row_label(1), crate::lang::menu(101));
        assert_ne!(evil_row_label(2), crate::lang::menu(102));
        // A literal would stay English: the row follows the culture.
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        assert_eq!(evil_row_label(0), "Случайно");
        assert_eq!(evil_row_label(1), "Порча");
        assert_eq!(evil_row_label(2), "Багрянец");
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    /// `MakeBackAndCreatebuttons` (`UIWorldCreation.cs:639-667`): the two
    /// `UITextPanel<LocalizedText>` ctors take `Language.GetText("UI.Back")`
    /// (`:641`) and `Language.GetText("UI.Create")` (`:654`) — the port used
    /// plain `"Back"`/`"Create"` literals.
    #[test]
    fn back_and_create_labels_resolve_the_ui_keys() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(back_label(), "Back");
        assert_eq!(create_label(), "Create");
        assert_eq!(back_label(), crate::lang::text("UI.Back"));
        assert_eq!(create_label(), crate::lang::text("UI.Create"));
        // A literal would stay English under another culture.
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        assert_eq!(back_label(), "Назад");
        assert_eq!(create_label(), "Создать");
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn size_dimensions_match_the_vanilla_tile_counts() {
        // `WorldGen.SetWorldSize` (`WorldGen.cs:6518-6535`): case 0 4200x1200,
        // case 1 6400x1800, default 8400x2400. The legacy table's copies are
        // `Main.cs:5143-5161`, `:52367-52381`.
        assert_eq!(size_dimensions(0), (4200, 1200));
        assert_eq!(size_dimensions(1), (6400, 1800));
        assert_eq!(size_dimensions(2), (8400, 2400));
        // c2614: the `default:` arm is Large (8400x2400), not Medium.
        assert_eq!(size_dimensions(3), (8400, 2400));
        assert_eq!(size_dimensions(u8::MAX), (8400, 2400));
    }

    #[test]
    fn seed_value_translates_like_vanilla() {
        // `WorldFileData.TranslateSeed` (`WorldFileData.cs:389-400`): numeric
        // i32 + `Math.Abs` (`"-5"` -> 5, `int.MinValue` -> `int.MaxValue`),
        // everything else through `Crc32.Calculate` — the standard CRC-32
        // (`"123456789"` -> 0xCBF43926), the empty text included
        // (`Crc32("") = 0`). The creation path never stores an empty seed text:
        // `SetSeedToRandom` writes `UnifiedRandom().Next().ToString()`
        // (`:402-405`). The i32 widens zero-extended.
        assert_eq!(seed_value("World 1", "42"), 42);
        assert_eq!(seed_value("World 1", "-5"), 5);
        assert_eq!(seed_value("World 1", "-2147483648"), 2147483647);
        // Out-of-i32 and non-numeric texts fall to the CRC (pinned vectors).
        assert_eq!(crc32("123456789") as u32, 0xCBF4_3926);
        assert_eq!(seed_value("World 1", "99999999999"), 4059124685);
        assert_eq!(seed_value("World 1", "corruption"), 2248887921);
        // AUDIT 4 c23524: an empty text is `Crc32.Calculate("") = 0`, never a
        // name hash (the name-hash stand-in was not vanilla).
        assert_eq!(crc32("") as u32, 0);
        assert_eq!(seed_value("World 1", ""), 0);
        // A rolled random base sits in the positive `int` band
        // (`SetSeedToRandom`'s `UnifiedRandom().Next()` text, `:402-405`), so
        // the stored decimal `seed_text` (`seed.to_string()`) parses back
        // through `TranslateSeed` to the same seed on reload.
        let rolled: u64 = 2077886904; // any non-negative i32 decimal text
        assert!(rolled <= i32::MAX as u64);
        assert_eq!(translate_seed(&rolled.to_string()) as u32 as u64, rolled);
    }

    #[test]
    fn create_world_writes_a_parsable_trwld() {
        // `FinishCreatingWorld` (`:845-863`) through the port's pipeline:
        // the header the world list reads carries the draft's name and the
        // size row's width.
        let dir = crate::test_world_helpers::test_scratch("worldcreate");
        let mut draft = NewWorldDraft::new(0, 0);
        draft.name = "Port Test".into();
        draft.size = 0; // Small -> 4200x1200 (`Main.cs:50990-50991`)
        draft.seed = "12345".into();
        draft.difficulty = 1; // Expert (K5-1: Main.GameMode)
        let path = create_world_in(&dir, &draft).expect("the world saves");
        // K5-2/D1-1: `Main.GetWorldPathFromName` turns the space into `_`
        // (`Main.cs:4851-4855`); the header keeps the display name.
        assert_eq!(path, dir.join("Port_Test.trwld"));
        assert!(path.exists());
        // The re-list parses it: the name/width round-trip through the
        // `tr_core::save` header (`save_list::list_worlds`).
        let listed = super::super::save_list::list_worlds(&dir, 0, None);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Port Test");
        assert_eq!(listed[0].size_id, 0); // `size_bucket(4200)`
        assert!(listed[0].valid);
        // The seed rode in as the generation seed (the header's u64).
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..8], b"TRWLD01\0"); // `save.rs:16`'s magic
        let seed = u64::from_le_bytes(bytes[12..20].try_into().unwrap());
        assert_eq!(seed, 12345);
        // W4-c43: the created world owns its identity (`CreateMetadata:600-604`
        // + the `WorldGen.cs:11364` WorldId Reset draw) — the v18 tail
        // carries it through the save.
        let (world, _) = tr_core::save::load(&path).unwrap();
        assert_eq!(world.generator_version, tr_core::wld::WORLD_GENERATOR_VERSION);
        assert_eq!(world.game_mode, 1, "the Expert difficulty rides the v19 header");
        assert_ne!(world.unique_id, [0u8; 16]);
        assert_eq!(world.unique_id[7] & 0xF0, 0x40, "v4 GUID");
        assert!(world.world_id >= 0);
        assert!(
            tr_core::clock::from_binary_ticks(world.creation_time)
                > tr_core::clock::TICKS_AT_UNIX_EPOCH
        );
        // a4 L6-4 — `SaveNewWorld`'s `resetTime: true` (`WorldFile.cs:851-855`)
        // via `ResetTempsToDayTime` (`:1006-1038`).
        assert_eq!(world.time, 13500.0, "the new-world 8:15 am clock");
        assert!(world.day_time);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_created_seeds_generate_two_worlds() {
        // The report's BUG-04 criterion: two worlds created with the seeds
        // "A" and "B" differ in their tile digests, and reloading each world
        // reproduces the same seed — the entered text is what the generator
        // and the header carry.
        let dir = crate::test_world_helpers::test_scratch("worldcreate-seeds");
        let digest = |seed_text: &str| -> (u64, u64) {
            let mut draft = NewWorldDraft::new(0, 0);
            draft.name = format!("W{seed_text}");
            draft.size = 0;
            draft.seed = seed_text.into();
            let path = create_world_in(&dir, &draft).expect("the world saves");
            let bytes = std::fs::read(&path).unwrap();
            let seed = u64::from_le_bytes(bytes[12..20].try_into().unwrap());
            // The body digest: `FromBytes`'s simple accumulator over the tile
            // payload past the header (`binio::Reader`'s own hash is not
            // exposed, so the port's test-side digest stands in — the world
            // bodies differ long before the tail).
            let body = &bytes[20..];
            let mut acc = 0u64;
            for (i, b) in body.iter().enumerate() {
                acc = acc.wrapping_add((*b as u64).wrapping_mul(i as u64 + 1));
            }
            (seed, acc)
        };
        let (seed_a, tiles_a) = digest("A");
        let (seed_b, tiles_b) = digest("B");
        assert_ne!(seed_a, seed_b, "the two seed texts hash differently");
        assert_ne!(tiles_a, tiles_b, "and generate two different worlds");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// c2616 — the creation flags come from the draft's live Enabled state
    /// (`WorldGen.Reset`'s `WorldGenerationOptions` + `SecretSeed` reads,
    /// `WorldGen.cs:11141-11150`), never from re-parsing the joined seed
    /// text: `OnFinishedSettingSeed` checks `GetOptionFromSeedText` /
    /// `CheckInputForSecretSeed` on the WHOLE text (`UIWorldCreation.cs:
    /// 833-840`) and `TryApplyingCopiedSeed` enables only `value4`'s option
    /// bits (`WorldFileData.cs:247-277`).
    #[test]
    fn c2616_creation_flags_follow_draft_state_not_text_reparse() {
        use tr_core::seeds::{MicroSeedFlags as M, SeedFlags};

        // Typed `pumpkinseason|12345`: `CheckInputForSecretSeed` does not
        // match the whole text and no classic option matches; the joined
        // text is just a seed string.
        let mut typed = NewWorldDraft::new(0, 0);
        typed.seed = "pumpkinseason|12345".into();
        assert_eq!(typed.finish_seed_text_on("W", false), "pumpkinseason|12345");
        let (flags, micro) = typed.creation_seed_identity(false);
        assert_eq!(flags, SeedFlags::none());
        assert_eq!(micro, M::none());
        // An explicit non-special seed never takes the Halloween random arm
        // (`SetSeedToRandomWithCurrentEvents`, `:987-989`).
        let (flags, micro) = typed.creation_seed_identity(true);
        assert_eq!(flags, SeedFlags::none());
        assert_eq!(micro, M::none());

        // Pasted `1.2.1.0.fortheworthy`: `TryApplyingCopiedSeed` reads the
        // sum 0 (`EnableSeedOptions(0)` leaves only Normal) and skips
        // `GetOptionFromSeedText`, so ForTheWorthy stays off even though the
        // base text names it (`WorldFileData.cs:222-277`).
        let mut copied = NewWorldDraft::new(0, 0);
        assert!(copied.set_seed_text("1.2.1.0.fortheworthy"));
        assert_eq!(copied.seed, "fortheworthy");
        assert!(!copied.is_special_seed_text);
        let (flags, micro) = copied.creation_seed_identity(false);
        assert_eq!(flags, SeedFlags::none());
        assert_eq!(micro, M::none());
        // The same for getfixedboi (no Everything cascade from the base text).
        let mut fixed = NewWorldDraft::new(0, 0);
        assert!(fixed.set_seed_text("1.2.1.0.getfixedboi"));
        let (flags, micro) = fixed.creation_seed_identity(false);
        assert_eq!(flags, SeedFlags::none());
        assert_eq!(micro, M::none());

        // The sum's bit 2 (`value4 = 4`) DOES enable ForTheWorthy via the
        // option state (`EnableSeedOptions`, `WorldFileData.cs:211-220`).
        let mut summed = NewWorldDraft::new(0, 0);
        assert!(summed.set_seed_text("1.1.1.4.12345"));
        let (flags, _) = summed.creation_seed_identity(false);
        assert_eq!(flags, SeedFlags::from(SeedFlags::FOR_THE_WORTHY));

        // Entered micro-seed texts ride `SecretSeed` state; in the Halloween
        // window a blank/special seed takes `SetSeedToRandomWithCurrentEvents`,
        // which enables `halloweenGen` (`WorldFileData.cs:407-415`).
        let mut halloween = NewWorldDraft::new(0, 0);
        halloween.secret_texts = vec!["arachnophobia".into()];
        let (flags, micro) = halloween.creation_seed_identity(false);
        assert_eq!(flags, SeedFlags::none());
        assert_eq!(micro, M::from_sum(M::NO_SPIDER_CAVES));
        let (_, micro) = halloween.creation_seed_identity(true);
        assert!(micro.contains(M::NO_SPIDER_CAVES));
        assert!(micro.contains(M::HALLOWEEN_GEN));

        let mut special = NewWorldDraft::new(0, 0);
        special.seed = "for the worthy".into();
        assert!(special.resolve_seed_option_from_text());
        let (flags, micro) = special.creation_seed_identity(false);
        assert_eq!(flags, SeedFlags::from(SeedFlags::FOR_THE_WORTHY));
        assert_eq!(micro, M::none());
        let (flags, micro) = special.creation_seed_identity(true);
        assert_eq!(flags, SeedFlags::from(SeedFlags::FOR_THE_WORTHY));
        assert_eq!(micro, M::from_sum(M::HALLOWEEN_GEN));
    }

    /// A08-0402 / `WorldFileData.cs:279-293`: `int.TryParse` with
    /// `NumberStyles.Integer` accepts surrounding ASCII whitespace only, so a
    /// non-ASCII space (NBSP) around an option value rejects the copied seed
    /// and the text stays a literal seed.
    #[test]
    fn a08_0402_copied_seed_option_parse_accepts_ascii_whitespace_only() {
        let mut rest = " 2 .1";
        assert_eq!(take_seed_option_value(&mut rest), Some(2));
        assert_eq!(rest, "1");
        let mut rest = "\u{00A0}2.1";
        assert_eq!(take_seed_option_value(&mut rest), None);

        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut draft = NewWorldDraft::new(0, 0);
        assert!(draft.set_seed_text("1. 2.1.0.fortheworthy"));
        assert_eq!(draft.difficulty, 1, "ASCII space parse: value 2 -> Expert");
        let mut draft = NewWorldDraft::new(0, 0);
        assert!(!draft.set_seed_text("1.\u{00A0}2.1.0.fortheworthy"));
        assert_eq!(draft.difficulty, 0, "NBSP rejects the copied seed");
        assert_eq!(draft.seed, "1.\u{00A0}2.1.0.fortheworthy");
    }

    /// c2616 through `create_world_in`: the saved world carries no flags for
    /// a typed `pumpkinseason|12345` seed (`CheckInputForSecretSeed` matches
    /// only the WHOLE text, `UIWorldCreation.cs:840`), where the old
    /// `seed_identity(&seed_text)` re-parse enabled HALLOWEEN_GEN.
    #[test]
    fn c2616_created_world_flags_come_from_draft_state() {
        let dir = crate::test_world_helpers::test_scratch("worldcreate-c2616");
        let mut draft = NewWorldDraft::new(0, 0);
        draft.name = "C2616".into();
        draft.size = 0;
        draft.seed = "pumpkinseason|12345".into();
        let path = create_world_in(&dir, &draft).expect("the world saves");
        let (world, _) = tr_core::save::load(&path).unwrap();
        assert_eq!(world.seeds, tr_core::seeds::SeedFlags::none());
        assert_eq!(world.micro_seeds, tr_core::seeds::MicroSeedFlags::none());
        assert_eq!(world.seed_text, "pumpkinseason|12345");
        assert_eq!(world.seed, seed_value("C2616", "pumpkinseason|12345"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// K5-1 + K5-2/D1-1 through the Create path's own pieces (the full
    /// `create_world_in` also runs worldgen, which the sibling tests cover):
    /// `world_path_in_dir` is what `create_world_in`/`WorldGenJob::start`
    /// call, so a duplicate display name gets `Name2` instead of overwriting
    /// and illegal characters are sanitized. The v19 save then carries
    /// GameMode to the card.
    #[test]
    fn k5_world_path_duplicates_and_game_mode_cards() {
        let dir = crate::test_world_helpers::test_scratch("worldcreate-identity");
        // (b) the shared name → path helper, the one the Create tail calls.
        let p1 = tr_core::save::world_path_in_dir(&dir, "Diff Expert");
        assert_eq!(p1, dir.join("Diff_Expert.trwld"), "space -> `_` (K5-2)");
        let mut expert = tr_core::World::new("Diff Expert".into(), 64, 48);
        expert.game_mode = 1; // Expert
        tr_core::save::save(&p1, &expert, &tr_core::save::WorldSide::default()).unwrap();
        let p2 = tr_core::save::world_path_in_dir(&dir, "Diff Expert");
        assert_eq!(p2, dir.join("Diff_Expert2.trwld"), "duplicate -> `2`");
        tr_core::save::save(&p2, &expert, &tr_core::save::WorldSide::default()).unwrap();
        assert!(p1.exists() && p2.exists(), "the first world is not overwritten");

        // Illegal filename chars (`:`/`*`) sanitize per the platform's
        // `Path.GetInvalidFileNameChars()`: on Windows both are invalid and
        // take `-`; on Unix/Mono `:` survives and `*` becomes `_` (c28793).
        // The header keeps the display name.
        let p3 = tr_core::save::world_path_in_dir(&dir, "A:B*C");
        #[cfg(windows)]
        assert_eq!(p3, dir.join("A-B-C.trwld"), "invalid chars sanitized");
        #[cfg(not(windows))]
        assert_eq!(p3, dir.join("A:B_C.trwld"), "Unix keeps `:`, `*` -> `_`");
        let mut illegal = tr_core::World::new("A:B*C".into(), 64, 48);
        illegal.game_mode = 1;
        tr_core::save::save(&p3, &illegal, &tr_core::save::WorldSide::default()).unwrap();

        let mut journey = tr_core::World::new("Diff Journey".into(), 64, 48);
        journey.game_mode = 3; // Journey
        let p4 = dir.join("Diff_Journey.trwld");
        tr_core::save::save(&p4, &journey, &tr_core::save::WorldSide::default()).unwrap();

        // (a) the cards read the persisted GameMode, not Classic.
        let listed = super::super::save_list::list_worlds(&dir, 0, None);
        let card = |path: &std::path::Path| {
            listed
                .iter()
                .find(|w| w.path.as_deref() == Some(path))
                .unwrap_or_else(|| panic!("card for {}", path.display()))
        };
        assert!(card(&p1).valid && card(&p2).valid && card(&p4).valid);
        assert_eq!(card(&p1).difficulty, 1, "Expert persists (K5-1)");
        assert_eq!(card(&p2).difficulty, 1, "the duplicate is Expert too");
        assert_eq!(card(&p3).difficulty, 1, "the sanitized world is Expert");
        assert_eq!(card(&p3).name, "A:B*C", "the header keeps the display name");
        assert_eq!(card(&p4).difficulty, 3, "Journey persists (K5-1)");
        // The Journey join gate now sees the Journey world
        // (`UIWorldSelect.cs:177-180`).
        assert!(super::super::world_select::joinable(3, card(&p4).difficulty));
        assert!(!super::super::world_select::joinable(0, card(&p4).difficulty));
        assert!(!super::super::world_select::joinable(3, card(&p1).difficulty));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn click_at_maps_every_control_centre() {
        let l = layout(Vec2::new(1600.0, 900.0), 40.0);
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        assert_eq!(click_at(&l, centre(l.random_name_icon)), Click::RandomName);
        assert_eq!(click_at(&l, centre(l.seed_button)), Click::AdvancedSeed);
        assert_eq!(click_at(&l, centre(l.name_button)), Click::Name);
        assert_eq!(click_at(&l, centre(l.seed_plate)), Click::Seed);
        assert_eq!(click_at(&l, centre(l.size_buttons[0])), Click::Size(0));
        assert_eq!(click_at(&l, centre(l.size_buttons[2])), Click::Size(2));
        // The display order Journey/Classic/Expert/Master -> ids 3/0/1/2.
        assert_eq!(click_at(&l, centre(l.difficulty_buttons[0])), Click::Difficulty(3));
        assert_eq!(click_at(&l, centre(l.difficulty_buttons[1])), Click::Difficulty(0));
        assert_eq!(click_at(&l, centre(l.difficulty_buttons[3])), Click::Difficulty(2));
        assert_eq!(click_at(&l, centre(l.evil_buttons[1])), Click::Evil(1));
        assert_eq!(click_at(&l, centre(l.back)), Click::Back);
        assert_eq!(click_at(&l, centre(l.create)), Click::Create);
        // Empty space clicks nothing.
        assert_eq!(click_at(&l, Vec2::new(100.0, 100.0)), Click::None);
    }

    /// W4-g22 DOC-SWEEP witness — the world creator's per-site click cues:
    /// the two plate icons and the three option rows ride the
    /// `GroupOptionButton.LeftMouseDown` 12 (`GroupOptionButton.cs:255`),
    /// the naming/seed/create handlers play 10 (`:691`/`:704`/`:712`);
    /// Back answers `None` (its `GoBack` 11 rides the flow hop, `:672`).
    #[test]
    fn doc_sweep_world_creator_click_cues() {
        assert_eq!(click_cue(Click::RandomName), Some(12));
        // K5-5: the Advanced-seed icon plays its `GroupOptionButton` 12 (not
        // the generic Menu_Open 10 the flow's else-arm would add).
        assert_eq!(click_cue(Click::AdvancedSeed), Some(12));
        assert_eq!(click_cue(Click::SeedIcon), Some(12));
        for s in 0..=2u8 {
            assert_eq!(click_cue(Click::Size(s)), Some(12), "size {s}");
            assert_eq!(click_cue(Click::Evil(s)), Some(12), "evil {s}");
        }
        for d in 0..=3u8 {
            assert_eq!(click_cue(Click::Difficulty(d)), Some(12), "difficulty {d}");
        }
        assert_eq!(click_cue(Click::Name), Some(10));
        assert_eq!(click_cue(Click::Seed), Some(10));
        assert_eq!(click_cue(Click::Create), Some(10));
        assert_eq!(click_cue(Click::Back), None, "the hop plays the 11");
        assert_eq!(click_cue(Click::None), None);
    }

    /// W4-g22 DOC-SWEEP witness — the world creator's hover census: the
    /// plate icons, both plates, the ten option rows and Back/Create all
    /// answer stable ids; the preview and empty space are silent.
    #[test]
    fn doc_sweep_world_creator_hover_elements() {
        let l = layout(Vec2::new(1600.0, 900.0), 40.0);
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        assert_eq!(hover_element(&l, centre(l.random_name_icon)), Some(0));
        assert_eq!(hover_element(&l, centre(l.seed_button)), Some(1));
        assert_eq!(hover_element(&l, centre(l.name_button)), Some(2));
        assert_eq!(hover_element(&l, centre(l.seed_plate)), Some(3));
        assert_eq!(hover_element(&l, centre(l.size_buttons[1])), Some(11));
        assert_eq!(hover_element(&l, centre(l.difficulty_buttons[3])), Some(23));
        assert_eq!(hover_element(&l, centre(l.evil_buttons[2])), Some(32));
        assert_eq!(hover_element(&l, centre(l.back)), Some(40));
        assert_eq!(hover_element(&l, centre(l.create)), Some(41));
        assert_eq!(hover_element(&l, centre(l.preview)), None);
        assert_eq!(hover_element(&l, Vec2::new(100.0, 100.0)), None);
    }

    #[test]
    fn lookups_default_leaves_every_creation_sheet_none() {
        // Review Focus 7: the draw helpers guard every sheet with `Option`,
        // so the default set renders the chrome blank without panicking.
        let lookups = assets::Lookups::default();
        assert!(lookups.wc_preview_border.is_none());
        assert!(lookups.wc_icons.iter().all(|s| s.is_none()));
        assert!(lookups.wc_size_icons.iter().all(|s| s.is_none()));
        assert!(lookups.wc_difficulty_icons.iter().all(|s| s.is_none()));
        assert!(lookups.wc_evil_icons.iter().all(|s| s.is_none()));
        assert!(lookups.wc_preview_bg.iter().all(|s| s.is_none()));
        assert!(lookups.wc_preview_bunny.iter().all(|s| s.is_none()));
        assert!(lookups.wc_preview_evil.iter().all(|s| s.is_none()));
        assert!(lookups.wc_preview_size.iter().all(|s| s.is_none()));
        assert!(lookups.cc_panel.is_none());
        assert!(lookups.cc_panel_gray.is_none());
        assert!(lookups.cc_panel_highlight.is_none());
        assert!(lookups.cc_panel_border.is_none());
    }

    #[test]
    fn master_bunny_tint_clamps_like_xna() {
        // `color * 1.2f` (`UIWorldCreationPreview.cs:125`): FNA's op_Multiply
        // truncates via `(int)(channel * scale)` and the `Color(int,int,int,int)`
        // ctor clamps to 0..=255 (`xna_scale_color` / `color::mul`).
        // White * 1.2 = 306 -> clamped to 255 on every channel.
        assert_eq!(color::mul([255, 255, 255, 255], 1.2), [255, 255, 255, 255]);
        // DarkGray * 1.2 = 202.8 -> 202 per colour channel; alpha clamps 306 -> 255.
        assert_eq!(color::mul([169, 169, 169, 255], 1.2), [202, 202, 202, 255]);
    }

    /// a01-s64-1: the synchronous `create_world_in` tail decodes the gen ledger
    /// (`world.gen_npcs`, vanilla netIDs) into the save-side roster
    /// (`starter_npc_records(&world.gen_npcs)` → `WorldSide.npcs`) exactly as the background
    /// creation path and the load materialisation do: the port kind id, the
    /// top-left position (`NPC.NewNPC`'s bottom-centre anchor shifted), the
    /// homelessness, and the `-1` variation sentinel written as 0.
    #[test]
    fn a01_s64_1_the_starter_ledger_decodes_into_the_save_roster() {
        use tr_core::worldgen::starter_npcs::StarterNpc;
        let ledger = [
            // The classic world's homeless Guide at the spawn point
            // (`WorldGen.cs:19847`), with the anniversary fixed-name key.
            StarterNpc {
                kind: 22,
                x: 1000.0,
                y: 900.0,
                home_x: 60,
                home_y: 52,
                homeless: true,
                direction: 1,
                given_name_key: "GuideNames.Andrew",
                variation: -1,
                name_roll: 0,
                name_variation: -1,
            },
            // A netID outside the bestiary roster — skipped like the load path.
            StarterNpc {
                kind: u16::MAX,
                x: 0.0,
                y: 0.0,
                home_x: 0,
                home_y: 0,
                homeless: true,
                direction: -1,
                given_name_key: "",
                variation: 0,
                name_roll: 0,
                name_variation: -1,
            },
        ];
        let records = starter_npc_records(&ledger);
        assert_eq!(records.len(), 1, "an unpresent netID is skipped");
        let rec = &records[0];
        assert_eq!(rec.kind, crate::npc::NpcKind::Guide.to_u16());
        let (w, h) = crate::npc::NpcKind::Guide.size();
        assert_eq!(rec.x, 1000.0 - w * 0.5);
        assert_eq!(rec.y, 900.0 - h);
        assert!(rec.homeless, "every starter spawn is homeless");
        assert_eq!((rec.home_x, rec.home_y), (60, 52));
        assert_eq!(rec.variation_index, 0, "the -1 sentinel writes 0");
        assert!(
            !rec.given_name.is_empty(),
            "the fixed anniversary key resolves through the language table"
        );
    }

    /// A08-0171 / `WorldGen.cs:1533-1545`, `:2196-2207`: the ledger's
    /// `homeless` bit is copied into the save record as-is — the error-world
    /// and frozen-finish Old Man/Santa rewrites stay homeless, only the
    /// default dungeon's Old Man (`DungeonUtils.cs:1677`) is housed.
    #[test]
    fn a08_0171_starter_npc_records_keep_the_ledger_homeless_bit() {
        use tr_core::worldgen::starter_npcs::StarterNpc;
        let ledger = [
            StarterNpc {
                kind: 37,
                x: 1000.0,
                y: 900.0,
                home_x: 60,
                home_y: 52,
                homeless: false,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll: 0,
                name_variation: -1,
            },
            StarterNpc {
                kind: 37,
                x: 800.0,
                y: 700.0,
                home_x: 50,
                home_y: 40,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll: 0,
                name_variation: -1,
            },
        ];
        let records = starter_npc_records(&ledger);
        assert_eq!(records.len(), 2);
        assert!(!records[0].homeless, "default-dungeon Old Man is housed");
        assert!(records[1].homeless, "error-world/frozen rewrite is homeless");
    }

    /// c23510: the starter bunny (netID 656) keeps the rolled
    /// `VariantNPCProfile` name-variant index (`Profiles.cs:214-222`) and
    /// names from `BunnyNames_<rolled variant>`, while the saved variation
    /// stays the pass-pinned 1.
    #[test]
    fn c23510_starter_bunny_name_uses_the_rolled_variant_category() {
        use tr_core::worldgen::starter_npcs::StarterNpc;
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let count = crate::lang::category_size("BunnyNames_Dutch");
        assert!(count > 0, "the shipped Town.json carries BunnyNames_Dutch");
        let roll = 12345u32;
        let ledger = [StarterNpc {
            kind: 656,
            x: 1000.0,
            y: 900.0,
            home_x: 60,
            home_y: 52,
            homeless: true,
            direction: 1,
            given_name_key: "",
            variation: 1,
            name_roll: roll,
            name_variation: 2,
        }];
        let records = starter_npc_records(&ledger);
        assert_eq!(records.len(), 1, "the bunny is in the bestiary roster");
        let idx = (((roll as f64 / 2147483647.0) * count as f64) as usize).min(count - 1);
        assert_eq!(
            records[0].given_name,
            crate::lang::random_from_category("BunnyNames_Dutch", idx)
        );
        assert_eq!(records[0].variation_index, 1, "the saved variation stays pinned");
    }
}
