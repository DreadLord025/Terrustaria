//! `GenPassElement.passIcons` — W4-f23 (census lane 4, research/18e): the
//! static icon dictionary `UIWorldGenDebug.GenPassElement.InitPassIcons`
//! fills (`GameContent/UI/States/UIWorldGenDebug.cs:302-412`, 108 rows) and
//! `GetPassIcon`'s lookup + fallback (`:414-425`). The keys are the
//! `GenPassNameID` string constants (`ID/GenPassNameID.cs:5-219`) — the
//! same vocabulary `tr-core`'s worldgen pipeline uses (`Step::vanilla`).
//! The element half (factories/fit/centring) lives in
//! `ui/worldgen_debug_elements.rs::PassIconEntry`; this is its data table.
//!
//! Wiring census (W4-f23 wiring pass): DEBUG-DEFERRED with its element half —
//! the only consumer is `UIWorldGenDebug.GenPassElement` (d86 scope-out, no
//! driver: the F5 arm is parked at `app/flow.rs`, the F3 workbench has no
//! pass-list tab). The name-mapping half IS ported (W4-f23 deviation fix):
//! [`get_step_icon`] maps the port's executed step display names
//! (`EXECUTED_PIPELINE`'s `name`) through `Step::vanilla` — the
//! `GenPassNameID` string keys — so the loading screen can look the table
//! up; the screen itself stays deferred.
#![allow(dead_code)] // dev-only screen (d86 scope-out); table parked for it

/// The three `PassIconEntry` factories as data (`UIWorldGenDebug.cs:178-228`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSpec {
    /// `FromBestiaryIcon(index)` (`:178-189`) — Icon_Tags_Shadow, 16×5 grid.
    Bestiary(i32),
    /// `FromItem(index)` (`:191-209`) — `Images/Item_<index>`, whole sheet.
    Item(i32),
    /// `FromImageFrame(image, index, rowCount, lineCount)` (`:211-228`).
    ImageFrame(&'static str, i32, i32, i32),
}

/// `InitPassIcons` (`:304-411`) in insertion order — `(GenPassNameID value,
/// spec)`. The names are the constants' string values
/// (`GenPassNameID.cs:5-219`), NOT the field identifiers ("Mount Caves",
/// "Shinies", "Guide"…). Rows cite their C# line.
pub const PASS_ICONS: &[(&str, IconSpec)] = &[
    ("Terrain", IconSpec::Bestiary(1)),            // :304
    ("Skyblock", IconSpec::Bestiary(26)),          // :305
    ("Dunes", IconSpec::Bestiary(4)),              // :306
    ("Ocean Sand", IconSpec::Bestiary(28)),        // :307
    ("Sand Patches", IconSpec::Item(169)),         // :308
    ("Tunnels", IconSpec::Item(4501)),             // :309
    ("Mount Caves", IconSpec::Item(4510)),         // :310
    ("Dirt Wall Backgrounds", IconSpec::Item(30)), // :311
    ("Rocks In Dirt", IconSpec::Item(3)),          // :312
    ("Dirt In Rocks", IconSpec::Item(2)),          // :313
    ("Clay", IconSpec::Item(133)),                 // :314
    ("Small Holes", IconSpec::Item(4538)),         // :315
    ("Dirt Layer Caves", IconSpec::Item(4510)),    // :316
    ("Rock Layer Caves", IconSpec::Item(4512)),    // :317
    ("Surface Caves", IconSpec::Item(4501)),       // :318
    ("Wavy Caves", IconSpec::Item(4537)),          // :319
    ("Generate Ice Biome", IconSpec::Bestiary(6)), // :320
    ("Grass", IconSpec::ImageFrame("Images/Tiles_3", 5, 45, 1)), // :321
    ("Jungle", IconSpec::Bestiary(22)),            // :322
    ("Mud Caves To Grass", IconSpec::Item(745)),   // :323
    ("Full Desert", IconSpec::Bestiary(3)),        // :324
    ("Mushroom Patches", IconSpec::Bestiary(24)),  // :325
    ("Marble", IconSpec::Bestiary(29)),            // :326
    ("Granite", IconSpec::Bestiary(30)),           // :327
    ("Floating Islands", IconSpec::Bestiary(26)),  // :328
    ("Dirt To Mud", IconSpec::Item(176)),          // :329
    ("Silt", IconSpec::Item(424)),                 // :330
    ("Shinies", IconSpec::Item(19)),               // :331
    ("Webs", IconSpec::Item(150)),                 // :332
    ("Underworld", IconSpec::Bestiary(33)),        // :333
    ("Corruption", IconSpec::Bestiary(7)),         // :334
    ("Lakes", IconSpec::Bestiary(28)),             // :335
    ("Slush", IconSpec::Item(1103)),               // :336
    ("Dual Dungeons Dither Snake", IconSpec::Bestiary(32)), // :337
    ("Dungeon", IconSpec::Bestiary(32)),           // :338
    ("Mountain Caves", IconSpec::Bestiary(2)),     // :339
    ("Beaches", IconSpec::Bestiary(27)),           // :340
    ("Gems", IconSpec::Item(178)),                 // :341
    ("Gravitating Sand", IconSpec::Item(169)),     // :342
    ("Create Ocean Caves", IconSpec::Bestiary(28)), // :343
    ("Shimmer", IconSpec::Item(5340)),             // :344
    ("Clean Up Dirt", IconSpec::Item(2)),          // :345
    ("Pyramids", IconSpec::Item(607)),             // :346
    ("Dirt Rock Wall Runner", IconSpec::Item(4501)), // :347
    ("Living Trees", IconSpec::Bestiary(0)),       // :348
    ("Wood Tree Walls", IconSpec::Item(1723)),     // :349
    ("Altars", IconSpec::Item(5467)),              // :350
    ("Wet Jungle", IconSpec::Bestiary(22)),        // :351
    ("Jungle Temple", IconSpec::Bestiary(31)),     // :352
    ("Hives", IconSpec::Item(1126)),               // :353
    ("Jungle Chests", IconSpec::Item(680)),        // :354
    ("Settle Liquids", IconSpec::Bestiary(28)),    // :355
    ("Remove Water From Sand", IconSpec::Item(169)), // :356
    ("Oasis", IconSpec::Bestiary(27)),             // :357
    ("Shell Piles", IconSpec::Item(4090)),         // :358
    ("Smooth World", IconSpec::Bestiary(1)),       // :359
    ("Waterfalls", IconSpec::Item(2169)),          // :360
    ("Ice", IconSpec::Item(664)),                  // :361
    ("Wall Variety", IconSpec::Item(4540)),        // :362
    ("Life Crystals", IconSpec::Item(29)),         // :363
    ("Statues", IconSpec::Item(52)),               // :364
    ("Buried Chests", IconSpec::Item(306)),        // :365
    ("Surface Chests", IconSpec::Item(48)),        // :366
    ("Jungle Chests Placement", IconSpec::Item(680)), // :367
    ("Water Chests", IconSpec::Item(1298)),        // :368
    ("Spider Caves", IconSpec::Bestiary(34)),      // :369
    ("Gem Caves", IconSpec::Item(4644)),           // :370
    ("Moss", IconSpec::Item(4496)),                // :371
    ("Temple", IconSpec::Bestiary(31)),            // :372
    ("Cave Walls", IconSpec::Item(4510)),          // :373
    ("Jungle Trees", IconSpec::Bestiary(23)),      // :374
    ("Floating Island Houses", IconSpec::Bestiary(26)), // :375
    ("Quick Cleanup", IconSpec::Bestiary(41)),     // :376
    ("Pots", IconSpec::Item(222)),                 // :377
    ("Hellforge", IconSpec::Item(221)),            // :378
    (
        "Spreading Grass",
        IconSpec::ImageFrame("Images/Tiles_3", 5, 45, 1),
    ), // :379
    ("Surface Ore and Stone", IconSpec::Item(19)), // :380
    ("Place Fallen Log", IconSpec::Bestiary(0)),   // :381
    ("Traps", IconSpec::Item(580)),                // :382
    ("Piles", IconSpec::Bestiary(1)),              // :383
    ("Spawn Point", IconSpec::Item(224)),          // :384
    ("Grass Wall", IconSpec::Item(745)),           // :385
    ("Guide", IconSpec::Item(867)),                // :386
    ("Sunflowers", IconSpec::Item(63)),            // :387
    ("Planting Trees", IconSpec::Bestiary(0)),     // :388
    ("Herbs", IconSpec::Item(3093)),               // :389
    ("Dye Plants", IconSpec::Item(1109)),          // :390
    ("Webs And Honey", IconSpec::Item(150)),       // :391
    ("Weeds", IconSpec::ImageFrame("Images/Tiles_3", 5, 45, 1)), // :392
    (
        "Glowing Mushrooms and Jungle Plants",
        IconSpec::Bestiary(25),
    ), // :393
    ("Jungle Plants", IconSpec::Bestiary(23)),     // :394
    ("Vines", IconSpec::Item(3005)),               // :395
    ("Flowers", IconSpec::ImageFrame("Images/Tiles_3", 33, 45, 1)), // :396
    ("Mushrooms", IconSpec::Item(5)),              // :397
    ("Gems In Ice Biome", IconSpec::Item(182)),    // :398
    ("Random Gems", IconSpec::Item(4400)),         // :399
    ("Moss Grass", IconSpec::Item(4496)),          // :400
    ("Muds Walls In Jungle", IconSpec::Item(4487)), // :401
    ("Larva", IconSpec::Item(2108)),               // :402
    ("Settle Liquids Again", IconSpec::Bestiary(28)), // :403
    ("Cactus, Palm Trees, & Coral", IconSpec::Bestiary(3)), // :404
    ("Tile Cleanup", IconSpec::Bestiary(41)),      // :405
    ("Lihzahrd Altars", IconSpec::Bestiary(31)),   // :406
    ("Micro Biomes", IconSpec::Bestiary(0)),       // :407
    ("Water Plants", IconSpec::Item(4564)),        // :408
    ("Stalac", IconSpec::Bestiary(6)),             // :409
    ("Remove Broken Traps", IconSpec::Item(580)),  // :410
    ("Final Cleanup", IconSpec::Bestiary(41)),     // :411
];

/// `GetPassIcon` (`:414-425`): the dictionary lookup by `pass.Name`; an
/// unmapped pass falls back to `FromBestiaryIcon(64)` (`:422`) — the 5th
/// row's first cell of Icon_Tags_Shadow (64 = col 0, row 4).
pub fn get_pass_icon(pass_name: &str) -> IconSpec {
    for (name, spec) in PASS_ICONS {
        if *name == pass_name {
            return *spec;
        }
    }
    IconSpec::Bestiary(64) // `:422`
}

/// The executed-step lookup — W4-f23 deviation fix: the port's worldgen
/// progress feed carries `EXECUTED_PIPELINE`'s display names
/// (`GenProgressHook::begin_step`, `tr_core::worldgen::pipeline`), NOT the
/// `GenPassNameID` strings this table keys on. `pipeline::pass_name_id`
/// maps display name → `Step::vanilla` (the `GenPassNameID` value,
/// `GenPassNameID.cs:5-219`); the icon then rides [`get_pass_icon`].
/// A step with no vanilla pass (the span planner, the world tail…) or an
/// unknown name takes the bestiary-64 fallback — the same arm an unmapped
/// `GenPass.Name` takes in the C# (`:422`).
pub fn get_step_icon(step: &str) -> IconSpec {
    match tr_core::worldgen::pipeline::pass_name_id(step) {
        Some(pass) => get_pass_icon(pass),
        None => IconSpec::Bestiary(64),
    }
}

#[cfg(test)]
mod tests {
    use super::super::worldgen_debug_elements::PassIconEntry;
    use super::*;

    /// The table is the full 108-row `InitPassIcons` (`:304-411`) with the
    /// GenPassNameID STRING values as keys, and the lookup falls back to
    /// bestiary icon 64 (`:422`).
    #[test]
    fn the_icon_table_is_complete_and_falls_back_to_64() {
        assert_eq!(PASS_ICONS.len(), 108);
        // No duplicate keys (the C# Dictionary.Add would throw).
        for (i, (a, _)) in PASS_ICONS.iter().enumerate() {
            assert!(!PASS_ICONS[..i].iter().any(|(b, _)| a == b), "dup key {a}");
        }
        assert_eq!(get_pass_icon("Terrain"), IconSpec::Bestiary(1));
        assert_eq!(
            get_pass_icon("Mount Caves"),
            IconSpec::Item(4510),
            "the string value, not MountainCaves"
        );
        assert_eq!(
            get_pass_icon("Mountain Caves"),
            IconSpec::Bestiary(2),
            "a DIFFERENT pass (:339)"
        );
        assert_eq!(get_pass_icon("Guide"), IconSpec::Item(867));
        assert_eq!(
            get_pass_icon("Grass"),
            IconSpec::ImageFrame("Images/Tiles_3", 5, 45, 1)
        );
        assert_eq!(
            get_pass_icon("Flowers"),
            IconSpec::ImageFrame("Images/Tiles_3", 33, 45, 1)
        );
        assert_eq!(get_pass_icon("Final Cleanup"), IconSpec::Bestiary(41));
        assert_eq!(
            get_pass_icon("Not A Pass"),
            IconSpec::Bestiary(64),
            "the fallback"
        );
        // The fallback frames to row 4, col 0 of the 16×5 sheet.
        let e = PassIconEntry::from_bestiary_icon(64, [416, 130]);
        assert_eq!(e.region, [0, 104, 26, 26]);
    }

    /// W4-f23 deviation fix: the executed-step lookup maps the port's
    /// display names through `Step::vanilla` (the `GenPassNameID` keys).
    /// Every executed step with a vanilla pass must resolve to a REAL
    /// table row (never the fallback) — the mapping is total over the
    /// pipeline's named passes.
    #[test]
    fn the_step_lookup_maps_display_names_to_pass_keys() {
        // The display names are NOT the keys (`EXECUTED_PIPELINE`).
        assert_eq!(get_step_icon("terrain fill"), IconSpec::Bestiary(1));
        assert_eq!(get_step_icon("cave fields"), IconSpec::Item(4501), "Tunnels");
        assert_eq!(get_step_icon("ores and gems"), IconSpec::Item(19), "Shinies");
        assert_eq!(get_step_icon("evil"), IconSpec::Bestiary(7), "Corruption");
        assert_eq!(get_step_icon("liquids"), IconSpec::Bestiary(28), "Lakes");
        assert_eq!(
            get_step_icon("marble"),
            IconSpec::Bestiary(29),
            "the Marble slot (:326) — the step's vanilla key"
        );
        assert_eq!(get_step_icon("granite"), IconSpec::Bestiary(30));
        assert_eq!(get_step_icon("slopes"), IconSpec::Bestiary(1), "Smooth World");
        assert_eq!(get_step_icon("trees"), IconSpec::Bestiary(0), "Planting Trees");
        assert_eq!(
            get_step_icon("surface flora"),
            IconSpec::ImageFrame("Images/Tiles_3", 5, 45, 1),
            "Weeds (:392)"
        );
        assert_eq!(get_step_icon("moss"), IconSpec::Item(4496));
        assert_eq!(get_step_icon("micro grass"), get_pass_icon("Grass"));
        // A step with NO vanilla pass ("" — the span planner, the world
        // tail, the seed finish) takes the bestiary-64 fallback, as does
        // an unknown name (`GetPassIcon` `:422`).
        assert_eq!(get_step_icon("plan biome spans"), IconSpec::Bestiary(64));
        assert_eq!(get_step_icon("world tail"), IconSpec::Bestiary(64));
        assert_eq!(get_step_icon("seed finish"), IconSpec::Bestiary(64));
        assert_eq!(get_step_icon("not a step"), IconSpec::Bestiary(64));
        // Totality: every executed step with a vanilla pass resolves to a
        // real PASS_ICONS row - no named step falls back. Driven by the
        // pipeline itself so a split/rename cannot leave a stale literal
        // (the `granite and marble` split into `marble`/`granite` did).
        for s in tr_core::worldgen::pipeline::executed_steps(Default::default()) {
            if s.vanilla.is_empty() {
                continue; // a port-only step ("" vanilla) takes the fallback
            }
            let pass = s.vanilla;
            assert!(
                PASS_ICONS.iter().any(|(k, _)| *k == pass),
                "'{}' -> '{pass}' has no icon row",
                s.name
            );
            assert_eq!(get_step_icon(s.name), get_pass_icon(pass), "{}", s.name);
        }
    }
}
