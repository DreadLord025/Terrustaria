//! The grass/spread family of the world-growth ticks (S1-K-3b split out of
//! `growth.rs`; behaviour frozen - verbatim move). `UpdateWorld_GrassGrowth`
//! (`WorldGen.cs:75101-75341`), `SpreadGrass` (`:75978-76089`),
//! `MossConversion` (`:72225-72261`) + the moss arms (`:73176-73235`
//! overground / `:74519-74575` underground), and the M5-SPREAD-1 wall arms:
//! `Convert`'s wall chains (`:55654-56499`), `SpreadGrassWalls`
//! (`:75716-75814`) and `SpreadDesertWalls` (`:75816-75955`). The public
//! seams stay re-exported from `growth`.

use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT};
use crate::UnifiedRandom;
use crate::world::World;

use super::trees::kill_invalid_tree_above;

/// `WorldGen.UpdateWorld_GrassGrowth` (`WorldGen.cs:75101-75341`), the
/// UNDERGROUND slice (the `underground: true` caller, `:74102`): the
/// per-type table (`:75116-75186` - the infection rows gated by
/// `AllowedToSpreadInfections`, the jungle/mushroom/plant rows maxValue 10),
/// the plant-above roll (`:75188-75208`, the 226 density veto +
/// CopyPaintAndCoating), the 3x3 soil scan converting the neighbours via
/// [`spread_grass`] (`:75209-75245`) and the tail switch (`:75246-75340`,
/// [`super::underground_tail`]). The kind-2 row the old port carried is NOT
/// in the C# table (2 is not in `TileID.Sets.SpreadUnderground`,
/// `TileID.cs:419`) — the overworld kind 2
/// rides [`super::overworld::overworld_grass_growth`] (W4-g42 dispatcher
/// follow-up D1).
pub fn update_world_grass_growth(
    world: &mut World,
    i: i32,
    j: i32,
    min_i: i32,
    max_i: i32,
    min_j: i32,
    max_j: i32,
    allowed_to_spread: bool,
    rng: &mut UnifiedRandom,
    fx_ctx: &super::GrowthFxCtx<'_>,
    fx: &mut super::TreeFxRequests,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    if i < 10 || j < 10 || i >= world.width as i32 - 10 || j >= world.height as i32 - 10 {
        return;
    }
    let Some(t) = world.tile(i, j).copied() else {
        return;
    };
    let kind = t.kind;
    let (soil, soil2, grass, grass2, plant, max_value): (i16, i16, i16, i16, i16, i32) = match kind {
        23 => (0, 59, 23, 661, 24, 2),
        199 => (0, 59, 199, 662, 201, 2),
        661 => (59, 0, 661, 23, 24, 2),
        662 => (59, 0, 662, 199, 201, 2),
        60 => (59, -1, 60, -1, 61, 10),
        70 => (59, -1, 70, -1, 71, 10),
        633 => (57, -1, 633, -1, 637, 2),
        226 => (-1, -1, 226, -1, 61, 10),
        _ => return,
    };
    if matches!(kind, 23 | 199 | 661 | 662) && !allowed_to_spread {
        return;
    }
    // The plant-above roll (`:75188-75208`). `flag` records the placement for
    // the tail switch's case-60 gate (`:75250`).
    let mut flag = false;
    if plant != -1
        && min_j < world.height as i32
        && world.tile(i, min_j).is_none_or(|t| !t.active())
        && rng.next_max(max_value) == 0
    {
        // `:75191-75194`: the 226 density veto — AFTER the roll (the draw is
        // spent even when the scan refuses).
        let flag2 = !(kind == 226
            && super::jungle::too_many_jungle_plants_nearby(world, i, min_j, 2));
        if flag2 {
            flag = true;
            // `WorldGen.PlaceTile(i, minJ, num3, mute: true)` (`:75198`):
            // the per-kind arms — the flowers ride the flower ladder, the
            // jungle plant 61 its own arm, the glowing mushroom 71 the
            // below-gate + Next(5) frame (the G5 plants-pass arm).
            match plant {
                3 | 24 | 110 | 201 | 637 => {
                    super::overworld::place_flower_tile_sink(world, i, min_j, plant as u16, rng, super::reborrow_sink(&mut sink));
                }
                61 => {
                    super::overworld::place_jungle_plant_tile(world, i, min_j, rng, super::reborrow_sink(&mut sink));
                }
                71 => {
                    // `WorldGen.cs:60248-60276`: the flat mushroom-grass 70
                    // below; below the world surface the cattail climb is
                    // tried first (`:60253-60256`), and only a refused climb
                    // falls back to the Next(5)*18 frameX write (`:60273`).
                    let below_ok = min_j + 1 < world.height as i32
                        && world.tile(i, min_j + 1).is_some_and(|t| {
                            t.active() && t.slope() == 0 && !t.half_brick() && t.kind == 70
                        });
                    if below_ok {
                        let mut point = (-1i32, -1i32);
                        if (min_j as f64) > world.world_surface {
                            point = super::underground_tail::place_cat_tail_with_rng(
                                world, i, min_j, rng, super::reborrow_sink(&mut sink),
                            );
                        }
                        // `InWorld(point.X, point.Y)` — a placed cattail
                        // skips the mushroom write (the gen-time climb is
                        // `isGeneratingOrLoadingWorld`-only).
                        let in_world = point.0 >= 0
                            && point.1 >= 0
                            && point.0 < world.width as i32
                            && point.1 < world.height as i32;
                        if !in_world {
                            let fx = (rng.next_max(5) * 18) as i16;
                            super::overworld::write_plant(world, i, min_j, 71, fx);
                        }
                    }
                }
                _ => {}
            }
            // `WorldGen.PlaceTile`'s tail (`:60852-60859`): an active cell
            // runs `SquareTileFrame(i, j)` (the plant types are not in
            // `TruncatesWalls`, so no `SquareWallFrame`).
            if world.tile(i, min_j).is_some_and(|t| t.active()) {
                super::decorations::square_tile_frame_runtime(
                    world, i, min_j, true, rng, super::reborrow_sink(&mut sink),
                );
            }
            // `:75199-75201`: CopyPaintAndCoating when the placed type took.
            if world.tile(i, min_j).is_some_and(|t| t.active() && t.kind == plant as u16) {
                super::overworld::copy_paint_from(world, i, min_j, i, j);
                // `:75202-75205`: host relays the placed plant cell (A05-0099).
                if let Some(sink) = super::reborrow_sink(&mut sink) {
                    sink.tile_square(world, rng, i, min_j, 1, 1);
                }
            }
        }
    }
    // The 3x3 soil scan (`:75213-75240`). The `color` cache is the growth
    // cell's `BlockColorAndCoating()` (`:75212`), captured once.
    if soil != -1 {
        let color = block_color_at(world, i, j);
        // `WorldGen.cs:75211`: `flag3` — the host relays once after the scan.
        let mut flag3 = false;
        for k in min_i..max_i {
            for l in min_j..max_j {
                if k < 10
                    || l < 10
                    || k >= world.width as i32 - 10
                    || l >= world.height as i32 - 10
                {
                    continue;
                }
                if k == i && l == j {
                    continue;
                }
                let Some(n) = world.tile(k, l) else {
                    continue;
                };
                if !n.active() {
                    continue;
                }
                // `WorldGen.cs:75223-75238`: after the nested `SpreadGrass`
                // the caller runs its OWN `SquareTileFrame(k, l)` when the
                // cell took the target grass (the SpreadGrass-internal
                // `:76056` frame is separate — the C# frames the cell twice).
                if n.kind == soil as u16 {
                    spread_grass_colored(world, k, l, soil as u16, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                    if world.tile(k, l).is_some_and(|t| t.kind == grass as u16) {
                        super::decorations::square_tile_frame_runtime(
                            world, k, l, true, rng, super::reborrow_sink(&mut sink),
                        );
                        flag3 = true;
                    }
                } else if soil2 > -1 && grass2 > -1 && n.kind == soil2 as u16 {
                    spread_grass_colored(world, k, l, soil2 as u16, grass2 as u16, color, rng, super::reborrow_sink(&mut sink));
                    if world.tile(k, l).is_some_and(|t| t.kind == grass2 as u16) {
                        super::decorations::square_tile_frame_runtime(
                            world, k, l, true, rng, super::reborrow_sink(&mut sink),
                        );
                        flag3 = true;
                    }
                }
            }
        }
        // `:75241-75244`: `if ((Main.netMode == 2) & flag3)
        // NetMessage.SendTileSquare(-1, i, j, 3)` — centred 3×3, origin
        // `(i - 1, j - 1)`, host only (A05-0099).
        if flag3 {
            if let Some(sink) = super::reborrow_sink(&mut sink) {
                sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
            }
        }
    }
    // The tail switch (`:75246-75340`, [`super::underground_tail`]). Case 60
    // (jungle grass) was the entirely missing arm: the `Next(25)` plant roll
    // and the Plantera bulb 238 / life fruit 236 / jungle rose 233 ladder.
    // `underground_grass_tail` implements it; `flag` is its `:75250` gate.
    if kind == 60 {
        super::underground_tail::underground_grass_tail(
            world,
            i,
            j,
            min_j,
            kind as u16,
            flag,
            rng,
        );
    } else if kind == 70 {
        // `:75330-75333` - the liquid-above cattail, BEFORE the `Next(250)`
        // tree roll. The tree arm stays inline because it feeds `fx`.
        if world.tile(i, j - 1).is_some_and(|t| t.liquid > 0) {
            let _ = super::underground_tail::place_cat_tail_with_rng(
                world, i, j - 1, rng, super::reborrow_sink(&mut sink),
            );
        }
        // W4-g17 wiring - the mushroom-grass tree arm (`:75334-75338`): the
        // `genRand.Next(250) == 0 && TryGrowingTreeByType(5, i, j) &&
        // PlayerLOS(i, j)` chain queues the `TreeGrowFXCheck(i, j - 1)`.
        if rng.next_max(250) == 0 {
            let grew = super::trees::grow_tree_runtime(world, i, j, rng);
            // `if (Main.netMode == 2) NetMessage.SendTileSquare(-1, i - 1,
            // j - num2, 3, num2)` (`WorldGen.cs:30551-30554`).
            if grew {
                if let Some((sx, sy, sw, sh)) = super::trees::grown_tree_tile_square(world, i, j) {
                    if let Some(sink) = super::reborrow_sink(&mut sink) {
                        sink.tile_square(world, rng, sx, sy, sw, sh);
                    }
                }
            }
            if grew && crate::tree::player_los(i, j, fx_ctx.players) {
                fx.push((i, j - 1));
            }
        }
    }
}

/// `WorldGen.SpreadGrass` (`WorldGen.cs:75978-76089`) — the runtime slice
/// (`repeat: false`; the growth tick never recurses) lives in
/// [`spread_grass_impl`]: the `InWorld(10)` and dirt-type guards (`:75982`),
/// the surface rule with the infection-grass exemption (`:75986-75995`), the
/// 3×3 enclosure scan with the lava exception (`:76018-76034`), the
/// `CanBeClearedDuringGeneration` gate (`:76034`), the flower-27 exclusions
/// (`:76034`) and the conversion dispatch / plain write (`:76038-76057`).
///
/// `TileColorCache`'s block half (`Tile.BlockColorAndCoating`, `Tile.cs:345`):
/// the paint colour plus the Glow (fullbright) and Echo (invisible) coating
/// bits of a cell.
#[derive(Clone, Copy, Default)]
pub(crate) struct BlockColor {
    pub paint: u8,
    pub glow: bool,
    pub echo: bool,
}

/// Snapshot a cell's `BlockColorAndCoating()`.
pub(crate) fn block_color_at(world: &World, x: i32, y: i32) -> BlockColor {
    let Some(t) = world.tile(x, y) else {
        return BlockColor::default();
    };
    BlockColor {
        paint: t.paint(),
        glow: t.fullbright_block(),
        echo: world.invisible_block(x, y),
    }
}

/// `Main.tile[i, j].UseBlockColors(color)` (`WorldGen.cs:76060`): the block
/// paint + Glow + Echo bits (the wall fields are untouched).
pub(crate) fn use_block_colors(world: &mut World, x: i32, y: i32, color: BlockColor) {
    if let Some(t) = world.tile_mut(x, y) {
        t.set_paint(color.paint);
        if color.glow {
            t.flags |= FLAG_FULLBRIGHT;
        } else {
            t.flags &= !FLAG_FULLBRIGHT;
        }
    }
    world.set_invisible_block(x, y, color.echo);
}

/// `SpecialSeedFeatures.RainbowSandAndBlackSandWalls`
/// (`SpecialSeedFeatures.cs:93`) — the shimmer-ocean paint seed feature, read
/// by `SpreadGrass`'s `UseBlockColors` gate (`WorldGen.cs:76058`). It is
/// `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`):
/// `drunkWorld && tenthAnniversaryWorld && !remixWorld && !zenithWorld &&
/// !notTheBeesWorld`, the same flag test `worldgen/pipeline.rs:3047-3056`
/// and `edit/place.rs:2408-2413` read (A06-0089).
fn rainbow_sand_walls(world: &World) -> bool {
    use crate::seeds::SeedFlags as F;
    world.seeds.contains(F::DRUNK)
        && world.seeds.contains(F::TENTH_ANNIVERSARY)
        && !world.seeds.intersects(F::REMIX | F::ZENITH | F::NOT_THE_BEES)
}

/// `WorldGen.SpreadGrass` (`WorldGen.cs:75978-76089`), the worldgen/legacy
/// entry: the `color` parameter defaults to `default(TileColorCache)` (an
/// all-zero cache) and `UseBlockColors` (`:76058-76061`) runs
/// unconditionally, so the top cell's paint/Glow/Echo are cleared; the
/// `SquareTileFrame` re-frame and the recursive `UseBlockColors` runs are
/// likewise unconditional, as in the C# (the worldgen passes and the frozen
/// unit fixtures call this; the runtime growth path uses
/// [`spread_grass_colored`]).
pub fn spread_grass(world: &mut World, i: i32, j: i32, dirt: u16, grass: u16) {
    // The C# default `repeat: true` and the generation-time flag: the two
    // worldgen callers (`not_the_bees.rs`, `spider_gem_moss.rs`) recurse.
    // Fixture/legacy entry: the seed-derived stand-in stream; the worldgen
    // passes thread their live `genRand` via [`spread_grass_rng`].
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    spread_grass_rng(world, i, j, dirt, grass, &mut rng);
}

/// `WorldGen.SpreadGrass` (`WorldGen.cs:75978-76089`) with the caller's live
/// `genRand` stream threaded (`Convert` `:76042`/`:76046`/`:76050`, the
/// tree-kill `:76054`, the recursive `SpreadGrass` `:76076` and the plain
/// write's `SquareTileFrame` `:76056` all draw from the shared `genRand`).
pub fn spread_grass_rng(
    world: &mut World,
    i: i32,
    j: i32,
    dirt: u16,
    grass: u16,
    rng: &mut crate::UnifiedRandom,
) {
    let mut grass_spread = 0i32;
    spread_grass_impl(
        world,
        i,
        j,
        dirt,
        grass,
        // `TileColorCache color = default(TileColorCache)` (`:75978`).
        Some(BlockColor::default()),
        true,
        true,
        &mut grass_spread,
        rng,
        true,
        None,
    );
}

/// [`spread_grass`] inside the `tileSolid[379] = false` window
/// (`WorldGen.cs:25394`/`:26066`, `FinishNotTheBees`): an active bubble 379
/// in the 3x3 enclosure scan is non-solid (`Main.tileSolid[379]` is false
/// there, `SpreadGrass` `:76023` reads the table dynamically).
pub fn spread_grass_bubble(
    world: &mut World,
    i: i32,
    j: i32,
    dirt: u16,
    grass: u16,
    bubble_solid: bool,
) {
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    spread_grass_bubble_rng(world, i, j, dirt, grass, bubble_solid, &mut rng);
}

/// [`spread_grass_bubble`] with the caller's live `genRand` stream threaded
/// (the `FinishNotTheBees` pass's `Rng`).
pub fn spread_grass_bubble_rng(
    world: &mut World,
    i: i32,
    j: i32,
    dirt: u16,
    grass: u16,
    bubble_solid: bool,
    rng: &mut crate::UnifiedRandom,
) {
    let mut grass_spread = 0i32;
    spread_grass_impl(
        world,
        i,
        j,
        dirt,
        grass,
        Some(BlockColor::default()),
        true,
        true,
        &mut grass_spread,
        rng,
        bubble_solid,
        None,
    );
}

/// [`spread_grass`] with the C# runtime tail: `SquareTileFrame(i, j)` after
/// the plain write and `UseBlockColors(color)` for every branch (C2-14).
pub(crate) fn spread_grass_colored(
    world: &mut World,
    i: i32,
    j: i32,
    dirt: u16,
    grass: u16,
    color: BlockColor,
    rng: &mut crate::UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // The runtime arm is `repeat: false` and not generation-time
    // (`:75223,75232` pass `repeat: false`).
    let mut grass_spread = 0i32;
    spread_grass_impl(
        world,
        i,
        j,
        dirt,
        grass,
        Some(color),
        false,
        false,
        &mut grass_spread,
        rng,
        true,
        super::reborrow_sink(&mut sink),
    );
}

fn spread_grass_impl(
    world: &mut World,
    i: i32,
    j: i32,
    dirt: u16,
    grass: u16,
    color: Option<BlockColor>,
    generating: bool,
    repeat: bool,
    grass_spread: &mut i32,
    rng: &mut crate::UnifiedRandom,
    bubble_solid: bool,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // `!InWorld(i, j, 10)` (`:75982`).
    if i < 10 || j < 10 || i >= world.width as i32 - 10 || j >= world.height as i32 - 10 {
        return;
    }
    let Some(t) = world.tile(i, j) else {
        return;
    };
    if !t.active() || t.kind != dirt {
        return;
    }
    // The surface rule (`:75986-75995`): at runtime the C#'s else-if only
    // fires for the NON-infection grasses — `grass != 199 && grass != 23 &&
    // grass != 661 && grass != 662` — so plain grass 2 (and jungle 60 /
    // mushroom 70 / hallow 109 / ash 633) never converts dirt 0 at or below
    // `worldSurface`, while the infection grasses convert dirt at any depth.
    // (The earlier slice applied the rule to every grass, freezing the
    // corrupt/crimson dirt spread below the surface line.)
    // `:75994` closes the else-if with `&& !WorldGen.growGrassUnderground`:
    // the not-the-bees / remix loops raise that flag so plain grass may
    // convert dirt below the surface line (C2-16).
    // The surface rule (`:75986-75995`): the C# `else if` is
    // `(isGeneratingOrLoadingWorld || grass ∉ {199,23,661,662})
    //  && (j >= worldSurface && dirt == 0) && !growGrassUnderground`.
    // The generation-time 23/199 branch above it (`:75986-75993`) refuses the
    // interior 45-55 % band (non-anniversary) and the beach margins, and every
    // other 23/199 cell skips this surface rule.
    let gen_infection = generating && matches!(grass, 23 | 199);
    if gen_infection {
        // `WorldGen.beachDistance` (`WorldGen.cs:4058`) — the fixed 380 the
        // other worldgen slices use (`map/option.rs:20`). The C# applies the
        // centre-band/beach refusal unconditionally (no width guard,
        // `:75986-75993`).
        const BEACH_DISTANCE: i32 = 380;
        let width = world.width;
        let tenth_anniversary = world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let in_centre_band = !tenth_anniversary
            && i as f64 > width as f64 * 0.45
            && i as f64 <= width as f64 * 0.55;
        if in_centre_band || i < BEACH_DISTANCE || i >= width - BEACH_DISTANCE {
            return;
        }
    }
    if !gen_infection
        && (generating || !matches!(grass, 23 | 199 | 661 | 662))
        && !world.grow_grass_underground
        && dirt == 0
        && j as f64 >= world.world_surface
    {
        return;
    }
    // The +-1 enclosure scan with the lava exception (`:76018-76034`): the C#'s
    // `flag` starts true, ANY non-solid tile in the 3x3 clears it, and a lava
    // tile re-arms it and breaks the INNER row loop only (`:76030`'s plain
    // `break`), so a later `k` row can clear `flag` again. The spread proceeds
    // only while `flag` is cleared — a fully-solid 3x3 refuses. (The earlier
    // slice had this inverted — it refused when the box was all-empty instead
    // of all-solid, so the growth tick refused exactly the conversions the C#
    // allows. `worldgen/biomes.rs`'s `spread_jungle_grass` carries the C#
    // semantics already.)
    let mut enclosed = true;
    for k in (i - 1)..=(i + 1) {
        for l in (j - 1)..=(j + 1) {
            let Some(n) = world.tile(k, l) else {
                continue;
            };
            // `Main.tileSolid[type]` (`:76023`) is dynamic: inside the
            // `FinishNotTheBees` window bubble 379 is non-solid.
            if !(n.active()
                && crate::tiledata::TILE_SOLID.has(n.kind)
                && (bubble_solid || n.kind != 379))
            {
                enclosed = false;
            }
            if n.liquid > 0 && n.liquid_kind() == crate::tile::LiquidKind::Lava {
                enclosed = true;
                break;
            }
        }
    }
    if enclosed {
        return;
    }
    // `!CanBeClearedDuringGeneration(type, i, j, skipDualDungeonCheck: true)`
    // (`:76034` → `:80168-80175`): with the dual-dungeon check skipped the
    // gate is the bare `TileID.Sets.CanBeClearedDuringGeneration` set
    // (`TileID.cs:321` — default true, the listed kinds false). The same
    // gate `worldgen/biomes.rs`'s `spread_jungle_grass` carries.
    if !crate::tiledata::SET_CAN_BE_CLEARED_DURING_GENERATION.has(t.kind) {
        return;
    }
    // The flower-27 exclusions (`:76034`).
    if matches!(grass, 23 | 661 | 199 | 662 | 109)
        && world.tile(i, j - 1).is_some_and(|t| t.kind == 27)
    {
        return;
    }
    // `flag2 = dirt > 0 && TileID.Sets.Conversion.Grass[dirt]` (`:76038`) and
    // the conversion dispatch (`:76039-76051`): spreading a conversion grass
    // over a conversion-grass dirt converts the cell through the flavor's
    // map instead of the plain type write — corruption for 23/661, crimson
    // for 199/662, hallow for 109 (the W4-f25 C3 type-2 cell, tiles-only).
    // Everything else takes the plain write, preceded by the tree-invalidity
    // kill.
    let conversion_dirt = matches!(dirt, 2 | 23 | 199 | 109 | 477 | 492);
    if conversion_dirt && matches!(grass, 23 | 661) {
        crate::spread::convert_cell_flavor_rng(
            world,
            i,
            j,
            crate::spread::ConversionFlavor::Corruption,
            false,
            &mut *rng,
        );
    } else if conversion_dirt && matches!(grass, 199 | 662) {
        crate::spread::convert_cell_flavor_rng(
            world,
            i,
            j,
            crate::spread::ConversionFlavor::Crimson,
            false,
            &mut *rng,
        );
    } else if conversion_dirt && grass == 109 {
        // `:76048-76050` — `Convert(i, j, 2, tiles: true, walls: false)`:
        // the W4-f25 C3 type-2 cell, tiles-only (the full ladder incl. the
        // torch/golf/mud-adjacency rows the flavor map lacked). The cell's
        // tree cross-kill / frame rolls ride the caller's stream (a03-P1-2).
        crate::spread::convert_hallow_cell_halves_rng(world, i, j, true, false, &mut *rng);
    } else {
        kill_invalid_tree_above(world, i, j, grass, &mut *rng, super::reborrow_sink(&mut sink));
        // `Main.tile[i, j].type = (ushort)grass` (`:76055`) — a FIELD write:
        // the cell's wall/liquid/frames survive (the vine-arm precedent,
        // W4-g42 GROWTH FINAL; the old whole-Tile replacement zeroed them).
        // The active bit is already set (the entry gate proved it).
        let idx = world.index(i, j);
        world.tiles[idx].kind = grass;
        // `WorldGen.SpreadGrass` never touches `Main.tileFrameImportant`
        // (`:76054-76056`): the port used to invent a global
        // `frame_important[grass] = true` here for the legacy/worldgen path,
        // which is not C# state (the flag would also route the converted grass
        // away from `reframe_area` and feed the frame-important tree gates in
        // `worldgen::seed_tails`). The write is gone.
        // `WorldGen.SquareTileFrame(i, j)` (`:76056`) — unconditional after
        // the plain write (only the `UseBlockColors` call below carries the
        // colour/seed gate). `SquareTileFrame` is the TILE half only: the C#
        // never calls `SquareWallFrame` from `SpreadGrass`, and the W4-g42
        // witness pins that the wall frame survives the plain write. The C#
        // call runs the 3x3 `TileFrame` walk with the `TileFrameImportant`
        // `Check*` dispatch and draws the centre reset `genRand.Next(0, 3)`
        // from the caller's stream (c28224/c28225/c28226), so the call goes
        // through the decorations runtime helper (caller `rng`), not the
        // cosmetic-only `reframe_tiles_area` (`world.frame_rng`).
        super::decorations::square_tile_frame_runtime(
            world, i, j, true, rng, super::reborrow_sink(&mut sink),
        );
    }
    // `Main.tile[i, j].UseBlockColors(color)` (`:76058-76061`) — runs for EVERY
    // conversion branch (the plain write and the flavour converts): the
    // converted cell inherits the spread source's paint + coatings. The six
    // grasses (`num6`) skip it on the `RainbowSandAndBlackSandWalls` seed
    // feature, which [`rainbow_sand_walls`] reads from the world's seed flags
    // (A06-0089).
    let grassy = matches!(grass, 23 | 661 | 199 | 662 | 109 | 492);
    if let Some(color) = color {
        if !grassy || !rainbow_sand_walls(world) {
            use_block_colors(world, i, j, color);
        }
    }
    // `NetMessage.SendTileSquare(-1, i, j, 3)` (`WorldGen.cs:76062`): centred
    // 3×3, origin `(i - 1, j - 1)`; the sink relays it on the host only
    // (A05-0099). Runs on every branch, before the `repeat` recursion.
    if let Some(sink) = super::reborrow_sink(&mut sink) {
        sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
    }
    // The `repeat` recursion (`:76063-76084`): after the spread, re-run
    // `SpreadGrass` over the same 3x3 for every neighbour still of type
    // `dirt`, bounded by `grassSpread < 1000`. The C# recursive call
    // (`:76076`) uses the parameter defaults — `color: default(TileColorCache)`
    // (an all-zero cache that still runs `UseBlockColors`, clearing the child's
    // paint/coating) and `repeat: true` — so the port passes an explicit
    // all-zero [`BlockColor`] rather than `None`.
    if repeat {
        for m in (i - 1)..=(i + 1) {
            for n in (j - 1)..=(j + 1) {
                let (u_active, u_kind) = match world.tile(m, n) {
                    Some(u) => (u.active(), u.kind),
                    None => continue,
                };
                if !u_active || u_kind != dirt {
                    continue;
                }
                if *grass_spread < 1000 {
                    *grass_spread += 1;
                    spread_grass_impl(
                        world,
                        m,
                        n,
                        dirt,
                        grass,
                        Some(BlockColor::default()),
                        generating,
                        true,
                        grass_spread,
                        &mut *rng,
                        bubble_solid,
                        super::reborrow_sink(&mut sink),
                    );
                    *grass_spread -= 1;
                }
            }
        }
    }
}

/// `WorldGen.MossConversion` (`WorldGen.cs:72225-72261`): the moss family's
/// internal conversion map — a moss-brick tile spreads over the pearlstone 38
/// unchanged, a moss tile over the dirt 1 unchanged, and every other kind maps
/// through the stone/moss-id pairs (the gray × purple × blue × green × brown
/// families); an unmapped kind returns 0, which `SpreadGrass(dirt, 0)` writes as
/// dirt 0 (`:73190-73192`).
fn moss_conversion(this_type: u16, other_type: u16) -> u16 {
    if crate::tiledata::SET_TILE_MOSS_BRICK.has(this_type) && other_type == 38 {
        return this_type;
    }
    if crate::tiledata::TILE_MOSS.has(this_type) && other_type == 1 {
        return this_type;
    }
    match this_type {
        182 | 515 => {
            if this_type == 182 {
                515
            } else {
                182
            }
        }
        180 | 513 => {
            if this_type == 180 {
                513
            } else {
                180
            }
        }
        179 | 512 => {
            if this_type == 179 {
                512
            } else {
                179
            }
        }
        381 | 517 => {
            if this_type == 381 {
                517
            } else {
                381
            }
        }
        534 | 535 => {
            if this_type == 534 {
                535
            } else {
                534
            }
        }
        536 | 537 => {
            if this_type == 536 {
                537
            } else {
                536
            }
        }
        539 | 540 => {
            if this_type == 539 {
                540
            } else {
                539
            }
        }
        625 | 626 => {
            if this_type == 625 {
                626
            } else {
                625
            }
        }
        627 | 628 => {
            if this_type == 627 {
                628
            } else {
                627
            }
        }
        183 | 516 => {
            if this_type == 183 {
                516
            } else {
                183
            }
        }
        181 | 514 => {
            if this_type == 181 {
                514
            } else {
                181
            }
        }
        _ => 0,
    }
}

/// `UpdateWorld_OvergroundTile`'s moss branch (`WorldGen.cs:73176-73235`): a
/// moss tile (the `Main.tileMoss` family or the `tileMossBrick` family) with a
/// `NextDouble() < 0.5` roll converts the dirt/pearlstone neighbours in its
/// clamped box through [`moss_conversion`] — each conversion re-frames its
/// cell — and a `Next(6)` roll sprays a loose moss 184 into a free neighbour.
///
/// The paint/coating copy and the `color` argument of `SpreadGrass` are ported
/// ([`block_color_at`] → [`spread_grass_colored`] / [`copy_paint_and_coating`]);
/// the host relays ride the sink (A05-0099).
pub(super) fn grow_moss_arm(world: &mut World, i: i32, j: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, rng: &mut UnifiedRandom, mut sink: Option<&mut dyn super::GrowthSink>) {
    // `:73178`: the overground-only `NextDouble() < 0.5` gate. The underground
    // twin (`:74519`) has NO such gate — it calls [`moss_arm_body`] directly.
    if rng.next_double() >= 0.5 {
        return;
    }
    moss_arm_body(world, i, j, min_i, max_i, min_j, max_j, rng, super::reborrow_sink(&mut sink));
}

/// `UpdateWorld_UndergroundTile`'s moss branch (`WorldGen.cs:74519-74575`):
/// the SAME body as the overground arm but with NO `NextDouble` gate — every
/// active moss/moss-brick pick converts its box and rolls the 184 spray. The
/// `flag9` net gate (`:74541-74544`, `netMode == 2 & flag9`) rides the sink
/// like the overground twin (A05-0099).
pub(super) fn grow_moss_arm_underground(world: &mut World, i: i32, j: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, rng: &mut UnifiedRandom, mut sink: Option<&mut dyn super::GrowthSink>) {
    moss_arm_body(world, i, j, min_i, max_i, min_j, max_j, rng, super::reborrow_sink(&mut sink));
}

/// The shared moss-arm body (`WorldGen.cs:73178-73235` overground /
/// `:74519-74575` underground — identical bar the caller's `NextDouble` gate):
/// the clamped-box dirt/pearlstone conversion through [`moss_conversion`] +
/// `SpreadGrass` + the per-cell re-frame, then the `Next(6)` / `Next(4)` loose
/// moss 184 spray into a free 4-neighbour.
///
/// The spray routes through `PlaceTile(…, 184)` (`:60300-60318` — the
/// solid-moss/moss-brick 4-neighbour support gate, `frameX = style*18`,
/// `frameY = Next(3)*18`, `SquareTileFrame`), then copies the source cell's
/// paint/coating (`:73227`/`:74568`). The C2-13 fix carries the support gate,
/// the frame roll, the re-frame and the colour copy; the host relays ride the
/// sink (A05-0099).
fn moss_arm_body(world: &mut World, i: i32, j: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, rng: &mut UnifiedRandom, mut sink: Option<&mut dyn super::GrowthSink>) {
    let Some(tile) = world.tile(i, j) else {
        return;
    };
    let this_type = tile.kind;
    // `:73182` / `:74523`: the `TileColorCache` the conversions inherit.
    let color = block_color_at(world, i, j);
    // `:73181` / `:74522`: `flag` — the host relays a converted cell once.
    let mut flag = false;
    for m in min_i..max_i {
        for n in min_j..max_j {
            if i == m && j == n {
                continue;
            }
            let Some(neighbour) = world.tile(m, n) else {
                continue;
            };
            if !neighbour.active() || !matches!(neighbour.kind, 1 | 38) {
                continue;
            }
            // `:73190-73191` — the C# calls `SpreadGrass(dirt, MossConversion(..))`
            // unconditionally: an unmapped pair yields `num19 == 0`, and
            // `SpreadGrass` then writes dirt 0 (`:76055`) rather than skipping.
            let converted = moss_conversion(this_type, neighbour.kind);
            spread_grass_colored(world, m, n, neighbour.kind, converted, color, rng, super::reborrow_sink(&mut sink));
            if world.tile(m, n).is_some_and(|t| t.kind == converted) {
                // `SquareTileFrame(num17, num18)` (`WorldGen.cs:73192-73196` /
                // `:74533-74537` = nine `TileFrame`s, `:81694-81705`): the
                // tile frames re-derive; `Framing.WallFrame` is NOT called, so
                // the converted cell's wall frame/paint stays as-is. Caller
                // `genRand` stream with the `Check*` dispatch (c28224-26).
                super::decorations::square_tile_frame_runtime(
                    world, m, n, true, rng, super::reborrow_sink(&mut sink),
                );
                flag = true;
            }
        }
    }
    // `:73200-73203` / `:74541-74544`: `if ((Main.netMode == 2) & flag)
    // NetMessage.SendTileSquare(-1, i, j, 3)` — centred 3×3, origin
    // `(i - 1, j - 1)`, host only (A05-0099).
    if flag {
        if let Some(sink) = super::reborrow_sink(&mut sink) {
            sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
        }
    }
    if rng.next_max(6) == 0 {
        // The ±1 spray (`:73204-73229` / `:74545-74570`): a free neighbour
        // takes the loose moss 184 through `PlaceTile` (the support gate +
        // frame roll), then `CopyPaintAndCoating` from the sprayed-from cell.
        let (mut tx, mut ty) = (i, j);
        match rng.next_max(4) {
            0 => tx -= 1,
            1 => tx += 1,
            2 => ty -= 1,
            _ => ty += 1,
        }
        if !world.tile(tx, ty).is_some_and(|t| t.active()) {
            if place_moss_184(world, tx, ty, rng, super::reborrow_sink(&mut sink)) {
                let (dst, src) = (world.index(tx, ty), world.index(i, j));
                super::copy_paint_and_coating(world, dst, src);
            }
            // `:73229-73232` / `:74570-74573`: `if (Main.netMode == 2 &&
            // active) NetMessage.SendTileSquare(-1, num20, num21)` (A05-0099).
            if world.tile(tx, ty).is_some_and(|t| t.active()) {
                if let Some(sink) = super::reborrow_sink(&mut sink) {
                    sink.tile_square(world, rng, tx, ty, 1, 1);
                }
            }
        }
    }
}

/// `WorldGen.PlaceTile(…, 184)`'s case (`:60300-60318`): the support gate — a
/// SOLID neighbour carrying moss (`TILE_MOSS`) or moss brick
/// (`SET_TILE_MOSS_BRICK`) — then `frameX = 0`, `frameY = Next(3)*18`,
/// `SquareTileFrame`. The two support sets are checked independently, so a
/// cell supported by both runs the write (and its `Next(3)`) twice — the C#
/// shape. The inactive seat is cleared first (`:60070-60073`
/// `Clear(Tile | TilePaint | Slope)`), and `PlaceTile`'s active tail
/// (`:60852-60859`) runs one more `SquareTileFrame` and returns whether the
/// cell is active.
fn place_moss_184(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) -> bool {
    // `WorldGen.cs:60070-60073`: an inactive seat is cleared before the type
    // dispatch — `Clear(Tile)` (kind/frames), `Clear(TilePaint)` (paint, Glow,
    // Echo), `Clear(Slope)` (slope, half-brick). The wall (with its paint and
    // coatings), liquid and wiring survive; 184 is not in
    // `ResetsHalfBrickPlacementAttempt`, so the active arm does not apply.
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        let idx = world.index(x, y);
        let tile = &mut world.tiles[idx];
        tile.kind = 0;
        tile.frame_x = 0;
        tile.frame_y = 0;
        tile.meta = 0;
        tile.flags &= !(FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
        if world.invisible_block(x, y) {
            world.set_invisible_block(x, y, false);
        }
    }
    for brick in [false, true] {
        let supported = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            world.tile(nx, ny).is_some_and(|t| {
                if brick {
                    crate::tiledata::SET_TILE_MOSS_BRICK.has(t.kind)
                } else {
                    crate::tiledata::TILE_MOSS.has(t.kind)
                }
            }) && crate::edit::solid_tile(world, nx, ny)
        });
        if !supported {
            continue;
        }
        let frame_y = (rng.next_max(3) * 18) as i16;
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 184;
            t.frame_x = 0;
            t.frame_y = frame_y;
        }
        // 184 is `Main.tileFrameImportant[184] = true` (`Main.cs:7414`): its
        // case-184 arm lives in `TileFrameImportant`. Mark the world so the
        // post-edit cosmetic reframe keeps the just-rolled frameY instead of
        // overwriting it — the same guard `grow_cactus` sets for kind 80
        // (`:305-308`). `SquareTileFrame(i, j)` (`:60308`/`:60316`) runs its
        // `Check*` dispatch (`check_long_moss`, which always draws a
        // `Next(3)`, `:86686`) from the caller's `genRand` stream.
        if world.frame_important.len() <= 184 {
            world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
        }
        world.frame_important[184] = true;
        super::decorations::square_tile_frame_runtime(
            world, x, y, true, rng, super::reborrow_sink(&mut sink),
        );
    }
    // `WorldGen.PlaceTile`'s tail (`:60852-60859`): an active cell runs one
    // more `SquareTileFrame` (184 is not in `TruncatesWalls`, so no
    // `SquareWallFrame`) and PlaceTile reports true; c28227/c28229.
    let active = world.tile(x, y).is_some_and(|t| t.active());
    if active {
        super::decorations::square_tile_frame_runtime(
            world, x, y, true, rng, super::reborrow_sink(&mut sink),
        );
    }
    active
}

// --- M5-SPREAD-1: the underground dispatcher + its wall arms -----------------

/// `WallID.Sets.SpreadsCorruption` (`WallID.cs:48`) — the walls that carry the
/// corruption into `SpreadGrassWalls`/`SpreadDesertWalls`.
const SPREADS_CORRUPTION_WALLS: [u16; 4] = [69, 217, 220, 3];
/// `WallID.Sets.SpreadsCrimson` (`WallID.cs:50`).
const SPREADS_CRIMSON_WALLS: [u16; 4] = [83, 81, 218, 221];
/// `WallID.Sets.SpreadsHallow` (`WallID.cs:52`).
const SPREADS_HALLOW_WALLS: [u16; 4] = [70, 219, 222, 28];
/// `WallID.Sets.Conversion.Grass` (`WallID.cs:11`).
const CONVERSION_GRASS_WALLS: [u16; 12] = [63, 64, 65, 66, 67, 68, 69, 70, 81, 264, 265, 268];
/// `WallID.Sets.Conversion.Stone` (`WallID.cs:13`).
const CONVERSION_STONE_WALLS: [u16; 12] = [1, 61, 185, 3, 28, 83, 262, 274, 246, 248, 269, 349];
/// `WallID.Sets.Conversion.Dirt` (`WallID.cs:15`).
const CONVERSION_DIRT_WALLS: [u16; 2] = [2, 16];
/// `WallID.Sets.Conversion.Snow` (`WallID.cs:17`).
const CONVERSION_SNOW_WALLS: [u16; 2] = [40, 249];
/// `WallID.Sets.Conversion.Ice` (`WallID.cs:19`).
const CONVERSION_ICE_WALLS: [u16; 2] = [71, 266];
/// `WallID.Sets.CanBeConvertedToGlowingMushroom` (`WallID.cs:40`).
const CAN_BECOME_GLOWING_MUSHROOM_WALLS: [u16; 4] = [64, 67, 15, 247];
/// `WallID.Sets.Conversion.HardenedSand` (`WallID.cs:23`).
const CONVERSION_HARDENED_SAND_WALLS: [u16; 8] = [216, 217, 219, 218, 304, 305, 307, 306];
/// `WallID.Sets.Conversion.Sandstone` (`WallID.cs:21`).
const CONVERSION_SANDSTONE_WALLS: [u16; 8] = [187, 220, 222, 221, 275, 308, 310, 309];
/// `WallID.Sets.Conversion.PureSand` (`WallID.cs:25`).
const CONVERSION_PURE_SAND_WALLS: [u16; 4] = [216, 187, 304, 275];
/// `WallID.Sets.Conversion.NewWall1..4` (`WallID.cs:27-33`).
const CONVERSION_NEW_WALLS: [[u16; 10]; 4] = [
    [188, 192, 200, 204, 212, 276, 280, 288, 292, 300],
    [189, 193, 201, 205, 213, 277, 281, 289, 293, 301],
    [190, 194, 202, 206, 214, 278, 282, 290, 294, 302],
    [191, 195, 203, 207, 215, 279, 283, 291, 295, 303],
];
/// `TileID.Sets.SpreadsHallow` (`TileID.cs:343`): the hallow-source tiles.
const SPREADS_HALLOW: [u16; 10] = [109, 492, 117, 116, 402, 403, 164, 115, 110, 113];

/// W4-f25 C4 seam: the type-7 purify cell's `:55465` dirt arm unions
/// HardenedSand/Snow/Dirt. `convert_wall_by_case(7)` now carries that union
/// itself; these membership tests remain the type-16/18 consumers' gate
/// (`spread.rs`).
pub(crate) fn conversion_hardened_sand_walls_contains(wall: u16) -> bool {
    CONVERSION_HARDENED_SAND_WALLS.contains(&wall)
}

/// W4-f25 C4 seam — the Snow half of the same `:55465` union.
pub(crate) fn conversion_snow_walls_contains(wall: u16) -> bool {
    CONVERSION_SNOW_WALLS.contains(&wall)
}

/// W4-f25 closeout seam — the Convert type-16/18 wall unions read these
/// (`WorldGen.cs:56044`/`:56127`); the shared `convert_wall_by_case` carries
/// no 15/16/18/19 arm (those types are the dungeon-biome cells, ported in
/// `spread.rs` with their own wall chains).
pub(crate) fn conversion_dirt_walls_contains(wall: u16) -> bool {
    CONVERSION_DIRT_WALLS.contains(&wall)
}

/// W4-f25 closeout seam — the NewWall1..4 membership for the type-18 wall
/// ladder (`WorldGen.cs:56131-56146`), in set order (the first matching set
/// picks the 212-215 target).
pub(crate) fn conversion_new_wall_set(wall: u16) -> Option<usize> {
    CONVERSION_NEW_WALLS.iter().position(|set| set.contains(&wall))
}

/// W4-f25 closeout seam — the Convert type-17 wall union's Stone/Ice/Sandstone
/// thirds (`WorldGen.cs:56644`; NewWall1..4 rides `conversion_new_wall_set`).
pub(crate) fn conversion_stone_walls_contains(wall: u16) -> bool {
    CONVERSION_STONE_WALLS.contains(&wall)
}
pub(crate) fn conversion_ice_walls_contains(wall: u16) -> bool {
    CONVERSION_ICE_WALLS.contains(&wall)
}
pub(crate) fn conversion_sandstone_walls_contains(wall: u16) -> bool {
    CONVERSION_SANDSTONE_WALLS.contains(&wall)
}
/// `TileID.Sets.SpreadUnderground` (`ID/TileID.cs:419`) — the underground
/// tiles the growth pass runs the grass arm over.
pub(super) const SPREAD_UNDERGROUND: [u16; 9] = [23, 661, 109, 199, 662, 60, 70, 633, 226];

/// `WorldGen.Convert`'s wall chains — every conversion type's wall arm
/// (`WorldGen.cs:55654+` crimson/type 4, `:55730+` hallow/type 2, `:55815+`
/// corruption/type 1, `:55891+` glowing mushroom/type 3, `:55917+` desert/
/// type 5, `:55963+` snow/type 6, `:56000+` purify/type 7, `:56081+`
/// cleanse/type 0, `:56318+` jungle-mud/type 11, `:56437+` corruption-II/
/// type 12):
/// the cell's wall set picks the new wall and the chain skips a cell that
/// already carries it. M5-SPREAD-2c extends the three evil types with the
/// 0/3/5/6/7/11/12 arms.
///
/// `y`/`world_surface`/`rng` carry the 0/11-case's `Next(10)` surface roll
/// (`:56087-56091`, `:56335-56339`); the pure types pass `None`.
///
/// Self-contained seams: the type 0/11 `61/185/204-207` no-op cases and type
/// 7's `HardenedSand | Snow | Dirt` union live here (the callers used to gate
/// them). Type 0's wall-80 band arm (`:56136-56146`) stays in
/// [`crate::spread`]'s type-0 cell: it needs the world height + rock layer,
/// which this signature does not carry.
pub(crate) fn convert_wall_by_case(
    wall: u16,
    conversion_type: u8,
    y: i32,
    world_surface: f64,
    mut rng: Option<&mut UnifiedRandom>,
) -> Option<u16> {
    // `(guard set, target)` in the C#'s else-if order.
    let cases: [(usize, u16); 8] = match conversion_type {
        1 => [
            (0, 69),
            (1, 3),
            (2, 217),
            (3, 220),
            (4, 188),
            (5, 189),
            (6, 190),
            (7, 191),
        ],
        2 => [
            (0, 70),
            (1, 28),
            (2, 219),
            (3, 222),
            (4, 200),
            (5, 201),
            (6, 202),
            (7, 203),
        ],
        // 4 — the crimson.
        _ => [
            (0, 81),
            (1, 83),
            (2, 218),
            (3, 221),
            (4, 192),
            (5, 193),
            (6, 194),
            (7, 195),
        ],
    };
    // The 0/3/5/6/7/11/12 arms (`:56081+`, `:56318+`, `:56437+`) are not the
    // flat Grass/Stone/HardenedSand/Sandstone/NewWall ladder — each is its own
    // set union and switch arms.
    match conversion_type {
        // Glowing mushroom: `CanBeConvertedToGlowingMushroom` -> 80.
        3 => {
            if CAN_BECOME_GLOWING_MUSHROOM_WALLS.contains(&wall) && wall != 80 {
                return Some(80);
            }
            return None;
        }
        // Desert: (Stone | NewWall1-4 | Ice | Sandstone) -> 187, else
        // (HardenedSand | Dirt | Snow) -> 216 (`:55918-55928`).
        5 => {
            let stone_side = CONVERSION_STONE_WALLS.contains(&wall)
                || CONVERSION_SANDSTONE_WALLS.contains(&wall)
                || CONVERSION_ICE_WALLS.contains(&wall)
                || CONVERSION_NEW_WALLS[0].contains(&wall)
                || CONVERSION_NEW_WALLS[1].contains(&wall)
                || CONVERSION_NEW_WALLS[2].contains(&wall)
                || CONVERSION_NEW_WALLS[3].contains(&wall);
            if stone_side && wall != 187 {
                return Some(187);
            }
            if (CONVERSION_HARDENED_SAND_WALLS.contains(&wall)
                || CONVERSION_DIRT_WALLS.contains(&wall)
                || CONVERSION_SNOW_WALLS.contains(&wall))
                && wall != 216
            {
                return Some(216);
            }
            return None;
        }
        // Snow: the same two unions at 71 / 40 (`:55964-55974`).
        6 => {
            let stone_side = CONVERSION_STONE_WALLS.contains(&wall)
                || CONVERSION_SANDSTONE_WALLS.contains(&wall)
                || CONVERSION_ICE_WALLS.contains(&wall)
                || CONVERSION_NEW_WALLS[0].contains(&wall)
                || CONVERSION_NEW_WALLS[1].contains(&wall)
                || CONVERSION_NEW_WALLS[2].contains(&wall)
                || CONVERSION_NEW_WALLS[3].contains(&wall);
            if stone_side && wall != 71 {
                return Some(71);
            }
            if (CONVERSION_HARDENED_SAND_WALLS.contains(&wall)
                || CONVERSION_DIRT_WALLS.contains(&wall)
                || CONVERSION_SNOW_WALLS.contains(&wall))
                && wall != 40
            {
                return Some(40);
            }
            return None;
        }
        // Purify (7) / jungle-mud (11) / cleanse (0) (`:56001-56042`,
        // `:56319-56399`, `:56082-56165`) — the three share the switch and
        // the NewWall ladder; the natural-wall and sand-family arms differ.
        0 | 7 | 11 => {
            // Type 0/11's switch carries explicit no-op cases 61/185/204-207
            // (`:56156-56162` cleanse / `:56390-56396` jungle-mud): the case
            // breaks WITHOUT converting, before the default Stone→349 arm can
            // catch 61/185. Type 7 has no such cases (its default chain does
            // not reach Stone either).
            if matches!(conversion_type, 0 | 11)
                && matches!(wall, 61 | 185 | 204 | 205 | 206 | 207)
            {
                return None;
            }
            // Type 7's natural arm (the C#'s first branch, `:56003-56007`);
            // types 0/11 carry it in their default chain after the switch.
            let natural = conversion_type == 7
                && (CONVERSION_STONE_WALLS.contains(&wall)
                    || CONVERSION_ICE_WALLS.contains(&wall)
                    || CONVERSION_SANDSTONE_WALLS.contains(&wall));
            let flag = matches!(wall, 61 | 185 | 262 | 274);
            if natural && wall != 349 && !flag {
                return Some(349);
            }
            // The switch is the flag ids' own arm (`:56010-56018`) — it runs
            // exactly when the natural arm did not, so no flag gate here.
            match wall {
                262 => return Some(61),
                274 => return Some(185),
                _ => {}
            }
            // Cleanse's 292-295 -> 204-207 (`:56103-56114`).
            if matches!(conversion_type, 0 | 11) {
                if let Some(off) = [292u16, 293, 294, 295]
                    .iter()
                    .position(|&w| w == wall)
                {
                    return Some(204 + off as u16);
                }
                // The 69/70/81 grass family -> 64 (63/65 at the surface roll).
                if matches!(wall, 69 | 70 | 81) {
                    if (y as f64) < world_surface {
                        if let Some(r) = rng.as_deref_mut() {
                            return Some(if r.next_max(10) != 0 { 63 } else { 65 });
                        }
                    }
                    return Some(64);
                }
            }
            // Type 7's dirt arm unions HardenedSand | Snow | Dirt (`:56019-56022`);
            // type 11's is Dirt only (`:56361-56364`). Both run before the NewWall
            // ladder (source order).
            let dirt_side = CONVERSION_DIRT_WALLS.contains(&wall)
                || (conversion_type == 7
                    && (CONVERSION_HARDENED_SAND_WALLS.contains(&wall)
                        || CONVERSION_SNOW_WALLS.contains(&wall)));
            if conversion_type != 0 && dirt_side && wall != 2 {
                return Some(2);
            }
            if let Some(off) = CONVERSION_NEW_WALLS
                .iter()
                .position(|set| set.contains(&wall))
            {
                let target = 212 + off as u16;
                if wall != target {
                    return Some(target);
                }
            }
            // The default chain's tail (`:56365-56388` jungle-mud,
            // `:56115-56154` cleanse): the NewWall family → 212-215, the
            // HardenedSand → 216, the Sandstone → 187. Type 7's dirt arm
            // replaces it (`:56019-56022`).
            if conversion_type != 7 && CONVERSION_STONE_WALLS.contains(&wall) && wall != 349 {
                return Some(349);
            }
            if CONVERSION_HARDENED_SAND_WALLS.contains(&wall) && wall != 216 {
                return Some(216);
            }
            if CONVERSION_SANDSTONE_WALLS.contains(&wall) && wall != 187 {
                return Some(187);
            }
            return None;
        }
        // Corruption-II (`:56438-56459`): the NewWall family -> the corruption
        // analog, else any non-zero non-ebonstone wall -> 3.
        12 => {
            if CONVERSION_NEW_WALLS[0].contains(&wall) && wall != 188 {
                return Some(188);
            }
            if CONVERSION_NEW_WALLS[1].contains(&wall) && wall != 189 {
                return Some(189);
            }
            if CONVERSION_NEW_WALLS[2].contains(&wall) && wall != 190 {
                return Some(190);
            }
            if CONVERSION_NEW_WALLS[3].contains(&wall) && wall != 191 {
                return Some(191);
            }
            if wall != 0 && wall != 3 {
                return Some(3);
            }
            return None;
        }
        _ => {}
    }
    // The flat ladder is the three evil types only — the 0/3/5/6/7/11/12 arms
    // all returned above, and the C#'s switch would otherwise fall into the
    // crimson arm.
    if !matches!(conversion_type, 1 | 2 | 4) {
        return None;
    }
    for (set, target) in cases {
        let in_set = match set {
            0 => CONVERSION_GRASS_WALLS.contains(&wall),
            1 => CONVERSION_STONE_WALLS.contains(&wall),
            2 => CONVERSION_HARDENED_SAND_WALLS.contains(&wall),
            3 => CONVERSION_SANDSTONE_WALLS.contains(&wall),
            n => CONVERSION_NEW_WALLS[n - 4].contains(&wall),
        };
        if in_set && wall != target {
            return Some(target);
        }
    }
    None
}

/// The crimson source tile set (`TileID.Sets.SpreadsCrimson`, `ID/TileID.cs:353`).
fn crimson_set_slice() -> [u16; 10] {
    crate::spread::SPREADS_CRIMSON
}
/// The corruption source tile set (`TileID.Sets.SpreadsCorruption`, `ID/TileID.cs:335`).
fn corrupt_set_slice() -> [u16; 10] {
    crate::spread::SPREADS_CORRUPTION
}
/// The hallow source tile set (`TileID.Sets.SpreadsHallow`, `ID/TileID.cs:343`).
fn hallow_set_slice() -> [u16; 10] {
    SPREADS_HALLOW
}

/// The `wallDist` box scan for the source tile kind (the wall arms'
/// `:75732-75746` shape).
fn box_has_source(
    world: &World,
    wall_dist: i32,
    i: i32,
    j: i32,
    is_source: &[u16],
) -> bool {
    for k in (i - wall_dist)..=(i + wall_dist) {
        for l in (j - wall_dist)..=(j + wall_dist) {
            if world
                .tile(k, l)
                .is_some_and(|t| t.active() && is_source.contains(&t.kind))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.SpreadGrassWalls` (`WorldGen.cs:75716-75814`): an evil cell
/// spreads into the neighbouring natural walls (the 63-68 family) when its own
/// source sits in the `wallDist` box — the crimson branch checks the crimson
/// source, the corruption branch the corruption one, the hallow branch the
/// hallow one. The neighbour wall then converts through `Convert`'s wall chain
/// (`tiles: false`).
pub fn spread_grass_walls(
    world: &mut World,
    wall_dist: i32,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    if i < 10 || j < 10 || i >= world.width - 10 || j >= world.height - 10 {
        return;
    }
    let Some(tile) = world.tile(i, j) else {
        return;
    };
    let (wall, active, kind) = (tile.wall, tile.active(), tile.kind);
    let crimson = SPREADS_CRIMSON_WALLS.contains(&wall)
        || (active && crate::spread::SPREADS_CRIMSON.contains(&kind));
    let corrupt = SPREADS_CORRUPTION_WALLS.contains(&wall)
        || (active && crate::spread::SPREADS_CORRUPTION.contains(&kind));
    let hallow =
        SPREADS_HALLOW_WALLS.contains(&wall) || (active && SPREADS_HALLOW.contains(&kind));
    // `(conversion type, the neighbour wall gate, the source set)`: the
    // crimson and corruption arms accept any natural wall in the 63..=68 band
    // (`:75727` / `:75756`), while the hallow arm accepts only 63/65/66/68
    // (`:75789` — the C# `(wall != 63 && != 65 && != 66 && != 68)` chain).
    let arm: Option<(u8, &[u16], &[u16])> = if crimson {
        Some((4, &[63, 64, 65, 66, 67, 68], &crimson_set_slice()))
    } else if corrupt {
        Some((1, &[63, 64, 65, 66, 67, 68], &corrupt_set_slice()))
    } else if hallow {
        Some((2, &[63, 65, 66, 68], &hallow_set_slice()))
    } else {
        None
    };
    let Some((conversion_type, gate, source)) = arm else {
        return;
    };
    let (x, y) = (i + rng.next_range(-2, 3), j + rng.next_range(-2, 3));
    let Some(neighbour) = world.tile(x, y) else {
        return;
    };
    let neighbour = neighbour.wall;
    // `:75789`: the hallow arm folds the margin-10 test into its gate — an
    // out-of-margin rolled cell still proceeds when its own wall is 65/66/68
    // (`(!InWorld || wall != 63) && wall != 65 && wall != 66 && wall != 68`
    // is false only for those three), while the crimson (`:75727`) and
    // corruption (`:75756`) arms return on the margin first.
    let out_of_margin = x < 10 || y < 10 || x >= world.width - 10 || y >= world.height - 10;
    if out_of_margin && (conversion_type != 2 || neighbour == 63) {
        return;
    }
    if !gate.contains(&neighbour) {
        return;
    }
    if !box_has_source(world, wall_dist, i, j, source) {
        return;
    }
    let Some(new) =
        convert_wall_by_case(neighbour, conversion_type, y, world.world_surface, None) else {
        return;
    };
    let idx = world.index(x, y);
    world.tiles[idx].wall = new;
    // `Convert_ActuallyConvertWall` (`WorldGen.cs:56883-56896`) ends with
    // `SquareWallFrame(x, y)` (`:56894`), whose default `resetFrame: true`
    // (`:81707-81718`, `Framing.cs:388-395`) re-rolls the centre wall variant
    // from the caller `rng` (C# `WorldGen.genRand`, c28234); the tiles are NOT
    // framed (`Convert(..., tiles: false)`).
    crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, rng);
    // `NetMessage.SendTileSquare(-1, x, y)` (`WorldGen.cs:56895`): the host
    // relays the converted wall cell (A05-0099).
    if let Some(sink) = super::reborrow_sink(&mut sink) {
        sink.tile_square(world, rng, x, y, 1, 1);
    }
}

/// `WorldGen.SpreadDesertWalls` (`WorldGen.cs:75816-75955`): the desert walls
/// (the sandstone/hardened-sand family) convert to their evil variant when an
/// evil source sits in the `wallDist` box and the neighbour cell is still pure
/// sand.
pub fn spread_desert_walls(
    world: &mut World,
    wall_dist: i32,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    if i < 10 || j < 10 || i >= world.width - 10 || j >= world.height - 10 {
        return;
    }
    let Some(tile) = world.tile(i, j) else {
        return;
    };
    let (wall, active, kind) = (tile.wall, tile.active(), tile.kind);
    // `:75818`: the entry gate is the Sandstone WALL, the Sandstone TILE,
    // or the HardenedSand WALL — there is NO HardenedSand-tile arm (the
    // old port's extra check let a plain hardened-sand tile with an evil
    // wall through; W4-g42 GROWTH FINAL).
    let sandstone_wall = CONVERSION_SANDSTONE_WALLS.contains(&wall);
    let hardened_wall = CONVERSION_HARDENED_SAND_WALLS.contains(&wall);
    let sandstone_tile = active && crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind);
    if !sandstone_wall && !hardened_wall && !sandstone_tile {
        return;
    }
    let mut flavour = 0u8;
    // `:75823-75836`: the flavour source reads the tile TYPE without an
    // active check (unlike SpreadGrassWalls' `:75723` — an actuated evil
    // sandstone still carries its flavour; W4-g42 GROWTH FINAL).
    if SPREADS_CORRUPTION_WALLS.contains(&wall)
        || crate::spread::SPREADS_CORRUPTION.contains(&kind)
    {
        flavour = 1;
    }
    if SPREADS_HALLOW_WALLS.contains(&wall) || SPREADS_HALLOW.contains(&kind) {
        flavour = 2;
    }
    if SPREADS_CRIMSON_WALLS.contains(&wall)
        || crate::spread::SPREADS_CRIMSON.contains(&kind)
    {
        flavour = 3;
    }
    if flavour == 0 {
        return;
    }
    let conversion_type = match flavour {
        2 => 2,
        3 => 4,
        _ => 1,
    };
    let (x, y) = (i + rng.next_range(-2, 3), j + rng.next_range(-2, 3));
    let Some(neighbour) = world.tile(x, y) else {
        return;
    };
    if !CONVERSION_PURE_SAND_WALLS.contains(&neighbour.wall) {
        return;
    }
    let source: &[u16] = match conversion_type {
        4 => &crimson_set_slice(),
        2 => &hallow_set_slice(),
        _ => &corrupt_set_slice(),
    };
    if !box_has_source(world, wall_dist, i, j, source) {
        return;
    }
    // `:75920-75954`: the conversion fires only when the neighbour wall is
    // in the Sandstone or HardenedSand family (the num6 switch) AND differs
    // from the flavour's target — the PureSand gate alone is not enough.
    let neighbour_wall = neighbour.wall;
    if !CONVERSION_SANDSTONE_WALLS.contains(&neighbour_wall)
        && !CONVERSION_HARDENED_SAND_WALLS.contains(&neighbour_wall)
    {
        return;
    }
    let Some(new) =
        convert_wall_by_case(neighbour_wall, conversion_type, y, world.world_surface, None)
    else {
        return;
    };
    if neighbour_wall == new {
        return;
    }
    let idx = world.index(x, y);
    world.tiles[idx].wall = new;
    // `Convert_ActuallyConvertWall`'s `WorldGen.SquareWallFrame(x, y)`
    // (`WorldGen.cs:56894`), via `Convert(..., tiles: false)` — `resetFrame`
    // defaults true (`:81707-81718`), the variant rolls on the caller `rng`
    // (C# `WorldGen.genRand`, c28234), and the tiles are untouched.
    crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, rng);
    // `NetMessage.SendTileSquare(-1, x, y)` (`WorldGen.cs:56895`): the host
    // relays the converted wall cell (A05-0099).
    if let Some(sink) = super::reborrow_sink(&mut sink) {
        sink.tile_square(world, rng, x, y, 1, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::test_fixtures::{put, world};
    use crate::growth::tests::set_wall;
    use crate::tile::Tile;

    /// `SpreadGrass`'s enclosure gate (`WorldGen.cs:76018-76037`): the C#'s
    /// `flag` starts true, any non-solid 3x3 tile clears it, and lava re-arms
    /// it. The spread proceeds when the box is OPEN (some non-solid tile) and
    /// refuses when it is fully solid — the earlier slice had this inverted.
    #[test]
    fn spread_grass_proceeds_on_an_open_box_and_refuses_when_enclosed() {
        // An open box: the dirt cell has air above it. The surface rule
        // (:75994) keeps dirt-0 below `worldSurface`, so the fixtures sit the
        // cell under it.
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        let i = w.index(10, 20);
        w.tiles[i] = crate::tile::Tile {
            kind: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(5);
        spread_grass(&mut w, 10, 20, 0, 2);
        assert!(w.tile(10, 20).is_some_and(|t| t.kind == 2), "the open box converted");

        // An enclosed box: every 3x3 neighbour solid.
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        for dx in -1i32..=1 {
            for dy in -1i32..=1 {
                let i = w.index(10 + dx, 20 + dy);
                w.tiles[i] = crate::tile::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let i = w.index(10, 20);
        w.tiles[i] = crate::tile::Tile {
            kind: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(5);
        spread_grass(&mut w, 10, 20, 0, 2);
        assert!(
            w.tile(10, 20).is_some_and(|t| t.kind == 0),
            "the enclosed box refused"
        );

        // The lava exception's LAST-scanned-row case: lava in the final k row
        // of the box re-arms the flag and the conversion refuses even though
        // the box is open (`WorldGen.cs:76027-76031`).
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        let i = w.index(10, 20);
        w.tiles[i] = crate::tile::Tile {
            kind: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let i = w.index(11, 20);
        w.tiles[i] = crate::tile::Tile {
            kind: 0,
            liquid: 255,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
        let mut rng = UnifiedRandom::new(5);
        spread_grass(&mut w, 10, 20, 0, 2);
        assert!(
            w.tile(10, 20).is_some_and(|t| t.kind == 0),
            "the lava box refused"
        );

        // The case that separates the C#'s inner-loop `break` (`:76027-76031`,
        // which exits only the `l` loop) from a whole-scan break: lava in an
        // EARLIER k row re-arms `flag` for that row alone, the later rows still
        // scan and clear it, so the conversion PROCEEDS. A labelled/whole-scan
        // break would end with `flag` set and refuse here.
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        let i = w.index(10, 20);
        w.tiles[i] = crate::tile::Tile {
            kind: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let i = w.index(9, 20); // k = i - 1, an earlier row than the target
        w.tiles[i] = crate::tile::Tile {
            kind: 0,
            liquid: 255,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
        spread_grass(&mut w, 10, 20, 0, 2);
        assert!(
            w.tile(10, 20).is_some_and(|t| t.kind == 2),
            "the later rows clear the flag - the spread proceeds"
        );
    }

    /// `SpreadGrass`'s surface rule + enclosure gate together pin the spread
    /// DIRECTION (`WorldGen.cs:75994`, `:76018-76037`): a buried soil cell
    /// whose whole 3×3 box is solid never converts, whichever grass touches
    /// it — grass grows along exposed surfaces (including exposed cliff faces,
    /// which the C# allows: there is no "cell above must be empty" rule), not
    /// into enclosed subsoil. The exposed surface neighbour converts.
    #[test]
    fn buried_soil_stays_soil_and_exposed_soil_converts() {
        // A dirt massif: rows 100..140 solid dirt, columns 90..110. The grass
        // fringe sits on the top row; `worldSurface` below everything so the
        // surface rule is not the gate under test.
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 150.0;
        for x in 90..=110 {
            for y in 100..=140 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
            }
        }
        // The grass fringe on the exposed top row.
        for x in 90..=110 {
            let i = w.index(x, 100);
            w.tiles[i].kind = 2;
        }
        // Buried cells adjacent to grass: below the fringe, beside a future
        // side conversion — every one has a fully solid 3×3 box.
        spread_grass(&mut w, 100, 101, 0, 2); // directly below the grass
        spread_grass(&mut w, 100, 110, 0, 2); // deep inside the massif
        spread_grass(&mut w, 99, 101, 0, 2); // diagonal below the fringe edge
        assert_eq!(w.tile(100, 101).unwrap().kind, 0, "buried below grass stays dirt");
        assert_eq!(w.tile(100, 110).unwrap().kind, 0, "deep subsoil stays dirt");
        assert_eq!(w.tile(99, 101).unwrap().kind, 0, "buried diagonal stays dirt");
        // The exposed surface neighbour (air above) converts.
        let i = w.index(112, 100);
        w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
        spread_grass(&mut w, 112, 100, 0, 2);
        assert_eq!(w.tile(112, 100).unwrap().kind, 2, "exposed soil converts");
        // An exposed CLIFF face converts too — the C# gate is the enclosure
        // scan, not an above-cell test: a dirt column edge with air to the
        // side is a surface the grass may ride down.
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 150.0;
        for x in 90..=100 {
            for y in 100..=140 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
            }
        }
        let i = w.index(100, 100);
        w.tiles[i].kind = 2;
        // (100,101): dirt below the grass on the cliff edge — air at x=101.
        spread_grass(&mut w, 100, 101, 0, 2);
        assert_eq!(
            w.tile(100, 101).unwrap().kind,
            2,
            "the exposed cliff face converts (vanilla allows the side fringe)"
        );
        // One column in from the edge the same cell is buried and refuses.
        assert_eq!(w.tile(99, 101).unwrap().kind, 0);
        spread_grass(&mut w, 99, 101, 0, 2);
        assert_eq!(w.tile(99, 101).unwrap().kind, 0, "the buried cell refuses");
    }

    /// The growth-tick 3×3 scan (`UpdateWorld_GrassGrowth` `:75209-75240` →
    /// `SpreadGrass`) never converts enclosed subsoil, and the refusal is
    /// draw-free (`:76034` returns before the frame/colour tail). The
    /// conversion path is NOT draw-free: `SpreadGrass`'s plain write runs
    /// `SquareTileFrame` (`:76056`, centre `genRand.Next(0, 3)`) and the scan
    /// re-frames the converted cell (`:75226`/`:75232`, another centre roll —
    /// `c3050`), so the open world's stream runs ahead by exactly the two
    /// centre rolls of its one extra converted cell.
    #[test]
    fn the_grass_scan_leaves_buried_soil_and_the_draw_count_is_outcome_independent() {
        // Two identical dirt massifs with a corrupt-grass source on top; the
        // cell below the source is exposed to a cave pocket in one world and
        // fully buried in the other. The plant-above roll cell is blocked
        // (active stone) in both so the stream-dependent `PlaceTile` flower
        // ladder (`:60108-60176`) cannot mask the scan's draw accounting.
        let build = |pocket: bool| {
            let mut w = World::new("t".into(), 200, 200);
            w.world_surface = 150.0;
            for x in 90..=110 {
                for y in 100..=140 {
                    let i = w.index(x, y);
                    w.tiles[i] =
                        Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
                }
            }
            let i = w.index(100, 99);
            w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
            let i = w.index(100, 100);
            w.tiles[i].kind = 23; // the corrupt-grass source on the surface
            if pocket {
                // A cave pocket beside the target cell (100,101) exposes it.
                let i = w.index(99, 101);
                w.tiles[i] = Tile::default();
            }
            w
        };
        let mut open = build(true);
        let mut buried = build(false);
        let mut rng_a = UnifiedRandom::new(77);
        let mut rng_b = UnifiedRandom::new(77);
        for _ in 0..50 {
            update_world_grass_growth(&mut open, 100, 100, 99, 102, 99, 102, true, &mut rng_a, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
            update_world_grass_growth(&mut buried, 100, 100, 99, 102, 99, 102, true, &mut rng_b, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
        }
        assert_eq!(
            open.tile(100, 101).unwrap().kind,
            23,
            "the pocket-exposed neighbour converted"
        );
        assert_eq!(
            buried.tile(100, 101).unwrap().kind,
            0,
            "the buried neighbour stayed dirt"
        );
        // No grass anywhere below the surface row in the buried world.
        for x in 90..=110 {
            for y in 101..=140 {
                assert_eq!(buried.tile(x, y).unwrap().kind, 0, "buried subsoil ({x},{y})");
            }
        }
        // The scan's draw accounting (`:76056` + `:75226`/`:75232`): every
        // converted cell rolls its centre variant twice (the inner
        // `SpreadGrass` frame, then the caller's post-conversion frame). The
        // buried world converts only the two shared top-row cells
        // (99,100)/(101,100) and every later refusal returns at `:76034`
        // before any draw, so its stream sits at exactly four rolls; the open
        // world's extra conversion (100,101) puts it two rolls ahead.
        let mut mirror = UnifiedRandom::new(77);
        for _ in 0..4 {
            let _ = mirror.next();
        }
        assert_eq!(
            mirror, rng_b,
            "the buried world drew only its two shared conversions (2 centre rolls each)"
        );
        let _ = mirror.next();
        let _ = mirror.next();
        assert_eq!(
            mirror, rng_a,
            "the open world drew the two centre rolls of its extra converted cell"
        );
    }

    /// The surface rule's infection exemption (`WorldGen.cs:75994`): the
    /// `j >= worldSurface && dirt == 0` refusal fires only for the
    /// non-infection grasses — the corrupt/crimson grasses (23/199/661/662)
    /// convert dirt at any depth (the enclosure gate still applies), while
    /// plain grass 2 refuses below the surface line.
    #[test]
    fn the_surface_rule_exempts_the_infection_grasses() {
        // Width >= 761 and x = 400 so the generation-time centre-band/beach
        // refusal (`:75986-75993`, unconditional in the C#) passes.
        let mut w = World::new("t".into(), 1000, 200);
        w.world_surface = 105.0; // the cells sit BELOW the surface line
        let i = w.index(400, 120);
        w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
        spread_grass(&mut w, 400, 120, 0, 2);
        assert_eq!(w.tile(400, 120).unwrap().kind, 0, "plain grass refuses below the surface");
        spread_grass(&mut w, 400, 120, 0, 23);
        assert_eq!(w.tile(400, 120).unwrap().kind, 23, "the corruption converts at depth");
        let i = w.index(402, 120);
        w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
        spread_grass(&mut w, 402, 120, 0, 199);
        assert_eq!(w.tile(402, 120).unwrap().kind, 199, "the crimson converts at depth");
        // The enclosure gate still binds the infections: a fully solid box
        // refuses even the corruption.
        let mut w = World::new("t".into(), 1000, 200);
        w.world_surface = 105.0;
        for dx in -1i32..=1 {
            for dy in -1i32..=1 {
                let i = w.index(400 + dx, 120 + dy);
                w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
            }
        }
        spread_grass(&mut w, 400, 120, 0, 23);
        assert_eq!(w.tile(400, 120).unwrap().kind, 0, "the enclosed corruption refuses");
    }

    #[test]
    fn the_wall_arms_convert_the_neighbour_walls() {
        // `SpreadGrassWalls`/`SpreadDesertWalls` (`:75716`/`:75816`): an evil
        // cell with its source in the wallDist box converts a neighbouring
        // natural wall through Convert's wall chain; the gated arms stand
        // down without the source or with a wrong neighbour family.
        // The setup: a corrupt grass tile (23) beside a natural grass wall
        // (63) at ±2, the corruption source inside the box.
        let mut w = world();
        for dx in 0..10 {
            for dy in 200..205 {
                put(&mut w, 100 + dx, dy, 1, 0); // the stone floor
                set_wall(&mut w, 100 + dx, dy, 63); // the natural grass walls
            }
        }
        // The corrupt grass in the box (a `SpreadsCorruption` tile).
        put(&mut w, 102, 203, 23, 0);
        // The evil cell: the wall itself is a corruption-spreading wall (69)
        // at the source cell, so the arm fires from (102, 203).
        set_wall(&mut w, 102, 203, 69);
        let mut converted = false;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            spread_grass_walls(&mut w, 3, 102, 203, &mut rng, None);
            // A converted *other* cell counts: the corrupt arm turns the
            // natural grass wall (63) into its corruption wall (69 — `Convert`'s
            // grass-wall ladder, type 1 set 0). The source cell (102, 203)
            // already carries wall 69 by construction, so it is excluded —
            // otherwise the assert could never separate converted from
            // unconverted state.
            converted = (100..105).any(|x| {
                (201..205).any(|y| {
                    (x, y) != (102, 203) && w.tile(x, y).is_some_and(|t| t.wall == 69)
                })
            });
            if converted {
                break;
            }
        }
        assert!(converted, "the corruption arm converts a natural wall");

        // Without the source in the box the arm stands down.
        let mut w2 = world();
        for dx in 0..10 {
            for dy in 200..205 {
                put(&mut w2, 100 + dx, dy, 1, 0);
                set_wall(&mut w2, 100 + dx, dy, 63);
            }
        }
        set_wall(&mut w2, 102, 203, 69); // the spreading wall, but no evil tile
        let mut rng2 = UnifiedRandom::new(3);
        spread_grass_walls(&mut w2, 3, 102, 203, &mut rng2, None);
        assert!(
            (100..110).all(|x| (200..205).all(|y| {
                // The source cell keeps its own spreading wall by construction.
                (x, y) == (102, 203) || w2.tile(x, y).is_some_and(|t| t.wall == 63)
            })),
            "no source in the box - no conversion"
        );
    }

    #[test]
    fn the_spread_stop_flag_freezes_the_infection_rows() {
        // The journey `StopBiomeSpreadPower` clears
        // `WorldGen.AllowedToSpreadInfections` (`WorldGen.cs:72270-72275`);
        // the grass-growth infection rows sit behind it (`:75125-75164`).
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 200, 23, 0); // the corrupt-grass source
        put(&mut w, 101, 200, 0, 0); // the dirt neighbour
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..50 {
            update_world_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, false, &mut rng, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
        }
        assert_eq!(
            w.tile(101, 200).unwrap().kind,
            0,
            "the dirt stays dirt while the spread is stopped"
        );
        // With the flag back on the same arm converts the dirt.
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..50 {
            update_world_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
        }
        assert_eq!(
            w.tile(101, 200).unwrap().kind,
            23,
            "the corruption converts the dirt"
        );
    }

    /// W4-g42 GROWTH FINAL: `SpreadGrass`'s plain write (`:76055`) is a
    /// FIELD write — `Main.tile[i, j].type = grass` — so the converted
    /// cell's wall and liquid survive (the old whole-Tile replacement
    /// zeroed them).
    #[test]
    fn w4_g42_final_the_plain_spread_write_keeps_wall_and_liquid() {
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 150.0;
        let i = w.index(100, 100);
        w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, liquid: 120, ..Default::default() };
        w.tiles[i].wall = 2; // the natural dirt wall behind the cell
        w.tiles[i].set_wall_frame(3, 1);
        spread_grass(&mut w, 100, 100, 0, 2);
        let t = *w.tile(100, 100).unwrap();
        assert_eq!(t.kind, 2, "the dirt converted");
        assert_eq!(t.wall, 2, "the wall survives the type write");
        assert_eq!((t.wall_col(), t.wall_row()), (3, 1), "the wall frame survives");
        assert_eq!(t.liquid, 120, "the liquid survives");
    }

    /// DW-2.8: the SpreadGrass conversion dispatch (WorldGen.cs:76038-76057):
    /// a conversion-grass dirt (the Conversion.Grass set) spreads through the
    /// flavor's map, a plain write otherwise, and the tree-invalidity kill
    /// rides the plain arm.
    #[test]
    fn spread_grass_2_the_conversion_dispatch_and_the_tree_kill() {
        let mut w = World::new("t".into(), 64, 64);
        w.world_surface = 30.0;
        let idx = w.index(10, 20);
        w.tiles[idx] = Tile { kind: 2, flags: FLAG_ACTIVE, ..Default::default() };
        let tree_idx = w.index(10, 19);
        w.tiles[tree_idx] = Tile { kind: 5, flags: FLAG_ACTIVE, ..Default::default() };
        // Jungle grass over the wood grass: 60 is not a dispatch target
        // (23/661/199/662/109), so the plain write runs; a forest trunk over
        // a grass side survives (`:55356-55398`).
        spread_grass(&mut w, 10, 20, 2, 60);
        assert_eq!(w.tile(10, 20).unwrap().kind, 60);
        assert!(w.tile(10, 19).is_some_and(|t| t.active()), "jungle keeps the tree");
        // Sand under the same tree kills it — the tree arm.
        let mut w2 = World::new("t".into(), 64, 64);
        w2.world_surface = 30.0;
        let idx = w2.index(10, 20);
        w2.tiles[idx] = Tile { kind: 2, flags: FLAG_ACTIVE, ..Default::default() };
        let tree_idx = w2.index(10, 19);
        w2.tiles[tree_idx] = Tile { kind: 5, flags: FLAG_ACTIVE, ..Default::default() };
        spread_grass(&mut w2, 10, 20, 2, 112);
        assert_eq!(w2.tile(10, 20).unwrap().kind, 112);
        // The C# `!flag` switch cross-converts a forest trunk over sand to
        // the ebonwood trunk 323 (`case 5:` → `ConvertTreeAndGround(…, 323)`,
        // `WorldGen.cs:55427-55438`) instead of killing it.
        assert_eq!(
            w2.tile(10, 19).map(|t| t.kind),
            Some(323),
            "sand cross-converts the forest tree to 323"
        );
    }

    /// DW-2.8: the conversion arm — the corruption spread over a
    /// conversion-grass dirt takes the flavor's Convert (whose map turns the
    /// wood grass 2 into the corruption grass 23), and the walls are left
    /// alone (the SpreadGrass call passes walls: false).
    #[test]
    fn spread_grass_2_the_conversion_arm_converts_through_the_flavor() {
        // Width >= 761 and x = 400 to clear the unconditional generation-time
        // centre-band/beach refusal (`:75986-75993`).
        let mut w = World::new("t".into(), 1000, 64);
        w.world_surface = 30.0;
        let idx = w.index(400, 20);
        w.tiles[idx] = Tile { kind: 2, flags: FLAG_ACTIVE, ..Default::default() };
        spread_grass(&mut w, 400, 20, 2, 23);
        assert_eq!(w.tile(400, 20).unwrap().kind, 23, "the corruption map lands");
        // The `walls: false` half needs a cell that CONVERTS: (400, 20) is now
        // 23, so re-entering `spread_grass` on it returns at the dirt gate and
        // asserts nothing. Re-seed a fresh dirt cell that carries its own wall
        // and check the type converts while the wall survives
        // (`Convert(i, j, 1, tiles: true, walls: false)`, `:76042`).
        let mut w2 = World::new("t".into(), 1000, 64);
        w2.world_surface = 30.0;
        let walled = w2.index(400, 20);
        w2.tiles[walled] = Tile { kind: 2, flags: FLAG_ACTIVE, wall: 1, ..Default::default() };
        spread_grass(&mut w2, 400, 20, 2, 23);
        assert_eq!(w2.tile(400, 20).unwrap().kind, 23, "the conversion ran");
        assert_eq!(
            w2.tile(400, 20).unwrap().wall,
            1,
            "the walls stay (walls: false)"
        );
    }

    /// W4-f25 wiring: the hallow dispatch (`:76048-76050`) rides the C3
    /// type-2 cell tiles-only — the grass 2 → 109, the stone 1 neighbour is
    /// NOT touched (the single-cell overload converts only (i, j)), and the
    /// walls stay (`walls: false`). WRITTEN NOT RUN (code-only round).
    #[test]
    fn w4_f25_spread_grass_hallow_rides_the_c3_cell_tiles_only() {
        let mut w = World::new("t".into(), 64, 64);
        w.world_surface = 30.0;
        let idx = w.index(10, 20);
        w.tiles[idx] = Tile { kind: 2, flags: FLAG_ACTIVE, wall: 1, ..Default::default() };
        // A stone neighbour with a stone wall — the cell fn must not reach it.
        let n = w.index(11, 20);
        w.tiles[n] = Tile { kind: 1, flags: FLAG_ACTIVE, wall: 1, ..Default::default() };
        spread_grass(&mut w, 10, 20, 2, 109);
        assert_eq!(w.tile(10, 20).unwrap().kind, 109, "the hallow grass");
        assert_eq!(w.tile(10, 20).unwrap().wall, 1, "the wall stays (walls: false)");
        assert_eq!(w.tile(11, 20).unwrap().kind, 1, "the neighbour is untouched");
        // The torch → style 20 row (`Convert(i, j, 2)`'s `type == 4` arm,
        // `:56841-56864`, the `newStyle * 22` write at `:56855`) is NOT
        // reachable through SpreadGrass: the entry gate (`:75982`) requires the
        // cell's own type to equal `dirt`, and `flag2` (`:76038`) requires
        // `Conversion.Grass[dirt]` — a torch 4
        // is neither, so `SpreadGrass(i, j, 4, 109)` takes the plain-write
        // else arm. The row lives in the C3 Convert cell itself, so drive
        // that seam directly: a style-0 torch converts to style 20
        // (`Convert_ActuallyConvertTorch(.., 20)` → frameY 20·22).
        let mut w2 = World::new("t".into(), 64, 64);
        w2.world_surface = 30.0;
        // A torch is tileFrameImportant: the post-convert `reframe_area`
        // must not take the generic connected-frame path over it.
        w2.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w2.frame_important[4] = true;
        let t = w2.index(10, 20);
        w2.tiles[t] = Tile { kind: 4, flags: FLAG_ACTIVE, frame_y: 0, ..Default::default() };
        // A standing torch needs its support or the post-convert `CheckTorch`
        // (inside `SquareTileFrame`) kills it before the frame can be read.
        let sup = w2.index(10, 21);
        w2.tiles[sup] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        crate::spread::convert_hallow_cell_halves(&mut w2, 10, 20, true, false);
        assert_eq!(w2.tile(10, 20).unwrap().frame_y, 20 * 22, "the torch → style 20");
    }

    /// DW-2.9: `MossConversion`'s map (`WorldGen.cs:72225-72261`) — the
    /// moss-brick guard over the pearlstone, the moss guard over the dirt, the
    /// family pairs and the 0 for an unmapped kind.
    #[test]
    fn moss_conversion_3_the_map_and_its_guards() {
        // The moss-brick tiles keep the pearlstone 38 spread unchanged.
        assert_eq!(moss_conversion(512, 38), 512);
        // The moss tiles keep the dirt 1 spread unchanged.
        assert_eq!(moss_conversion(179, 1), 179);
        // The family pairs — the map runs only when BOTH guards miss: the
        // moss-brick guard covers a brick over the pearlstone 38 (515 stays),
        // so a brick maps only over a non-38 neighbour.
        assert_eq!(moss_conversion(182, 38), 515);
        assert_eq!(moss_conversion(515, 1), 182, "the brick maps over dirt");
        assert_eq!(moss_conversion(381, 38), 517);
        assert_eq!(moss_conversion(183, 38), 516);
        assert_eq!(moss_conversion(515, 38), 515, "the brick guard beats the map");
        // An unmapped kind returns 0; the caller still passes it to SpreadGrass
        // (WorldGen.cs:73190-73191 / :74531-74532), whose plain write (`:76055`)
        // turns the neighbour into dirt 0 rather than skipping it.
        assert_eq!(moss_conversion(5, 1), 0);
    }

    /// DW-2.9: the moss spread arm (`WorldGen.cs:73176-73235`) — a moss tile
    /// converts the dirt neighbours in its box through the map; the
    /// conversion re-frames the cell.
    #[test]
    fn moss_conversion_3_the_moss_arm_converts_the_neighbours() {
        let mut w = World::new("t".into(), 64, 64);
        w.world_surface = 30.0;
        // The moss 179 at (10, 20); the dirt 1 neighbours above and right.
        let midx = w.index(10, 20);
        w.tiles[midx] = Tile { kind: 179, flags: FLAG_ACTIVE, ..Default::default() };
        for &(x, y) in &[(9, 20), (10, 19), (11, 20), (10, 21)] {
            let idx = w.index(x, y);
            w.tiles[idx] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        }
        // Drive the arm: the first draw is the NextDouble < 0.5 gate
        // (`WorldGen.cs:73178`), so a seeded stream may refuse — run enough
        // attempts that one call demonstrably converts a dirt neighbour.
        // Count ONLY the four box neighbours: a re-count of the pre-existing
        // moss source at (10, 20) would otherwise make an accumulation look
        // like a conversion even when the arm converted nothing.
        let neighbours = [(9, 20), (10, 19), (11, 20), (10, 21)];
        let moss_neighbours = |w: &World| {
            neighbours
                .iter()
                .filter(|&&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 179))
                .count()
        };
        let mut rng = UnifiedRandom::new(7);
        let mut converted = false;
        for _ in 0..64 {
            let before = moss_neighbours(&w);
            grow_moss_arm(&mut w, 10, 20, 9, 11, 19, 21, &mut rng, None);
            if moss_neighbours(&w) > before {
                converted = true;
                break;
            }
        }
        assert!(
            converted,
            "the moss arm spreads the 179 onto a dirt neighbour"
        );
        assert!(
            neighbours
                .iter()
                .any(|&(x, y)| w.tile(x, y).is_some_and(|t| t.kind == 179)),
            "a converted neighbour carries the moss 179"
        );
        // The conversion leaves the moss source itself and the moss tile
        // unique-source intact.
        assert_eq!(w.tile(10, 20).unwrap().kind, 179);
    }

    /// W4-g42 D1: the kind-2 row is NOT in the C# underground table
    /// (`TileID.Sets.SpreadUnderground`, `ID/TileID.cs:419`) — the slice
    /// returns without a draw for a plain-grass cell (the overworld kind 2
    /// rides `overworld::overworld_grass_growth` instead).
    #[test]
    fn w4_g42_d1_the_underground_slice_skips_the_plain_grass() {
        let mut w = World::new("t".into(), 200, 300);
        w.world_surface = 250.0;
        let i = w.index(100, 200);
        w.tiles[i] = Tile { kind: 2, flags: FLAG_ACTIVE, ..Default::default() };
        let i = w.index(101, 200);
        w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
        let mut rng = UnifiedRandom::new(7);
        let witness = UnifiedRandom::new(7);
        update_world_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
        assert_eq!(rng, witness, "the unmapped kind draws nothing");
        assert_eq!(w.tile(101, 200).unwrap().kind, 0, "no underground plain-grass spread");
    }

    /// W4-g42 D1: the 226 density veto — the `Next(10)` plant roll draws
    /// FIRST, then `TooManyJunglePlantsNearby` refuses the placement when
    /// more than two 61/74 plants sit in the ±9×±5 box (`:73984-74007`, call `:75191`). The
    /// draw is spent even on the veto; the tail switch draws nothing for
    /// 226.
    #[test]
    fn w4_g42_d1_the_226_plant_roll_spends_before_the_density_veto() {
        let mut w = World::new("t".into(), 200, 300);
        w.world_surface = 250.0;
        let put = |w: &mut World, x: i32, y: i32, kind: u16| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
        };
        put(&mut w, 100, 200, 226);
        // Three plants in the box — the cap is 2.
        put(&mut w, 96, 198, 61);
        put(&mut w, 104, 198, 74);
        put(&mut w, 100, 196, 61);
        let mut hit = false;
        for seed in 1i32..200 {
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            update_world_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
            let roll = witness.next_max(10);
            assert_eq!(rng, witness, "seed {seed}: one Next(10), the veto adds no draw");
            if roll == 0 {
                hit = true;
                assert!(
                    !w.tile(100, 199).is_some_and(|t| t.active()),
                    "the crowded box refuses the plant"
                );
            }
        }
        assert!(hit, "some stream hits the roll");
    }

    /// W4-g42 D4: the underground 71 plant placement below the world
    /// surface tries the cattail climb first (`:60248-60275`; `PlaceCatTail`
    /// `:60255`, `frameX = genRand.Next(5) * 18` at `:60273`) - a placed
    /// 519 skips the mushroom write AND its `Next(5)` frame draw; a refused
    /// climb falls back to the write. Stream-pinned both ways (the tail
    /// switch's `Next(250)` tree roll follows every walk — pinned on the
    /// miss streams; a hit grows the tree with its own G5 draws).
    #[test]
    fn w4_g42_d4_the_71_plant_cattail_branch_skips_the_frame_draw() {
        let build = |water: bool| {
            let mut w = World::new("t".into(), 4200, 400);
            w.world_surface = 100.0;
            let put = |w: &mut World, x: i32, y: i32, kind: u16| {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
            };
            put(&mut w, 100, 200, 70); // the mushroom-grass source
            if water {
                // The water column above the source: y=195..=199 (5 deep),
                // the ground is the source itself at 200.
                for y in 195..=199 {
                    let i = w.index(100, y);
                    w.tiles[i].liquid = 255;
                }
            }
            w
        };
        // The water world: on a Next(10) hit the cattail places at 199 and
        // the Next(5) frame draw NEVER happens.
        let mut pinned_water = false;
        for seed in 1i32..400 {
            let mut w = build(true);
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            update_world_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
            let roll = witness.next_max(10);
            if roll == 0 {
                assert!(
                    w.tile(100, 199).is_some_and(|t| t.active() && t.kind == 519),
                    "the cattail 519 stands above the water"
                );
            }
            // The tail switch: the liquid-above cattail branch is RNG-free
            // (a second climb attempt refuses on the now-active cell), then
            // the Next(250) tree roll. Pin only the tree-miss streams.
            let tree = witness.next_max(250);
            if tree != 0 {
                assert_eq!(rng, witness, "seed {seed}: no Next(5) on the cattail path");
                if roll == 0 {
                    pinned_water = true;
                }
            }
        }
        assert!(pinned_water, "some stream hits the plant roll and misses the tree");
        // The dry world: the same hit writes the 71 with the Next(5) frame.
        let mut pinned_dry = false;
        for seed in 1i32..400 {
            let mut w = build(false);
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            update_world_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, &crate::growth::GrowthFxCtx::default(), &mut Vec::new(), None);
            let roll = witness.next_max(10);
            if roll == 0 {
                let fx = witness.next_max(5) * 18;
                let t = *w.tile(100, 199).unwrap();
                assert_eq!(t.kind, 71);
                assert_eq!(t.frame_x, fx as i16, "the frame is the Next(5)*18 roll");
            }
            let tree = witness.next_max(250);
            if tree != 0 {
                assert_eq!(rng, witness, "seed {seed}: the refused climb draws Next(5)");
                if roll == 0 {
                    pinned_dry = true;
                }
            }
        }
        assert!(pinned_dry, "some stream hits the dry plant roll and misses the tree");
    }

    /// W4-d103 tail (P9): the underground moss arm (`WorldGen.cs:74519-74575`)
    /// has NO `NextDouble` gate — every active moss pick converts its box.
    /// The overground twin draws the gate first; the underground draws the
    /// `Next(6)` spray roll as its FIRST word.
    #[test]
    fn w4_d103_p9_the_underground_moss_arm_has_no_double_gate() {
        let build = || {
            let mut w = World::new("t".into(), 64, 64);
            w.world_surface = 30.0;
            let midx = w.index(10, 20);
            w.tiles[midx] = Tile { kind: 179, flags: FLAG_ACTIVE, ..Default::default() };
            for &(x, y) in &[(9, 20), (10, 19), (11, 20), (10, 21)] {
                let idx = w.index(x, y);
                w.tiles[idx] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
            }
            w
        };
        // The underground arm: ONE call converts the dirt neighbours (no
        // gate roll can refuse it).
        let mut w = build();
        let mut rng = UnifiedRandom::new(7);
        grow_moss_arm_underground(&mut w, 10, 20, 9, 11, 19, 21, &mut rng, None);
        let converted = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 179)
            .count();
        assert!(converted > 1, "the ungated arm converts on the FIRST call");
        // c28225: the two converted neighbours each run their two caller-rng
        // `SquareTileFrame`s (`:76056` + `:74535`), so the caller's genRand
        // advances past the spray-only mirror (no NextDouble gate) and
        // `world.frame_rng` is never drawn by the conversion frames.
        let mut spray_only = UnifiedRandom::new(7);
        let _ = spray_only.next_max(6);
        assert_ne!(rng, spray_only, "the conversion frames draw the caller rng");
        assert_eq!(w.frame_rng, World::new("t".into(), 64, 64).frame_rng, "frame_rng untouched");
        // a == b: the twin replays byte-identical.
        let mut w2 = build();
        let mut rng2 = UnifiedRandom::new(7);
        grow_moss_arm_underground(&mut w2, 10, 20, 9, 11, 19, 21, &mut rng2, None);
        assert_eq!(rng, rng2, "a == b stream");
        assert_eq!(w.tiles, w2.tiles, "a == b tiles");
    }

    /// W4-d103 tail (P9): the underground dispatcher routes a moss pick into
    /// the ungated arm (`:74519`) — a moss 179 with dirt neighbours converts
    /// through `update_world_underground_tile` (the classic pre-hardmode
    /// world draws nothing from the infection gate ahead of it). The moss
    /// kinds never join the grass/lily/vine arms, so the dispatcher's draw
    /// prefix is the dye head's `Next(2500)` + the arm's own `Next(6)` spray
    /// roll (and the `Next(4)` direction only on a spray hit).
    #[test]
    fn w4_d103_p9_the_underground_dispatcher_runs_the_moss_arm() {
        let mut w = World::new("t".into(), 64, 64);
        w.world_surface = 10.0;
        w.rock_layer = 20.0;
        let midx = w.index(20, 30);
        w.tiles[midx] = Tile { kind: 179, flags: FLAG_ACTIVE, ..Default::default() };
        for &(x, y) in &[(19, 30), (20, 29), (21, 30), (20, 31)] {
            let idx = w.index(x, y);
            w.tiles[idx] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        }
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = rng.clone();
        crate::growth::update_world_underground_tile(
            &mut w, 20, 30, 3, true, true, false, &mut rng,
        );
        let converted = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 179)
            .count();
        assert!(converted > 1, "the dispatcher's moss arm converts the dirt box");
        assert_eq!(w.tile(20, 30).unwrap().kind, 179, "the source stays moss");
        // The stream prefix: the dye head, then the conversions' caller-rng
        // frame rolls and the spray pair (c28225 — the conversion frames draw
        // the caller's genRand, so the stream advanced past the old prefix).
        let _dye = mirror.next_max(2500);
        let spray = mirror.next_max(6);
        if spray == 0 {
            let _dir = mirror.next_max(4);
        }
        assert_ne!(rng, mirror, "the conversion frames draw from the caller rng");
    }

    /// C2-14 (`WorldGen.cs:76055-76060`): the plain `type = grass` write is
    /// followed by `SquareTileFrame(i, j)` and `UseBlockColors(color)` — the
    /// converted cell inherits the spread source's paint + Glow/Echo coatings
    /// and re-derives its frames.
    #[test]
    fn c2_14_spread_grass_copies_the_source_colour_and_reframes() {
        let mut w = World::new("c2_14".into(), 200, 200);
        w.world_surface = 150.0;
        // A solid support below so the grass frame survives the reframe.
        let below = w.index(100, 101);
        w.tiles[below] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        // The dirt target with a stale frame.
        let i = w.index(100, 100);
        w.tiles[i] = Tile {
            kind: 0,
            frame_x: 234,
            frame_y: 234,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let color = BlockColor {
            paint: 7,
            glow: true,
            echo: true,
        };
        let mut rng = UnifiedRandom::new(5);
        spread_grass_colored(&mut w, 100, 100, 0, 2, color, &mut rng, None);
        let t = *w.tile(100, 100).unwrap();
        assert_eq!(t.kind, 2, "the dirt converted");
        assert_eq!(t.paint(), 7, "UseBlockColors copied the source paint");
        assert!(t.fullbright_block(), "the Glow coating copied");
        assert!(w.invisible_block(100, 100), "the Echo coating copied");
        assert!(
            t.frame_x != 234 || t.frame_y != 234,
            "SquareTileFrame re-derived the stale frame"
        );

        // The LEGACY/worldgen entry (`spread_grass`, the default all-zero
        // colour cache) still re-frames: the C# `SquareTileFrame(i, j)`
        // (`:76056`) is unconditional, only `UseBlockColors` (`:76058-76061`)
        // carries a gate, so the port must not gate the re-frame on `color`.
        let mut w = World::new("c2_14_legacy".into(), 200, 200);
        w.world_surface = 150.0;
        let below = w.index(100, 101);
        w.tiles[below] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let i = w.index(100, 100);
        w.tiles[i] = Tile {
            kind: 0,
            frame_x: 234,
            frame_y: 234,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        spread_grass(&mut w, 100, 100, 0, 2);
        let t = *w.tile(100, 100).unwrap();
        assert_eq!(t.kind, 2, "the legacy entry converted");
        assert!(
            t.frame_x != 234 || t.frame_y != 234,
            "the plain spread_grass write re-frames the cell (`:76056`)"
        );
    }

    /// a03-G1-3 (`WorldGen.cs:76073-76078`): the recursive `SpreadGrass` call
    /// passes the default `TileColorCache`, so a cell the recursion converts
    /// runs `UseBlockColors` (clearing whatever paint/Glow/Echo it carried) and
    /// the unconditional `SquareTileFrame` — the same all-zero cache the
    /// legacy entry now passes (`:75978`).
    #[test]
    fn a03_g1_3_the_recursive_spread_clears_the_child_colours() {
        let mut w = World::new("g13".into(), 200, 200);
        w.world_surface = 150.0;
        // Solid support below so both frames survive the re-frame.
        for x in [100, 101] {
            let below = w.index(x, 101);
            w.tiles[below] = Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let src = w.index(100, 100);
        w.tiles[src] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
        let child = w.index(101, 100);
        w.tiles[child] = Tile {
            kind: 0,
            frame_x: 234,
            frame_y: 234,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        w.tiles[child].set_paint(9);
        spread_grass(&mut w, 100, 100, 0, 2);
        assert_eq!(w.tile(100, 100).unwrap().kind, 2, "the source converted");
        let t = *w.tile(101, 100).unwrap();
        assert_eq!(t.kind, 2, "the recursive pass converted the child");
        assert_eq!(t.paint(), 0, "the default TileColorCache clears the child paint");
        assert!(
            t.frame_x != 234 || t.frame_y != 234,
            "the child re-frames through the recursion too"
        );
    }

    /// C2-13 (`WorldGen.cs:60300-60318`): `PlaceTile(184)` gates on a solid
    /// moss/moss-brick neighbour and rolls `frameY = Next(3)*18`.
    #[test]
    fn c2_13_place_moss_184_needs_support_and_rolls_the_row() {
        let mut w = World::new("c2_13".into(), 64, 64);
        let mut rng = UnifiedRandom::new(1);
        assert!(
            !place_moss_184(&mut w, 20, 20, &mut rng, None),
            "no support refuses the placement"
        );
        assert!(!w.tile(20, 20).unwrap().active(), "the cell stays empty");

        let moss_kind = (0u16..crate::tiledata::TILE_COUNT as u16)
            .find(|&k| {
                crate::tiledata::TILE_MOSS.has(k) && crate::tiledata::TILE_SOLID.has(k)
            })
            .expect("a solid moss kind exists");
        // Support BELOW the moss cell: TileFrame case 184 maps a below-support
        // to the `frameY = Next(3)*18` row (0/18/36, `WorldGen.cs:86660-86724`);
        // a right-support would take the 162/180/198 row instead.
        let ni = w.index(20, 21);
        w.tiles[ni] = Tile {
            kind: moss_kind,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let mut rng = UnifiedRandom::new(1);
        assert!(place_moss_184(&mut w, 20, 20, &mut rng, None), "the supported cell placed");
        let t = *w.tile(20, 20).unwrap();
        assert_eq!(t.kind, 184);
        assert!(t.active());
        assert!(
            matches!(t.frame_y, 0 | 18 | 36),
            "frameY = Next(3)*18, got {}",
            t.frame_y
        );
    }

    /// C2-16 (`WorldGen.cs:75994`): `SpreadGrass`'s surface rule is closed by
    /// `&& !WorldGen.growGrassUnderground`, so the not-the-bees/remix loops can
    /// convert dirt below `worldSurface`.
    #[test]
    fn c2_16_grow_grass_underground_opens_the_surface_rule() {
        let mut w = World::new("c2_16".into(), 64, 64);
        w.world_surface = 30.0;
        let below = w.index(20, 41);
        w.tiles[below] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let i = w.index(20, 40); // below the surface
        w.tiles[i] = Tile {
            kind: 0,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        spread_grass(&mut w, 20, 40, 0, 2);
        assert_eq!(w.tile(20, 40).unwrap().kind, 0, "refused below the surface");
        w.grow_grass_underground = true;
        spread_grass(&mut w, 20, 40, 0, 2);
        assert_eq!(w.tile(20, 40).unwrap().kind, 2, "the raised flag opens the rule");
    }

    /// c3050 (`WorldGen.cs:75213-75240`): the 3×3 soil scan runs its OWN
    /// `SquareTileFrame(k, l)` after the nested `SpreadGrass` when the cell
    /// took the target grass — on top of the `:76056` frame inside
    /// `SpreadGrass`. Both are the full caller-`genRand` `SquareTileFrame`
    /// (c28224/c28225): each rolls its centre variant reset
    /// `genRand.Next(0, 3)` from the caller's `rng`; `world.frame_rng` is
    /// untouched.
    #[test]
    fn c3050_soil_scan_reframes_the_converted_cell_after_spread_grass() {
        let mut w = World::new("c3050".into(), 200, 200);
        w.world_surface = 150.0;
        let src = w.index(100, 100);
        w.tiles[src] = Tile { kind: 23, flags: FLAG_ACTIVE, ..Default::default() };
        let dst = w.index(101, 100);
        w.tiles[dst] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
        // Block the plant-above roll cell (i, min_j) so the only caller-rng
        // draws are the converted cell's two SquareTileFrame centre resets.
        let above = w.index(100, 99);
        w.tiles[above] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        let mut rng = UnifiedRandom::new(7);
        let frame_before = w.frame_rng.clone();
        let mut mirror = rng.clone();
        let _inner = mirror.next_range(0, 3); // SpreadGrass `:76056`
        let outer = mirror.next_range(0, 3); // caller `:75226`
        update_world_grass_growth(
            &mut w,
            100,
            100,
            99,
            102,
            99,
            102,
            true,
            &mut rng,
            &crate::growth::GrowthFxCtx::default(),
            &mut Vec::new(),
            None,
        );
        assert_eq!(w.tile(101, 100).unwrap().kind, 23, "the soil-scan neighbour converted");
        assert_eq!(
            w.frame_number(dst),
            outer as u8,
            "the caller-side SquareTileFrame re-rolled the converted cell's frame"
        );
        assert_eq!(
            rng, mirror,
            "exactly two centre rolls on the caller's genRand stream"
        );
        assert_eq!(
            w.frame_rng, frame_before,
            "the growth frames stay off world.frame_rng"
        );
    }

    /// c3051 (`WorldGen.cs:75978`, `:76058-76061`): the legacy `spread_grass`
    /// entry's `color` parameter defaults to `default(TileColorCache)` — an
    /// all-zero cache — and `UseBlockColors` runs unconditionally, so the top
    /// cell's paint/Glow/Echo are cleared, not preserved.
    #[test]
    fn c3051_spread_grass_default_cache_clears_the_top_cell_colours() {
        let mut w = World::new("c3051".into(), 200, 200);
        w.world_surface = 150.0;
        let below = w.index(100, 101);
        w.tiles[below] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        let i = w.index(100, 100);
        w.tiles[i] = Tile {
            kind: 0,
            flags: FLAG_ACTIVE | FLAG_FULLBRIGHT,
            ..Default::default()
        };
        w.tiles[i].set_paint(9);
        w.set_invisible_block(100, 100, true);
        spread_grass(&mut w, 100, 100, 0, 2);
        let t = *w.tile(100, 100).unwrap();
        assert_eq!(t.kind, 2, "the dirt converted");
        assert_eq!(t.paint(), 0, "the default TileColorCache clears the paint");
        assert!(!t.fullbright_block(), "the default cache clears the Glow coating");
        assert!(!w.invisible_block(100, 100), "the default cache clears the Echo coating");
    }

    /// c3052 (`WorldGen.cs:73192-73196` / `:74533-74537`): the moss arm's
    /// post-conversion `SquareTileFrame(num17, num18)` (`:81694-81705`) frames
    /// tiles only — it never calls `Framing.WallFrame`, so the converted
    /// cell's wall paint/coating survive (the earlier `reframe_area` ran the
    /// wall head over the 3×3 and cleared them).
    #[test]
    fn c3052_moss_arm_reframe_is_tiles_only_and_keeps_the_wall_coatings() {
        let mut w = World::new("c3052".into(), 64, 64);
        w.world_surface = 30.0;
        // `SpreadGrass`'s `!InWorld(i, j, 10)` border margin (`:75982`): keep
        // the whole 3x3 box at x >= 10 so the left neighbour is in-world.
        let midx = w.index(11, 20);
        w.tiles[midx] = Tile { kind: 179, flags: FLAG_ACTIVE, ..Default::default() };
        for &(x, y) in &[(10, 20), (11, 19), (12, 20), (11, 21)] {
            let idx = w.index(x, y);
            w.tiles[idx] = Tile {
                kind: 1,
                frame_x: 1,
                frame_y: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
            w.set_wall_paint(x, y, 5);
            w.set_invisible_wall(x, y, true);
        }
        let mut rng = UnifiedRandom::new(7);
        grow_moss_arm_underground(&mut w, 11, 20, 10, 12, 19, 21, &mut rng, None);
        let t = *w.tile(10, 20).unwrap();
        assert_eq!(t.kind, 179, "the moss guard converted the dirt neighbour");
        assert!(
            t.frame_x != 1 || t.frame_y != 1,
            "the post-conversion SquareTileFrame re-derived the tile frame"
        );
        assert_eq!(w.wall_paint(10, 20), 5, "SquareTileFrame leaves the wall paint");
        assert!(w.invisible_wall(10, 20), "SquareTileFrame leaves the wall coating");
    }

    /// c3053 (`WorldGen.cs:56883-56896`, `:56894`): `SpreadGrassWalls`'s
    /// `Convert(..., tiles: false)` reaches `Convert_ActuallyConvertWall`'s
    /// `SquareWallFrame(x, y)` — `resetFrame` defaults true (`:81707-81718`,
    /// `Framing.cs:388-395`), so the centre wall variant re-rolls from the
    /// caller's `genRand` stream (`rng`, c28234), while the tiles are never framed.
    #[test]
    fn c3053_grass_wall_arm_reframes_with_square_wall_frame_reset() {
        let mut w = world();
        for dx in 0..10 {
            for dy in 200..205 {
                put(&mut w, 100 + dx, dy, 1, 1);
                let idx = w.index(100 + dx, dy);
                w.tiles[idx].frame_y = 1;
                set_wall(&mut w, 100 + dx, dy, 63);
            }
        }
        let src = w.index(102, 203);
        put(&mut w, 102, 203, 23, 1);
        w.tiles[src].frame_y = 1;
        set_wall(&mut w, 102, 203, 69);
        let mut converted: Option<(i32, i32)> = None;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = rng.clone();
            let before = w.frame_rng.clone();
            spread_grass_walls(&mut w, 3, 102, 203, &mut rng, None);
            // The C# `SpreadGrassWalls` neighbour roll (`Next(-2, 3)` twice) then
            // the `SquareWallFrame` centre reset, all on `WorldGen.genRand`.
            let _ = mirror.next_range(-2, 3);
            let _ = mirror.next_range(-2, 3);
            let variant = mirror.next_range(0, 3) as u8;
            for x in 100..105 {
                for y in 201..205 {
                    if (x, y) != (102, 203) && w.tile(x, y).is_some_and(|t| t.wall == 69) {
                        assert_eq!(
                            rng, mirror,
                            "SquareWallFrame(resetFrame: true) rolls once at the centre on the caller's genRand"
                        );
                        assert_eq!(
                            w.frame_rng, before,
                            "the growth wall frames stay off world.frame_rng"
                        );
                        let idx = w.index(x, y);
                        assert_eq!(
                            w.wall_frame_number(idx),
                            variant,
                            "the centre wall variant re-rolled"
                        );
                        let t = *w.tile(x, y).unwrap();
                        assert_eq!(
                            (t.frame_x, t.frame_y),
                            (1, 1),
                            "SquareWallFrame never frames the tiles"
                        );
                        converted = Some((x, y));
                    }
                }
            }
            if converted.is_some() {
                break;
            }
        }
        assert!(converted.is_some(), "the corruption arm converts a natural wall");
    }

    /// c3053 (`WorldGen.cs:56894`): the desert twin `SpreadDesertWalls` also
    /// reaches `SquareWallFrame(x, y)` with the default `resetFrame: true`
    /// through `Convert(..., tiles: false)` — one wall-variant roll on the
    /// caller's `rng` (`WorldGen.genRand`, c28234), no tile frame.
    #[test]
    fn c3053_desert_wall_arm_reframes_with_square_wall_frame_reset() {
        let mut w = world();
        for dx in 0..6 {
            for dy in 201..=205 {
                let x = 100 + dx;
                put(&mut w, x, dy, 1, 1);
                let idx = w.index(x, dy);
                w.tiles[idx].frame_y = 1;
                set_wall(&mut w, x, dy, 187); // sandstone wall
            }
        }
        // Corruption source: active corrupt grass 23 over a sandstone wall
        // (entry via the wall, flavour via the tile).
        let src = w.index(102, 203);
        put(&mut w, 102, 203, 23, 1);
        w.tiles[src].frame_y = 1;
        set_wall(&mut w, 102, 203, 187);
        let mut converted: Option<(i32, i32)> = None;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = rng.clone();
            let before = w.frame_rng.clone();
            spread_desert_walls(&mut w, 3, 102, 203, &mut rng, None);
            // The C# `SpreadDesertWalls` neighbour roll (`Next(-2, 3)` twice)
            // then the `SquareWallFrame` centre reset, all on `WorldGen.genRand`.
            let _ = mirror.next_range(-2, 3);
            let _ = mirror.next_range(-2, 3);
            let variant = mirror.next_range(0, 3) as u8;
            for x in 100..106 {
                for y in 201..=205 {
                    if w.tile(x, y).is_some_and(|t| t.wall == 220) {
                        assert_eq!(
                            rng, mirror,
                            "SquareWallFrame(resetFrame: true) rolls once at the centre on the caller's genRand"
                        );
                        assert_eq!(
                            w.frame_rng, before,
                            "the growth wall frames stay off world.frame_rng"
                        );
                        let idx = w.index(x, y);
                        assert_eq!(
                            w.wall_frame_number(idx),
                            variant,
                            "the centre wall variant re-rolled"
                        );
                        let t = *w.tile(x, y).unwrap();
                        assert_eq!(
                            (t.frame_x, t.frame_y),
                            (1, 1),
                            "SquareWallFrame never frames the tiles"
                        );
                        converted = Some((x, y));
                    }
                }
            }
            if converted.is_some() {
                break;
            }
        }
        assert!(converted.is_some(), "the desert corruption arm converts the sandstone wall");
    }

    /// A06-0089 (`WorldGen.cs:76038,76058-76061`, `SpecialSeedFeatures.cs:93`,
    /// `Main.cs:2873-2883`): on an `onlyShimmerOceanWorlds` world (drunk +
    /// tenth-anniversary, not remix/zenith/not-the-bees) `SpreadGrass` skips
    /// `UseBlockColors` for the six `num6` grasses, so the converted cell keeps
    /// its existing paint/coatings; every other world and grass still copies
    /// the spread source's colour.
    #[test]
    fn a06_0089_spread_grass_use_block_colors_gate_on_shimmer_ocean_worlds() {
        use crate::seeds::SeedFlags as F;
        let rainbow = F::from(F::DRUNK | F::TENTH_ANNIVERSARY);
        let classic = F::from(F::TENTH_ANNIVERSARY);
        let run = |seeds: F, grass: u16| -> (u8, bool, bool) {
            let mut w = World::new("t".into(), 40, 40);
            w.world_surface = 35.0;
            w.seeds = seeds;
            let i = w.index(10, 20);
            w.tiles[i] = Tile { kind: 0, flags: FLAG_ACTIVE, ..Default::default() };
            let color = BlockColor { paint: 13, glow: true, echo: true };
            let mut rng = UnifiedRandom::new(5);
            spread_grass_colored(&mut w, 10, 20, 0, grass, color, &mut rng, None);
            let (paint, glow) = {
                let t = w.tile(10, 20).unwrap();
                assert_eq!(t.kind, grass, "converted to {grass}");
                (t.paint(), t.fullbright_block())
            };
            (paint, glow, w.invisible_block(10, 20))
        };
        for grass in [23u16, 661, 199, 662, 109, 492] {
            assert_eq!(
                run(rainbow, grass),
                (0, false, false),
                "shimmer-ocean grass {grass} skips UseBlockColors"
            );
            assert_eq!(
                run(classic, grass),
                (13, true, true),
                "classic grass {grass} inherits the source colour"
            );
        }
        assert_eq!(run(rainbow, 2), (13, true, true), "grass 2 is not in num6");
        for bad in [
            F::from(F::DRUNK | F::TENTH_ANNIVERSARY | F::REMIX),
            F::from(F::DRUNK | F::TENTH_ANNIVERSARY | F::ZENITH),
            F::from(F::DRUNK | F::TENTH_ANNIVERSARY | F::NOT_THE_BEES),
            F::from(F::DRUNK),
        ] {
            let mut w = World::new("p".into(), 40, 40);
            w.seeds = bad;
            assert!(!rainbow_sand_walls(&w), "flag set {bad:?} is not onlyShimmerOceanWorlds");
        }
        let mut w = World::new("p".into(), 40, 40);
        w.seeds = rainbow;
        assert!(rainbow_sand_walls(&w), "drunk + anniversary is onlyShimmerOceanWorlds");
    }

    /// A05-0099 (`WorldGen.cs:76062`, `75241-75244`, `75199-75206`,
    /// `73200-73203`/`74541-74544`, `73229-73232`/`74570-74573`,
    /// `56894-56895`): every runtime growth write relays its host tile square
    /// through the caller's [`crate::growth::GrowthSink`].
    #[test]
    fn a05_0099_growth_writes_relay_send_tile_square() {
        struct SquareRecorder(Vec<(i32, i32, i32, i32)>);
        impl crate::growth::GrowthSink for SquareRecorder {
            fn kill(
                &mut self,
                _world: &mut World,
                _rng: &mut UnifiedRandom,
                _kill: crate::edit::TileKill,
            ) {
            }
            fn town_spawn(
                &mut self,
                _world: &mut World,
                _rng: &mut UnifiedRandom,
                _x: i32,
                _y: i32,
            ) -> bool {
                false
            }
            fn tile_square(
                &mut self,
                _world: &mut World,
                _rng: &mut UnifiedRandom,
                x: i32,
                y: i32,
                w: i32,
                h: i32,
            ) {
                self.0.push((x, y, w, h));
            }
        }

        // SpreadGrass: one centred 3x3 square at (i - 1, j - 1).
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        put(&mut w, 10, 20, 0, 0);
        let color = BlockColor { paint: 13, glow: true, echo: true };
        let mut rng = UnifiedRandom::new(5);
        let mut rec = SquareRecorder(Vec::new());
        spread_grass_colored(
            &mut w,
            10,
            20,
            0,
            23,
            color,
            &mut rng,
            Some(&mut rec as &mut dyn crate::growth::GrowthSink),
        );
        assert_eq!(w.tile(10, 20).map(|t| t.kind), Some(23));
        assert_eq!(rec.0, vec![(9, 19, 3, 3)], "SpreadGrass relay");

        // Soil scan (`:75241-75244`): the inner SpreadGrass relays its own
        // 3x3 and, with `flag3`, the scan relays the growth cell's 3x3.
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        put(&mut w, 10, 20, 23, 0);
        put(&mut w, 10, 19, 1, 0); // above active: no plant roll
        put(&mut w, 11, 20, 0, 0); // dirt neighbour converted by the scan
        let mut rng = UnifiedRandom::new(7);
        let mut rec = SquareRecorder(Vec::new());
        update_world_grass_growth(
            &mut w,
            10,
            20,
            9,
            12,
            19,
            22,
            true,
            &mut rng,
            &crate::growth::GrowthFxCtx::default(),
            &mut Vec::new(),
            Some(&mut rec as &mut dyn crate::growth::GrowthSink),
        );
        assert_eq!(w.tile(11, 20).map(|t| t.kind), Some(23), "dirt converted");
        assert_eq!(
            rec.0,
            vec![(10, 19, 3, 3), (9, 19, 3, 3)],
            "inner SpreadGrass relay then the soil-scan flag3 relay"
        );

        // Moss arm: the inner SpreadGrass relay, the converted-box 3x3 and
        // (when the Next(6) spray lands) the 1x1 placed moss cell.
        let mut w = World::new("t".into(), 40, 40);
        w.world_surface = 35.0;
        put(&mut w, 10, 20, 182, 0);
        put(&mut w, 11, 20, 1, 0);
        let mut rng = UnifiedRandom::new(7);
        let mut rec = SquareRecorder(Vec::new());
        grow_moss_arm_underground(
            &mut w,
            10,
            20,
            9,
            12,
            19,
            22,
            &mut rng,
            Some(&mut rec as &mut dyn crate::growth::GrowthSink),
        );
        assert_eq!(w.tile(11, 20).map(|t| t.kind), Some(182));
        assert_eq!(
            rec.0.iter().take(2).copied().collect::<Vec<_>>(),
            vec![(10, 19, 3, 3), (9, 19, 3, 3)],
            "moss relays"
        );
        for &(_, _, sw, sh) in &rec.0[2..] {
            assert_eq!((sw, sh), (1, 1), "only the sprayed moss 184 cell is a 1x1 relay");
        }

        // Wall arms: Convert_ActuallyConvertWall's SendTileSquare(-1, x, y).
        let mut hit = None;
        for seed in 1..64u64 {
            let mut w = world();
            for dx in 0..10 {
                for dy in 200..205 {
                    put(&mut w, 100 + dx, dy, 1, 0);
                    set_wall(&mut w, 100 + dx, dy, 63);
                }
            }
            put(&mut w, 102, 203, 23, 0);
            set_wall(&mut w, 102, 203, 69);
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut rec = SquareRecorder(Vec::new());
            spread_grass_walls(
                &mut w,
                3,
                102,
                203,
                &mut rng,
                Some(&mut rec as &mut dyn crate::growth::GrowthSink),
            );
            let converted = (100..105)
                .flat_map(|x| (201..205).map(move |y| (x, y)))
                .find(|&(x, y)| (x, y) != (102, 203) && w.tile(x, y).is_some_and(|t| t.wall == 69));
            if let Some((x, y)) = converted {
                assert_eq!(rec.0, vec![(x, y, 1, 1)], "wall arm relay");
                hit = Some((x, y));
                break;
            }
            assert!(rec.0.is_empty(), "no conversion, no relay");
        }
        assert!(hit.is_some(), "some seed converts a natural wall");
    }
}
