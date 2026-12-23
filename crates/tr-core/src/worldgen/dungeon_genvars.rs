//! The dual-dungeon producer chain — the `GenVars.CurrentDungeonGenVars`
//! setup the gated `Dual Dungeons Dither Snake` pass (`WorldGen.cs:14755`)
//! reads: the per-dungeon colour/brick roll + drunk wall re-roll
//! (`DungeonCrawler.SetupDungeonGenVarVariables`, `DungeonCrawler.cs:54-108`),
//! the potential-dungeon bounds (`DungeonUtils.CreatePotentialDungeonBounds`,
//! `DungeonUtils.cs:2113-2133`), and the `dungeonGenerationStyles` dual quads
//! (`DungeonCrawler.cs:111-128`).
//!
//! W4-f24 lane B. The style rows here carry ONLY the fields the snake's
//! paint path consumes ([`SnakeStyle`]: brick tile/wall, unbreakable tier,
//! edge dither) — the full furniture/chest/window tables are c32's lane
//! (Snow/Desert/Hallow/Crimson/Crystal landed there) and the wider dungeon
//! content; this slice ports the paint-relevant fields of the four statics
//! c32 deferred (Cavern/Corruption/Jungle/Temple) plus the second quad's
//! Snow/Desert/Hallow and the colour-derived style-0 wrapper
//! (`GetCurrentDungeonStyle`, `DungeonGenerationStyles.cs:680-720`). The
//! merger may dedupe the overlapping rows onto c32's tables.
//!
//! UNWIRED until B6: the setup draws only under
//! `MicroSeedFlags::DUAL_DUNGEONS` (the Dunes-pass dual setup,
//! `WorldGen.cs:11551-11559`, and the gated snake step) — a classic world
//! runs neither, so both classic world-hash pins stay; `a == b` untouched.

use super::dither_snake::DitherSnakeDungeon;
use super::dungeon::{DungeonColor, DungeonGenVarSetup};
use super::dungeon_bounds::DungeonBounds;
use super::dungeon_control_line::SnakeStyle;
use crate::seeds::{MicroSeedFlags, SeedFlags};

/// `DualDungeonUnbreakableWallTiers` (`DualDungeonUnbreakableWallTiers.cs:
/// 19-24`) — the 0..5 ladder the paint path's tier band reads.
mod wall_tiers {
    pub const EARLY_GAME: i32 = 0;
    pub const EVIL_BOSS: i32 = 1;
    pub const JUNGLE_BOSS: i32 = 2;
    pub const DUNGEON: i32 = 3;
    pub const HALLOW: i32 = 4;
    #[allow(dead_code)] // the ladder's top rung; no in-scope style sets it
    pub const TEMPLE: i32 = 5;
}

/// `DungeonGenerationStyles.Cavern` (`DungeonGenerationStyles.cs:186-225`)
/// — the paint fields: brick 38, wall 349, EarlyGame tier, EdgeDither true.
pub(crate) fn style_cavern() -> SnakeStyle {
    SnakeStyle { brick_tile: 38, brick_wall: 349, unbreakable_tier: wall_tiers::EARLY_GAME, edge_dither: true }
}

/// `DungeonGenerationStyles.Corruption` (`:311-350`) — brick 25, wall 3,
/// EvilBoss tier, EdgeDither true.
pub(crate) fn style_corruption() -> SnakeStyle {
    SnakeStyle { brick_tile: 25, brick_wall: 3, unbreakable_tier: wall_tiers::EVIL_BOSS, edge_dither: true }
}

/// `DungeonGenerationStyles.Crimson` (`:352-391`) — brick 203, wall 83,
/// EvilBoss tier, EdgeDither true.
pub(crate) fn style_crimson() -> SnakeStyle {
    SnakeStyle { brick_tile: 203, brick_wall: 83, unbreakable_tier: wall_tiers::EVIL_BOSS, edge_dither: true }
}

/// `DungeonGenerationStyles.Jungle` (`:598-639`) — brick 59, wall 64,
/// JungleBoss tier, EdgeDither true.
pub(crate) fn style_jungle() -> SnakeStyle {
    SnakeStyle { brick_tile: 59, brick_wall: 64, unbreakable_tier: wall_tiers::JUNGLE_BOSS, edge_dither: true }
}

/// `DungeonGenerationStyles.Snow` (`:227-267`) — brick 161, wall 71,
/// EarlyGame tier, EdgeDither true.
pub(crate) fn style_snow() -> SnakeStyle {
    SnakeStyle { brick_tile: 161, brick_wall: 71, unbreakable_tier: wall_tiers::EARLY_GAME, edge_dither: true }
}

/// `DungeonGenerationStyles.Desert` (`:269-309`) — brick 396, wall 187,
/// EarlyGame tier, EdgeDither FALSE (`:307`).
pub(crate) fn style_desert() -> SnakeStyle {
    SnakeStyle { brick_tile: 396, brick_wall: 187, unbreakable_tier: wall_tiers::EARLY_GAME, edge_dither: false }
}

/// `DungeonGenerationStyles.Hallow` (`:433-473`) — brick 117, wall 28,
/// Hallow tier, EdgeDither true.
pub(crate) fn style_hallow() -> SnakeStyle {
    SnakeStyle { brick_tile: 117, brick_wall: 28, unbreakable_tier: wall_tiers::HALLOW, edge_dither: true }
}

/// `DungeonGenerationStyles.Temple` (`:641-678`, a `TempleStyleData` whose
/// override only gates features) — brick 226, wall 87, the default −1 tier
/// (no `UnbreakableWallProgressionTier` set), EdgeDither FALSE (`:676`).
pub(crate) fn style_temple() -> SnakeStyle {
    SnakeStyle { brick_tile: 226, brick_wall: 87, unbreakable_tier: -1, edge_dither: false }
}

/// `DungeonGenerationStyles.GetCurrentDungeonStyle`
/// (`DungeonGenerationStyles.cs:680-720`) — the style-0 wrapper over the
/// rolled colour's brick triple; Dungeon tier (`:684`), EdgeDither false
/// (`:717`). `brick_wall` is the drunk-rolled wall when there is one
/// (`:687` copies `CurrentDungeonGenVars.brickWallType`), else the colour's.
pub(crate) fn style_current_dungeon(color: DungeonColor, brick_wall: u16) -> SnakeStyle {
    SnakeStyle {
        brick_tile: color.brick_tile(),
        brick_wall,
        unbreakable_tier: wall_tiers::DUNGEON,
        edge_dither: false,
    }
}

/// The colour roll + drunk wall re-roll of
/// `SetupDungeonGenVarVariables` (`DungeonCrawler.cs:56-108`). Returns the
/// rolled [`DungeonColor`] and the effective brick wall (the drunk
/// `genRand.Next(3)` overrides it to 7/8/9, `:94-108`). `rng` is the Dunes
/// pass stream (`WorldGen.genRand` at the `:11553/:11557` call sites).
///
/// The remix pin (`:57-60`: `crimson ? 2 : 0`) needs the crimson-side flag;
/// the port passes it explicitly. The window-wall triples (`:68-91`) and
/// the entrance-type rolls (`:184-210`) are the dungeon-content lane's, not
/// the snake's — cited skip (the snake paints brick + wall only).
pub(crate) fn roll_dungeon_color(
    rng: &mut super::Rng,
    flags: SeedFlags,
    crimson: bool,
) -> (DungeonColor, u16) {
    let mut num = rng.range(0, 3);
    if flags.contains(SeedFlags::REMIX) {
        num = if crimson { 2 } else { 0 };
    }
    let color = match num {
        1 => DungeonColor::Green,
        2 => DungeonColor::Pink,
        _ => DungeonColor::Blue,
    };
    let mut brick_wall = color.brick_wall();
    if flags.contains(SeedFlags::DRUNK) {
        brick_wall = match rng.range(0, 3) {
            1 => 8,
            2 => 9,
            _ => 7,
        };
    }
    (color, brick_wall)
}

/// `DungeonUtils.CreatePotentialDungeonBounds`
/// (`DungeonUtils.cs:2113-2133`) — the inner/outer potential-dungeon rects.
/// The snake's caller passes `percentInMiddle = 0.1`, `percentOnEdges =
/// 0.05` (`DungeonCrawler.cs:109`); `percentOnTop`/`Bottom` default to the
/// surface/underworld fractions. `dungeon_entrance_is_underground` is
/// `SpecialSeedFeatures.DungeonEntranceIsUnderground`
/// (`SpecialSeedFeatures.cs:65-75`: drunk → true, else noSurface);
/// `world_surface_high` is `GenVars.worldSurfaceHigh` (`TerrainPass.cs:233`).
pub(crate) fn create_potential_dungeon_bounds(
    max_x: i32,
    max_y: i32,
    world_surface: f64,
    world_surface_high: f64,
    underworld_layer: i32,
    left_dungeon: bool,
    dungeon_entrance_is_underground: bool,
) -> (DungeonBounds, DungeonBounds) {
    let percent_in_middle = 0.10000000149011612;
    let percent_on_edges = 0.05000000074505806;
    // `:2115-2122`: the top/bottom fractions (the -1 sentinels resolve to
    // the surface/underworld bands).
    let percent_on_top = if !dungeon_entrance_is_underground {
        (world_surface + 10.0) / max_y as f64
    } else {
        (world_surface_high + 10.0) / max_y as f64
    };
    let percent_on_bottom = (underworld_layer as f64 - 10.0) / max_y as f64;
    let num = percent_in_middle / 2.0;
    // `:2125-2128`: the left/right band per dungeon side.
    let num2 = if left_dungeon {
        (max_x as f64 * percent_on_edges) as i32
    } else {
        (max_x as f64 * (0.5 + num)) as i32
    };
    let num3 = if left_dungeon {
        (max_x as f64 * (0.5 - num)) as i32
    } else {
        max_x - (max_x as f64 * percent_on_edges) as i32
    };
    let num4 = (max_y as f64 * percent_on_top) as i32;
    let num5 = (max_y as f64 * percent_on_bottom) as i32;
    let inner_buffer = 10;
    let mut outer = DungeonBounds::new(max_x, max_y);
    outer.set_bounds(num2, num4, num3, num5);
    let mut inner = DungeonBounds::new(max_x, max_y);
    inner.set_bounds(num2 + inner_buffer, num4 + inner_buffer, num3 - inner_buffer, num5 - inner_buffer);
    (inner, outer)
}

/// The `dungeonGenerationStyles` dual quads (`DungeonCrawler.cs:111-128`):
/// dungeon 0 = [Cavern, evil, Jungle, current], dungeon 1 = [Snow, Desert,
/// Hallow, Temple]. `evil` picks Crimson/Corruption by the world's crimson
/// flag (`WorldGen.crimson`); `current` is the rolled colour's style-0
/// wrapper. Each quad is the snake's `styles` slice (4 entries).
pub(crate) fn dual_dungeon_styles(
    crimson: bool,
    color: DungeonColor,
) -> (Vec<SnakeStyle>, Vec<SnakeStyle>) {
    dual_dungeon_styles_with_wall(crimson, color, color.brick_wall())
}

/// [`dual_dungeon_styles`] with the drunk-rolled wall carried into the
/// style-0 band (`:687`; `DungeonCrawler.cs:94-108`).
pub(crate) fn dual_dungeon_styles_with_wall(
    crimson: bool,
    color: DungeonColor,
    brick_wall: u16,
) -> (Vec<SnakeStyle>, Vec<SnakeStyle>) {
    let evil = if crimson { style_crimson() } else { style_corruption() };
    let quad0 = vec![
        style_cavern(),
        evil,
        style_jungle(),
        style_current_dungeon(color, brick_wall),
    ];
    let quad1 = vec![style_snow(), style_desert(), style_hallow(), style_temple()];
    (quad0, quad1)
}

/// One dungeon's setup product — the bounds + side + location + style quad
/// the snake step (B6) consumes. `dungeon_location` is the port's
/// `spans().dungeon_x` (the C# `GenVars.CurrentDungeonGenVars.dungeonLocation`,
/// set by the dungeon placement); the second dungeon's location is the C#
/// `genRand.Next` over the opposite beach band (`WorldGen.cs:11489`/`:11493`),
/// drawn on the Reset stream by `pipeline::reset_genvars` and threaded in as
/// `dual_dungeon_location` (a02-DSN2-1).
#[derive(Clone, Debug)]
pub(crate) struct DualDungeonSetup {
    pub dungeons: Vec<DitherSnakeDungeon>,
    pub styles: Vec<Vec<SnakeStyle>>,
    /// The two `SetupDungeonGenVarVariables` products (`DungeonCrawler.cs:54-213`)
    /// in roll order (dungeon 0, dungeon 1): colour, drunk wall, entrance type
    /// and the pregen seed.
    pub setups: Vec<DungeonGenVarSetup>,
}

/// `SetupDungeonGenVarVariables` for both dungeons (the Dunes-pass dual
/// setup, `WorldGen.cs:11551-11559`: dungeon 0 first, then dungeon 1 inside
/// the `dualDungeons` block, each a fresh colour roll) + the bounds + the
/// style quads. `rng` is the Dunes pass stream; the two colour rolls run in
/// the C#'s order (dungeon 0 first).
/// `crimson` is `WorldGen.crimson` (the evil flavour, `opts.crimson`).
pub(crate) fn setup_dual_dungeons(
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
    crimson: bool,
    max_x: i32,
    max_y: i32,
    world_surface: f64,
    world_surface_high: f64,
    dungeon_location: i32,
    dual_dungeon_location: i32,
) -> DualDungeonSetup {
    let underworld_layer = max_y - 200; // Main.UnderworldLayer (Main.cs:2790)
    let entrance_underground = if flags.contains(SeedFlags::DRUNK) {
        true
    } else {
        micro.contains(MicroSeedFlags::NO_SURFACE)
    };
    // The C# runs a FULL `SetupDungeonGenVarVariables` per dungeon
    // (`WorldGen.cs:11553`, then `:11556-11558` inside the `dualDungeons`
    // block), dungeon 0 first: each call draws the colour `Next(3)`, the drunk
    // `Next(3)` re-roll, the entrance-type loop's two `Next(3)` per iteration
    // and the pregen `Next()` (`DungeonCrawler.cs:56-210`). Drawing the two
    // colours back-to-back (`roll_dungeon_color` twice) pulled dungeon 1's
    // colour in >= 2 `Next(3)` early and left the Dunes stream short by both
    // entrance loops, so roll the whole setup once per dungeon here.
    let surface_is_in_space = micro.contains(MicroSeedFlags::SURFACE_IS_IN_SPACE);
    let setup0 = DungeonGenVarSetup::roll(rng, flags, crimson, surface_is_in_space);
    let setup1 = DungeonGenVarSetup::roll(rng, flags, crimson, surface_is_in_space);
    let (color0, wall0) = (setup0.color, setup0.brick_wall);
    let left0 = dungeon_location < max_x / 2;
    // The second dungeon sits on the opposite side (the dual layout). Its
    // column is the C# Reset draw (`WorldGen.cs:11489`/`:11493`) — the port
    // now receives it from `reset_genvars` (a02-DSN2-1) instead of mirroring
    // the first column across the centre.
    let location1 = dual_dungeon_location;
    let left1 = !left0;
    let (_inner0, outer0) = create_potential_dungeon_bounds(
        max_x, max_y, world_surface, world_surface_high, underworld_layer, left0, entrance_underground,
    );
    let (_inner1, outer1) = create_potential_dungeon_bounds(
        max_x, max_y, world_surface, world_surface_high, underworld_layer, left1, entrance_underground,
    );
    let (quad0, quad1) = dual_dungeon_styles_with_wall(crimson, color0, wall0);
    // The second quad is fixed (Snow/Desert/Hallow/Temple); `setup1` is kept
    // for its consumed draws + the entrance/pregen values.
    let dungeons = vec![
        DitherSnakeDungeon {
            outer: outer0,
            dungeon_side: if left0 { -1 } else { 1 },
            dungeon_location,
            style_count: quad0.len(),
        },
        DitherSnakeDungeon {
            outer: outer1,
            dungeon_side: if left1 { -1 } else { 1 },
            dungeon_location: location1,
            style_count: quad1.len(),
        },
    ];
    DualDungeonSetup { dungeons, styles: vec![quad0, quad1], setups: vec![setup0, setup1] }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dual quads carry the C# paint fields verbatim
    /// (`DungeonCrawler.cs:111-128` + the style statics).
    #[test]
    fn w4_f24_dual_quads_are_verbatim() {
        let (q0, q1) = dual_dungeon_styles(false, DungeonColor::Blue);
        assert_eq!(q0.len(), 4);
        assert_eq!(q1.len(), 4);
        // dungeon 0: Cavern, Corruption (crimson=false), Jungle, current.
        assert_eq!((q0[0].brick_tile, q0[0].brick_wall), (38, 349));
        assert_eq!((q0[1].brick_tile, q0[1].brick_wall), (25, 3));
        assert_eq!((q0[2].brick_tile, q0[2].brick_wall), (59, 64));
        assert_eq!((q0[3].brick_tile, q0[3].brick_wall), (41, 7));
        assert_eq!(q0[3].unbreakable_tier, 3); // Dungeon tier
        // dungeon 1: Snow, Desert, Hallow, Temple.
        assert_eq!((q1[0].brick_tile, q1[0].brick_wall), (161, 71));
        assert_eq!((q1[1].brick_tile, q1[1].brick_wall), (396, 187));
        assert!(!q1[1].edge_dither); // Desert EdgeDither false
        assert_eq!((q1[2].brick_tile, q1[2].brick_wall), (117, 28));
        assert_eq!((q1[3].brick_tile, q1[3].brick_wall), (226, 87));
        assert_eq!(q1[3].unbreakable_tier, -1); // Temple default
        assert!(!q1[3].edge_dither);
        // crimson=true swaps the evil pick.
        let (qc, _) = dual_dungeon_styles(true, DungeonColor::Blue);
        assert_eq!((qc[1].brick_tile, qc[1].brick_wall), (203, 83));
    }

    /// The colour roll always consumes one `Next(3)`; `0/1/2` map to
    /// Blue/Green/Pink (brick 41/43/44, wall 7/8/9, `DungeonCrawler.cs:56-93`).
    /// A remix world still draws that `Next(3)` and then pins `crimson ? 2 : 0`
    /// (`:57-60`); a drunk world draws a second `Next(3)` for the wall 7/8/9
    /// (`:94-108`). Seed 7 is pinned below (draws 1, 2, … are 1, 2, …).
    #[test]
    fn w4_f24_color_roll_is_deterministic() {
        let roll = |flags: SeedFlags, crimson: bool| {
            let mut rng = crate::worldgen::noise::Rng::from_seed(7);
            roll_dungeon_color(&mut rng, flags, crimson)
        };
        // Seed 7 draw 1 = 1 → Green (brick 43, wall 8); a == b replay.
        let vanilla = roll(SeedFlags::default(), false);
        assert_eq!(vanilla, (DungeonColor::Green, 8));
        assert_eq!((vanilla.0.brick_tile(), vanilla.0.brick_wall()), (43, 8));
        assert_eq!(roll(SeedFlags::default(), false), vanilla);
        // Drunk: draw 2 = 2 → the wall re-roll pins 9 over the colour's wall.
        assert_eq!(roll(SeedFlags::from(SeedFlags::DRUNK), false), (DungeonColor::Green, 9));
        // Remix still draws Next(3) (draw 1 is consumed), then pins Blue
        // (crimson=false) / Pink (crimson=true); the stream advances by
        // exactly that one draw, so the next sample matches a control Rng.
        for (crimson, want) in [(false, DungeonColor::Blue), (true, DungeonColor::Pink)] {
            let mut rng = crate::worldgen::noise::Rng::from_seed(7);
            let mut control = crate::worldgen::noise::Rng::from_seed(7);
            let got = roll_dungeon_color(&mut rng, SeedFlags::from(SeedFlags::REMIX), crimson);
            assert_eq!(got, (want, want.brick_wall()));
            let _ = control.range(0, 3);
            assert_eq!(rng.next(), control.next(), "remix consumes one Next(3)");
        }
    }

    /// `CreatePotentialDungeonBounds` splits the world by side and clamps
    /// the inner buffer (`DungeonUtils.cs:2113-2133`).
    #[test]
    fn w4_f24_potential_bounds_split_by_side() {
        let (inner_r, outer_r) =
            create_potential_dungeon_bounds(4200, 1200, 300.0, 350.0, 1000, false, false);
        // Right dungeon: x in [0.55·W, W-0.05·W] = [2310, 3990].
        assert_eq!(outer_r.left(), 2310);
        assert_eq!(outer_r.right(), 3990);
        assert_eq!(inner_r.left(), 2320);
        assert_eq!(inner_r.right(), 3980);
        let (inner_l, outer_l) =
            create_potential_dungeon_bounds(4200, 1200, 300.0, 350.0, 1000, true, false);
        // Left dungeon: x in [0.05·W, 0.45·W] = [210, 1889].
        // The C# computes `(int)(4200.0 * (0.5 - 0.10000000149011612 / 2))`
        // = 1889.999996... → 1889 (the f64 `0.05` subtraction truncates).
        assert_eq!(outer_l.left(), 210);
        assert_eq!(outer_l.right(), 1889);
        assert_eq!(inner_l.left(), 220);
        // Top = (worldSurface+10) = 310; bottom = UnderworldLayer-10 = 990.
        assert_eq!(outer_r.top(), 310);
        assert_eq!(outer_r.bottom(), 990);
    }
}
