//! The localization runtime: the [`LanguageManager`] singleton behind the C#
//! `Language`/`Lang` statics.
//!
//! `Terraria.Localization`'s strings are embedded resources of the original
//! executable (`Terraria.Localization.Content.<culture>[.<Group>].json`, 12
//! cultures × 7 groups); the loader here reads the same files from the
//! extracted-resource directory — the same retail-derived, gitignored content
//! model as `assets/Content`. `init` registers every shipped file (the C#
//! assembly carries them all at once) and applies the saved culture; the
//! accessors mirror `Language.GetTextValue`, `Lang.menu[N]`
//! (= `LegacyMenu.N`, `Lang.cs:27`, filled `:510-513`) and `Lang.GetItemNameValue`.
//!
//! Sources are found under `TR_LOCALE`, the repo root's `decompiled/`
//! beside the content dir (`<repo>/assets/Content` → `<repo>/decompiled`),
//! or the working directory; without any of them
//! the manager keeps the English defaults baked into [`crate::itemdata`] and
//! the hardcoded menu rows degrade to their keys (the vanilla
//! `unknown_key_becomes_its_own_placeholder_text` behaviour).

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use tr_core::localization::{CULTURES, GameCulture, LanguageManager, Substitution};

/// The per-culture resource registration order — the C# manifest order of
/// `Terraria.Localization.Content.<culture>[.<group>].json` in
/// `Terraria.csproj` (`EmbeddedResource` declarations, `:133-219`), which
/// `Assembly.GetManifestResourceNames()` preserves:
/// `LanguageManager.GetLanguageFilesForCulture` (`LanguageManager.cs:87-91`)
/// filters that list and `LoadFilesForCulture` (`:129-157`) loads it in order.
///
/// The order is observable: `BuffDescription` spans TWO files per culture
/// (`<culture>.Game.json` + `<culture>.Items.json`), and
/// `category_grouped_keys` / `IndexedFromCategory` (`LanguageManager.cs:434-442`)
/// records each key on its FIRST load. Index 0 therefore maps to the
/// Items-file rows (`WellFed_Expert`, ...) for the nine 1.4.4 cultures —
/// en-US declares Items first (`csproj:135`), while the other eight declare
/// base first (e.g. `de-DE.json` `csproj:133`) but still load Items (`:152-159`)
/// before Game (`:187-195`) — and to the Game-file rows (`ObsidianSkin`, ...)
/// for
/// ja-JP/ko-KR/zh-Hant, which declare Game first (`csproj:199`/`:206`/`:213`)
/// before Items (`:200`/`:207`/`:214`). Registering
/// in `read_dir` order (or a blanket alphabetical sort — Game sorts before
/// Items) diverges from the C# for at least one culture either way; the
/// manifest rank below is the exact load order (S1-L-12c, re-pinned by
/// `task/W4-c23-lang-fsorder-npcnames`).
const MANIFEST_ORDER: &[(&str, &[&str])] = &[
    // The nine 1.4.4 cultures share one group run (`csproj:133-195`):
    // base, Town (declared per culture `:134-151`), Items (`:152-159`),
    // Legacy (`:160-168`), Projectiles (`:169-177`), NPCs (`:178-186`),
    // Game (`:187-195`).
    ("de-DE", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    // en-US alone declares Items FIRST (`csproj:135`), then base (`:136`),
    // Town (`:137`), Legacy (`:161`), Projectiles (`:170`), NPCs (`:179`),
    // Game (`:187`).
    ("en-US", &[".Items", "", ".Town", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("es-ES", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("fr-FR", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("it-IT", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("pl-PL", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("pt-BR", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("ru-RU", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    ("zh-Hans", &["", ".Town", ".Items", ".Legacy", ".Projectiles", ".NPCs", ".Game"]),
    // The three later cultures are declared alphabetically per culture
    // (`csproj:199-219`): Game, Items, base, Legacy, NPCs, Projectiles, Town.
    ("ja-JP", &[".Game", ".Items", "", ".Legacy", ".NPCs", ".Projectiles", ".Town"]),
    ("ko-KR", &[".Game", ".Items", "", ".Legacy", ".NPCs", ".Projectiles", ".Town"]),
    ("zh-Hant", &[".Game", ".Items", "", ".Legacy", ".NPCs", ".Projectiles", ".Town"]),
];

/// The manifest rank of one resource file name — `(culture index, group
/// index)` in [`MANIFEST_ORDER`]; an unknown culture/group sorts last, by
/// name, so the order stays total and deterministic.
fn manifest_rank(name: &str) -> (usize, usize, String) {
    let tail = name
        .strip_prefix("Terraria.Localization.Content.")
        .and_then(|t| t.strip_suffix(".json"))
        .unwrap_or(name);
    let (culture, group) = match tail.split_once('.') {
        Some((c, g)) => (c, format!(".{g}")),
        None => (tail, String::new()),
    };
    for (ci, (c, groups)) in MANIFEST_ORDER.iter().enumerate() {
        if *c == culture {
            if let Some(gi) = groups.iter().position(|g| *g == group) {
                return (ci, gi, name.to_string());
            }
        }
    }
    (MANIFEST_ORDER.len(), 0, name.to_string())
}

/// The culture segment of a resource file name
/// (`Terraria.Localization.Content.<culture>[.<group>].json`).
fn resource_culture(name: &str) -> &str {
    let tail = name
        .strip_prefix("Terraria.Localization.Content.")
        .and_then(|t| t.strip_suffix(".json"))
        .unwrap_or(name);
    match tail.split_once('.') {
        Some((culture, _)) => culture,
        None => tail,
    }
}

/// Reads resource candidates (already sorted in [`MANIFEST_ORDER`] via
/// [`manifest_rank`]) like `LanguageManager.LoadFilesForCulture`
/// (`LanguageManager.cs:139-155`): the first file that cannot be read logs
/// "Failed to load language file" and the rest of that culture's files are
/// skipped — the C# `catch` `break`s out of the culture's file loop
/// (A08-0244). Other cultures are unaffected.
fn read_culture_resources(candidates: Vec<(String, PathBuf)>) -> Vec<(String, String)> {
    let mut failed_culture: Option<String> = None;
    let mut resources = Vec::with_capacity(candidates.len());
    for (name, path) in candidates {
        let culture = resource_culture(&name);
        if failed_culture.as_deref() == Some(culture) {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => resources.push((name, text)),
            Err(e) => {
                eprintln!("Failed to load language file: {name}: {e}");
                failed_culture = Some(culture.to_string());
            }
        }
    }
    resources
}

static MANAGER: OnceLock<Mutex<LanguageManager>> = OnceLock::new();

fn manager() -> &'static Mutex<LanguageManager> {
    MANAGER.get_or_init(|| Mutex::new(LanguageManager::new()))
}

/// The repo-root `decompiled/` directory for a `<repo>/assets/Content` content
/// dir (`content_dir.parent().parent().join("decompiled")`; AUDIT-3 c0690).
fn content_decompiled_root(content: &std::path::Path) -> Option<PathBuf> {
    content
        .parent()
        .and_then(|parent| parent.parent())
        .map(|root| root.join("decompiled"))
}

/// The directories that may hold the extracted `Terraria.Localization.Content`
/// json resources, in probe order.
fn source_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = crate::env::locale_dir() {
        out.push(dir);
    }
    // The repo layout: `<repo>/assets/Content`, with `decompiled/` at the
    // repo root (the grandparent of the content dir, next to `assets/`).
    if let Some(content) = crate::assets::content_dir() {
        if let Some(root) = content_decompiled_root(content) {
            out.push(root);
        }
    }
    out.push(PathBuf::from("decompiled"));
    out.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../decompiled"));
    if let Some(exe) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
        out.push(exe.join("decompiled"));
    }
    out
}

/// Serializes the tests that touch the process-global `LanguageManager`
/// (the `app::tr_hooks` `ENV_LOCK` pattern): one test switching the culture
/// while another reads localized labels would race.
pub(crate) fn test_lock() -> &'static Mutex<()> {
    static LOCK: Mutex<()> = Mutex::new(());
    &LOCK
}

/// Registers every shipped resource file and applies `culture`. Called once
/// at startup (`main`), after the content dir is resolved; later calls reload
/// `SetLanguage`-style (idempotent for the same culture once sources exist).
/// A re-init after an earlier empty scan registers the files and forces a
/// reload even when the active culture is unchanged (`LanguageManager.cs:93-101`;
/// AUDIT-3 c0691).
pub fn init(culture: GameCulture) {
    let mut m = manager().lock().unwrap();
    if !m.sources().is_empty() {
        m.set_language(culture);
        refresh_culture_substitutions(&mut m);
        return;
    }
    let mut loaded = 0usize;
    for dir in source_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        // `read_dir` order is filesystem-dependent; register resources in the
        // C# MANIFEST order ([`MANIFEST_ORDER`], `Terraria.csproj:133-219`) so
        // `IndexedFromCategory` / `category_grouped_keys` mappings match the
        // original per culture — `BuffDescription` spans Game+Items and the
        // two cultures groups declare them in different orders (S1-L-12c).
        let mut candidates: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let name = name.to_str()?.to_string();
                if !name.starts_with("Terraria.Localization.Content.") || !name.ends_with(".json") {
                    return None;
                }
                Some((name, entry.path()))
            })
            .collect();
        candidates.sort_by_cached_key(|(name, _)| manifest_rank(name));
        let resources = read_culture_resources(candidates);
        if resources.is_empty() {
            continue;
        }
        for (name, text) in resources {
            m.add_source(name, text);
            loaded += 1;
        }
        // A directory that actually carried the resources wins; probing
        // further candidates would double-register the same culture files
        // (`LoadFilesForCulture` re-applies the later file's values, which
        // matches the original's `later file overrides earlier` rule, but one
        // authoritative copy keeps the manager's source list small).
        break;
    }
    if loaded == 0 {
        log::warn!(
            "no Terraria.Localization.Content.*.json found under {:?}; menus and item names stay English",
            source_dirs()
        );
    } else {
        log::info!("localization: {loaded} resource files, culture {}", culture.name());
    }
    apply_init_culture(&mut m, culture, loaded);
}

/// Applies the culture after [`init`]'s scan. When files were just registered
/// the reload must be forced: an earlier empty scan already set the active
/// culture, so `set_language` would no-op and leave the texts on their keys
/// (`LanguageManager.cs:93-101`; AUDIT-3 c0691).
fn apply_init_culture(m: &mut LanguageManager, culture: GameCulture, loaded: usize) {
    if loaded == 0 {
        m.set_language(culture);
    } else {
        m.reload_language(culture);
    }
    refresh_culture_substitutions(m);
}

/// `LanguageManager.SetLanguage` (the language-menu click, `Main.cs:49833, 49867`).
///
/// Documented deviation (AUDIT-3 c0691): the C# also assigns
/// `Thread.CurrentThread.CurrentCulture` / `CurrentUICulture` to the culture's
/// `CultureInfo` (`LanguageManager.cs:95-98`). The port formats its numbers
/// and durations with the invariant culture by design
/// (`tr-core/src/localization/format.rs`), so there is no per-thread .NET
/// culture side effect to mirror.
pub fn set_language(culture: GameCulture) {
    let mut m = manager().lock().unwrap();
    m.set_language(culture);
    // The C# global substitutions are lazy `Func<object>` producers invoked on
    // every text read (`Lang.cs:86-98`, `LocalizedText.cs:21`), so a culture
    // switch is visible immediately; re-resolve the culture-derived rows now
    // instead of waiting for the next frame-head refresh (AUDIT-3 c0692).
    refresh_culture_substitutions(&mut m);
}

/// The culture-dependent inputs captured by the last
/// [`refresh_global_substitutions`] pass: [`set_language`] re-resolves the
/// localized producers from them without an `App` borrow (AUDIT-3 c0692).
#[derive(Clone)]
struct LocalizedInputs {
    /// `(substitution key, NPC net id)` for each unnamed NPC whose value is
    /// `Lang.GetNPCNameValue(net_id)` (`NPC.cs:6758`); a given name is a plain
    /// string and is left untouched by a culture switch.
    npc_type_names: Vec<(&'static str, i32)>,
    evil_stone_key: &'static str,
    armor_key: &'static str,
    trash_key: &'static str,
    /// `(substitution key, raw key list)` for the `GenerateRawInputList`
    /// trigger tags; `Mouse1`/`Mouse2` localize through `Controls.*`.
    trigger_keys: Vec<(&'static str, Vec<String>)>,
}

static LOCALIZED_INPUTS: Mutex<Option<LocalizedInputs>> = Mutex::new(None);

/// Re-resolves the culture-derived global substitutions after a language
/// switch (AUDIT-3 c0692): `{WorldEvilStone}`, `{ToggleArmorSetBonusKey}`,
/// `{InputTriggerUI_Trash}`, the `Controls.*` trigger tags and the unnamed-NPC
/// `{Name}` rows follow the active culture immediately, matching the C#
/// producer invocation on each `LocalizedText.Value`/`ConditionsMet` read
/// (`Lang.cs:91-98`, `LocalizedText.cs:21,41,74`). State-derived rows keep the
/// last snapshot until the next `refresh_global_substitutions` — run at the
/// frame head and again after this frame's update, before the draw
/// (`app/frame.rs`, AUDIT-4 c6102).
fn refresh_culture_substitutions(m: &mut LanguageManager) {
    let inputs = { LOCALIZED_INPUTS.lock().unwrap().clone() };
    let Some(inputs) = inputs else {
        return;
    };
    let mut updates: Vec<(&'static str, Substitution)> = Vec::new();
    for (sub_key, npc_type) in inputs.npc_type_names {
        if let Some(key) = npc_name_key(npc_type) {
            updates.push((sub_key, Substitution::Text(m.get_text_value(&key))));
        }
    }
    updates.push((
        "WorldEvilStone",
        Substitution::Text(m.get_text_value(inputs.evil_stone_key)),
    ));
    updates.push((
        "ToggleArmorSetBonusKey",
        Substitution::Text(m.get_text_value(inputs.armor_key)),
    ));
    updates.push((
        "InputTriggerUI_Trash",
        Substitution::Text(m.get_text_value(inputs.trash_key)),
    ));
    for (sub_key, keys) in inputs.trigger_keys {
        let list = keys
            .iter()
            .map(|k| localize_key(k, |key| m.get_text_value(key)))
            .collect::<Vec<_>>()
            .join("/");
        updates.push((sub_key, Substitution::Text(list)));
    }
    for (key, value) in updates {
        m.set_substitution(key, value);
    }
}

/// `Lang.InitGlobalSubstitutions` (`Lang.cs:100-167`, S1-L-12b): refresh the 65
/// global `{Name}` substitutions from live app state before text resolution.
///
/// C# registers lazy `Func<object>` producers (`RegisterGlobalSubstitution` /
/// `GetGlobalSubstitution`, `Lang.cs:86-98`) that run on every `LocalizedText`
/// read (`LocalizedText.cs:21`); the port materializes the current values into
/// [`LanguageManager`]'s substitution table at the frame head and again after
/// the frame's update, before the draw (`app/frame.rs`, AUDIT-4 c6102), so the
/// drawn text sees the post-update state as the C# lazy producers do;
/// and [`refresh_culture_substitutions`] re-resolves the culture-derived rows
/// after a language switch from the last pass's [`LocalizedInputs`].
/// Substitutions with no source (e.g. an absent NPC or player) are removed so a
/// `VariableText` sees them as unset, matching the null producer result.
pub fn refresh_global_substitutions(app: &crate::app::App) {
    // Every producer is materialized BEFORE the manager lock: the name/text
    // producers (`NPC.TypeName` -> `Lang.GetNPCNameValue`, NPC.cs:6758, and
    // `Language.GetTextValue`) resolve through the same manager, so holding
    // the lock across them would deadlock.
    let mut values: Vec<(&'static str, Substitution)> = Vec::with_capacity(65);
    let mut unset: Vec<&'static str> = Vec::new();
    let mut npc_type_names: Vec<(&'static str, i32)> = Vec::new();

    // NPC first-name substitutions: `NPC.GetFirstNPCNameOrNull(type)`
    // (`Lang.cs:102-123,139-140`).
    const NPC_NAMES: &[(&'static str, i32)] = &[
        ("Nurse", 18),
        ("Merchant", 17),
        ("ArmsDealer", 19),
        ("Dryad", 20),
        ("Demolitionist", 38),
        ("Clothier", 54),
        ("Guide", 22),
        ("Wizard", 108),
        ("GoblinTinkerer", 107),
        ("Mechanic", 124),
        ("Truffle", 160),
        ("Steampunker", 178),
        ("DyeTrader", 207),
        ("PartyGirl", 208),
        ("Cyborg", 209),
        ("Painter", 227),
        ("WitchDoctor", 228),
        ("Pirate", 229),
        ("Stylist", 353),
        ("TravelingMerchant", 368),
        ("Angler", 369),
        ("Bartender", 550),
        ("GolfGuy", 588),
        ("TaxCollector", 441),
    ];
    for &(key, npc_type) in NPC_NAMES {
        match first_npc_name(app, npc_type) {
            Some(FirstNpcName::Given(name)) => values.push((key, Substitution::Text(name))),
            Some(FirstNpcName::Type(net_id)) => {
                npc_type_names.push((key, net_id));
                values.push((key, Substitution::Text(npc_name(net_id))));
            }
            None => unset.push(key),
        }
    }

    // World / event flags (`Lang.cs:124-135`). Every event-boss downed flag
    // (`NPC.downedFishron` `Lang.cs:130`, `NPC.downedHalloweenKing` `:133`,
    // `NPC.downedChristmasIceQueen` `:134`) reads its live world field, which
    // the `.wld` flags section persists (`wld/sections/flags.rs:162,164`,
    // load side `:606,608`) and the boss-kill code sets
    // (`world_sim/npcs.rs:14575,14596`).
    values.push(("WorldName", Substitution::Text(app.world.name.clone())));
    values.push(("Day", Substitution::Bool(app.world.day_time)));
    values.push(("BloodMoon", Substitution::Bool(app.world.blood_moon)));
    values.push(("Eclipse", Substitution::Bool(app.world.eclipse)));
    values.push(("MoonLordDefeated", Substitution::Bool(app.world.downed_moon_lord)));
    values.push(("GolemDefeated", Substitution::Bool(app.world.downed_golem)));
    values.push(("DukeFishronDefeated", Substitution::Bool(app.world.downed_fishron)));
    values.push(("FrostLegionDefeated", Substitution::Bool(app.world.downed_frost)));
    values.push(("MartiansDefeated", Substitution::Bool(app.world.downed_martians)));
    values.push(("PumpkingDefeated", Substitution::Bool(app.world.downed_halloween_king)));
    values.push(("IceQueenDefeated", Substitution::Bool(app.world.downed_christmas_ice_queen)));
    values.push(("HardMode", Substitution::Bool(app.world.hard_mode)));

    // Player / interaction (`Lang.cs:136-144`).
    // `Homeless`: `Main.LocalPlayer.talkNPC >= 0 && Main.npc[talkNPC].homeless`
    // — the distinct `Npc::homeless` flag (`npc.rs:4065-4069`), not a merely
    // missing home tile (A08-0245).
    let homeless = app
        .talk_npc
        .and_then(|i| app.npcs.get(i))
        .map(|n| n.homeless)
        .unwrap_or(false);
    values.push(("Homeless", Substitution::Bool(homeless)));
    // `Main.cInv` (`Lang.cs:137`) — the live inventory bind.
    let binds = &app.settings.keybinds;
    values.push((
        "InventoryKey",
        Substitution::Text(binds[crate::input_map::Action::Inventory.index()].clone()),
    ));
    values.push(("PlayerName", Substitution::Text(app.player_name.clone())));
    values.push(("Rain", Substitution::Bool(app.rain.is_raining())));
    values.push(("Graveyard", Substitution::Bool(app.scene_metrics.zone_graveyard)));
    let (angler_quests, deaths_pve) = if let Some(p) = &app.player {
        (p.angler_quests_finished as i64, p.deaths_pve as i64)
    } else {
        (0, 0)
    };
    values.push(("AnglerCompletedQuestsCount", Substitution::Int(angler_quests)));
    values.push(("TotalDeathsCount", Substitution::Int(deaths_pve)));

    // The localized-text producers (`Lang.cs:145,148,166`) resolve their keys
    // through the free `text()` before the lock. `WorldEvilStone` reads
    // `WorldGen.crimson` — W4-g69 doc-sweep: the LIVE world evil type
    // (`World.crimson`, the `.wld` flags byte + the `.trwld` v18 tail);
    // a corruption world keeps Ebonstone, a crimson world reads Crimstone.
    let evil_stone_key = if app.world.crimson {
        "Misc.Crimstone"
    } else {
        "Misc.Ebonstone"
    };
    values.push(("WorldEvilStone", Substitution::Text(text(evil_stone_key))));
    let armor_key = if app.settings.reversed_armor_bonuses { "Key.UP" } else { "Key.DOWN" };
    values.push(("ToggleArmorSetBonusKey", Substitution::Text(text(armor_key))));

    // The input trigger tags (`Lang.cs:146-165`). The port carries no gamepad
    // profile (`PlayerInput.UsingGamepad` is always false — keyboard-only), so
    // `GenerateInputTag_ForCurrentGamemode` takes its keyboard arm
    // (`PlayerInput.cs:1977-1984`): `GenerateRawInputList` over the trigger's
    // single-key list. The bound rows come from the live config binds
    // (`PlayerInput.ManageVersion_1_3`, `PlayerInput.cs:819-841`); the unbound
    // triggers answer "" (`GenerateRawInputList`'s empty-list arm,
    // `PlayerInput.cs:2013-2018`). The raw key list is captured alongside the
    // value so [`refresh_culture_substitutions`] can re-localize the mouse
    // keys after a language switch (AUDIT-3 c0692).
    let mut trigger_selectors: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut tag = |sub: &'static str, trigger: &str| {
        let keys = trigger_keys(binds, trigger);
        let value = Substitution::Text(generate_raw_input_list(&keys));
        trigger_selectors.push((sub, keys));
        value
    };
    // `ItemSlot.Options.DisableQuickTrash` is the settings' `quick_trash`
    // (`settings.rs:418-421`).
    values.push((
        "InputTriggerUI_BuildFromInventory",
        tag("InputTriggerUI_BuildFromInventory", "QuickMount"),
    ));
    values.push(("InputTriggerUI_TrashEnabled", Substitution::Bool(!app.settings.quick_trash)));
    let trash_key = if app.settings.disable_left_shift_trash { "Controls.Control" } else { "Controls.Shift" };
    values.push(("InputTriggerUI_Trash", Substitution::Text(text(trash_key))));
    // `Main.FavoriteKey.ToString()` (`Lang.cs:149`): the C# static seed is
    // `cFavoriteKey = "LeftAlt"` (`Main.cs:2189`) / `FavoriteKey =
    // Keys.LeftAlt` (`Main.cs:2245`), re-read from the `KeyFavoriteModifier`
    // config key (`Main.cs:4382`, `:4616-4619`; an unparseable name keeps the
    // `Keys.LeftAlt` seed). The port stores the raw config string in
    // `settings.favorite_key` and formats the parsed `Keys` name the same way
    // (`input_map::parse_key`/`key_name`; AUDIT-3 c0693 / AUDIT-4 c6103, c6104).
    let favorite_key = crate::input_map::parse_key(&app.settings.favorite_key)
        .map(crate::input_map::key_name)
        .unwrap_or_else(|| "LeftAlt".to_string());
    values.push(("InputTriggerUI_FavoriteItem", Substitution::Text(favorite_key)));
    values.push(("InputTrigger_QuickEquip", tag("InputTrigger_QuickEquip", "Grapple")));
    values.push(("InputTrigger_Grapple", tag("InputTrigger_Grapple", "Grapple")));
    values.push(("InputTrigger_LockOn", tag("InputTrigger_LockOn", "LockOn")));
    values.push(("InputTrigger_RadialQuickbar", tag("InputTrigger_RadialQuickbar", "HotbarMinus")));
    values.push(("InputTrigger_RadialHotbar", tag("InputTrigger_RadialHotbar", "HotbarPlus")));
    values.push(("InputTrigger_SmartCursor", tag("InputTrigger_SmartCursor", "SmartCursor")));
    values.push(("InputTrigger_UseOrAttack", tag("InputTrigger_UseOrAttack", "MouseLeft")));
    values.push(("InputTrigger_Jump", tag("InputTrigger_Jump", "Jump")));
    values.push(("InputTrigger_InteractWithTile", tag("InputTrigger_InteractWithTile", "MouseRight")));
    values.push(("InputTrigger_InteractWithTileUI", tag("InputTrigger_InteractWithTileUI", "MouseRight")));
    values.push(("InputTrigger_ToggleOrOpen", tag("InputTrigger_ToggleOrOpen", "MouseRight")));
    values.push(("InputTrigger_SmartSelect", tag("InputTrigger_SmartSelect", "SmartSelect")));
    values.push(("InputTrigger_Mount", tag("InputTrigger_Mount", "QuickMount")));
    values.push(("InputTrigger_Healing", tag("InputTrigger_Healing", "QuickHeal")));
    values.push(("InputTrigger_ManaHealing", tag("InputTrigger_ManaHealing", "QuickMana")));
    values.push(("InputTrigger_QuickBuff", tag("InputTrigger_QuickBuff", "QuickBuff")));

    *LOCALIZED_INPUTS.lock().unwrap() = Some(LocalizedInputs {
        npc_type_names,
        evil_stone_key,
        armor_key,
        trash_key,
        trigger_keys: trigger_selectors,
    });

    let mut m = manager().lock().unwrap();
    for (key, value) in values {
        m.set_substitution(key, value);
    }
    for key in unset {
        m.remove_substitution(key);
    }
}

/// The two `NPC.GetFirstNPCNameOrNull` (`NPC.cs:7442-7452`) outcomes: a given
/// name (a plain string, culture-independent) or an unnamed NPC's `TypeName`
/// (`Lang.GetNPCNameValue`, `NPC.cs:6758`), which re-resolves in the active
/// culture on a language switch (AUDIT-3 c0692).
enum FirstNpcName {
    Given(String),
    Type(i32),
}

/// `NPC.GetFirstNPCNameOrNull` (`NPC.cs:7442-7452`): the `GivenOrTypeName`
/// (`NPC.cs:6774-6784`) of the first active NPC whose type matches `npc_type`,
/// or `None`. An unnamed NPC answers its `TypeName` =
/// `Lang.GetNPCNameValue(netID)` (`NPC.cs:6758`), not an empty string.
fn first_npc_name(app: &crate::app::App, npc_type: i32) -> Option<FirstNpcName> {
    app.npcs.iter().find_map(|n| {
        if n.hp > 0 && n.kind.net_id() == npc_type {
            if n.given_name.is_empty() {
                Some(FirstNpcName::Type(n.kind.net_id()))
            } else {
                Some(FirstNpcName::Given(n.given_name.clone()))
            }
        } else {
            None
        }
    })
}

#[cfg(test)]
mod s1_l12b_tests {
    use super::*;

    /// A headless App for the producer tests (the flow tests' harness), with
    /// the shipped English resources loaded so the localized-text producers
    /// (`Controls.*`, `Key.*`, `Misc.Ebonstone`, `NPCName.*`) answer.
    fn app() -> crate::app::App {
        init(GameCulture::English);
        crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![])
    }

    fn sub(name: &str) -> Option<Substitution> {
        manager().lock().unwrap().substitution(name)
    }

    #[test]
    fn global_substitutions_resolve_world_player_and_npc_tokens() {
        // `Lang.InitGlobalSubstitutions` (`Lang.cs:100-151`, S1-L-12b): the
        // manager must resolve key global tokens once their values are set.
        let mut m = LanguageManager::new();
        m.add_source(
            "Terraria.Localization.Content.en-US.Game.json",
            r#"{"Game":{"World":"World {WorldName}","Day":"{Day}","Rain":"{Rain}","Guide":"{Guide}"}}"#,
        );
        m.set_language(GameCulture::English);
        m.set_substitution("WorldName", Substitution::Text("Terra".into()));
        m.set_substitution("Day", Substitution::Bool(true));
        m.set_substitution("Rain", Substitution::Bool(false));
        m.set_substitution("Guide", Substitution::Text("Andrew".into()));
        assert_eq!(m.get_text_value("Game.World"), "World Terra");
        assert_eq!(m.get_text_value("Game.Day"), "True");
        assert_eq!(m.get_text_value("Game.Rain"), "False");
        assert_eq!(m.get_text_value("Game.Guide"), "Andrew");
    }

    /// `Lang.cs:102-123,139-140` — the 24 NPC producers answer
    /// `NPC.GetFirstNPCNameOrNull` (`NPC.cs:7442-7452`): the first active NPC's
    /// `GivenOrTypeName` (`NPC.cs:6774-6784`), unset when none exists.
    #[test]
    fn npc_producers_answer_given_or_type_name() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        refresh_global_substitutions(&a);
        // No Guide alive: the producer is null-equivalent (unset).
        assert_eq!(sub("Guide"), None);
        // An unnamed Guide answers its TypeName (`Lang.GetNPCNameValue(22)`,
        // `NPC.cs:6758`).
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 100.0, 200.0, 1, 0.0);
        guide.given_name = String::new();
        a.npcs.push(guide);
        refresh_global_substitutions(&a);
        assert_eq!(sub("Guide"), Some(Substitution::Text("Guide".into())));
        // A given name wins over the type name.
        a.npcs[0].given_name = "Andrew".into();
        refresh_global_substitutions(&a);
        assert_eq!(sub("Guide"), Some(Substitution::Text("Andrew".into())));
        // A dead NPC (`active == false`) is skipped — the producer goes unset.
        a.npcs[0].hp = 0;
        refresh_global_substitutions(&a);
        assert_eq!(sub("Guide"), None);
    }

    /// `Lang.cs:124-135` — the world name and the event flags.
    #[test]
    fn world_and_event_flag_producers_read_the_world() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.world.name = "Terra".into();
        a.world.day_time = true;
        a.world.blood_moon = true;
        a.world.eclipse = false;
        a.world.downed_moon_lord = true;
        a.world.downed_golem = false;
        a.world.downed_frost = true;
        a.world.downed_martians = false;
        a.world.hard_mode = true;
        refresh_global_substitutions(&a);
        assert_eq!(sub("WorldName"), Some(Substitution::Text("Terra".into())));
        assert_eq!(sub("Day"), Some(Substitution::Bool(true)));
        assert_eq!(sub("BloodMoon"), Some(Substitution::Bool(true)));
        assert_eq!(sub("Eclipse"), Some(Substitution::Bool(false)));
        assert_eq!(sub("MoonLordDefeated"), Some(Substitution::Bool(true)));
        assert_eq!(sub("GolemDefeated"), Some(Substitution::Bool(false)));
        assert_eq!(sub("FrostLegionDefeated"), Some(Substitution::Bool(true)));
        assert_eq!(sub("MartiansDefeated"), Some(Substitution::Bool(false)));
        assert_eq!(sub("HardMode"), Some(Substitution::Bool(true)));
        // Every event-boss downed flag (`Lang.cs:130,133,134`) reads its live
        // world field; the fresh test world leaves them false (S1-D-3 W-9),
        // so they answer false here and follow the field when it is set.
        assert_eq!(sub("DukeFishronDefeated"), Some(Substitution::Bool(false)));
        assert_eq!(sub("PumpkingDefeated"), Some(Substitution::Bool(false)));
        assert_eq!(sub("IceQueenDefeated"), Some(Substitution::Bool(false)));
        a.world.downed_fishron = true;
        a.world.downed_halloween_king = true;
        a.world.downed_christmas_ice_queen = true;
        refresh_global_substitutions(&a);
        assert_eq!(sub("DukeFishronDefeated"), Some(Substitution::Bool(true)));
        assert_eq!(sub("PumpkingDefeated"), Some(Substitution::Bool(true)));
        assert_eq!(sub("IceQueenDefeated"), Some(Substitution::Bool(true)));
    }

    /// `Lang.cs:136` — `Homeless` = `talkNPC >= 0 && npc[talkNPC].homeless`
    /// (A08-0245): the distinct `Npc::homeless` flag, not `home == None`.
    #[test]
    fn a08_0245_homeless_producer_follows_the_talk_npc_flag() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        refresh_global_substitutions(&a);
        assert_eq!(sub("Homeless"), Some(Substitution::Bool(false)));
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 100.0, 200.0, 1, 0.0);
        guide.home = Some((10, 20));
        a.npcs.push(guide);
        a.talk_npc = Some(0);
        refresh_global_substitutions(&a);
        assert_eq!(sub("Homeless"), Some(Substitution::Bool(false)));
        // A fresh/talked NPC with no home tile is NOT homeless (`npc.rs:4065-4069`).
        a.npcs[0].home = None;
        refresh_global_substitutions(&a);
        assert_eq!(sub("Homeless"), Some(Substitution::Bool(false)));
        // The flag alone flips `{Homeless}` (a stale home pair does not matter).
        a.npcs[0].homeless = true;
        refresh_global_substitutions(&a);
        assert_eq!(sub("Homeless"), Some(Substitution::Bool(true)));
        a.npcs[0].home = Some((10, 20));
        refresh_global_substitutions(&a);
        assert_eq!(sub("Homeless"), Some(Substitution::Bool(true)));
    }

    /// `Lang.cs:137-138` — `InventoryKey` = `Main.cInv` (the live bind) and
    /// `PlayerName` = the local player's name.
    #[test]
    fn inventory_key_and_player_name_producers() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.player_name = "Belsin".into();
        a.settings.keybinds[crate::input_map::Action::Inventory.index()] = "I".into();
        refresh_global_substitutions(&a);
        assert_eq!(sub("InventoryKey"), Some(Substitution::Text("I".into())));
        assert_eq!(sub("PlayerName"), Some(Substitution::Text("Belsin".into())));
    }

    /// `Lang.cs:141-144` — `Rain`, `Graveyard`, the angler quest count and the
    /// PVE death count read the live state.
    #[test]
    fn rain_graveyard_and_player_counter_producers() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.scene_metrics.zone_graveyard = true;
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        p.angler_quests_finished = 7;
        p.deaths_pve = 3;
        a.player = Some(p);
        refresh_global_substitutions(&a);
        assert_eq!(sub("Rain"), Some(Substitution::Bool(a.rain.is_raining())));
        assert_eq!(sub("Graveyard"), Some(Substitution::Bool(true)));
        assert_eq!(sub("AnglerCompletedQuestsCount"), Some(Substitution::Int(7)));
        assert_eq!(sub("TotalDeathsCount"), Some(Substitution::Int(3)));
        // No player: both counters answer 0 (`Main.LocalPlayer` absent).
        a.player = None;
        refresh_global_substitutions(&a);
        assert_eq!(sub("AnglerCompletedQuestsCount"), Some(Substitution::Int(0)));
        assert_eq!(sub("TotalDeathsCount"), Some(Substitution::Int(0)));
    }

    /// `Lang.cs:146-165` — the input trigger tags read the keyboard profile
    /// (`PlayerInput.cs:1977-1984`): bound rows answer the live bind, the mouse
    /// triggers localize (`LocalizeKey`, `PlayerInput.cs:1986-1997`), unbound
    /// triggers answer "" (`GenerateRawInputList`'s empty-list arm,
    /// `PlayerInput.cs:2013-2018`).
    #[test]
    fn input_trigger_producers_read_the_live_binds() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.settings.keybinds[crate::input_map::Action::QuickHeal.index()] = "F".into();
        refresh_global_substitutions(&a);
        assert_eq!(sub("InputTrigger_Healing"), Some(Substitution::Text("F".into())));
        assert_eq!(sub("InputTrigger_ManaHealing"), Some(Substitution::Text("J".into())));
        assert_eq!(sub("InputTrigger_QuickBuff"), Some(Substitution::Text("B".into())));
        assert_eq!(sub("InputTrigger_Mount"), Some(Substitution::Text("R".into())));
        assert_eq!(sub("InputTriggerUI_BuildFromInventory"), Some(Substitution::Text("R".into())));
        assert_eq!(sub("InputTrigger_Grapple"), Some(Substitution::Text("E".into())));
        assert_eq!(sub("InputTrigger_QuickEquip"), Some(Substitution::Text("E".into())));
        assert_eq!(sub("InputTrigger_Jump"), Some(Substitution::Text("Space".into())));
        assert_eq!(sub("InputTrigger_SmartCursor"), Some(Substitution::Text("LeftControl".into())));
        assert_eq!(sub("InputTrigger_SmartSelect"), Some(Substitution::Text("LeftShift".into())));
        // The mouse triggers localize through `Controls.LeftClick/RightClick`.
        assert_eq!(sub("InputTrigger_UseOrAttack"), Some(Substitution::Text("Left Click".into())));
        assert_eq!(sub("InputTrigger_InteractWithTile"), Some(Substitution::Text("Right Click".into())));
        assert_eq!(sub("InputTrigger_InteractWithTileUI"), Some(Substitution::Text("Right Click".into())));
        assert_eq!(sub("InputTrigger_ToggleOrOpen"), Some(Substitution::Text("Right Click".into())));
        // Unbound on the keyboard preset (`PlayerInput.cs:2088-2127`).
        assert_eq!(sub("InputTrigger_LockOn"), Some(Substitution::Text(String::new())));
        assert_eq!(sub("InputTrigger_RadialQuickbar"), Some(Substitution::Text(String::new())));
        assert_eq!(sub("InputTrigger_RadialHotbar"), Some(Substitution::Text(String::new())));
    }

    /// `Lang.cs:147-149` — the trash/favorite UI rows read the live options.
    #[test]
    fn trash_and_favorite_ui_producers_read_the_options() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        // Defaults: quick trash enabled (`ItemSlot.cs:30`), left-shift trash
        // disabled (`ItemSlot.cs:28`) -> the Control label ("Ctrl").
        refresh_global_substitutions(&a);
        assert_eq!(sub("InputTriggerUI_TrashEnabled"), Some(Substitution::Bool(true)));
        assert_eq!(sub("InputTriggerUI_Trash"), Some(Substitution::Text("Ctrl".into())));
        a.settings.quick_trash = true;
        a.settings.disable_left_shift_trash = false;
        refresh_global_substitutions(&a);
        assert_eq!(sub("InputTriggerUI_TrashEnabled"), Some(Substitution::Bool(false)));
        assert_eq!(sub("InputTriggerUI_Trash"), Some(Substitution::Text("Shift".into())));
        // `Main.FavoriteKey.ToString()` = "LeftAlt" — the C# static seed
        // (`Main.cs:2189,2245`); the `KeyFavoriteModifier` config key
        // (`Main.cs:4616-4619`) feeds `settings.favorite_key`.
        assert_eq!(sub("InputTriggerUI_FavoriteItem"), Some(Substitution::Text("LeftAlt".into())));
        a.settings.favorite_key = "F".into();
        refresh_global_substitutions(&a);
        assert_eq!(sub("InputTriggerUI_FavoriteItem"), Some(Substitution::Text("F".into())));
    }

    /// `Lang.cs:145,166` — `WorldEvilStone` (the live world evil type,
    /// W4-g69 doc-sweep) and `ToggleArmorSetBonusKey` (the reversed-up/down
    /// option).
    #[test]
    fn evil_stone_and_armor_key_producers() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        refresh_global_substitutions(&a);
        assert_eq!(sub("WorldEvilStone"), Some(Substitution::Text("Ebonstone".into())));
        assert_eq!(sub("ToggleArmorSetBonusKey"), Some(Substitution::Text("DOWN".into())));
        a.settings.reversed_armor_bonuses = true;
        refresh_global_substitutions(&a);
        assert_eq!(sub("ToggleArmorSetBonusKey"), Some(Substitution::Text("UP".into())));
        // `Lang.cs:145`: a crimson world reads Crimstone.
        a.world.crimson = true;
        refresh_global_substitutions(&a);
        assert_eq!(sub("WorldEvilStone"), Some(Substitution::Text("Crimstone".into())));
    }

    /// AUDIT-3 c0692 — the C# global substitutions are lazy `Func<object>`
    /// producers invoked on every read (`Lang.cs:86-98`, `LocalizedText.cs:21`),
    /// so a language switch is visible immediately. The port's per-frame
    /// snapshot is re-resolved for the culture-derived rows by [`set_language`]
    /// from the last refresh's [`LocalizedInputs`]; `{WorldEvilStone}`,
    /// `{ToggleArmorSetBonusKey}`, `{InputTriggerUI_Trash}`, the `Controls.*`
    /// trigger tags and the unnamed-NPC `{Name}` rows follow the new culture
    /// without waiting for another `frame_head` refresh.
    #[test]
    fn c0692_set_language_re_resolves_the_culture_derived_globals() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.world.crimson = false;
        a.settings.reversed_armor_bonuses = false;
        a.settings.disable_left_shift_trash = true;
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 100.0, 200.0, 1, 0.0);
        guide.given_name = String::new();
        a.npcs.push(guide);
        refresh_global_substitutions(&a);
        let en_evil = sub("WorldEvilStone").unwrap();
        let en_armor = sub("ToggleArmorSetBonusKey").unwrap();
        let en_guide = sub("Guide").unwrap();
        set_language(GameCulture::Russian);
        assert_eq!(
            sub("WorldEvilStone"),
            Some(Substitution::Text(text("Misc.Ebonstone")))
        );
        assert_ne!(sub("WorldEvilStone").unwrap(), en_evil);
        assert_eq!(
            sub("ToggleArmorSetBonusKey"),
            Some(Substitution::Text(text("Key.DOWN")))
        );
        assert_ne!(sub("ToggleArmorSetBonusKey").unwrap(), en_armor);
        assert_eq!(
            sub("InputTriggerUI_Trash"),
            Some(Substitution::Text(text("Controls.Control")))
        );
        assert_eq!(
            sub("InputTrigger_UseOrAttack"),
            Some(Substitution::Text(text("Controls.LeftClick")))
        );
        assert_eq!(
            sub("InputTrigger_InteractWithTile"),
            Some(Substitution::Text(text("Controls.RightClick")))
        );
        assert_eq!(
            sub("InputTrigger_InteractWithTileUI"),
            Some(Substitution::Text(text("Controls.RightClick")))
        );
        assert_eq!(
            sub("InputTrigger_ToggleOrOpen"),
            Some(Substitution::Text(text("Controls.RightClick")))
        );
        assert_eq!(
            sub("Guide"),
            Some(Substitution::Text(text("NPCName.Guide")))
        );
        assert_ne!(sub("Guide").unwrap(), en_guide);
        // Culture-independent rows keep their values across the switch.
        assert_eq!(sub("Homeless"), Some(Substitution::Bool(false)));
        // Switching back re-resolves the rows in English again.
        set_language(GameCulture::English);
        assert_eq!(
            sub("WorldEvilStone"),
            Some(Substitution::Text("Ebonstone".into()))
        );
        assert_eq!(
            sub("InputTrigger_UseOrAttack"),
            Some(Substitution::Text("Left Click".into()))
        );
        assert_eq!(sub("Guide"), Some(Substitution::Text("Guide".into())));
    }

    /// The refresh covers all 65 producers (`Lang.cs:102-166`): every non-NPC
    /// key is set after one pass over an empty world (the NPC keys stay unset
    /// until their NPC exists — the null-producer equivalent).
    #[test]
    fn the_refresh_covers_all_65_producers() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let a = app();
        refresh_global_substitutions(&a);
        const NON_NPC: &[&str] = &[
            "WorldName", "Day", "BloodMoon", "Eclipse", "MoonLordDefeated",
            "GolemDefeated", "DukeFishronDefeated", "FrostLegionDefeated",
            "MartiansDefeated", "PumpkingDefeated", "IceQueenDefeated", "HardMode",
            "Homeless", "InventoryKey", "PlayerName", "Rain", "Graveyard",
            "AnglerCompletedQuestsCount", "TotalDeathsCount", "WorldEvilStone",
            "InputTriggerUI_BuildFromInventory", "InputTriggerUI_TrashEnabled",
            "InputTriggerUI_Trash", "InputTriggerUI_FavoriteItem",
            "InputTrigger_QuickEquip", "InputTrigger_Grapple", "InputTrigger_LockOn",
            "InputTrigger_RadialQuickbar", "InputTrigger_RadialHotbar",
            "InputTrigger_SmartCursor", "InputTrigger_UseOrAttack", "InputTrigger_Jump",
            "InputTrigger_InteractWithTile", "InputTrigger_InteractWithTileUI",
            "InputTrigger_ToggleOrOpen", "InputTrigger_SmartSelect", "InputTrigger_Mount",
            "InputTrigger_Healing", "InputTrigger_ManaHealing", "InputTrigger_QuickBuff",
            "ToggleArmorSetBonusKey",
        ];
        assert_eq!(NON_NPC.len(), 41); // 65 - the 24 NPC-name producers
        for key in NON_NPC {
            assert!(sub(key).is_some(), "{key} must be set by the refresh");
        }
    }

    /// The token pipeline end-to-end (S1-L-12b): the shared resolution fn
    /// `text()` renders the shipped `{PlayerName}`/`{WorldName}` rows with the
    /// refreshed live values instead of the literal tokens — `LegacyDialog.15`
    /// ("...Right? {PlayerName}?") and `.337` ("{Angler} wants YOU as the
    /// official {WorldName} errand monkey!").
    #[test]
    fn the_shared_text_fn_renders_the_global_tokens() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.player_name = "Belsin".into();
        a.world.name = "Terra".into();
        let mut angler = crate::npc::Npc::new(crate::npc::NpcKind::Angler, 100.0, 200.0, 1, 0.0);
        angler.given_name = "Finn".into();
        a.npcs.push(angler);
        refresh_global_substitutions(&a);
        let d15 = text("LegacyDialog.15");
        assert!(d15.ends_with("Belsin?"), "got {d15:?}");
        assert!(!d15.contains("{PlayerName}"));
        assert_eq!(
            text("LegacyDialog.337"),
            "Finn wants YOU as the official Terra errand monkey!"
        );
        // The 12-culture fallback is preserved: switching to Russian reloads
        // fallback-then-target and the SAME tokens render through the
        // culture's own row (`ReloadLanguage`, LanguageManager.cs:101-116).
        set_language(GameCulture::Russian);
        let ru = text("LegacyDialog.337");
        assert!(ru.contains("Finn") && ru.contains("Terra"), "got {ru:?}");
        assert!(!ru.contains("{WorldName}") && !ru.contains("{Angler}"));
        set_language(GameCulture::English);
    }

    /// `LocalizedText.ConditionsMet` / `GetValueIfConditionsMet`
    /// (`LocalizedText.cs:35-45,70-78`) against the live substitution table:
    /// the shipped conditional rows gate on the refreshed flags —
    /// `BartenderChatter.Chatter_16` (`{?BloodMoon}`), `PrincessChatter.Chatter_9`
    /// (`{?IceQueenDefeated}`, the live `world.downed_christmas_ice_queen` flag,
    /// `Lang.cs:134`) and
    /// `LoadingTips_Keyboard.2` (`{?InputTriggerUI_TrashEnabled}` +
    /// `{InputTriggerUI_Trash}`).
    #[test]
    fn the_condition_gate_reads_the_live_substitutions() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut a = app();
        a.world.blood_moon = false;
        refresh_global_substitutions(&a);
        assert!(!conditions_met("BartenderChatter.Chatter_16"));
        assert_eq!(value_if_conditions_met("BartenderChatter.Chatter_16"), None);
        // `IceQueenDefeated` reads the live `world.downed_christmas_ice_queen`
        // flag (`Lang.cs:134`), so the princess's ice-queen line gates on it.
        assert!(!conditions_met("PrincessChatter.Chatter_9"));
        a.world.downed_christmas_ice_queen = true;
        refresh_global_substitutions(&a);
        assert!(conditions_met("PrincessChatter.Chatter_9"));
        a.world.downed_christmas_ice_queen = false;
        refresh_global_substitutions(&a);
        assert!(!conditions_met("PrincessChatter.Chatter_9"));
        // Quick trash enabled by default -> the trash tip passes and formats
        // its `{InputTriggerUI_Trash}` variable ("Ctrl").
        assert!(conditions_met("LoadingTips_Keyboard.2"));
        let tip = value_if_conditions_met("LoadingTips_Keyboard.2").unwrap();
        assert!(tip.contains("Ctrl"), "got {tip:?}");
        assert!(!tip.contains('{'));
        a.world.blood_moon = true;
        a.settings.quick_trash = true;
        refresh_global_substitutions(&a);
        assert!(conditions_met("BartenderChatter.Chatter_16"));
        assert!(value_if_conditions_met("BartenderChatter.Chatter_16").is_some());
        assert!(!conditions_met("LoadingTips_Keyboard.2"));
        assert_eq!(value_if_conditions_met("LoadingTips_Keyboard.2"), None);
        // A plain row and an unknown key both pass (no tokens).
        assert!(conditions_met("ItemName.DirtBlock"));
        assert!(conditions_met("No.Such.Key"));
    }

    /// W4-g49 `57`'s display consumer — `Lang.GetDryadWorldStatusDialog`
    /// (`Lang.cs:251-310`): the eight status arms + the balance verdict.
    #[test]
    fn w4_g49_dryad_world_status_dialog_arms_and_verdicts() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let _a = app();
        // All three > 0 → WorldStatusAll; g*1.2 >= e+b and g*0.8 <= e+b is
        // false here (200*0.8=160 > 150), g >= e+b → FairyTale.
        let (text, pure) = dryad_world_status_dialog("Terra", 200, 100, 50);
        assert!(!pure);
        assert!(text.contains("200% hallow"), "{text}");
        assert!(text.contains("fairy tale"), "{text}");
        // The pure arm returns early with the flag set.
        let (text, pure) = dryad_world_status_dialog("Terra", 0, 0, 0);
        assert!(pure, "0/0/0 is entirely pure (`:287`)");
        assert!(text.contains("completely pure"), "{text}");
        // Corrupt-only → WorldStatusCorrupt; e+b=3 <= 5 → Close.
        let (text, pure) = dryad_world_status_dialog("Terra", 0, 3, 0);
        assert!(!pure);
        assert!(text.contains("3% corrupt"), "{text}");
        assert!(text.contains("so close"), "{text}");
        // Balanced: g=10, e+b=10 → 10*1.2=12 >= 10 and 10*0.8=8 <= 10.
        let (text, _) = dryad_world_status_dialog("Terra", 10, 10, 0);
        assert!(text.contains("in balance"), "{text}");
        // Grim: e+b > g+20 (g=0, e=30).
        let (text, _) = dryad_world_status_dialog("Terra", 0, 30, 0);
        assert!(text.contains("grim"), "{text}");
        // Work: e+b=10, g=0 → not grim (10 <= 20), not close (10 > 5).
        let (text, _) = dryad_world_status_dialog("Terra", 0, 10, 0);
        assert!(text.contains("lot of work"), "{text}");
    }
}

#[cfg(test)]
mod s1_l12c_tests {
    use super::*;

    #[test]
    fn resource_registration_follows_the_csharp_manifest_order() {
        // `lang::init` must register `Terraria.Localization.Content.*.json`
        // in the C# MANIFEST order (`Terraria.csproj:133-219` —
        // `GetManifestResourceNames` preserves declaration order,
        // `LanguageManager.cs:85-89`), NOT `read_dir` order and NOT a blanket
        // alphabetical sort: en-US declares Items FIRST (`csproj:135`) while
        // de-DE declares base first (`:133`), and `BuffDescription` spans
        // Game+Items so `IndexedFromCategory` index 0 differs per culture
        // (S1-L-12c, re-pinned by `task/W4-c23-lang-fsorder-npcnames`).
        let mut names = vec![
            "Terraria.Localization.Content.en-US.Town.json",
            "Terraria.Localization.Content.en-US.Game.json",
            "Terraria.Localization.Content.en-US.json",
            "Terraria.Localization.Content.en-US.Items.json",
            "Terraria.Localization.Content.de-DE.Game.json",
            "Terraria.Localization.Content.de-DE.Items.json",
            "Terraria.Localization.Content.de-DE.json",
        ];
        names.sort_by_cached_key(|n| manifest_rank(n));
        assert_eq!(
            names,
            vec![
                // de-DE (`csproj:133` base, `:152` Items, `:188` Game) …
                "Terraria.Localization.Content.de-DE.json",
                "Terraria.Localization.Content.de-DE.Items.json",
                "Terraria.Localization.Content.de-DE.Game.json",
                // … then en-US (`csproj:135` Items, `:136` base, `:137`
                // Town, `:187` Game).
                "Terraria.Localization.Content.en-US.Items.json",
                "Terraria.Localization.Content.en-US.json",
                "Terraria.Localization.Content.en-US.Town.json",
                "Terraria.Localization.Content.en-US.Game.json",
            ]
        );
        // An unknown culture sorts last (the total-order tail), never first.
        assert!(
            manifest_rank("Terraria.Localization.Content.xx-XX.json")
                > manifest_rank("Terraria.Localization.Content.zh-Hant.Town.json")
        );
    }

    /// AUDIT-3 c0690: the repo layout puts `decompiled/` beside `assets/`,
    /// not inside it: `<repo>/assets/Content` → `<repo>/decompiled`.
    #[test]
    fn source_dirs_probe_the_repo_root_decompiled() {
        let content = std::path::Path::new("repo").join("assets").join("Content");
        assert_eq!(
            content_decompiled_root(&content),
            Some(std::path::Path::new("repo").join("decompiled"))
        );
        assert_ne!(
            content_decompiled_root(&content),
            Some(std::path::Path::new("repo").join("assets").join("decompiled"))
        );
    }

    /// AUDIT-3 c0691: an empty first scan sets the active culture; a later
    /// init that registers sources must force a reload or the texts stay on
    /// their keys (`set_language` no-ops for the same culture,
    /// `LanguageManager.cs:93-101`).
    #[test]
    fn reinit_after_an_empty_scan_loads_the_new_sources() {
        let mut m = LanguageManager::new();
        m.set_language(GameCulture::English);
        assert_eq!(m.get_text_value("A.K"), "A.K");
        m.add_source(
            "Terraria.Localization.Content.en-US.json",
            r#"{"A":{"K":"late"}}"#,
        );
        apply_init_culture(&mut m, GameCulture::English, 1);
        assert_eq!(m.get_text_value("A.K"), "late");
    }

    /// A08-0244 — `LanguageManager.LoadFilesForCulture`
    /// (`LanguageManager.cs:139-155`): an unreadable resource logs "Failed to
    /// load language file" and breaks out of THAT culture's remaining files;
    /// other cultures still register every file.
    #[test]
    fn a08_0244_unreadable_resource_stops_the_cultures_remaining_files() {
        let dir = std::env::temp_dir().join(format!("tr_lang_a08_0244_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let items = dir.join("Terraria.Localization.Content.en-US.Items.json");
        if std::fs::write(&items, r#"{"A":{"K":"items"}}"#).is_err() {
            return; // no writable temp dir: nothing to verify here
        }
        let base = dir.join("Terraria.Localization.Content.en-US.json");
        std::fs::write(&base, r#"{"A":{"K":"base"}}"#).unwrap();
        let game = dir.join("Terraria.Localization.Content.en-US.Game.json");
        std::fs::write(&game, r#"{"A":{"K":"game"}}"#).unwrap();
        let de = dir.join("Terraria.Localization.Content.de-DE.json");
        std::fs::write(&de, r#"{"A":{"K":"de"}}"#).unwrap();
        // en-US declares Items first, then base, ... then Game; remove the
        // Items file (the first en-US manifest row) so the read fails.
        let missing = dir.join("Terraria.Localization.Content.en-US.Items.json");
        let _ = std::fs::remove_file(&missing);
        let mut candidates = vec![
            ("Terraria.Localization.Content.de-DE.json".to_string(), de.clone()),
            (
                "Terraria.Localization.Content.en-US.Items.json".to_string(),
                missing,
            ),
            (
                "Terraria.Localization.Content.en-US.json".to_string(),
                base.clone(),
            ),
            (
                "Terraria.Localization.Content.en-US.Game.json".to_string(),
                game,
            ),
        ];
        candidates.sort_by_cached_key(|(name, _)| manifest_rank(name));
        let loaded = read_culture_resources(candidates);
        let names: Vec<&str> = loaded.iter().map(|(n, _)| n.as_str()).collect();
        // The failing Items file stops base + Game of en-US (its remaining
        // manifest rows) while de-DE still registers.
        assert_eq!(
            names,
            vec!["Terraria.Localization.Content.de-DE.json"],
            "one unreadable en-US file drops the rest of en-US only"
        );
        // Same shape when a later file fails: earlier en-US rows stay.
        let items = dir.join("Terraria.Localization.Content.en-US.Items.json");
        std::fs::write(&items, r#"{"A":{"K":"items"}}"#).unwrap();
        let missing_game = dir.join("Terraria.Localization.Content.en-US.Game.json");
        let _ = std::fs::remove_file(&missing_game);
        let mut candidates = vec![
            ("Terraria.Localization.Content.de-DE.json".to_string(), de),
            (
                "Terraria.Localization.Content.en-US.Items.json".to_string(),
                items,
            ),
            ("Terraria.Localization.Content.en-US.json".to_string(), base),
            (
                "Terraria.Localization.Content.en-US.Game.json".to_string(),
                missing_game,
            ),
        ];
        candidates.sort_by_cached_key(|(name, _)| manifest_rank(name));
        let loaded = read_culture_resources(candidates);
        let names: Vec<&str> = loaded.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Terraria.Localization.Content.de-DE.json",
                "Terraria.Localization.Content.en-US.Items.json",
                "Terraria.Localization.Content.en-US.json",
            ],
            "the failing Game file keeps the earlier en-US rows"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The keyboard profile's key list for one trigger
/// (`PlayerInput.CurrentProfile.InputModes[InputMode.Keyboard].KeyStatus`).
/// The port stores the gameplay binds as the single-key config rows; the
/// trigger mapping is `PlayerInput.ManageVersion_1_3`'s table
/// (`PlayerInput.cs:820-856`, table `:823-845`). The mouse triggers carry the
/// preset's `Mouse1`/`Mouse2` (`PlayerInput.cs:2089-2090`); `LockOn`,
/// `HotbarMinus` and `HotbarPlus` are unbound on the keyboard preset
/// (`PlayerInput.cs:2088-2127` never adds them), so their lists stay empty.
fn trigger_keys(binds: &[String; crate::input_map::BIND_COUNT], trigger: &str) -> Vec<String> {
    use crate::input_map::Action;
    let action = match trigger {
        "MouseLeft" => return vec!["Mouse1".to_string()],
        "MouseRight" => return vec!["Mouse2".to_string()],
        "Jump" => Action::Jump,
        "Grapple" => Action::Hook,
        "SmartSelect" => Action::Torch,
        "SmartCursor" => Action::Smart,
        "QuickMount" => Action::Mount,
        "QuickHeal" => Action::QuickHeal,
        "QuickMana" => Action::QuickMana,
        "QuickBuff" => Action::QuickBuff,
        "Inventory" => Action::Inventory,
        _ => return Vec::new(),
    };
    vec![binds[action.index()].clone()]
}

/// `PlayerInput.LocalizeKey` (`PlayerInput.cs:1986-1997`): only the two mouse
/// keys read localized names; every other key name passes through unchanged.
/// `get_text` resolves a `Controls.*` key (the global manager in the refresh,
/// the locked manager in [`refresh_culture_substitutions`]).
fn localize_key(key: &str, get_text: impl Fn(&str) -> String) -> String {
    match key {
        "Mouse1" => get_text("Controls.LeftClick"),
        "Mouse2" => get_text("Controls.RightClick"),
        _ => key.to_string(),
    }
}

/// `PlayerInput.GenerateRawInputList` (`PlayerInput.cs:2013-2025`): the
/// localized keys joined with "/", or "" for an empty list.
fn generate_raw_input_list(keys: &[String]) -> String {
    keys.iter()
        .map(|k| localize_key(k, text))
        .collect::<Vec<_>>()
        .join("/")
}

/// `Language.ActiveCulture` (the English default until a load happened).
pub fn active_culture() -> GameCulture {
    manager().lock().unwrap().active_culture()
}

/// `Language.Exists(key)` (`Language.cs`): does the active culture carry the
/// key? The bestiary's flavor-text gate reads it (`BestiaryEntry.cs:47`).
pub fn exists(key: &str) -> bool {
    manager().lock().unwrap().exists(key)
}

/// `Language.GetTextValue(key)`: the value with `{Name}` substitutions
/// applied, or the key itself when missing.
pub fn text(key: &str) -> String {
    manager().lock().unwrap().get_text_value(key)
}

/// `LocalizedText.EnglishValue` of `key` — the en-US value recorded while the
/// default culture loaded (`LocalizedText.cs:181`, the fallback half of
/// `EqualsCommand`). `None` when the row is absent from the active culture.
pub fn english_text(key: &str) -> Option<String> {
    let mut m = manager().lock().unwrap();
    if !m.exists(key) {
        return None;
    }
    m.get_text(key).english_value().map(str::to_string)
}

/// `Language.GetTextValue(key, args)` (`LocalizedText.Format`).
pub fn text_args(key: &str, args: &[String]) -> String {
    manager().lock().unwrap().get_text_value_args(key, args)
}

/// A08-0230 — `Language.GetTextValue(key, args)` with `string.Format`'s
/// failure surfaced (`None`): `NetworkText.ToString()` catches the
/// `FormatException` of a malformed placeholder and returns `""`
/// (`NetworkText.cs:146-176`). An absent key returns the key verbatim without
/// formatting (`LanguageManager.cs:494-501`).
pub fn text_args_strict(key: &str, args: &[String]) -> Option<String> {
    let mut m = manager().lock().unwrap();
    if !m.exists(key) {
        return Some(key.to_string());
    }
    let text = m.get_text(key).clone();
    let value = text.value_with(&|name| m.substitution(name));
    tr_core::localization::format_net_strict(&value, args)
}

/// `Language.GetTextValue(key, args)` with boxed typed arguments (C# `int`/
/// `double` callers, e.g. the prefix tooltip's `{0:+0;-#}` rows).
pub fn text_args_values(key: &str, args: &[Substitution]) -> String {
    manager().lock().unwrap().get_text_value_values(key, args)
}

/// `Lang.GetGlobalSubstitution(name)` (`Lang.cs:91-98`, `null` when unset):
/// the fallback `LocalizedText.GetPropertyLookupFunc` uses for a name the
/// caller's object lacks (`LocalizedText.cs:202-206`; A08-0405).
pub(crate) fn substitution(name: &str) -> Option<Substitution> {
    manager().lock().unwrap().substitution(name)
}

/// `LocalizedText.FormatWith(substitutes)` (`ReLogic.Localization`,
/// the `ArmorSetBonus.GetTooltipFor*` callers, `ArmorSetBonus.cs:202-220`):
/// the value with the caller's NAMED substitutions applied. The C# reflects
/// the substitutes object's properties; the port takes the `(name, value)`
/// pairs directly. Names the caller does not supply fall back to the
/// manager's global substitutions (`Lang.GetGlobalSubstitution`) — the
/// wave-D rows carry none, so the fallback is inert for them.
pub fn text_format_with(key: &str, args: &[(&str, Substitution)]) -> String {
    let mut m = manager().lock().unwrap();
    // Clone out of the map so the lookup closure can re-borrow the manager
    // for the global-substitution fallback.
    let text = m.get_text(key).clone();
    text.value_with(&|name| {
        args.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
            .or_else(|| m.substitution(name))
    })
}

/// `Language.GetText(key).ConditionsMet` (`LocalizedText.cs:35-45`,
/// S1-L-12b): does the row's `{?Name}`/`{!Name}` gate pass against the live
/// global substitutions? A row without tokens (or an unknown key, whose
/// placeholder carries none) answers true. The loading tips' reroll loop
/// (`GameTipsProvider.cs:37-49`) and `Lang.CreateDialogFilter`'s default
/// (`Lang.cs:453-456`) are the C# consumers.
pub fn conditions_met(key: &str) -> bool {
    let mut m = manager().lock().unwrap();
    let text = m.get_text(key).clone();
    text.conditions_met(&|name| m.substitution(name))
}

/// `Language.GetText(key).GetValueIfConditionsMet(out text)`
/// (`LocalizedText.cs:70-78`, S1-L-12b): `Some(formatted)` when every
/// condition and variable of the row resolves through the global
/// substitutions; `None` when the gate fails (the caller keeps its previous
/// text — the Guide's help-text gate, `Main.cs:40321`).
pub fn value_if_conditions_met(key: &str) -> Option<String> {
    let mut m = manager().lock().unwrap();
    let text = m.get_text(key).clone();
    text.value_if_conditions_met(&|name| m.substitution(name))
}

/// `Language.GetTextValue("GameUI.<name>", args)` — the `GameUI` category
/// rows the tooltip prints (`Main.cs:21208-21219`'s fishing rows).
pub fn game_ui_fmt(key: &str, value: i32) -> String {
    text_args_values(
        &format!("GameUI.{key}"),
        &[Substitution::Int(i64::from(value))],
    )
}

/// `Language.GetTextValue("GameUI.<name>")` — the `GameUI` rows without an
/// argument (the tooltip's `BaitRequired`, `Main.cs:21212`).
pub fn game_ui(key: &str) -> String {
    text(&format!("GameUI.{key}"))
}

/// `Language.GetTextValue("CommonItemTooltip.<name>")` — the tooltip's item
/// rows (`Main.cs:21286-21296`).
pub fn common_item_tooltip(key: &str) -> String {
    text(&format!("CommonItemTooltip.{key}"))
}

/// `Language.GetTextValue("CommonItemTooltip.<name>", value)` — the same rows
/// with their numeric argument (the life / mana / mana-cost rows; the C#
/// boxes an `int`, so `{0:+0;-#}` on the prefix rows formats the sign).
pub fn common_item_tooltip_fmt(key: &str, value: i32) -> String {
    text_args_values(
        &format!("CommonItemTooltip.{key}"),
        &[Substitution::Int(i64::from(value))],
    )
}

/// `Lang.GetPrefixedItemName(id, prefixType)` (`Lang.cs:225-239`): the
/// prefix's name + the item's name through the `CombineFormat.Prefix` format
/// ("{PrefixName} {ItemName}", `Lang.cs:75`). `Item.AffixName`
/// (`Item.cs:1189-1196`) falls back to the plain name when the prefix is 0.
pub fn prefixed_item_name(id: u16, prefix: u16) -> String {
    if prefix == 0 {
        return item_name(id);
    }
    let base_prefix_name = prefix_name(prefix as i32);
    if base_prefix_name.is_empty() {
        return item_name(id);
    }
    // `Lang.cs:230-233`: `Language.TryGetVariation(itemName.Key, "Gender")`
    // then `TryGetVariation(prefix.Key, genderVariant)` picks the gendered
    // prefix row. The base row is the fallback.
    let prefix_name = item_const_name(id)
        .and_then(|name| variation(&format!("ItemName.{name}"), "Gender"))
        .and_then(|gender| {
            prefix_const_name(prefix as i32)
                .and_then(|name| variation(&format!("Prefix.{name}"), &gender))
        })
        .unwrap_or(base_prefix_name);
    let format = text("CombineFormat.Prefix");
    if format == "CombineFormat.Prefix" {
        return format!("{prefix_name} {}", item_name(id));
    }
    format
        .replace("{PrefixName}", &prefix_name)
        .replace("{ItemName}", &item_name(id))
}

/// `Lang.GetTooltip(itemId)` (`Lang.cs:193-196`) + `ItemTooltip.Lines`
/// (`ItemTooltip.cs:21-32,66-81`): the per-item tooltip text from the
/// `ItemTooltip.<ItemID const name>` language key (the cache the C# builds
/// from `ItemID`'s field names, `Lang.cs:568-581`). `None` when the item
/// carries no tooltip text — the `!_text.HasValue` arm (`ItemTooltip.cs:71`,
/// `HasValue` = `EnglishValue != Key`, `LocalizedText.cs:33`) and the
/// `ItemTooltip.None` slot at id 0 (`Lang.cs:570,577` — zero lines,
/// `ItemTooltip.cs:26-28`; W4-c21).
pub fn item_tooltip_text(id: u16) -> Option<String> {
    let Some(name) = crate::itemdata::NAMES.get(id as usize) else {
        return None;
    };
    // The `ItemTooltip.None` slot (`Lang.cs:570,577` fills only `id > 0`):
    // zero lines (`ItemTooltip.cs:26-28`), not one empty line.
    if id == 0 {
        return None;
    }
    let value = item_tooltip(id);
    if value == format!("ItemTooltip.{name}") {
        None
    } else {
        Some(value)
    }
}

/// Test-only: register a language source in the process-global manager (the
/// tooltip's rows read it). The real shipped sources load first when the
/// manager is still empty — otherwise this partial source would become the
/// *only* registered file (`lang::init` early-returns on a non-empty source
/// list) and every later `set_language` reload in the same process would
/// strip the rest of the game's texts down to this fragment.
///
/// **The caller must hold [`test_lock`]** for the whole test (registration +
/// reads): the reload resets every text to its key before re-loading the
/// files, so an unguarded parallel reader would see bare keys mid-reload.
/// The lock is not reentrant, so this helper must not take it itself.
#[cfg(test)]
pub(crate) fn test_register_source(name: &str, text: &str) {
    if manager().lock().unwrap().sources().is_empty() {
        init(GameCulture::English);
    }
    let mut m = manager().lock().unwrap();
    m.add_source(name, text);
    // `set_language` skips the reload when the culture is unchanged — the
    // test needs the fresh source.
    m.reload_language(GameCulture::English);
}

/// Sets one global substitution for a test (`Lang.SetGlobalSubstitution`).
/// The caller must hold [`test_lock`] for the whole test.
#[cfg(test)]
pub(crate) fn test_set_substitution(name: &str, value: impl Into<Substitution>) {
    manager().lock().unwrap().set_substitution(name, value);
}

/// Clears one global substitution for a test (`Lang.RemoveGlobalSubstitution`).
/// The caller must hold [`test_lock`] for the whole test.
#[cfg(test)]
pub(crate) fn test_remove_substitution(name: &str) {
    manager().lock().unwrap().remove_substitution(name);
}

/// `Lang.menu[i].Value` — the key is `LegacyMenu.{i}` (`Lang.cs:510-513`).
pub fn menu(i: usize) -> String {
    text(&format!("LegacyMenu.{i}"))
}

/// `Lang.tip[i].Value` — the tooltip rows; the key is `LegacyTooltip.{i}`
/// (`Lang.cs:526-529`). The item hover text reads them through
/// `MouseText_DrawItemTooltip_GetLinesInfo` (`Main.cs:20757, 21029`).
pub fn tip(i: usize) -> String {
    text(&format!("LegacyTooltip.{i}"))
}

/// `Lang.inter[i].Value` — the interface rows (the tooltip's shop/upgrade
/// lines); the key is `LegacyInterface.{i}` (`Lang.cs:514-517`).
pub fn inter(i: usize) -> String {
    text(&format!("LegacyInterface.{i}"))
}

/// `ItemID.FromNetId(short)` (`ItemID.cs:14598-14652`): the legacy negative
/// item net ids remap to their positive item type; every other value passes
/// through unchanged (`_ => id`).
fn item_id_from_net_id(id: i32) -> i32 {
    match id {
        -24 => 3769,
        -23 => 3768,
        -22 => 3767,
        -21 => 3766,
        -20 => 3765,
        -19 => 3764,
        -48 => 3480,
        -47 => 3481,
        -46 => 3482,
        -45 => 3483,
        -44 => 3484,
        -43 => 3485,
        -42 => 3486,
        -41 => 3487,
        -40 => 3488,
        -39 => 3489,
        -38 => 3490,
        -37 => 3491,
        -36 => 3492,
        -35 => 3493,
        -34 => 3494,
        -33 => 3495,
        -32 => 3496,
        -31 => 3497,
        -30 => 3498,
        -29 => 3499,
        -28 => 3500,
        -27 => 3501,
        -26 => 3502,
        -25 => 3503,
        -18 => 3504,
        -17 => 3505,
        -16 => 3506,
        -15 => 3507,
        -14 => 3508,
        -13 => 3509,
        -12 => 3510,
        -11 => 3511,
        -10 => 3512,
        -9 => 3513,
        -8 => 3514,
        -7 => 3515,
        -6 => 3516,
        -5 => 3517,
        -4 => 3518,
        -3 => 3519,
        -2 => 3520,
        -1 => 3521,
        _ => id,
    }
}

/// `Lang.GetItemName(id)` / `Lang.GetItemNameValue(id)` (`Lang.cs:198-209`,
/// `:220-223`): `ItemName.{const name}`, falling back to the bundled English
/// name only when no localization sources are loaded; with resources loaded a
/// missing key answers the key itself, like `Language.GetText`.
///
/// A negative id remaps through `ItemID.FromNetId((short)id)` first
/// (`Lang.cs:200-203`, e.g. -24 -> 3769): the C# cast to `short` runs before
/// the switch, so an out-of-range negative truncates exactly like the C#
/// unchecked conversion. Id 0 (an empty/air slot) and out-of-range ids both
/// answer the empty string (`LocalizedText.Empty`, `Lang.cs:204-208`; `NAMES`
/// holds exactly `ItemID.Count` = 6196 rows, ids 0..=6195).
pub fn item_name_net(id: i32) -> String {
    let id = if id < 0 {
        item_id_from_net_id(id as i16 as i32)
    } else {
        id
    };
    if id <= 0 {
        return String::new();
    }
    let id = id as usize;
    if id >= crate::itemdata::NAMES.len() {
        return String::new();
    }
    let key = format!("ItemName.{}", crate::itemdata::NAMES[id]);
    let value = text(&key);
    if value == key && manager().lock().unwrap().sources().is_empty() {
        crate::itemdata::ITEMS[id].name.to_string()
    } else {
        value
    }
}

/// `Lang.GetItemNameValue(id)` for the unsigned id space the port's existing
/// callers carry: the non-negative half of [`item_name_net`].
pub fn item_name(id: u16) -> String {
    item_name_net(id as i32)
}

/// `Lang.dialog(i)` (`Lang.cs:170-173`): `LegacyDialog.{i}` — the town NPCs'
/// dialog lines.
pub fn dialog(i: i32) -> String {
    text(&format!("LegacyDialog.{i}"))
}

/// `Lang.GetDryadWorldStatusDialog` (`Lang.cs:251-310`): the Dryad's
/// world-status report — the `WorldGen.tGood/tEvil/tBlood` census percentages
/// (the `57 Unknown57` client store, `MessageBuffer.cs:2716-2718`) turned
/// into the `DryadSpecialText.WorldStatus*` line plus the
/// `WorldDescription*` balance verdict. Returns `(text, worldIsEntirelyPure)`;
/// the pure arm returns early (no verdict suffix, `:286-288`). W4-g49.
pub fn dryad_world_status_dialog(
    world_name: &str,
    t_good: u8,
    t_evil: u8,
    t_blood: u8,
) -> (String, bool) {
    let (g, e, b) = (t_good as i32, t_evil as i32, t_blood as i32);
    let name = world_name.to_string();
    // `:258-291` — the eight status arms, in the C#'s order.
    let line = if g > 0 && e > 0 && b > 0 {
        text_args("DryadSpecialText.WorldStatusAll", &[name, g.to_string(), e.to_string(), b.to_string()])
    } else if g > 0 && e > 0 {
        text_args("DryadSpecialText.WorldStatusHallowCorrupt", &[name, g.to_string(), e.to_string()])
    } else if g > 0 && b > 0 {
        text_args("DryadSpecialText.WorldStatusHallowCrimson", &[name, g.to_string(), b.to_string()])
    } else if e > 0 && b > 0 {
        text_args("DryadSpecialText.WorldStatusCorruptCrimson", &[name, e.to_string(), b.to_string()])
    } else if e > 0 {
        text_args("DryadSpecialText.WorldStatusCorrupt", &[name, e.to_string()])
    } else if b > 0 {
        text_args("DryadSpecialText.WorldStatusCrimson", &[name, b.to_string()])
    } else if g <= 0 {
        // `:284-288` — the pure arm returns early, `worldIsEntirelyPure = true`.
        return (text_args("DryadSpecialText.WorldStatusPure", &[name]), true);
    } else {
        text_args("DryadSpecialText.WorldStatusHallow", &[name, g.to_string()])
    };
    // `:292` — the balance verdict. The C# casts to double for the 1.2/0.8
    // comparisons; the port keeps the f64 maths verbatim.
    let verdict = if (g as f64) * 1.2 >= (e + b) as f64 && (g as f64) * 0.8 <= (e + b) as f64 {
        "DryadSpecialText.WorldDescriptionBalanced"
    } else if g >= e + b {
        "DryadSpecialText.WorldDescriptionFairyTale"
    } else if e + b > g + 20 {
        "DryadSpecialText.WorldDescriptionGrim"
    } else if e + b <= 5 {
        "DryadSpecialText.WorldDescriptionClose"
    } else {
        "DryadSpecialText.WorldDescriptionWork"
    };
    (format!("{line} {}", text(verdict)), false)
}

/// `LanguageManager.GetCategorySize` — the number of entries in a category
/// (the C#'s `Language.FindAll(Lang.CreateDialogFilter(prefix))` length).
pub fn category_size(category: &str) -> usize {
    manager().lock().unwrap().category_size(category)
}

/// `Language.SelectRandom(Lang.CreateDialogFilter(prefix))`
/// (`LanguageManager.cs:404-423`) — a random text from the category; the
/// caller draws the index so the stream stays the caller's.
pub fn random_from_category(category: &str, index: usize) -> String {
    let mut m = manager().lock().unwrap();
    m.random_from_category(category, index)
        .value_with(&|name| m.substitution(name))
}

/// `Language.RandomFromCategory(category).Key` (`LanguageManager.cs:429`): the
/// picked row's key, selected by the caller's index — the `NetworkText.FromKey`
/// input of `Lang.CreateDeathMessage` (`Lang.cs:1070`, A09-0093).
pub fn random_from_category_key(category: &str, index: usize) -> String {
    let mut m = manager().lock().unwrap();
    m.random_from_category(category, index).key().to_string()
}

/// `Lang.GetProjectileName(type).Key` (`Lang.cs:472-479`): the key of the
/// projectile name row, `""` (`LocalizedText.Empty`) for out-of-range ids.
pub fn projectile_name_key(id: i32) -> String {
    if id < 0 || id >= crate::projectile_id::PROJECTILE_COUNT {
        return String::new();
    }
    match crate::projectile_id::PROJECTILE_ID
        .iter()
        .find(|(n, _)| *n as i32 == id)
        .map(|(_, name)| *name)
    {
        Some(name) => format!("ProjectileName.{name}"),
        None => String::new(),
    }
}

/// `Lang.GetItemName(id).Key` (`Lang.cs:198-209`): the `ItemName.{const}`
/// key, remapped through `FromNetId` for negative ids; unknown/zero ids are
/// `LocalizedText.Empty` (`""`) (A09-0093).
pub fn item_name_key(id: i32) -> String {
    let id = if id < 0 {
        item_id_from_net_id(id as i16 as i32)
    } else {
        id
    };
    if id <= 0 {
        return String::new();
    }
    match crate::itemdata::NAMES.get(id as usize) {
        Some(name) => format!("ItemName.{name}"),
        None => String::new(),
    }
}

/// `Language.FindAll(Lang.CreateDialogFilter(prefix, checkConditions))` over a
/// key PREFIX that is not a whole JSON category (`Lang.cs:453-456`'s
/// `key.StartsWith(prefix)`). The grouped-key table only carries the top-level
/// categories, so the sub-category prefixes (`DyeTraderSpecialText.HasPlant`,
/// `AnglerSpecialText.BloodMoonFishing`) resolve through the flat text table
/// instead. The C# `FindAll` walks `_localizedTexts` in insertion (= JSON
/// file) order (`LanguageManager.cs:391-402`); `LanguageManager::find_all`
/// already preserves that order via `text_order`, so no sort here.
///
/// `check_conditions` is the C# filter's optional parameter: its default
/// `true` also requires `text.ConditionsMet` (`Lang.cs:455`), so a conditional
/// row whose `{?Name}` gate fails never joins the pool. Only
/// `RandomWorldName_Composition.` passes `false` (`UIWorldCreation.cs:1011`);
/// the composition `{Adjective}`/`{Location}`/`{Noun}` placeholders are
/// formatting substitutions, not dialog conditions.
///
/// A10-5/LOC-1: the old `keys.sort()` reordered the pool and made every
/// `RandomWorldName_*` pick index a different row than vanilla.
pub fn dialog_prefix_keys(prefix: &str, check_conditions: bool) -> Vec<String> {
    let m = manager().lock().unwrap();
    m.find_all(|k, t| {
        k.starts_with(prefix)
            && (!check_conditions || t.conditions_met(&|name| m.substitution(name)))
    })
    .into_iter()
    .map(|t| t.key().to_string())
    .collect()
}

/// The matching-row count of `Lang.CreateDialogFilter(prefix)`
/// (`Lang.cs:453-456`) — the `num` `SelectRandom` counts before its
/// `Next(num)` (`LanguageManager.cs:406-413`). The prefix carries its
/// trailing dot like the C# callers ("NurseChatter."); the conditional
/// rows (`{?Day}`…) only count while their global substitutions hold.
pub fn dialog_count(prefix: &str) -> usize {
    manager().lock().unwrap().dialog_category_count(prefix)
}

/// `Language.SelectRandom(Lang.CreateDialogFilter(prefix))` with the
/// caller's drawn index — the REVERSE pick (`--num == index`,
/// `LanguageManager.cs:415-421`): index 0 answers the last matching row.
/// "" when nothing matches (`LocalizedText.Empty`, `:422`). The caller
/// must pay the `Next(count)` draw even for count 0 (the C# does,
/// `UnifiedRandom.cs:140`).
pub fn select_dialog(prefix: &str, index: i32) -> String {
    let mut m = manager().lock().unwrap();
    m.select_random_from_dialog(prefix, index)
        .value_with(&|name| m.substitution(name))
}

/// `Language.FindAll(Lang.CreateDialogFilter(prefix))[index].Value` —
/// the FORWARD row the `NPC.GetChat` mixed arms read (`array[num - k]`,
/// `NPC.cs:95303-95305`). "" past the end (`LocalizedText.Empty`).
pub fn dialog_row(prefix: &str, index: usize) -> String {
    let mut m = manager().lock().unwrap();
    m.dialog_row(prefix, index)
        .value_with(&|name| m.substitution(name))
}

/// `GameCulture.FromLegacyId` — the language-menu rows are 1-based legacy ids
/// (`Main.cs:49833, 49867` passes `selectedMenu` straight through).
pub fn culture_from_legacy_id(id: i32) -> GameCulture {
    GameCulture::from_legacy_id(id)
}

// -- The name caches (`Lang.InitializeLegacyLocalization`, `Lang.cs:503-583`) --
//
// The C# fills every name cache by reflecting over the id class and reading
// the key `<Category>.<ConstName>` (`Lang.FillNameCacheArray`,
// `Lang.cs:481-501`), so the constant spelling IS the localization key. The
// const walks live in `lang_tables.rs` (generated) and in the id tables the
// port already carried (`projectile_id.rs`, `prefix_id.rs`, `emotes.rs`,
// `itemdata.rs`).

/// The const name of an id row — the localization key's suffix. The lookup is
/// exact: the C# fills its caches with `Convert.ToInt64` and compares the full
/// id (`Lang.cs:491-495`), never a 16-bit fold, so an id that only matches a
/// truncated row must not resolve (AUDIT-3 c0695).
fn const_name(table: &'static [(i32, &'static str)], id: i32) -> Option<&'static str> {
    table
        .iter()
        .find(|(n, _)| *n == id)
        .map(|(_, name)| *name)
}

/// The `NPCName.*` key for a net id (`Lang.GetNPCName`, `Lang.cs:180-191`):
/// `None` is the C# `LocalizedText.Empty` arm.
///
/// A negative net id walks the negative cache (`Lang.cs:552-567`): the
/// `NPCID.FromNetId` map first, then the twelve explicit slime rows. The
/// positive arm is bounded to `1..NPCID.Count` (697, `NPCID.cs:12465`,
/// `Lang.cs:182`) before the exact const-name lookup (AUDIT-3 c0695).
pub(crate) fn npc_name_key(id: i32) -> Option<String> {
    if id == 0 {
        return None;
    }
    if id < 0 {
        // Unchecked C# arithmetic (`-netID - 1`): wrapping keeps i32::MIN
        // from panicking and lands outside the 65-entry cache, like the C#.
        let index = id.wrapping_neg().wrapping_sub(1) as usize;
        if index >= crate::lang_tables::NPC_NET_ID_MAP.len() {
            return None;
        }
        match NEGATIVE_NPC_NAMES.iter().find(|(i, _)| *i == index) {
            Some((_, name)) => Some(format!("NPCName.{name}")),
            None => {
                let positive = crate::lang_tables::NPC_NET_ID_MAP
                    .get(index)
                    .copied()
                    .unwrap_or(0);
                const_name(crate::lang_tables::NPC_ID, positive)
                    .map(|name| format!("NPCName.{name}"))
            }
        }
    } else if id > 0 && id < crate::npc::NpcKind::CS_ID_COUNT as i32 {
        const_name(crate::lang_tables::NPC_ID, id).map(|name| format!("NPCName.{name}"))
    } else {
        None
    }
}

/// `Lang.GetNPCName(netID)` (`Lang.cs:180-191`): `NPCName.{const name}`,
/// `LocalizedText.Empty` for id 0, a negative id outside the 65-entry cache
/// (`Lang.cs:186`) and any positive id at/over `NPCID.Count` (`Lang.cs:182`,
/// 697). The C# cache index is the full id, not a 16-bit fold (AUDIT-3
/// c0695).
pub fn npc_name(id: i32) -> String {
    match npc_name_key(id) {
        Some(key) => text(&key),
        None => String::new(),
    }
}

/// `Lang.GetNPCNameValue(netID)` (`Lang.cs:175-178`) = `GetNPCName(netID).Value`:
/// a missing `NPCName.*` row answers its key (e.g. `NPCName.None2`), an empty
/// row stays empty and `LocalizedText.Empty` (id 0 / out of the caches)
/// answers "" — no English substitution once resources are loaded (A08-0246).
/// Only the resource-less mode (`sources().is_empty()`) keeps the caller's
/// bundled English name, the [`item_name_net`] pattern. The banner
/// announcement, the bestiary name column and the slime variant names all
/// read this seam.
pub fn npc_name_or(net_id: i32, english: &str) -> String {
    let Some(key) = npc_name_key(net_id) else {
        return if manager().lock().unwrap().sources().is_empty() {
            english.to_string()
        } else {
            String::new()
        };
    };
    let value = text(&key);
    if value == key && manager().lock().unwrap().sources().is_empty() {
        english.to_string()
    } else {
        value
    }
}

/// The twelve explicit negative-name rows (`Lang.cs:556-567`): the slime
/// family and the two rain zombies. `(index, const name)` — the index is
/// `-netId - 1`.
const NEGATIVE_NPC_NAMES: &[(usize, &str)] = &[
    (0, "Slimeling"),
    (1, "Slimer2"),
    (2, "GreenSlime"),
    (3, "Pinky"),
    (4, "BabySlime"),
    (5, "BlackSlime"),
    (6, "PurpleSlime"),
    (7, "RedSlime"),
    (8, "YellowSlime"),
    (9, "JungleSlime"),
    (53, "SmallRainZombie"),
    (54, "BigRainZombie"),
];

/// `Lang.GetBuffName(id)` (`Lang.cs:241-244`): `BuffName.{const name}` —
/// the C# indexes `_buffNameCache[id]` directly, so an id outside
/// `0..BuffID.Count` is out of the cache (the port answers empty rather than
/// throw, the `GetProjectileName` bounds convention — W4-c21).
pub fn buff_name(id: i32) -> String {
    if id < 0 || id as usize >= crate::buffs::BUFF_ID_COUNT {
        return String::new();
    }
    match const_name(crate::lang_tables::BUFF_ID, id) {
        Some(name) => text(&format!("BuffName.{name}")),
        None => String::new(),
    }
}

/// `Lang.GetBuffDescription(id)` (`Lang.cs:246-249`):
/// `BuffDescription.{const name}` — the same cache bounds as
/// [`buff_name`] (W4-c21).
pub fn buff_description(id: i32) -> String {
    if id < 0 || id as usize >= crate::buffs::BUFF_ID_COUNT {
        return String::new();
    }
    match const_name(crate::lang_tables::BUFF_ID, id) {
        Some(name) => text(&format!("BuffDescription.{name}")),
        None => String::new(),
    }
}

/// `Lang.GetEmojiName(id)` (`Lang.cs:211-218`): `EmojiName.{const name}`,
/// bounded by `0..EmoteID.Count` (= 151, the cache length `Lang.cs:71`) —
/// an out-of-range id answers `LocalizedText.Empty` (W4-c21, the
/// `GetProjectileName` bounds convention). The C# leaves a missing entry
/// blank (`leaveMissingEntriesBlank`, `Lang.cs:494`), so an in-cache id with
/// no shipped row answers empty too (the `exists` gate).
pub fn emoji_name(id: i32) -> String {
    if id < 0 || id >= crate::emotes::EMOTE_COUNT {
        return String::new();
    }
    match crate::emotes::EMOTE_NAMES
        .iter()
        .find(|(n, _)| *n == id)
        .map(|(_, name)| *name)
    {
        Some(name) => {
            let key = format!("EmojiName.{name}");
            // `leaveMissingEntriesBlank` (`Lang.cs:481,494`): a row the
            // active culture lacks stays `LocalizedText.Empty`, not the key.
            if !exists(&key) {
                return String::new();
            }
            text(&key)
        }
        None => String::new(),
    }
}

/// `Lang.prefix[id]` (`Lang.cs:505`): `Prefix.{const name}`.
pub fn prefix_name(id: i32) -> String {
    match prefix_const_name(id) {
        Some(name) => text(&format!("Prefix.{name}")),
        None => String::new(),
    }
}

/// The `PrefixID` constant name for a prefix id (the `Prefix.{const name}`
/// localization key stem).
fn prefix_const_name(id: i32) -> Option<&'static str> {
    crate::prefix_id::PREFIX_ID
        .iter()
        .find(|(n, _)| *n as i32 == id)
        .map(|(_, name)| *name)
}

/// The `ItemID` constant name for an item id (the `ItemName.{const name}` key
/// stem the `$Gender` variation hangs off).
fn item_const_name(id: u16) -> Option<&'static str> {
    crate::itemdata::NAMES.get(id as usize).copied()
}

/// `Language.TryGetVariation(key, variant)` — the `$variant` row (the gender
/// rows of the item/prefix name caches). `None` when the culture ships no
/// such variation.
fn variation(key: &str, variant: &str) -> Option<String> {
    manager()
        .lock()
        .unwrap()
        .try_get_variation(key, variant)
        .map(|value| value.to_string())
}

/// `Lang.GetProjectileName(type)` (`Lang.cs:472-479`):
/// `ProjectileName.{const name}`, bounded by the cache length
/// (`ProjectileID.Count`) — an out-of-range id answers `LocalizedText.Empty`
/// (W4-c21). Id 0 is in-cache: the shipped `ProjectileName.None` row is the
/// empty string.
pub fn projectile_name(id: i32) -> String {
    if id < 0 || id >= crate::projectile_id::PROJECTILE_COUNT {
        return String::new();
    }
    match crate::projectile_id::PROJECTILE_ID
        .iter()
        .find(|(n, _)| *n as i32 == id)
        .map(|(_, name)| *name)
    {
        Some(name) => text(&format!("ProjectileName.{name}")),
        None => String::new(),
    }
}

/// `Lang._itemTooltipCache[id]` (`Lang.cs:568-581`, the cache declared at
/// `:69`):
/// `ItemTooltip.{const name}` — the item's own tooltip row. The C# fills only
/// `0 < id < ItemID.Count` (`:577`); every other slot stays `ItemTooltip.None`
/// (`:570`, zero lines). The port answers the empty string for those ids
/// instead of the C# IndexOutOfRange (the W4-c21 bounds convention).
pub fn item_tooltip(id: u16) -> String {
    if id == 0 || id as usize >= crate::itemdata::NAMES.len() {
        return String::new();
    }
    text(&format!("ItemTooltip.{}", crate::itemdata::NAMES[id as usize]))
}

/// `Lang.GetMapObjectName(id)` (`Lang.cs:77-84`): the map legend row of a
/// color-lookup id — the C# indexes `_mapLegendCache[id]` (sized
/// `MapHelper.LookupCount()`, `Lang.cs:591`); an id outside the cache answers
/// empty rather than the C# IndexOutOfRange (the W4-c21 bounds convention,
/// as does the `_mapLegendCache == null` arm `:79-83`).
pub fn map_object_name(lookup_id: usize) -> String {
    let Some(row) = map_legend_rows().get(lookup_id).and_then(|r| *r) else {
        return String::new();
    };
    match row {
        MapLegendRow::Key(key) => text(key),
        MapLegendRow::Item(item) => item_name(item),
        MapLegendRow::Npc(npc) => npc_name(npc),
    }
}

/// `Lang.GetMapObjectName` for a tile/option pair — the port's convenience
/// over the C#'s lookup-id index (the map legend is written per
/// `MapHelper.TileToLookup(tile, option)`).
pub fn map_object_name_for_tile(tile: u16, option: u8) -> String {
    let lookup = tr_core::map::color_table().tile_lookup[tile as usize] as usize + option as usize;
    map_object_name(lookup)
}

/// One map legend row: a `MapObject.*` key, an item-name row, or an
/// NPC-name row (`Lang.cs:830`, the Skeleton trophy).
#[derive(Clone, Copy)]
enum MapLegendRow {
    Key(&'static str),
    Item(u16),
    Npc(i32),
}

/// The map legend cache — `Lang.BuildMapAtlas` (`Lang.cs:585-1042`): the
/// lookup-id indexed table the C# fills with the `MapObject.*` keys, the
/// `itemNameCache[N]` rows and the `_npcNameCache[N]` row (`:830`). The
/// generated `MAP_LEGEND` rows carry the C#'s fill order: the tree-trunk
/// loop first (`:596-602`), then the explicit rows (`:604+`) overwrite —
/// tile 72 is a tree trunk (`TileID.cs:161`) but its explicit row wins with
/// `MapObject.GiantMushroom` (`Lang.cs:696`, W4-c21). A10-0086.
fn map_legend_rows() -> &'static [Option<MapLegendRow>] {
    use std::sync::OnceLock;
    static ROWS: OnceLock<Vec<Option<MapLegendRow>>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let table = tr_core::map::color_table();
        let mut rows = vec![None; table.lookup.len()];
        let mut put = |tile: u16, option: u8, row: MapLegendRow| {
            let lookup = table.tile_lookup[tile as usize] as usize + option as usize;
            if lookup < rows.len() {
                rows[lookup] = Some(row);
            }
        };
        for (tile, option, kind, value) in crate::lang_tables::MAP_LEGEND {
            let row = match *kind {
                "key" => MapLegendRow::Key(value),
                "item" => MapLegendRow::Item(value.parse().unwrap_or(0)),
                "npc" => MapLegendRow::Npc(value.parse().unwrap_or(0)),
                _ => continue,
            };
            put(*tile, *option, row);
        }
        rows
    })
}

// -- The legacy index tables (`Lang.InitializeLegacyLocalization`) ------------

/// `Lang.gen[i]` (`Lang.cs:508`): `LegacyWorldGen.{i}` — the world-generation
/// messages (the C#'s `gen` is a Rust keyword, so the accessor is named
/// `world_gen`).
pub fn world_gen(i: usize) -> String {
    text(&format!("LegacyWorldGen.{i}"))
}

/// `Lang.misc[i]` (`Lang.cs:520`): `LegacyMisc.{i}`.
pub fn misc(i: usize) -> String {
    text(&format!("LegacyMisc.{i}"))
}

/// `Lang.GetInvasionWaveText(wave, npcIds)` (`Lang.cs:1167-1189`) as the keyed
/// `NetworkText` the C# broadcasts: `Game.FinalWave` / `Game.FirstWave` /
/// `Game.Wave {n}` prefix plus one `NPCName.<const>` key per roster id
/// (`GetNPCName(id).Key`; `LocalizedText.Empty` is the empty key), all as
/// substitutions of `Game.InvasionWave_Type{len}`. Each client resolves it in
/// its own culture (A08-0074).
pub fn invasion_wave_text_net(wave: i32, npc_ids: &[u16]) -> crate::chat::WireText {
    use crate::chat::WireText;
    let mut args = Vec::with_capacity(npc_ids.len() + 1);
    args.push(match wave {
        -1 => WireText::key("Game.FinalWave", Vec::new()),
        1 => WireText::key("Game.FirstWave", Vec::new()),
        _ => WireText::key("Game.Wave", vec![WireText::literal(wave.to_string())]),
    });
    for &id in npc_ids {
        let key = npc_name_key(id as i32).unwrap_or_default();
        args.push(WireText::key(&key, Vec::new()));
    }
    WireText::key(&format!("Game.InvasionWave_Type{}", npc_ids.len()), args)
}

/// `Lang.GetInvasionWaveText(wave, npcIds)` (`Lang.cs:1167-1189`) resolved in
/// the local culture: the `Game.FirstWave` / `Game.FinalWave` / `Game.Wave {n}`
/// prefix plus the `Game.InvasionWave_Type{len}` template over the NPC names.
/// Local-only callers use this; broadcasts carry [`invasion_wave_text_net`].
pub fn invasion_wave_text(wave: i32, npc_ids: &[u16]) -> String {
    let mut args: Vec<String> = Vec::with_capacity(npc_ids.len() + 1);
    args.push(match wave {
        -1 => text("Game.FinalWave"),
        1 => text("Game.FirstWave"),
        _ => text_args("Game.Wave", &[wave.to_string()]),
    });
    for &id in npc_ids {
        args.push(npc_name(id as i32));
    }
    text_args(&format!("Game.InvasionWave_Type{}", npc_ids.len()), &args)
}

/// `Lang.mp[i]` (`Lang.cs:524`): `LegacyMultiplayer.{i}`.
pub fn mp(i: usize) -> String {
    text(&format!("LegacyMultiplayer.{i}"))
}

/// `Lang.chestType[i]` (`Lang.cs:530-537`): `LegacyChestType.{i}`.
pub fn chest_type(i: usize) -> String {
    // After the explicit `0..52` fill, every index up to `chestType.Length`
    // (54) aliases `chestType[0]` — `"Chest"` (`Lang.cs:530-537`).
    if (52..54).contains(&i) {
        return text("LegacyChestType.0");
    }
    text(&format!("LegacyChestType.{i}"))
}

/// `Lang.chestType2[i]` (`Lang.cs:540`): `LegacyChestType2.{i}`.
pub fn chest_type2(i: usize) -> String {
    text(&format!("LegacyChestType2.{i}"))
}

/// `Lang.dresserType[i]` (`Lang.cs:544`): `LegacyDresserType.{i}`.
pub fn dresser_type(i: usize) -> String {
    text(&format!("LegacyDresserType.{i}"))
}

/// All twelve shipped cultures in `GameCulture.CultureName` order — the
/// language screens' row list.
pub fn cultures() -> [GameCulture; 12] {
    CULTURES
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S1-L-12 — the generated id walks cover the C#'s own constant tables
    /// (`tools/gen_lang_tables.py`; the C#'s `NPCID.Count` = 697 and
    /// `BuffID.Count` = 401).
    #[test]
    fn the_generated_id_tables_cover_the_c_sharp_constants() {
        // The NPC walk: `NPCID.Count` = 697 non-negative rows (id 0 `None` plus
        // positive 1..696) plus 66 negative entries (-66..-1; `NPCID.NegativeIDCount`
        // = -66, `NPCID.cs:10939`). `NPCID.NetIdMap` (`NPCID.cs:10451`) is a
        // separate 65-entry table.
        let npc = crate::lang_tables::NPC_ID;
        assert_eq!(npc.len(), 763);
        assert!(npc.iter().any(|(id, name)| *id == 245 && *name == "Golem"));
        assert_eq!(crate::lang_tables::NPC_NET_ID_MAP.len(), 65);
        // The buff walk: `BuffID.Count` = 401 ids.
        assert_eq!(crate::lang_tables::BUFF_ID.len(), 400);
        assert!(crate::lang_tables::BUFF_ID
            .iter()
            .any(|(id, name)| *id == 24 && *name == "OnFire"));
        // The map legend carries all three row kinds, including the tree-trunk
        // loop (`Lang.cs:596-602`) and the NPC-name row (`:830`, A10-0086).
        let legend = crate::lang_tables::MAP_LEGEND;
        assert!(legend.iter().any(|(_, _, kind, _)| *kind == "key"));
        assert!(legend.iter().any(|(_, _, kind, _)| *kind == "item"));
        assert!(legend
            .iter()
            .any(|(tile, option, kind, value)| *tile == 240
                && *option == 2
                && *kind == "npc"
                && *value == "21"));
        assert!(legend
            .iter()
            .any(|(tile, option, kind, value)| *tile == 5
                && *option == 0
                && *kind == "key"
                && *value == "MapObject.Tree"));
    }

    /// S1-L-12 — the name caches: every table's accessor reads the C#'s
    /// `<Category>.<ConstName>` key (`Lang.FillNameCacheArray`,
    /// `Lang.cs:481-501`), so the localized value comes from the shipped
    /// resources.
    #[test]
    fn the_name_tables_resolve_their_localized_rows() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // The NPC names — `NPCID.Guide` is id 22, `NPCID.BlueSlime` is 1.
        assert_eq!(npc_name(22), "Guide");
        assert_eq!(npc_name(1), "Blue Slime");
        assert_eq!(npc_name(17), "Merchant");
        // The negative net ids walk the `NPCID.FromNetId` map and the twelve
        // explicit slime rows (`Lang.cs:552-567`).
        assert_eq!(npc_name(-1), "Slimeling");
        assert_eq!(npc_name(-3), "Green Slime");
        // The buff names and descriptions — `BuffID.OnFire` is id 24.
        assert_eq!(buff_name(24), "On Fire!");
        assert_eq!(buff_description(24), "Slowly losing life");
        // The emoji names — `EmoteID.EmotionLove` is id 0.
        assert_eq!(emoji_name(0), "heart");
        // The prefix names — `PrefixID.Large` is id 1.
        assert_eq!(prefix_name(1), "Large");
        // The projectile names — `ProjectileID.BoneJavelin` is id 598.
        assert_eq!(projectile_name(598), "Bone Javelin");
        // The map legend — the `MapObject.Iron` row (tile 6), the tree
        // trunks (`Lang.BuildMapAtlas` `:596-602` — the C#'s
        // `TileID.Sets.IsATreeTrunk` starts at tile 5) and the item-name
        // rows (`:604-605`).
        assert_eq!(map_object_name_for_tile(6, 0), "Iron");
        assert_eq!(map_object_name_for_tile(5, 0), "Tree");
        assert_eq!(map_object_name_for_tile(4, 0), item_name(8));
        // The legacy index tables (`Lang.InitializeLegacyLocalization`).
        assert_eq!(misc(0), "A goblin army has been defeated!");
        assert_eq!(world_gen(0), "Generating world terrain");
        assert_eq!(mp(0), "Receive:");
        assert_eq!(chest_type(0), "Chest");
        assert_eq!(dresser_type(0), "Dresser");
    }

    /// L9-7 — `Lang.GetPrefixedItemName` (`Lang.cs:225-239`): the item's
    /// `$Gender` variation selects the gendered prefix row before the
    /// `CombineFormat.Prefix` format runs. Spanish ships both directions:
    /// `TheBreaker` is feminine, `IronPickaxe` masculine.
    #[test]
    fn l9_7_prefixed_item_names_use_the_gender_variation() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        set_language(GameCulture::Spanish);
        let id_of = |name: &str| {
            crate::itemdata::NAMES
                .iter()
                .position(|n| *n == name)
                .unwrap_or_else(|| panic!("missing item const {name}")) as u16
        };
        // PrefixID.Legendary = 81 (`Prefix.Legendary$FeminineSingular` =
        // "Legendaria", the base row is "Legendario").
        let feminine = prefixed_item_name(id_of("TheBreaker"), 81);
        assert!(
            feminine.contains("Legendaria"),
            "the feminine prefix row must win: {feminine}"
        );
        assert!(
            !feminine.contains("Legendario"),
            "the base (masculine) row must not be used: {feminine}"
        );
        let masculine = prefixed_item_name(id_of("IronPickaxe"), 81);
        assert!(
            masculine.contains("Legendario"),
            "a masculine item keeps the base row: {masculine}"
        );
        set_language(GameCulture::English);
    }

    /// L9-8 — `Lang.cs:830`:
    /// `_mapLegendCache[TileToLookup(240, 2)] = _npcNameCache[21]`. The
    /// generated `MAP_LEGEND` table carries the `"npc"` row (A10-0086).
    #[test]
    fn l9_8_the_map_legend_has_the_skeleton_trophy_row() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        assert_eq!(npc_name(21), "Skeleton");
        assert_eq!(
            map_object_name_for_tile(240, 2),
            npc_name(21),
            "the trophy's (240, 2) row is the Skeleton NPC name"
        );
        // The neighbouring explicit rows still resolve.
        assert_eq!(
            map_object_name_for_tile(240, 0),
            crate::lang::text("MapObject.Trophy")
        );
    }

    /// AUDIT-3 c0694 — `Lang.GetItemName` (`Lang.cs:198-209`) remaps negative
    /// ids through `ItemID.FromNetId((short)id)` (`ItemID.cs:14598-14652`, e.g.
    /// -24 => 3769) before the `0 < id < ItemID.Count` cache lookup.
    #[test]
    fn c0694_item_name_net_maps_negative_ids_through_from_net_id() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // The three `FromNetId` families: -24..-19 => 3769..3764,
        // -48..-25 => 3480..3503, -18..-1 => 3504..3521.
        assert_eq!(item_name_net(-24), item_name(3769));
        assert!(!item_name_net(-24).is_empty());
        assert_eq!(item_name_net(-19), item_name(3764));
        assert_eq!(item_name_net(-48), item_name(3480));
        assert_eq!(item_name_net(-25), item_name(3503));
        assert_eq!(item_name_net(-18), item_name(3504));
        assert_eq!(item_name_net(-1), item_name(3521));
        // The `_ => id` default leaves other negatives negative -> Empty
        // (`id > 0` fails, `Lang.cs:204`).
        assert_eq!(item_name_net(-100), "");
        // Positive ids keep the existing `GetItemName` contract.
        assert_eq!(item_name_net(0), "");
        assert_eq!(item_name_net(2), item_name(2));
        assert_eq!(item_name_net(6196), "");
        // `(short)id` truncates before the switch (`Lang.cs:202`): -65560
        // folds to -24.
        assert_eq!(item_name_net(-65560), item_name(3769));
        assert_eq!(item_name_net(i32::MIN), "");
    }

    /// AUDIT-3 c0695 — `Lang.GetNPCName` (`Lang.cs:180-191`) bounds the
    /// positive cache by `NPCID.Count` (697, `NPCID.cs:12465`) and the cache
    /// index is the full id (no 16-bit fold): netID 65558 (65536 + 22) is
    /// `LocalizedText.Empty`, not the Guide row.
    #[test]
    fn c0695_npc_name_bounds_positive_ids_and_does_not_fold_u16() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        assert_eq!(npc_name(22), "Guide");
        assert_eq!(npc_name(1), "Blue Slime");
        // The last in-cache positive id (696) still resolves its row.
        assert!(!npc_name(696).is_empty());
        // `netID >= NPCID.Count` and any id that only matched after a u16
        // fold answer Empty (`Lang.cs:190`).
        assert_eq!(npc_name(697), "");
        assert_eq!(npc_name(65536 + 22), "");
        assert_eq!(npc_name(65536 + 1), "");
        assert_eq!(npc_name(65558), "");
        assert_eq!(npc_name(i32::MAX), "");
        // Negative ids stay on the negative cache (`Lang.cs:186-189`).
        assert_eq!(npc_name(-1), "Slimeling");
        assert_eq!(npc_name(-66), "");
        assert_eq!(npc_name(i32::MIN), "");
    }

    /// S1-L-12 — the same keys answer in the selected culture: the names
    /// render localized (`Lang.SetLanguage` re-resolves every key).
    #[test]
    fn the_name_tables_render_localized() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        set_language(GameCulture::Russian);
        assert_eq!(npc_name(22), "Гид");
        // `NPCName.Slimeling` in the shipped 1.4.6.2 data is "Слизнячок"
        // (`decompiled/Terraria.Localization.Content.ru-RU.NPCs.json:570`).
        assert_eq!(npc_name(-1), "Слизнячок");
        assert_eq!(buff_name(24), "В огне!");
        assert_eq!(emoji_name(0), "сердце");
        assert_eq!(map_object_name_for_tile(6, 0), "Железо");
        set_language(GameCulture::English);
    }

    /// S1-L-12c / `task/W4-c23-lang-fsorder-npcnames` — the `npc_name_or`
    /// seam (`Lang.GetNPCNameValue`, `Lang.cs:175-178`): the localized row
    /// wins, an unknown id falls back to the caller's English base, and the
    /// slime variants read their negative-id rows through the same seam.
    #[test]
    fn the_npc_name_or_seam_localizes_and_falls_back() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // The localized row wins over the English base column.
        assert_eq!(npc_name_or(1, "bundled"), "Blue Slime");
        set_language(GameCulture::Russian);
        assert_eq!(npc_name_or(22, "bundled"), "Гид");
        // The slime family rides its negative net ids (`Lang.cs:552-567`)
        // through `SlimeVariant::localized_name` — no hardcoded English.
        use crate::npc::SlimeVariant;
        assert_eq!(SlimeVariant::Blue.localized_name(), "Синий слизень");
        // `NPCName.GreenSlime` ships "Зелёный слизень" (with `ё`) in the
        // 1.4.6.2 data (`decompiled/Terraria.Localization.Content.ru-RU.NPCs.json:572`).
        assert_eq!(SlimeVariant::Green.localized_name(), "Зелёный слизень");
        assert_eq!(SlimeVariant::Pinky.localized_name(), "Пинки");
        assert_eq!(npc_name_or(-1, "bundled"), "Слизнячок");
        set_language(GameCulture::English);
        // An id outside the caches answers the empty `LocalizedText.Empty`
        // value (`Lang.cs:190`), not the caller's bundled English name.
        assert_eq!(npc_name_or(i32::MAX, "bundled"), "");
    }

    /// A08-0246 — `Lang.GetNPCNameValue` (`Lang.cs:175-178`) returns
    /// `GetNPCName(netID).Value`: a missing `NPCName.*` row answers its key and
    /// an out-of-cache id is `LocalizedText.Empty.Value` ("").
    #[test]
    fn a08_0246_npc_name_or_keeps_missing_key_and_empty_like_csharp() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // `NPCID.None2` (76) is a real cache row whose `NPCName.None2` row
        // ships in no culture file: C# answers the key itself.
        assert_eq!(npc_name(76), "NPCName.None2");
        assert_eq!(npc_name_or(76, "bundled"), "NPCName.None2");
        assert_eq!(npc_name_or(403, "bundled"), "NPCName.StardustWormBody");
        assert_eq!(npc_name_or(408, "bundled"), "NPCName.StardustJellyfishSmall");
        // Out of the positive/negative caches: `LocalizedText.Empty` → "".
        assert_eq!(npc_name_or(697, "bundled"), "");
        assert_eq!(npc_name_or(i32::MAX, "bundled"), "");
        // A real row still localizes.
        set_language(GameCulture::Russian);
        assert_eq!(npc_name_or(22, "bundled"), "Гид");
        set_language(GameCulture::English);
    }

    /// A08-0074 — `Lang.GetInvasionWaveText` (`Lang.cs:1167-1189`) builds a
    /// keyed NetworkText: `Game.InvasionWave_TypeN` with a prefix key
    /// substitution (`Game.FirstWave`/`Game.FinalWave`/`Game.Wave`) and one
    /// `NPCName.<const>` key per roster id.
    #[test]
    fn a08_0074_invasion_wave_text_is_keyed_per_culture() {
        use crate::chat::WireText;
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        let wire = invasion_wave_text_net(1, &[305]);
        assert_eq!(
            wire,
            WireText::key(
                "Game.InvasionWave_Type1",
                vec![
                    WireText::key("Game.FirstWave", Vec::new()),
                    WireText::key("NPCName.Scarecrow1", Vec::new()),
                ],
            )
        );
        let en = wire.resolve();
        assert_eq!(en, invasion_wave_text(1, &[305]));
        assert_eq!(
            invasion_wave_text_net(-1, &[338, 342]),
            WireText::key(
                "Game.InvasionWave_Type2",
                vec![
                    WireText::key("Game.FinalWave", Vec::new()),
                    WireText::key("NPCName.ZombieElf", Vec::new()),
                    WireText::key("NPCName.GingerbreadMan", Vec::new()),
                ],
            )
        );
        assert_eq!(
            invasion_wave_text_net(3, &[338, 342]),
            WireText::key(
                "Game.InvasionWave_Type2",
                vec![
                    WireText::key("Game.Wave", vec![WireText::literal("3")]),
                    WireText::key("NPCName.ZombieElf", Vec::new()),
                    WireText::key("NPCName.GingerbreadMan", Vec::new()),
                ],
            )
        );
        // Same wire in every culture; the receiver resolves it in its own.
        set_language(GameCulture::Russian);
        let ru = invasion_wave_text_net(1, &[305]).resolve();
        assert_eq!(ru, invasion_wave_text(1, &[305]));
        assert_ne!(ru, en, "ru-RU resolves the keyed wave text in Russian");
        assert_eq!(invasion_wave_text_net(1, &[305]), wire);
        set_language(GameCulture::English);
    }

    /// The manager answers from the shipped resources when they are present
    /// (the repo's `decompiled/`), falling back to the English item names
    /// otherwise. The language JSON lives in the gitignored `decompiled/`
    /// junction, so this test **fails** (not skips) when it is absent — a silent
    /// skip let it pass green with no coverage (S1-L-12d).
    #[test]
    fn russian_texts_and_item_names_resolve() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut dir = None;
        for d in source_dirs() {
            if d.join("Terraria.Localization.Content.ru-RU.json").is_file() {
                dir = Some(d);
                break;
            }
        }
        let Some(_dir) = dir else {
            panic!(
                "no localization sources found (S1-L-12d): the language JSON lives in the \
                 gitignored `decompiled/` tree — create the junction \
                 (`cmd /c mklink /J decompiled ..\\Terraria-Rust\\decompiled`) before \
                 running the suite. Probed: {:?}",
                source_dirs()
            );
        };
        init(GameCulture::English);
        // A missing `ItemName.*` row answers the key text like `Language.GetText`
        // (`LanguageManager.cs:449-456`) — `ItemID.OgreMask` = 3847 ships no row.
        assert_eq!(item_name(3847), "ItemName.OgreMask");
        set_language(GameCulture::Russian);
        assert_eq!(menu(14), "Настройки");
        // The `Language.*` rows are localized in every culture — each name in
        // its own language (`decompiled/Terraria.Localization.Content.ru-RU.json`):
        // `Language.Russian` reads "Русский" there and the en-US parenthetical
        // ("Русский (Russian)") only under English.
        assert_eq!(text("Language.Russian"), "Русский");
        set_language(GameCulture::English);
        assert_eq!(text("Language.Russian"), "Русский (Russian)");
        set_language(GameCulture::Russian);
        // ItemName.DirtBlock — the ru-RU Items group.
        assert!(!item_name(2).is_empty());
        assert_ne!(item_name(2), "ItemName.DirtBlock");
        set_language(GameCulture::English);
        assert_eq!(menu(14), "Settings");
    }

    #[test]
    fn tip_and_inter_keys_follow_the_c_sharp_prefixes() {
        // `Lang.cs:528`/`:516` — `LegacyTooltip.{i}` / `LegacyInterface.{i}`.
        // Pinned against the shipped en-US rows
        // (`decompiled/Terraria.Localization.Content.en-US.Legacy.json`) so a
        // wrong prefix in `tip`/`inter` cannot pass.
        // The manager's language is global state — the sibling test flips it
        // mid-run — so the two reads need the same guard the other language
        // tests take, or a parallel `set_language` lands between them.
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        assert_eq!(tip(2), " melee damage");
        assert_eq!(inter(65), "Quest Item");
        // A missing key falls back to the key text, not a crash.
        assert_eq!(tip(9999), "LegacyTooltip.9999");
    }

    /// W4-c21 — `Lang.GetProjectileName` (`Lang.cs:472-479`) bounds the id by
    /// the cache length (`ProjectileID.Count` = 1137) and answers
    /// `LocalizedText.Empty` outside it; before the bounds the port answered
    /// a bare `ProjectileName.{...}` key for out-of-range ids.
    #[test]
    fn w4_c21_projectile_name_bounds_answer_empty() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // Inside the cache: the localized row (`ProjectileID.BoneJavelin`).
        assert_eq!(projectile_name(598), "Bone Javelin");
        // Id 0 (`ProjectileID.None`): `FillNameCacheArray`'s `num >= 0` gate
        // admits it, and the shipped `ProjectileName.None` row IS the empty
        // string — so 0 answers empty exactly like the C# cache row.
        assert_eq!(projectile_name(0), "");
        // Negative ids and ids at/over `Count` answer Empty (`:474`).
        assert_eq!(projectile_name(-1), "");
        assert_eq!(projectile_name(crate::projectile_id::PROJECTILE_COUNT), "");
        assert_eq!(projectile_name(i32::MAX), "");
        // The last in-cache id resolves (`ProjectileID.TrapBomb` = 1136;
        // `ProjectileID.Count` = 1137).
        assert!(!projectile_name(crate::projectile_id::PROJECTILE_COUNT - 1).is_empty());
    }

    /// W4-c21 — `Lang.GetBuffName`/`GetBuffDescription` (`Lang.cs:241-249`)
    /// index `_buffNameCache`/`_buffDescriptionCache` sized `BuffID.Count` =
    /// 401; the port answers empty outside the cache instead of the C#
    /// IndexOutOfRange (the W4-c26 hover test's `buff_name(99999) == ""`).
    #[test]
    fn w4_c21_buff_name_bounds_answer_empty() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        assert_eq!(buff_name(1), "Obsidian Skin");
        assert_eq!(buff_description(24), "Slowly losing life");
        // The last in-cache id (`BuffID.RedLightning` = 400) resolves.
        assert!(!buff_name(400).is_empty());
        // Outside `0..BuffID.Count`: empty, both directions.
        assert_eq!(buff_name(-1), "");
        assert_eq!(buff_name(crate::buffs::BUFF_ID_COUNT as i32), "");
        assert_eq!(buff_name(99999), "");
        assert_eq!(buff_description(-1), "");
        assert_eq!(buff_description(99999), "");
    }

    /// W4-c21 — `Lang.GetEmojiName` (`Lang.cs:211-218`) bounds the id by
    /// `0..EmoteID.Count` (= 151, `EmoteID.cs:9`) and answers
    /// `LocalizedText.Empty` outside it; every in-cache id carries a shipped
    /// `EmojiName` row (the `leaveMissingEntriesBlank` gate, `Lang.cs:494`,
    /// blanks only rows the culture lacks).
    #[test]
    fn w4_c21_emoji_name_bounds_answer_empty() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // Inside the cache: `EmoteID.EmotionLove` = 0.
        assert_eq!(emoji_name(0), "heart");
        // The last in-cache id (`EmoteID.Count - 1` = 150) resolves.
        assert!(!emoji_name(crate::emotes::EMOTE_COUNT - 1).is_empty());
        // Negative ids and ids at/over `Count` answer Empty (`:213`).
        assert_eq!(emoji_name(-1), "");
        assert_eq!(emoji_name(crate::emotes::EMOTE_COUNT), "");
        assert_eq!(emoji_name(i32::MAX), "");
    }

    /// W4-c21 — `Lang.GetTooltip` (`Lang.cs:193-196`) indexes
    /// `_itemTooltipCache` sized `ItemID.Count` = 6196 (`Lang.cs:69`); the
    /// cache fills only `0 < id < Count` (`Lang.cs:572-581`), so id 0 stays
    /// `ItemTooltip.None` (zero lines) and out-of-range ids answer empty
    /// instead of the C# IndexOutOfRange. `item_tooltip_text` maps a missing
    /// row to `None` — `ItemTooltip.ValidateTooltip`'s `!HasValue` arm
    /// (`ItemTooltip.cs:71-75`).
    #[test]
    fn w4_c21_item_tooltip_bounds_answer_none() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // A shipped row: `ItemID.HermesBoots` = 54.
        assert_eq!(item_tooltip(54), "The wearer can run super fast");
        assert_eq!(
            item_tooltip_text(54).as_deref(),
            Some("The wearer can run super fast")
        );
        // Id 0: the `ItemTooltip.None` slot — no text, no phantom empty line.
        assert_eq!(item_tooltip(0), "");
        assert_eq!(item_tooltip_text(0), None);
        // An in-cache id with no `ItemTooltip.*` row (the Iron Pickaxe):
        // the manager answers the key itself -> `!HasValue` -> no lines.
        assert_eq!(item_tooltip_text(1), None);
        // At/over `ItemID.Count`: out of the cache, empty (no panic).
        let count = crate::itemdata::NAMES.len() as u16;
        assert_eq!(item_tooltip(count), "");
        assert_eq!(item_tooltip(u16::MAX), "");
        assert_eq!(item_tooltip_text(count), None);
        assert_eq!(item_tooltip_text(u16::MAX), None);
    }

    /// W4-c21 — `Lang.GetMapObjectName` (`Lang.cs:77-84`) indexes
    /// `_mapLegendCache` sized `MapHelper.LookupCount()` (`:591`); an
    /// out-of-cache lookup id answers empty (the port's bounds convention).
    /// The fill order is the C#'s: tree trunks first (`:596-602`), explicit
    /// rows after (`:604+`) — tile 72 IS a trunk (`TileID.cs:161`) but its
    /// explicit row overwrites Tree with GiantMushroom (`Lang.cs:696`).
    #[test]
    fn w4_c21_map_object_name_bounds_and_fill_order() {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        init(GameCulture::English);
        // The explicit row wins over the trunk default at tile 72.
        assert_eq!(map_object_name_for_tile(72, 0), "Giant Mushroom");
        // A trunk without an explicit row keeps Tree (tile 5).
        assert_eq!(map_object_name_for_tile(5, 0), "Tree");
        // Beyond `LookupCount()`: empty, no panic.
        let count = tr_core::map::color_table().lookup.len();
        assert_eq!(map_object_name(count), "");
        assert_eq!(map_object_name(usize::MAX), "");
        // An in-cache lookup with no legend row answers empty too (the
        // `LocalizedText.Empty` default fill, `Lang.cs:592-595`).
        assert_eq!(map_object_name(0), "");
    }
}
