//! W4-e12 — verbatim per-def witnesses for the TileObjectData remainder range.
//!
//! Sixth/remainder lane of the TileObjectData batch (d111–d114/e11 before).
//! Census first: the "missing defs" premise is STALE — S1-F-7 wave A generated
//! the FULL registry. `python tools/GenTileObjectData/gen.py . --check` reports
//! `registry.rs is current (389 tiles, 604 defs)`, and the distinct `addTile`
//! kinds of `Initialize` (`TileObjectData.cs:2111-5015`, incl. the 435..439 loop
//! `:2150-2161`) equal the registry's top-level kinds exactly (389 == 389, empty
//! set-difference both ways). Zero placement defs are missing.
//!
//! This file pins the REMAINDER range — emission indices 501–604 of
//! `tileobject/registry.rs`, the last 104 defs (76 top-level kinds + 28
//! alternate/sub-tile defs), owned by tile kinds 605–753. Kinds 605–611
//! overlap the d114 `WINDOW_KINDS` (`tileobject_registry_witness_d114.rs`);
//! kinds 612–753 are kind-disjoint from the earlier batches. Every expected
//! value below was read VERBATIM from the C# builder chain (the `CopyFrom`
//! base style + the per-kind overrides), NOT copied from the generated table —
//! the witnesses re-derive the C# and check the port against it.
//!
//! The draw-field class (`DrawXOffset/DrawYOffset/DrawFlip*/DrawStepDown/
//! DrawStyleOffset/DrawFrameOffsets` + the two visual overrides) is parsed by
//! gen.py and emitted since audit 4 (c29314/c29316/c29318/c29321/c29322); its
//! sole C# consumer `TileObject.DrawPreview` (`TileObject.cs:855-953`) is
//! still the unported preview seam. The per-kind values for this range are
//! recorded in `docs/research/08-tile-framing.md` ("W4-e12").
//!
//! Data-only; no production behaviour touched; RNG untouched (pure data).
//! Witnesses WRITTEN NOT RUN (code-only mode).

use tr_core::tileobject::{
    def_for_tile, get_tile_data, AnchorData, GetStyleOverride, Interaction,
    LiquidPlacement as LP, TileObjectDef, TileObjectDirection as Dir,
};

/// The 11-kind `anchorInvalidTiles` local of `Initialize`
/// (`TileObjectData.cs:2113-2117`).
const INVALID: &[u16] = &[127, 138, 664, 665, 484, 711, 712, 713, 714, 715, 716];

/// One def's verbatim placement identity. Every field carries its C# source in
/// the per-def constructor below; the checker asserts the port resolves to it.
struct Want {
    kind: u16,
    w: i32,
    h: i32,
    ox: i32,
    oy: i32,
    dir: Dir,
    heights: &'static [i32],
    cw: i32,
    pad: i32,
    fx: i32,
    fy: i32,
    horiz: bool,
    wrap: i32,
    mult: i32,
    skip: i32,
    rand: i32,
    top: AnchorData,
    bot: AnchorData,
    left: AnchorData,
    right: AnchorData,
    wall: bool,
    valid: &'static [u16],
    invalid: &'static [u16],
    alt_tiles: &'static [u16],
    walls: &'static [u16],
    water: LP,
    lava: LP,
    wdeath: bool,
    ldeath: bool,
    custom: bool,
    global: bool,
    nalts: usize,
    nsubs: usize,
}

const E: AnchorData = AnchorData::EMPTY;
const fn a(ty: u16, n: i32) -> AnchorData {
    AnchorData::new(ty, n, 0)
}

fn check(kind: u16, want: &Want) {
    let d: &TileObjectDef =
        def_for_tile(kind).unwrap_or_else(|| panic!("kind {kind} must be registered"));
    assert_eq!(d.kind, want.kind, "kind {kind}: registry key");
    assert_eq!((d.width, d.height), (want.w, want.h), "kind {kind}: size");
    assert_eq!((d.origin.x, d.origin.y), (want.ox, want.oy), "kind {kind}: origin");
    assert_eq!(d.direction, want.dir, "kind {kind}: direction");
    assert_eq!(d.coordinate_heights, want.heights, "kind {kind}: coord heights");
    assert_eq!(d.coordinate_width, want.cw, "kind {kind}: coord width");
    assert_eq!(d.coordinate_padding, want.pad, "kind {kind}: coord padding");
    assert_eq!(
        (d.coordinate_padding_fix.x, d.coordinate_padding_fix.y),
        (want.fx, want.fy),
        "kind {kind}: padding fix"
    );
    assert_eq!(d.style_horizontal, want.horiz, "kind {kind}: style horizontal");
    assert_eq!(d.style_wrap_limit, want.wrap, "kind {kind}: wrap");
    assert_eq!(d.style_multiplier, want.mult, "kind {kind}: multiplier");
    assert_eq!(d.style_line_skip, want.skip, "kind {kind}: line skip");
    assert_eq!(d.random_style_range, want.rand, "kind {kind}: random range");
    assert!(d.specific_random_styles.is_empty(), "kind {kind}: SRS null in every def");
    assert!(!d.flatten_anchors, "kind {kind}: no range def flattens anchors");
    assert_eq!(d.anchor_top, want.top, "kind {kind}: anchor top");
    assert_eq!(d.anchor_bottom, want.bot, "kind {kind}: anchor bottom");
    assert_eq!(d.anchor_left, want.left, "kind {kind}: anchor left");
    assert_eq!(d.anchor_right, want.right, "kind {kind}: anchor right");
    assert_eq!(d.anchor_wall, want.wall, "kind {kind}: anchor wall");
    assert_eq!(d.anchor_valid_tiles, want.valid, "kind {kind}: valid tiles");
    assert_eq!(d.anchor_invalid_tiles, want.invalid, "kind {kind}: invalid tiles");
    assert_eq!(d.anchor_alternate_tiles, want.alt_tiles, "kind {kind}: alternate tiles");
    assert_eq!(d.anchor_valid_walls, want.walls, "kind {kind}: valid walls");
    assert_eq!(d.water_placement, want.water, "kind {kind}: water placement");
    assert_eq!(d.lava_placement, want.lava, "kind {kind}: lava placement");
    assert_eq!(d.water_death, want.wdeath, "kind {kind}: water death");
    assert_eq!(d.lava_death, want.ldeath, "kind {kind}: lava death");
    assert_eq!(d.uses_custom_can_place, want.custom, "kind {kind}: custom can place");
    assert_eq!(d.uses_global_liquid_checks, want.global, "kind {kind}: global liquid");
    assert_eq!(d.get_style_override, GetStyleOverride::None, "kind {kind}: no style override");
    assert_eq!(d.alternates.len(), want.nalts, "kind {kind}: alternate count");
    assert_eq!(d.subtiles.len(), want.nsubs, "kind {kind}: sub-tile count");
    // The range's per-TYPE overlays: every kind is frame-important
    // (Main.tileFrameImportant), 642 carries the Extractinator tag (`Player.cs:42090`)
    // and the candle family (33/49/174/372/646, `Player.cs:32679-32691`) the Candle
    // tag.
    assert!(d.frame_important, "kind {kind}: frame important");
    let inter = if kind == 642 {
        Interaction::Extractinator
    } else if matches!(kind, 33 | 49 | 174 | 372 | 646) {
        Interaction::Candle
    } else {
        Interaction::None
    };
    assert_eq!(d.interaction, inter, "kind {kind}: interaction overlay");
    // GetTileData(kind, 0, 0) resolves to the base def itself (:5127-5162).
    let base = get_tile_data(d, 0, 0).expect("base resolves");
    assert_eq!(base.kind, kind, "kind {kind}: GetTileData base");
}

// ---------------------------------------------------------------------------
// Batch 1 — kinds 605..629 (emission indices 501..520, 20 defs).
// ---------------------------------------------------------------------------

/// The `Style6x3` base (`TileObjectData.cs:2697-2707`): 6x3, origin (3,2),
/// bottom SolidTile|Table|SolidSide (=13) width 6, custom, heights 16x3,
/// cw 16 pad 2, LavaDeath=true (Calculate folds LavaPlacement=NotAllowed).
/// StyleHorizontal stays the base false (the base block never sets it).
fn style6x3(kind: u16) -> Want {
    Want {
        kind, w: 6, h: 3, ox: 3, oy: 2, dir: Dir::None,
        heights: &[16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(13, 6), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w1_big_cages_copy_style6x3() {
    // 605..612 the gem squirrel/amber bunny cages (:2768-2783): bare
    // CopyFrom(Style6x3). (632/640/643/644/645/710 ride the same base in w2/w4.)
    for kind in [605u16, 606, 607, 608, 609, 610, 611, 612] {
        check(kind, &style6x3(kind));
    }
}

#[test]
fn e12_w1_kind_613_614_potted_lava_plants() {
    // 613 PottedLavaPlants (:3124-3133): CopyFrom(Style3x3 :3098-3106, bottom 15) then Height 5,
    // origin (1,4), bottom SolidTile|SolidWithTop|SolidSide (=11) width 3,
    // heights 16x5, LavaDeath=false + LavaPlacement=Allowed, StyleHorizontal.
    let mut w = style3x3_tall(613, 5, 4);
    w.heights = &[16, 16, 16, 16, 16];
    check(613, &w);
    // 614 PottedLavaPlantTendrils (:3134-3143): the same with Height 6, origin (1,5), heights 16x6.
    let mut w = style3x3_tall(614, 6, 5);
    w.heights = &[16, 16, 16, 16, 16, 16];
    check(614, &w);
}

/// The 613/614 shape: Style3x3 with a taller height, bottom 11 (no Table),
/// LavaDeath cleared and LavaPlacement Allowed, horizontal styles.
fn style3x3_tall(kind: u16, h: i32, oy: i32) -> Want {
    Want {
        kind, w: 3, h, ox: 1, oy, dir: Dir::None,
        heights: &[16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 3), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::Allowed, wdeath: false, ldeath: false,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w1_kind_615_willow_saplings() {
    // 615 VanityTreeWillowSaplings (:4949-4965): 1x2 origin (0,1), bottom SolidTile (=1) width 1, custom,
    // heights {16,18}, cw16 pad2, valid {2,477,492,60,109,199,23}, horizontal,
    // WaterPlacement NotAllowed, LavaDeath=false, RandomStyleRange 3, mult 3.
    let w = Want {
        kind: 615, w: 1, h: 2, ox: 0, oy: 1, dir: Dir::None,
        heights: &[16, 18], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 3, skip: 1, rand: 3,
        top: E, bot: a(1, 1), left: E, right: E, wall: false,
        valid: &[2, 477, 492, 60, 109, 199, 23], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::NotAllowed, lava: LP::NotAllowed, wdeath: false, ldeath: false,
        custom: true, global: false, nalts: 0, nsubs: 0,
    };
    check(615, &w);
}

#[test]
fn e12_w1_kind_617_master_trophy_base() {
    // 617 MasterTrophyBase (:3425-3437): CopyFrom(Style3x4 :3384-3394) then LavaDeath=false,
    // Direction PlaceLeft, StyleHorizontal=false, StyleMultiplier 2,
    // StyleWrapLimit 2; one PlaceRight alternate style 1. (The visual overrides
    // WVO=2/LSVO=0 :3430/:3433 are the un-emitted draw class — research/08.)
    let w = Want {
        kind: 617, w: 3, h: 4, ox: 1, oy: 3, dir: Dir::PlaceLeft,
        heights: &[16, 16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 2, mult: 2, skip: 1, rand: 0,
        top: E, bot: a(11, 3), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: false,
        custom: true, global: false, nalts: 1, nsubs: 0,
    };
    check(617, &w);
    let d = def_for_tile(617).unwrap();
    let alt = get_tile_data(d, 0, 1).expect("617 alternate 1");
    assert_eq!(alt.direction, Dir::PlaceRight, "617 A1 PlaceRight (:3435)");
    assert_eq!(alt.style, 1, "617 A1 style 1 (addAlternate(1) :3436)");
}

/// The `StyleSmallCage` base (`TileObjectData.cs:2658-2668`): 3x2 origin (1,1),
/// bottom SolidTile|Table|SolidSide (=13) width 3, custom, heights 16x2,
/// cw16 pad2, LavaDeath=true. Horizontal stays base false.
fn style_small_cage(kind: u16) -> Want {
    Want {
        kind, w: 3, h: 2, ox: 1, oy: 1, dir: Dir::None,
        heights: &[16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(13, 3), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w1_kind_619_629_small_cages() {
    // 619 TruffleWormCage (:2675-2676) and 629 StinkbugCage (:2695-2696):
    // bare CopyFrom(StyleSmallCage).
    check(619, &style_small_cage(619));
    check(629, &style_small_cage(629));
}

/// The `Style2x2` base (`TileObjectData.cs:3452-3461`): 2x2 origin (0,1),
/// bottom SolidTile|SolidWithTop|Table|SolidSide (=15) width 2, custom,
/// heights 16x2, cw16 pad2, LavaDeath=true. Horizontal stays base false.
fn style2x2(kind: u16) -> Want {
    Want {
        kind, w: 2, h: 2, ox: 0, oy: 1, dir: Dir::None,
        heights: &[16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(15, 2), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w1_kind_620_621_622_jar_cake_kettle() {
    // 620 EmpressButterflyJar (:3729-3731), 621 SliceOfCake (:3610-3612),
    // 622 TeaKettle (:3613-3615): CopyFrom(Style2x2)
    // + DrawYOffset 2 (draw class, not emitted). Placement identity = Style2x2.
    for kind in [620u16, 621, 622] {
        check(kind, &style2x2(kind));
    }
}

#[test]
fn e12_w1_kind_623_potted_crystal_plants() {
    // 623 PottedCrystalPlants (:2878-2884): CopyFrom(Style2xX :2861-2870, 2x3 horizontal bottom 11)
    // then Height 5, origin (1,4), heights 16x5, LavaDeath=true (already).
    let w = Want {
        kind: 623, w: 2, h: 5, ox: 1, oy: 4, dir: Dir::None,
        heights: &[16, 16, 16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 2), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    };
    check(623, &w);
}

/// The `Style1x1` base (`TileObjectData.cs:4241-4251`): 1x1 origin (0,0),
/// bottom SolidTile|SolidWithTop|SolidSide (=11) width 1, invalid = the
/// 11-kind local, custom, heights {16}, cw16 pad2, LavaDeath=true.
fn style1x1(kind: u16) -> Want {
    Want {
        kind, w: 1, h: 1, ox: 0, oy: 0, dir: Dir::None,
        heights: &[16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 1), left: E, right: E, wall: false,
        valid: &[], invalid: INVALID, alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w1_kind_624_abigails_flower() {
    // 624 AbigailsFlower (:4257-4258): bare CopyFrom(Style1x1).
    check(624, &style1x1(624));
}

// ---------------------------------------------------------------------------
// Batch 2 — kinds 630..654 (emission indices 521..547, 27 defs).
// ---------------------------------------------------------------------------

/// The stinkbug housing blockers 630/631 (`TileObjectData.cs:4447-4488`):
/// CopyFrom(Style1x1) + bottom SolidTile|SolidWithTop|SolidSide|AlternateTile
/// (=43), alternate tiles {124,561,574,575,576,577,578}, horizontal, then FOUR
/// alternates: 1 ceiling (top 169), 2 right (right 57), 3 left (left 57),
/// 4 wall (AnchorWall). The alternates keep the invalid list + alternate tiles.
fn stinkbug_blocker(kind: u16) -> Want {
    let mut w = style1x1(kind);
    w.bot = a(43, 1);
    w.alt_tiles = &[124, 561, 574, 575, 576, 577, 578];
    w.horiz = true;
    w.nalts = 4;
    w
}

#[test]
fn e12_w2_kind_630_631_stinkbug_blockers() {
    for kind in [630u16, 631] {
        check(kind, &stinkbug_blocker(kind));
        let d = def_for_tile(kind).unwrap();
        // A1 (:4451-4454 / :4472-4475): bottom empty, top 169, style 1.
        let a1 = get_tile_data(d, 0, 1).unwrap();
        assert_eq!((a1.style, a1.anchor_bottom, a1.anchor_top), (1, E, a(169, 1)));
        // A2 (:4455-4458): bottom empty, right 57, style 2.
        let a2 = get_tile_data(d, 0, 2).unwrap();
        assert_eq!((a2.style, a2.anchor_bottom, a2.anchor_right), (2, E, a(57, 1)));
        // A3 (:4459-4462): bottom empty, left 57, style 3.
        let a3 = get_tile_data(d, 0, 3).unwrap();
        assert_eq!((a3.style, a3.anchor_bottom, a3.anchor_left), (3, E, a(57, 1)));
        // A4 (:4463-4466): bottom empty, AnchorWall, style 4.
        let a4 = get_tile_data(d, 0, 4).unwrap();
        assert_eq!((a4.style, a4.anchor_bottom, a4.anchor_wall), (4, E, true));
        // The alternates inherit the invalid list + alternate tiles (CopyFrom).
        assert_eq!(a1.anchor_invalid_tiles, INVALID);
        assert_eq!(a1.anchor_alternate_tiles, &[124, 561, 574, 575, 576, 577, 578]);
    }
}

#[test]
fn e12_w2_kind_632_640_643_644_645_cages() {
    // 632 ScarletMacaw (:2726), 640 BlueMacaw (:2728), 643 Toucan (:2730),
    // 644 YellowCockatiel (:2732), 645 GrayCockatiel (:2734): bare Style6x3.
    for kind in [632u16, 640, 643, 644, 645] {
        check(kind, &style6x3(kind));
    }
}

#[test]
fn e12_w2_kind_637_ash_plants() {
    // 637 (:4322-4325): CopyFrom(Style1x1Plant_Height22 :4282-4288 — Style1x1
    // + horizontal + WaterPlacement NotAllowed + LavaDeath true) then
    // ApplyNaturalObjectRules (custom=false, global=true :1847-1851) + the
    // PlantCheck_CanPlaceHook (badReturn 0). WaterDeath stays false.
    let mut w = style1x1(637);
    w.horiz = true;
    w.water = LP::NotAllowed;
    w.custom = false;
    w.global = true;
    check(637, &w);
    let d = def_for_tile(637).unwrap();
    assert_eq!(d.hook_check_if_can_place.callback, "WorldGen.PlantCheck_CanPlaceHook");
    assert_eq!(d.hook_check_if_can_place.bad_return, 0);
    assert!(!d.hook_check_if_can_place.processed_coordinates);
}

#[test]
fn e12_w2_kind_639_642_style2x2_and_3x3() {
    // 639 ManaCrystal (:3987-3988): bare CopyFrom(Style2x2).
    check(639, &style2x2(639));
    // 642 ChlorophyteExtractinator (:4044-4046): CopyFrom(Style3x3 — the SECOND
    // definition :4022-4031, bottom 11 no Table) + DrawYOffset 2 (draw class).
    let w = Want {
        kind: 642, w: 3, h: 3, ox: 1, oy: 2, dir: Dir::None,
        heights: &[16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 3), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    };
    check(642, &w);
}

/// The `StyleOnTable1x1` base (`TileObjectData.cs:2326-2335`): 1x1 origin
/// (0,0), bottom Table (=4) width 1, custom, heights {16}, cw16 pad2,
/// LavaDeath=true. Horizontal stays base false.
fn style_on_table(kind: u16) -> Want {
    Want {
        kind, w: 1, h: 1, ox: 0, oy: 0, dir: Dir::None,
        heights: &[16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(4, 1), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w2_kind_646_shadow_candle() {
    // 646 (:2371-2374): CopyFrom(StyleOnTable1x1) + heights {20} + DrawYOffset
    // -4 (draw class). Placement identity: the 20-px row.
    let mut w = style_on_table(646);
    w.heights = &[20];
    check(646, &w);
}

/// The `Style3x2` base (`TileObjectData.cs:3170-3180`): 3x2 origin (1,1),
/// bottom 11 width 3, custom, heights 16x2, cw16 pad2, horizontal,
/// LavaDeath=true.
fn style3x2(kind: u16) -> Want {
    Want {
        kind, w: 3, h: 2, ox: 1, oy: 1, dir: Dir::None,
        heights: &[16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 3), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w2_kind_647_648_651_echo_piles() {
    // 647 LargePilesEcho (:3218-3220): Style3x2 + DrawYOffset 2 (draw class).
    check(647, &style3x2(647));
    // 648 LargePiles2Echo (:3221-3224): Style3x2 + StyleWrapLimit 35.
    let mut w = style3x2(648);
    w.wrap = 35;
    check(648, &w);
    // 651 PlantDetritus3x2Echo (:3228-3230): bare Style3x2 + DrawYOffset 2.
    check(651, &style3x2(651));
}

/// The `Style2x1` base (`TileObjectData.cs:2799-2809`): 2x1 origin (0,0),
/// bottom 11 width 2, custom, heights {16}, cw16 pad2, horizontal,
/// LavaDeath=true.
fn style2x1(kind: u16) -> Want {
    Want {
        kind, w: 2, h: 1, ox: 0, oy: 0, dir: Dir::None,
        heights: &[16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 2), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w2_kind_649_small_piles_echo() {
    // 649 SmallPiles2x1Echo (:2839-2842): Style2x1 + StyleWrapLimit 53.
    let mut w = style2x1(649);
    w.wrap = 53;
    check(649, &w);
}

#[test]
fn e12_w2_kind_650_small_piles_1x1_echo() {
    // 650 (:4412-4415): Style1x1 + DrawYOffset 2 (draw class) + horizontal.
    let mut w = style1x1(650);
    w.horiz = true;
    check(650, &w);
}

#[test]
fn e12_w2_kind_652_653_654_style2x2_variants() {
    // 652 PlantDetritus2x2Echo (:3538-3541): Style2x2 + horizontal.
    let mut w = style2x2(652);
    w.horiz = true;
    check(652, &w);
    // 653 PotsEcho (:3542-3548): Style2x2 + bottom 11 (no Table) + horizontal
    // + StyleWrapLimit 3 (the styleWrapLimit local :3542).
    let mut w = style2x2(653);
    w.bot = a(11, 2);
    w.horiz = true;
    w.wrap = 3;
    check(653, &w);
    // 654 TNTBarrel (:3655-3659): Style2x2 + heights {16,18} + LavaDeath true.
    let mut w = style2x2(654);
    w.heights = &[16, 18];
    check(654, &w);
}

// ---------------------------------------------------------------------------
// Batch 3 — kinds 656..698 (emission indices 548..567, 20 defs).
// ---------------------------------------------------------------------------

#[test]
fn e12_w3_kind_656_glow_tulip() {
    // 656 (:4270-4271): bare CopyFrom(Style1x1).
    check(656, &style1x1(656));
}

/// The `Style2xX` base (`TileObjectData.cs:2861-2870`): 2x3 origin (1,2),
/// bottom 11 width 2, custom, heights 16x3, cw16 pad2, horizontal. The base
/// block does NOT set LavaDeath (the newTile cursor was reset to _baseObject
/// by the preceding addTile), so LavaDeath stays false and LavaPlacement
/// stays the SetupBaseObject NotAllowed.
fn style2xX(kind: u16) -> Want {
    Want {
        kind, w: 2, h: 3, ox: 1, oy: 2, dir: Dir::None,
        heights: &[16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 2), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: false,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w3_kind_657_658_663_monoliths() {
    // 657 EchoMonolith (:2908-2913) and 658 ShimmerMonolith (:2914-2919):
    // CopyFrom(Style2xX) + Height 3/origin (1,2)/heights 16x3 (the base values
    // re-written) + DrawYOffset 2 (draw class). 663 Moondial (:3804-3805):
    // bare CopyFrom(Style2xX).
    check(657, &style2xX(657));
    check(658, &style2xX(658));
    check(663, &style2xX(663));
}

/// The `Style1x2Top` base (`TileObjectData.cs:2433-2442`): 1x2 origin (0,0),
/// TOP SolidTile|SolidSide|PlanterBox (=521) width 1, custom, heights 16x2,
/// cw16 pad2, LavaDeath=true. Horizontal stays base false.
fn style1x2top(kind: u16) -> Want {
    Want {
        kind, w: 1, h: 2, ox: 0, oy: 0, dir: Dir::None,
        heights: &[16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: a(521, 1), bot: E, left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w3_kind_660_shimmerfly_bottle() {
    // 660 (:2464-2470): CopyFrom(Style1x2Top) + DrawYOffset -2 (draw class) +
    // ONE platform alternate (top Platform=256, DrawYOffset -10, style 0 —
    // addAlternate(0) keeps Style 0).
    let mut w = style1x2top(660);
    w.nalts = 1;
    check(660, &w);
    let d = def_for_tile(660).unwrap();
    let alt = get_tile_data(d, 0, 1).unwrap();
    assert_eq!(alt.anchor_top, a(256, 1), "660 A1 platform anchor (:2467)");
    assert_eq!(alt.style, 0, "660 A1 style 0 (addAlternate(0) :2469)");
}

#[test]
fn e12_w3_kind_664_665_boulders() {
    // 664 BouncyBoulder (:3632-3635): Style2x2 + heights {16,18} +
    // LavaDeath=false (the lava placement stays NotAllowed — no own-liquid
    // fold clears it; Calculate only folds death->NotAllowed).
    let mut w = style2x2(664);
    w.heights = &[16, 18];
    w.ldeath = false;
    check(664, &w);
    // 665 LifeCrystalBoulder (:3976-3977): bare CopyFrom(Style2x2).
    check(665, &style2x2(665));
}

#[test]
fn e12_w3_kind_693_stalactite_1x1_echo() {
    // 693 (:4416-4426): CopyFrom(Style1x1) + horizontal + bottom empty + top
    // 169 + StyleWrapLimit 39 (the num2 local :4416); ONE sub-tile object
    // registered under styles 39..77 (addSubTileRange(39,39) :4425 — the SAME
    // object under every style, :2044-2071): top empty, bottom 11.
    let mut w = style1x1(693);
    w.horiz = true;
    w.bot = E;
    w.top = a(169, 1);
    w.wrap = 39;
    w.nsubs = 39;
    check(693, &w);
    let d = def_for_tile(693).unwrap();
    // Every style 39..77 resolves the same sub-tile; style 38 stays the base.
    let sub39 = get_tile_data(d, 39, 0).unwrap();
    assert_eq!(sub39.anchor_top, E);
    assert_eq!(sub39.anchor_bottom, a(11, 1));
    for style in 40..=77 {
        let sub = get_tile_data(d, style, 0).unwrap();
        assert_eq!(sub.anchor_bottom, a(11, 1), "693 sub style {style}");
    }
    let base38 = get_tile_data(d, 38, 0).unwrap();
    assert_eq!(base38.kind, 693, "style 38 keeps the ceiling base");
    assert_eq!(base38.anchor_top, a(169, 1));
}

#[test]
fn e12_w3_kind_694_stalactite_1x2_echo() {
    // 694 (:4228-4240): CopyFrom(Style1x2 :4132-4141 — 1x2 origin (0,1)
    // bottom 11) + horizontal + bottom empty + top 169 + wrap 39 + origin
    // (0,0); ONE sub-tile under styles 39..77: origin (0,1), top empty,
    // bottom 11.
    let w = Want {
        kind: 694, w: 1, h: 2, ox: 0, oy: 0, dir: Dir::None,
        heights: &[16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 39, mult: 1, skip: 1, rand: 0,
        top: a(169, 1), bot: E, left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 39,
    };
    check(694, &w);
    let d = def_for_tile(694).unwrap();
    let sub = get_tile_data(d, 39, 0).unwrap();
    assert_eq!((sub.origin.x, sub.origin.y), (0, 1), "694 sub origin (:4236)");
    assert_eq!(sub.anchor_top, E);
    assert_eq!(sub.anchor_bottom, a(11, 1));
}

#[test]
fn e12_w3_kind_695_696_replicas() {
    // 695 DemonAltarReplica (:3235-3238): Style3x2 + LavaDeath=false +
    // heights {16,18}.
    let mut w = style3x2(695);
    w.ldeath = false;
    w.heights = &[16, 18];
    check(695, &w);
    // 696 ShadowOrbsReplica (:3989-3992): Style2x2 + horizontal + bottom empty.
    let mut w = style2x2(696);
    w.horiz = true;
    w.bot = E;
    check(696, &w);
}

#[test]
fn e12_w3_kind_698_display_jar() {
    // 698 DeadCellsDisplayJar (:2471-2503): CopyFrom(Style1x2Top) +
    // DrawYOffset -2 + horizontal + DrawXOffset 10 + DrawFrameOffsets (draw
    // class) + top 681 (SolidTile|SolidSide|AlternateTile|SolidBottom|
    // PlanterBox) + alternate tiles {213,366,365,353,214,449,450,451} + the
    // TEDeadCellsDisplayJar.Hook_AfterPlacement post hook (-1, processed).
    // ONE platform alternate (top 256, style 0) + TWO sub-tiles (styles 1/2),
    // each LinkedAlternates with its OWN platform alternate.
    let mut w = style1x2top(698);
    w.horiz = true;
    w.top = a(681, 1);
    w.alt_tiles = &[213, 366, 365, 353, 214, 449, 450, 451];
    w.nalts = 1;
    w.nsubs = 2;
    check(698, &w);
    let d = def_for_tile(698).unwrap();
    assert_eq!(
        d.hook_post_place_my_player.callback,
        "TEDeadCellsDisplayJar.Hook_AfterPlacement"
    );
    assert_eq!(d.hook_post_place_my_player.bad_return, -1);
    assert!(d.hook_post_place_my_player.processed_coordinates);
    // The base alternate (:2483-2486): platform top, style 0.
    let alt = get_tile_data(d, 0, 1).unwrap();
    assert_eq!(alt.anchor_top, a(256, 1));
    // Sub-tile 1 (:2487-2494): keeps the base top 681 + its OWN alternate.
    let sub1 = get_tile_data(d, 1, 0).unwrap();
    assert_eq!(sub1.anchor_top, a(681, 1));
    assert_eq!(sub1.alternates.len(), 1, "698 sub1 linked alternate");
    // GetTileData indexes the RESOLVED sub-tile's alternates (:5149-5158).
    let sub1_alt = get_tile_data(d, 1, 1).unwrap();
    assert_eq!(sub1_alt.anchor_top, a(256, 1), "698 sub1 platform alternate");
    let sub2 = get_tile_data(d, 2, 0).unwrap();
    assert_eq!(sub2.anchor_top, a(681, 1));
    let sub2_alt = get_tile_data(d, 2, 1).unwrap();
    assert_eq!(sub2_alt.anchor_top, a(256, 1), "698 sub2 platform alternate");
}

// ---------------------------------------------------------------------------
// Batch 4 — kinds 699..716 (emission indices 568..584, 17 defs).
// ---------------------------------------------------------------------------

#[test]
fn e12_w4_kind_699_potion_station() {
    // 699 DeadCellsPotionStation (:3449-3451): CopyFrom(Style4x4 :3438-3448 —
    // 4x4 origin (1,3) bottom 11 horizontal LavaDeath true) + DrawYOffset 2.
    let w = Want {
        kind: 699, w: 4, h: 4, ox: 1, oy: 3, dir: Dir::None,
        heights: &[16, 16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: true, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 4), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    };
    check(699, &w);
}

#[test]
fn e12_w4_kind_700_701_replica_plants() {
    // 700 AbigailsFlowerReplica (:4259-4269): Style1x1 + bottom SolidTile|
    // SolidSide (=9) + WaterPlacement NotAllowed + cw 20 + DrawYOffset 2 +
    // DrawFlipHorizontal (draw class).
    let mut w = style1x1(700);
    w.bot = a(9, 1);
    w.water = LP::NotAllowed;
    w.cw = 20;
    check(700, &w);
    // 701 GlowTulipReplica (:4272-4281): Style1x1 + WaterPlacement NotAllowed
    // + heights {34} + cw 24 + DrawYOffset -16 + DrawFlipHorizontal.
    let mut w = style1x1(701);
    w.water = LP::NotAllowed;
    w.heights = &[34];
    w.cw = 24;
    check(701, &w);
}

#[test]
fn e12_w4_kind_702_703_replicas() {
    // 702 LifeFruitReplica (:3998-4001): Style2x2 + horizontal + LavaDeath true.
    let mut w = style2x2(702);
    w.horiz = true;
    check(702, &w);
    // 703 JunglePlantsEcho (:4296-4297): bare CopyFrom(Style1x1Plant_Height22
    // :4282-4288 — Style1x1 + horizontal + WaterPlacement NotAllowed +
    // LavaDeath true; DrawFlipHorizontal is the draw class).
    let mut w = style1x1(703);
    w.horiz = true;
    w.water = LP::NotAllowed;
    check(703, &w);
}

#[test]
fn e12_w4_kind_704_705_706_echo_plants() {
    // 704 FallenLogEcho (:3258-3260): Style3x2 + LavaDeath=false.
    let mut w = style3x2(704);
    w.ldeath = false;
    check(704, &w);
    // 705 OasisPlantsEcho (:3261-3266): Style3x2 + LavaDeath=false +
    // StyleWrapLimit 9 (horizontal already in the base).
    let mut w = style3x2(705);
    w.ldeath = false;
    w.wrap = 9;
    check(705, &w);
    // 706 TerragrimShrineEcho (:3225-3227): bare Style3x2 + DrawYOffset 2.
    check(706, &style3x2(706));
}

#[test]
fn e12_w4_kind_707_books_echo() {
    // 707 (:2378-2380): StyleOnTable1x1 + horizontal.
    let mut w = style_on_table(707);
    w.horiz = true;
    check(707, &w);
}

#[test]
fn e12_w4_kind_709_shimmer_drip() {
    // 709 (:4716-4717): CopyFrom(Style1x1Drip :4703-4709 — Style1x1 + bottom
    // empty + top SolidTile (=1) + WaterDeath=false + LavaDeath=false +
    // ApplyNaturalObjectRules). LavaPlacement stays NotAllowed (the base
    // default; clearing LavaDeath does not re-allow it).
    let mut w = style1x1(709);
    w.bot = E;
    w.top = a(1, 1);
    w.ldeath = false;
    w.custom = false;
    w.global = true;
    check(709, &w);
}

#[test]
fn e12_w4_kind_710_pufferfish_cage() {
    // 710 (:2736-2737): bare CopyFrom(Style6x3).
    check(710, &style6x3(710));
}

#[test]
fn e12_w4_kind_711_712_boulders() {
    // 711 RainbowBoulder (:3636-3650): Style2x2 + heights {16,18} +
    // LavaDeath=false + DrawFrameOffsets (draw class — the 2x2 gap grid).
    let mut w = style2x2(711);
    w.heights = &[16, 18];
    w.ldeath = false;
    check(711, &w);
    // 712 Poulder (:3651-3654): Style2x2 + heights {16,18} + LavaDeath=false.
    let mut w = style2x2(712);
    w.heights = &[16, 18];
    w.ldeath = false;
    check(712, &w);
}

#[test]
fn e12_w4_kind_713_714_715_716_boulders() {
    // 713 LavaBoulder (:3978-3980): Style2x2 + WaterPlacement NotAllowed.
    let mut w = style2x2(713);
    w.water = LP::NotAllowed;
    check(713, &w);
    // 714 SpiderBoulder (:3981), 715 Ghoulder (:3983), 716 BoulderThatSpawnsPet
    // (:3985): bare CopyFrom(Style2x2).
    for kind in [714u16, 715, 716] {
        check(kind, &style2x2(kind));
    }
}

// ---------------------------------------------------------------------------
// Batch 5 — kinds 720..753 (emission indices 585..604, 20 defs incl. alternates).
// ---------------------------------------------------------------------------

#[test]
fn e12_w5_kind_720_721_725_pylons() {
    // 720 (:2920-2931) and 721 (:2932-2943): CopyFrom(Style2xX) + Height 3 /
    // origin (1,2) / heights 16x3 (the base values re-written) + DrawYOffset 2
    // + UsesCustomCanPlace + Direction PlaceLeft + StyleMultiplier 2; ONE
    // PlaceRight alternate style 1 (addAlternate(1)).
    for kind in [720u16, 721] {
        let mut w = style2xX(kind);
        w.dir = Dir::PlaceLeft;
        w.mult = 2;
        w.nalts = 1;
        check(kind, &w);
        let d = def_for_tile(kind).unwrap();
        let alt = get_tile_data(d, 0, 1).expect("PlaceRight alternate");
        assert_eq!(alt.direction, Dir::PlaceRight, "kind {kind} A1 PlaceRight");
        assert_eq!(alt.style, 1, "kind {kind} A1 style 1 (addAlternate(1))");
        assert_eq!(alt.style_multiplier, 2, "kind {kind} A1 multiplier");
    }
    // 725 (:2944-2955): the mirror — Direction PlaceRight, alternate PlaceLeft.
    let mut w = style2xX(725);
    w.dir = Dir::PlaceRight;
    w.mult = 2;
    w.nalts = 1;
    check(725, &w);
    let d = def_for_tile(725).unwrap();
    let alt = get_tile_data(d, 0, 1).expect("725 alternate");
    assert_eq!(alt.direction, Dir::PlaceLeft, "725 A1 PlaceLeft");
    assert_eq!(alt.style, 1, "725 A1 style 1 (addAlternate(1))");
    assert_eq!(alt.style_multiplier, 2, "725 A1 multiplier");
}

/// The 723/724 anchor family (:4489-4518 / :4519-4550): Style1x1 with bottom
/// SolidTile|SolidWithTop|SolidSide|AlternateTile (=43), AnchorInvalidTiles
/// cleared (null), LavaDeath=false, horizontal, and FOUR alternates.
fn anchor_arm(kind: u16, mult: i32, wrap: i32) -> Want {
    let mut w = style1x1(kind);
    w.bot = a(43, 1);
    w.invalid = &[];
    w.ldeath = false;
    w.horiz = true;
    w.mult = mult;
    w.wrap = wrap;
    w.nalts = 4;
    w
}

#[test]
fn e12_w5_kind_723_724_anchor_family() {
    // 723 (:4489-4518): TEKiteAnchor post-place hook, mult 1, wrap 0.
    let w = anchor_arm(723, 1, 0);
    check(723, &w);
    let d = def_for_tile(723).unwrap();
    assert_eq!(d.hook_post_place_my_player.callback, "TEKiteAnchor.Hook_AfterPlacement");
    assert_eq!(d.hook_post_place_my_player.bad_return, -1);
    assert!(d.hook_post_place_my_player.processed_coordinates);
    // A1 (:4496-4500): bottom empty, top 169, style 1.
    let a1 = get_tile_data(d, 0, 1).unwrap();
    assert_eq!(
        (a1.style, a1.anchor_bottom, a1.anchor_top, a1.anchor_wall),
        (1, E, a(169, 1), false)
    );
    // A2 (:4501-4506): bottom empty, left 57, style 2.
    let a2 = get_tile_data(d, 0, 2).unwrap();
    assert_eq!((a2.style, a2.anchor_bottom, a2.anchor_left), (2, E, a(57, 1)));
    // A3 (:4507-4512): bottom empty, right 57, style 3.
    let a3 = get_tile_data(d, 0, 3).unwrap();
    assert_eq!((a3.style, a3.anchor_bottom, a3.anchor_right), (3, E, a(57, 1)));
    // A4 (:4513-4517): bottom empty, AnchorWall, style 4.
    let a4 = get_tile_data(d, 0, 4).unwrap();
    assert_eq!((a4.style, a4.anchor_bottom, a4.anchor_wall), (4, E, true));
    assert!(a1.anchor_invalid_tiles.is_empty(), "723 A1 invalid cleared");

    // 724 (:4519-4550): TECritterAnchor, StyleMultiplier 5, StyleWrapLimit 5
    // (inherited by its four alternates).
    let w = anchor_arm(724, 5, 5);
    check(724, &w);
    let d = def_for_tile(724).unwrap();
    assert_eq!(d.hook_post_place_my_player.callback, "TECritterAnchor.Hook_AfterPlacement");
    assert_eq!(d.hook_post_place_my_player.bad_return, -1);
    let a1 = get_tile_data(d, 0, 1).unwrap();
    assert_eq!((a1.style, a1.anchor_bottom, a1.anchor_top), (1, E, a(169, 1)));
    assert_eq!((a1.style_multiplier, a1.style_wrap_limit), (5, 5));
    let a2 = get_tile_data(d, 0, 2).unwrap();
    assert_eq!((a2.style, a2.anchor_bottom, a2.anchor_left), (2, E, a(57, 1)));
    let a3 = get_tile_data(d, 0, 3).unwrap();
    assert_eq!((a3.style, a3.anchor_bottom, a3.anchor_right), (3, E, a(57, 1)));
    let a4 = get_tile_data(d, 0, 4).unwrap();
    assert_eq!((a4.style, a4.anchor_bottom, a4.anchor_wall), (4, E, true));
}

/// The plain `Style3x3` base as used by 733/753 — the SECOND definition
/// (`TileObjectData.cs:4022-4031`, bottom 11; the first `:3098-3106` carries
/// the Table anchor): 3x3 origin (1,2), bottom SolidTile|SolidWithTop|
/// SolidSide (=11) width 3, custom, heights 16x3, cw16 pad2, LavaDeath=true.
/// Horizontal stays base false.
fn style3x3(kind: u16) -> Want {
    Want {
        kind, w: 3, h: 3, ox: 1, oy: 2, dir: Dir::None,
        heights: &[16, 16, 16], cw: 16, pad: 2, fx: 0, fy: 0,
        horiz: false, wrap: 0, mult: 1, skip: 1, rand: 0,
        top: E, bot: a(11, 3), left: E, right: E, wall: false,
        valid: &[], invalid: &[], alt_tiles: &[], walls: &[],
        water: LP::Allowed, lava: LP::NotAllowed, wdeath: false, ldeath: true,
        custom: true, global: false, nalts: 0, nsubs: 0,
    }
}

#[test]
fn e12_w5_kind_733_753_style3x3() {
    // 733 (:4106-4126): CopyFrom(Style3x3) + DrawYOffset 2 + DrawFrameOffsets
    // (the 3x3 grid is the draw class) — placement identity = plain Style3x3.
    check(733, &style3x3(733));
    // 753 (:4127-4131): Style3x3 + bottom 43 (AlternateTile) + alternate
    // tiles {753} + DrawYOffset 2.
    let mut w = style3x3(753);
    w.bot = a(43, 3);
    w.alt_tiles = &[753];
    check(753, &w);
}

#[test]
fn e12_w5_kind_751_752_style2x2() {
    // 751 (:4008-4016): CopyFrom(Style2x2) + DrawXOffset 9 / DrawYOffset -8 /
    // DrawFrameOffsets (the draw class); 752 (:4017-4018): bare Style2x2.
    for kind in [751u16, 752] {
        check(kind, &style2x2(kind));
    }
}