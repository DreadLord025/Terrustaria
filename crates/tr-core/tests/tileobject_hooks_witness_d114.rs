//! W4-d114 witnesses — the TileObjectData HOOK-INVOCATION consumers and the
//! `ApplyNaturalObjectRules` flag consumers (S1-F-7 wave B, the unclaimed
//! slice after d112 `resolve_tile_def` / d113 `try_get_tile_bounds` / e11
//! tile-based death checks):
//!
//! * `CallPostPlacementPlayerHook` (`TileObjectData.cs:5270-5284`) →
//!   `tileobject::call_post_placement_player_hook` (+ the `_with_def` body),
//!   wired at `Player.cs:40144` (`edit::place_item_tile`) and `:45816`
//!   (`world_sim::editing::try_replanting_tree`).
//! * `OriginToTopLeft` (`:5286-5293`, the `Chest.AfterPlacement_Hook` opener
//!   `Chest.cs:562`) → `tileobject::origin_to_top_left`.
//! * `CheckWaterDeath(int, int)` / `CheckLavaDeath(int, int)`
//!   (`:5074-5082` / `:5098-5106`) → `check_water_death_for_style` /
//!   `check_lava_death_for_style` — the style-indexed readers of
//!   `UsesGlobalLiquidChecks`, the flag `ApplyNaturalObjectRules`
//!   (`:1847-1851`) sets on every natural object.
//!
//! Expected values are hand-derived from the cited C# lines and the generated
//! registry defs; these are ordinary `#[test]`s, executed by `cargo test`.

use std::sync::atomic::{AtomicI32, Ordering};

use tr_core::tileobject::{
    call_post_placement_player_hook, call_post_placement_player_hook_with_def,
    check_lava_death_for_style, check_water_death_for_style, def_for_tile, get_tile_data,
    origin_to_top_left, PlacementHook, Point16, TileObjectDef, TileObjectInstance,
};
use tr_core::world::World;

fn world() -> World {
    World::new("t".into(), 16, 16)
}

fn instance(kind: u16, style: i32, alternate: i32) -> TileObjectInstance {
    TileObjectInstance {
        x_coord: 5,
        y_coord: 5,
        kind,
        style,
        alternate,
        random: -1,
    }
}

// ---- CallPostPlacementPlayerHook (TileObjectData.cs:5270-5284) ----

#[test]
fn w4_d114_post_hook_registry_defs_are_s1_f_7_wave_b_noops() {
    // Tracked staging — S1-F-7 wave B (docs/ROADMAP.md), docs/ANALYSIS.md
    // W4-d114: wave A keeps every generated post-placement hook body as
    // `hook: None` with the C# method name in `callback`, so the invocation
    // seam answers false without touching the world. Chest 21 (:3466),
    // dresser 88 (:3203), item frame 395 (:3951), training dummy 378 (:2999).
    let w = world();
    for (kind, callback, processed) in [
        (21u16, "Chest.AfterPlacement_Hook", false),
        (88, "Chest.AfterPlacement_Hook", false),
        (395, "TEItemFrame.Hook_AfterPlacement", true),
        (378, "TETrainingDummy.Hook_AfterPlacement", false),
    ] {
        let def = def_for_tile(kind).unwrap();
        let hook = def.hook_post_place_my_player;
        assert_eq!(hook.callback, callback);
        assert_eq!(hook.bad_return, -1);
        assert_eq!(hook.bad_response, 0);
        assert_eq!(hook.processed_coordinates, processed);
        assert!(hook.hook.is_none(), "wave-A documented callback seam");
        let data = instance(kind, 0, 0);
        assert!(!call_post_placement_player_hook(
            &w, 10, 12, kind, 0, 1, data.alternate, &data
        ));
    }
}

#[test]
fn w4_d114_post_hook_unregistered_kind_is_false() {
    let w = world();
    // :5272-5276 — `_data[type] == null` (dirt 1) resolves nothing.
    let data = instance(1, 0, 0);
    assert!(!call_post_placement_player_hook(
        &w, 10, 12, 1, 0, 1, 0, &data
    ));
}

#[test]
fn w4_d114_negative_style_port_degradation_post_hook_is_false() {
    // PORT DEGRADATION (documented deviation, docs/ANALYSIS.md W4-d114): C#
    // `GetTileData` throws ArgumentOutOfRangeException for style < 0
    // (:5133-5136); the port degrades to false.
    let w = world();
    let data = instance(21, 0, 0);
    assert!(!call_post_placement_player_hook(
        &w, 10, 12, 21, -1, 1, 0, &data
    ));
}

/// Returns -1 (`Chest.AfterPlacement_Hook`'s failure return, Chest.cs:564-566).
fn bad_hook(_w: &World, _x: i32, _y: i32, _k: u16, _s: i32, _d: i32, _a: i32) -> i32 {
    -1
}
fn ok_hook(_w: &World, _x: i32, _y: i32, _k: u16, _s: i32, _d: i32, _a: i32) -> i32 {
    0
}

#[test]
fn w4_d114_post_hook_bad_return_quirk() {
    // :5283 — `return hook(...) == badReturn`: with the chest metadata
    // (badReturn -1, the FAILURE return of Chest.AfterPlacement_Hook,
    // Chest.cs:564-566) the C# answers TRUE when the hook FAILED. Verbatim.
    let w = world();
    let def = TileObjectDef {
        hook_post_place_my_player: PlacementHook {
            hook: Some(bad_hook),
            callback: "test",
            bad_return: -1,
            bad_response: 0,
            processed_coordinates: false,
        },
        ..Default::default()
    };
    let data = instance(21, 0, 0);
    assert!(call_post_placement_player_hook_with_def(
        &w, 10, 12, 21, 0, 1, &def, &data
    ));
    // A successful hook (return 0 != -1) answers false.
    let ok = TileObjectDef {
        hook_post_place_my_player: PlacementHook {
            hook: Some(ok_hook),
            ..def.hook_post_place_my_player
        },
        ..Default::default()
    };
    assert!(!call_post_placement_player_hook_with_def(
        &w, 10, 12, 21, 0, 1, &ok, &data
    ));
}

/// Records the coordinates it was called with (the processed-coordinates
/// witness). Per-test atomics — tests run in parallel, no shared recorder.
static SEEN_X: AtomicI32 = AtomicI32::new(0);
static SEEN_Y: AtomicI32 = AtomicI32::new(0);
fn coord_hook(_w: &World, x: i32, y: i32, _k: u16, _s: i32, _d: i32, _a: i32) -> i32 {
    SEEN_X.store(x, Ordering::SeqCst);
    SEEN_Y.store(y, Ordering::SeqCst);
    0
}

#[test]
fn w4_d114_post_hook_processed_coordinates_subtract_origin() {
    // :5278-5282 — processedCoordinates subtracts the RESOLVED def's Origin;
    // unprocessed hooks receive the raw target (the chest passes false and
    // re-derives the top-left itself via OriginToTopLeft, Chest.cs:562).
    let w = world();
    let data = instance(21, 0, 0);
    let processed = TileObjectDef {
        origin: Point16::new(1, 2),
        hook_post_place_my_player: PlacementHook {
            hook: Some(coord_hook),
            callback: "test",
            bad_return: -1,
            bad_response: 0,
            processed_coordinates: true,
        },
        ..Default::default()
    };
    call_post_placement_player_hook_with_def(&w, 10, 12, 21, 0, 1, &processed, &data);
    assert_eq!((SEEN_X.load(Ordering::SeqCst), SEEN_Y.load(Ordering::SeqCst)), (9, 10));
    let raw = TileObjectDef {
        hook_post_place_my_player: PlacementHook {
            processed_coordinates: false,
            ..processed.hook_post_place_my_player
        },
        ..processed
    };
    call_post_placement_player_hook_with_def(&w, 10, 12, 21, 0, 1, &raw, &data);
    assert_eq!((SEEN_X.load(Ordering::SeqCst), SEEN_Y.load(Ordering::SeqCst)), (10, 12));
}

static SEEN_ALT: AtomicI32 = AtomicI32::new(0);
fn alt_hook(_w: &World, _x: i32, _y: i32, _k: u16, _s: i32, _d: i32, alt: i32) -> i32 {
    SEEN_ALT.store(alt, Ordering::SeqCst);
    0
}

#[test]
fn w4_d114_post_hook_reads_data_alternate_not_the_parameter() {
    // :5272/:5283 — the body reads `data.alternate` everywhere; the standalone
    // `alternate` parameter is never read (kept 1:1 in the port signature).
    let w = world();
    let def = TileObjectDef {
        hook_post_place_my_player: PlacementHook {
            hook: Some(alt_hook),
            callback: "test",
            bad_return: -1,
            bad_response: 0,
            processed_coordinates: false,
        },
        ..Default::default()
    };
    let data = instance(21, 0, 3);
    call_post_placement_player_hook_with_def(&w, 10, 12, 21, 0, 1, &def, &data);
    assert_eq!(SEEN_ALT.load(Ordering::SeqCst), 3);
    // The public wrapper is the only entry point carrying the standalone
    // `alternate` argument: pass a value differing from `data.alternate` (7
    // vs 3). The registry def's hook is still `None` (S1-F-7 wave B), so the
    // observable result is `false`; the data.alternate payload itself is
    // pinned through `_with_def` above.
    let registry_def = def_for_tile(21).unwrap();
    assert!(registry_def.hook_post_place_my_player.hook.is_none());
    assert!(!call_post_placement_player_hook(
        &w, 10, 12, 21, 0, 1, /* alternate */ 7, &data
    ));
}

// ---- OriginToTopLeft (TileObjectData.cs:5286-5293) ----

#[test]
fn w4_d114_origin_to_top_left_shifts_by_resolved_origin() {
    // Chest 21: Origin (0,1) (:3463) — the anchor row is the BOTTOM row.
    assert_eq!(origin_to_top_left(21, 0, Point16::new(10, 12)), Point16::new(10, 11));
    // Oasis plants 530: Origin (1,1) (Style3x2 :3172, chain :3267-3273).
    assert_eq!(origin_to_top_left(530, 0, Point16::new(10, 12)), Point16::new(9, 11));
    // Sub-tile resolution: piano 87 style 15 keeps Origin (1,1) (:3246 CopyFrom).
    assert_eq!(origin_to_top_left(87, 15, Point16::new(10, 12)), Point16::new(9, 11));
}

#[test]
fn w4_d114_origin_to_top_left_leaves_unresolved_points_unchanged() {
    // :5288 — `tileData != null` gates the shift: unregistered dirt 1 keeps
    // the point.
    assert_eq!(origin_to_top_left(1, 0, Point16::new(10, 12)), Point16::new(10, 12));
}

#[test]
fn w4_d114_negative_style_port_degradation_origin_to_top_left_unchanged() {
    // PORT DEGRADATION (documented deviation, docs/ANALYSIS.md W4-d114): C#
    // `GetTileData` throws ArgumentOutOfRangeException for style < 0
    // (:5133-5136); the port keeps the point unchanged.
    assert_eq!(origin_to_top_left(21, -1, Point16::new(10, 12)), Point16::new(10, 12));
}

// ---- CheckWaterDeath/CheckLavaDeath(type, style) (:5074-5106) ----

#[test]
fn w4_d114_water_death_style_def_wins_when_not_global() {
    // Torch 4: UsesGlobalLiquidChecks false, WaterDeath true (StyleTorch
    // :4591, Main.tileWaterDeath[4] true, Main.cs:8348) → true; the style-8
    // underwater sub-tile sets WaterDeath = false (:4610) → false despite
    // the global table — the STYLE resolution matters on the water side too.
    assert!(check_water_death_for_style(4, 0));
    assert!(!check_water_death_for_style(4, 8));
    // Fireplace 405 / shadow candle 646 / peace candle 372: WaterDeath false
    // in the def (no WaterDeath assignment in their chains) but present in
    // Main.tileWaterDeath (Main.cs:8595/:9790/:9794) → the DEF wins: false.
    for kind in [405u16, 646, 372] {
        assert!(!def_for_tile(kind).unwrap().uses_global_liquid_checks);
        assert!(!def_for_tile(kind).unwrap().water_death);
        assert!(!check_water_death_for_style(kind, 0));
    }
    // Campfire 215 (TileID.cs:616): WaterDeath true (global table too, Main.cs:8347) → true.
    assert!(check_water_death_for_style(215, 0));
}

#[test]
fn w4_d114_water_death_style_natural_objects_read_the_global_table() {
    // ApplyNaturalObjectRules (:1847-1851) sets UsesGlobalLiquidChecks — the
    // def's own flags stop mattering. Life fruit 236 sets WaterDeath = true
    // (:4005) but is natural (:4003) and 236 is NOT in Main.tileWaterDeath
    // → false (the global table wins over the def flag).
    let def = def_for_tile(236).unwrap();
    assert!(def.uses_global_liquid_checks && def.water_death);
    assert!(!check_water_death_for_style(236, 0));
    // Unregistered kinds answer the global table: vines 51 (Main.cs:8349)
    // true, dirt 1 false; 697 (:8350) true.
    assert!(check_water_death_for_style(51, 0));
    assert!(check_water_death_for_style(697, 0));
    assert!(!check_water_death_for_style(1, 0));
}

#[test]
fn w4_d114_negative_style_port_degradation_water_death_reads_global_table() {
    // PORT DEGRADATION (documented deviation, docs/ANALYSIS.md W4-d114): C#
    // `GetTileData` throws ArgumentOutOfRangeException for style < 0
    // (:5133-5136); the port falls back to the global table. Positive-style
    // counterparts above pin the C#-defined path.
    assert!(check_water_death_for_style(215, -1));
    assert!(!check_water_death_for_style(1, -1));
}

#[test]
fn w4_d114_lava_death_style_def_vs_global_and_subtile_resolution() {
    // Piano 87 base: LavaDeath true (Style3x2 :3179) → true; style 15 sub-tile
    // sets LavaDeath = false (:3247) → false — the STYLE resolution matters.
    assert!(check_lava_death_for_style(87, 0));
    assert!(!check_lava_death_for_style(87, 15));
    assert!(!def_for_tile(87).unwrap().uses_global_liquid_checks);
    // Natural objects read Main.tileLavaDeath: oasis plants 530 def LavaDeath
    // false (:3269) but natural (:3272) and Main.tileLavaDeath[530] = true
    // (Main.cs:7673) → true. Ash plants 637 def LavaDeath true (inherited
    // from Style1x1Plant_Height22 :4286) but natural (:4323) and
    // Main.tileLavaDeath[637] = false (Main.cs:7669) → false. Grass 3:
    // natural (:4299), table true (Main.cs:8354) → true.
    assert!(check_lava_death_for_style(530, 0));
    assert!(!check_lava_death_for_style(637, 0));
    assert!(check_lava_death_for_style(3, 0));
    // Unregistered dirt 1: not in the lava-death table → false.
    assert!(!check_lava_death_for_style(1, 0));
}

// ---- ApplyNaturalObjectRules census (:1847-1851, all 25 call sites) ----

#[test]
fn w4_d114_apply_natural_object_rules_flag_census() {
    // Every `ApplyNaturalObjectRules()` call site in Initialize sets
    // UsesCustomCanPlace = false + UsesGlobalLiquidChecks = true (:1849-1850).
    // Top-level kinds, by call-site line: 530 (:3272), 28 (:3550), 31 (:3996),
    // 236 (:4003), 238 (:4020), the plant band 3/24/71/110/201/61/637
    // (:4299-4323) and 73/74/113 (:4327-4335), 184 (:4688), the Style1x1Drip
    // base (:4708, copied by 373/374/375 :4710-4715 and 461/709), 233
    // (:4968), 185 (:4979), 165 (:4993).
    for kind in [
        530u16, 28, 31, 236, 238, 3, 24, 71, 110, 201, 61, 637, 73, 74, 113, 184, 373, 374,
        375, 461, 709, 233, 185, 165,
    ] {
        let def = def_for_tile(kind)
            .unwrap_or_else(|| panic!("kind {kind} registered (addTile census)"));
        assert!(def.uses_global_liquid_checks, "kind {kind} natural (:1850)");
        assert!(!def.uses_custom_can_place, "kind {kind} natural (:1849)");
    }
    // The sub-tile call sites: 233 sub0 (:4973), 185 sub0 (:4984), 165 sub0/1/2
    // (:4996/:5002/:5009) — each carries the flags on the SUB-TILE def.
    for (kind, style) in [(233u16, 0), (185, 0), (165, 0), (165, 1), (165, 2)] {
        let sub = get_tile_data(def_for_tile(kind).unwrap(), style, 0).unwrap();
        assert!(sub.uses_global_liquid_checks, "{kind} sub{style} (:1850)");
        assert!(!sub.uses_custom_can_place, "{kind} sub{style} (:1849)");
    }
    // The 184 alternates (:4689-4700, addAlternate 33/66/99 at :4692/:4696/
    // :4700) CopyFrom the natural newTile — the flags ride the copy
    // (alternate indices 1..=3).
    let base = def_for_tile(184).unwrap();
    assert_eq!(base.alternates.len(), 3, "addAlternate 33/66/99");
    for alt in 1..=3 {
        let a = get_tile_data(base, 0, alt).unwrap();
        assert!(a.uses_global_liquid_checks, "184 alt{alt} copies :4688");
        assert!(!a.uses_custom_can_place);
    }
}
