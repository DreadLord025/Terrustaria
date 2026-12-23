//! Biome probes and the background/water style state machines that follow the
//! camera: `Main.CalculateWaterStyle` and the `DrawBG` style/alpha transitions.

use tr_core::scene::SceneMetrics;
use tr_core::World;

/// `Main.CalculateWaterStyle(ignoreFountains: true)` (`Main.cs:58997-59063`):
/// the `Misc/water_*` style index for the biome the scene scan sees. 0 is the
/// forest default, 2 corrupt, 3 jungle, 4 hallow, 5 snow, 6 desert (12
/// underground desert), 7 shallow cave, 8 deep cave, 9 blood moon, 10
/// crimson/mushroom, 13 ocean; lava (1), honey (11) and shimmer (14) are
/// per-liquid and never depend on the biome. The sheet comes from
/// `Main.bgStyle` (`:59007-59062`) and `Main.SceneMetrics` — NOT from a camera
/// tile probe. This is the capture path's caller (`CaptureBiome.cs:158`
/// `CalculateWaterStyle(ignoreFountains: true)`); the draw/rain consumers use
/// [`calculate_water_style_with_fountain`].
pub(crate) fn calculate_water_style(
    world: &World,
    metrics: &SceneMetrics,
    bg_style: i32,
) -> usize {
    // The `ignoreFountains: true` wrapper pins the head arm off.
    calculate_water_style_impl(
        world,
        metrics,
        bg_style,
        metrics.active_fountain_color,
        true,
    )
}

/// `Main.CalculateWaterStyle(ignoreFountains: false)` — the fountain HEAD arm
/// (`Main.cs:58999-59002`): `SceneMetrics.ActiveFountainColor >= 0` returns the
/// fountain's colour outright, BEFORE the blood-moon and bgStyle arms. The
/// colour comes from the tile-207 flowing-frame scan (`SceneMetrics.cs:485-525`,
/// `tr_core::scene::SceneMetrics::active_fountain_color` — the SwitchFountain
/// frameY ±72 flip feeds it); -1 = no flowing fountain in the scan area.
pub(crate) fn calculate_water_style_with_fountain(
    world: &World,
    metrics: &SceneMetrics,
    bg_style: i32,
    active_fountain_color: i32,
) -> usize {
    calculate_water_style_impl(
        world,
        metrics,
        bg_style,
        active_fountain_color,
        false,
    )
}

/// The verbatim `Main.CalculateWaterStyle` body (`Main.cs:58997-59063`): the
/// fountain head arm (unless `ignore_fountains`), the blood-moon night arm, then
/// the `Main.bgStyle` switch. `remixWorld` is the world seed flag
/// (`Main.cs:59023`/`:59035` → `Minecart`-era remix seeds).
fn calculate_water_style_impl(
    world: &World,
    metrics: &SceneMetrics,
    bg_style: i32,
    active_fountain_color: i32,
    ignore_fountains: bool,
) -> usize {
    // `Main.cs:58999-59002`: any non-negative fountain colour wins over every
    // biome arm below (the `ignoreFountains` caller skips it).
    if active_fountain_color >= 0 && !ignore_fountains {
        return active_fountain_color as usize;
    }
    // `Main.cs:59003-59006`: a blood-moon night is the blood sheet 9.
    if world.blood_moon && !world.day_time {
        return 9;
    }
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    // `Main.cs:59007-59062`: the bgStyle switch, verbatim.
    match bg_style {
        1 | 5 => 2,
        3 => 3,
        8 | 14 => 10,
        6 | 13 => 4,
        7 => 5,
        2 => {
            if remix {
                6
            } else if metrics.below_surface {
                12
            } else {
                6
            }
        }
        4 => 13,
        _ => {
            if remix {
                if (metrics.tile_center.1 as f64) > world.rock_layer {
                    return 7;
                }
                if metrics.below_surface {
                    return 8;
                }
            } else {
                if (metrics.tile_center.1 as f64) > world.rock_layer + 40.0 {
                    // `ZoneGlowshroom` picks 7 (`Main.cs:59050-59053`); the
                    // flag is `EnoughTilesForGlowingMushroom` overridden by
                    // the dual-dungeons scan (`SceneMetrics.cs:716-724`).
                    if metrics.zone_glowshroom {
                        return 7;
                    }
                    return 8;
                }
                if metrics.below_surface {
                    return 7;
                }
            }
            0
        }
    }
}

/// `Main.DrawBG_HandleBackgroundTransition` plus the `bgDelay` branch of
/// `Main.DrawBG`. Delay is 60 frames when entering a forest style, 30 otherwise;
/// after the switch `bgDelay` becomes -60 and holds a 60-frame cooldown.
///
/// The C#'s instant-swap arm (`Main.cs:65793-65802`) lives in
/// [`advance_bg_style_with_instant_menu`]: gated on both styles forest
/// (`SurfaceBackgroundID.Sets.IsForest`) AND
/// `WorldGen.GetCurrentBackgroundOfStyle` equal (`WorldGen.cs:8044-8062`: slot
/// 0→`treeBG1`, 10→`treeBG2`, 11→`treeBG3`, 12→`treeBG4`), it sets
/// `instantBGTransitionCounter = 1` and returns, so the same-frame
/// `instantBGTransitionCounter > 0` block (`Main.cs:65763-65768`) adopts the
/// style with `backgroundLayerTransitionSpeed = 1f`. The handler only runs on
/// `preferred != bgStyle` (`Main.cs:65719-65722`) — where the arm sits here.
/// The forest slots 10/11/12 *are* preferred (`WorldGen.RandomizeTreeStyle`
/// rolls real `treeX` bands for 4200/6400/8400 worlds), but on a generated
/// world the arm stays unreachable because `WorldGen.RandomizeBackgrounds`
/// keeps `treeBG1..4` pairwise-distinct (`WorldGen.cs:7895-7914`, mirrored by
/// `worldgen/bg_rolls.rs`); it goes live on imported/edited worlds whose
/// `treeBG` values collide.
///
/// [`advance_bg_style`] is a test-only 3-arg helper (no instant counter / tree
/// slots). The live caller (`app::update_bg_visibility`, `app/mod.rs:3893`)
/// calls [`advance_bg_style_with_instant_menu`] with the live `App::bg_instant`,
/// `World::forest_bg_styles` and `menu_open`.
#[allow(dead_code)] // test-only helper (the live caller uses advance_bg_style_with_instant_menu)
pub(crate) fn advance_bg_style(style: &mut i32, delay: &mut i32, preferred: i32) {
    let mut instant = 0;
    advance_bg_style_with_instant(style, delay, preferred, &mut instant, [0, 1, 2, 3]);
}

/// `WorldGen.GetCurrentBackgroundOfStyle` (`WorldGen.cs:8044-8062`) for the
/// four forest slots; every other style falls to the `-1` default (the instant
/// arm is forest-gated before it reads this).
fn current_bg_of_style(style: i32, forest_bgs: [i32; 4]) -> i32 {
    match style {
        0 => forest_bgs[0],
        10 => forest_bgs[1],
        11 => forest_bgs[2],
        12 => forest_bgs[3],
        _ => -1,
    }
}

/// The full `DrawBG_HandleBackgroundTransition` port: the forest instant-swap
/// arm (`Main.cs:65793-65802`) plus the delay path. `instant` is
/// `Main.instantBGTransitionCounter` (`App::bg_instant`), `forest_bgs` is
/// `WorldGen.treeBG1..4` (`World::forest_bg_styles`); the caller adopts a set
/// counter on the same frame (`Main.cs:65763-65768`).
///
/// This 5-arg entry keeps `game_menu = false` for the test helpers; the live
/// caller (`app::update_bg_visibility`, `app/mod.rs:3893`) calls
/// [`advance_bg_style_with_instant_menu`] with `menu_open`, which carries the
/// C#'s `!gameMenu` gate on the instant arm (`Main.cs:65793`).
#[allow(dead_code)] // test helper; app::update_bg_visibility calls the _menu entry
pub(crate) fn advance_bg_style_with_instant(
    style: &mut i32,
    delay: &mut i32,
    preferred: i32,
    instant: &mut i32,
    forest_bgs: [i32; 4],
) {
    advance_bg_style_with_instant_menu(style, delay, preferred, instant, forest_bgs, false);
}

/// [`advance_bg_style_with_instant`] with the `Main.gameMenu` input
/// (`Main.cs:65793`): the forest instant arm is `!gameMenu & flag & flag2`.
/// While the menu is open the arm is skipped and the handler falls through to
/// the delay path (`bgDelay++`, `:65803-65813`). `app::update_bg_visibility`
/// (`app/mod.rs:3893`) passes `menu_open` and the live `App::bg_instant`.
pub(crate) fn advance_bg_style_with_instant_menu(
    style: &mut i32,
    delay: &mut i32,
    preferred: i32,
    instant: &mut i32,
    forest_bgs: [i32; 4],
    game_menu: bool,
) {
    // `SurfaceBackgroundID.Sets.IsForest`: 0 and the four forest set styles.
    fn is_forest(style: i32) -> bool {
        matches!(style, 0 | 10 | 11 | 12)
    }
    if *delay < 0 {
        *delay += 1;
    } else if preferred != *style {
        // `Main.cs:65791-65802` — `!gameMenu & flag & flag2` and the same
        // current background means the swap is instant; the delay never
        // accrues. With `game_menu` true the arm is skipped and the delay
        // path below runs.
        if !game_menu
            && is_forest(*style)
            && is_forest(preferred)
            && current_bg_of_style(*style, forest_bgs) == current_bg_of_style(preferred, forest_bgs)
        {
            *instant = 1;
            return;
        }
        let new_is_forest = is_forest(preferred);
        let wait = if new_is_forest { 60 } else { 30 };
        *delay += 1;
        if *delay > wait {
            *delay = -60;
            *style = preferred;
            if new_is_forest {
                *delay = 0;
            }
        }
    } else if *delay > 0 {
        *delay -= 1;
    }
}

/// `SurfaceBackgroundID.Sets.IsDesertVariant` (`ID/SurfaceBackgroundID.cs`):
/// the four styles whose per-biome desert sets can swap without a fade.
fn is_desert_variant(style: i32) -> bool {
    matches!(style, 2 | 5 | 13 | 14)
}

/// `Main.UpdateBGVisibility_FrontLayer_IsDesertVariantSwap`
/// (`Main.cs:65849-65872`): both styles must be desert variants, and both
/// must have a `Main.desertBackgroundSet` row for their biome
/// (`BackgroundVariant.HasAny`). `desert_set` is `World::desert_bg_set()`'s
/// [Pure, Corrupt, Crimson, Hallow] table.
fn is_desert_variant_swap(target: i32, original: i32, desert_set: &[[i32; 3]; 4]) -> bool {
    if target == original || !is_desert_variant(target) || !is_desert_variant(original) {
        return false;
    }
    let has_any = |style: i32| match style {
        2 => tr_core::world::desert_variant_has_any(desert_set[0]),
        5 => tr_core::world::desert_variant_has_any(desert_set[1]),
        13 => tr_core::world::desert_variant_has_any(desert_set[3]),
        14 => tr_core::world::desert_variant_has_any(desert_set[2]),
        _ => false,
    };
    has_any(target) && has_any(original)
}

/// The far-layer indexes a style targets (`Main.UpdateBGVisibility_BackLayer`,
/// `Main.cs:65874-65938`). Mushroom (9) targets *two* layers: 0 and 6.
fn far_layer_targets(style: i32, jungle_bg: i32, hallow_bg: i32) -> [Option<usize>; 2] {
    let one = |i: usize| [Some(i), None];
    match style {
        2 => one(1),
        // Jungle: `jungleBG == 5` sits behind the forest far layer.
        3 => one(if jungle_bg == 5 { 15 } else { 0 }),
        // Corrupt, and the corrupt/crimson desert-variant styles.
        1 | 5 | 13 | 14 => one(2),
        // Hallow: `hallowBG == 3` has its own far layer.
        6 => one(if hallow_bg == 3 { 6 } else { 2 }),
        4 => one(3),
        7 => one(4),
        8 => one(5),
        9 => [Some(0), Some(6)],
        10 | 11 | 12 => one(style as usize),
        _ => one(0),
    }
}

/// `Main.GetPreferredBGStyleForPlayer`'s desert branch (`Main.cs:65967-65980`):
/// `(corrupt && evil > blood && evil > holy) ? 5 : ((crimson && blood > holy)
/// ? 14 : (!hallow ? 2 : 13))`. Pure so the branch order is witnessable
/// without an `App`.
pub(crate) fn desert_preferred_style(
    zone_corrupt: bool,
    zone_crimson: bool,
    zone_hallow: bool,
    evil: i32,
    blood: i32,
    holy: i32,
) -> i32 {
    if zone_corrupt && evil > blood && evil > holy {
        5
    } else if zone_crimson && blood > holy {
        14
    } else if !zone_hallow {
        2
    } else {
        13
    }
}

/// `Main.UpdateBGVisibility_BackLayer` + `Main.UpdateBGVisibility_FrontLayer`
/// (`Main.cs:65816-65938`), the cross-fade half of `Main.DrawBG`.
///
/// The front array is indexed by *style* (so hallow 6, crimson 8, mushroom 9);
/// the far array uses the biome-layer index of `UpdateBGVisibility_BackLayer`.
/// `desert_set` feeds the desert-variant swap guard (`Main.cs:65838`,
/// `:66031`): while the incoming variant's own alpha is below 1, the outgoing
/// variant keeps its alpha (no fade-out) when both sets `HasAny`.
pub(crate) fn advance_bg_alphas(
    front: &mut [f32; 16],
    far: &mut [f32; 16],
    style: i32,
    jungle_bg: i32,
    hallow_bg: i32,
    desert_set: &[[i32; 3]; 4],
    speed: f32,
) {
    // `DrawBG_ModifyBGFarBackLayerAlpha` (`Main.cs:66020-66036`): the wanted
    // layers grow, every other non-zero layer fades out — unless the
    // desert-variant swap holds it (`:66031`). The C# passes the *far target
    // index* as `targetBiome` to the style-keyed swap predicate; for the four
    // desert-variant styles that index is 2 (Pure), so the guard fires only
    // when the outgoing far slot is itself a desert-variant style id with a
    // set — which the far indexing never produces (slots 5/13/14 stay 0).
    // The verbatim call is kept so the shape matches; it is inert by
    // construction, exactly like the original's.
    let targets = far_layer_targets(style, jungle_bg, hallow_bg);
    let far_target = targets[0].unwrap_or(0) as i32;
    // Index loop, not `iter_mut`: the guard reads the LIVE array
    // (`Main.bgAlphaFarBackLayer[desiredBG]`), so a slot already visited this
    // pass is seen at its updated value — the C#'s order, verbatim.
    for i in 0..16 {
        let flag = targets.contains(&Some(i));
        if flag
            || (far[i] != 0.0
                && (!is_desert_variant_swap(far_target, i as i32, desert_set)
                    || !(far[far_target as usize] < 1.0)))
        {
            far[i] = (far[i] + if flag { speed } else { -speed }).clamp(0.0, 1.0);
        }
    }
    // `UpdateBGVisibility_FrontLayer` (`Main.cs:65816-65847`): the target layer
    // fades in, the rest out — a desert-variant swap holds the outgoing layer
    // until the incoming one reaches 1 (`:65838`). Same live-array read.
    for i in 0..16 {
        if style == i as i32 {
            front[i] = (front[i] + speed).min(1.0);
        } else if front[i] != 0.0
            && (!is_desert_variant_swap(style, i as i32, desert_set)
                || !(front[style as usize] < 1.0))
        {
            front[i] = (front[i] - speed).max(0.0);
        }
    }
}

#[cfg(test)]
mod water_style_tests {
    use super::*;

    fn test_world() -> World {
        let mut w = World::new("t".into(), 600, 800);
        w.world_surface = 200.0;
        w.rock_layer = 360.0;
        w.column_surface = vec![200; 600];
        w
    }

    fn metrics_at(y: i32) -> SceneMetrics {
        let mut m = SceneMetrics::new();
        m.tile_center = (300, y);
        m.below_surface = (y as f64) > 200.0;
        m
    }

    #[test]
    fn the_water_sheet_follows_main_bg_style() {
        // `Main.cs:59007-59062`: corrupt (bgStyle 1/5) -> 2, jungle (3) -> 3,
        // crimson/mushroom (8/14) -> 10, hallow (6/13) -> 4, snow (7) -> 5,
        // beach (4) -> 13, forest (0) -> the default cave walk.
        let w = test_world();
        let m = metrics_at(150);
        for (style, sheet) in [
            (1, 2),
            (5, 2),
            (3, 3),
            (8, 10),
            (14, 10),
            (6, 4),
            (13, 4),
            (7, 5),
            (4, 13),
            (0, 0),
        ] {
            assert_eq!(
                calculate_water_style(&w, &m, style),
                sheet,
                "bgStyle {style}"
            );
        }
    }

    #[test]
    fn a_blood_moon_night_is_sheet_nine() {
        // `Main.cs:59003-59006`: `bloodMoon && !dayTime` -> 9, BEFORE bgStyle.
        let mut w = test_world();
        w.blood_moon = true;
        w.day_time = false;
        let m = metrics_at(150);
        for style in [0, 1, 3, 4, 7] {
            assert_eq!(calculate_water_style(&w, &m, style), 9, "bgStyle {style}");
        }
        // Daytime keeps the bgStyle arm.
        w.day_time = true;
        assert_eq!(calculate_water_style(&w, &m, 7), 5);
    }

    #[test]
    fn desert_bg_style_is_six_and_twelve_underground() {
        // `Main.cs:59022-59031`: bgStyle 2 -> 12 below the surface, else 6.
        let w = test_world();
        assert_eq!(calculate_water_style(&w, &metrics_at(150), 2), 6);
        assert_eq!(calculate_water_style(&w, &metrics_at(250), 2), 12);
    }

    #[test]
    fn the_forest_default_reads_the_scene_bands() {
        // `Main.cs:59034-59061`: the default arm's `TileCenter.Y` bands.
        let w = test_world();
        assert_eq!(calculate_water_style(&w, &metrics_at(150), 0), 0);
        assert_eq!(calculate_water_style(&w, &metrics_at(250), 0), 7);
        // Past `rockLayer + 40` -> 8 (no glowshroom in the scan).
        assert_eq!(calculate_water_style(&w, &metrics_at(450), 0), 8);
    }

    #[test]
    fn the_cave_arm_reads_zone_glowshroom_not_the_raw_tile_count() {
        // `Main.cs:59050-59053`: the default arm tests `SceneMetrics.ZoneGlowshroom`,
        // which `SceneMetrics.cs:716-724` overwrites from the dual-dungeons scan.
        let w = test_world();
        let mut m = metrics_at(450);
        m.mushroom_tile_count = 100; // `EnoughTilesForGlowingMushroom` is true
        m.zone_glowshroom = false; // the dual-dungeon override cleared the zone
        assert!(m.enough_tiles_for_glowing_mushroom());
        assert_eq!(
            calculate_water_style(&w, &m, 0),
            8,
            "the raw tile count must not pick sheet 7"
        );
        m.zone_glowshroom = true;
        assert_eq!(calculate_water_style(&w, &m, 0), 7, "ZoneGlowshroom picks 7");
    }

    /// E6-4 numeric: the scene scan's tile counts decide the band. Snow needs
    /// `SnowTileCount >= 1500` (300 on skyblock); desert needs
    /// `max(0, SandTileCount - OceanSandTileCount) >= 1500`
    /// (`SceneMetrics.cs:154-176`, `:258-262`, `:665`). Only then does the water sheet
    /// take the bgStyle arm the preferred-background pick would choose.
    #[test]
    fn the_zone_bands_come_from_the_scan_counts() {
        let w = test_world();
        let mut m = metrics_at(150);
        m.skyblock_low_tiles = false;
        m.snow_tile_count = 1500;
        m.tile_center.0 = 500; // inland for a 1000-wide scan (no beach band)
        m.calculate_zones(200.0, 600, 360.0, 1000, 800, false, false);
        assert!(m.zone_snow, "1500 snow tiles = snow band");
        assert_eq!(calculate_water_style(&w, &m, 7), 5);
        // The non-vacuous link: the zone picks the bgStyle the sheet reads.
        let mut probe = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        probe.scene_metrics = m;
        assert_eq!(probe.preferred_bg_style(), 7, "zone_snow -> bgStyle 7");

        let mut m = metrics_at(150);
        m.snow_tile_count = 1499;
        m.calculate_zones(200.0, 600, 360.0, 600, 800, false, false);
        assert!(!m.zone_snow, "1499 < 1500 normal");
        assert_eq!(calculate_water_style(&w, &m, 0), 0);

        // Skyblock lowers the snow threshold to 300.
        let mut m = metrics_at(150);
        m.skyblock_low_tiles = true;
        m.snow_tile_count = 300;
        m.calculate_zones(200.0, 600, 360.0, 600, 800, false, false);
        assert!(m.zone_snow, "300 snow tiles = skyblock band");

        // Desert uses `max(0, SandTileCount - OceanSandTileCount) >= 1500`
        // (`SceneMetrics.cs:665`, threshold `:166-176`/`:262`); `aggregate_tile_counts` derives
        // the value from the raw counts (witnessed in tr-core's `scene` tests).
        let mut m = metrics_at(150);
        m.desert_sand_tile_count = 1500;
        m.tile_center.0 = 500; // inland
        m.calculate_zones(200.0, 600, 360.0, 1000, 800, false, false);
        assert!(m.zone_desert, "1500 desert sand tiles = desert band");
        assert_eq!(calculate_water_style(&w, &m, 2), 6);
        probe.scene_metrics = m;
        assert_eq!(probe.preferred_bg_style(), 2, "pure zone_desert -> bgStyle 2");
        let mut m = metrics_at(150);
        m.desert_sand_tile_count = 1499;
        m.calculate_zones(200.0, 600, 360.0, 1000, 800, false, false);
        assert!(!m.zone_desert, "1499 < 1500 normal");
    }

    /// E6-3 numeric: the beach band is `WorldGen.oceanDepths` (`x < 380` /
    /// `x > maxTilesX-380`, above `(worldSurface + rockLayer)/2 + 40`), not the
    /// old ±200-tile probe. `ZoneBeach` -> bgStyle 4 -> water 13.
    #[test]
    fn the_beach_band_is_ocean_depths() {
        let w = test_world();
        let m = metrics_at(150);
        // oceanLevel = (200 + 360)/2 + 40 = 320.
        assert!(tr_core::scene::ocean_depths(200.0, 360.0, 379, 1000, 150));
        assert!(!tr_core::scene::ocean_depths(200.0, 360.0, 380, 1000, 150));
        assert!(!tr_core::scene::ocean_depths(200.0, 360.0, 620, 1000, 150));
        assert!(tr_core::scene::ocean_depths(200.0, 360.0, 621, 1000, 150));
        // Below oceanLevel: no beach.
        assert!(!tr_core::scene::ocean_depths(200.0, 360.0, 100, 1000, 321));
        assert_eq!(calculate_water_style(&w, &m, 4), 13);
    }

    /// The `CalculateWaterStyle` fountain HEAD arm (`Main.cs:58999-59002`):
    /// `ActiveFountainColor >= 0` returns the colour outright, BEFORE the
    /// blood-moon and bgStyle arms. 12 (underground-desert fountain) and 9
    /// (blood fountain) are colours no non-fountain arm produces here.
    #[test]
    fn the_fountain_head_arm_outranks_every_biome_arm() {
        let w = test_world();
        let m = metrics_at(150);
        for colour in [0, 12, 3, 5, 2, 10, 4, 9, 8, 6] {
            assert_eq!(
                calculate_water_style_with_fountain(&w, &m, 2, colour),
                colour as usize,
                "the :58999 head arm returns ActiveFountainColor verbatim"
            );
        }
    }

    /// The `ignoreFountains` boundary: -1 (no flowing fountain — the scan
    /// reset, `SceneMetrics.cs:820`) falls through to the bgStyle walk, and
    /// the capture caller (`CaptureBiome.cs:158`,
    /// `CalculateWaterStyle(ignoreFountains: true)`) never sees a fountain
    /// colour even when one flows.
    #[test]
    fn no_fountain_falls_through_and_the_capture_path_ignores_fountains() {
        let w = test_world();
        let mut m = metrics_at(150);
        m.active_fountain_color = -1;
        assert_eq!(calculate_water_style_with_fountain(&w, &m, 7, -1), 5);
        assert_eq!(calculate_water_style(&w, &m, 7), 5);
        // ...while the draw/rain consumers pick the fountain up.
        assert_eq!(calculate_water_style_with_fountain(&w, &m, 7, 4), 4);
        // The `ignoreFountains: true` wrapper skips the colour even when the
        // scan reports one.
        m.active_fountain_color = 4;
        assert_eq!(calculate_water_style(&w, &m, 7), 5);
    }
}

#[cfg(test)]
mod bg_transition_tests {
    use super::*;

    /// The style-0 desert set: only Pure has rows (`WorldGen.cs:7505-7508`),
    /// so every variant-vs-variant swap guard is false.
    const NO_DESERT: [[i32; 3]; 4] = [[21, 20, -1], [-1, -1, -1], [-1, -1, -1], [-1, -1, -1]];

    #[test]
    fn switching_into_a_non_forest_style_waits_thirty_frames() {
        // `DrawBG_HandleBackgroundTransition`: delay 30, switch when bgDelay > 30.
        let (mut style, mut delay) = (0, 0);
        for _ in 0..30 {
            advance_bg_style(&mut style, &mut delay, 7);
        }
        assert_eq!((style, delay), (0, 30));
        advance_bg_style(&mut style, &mut delay, 7);
        assert_eq!((style, delay), (7, -60));
    }

    #[test]
    fn switching_into_forest_waits_sixty_frames_and_resets_the_delay() {
        let (mut style, mut delay) = (7, 0);
        for _ in 0..60 {
            advance_bg_style(&mut style, &mut delay, 0);
        }
        assert_eq!((style, delay), (7, 60));
        advance_bg_style(&mut style, &mut delay, 0);
        assert_eq!((style, delay), (0, 0));
    }

    #[test]
    fn negative_delay_is_a_sixty_frame_cooldown() {
        let (mut style, mut delay) = (7, -60);
        for _ in 0..60 {
            advance_bg_style(&mut style, &mut delay, 7);
            assert_eq!(style, 7);
        }
        assert_eq!(delay, 0);
        // Returning to style 0 is a forest style, so it waits 60 frames.
        for _ in 0..31 {
            advance_bg_style(&mut style, &mut delay, 0);
        }
        assert_eq!((style, delay), (7, 31));
        for _ in 0..30 {
            advance_bg_style(&mut style, &mut delay, 0);
        }
        assert_eq!(style, 0);
    }

    #[test]
    fn colliding_tree_bg_slots_swap_a_forest_style_instantly() {
        // `Main.cs:65793-65802`: both styles forest AND the same
        // `GetCurrentBackgroundOfStyle` → `instantBGTransitionCounter = 1`,
        // no delay accrued. Slots 1 and 2 collide (an imported/edited world).
        let (mut style, mut delay, mut instant) = (10, 0, 0);
        advance_bg_style_with_instant(&mut style, &mut delay, 11, &mut instant, [3, 7, 7, 9]);
        assert_eq!((style, delay, instant), (10, 0, 1));
    }

    #[test]
    fn game_menu_skips_the_forest_instant_swap_and_accrues_delay() {
        // `Main.cs:65793`: `!gameMenu & flag & flag2` — with the menu open the
        // colliding-slot forest pair falls through to `bgDelay++` (`:65803-65813`)
        // instead of setting `instantBGTransitionCounter = 1`.
        let (mut style, mut delay, mut instant) = (10, 0, 0);
        advance_bg_style_with_instant_menu(
            &mut style,
            &mut delay,
            11,
            &mut instant,
            [3, 7, 7, 9],
            true,
        );
        assert_eq!((style, delay, instant), (10, 1, 0));
        // The 60-frame forest delay still applies to the colliding pair.
        let (mut style, mut delay, mut instant) = (10, 60, 0);
        advance_bg_style_with_instant_menu(
            &mut style,
            &mut delay,
            11,
            &mut instant,
            [3, 7, 7, 9],
            true,
        );
        assert_eq!((style, delay, instant), (11, 0, 0));
        // A closed menu keeps the instant arm.
        let (mut style, mut delay, mut instant) = (10, 0, 0);
        advance_bg_style_with_instant_menu(
            &mut style,
            &mut delay,
            11,
            &mut instant,
            [3, 7, 7, 9],
            false,
        );
        assert_eq!((style, delay, instant), (10, 0, 1));
    }

    #[test]
    fn distinct_tree_bg_slots_keep_the_forest_delay() {
        // The generated-world case: `treeBG1..4` are pairwise distinct
        // (`WorldGen.cs:7895-7914`), so 10 → 11 waits the 60 frames.
        let (mut style, mut delay, mut instant) = (10, 0, 0);
        advance_bg_style_with_instant(&mut style, &mut delay, 11, &mut instant, [3, 4, 7, 9]);
        assert_eq!((style, delay, instant), (10, 1, 0));
    }

    #[test]
    fn keeping_the_style_decays_a_positive_delay() {
        let (mut style, mut delay) = (0, 12);
        advance_bg_style(&mut style, &mut delay, 0);
        assert_eq!((style, delay), (0, 11));
    }

    #[test]
    fn snow_cross_fade_moves_both_alpha_sets() {
        let mut front = [0.0; 16];
        let mut far = [0.0; 16];
        front[0] = 1.0;
        far[0] = 1.0;
        // 20 frames at `backgroundLayerTransitionSpeed = 0.05` completes a fade.
        for _ in 0..20 {
            advance_bg_alphas(&mut front, &mut far, 7, 0, 0, &NO_DESERT, 0.05);
        }
        assert_eq!(front[0], 0.0);
        assert_eq!(far[0], 0.0);
        assert_eq!(front[7], 1.0);
        // `UpdateBGVisibility_BackLayer`: snow is far index 4.
        assert_eq!(far[4], 1.0);
        // No other slot may light up.
        assert_eq!(front.iter().filter(|a| **a != 0.0).count(), 1);
        assert_eq!(far.iter().filter(|a| **a != 0.0).count(), 1);
    }

    #[test]
    fn each_supported_style_selects_its_far_layer() {
        for (style, index) in [(0, 0), (2, 1), (4, 3), (7, 4)] {
            let mut front = [0.0; 16];
            let mut far = [0.0; 16];
            advance_bg_alphas(&mut front, &mut far, style, 0, 0, &NO_DESERT, 0.05);
            assert_eq!(front[style as usize], 0.05, "front style {style}");
            assert_eq!(far[index], 0.05, "far style {style}");
        }
    }

    #[test]
    fn every_front_layer_style_is_its_own_alpha_slot() {
        // `Main.bgAlphaFrontLayer` is indexed by `Main.bgStyle` directly, so the
        // five variant styles land on their own slots (`Main.cs:65828-65846`).
        for style in [1, 3, 6, 8, 9] {
            let mut front = [0.0; 16];
            let mut far = [0.0; 16];
            advance_bg_alphas(&mut front, &mut far, style, 0, 0, &NO_DESERT, 0.05);
            assert_eq!(front[style as usize], 0.05, "front style {style}");
            assert_eq!(front.iter().filter(|a| **a != 0.0).count(), 1);
        }
    }

    #[test]
    fn far_layer_mapping_matches_update_bg_visibility_back_layer() {
        // `Main.cs:65874-65938`, with the two WorldGen-dependent branches.
        let far = |style, jungle, hallow| {
            let mut front = [0.0; 16];
            let mut far = [0.0; 16];
            advance_bg_alphas(&mut front, &mut far, style, jungle, hallow, &NO_DESERT, 0.05);
            (0..16).filter(|&i| far[i] > 0.0).collect::<Vec<_>>()
        };
        assert_eq!(far(1, 0, 0), vec![2]); // corrupt
        assert_eq!(far(3, 0, 0), vec![0]); // jungle, jungleBG != 5
        assert_eq!(far(3, 5, 0), vec![15]); // jungle, jungleBG == 5
        assert_eq!(far(6, 0, 0), vec![2]); // hallow, hallowBG != 3
        assert_eq!(far(6, 0, 3), vec![6]); // hallow, hallowBG == 3
        assert_eq!(far(5, 0, 0), vec![2]); // desert-variant corrupt
        assert_eq!(far(13, 0, 0), vec![2]); // desert-variant hallow
        assert_eq!(far(14, 0, 0), vec![2]); // desert-variant crimson
        assert_eq!(far(8, 0, 0), vec![5]); // crimson
        // Mushroom targets **two** far layers: 0 and 6.
        assert_eq!(far(9, 0, 0), vec![0, 6]);
        // Forest variants are their own far layer.
        assert_eq!(far(10, 0, 0), vec![10]);
        assert_eq!(far(11, 0, 0), vec![11]);
        assert_eq!(far(12, 0, 0), vec![12]);
    }

    #[test]
    fn w4_g71_desert_variant_swap_holds_the_outgoing_alpha_until_one() {
        // `Main.cs:65838`: with both sets populated (style 51), a 2 -> 5 swap
        // keeps front[2] at 1 while front[5] climbs; once front[5] hits 1 the
        // outgoing layer fades normally.
        let set51 = tr_core::world::desert_bg_set(51);
        let mut front = [0.0; 16];
        let mut far = [0.0; 16];
        front[2] = 1.0;
        far[1] = 1.0;
        for _ in 0..19 {
            advance_bg_alphas(&mut front, &mut far, 5, 0, 0, &set51, 0.05);
        }
        // front[5] = 0.95 < 1: the outgoing desert layer is held.
        assert!((front[5] - 0.95).abs() < 1e-5, "front5 {}", front[5]);
        assert_eq!(front[2], 1.0, "the outgoing variant is held at 1");
        advance_bg_alphas(&mut front, &mut far, 5, 0, 0, &set51, 0.05);
        assert_eq!(front[5], 1.0);
        // Now the guard's `!(front[value] < 1f)` flips: front[2] fades.
        advance_bg_alphas(&mut front, &mut far, 5, 0, 0, &set51, 0.05);
        assert!((front[2] - 0.95).abs() < 1e-5, "front2 {}", front[2]);
        // The far side: both variants target far slot 2 (the corrupt-desert
        // mountains), which stays lit through the swap.
        assert_eq!(far[2], 1.0);
    }

    #[test]
    fn w4_g71_desert_variant_swap_needs_both_sets() {
        // Style 0: only Pure has rows — a 2 -> 5 swap fades front[2] normally
        // (`HasAny(5)` is false, `Main.cs:65859-65871`).
        let mut front = [0.0; 16];
        let mut far = [0.0; 16];
        front[2] = 1.0;
        advance_bg_alphas(&mut front, &mut far, 5, 0, 0, &NO_DESERT, 0.05);
        assert!((front[2] - 0.95).abs() < 1e-5, "front2 {}", front[2]);
        assert!((front[5] - 0.05).abs() < 1e-5);
        // Non-variant pairs never hold: 2 -> 7 (snow) fades even with set 51.
        let set51 = tr_core::world::desert_bg_set(51);
        let mut front = [0.0; 16];
        let mut far = [0.0; 16];
        front[2] = 1.0;
        advance_bg_alphas(&mut front, &mut far, 7, 0, 0, &set51, 0.05);
        assert!((front[2] - 0.95).abs() < 1e-5);
        // The predicate itself (`Main.cs:65849-65872`).
        assert!(is_desert_variant_swap(5, 2, &set51));
        assert!(is_desert_variant_swap(13, 14, &set51));
        assert!(!is_desert_variant_swap(5, 5, &set51)); // same style
        assert!(!is_desert_variant_swap(5, 7, &set51)); // snow is no variant
        assert!(!is_desert_variant_swap(5, 2, &NO_DESERT)); // Corrupt empty
    }

    #[test]
    fn w4_g71_desert_preferred_style_matches_get_preferred_bg_style() {
        // `Main.cs:65969-65979`'s ternary chain, every arm.
        // Corrupt desert with evil strictly above both blood and holy -> 5.
        assert_eq!(desert_preferred_style(true, false, false, 300, 100, 50), 5);
        // Evil tied with blood -> the corrupt arm fails (strict >).
        assert_eq!(desert_preferred_style(true, false, false, 100, 100, 50), 2);
        // Evil tied with holy -> fails too.
        assert_eq!(desert_preferred_style(true, false, false, 100, 50, 100), 2);
        // Crimson with blood > holy -> 14 (even when corrupt also present but
        // its arm failed).
        assert_eq!(desert_preferred_style(true, true, false, 50, 300, 100), 14);
        assert_eq!(desert_preferred_style(false, true, false, 0, 300, 100), 14);
        // Crimson with blood <= holy -> falls to the hallow check.
        assert_eq!(desert_preferred_style(false, true, false, 0, 100, 100), 2);
        assert_eq!(desert_preferred_style(false, true, true, 0, 100, 100), 13);
        // Pure hallow desert -> 13; nothing -> 2.
        assert_eq!(desert_preferred_style(false, false, true, 0, 0, 300), 13);
        assert_eq!(desert_preferred_style(false, false, false, 0, 0, 0), 2);
        // The corrupt arm outranks crimson when both would fire.
        assert_eq!(desert_preferred_style(true, true, true, 500, 300, 100), 5);
    }

    /// S1-G-13 consumers: the `DrawCapture` biome background-index override
    /// (`Main.cs:58278-58285`) — fresh zeroed arrays +
    /// `UpdateBGVisibility_*(bgIndex, 1f)` land EXACTLY one front slot at 1
    /// and the style's far layer(s) at 1, in a single step.
    #[test]
    fn the_capture_bg_override_lands_full_alpha_in_one_step() {
        for (style, far_slots) in [
            (0, vec![0]),
            (1, vec![2]),
            (2, vec![1]),
            (3, vec![0]),
            (6, vec![2]),
            (7, vec![4]),
            (8, vec![5]),
            (9, vec![0, 6]),
            (10, vec![10]),
        ] {
            let mut front = [0.0; 16];
            let mut far = [0.0; 16];
            advance_bg_alphas(&mut front, &mut far, style, 0, 0, &NO_DESERT, 1.0);
            assert_eq!(front[style as usize], 1.0, "front style {style}");
            assert_eq!(
                front.iter().filter(|a| **a != 0.0).count(),
                1,
                "only the override's front slot lights up (style {style})"
            );
            for (i, a) in far.iter().enumerate() {
                let want = far_slots.contains(&i);
                assert_eq!(*a, if want { 1.0 } else { 0.0 }, "far {i} style {style}");
            }
        }
        // The capture driver builds the arrays exactly this way.
        let cr = include_str!("app/capture_render.rs");
        assert!(cr.contains("let mut bg_front = [0.0f32; 16];"));
        assert!(cr.contains("settings.biome.background_index,"));
    }
}
