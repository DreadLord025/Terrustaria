//! The biome spread — `WorldGen.hardUpdateWorld`'s infection arms
//! (`WorldGen.cs:70360-70715`, loops `:70466-70714`) and `Convert`
//! (`:55621-56840`).
//!
//! Source map (line numbers into `decompiled/Terraria/`):
//! - `TileID.Sets.SpreadsCorruption` = {23, 661, 25, 112, 398, 400, 163, 32,
//!   636, 24} (`ID/TileID.cs:335`), `SpreadsCrimson` = {199, 662, 203, 234,
//!   399, 401, 200, 352, 205, 201} (`:353`)
//! - `Convert`'s tile map (`:55696-55726`/`:55857-55888`): the
//!   Conversion.Stone set → the
//!   crimstone 203 / the ebonstone 25, the jungle grass → 662/661, the grass
//!   → 199/23, the ice → 200/163, the sand → 234/112, the hardened sand →
//!   399/398, the sandstone → 401/400; the walls: the stone → 192/3, the
//!   dirt → 193/69 (the natural-wall slice of `WallID.Sets.Conversion`,
//!   `:55655-55689`/`:55816-55849`)
//! - the spread loop (`:70466-70714`): the ±3 random target, the
//!   chlorophyte defence (`nearbyChlorophyte` `:70277-70318` →
//!   `ChlorophyteDefense` `:70216-70222`), the sunflower (27) suppression
//!   (`CountNearBlocksTypes(i, j, 2, 1, 27)`), the conversions with the
//!   `Next(2) == 0` re-roll chain
//! - the chlorophyte arms (`:70421-70460`): the 211/346 sources grow into
//!   the mud/the jungle grass via `CanChlorophyteGrow` (`:70224-70275` —
//!   the density gates 40 in the radius-35 box / 130 in the radius-85 box,
//!   halved above the rock layer) and the ±6 random re-scan (`Convert(...,
//!   9)`)
//!
//! Deviations (ANALYSIS "Biome spread (M5-SPREAD-2)"): the wall conversion
//! covers the natural-wall slice (1/2 → 3/69 or 192/193) — the C#'s full
//! `WallID.Sets.Conversion` tables span the brick walls too; the thorn
//! bushes (32/352) spread by the set membership but grow no bushes (the
//! plant placement = the follow-up); the post-PlantBoss rate halves
//! (`Next(2) != 0`) verbatim; the creative spread-stop rides the
//! `allowed_to_spread` input.

use crate::UnifiedRandom;
use crate::world::World;

/// `TileID.Sets.SpreadsCorruption` (`ID/TileID.cs:335`).
pub const SPREADS_CORRUPTION: [u16; 10] = [23, 661, 25, 112, 398, 400, 163, 32, 636, 24];
/// `TileID.Sets.SpreadsCrimson` (`ID/TileID.cs:353`).
pub const SPREADS_CRIMSON: [u16; 10] = [199, 662, 203, 234, 399, 401, 200, 352, 205, 201];

/// `Convert`'s tile map (`:55696-55726`/`:55857-55888`): the source kind → the converted
/// kind per the evil flavour. The else-if ladder is the source order of
/// `case 1` (`WorldGen.cs:55857-55888`) / `case 4` (`:55696-55726`): the
/// moss-or-stone set, jungle grass, grass, ice, sand, hardened sand,
/// sandstone, thorn. Returns `None` for the target (`type != newType`).
pub(crate) fn convert_tile(kind: u16, corruption: bool) -> Option<u16> {
    let (stone, jungle, grass, ice, sand, hardened, sandstone, thorn) = if corruption {
        (25, 661, 23, 163, 112, 398, 400, 32)
    } else {
        (203, 662, 199, 200, 234, 399, 401, 352)
    };
    if (crate::tiledata::SET_CONVERSION_MOSS.has(kind)
        || crate::tiledata::SET_CONVERSION_STONE.has(kind))
        && kind != stone
    {
        Some(stone)
    } else if CONV_JUNGLE_GRASS.contains(&kind) && kind != jungle {
        Some(jungle)
    } else if CONV_GRASS.contains(&kind) && kind != grass {
        Some(grass)
    } else if crate::tiledata::SET_ICE.has(kind) && kind != ice {
        Some(ice)
    } else if crate::tiledata::SET_CONVERSION_SAND.has(kind) && kind != sand {
        Some(sand)
    } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind) && kind != hardened {
        Some(hardened)
    } else if crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind) && kind != sandstone {
        Some(sandstone)
    } else if CONV_THORN.contains(&kind) && kind != thorn {
        Some(thorn)
    } else {
        None
    }
}

/// The natural-wall slice of `WallID.Sets.Conversion` (`:55655-55689`/`:55816-55849`): the
/// stone wall 1 → 192/3, the dirt wall 2 → 193/69.
/// M5-SPREAD-2c: the natural-wall slice is the C#'s full wall chains, so the
/// fn routes through `growth::convert_wall_by_case` (every conversion type's
/// `Convert_ActuallyConvertWall` ladder, `WorldGen.cs:56883-56897`). The bool
/// keeps the two evil types (1 corruption / 4 crimson) the evil callers use.
pub(crate) fn convert_wall(wall: u16, corruption: bool) -> Option<u16> {
    crate::growth::convert_wall_by_case(wall, if corruption { 1 } else { 4 }, 0, 0.0, None)
}

/// `CanChlorophyteGrow` (`:70224-70275`): the density gates — the
/// chlorophyte count in the radius-35 box ≤ 40 (the box ×1.5 and the count
/// /2 above the rock layer) and ≤ 130 in the radius-85 box.
/// The three conversion flavors the conversion tables key on — the C#'s
/// `WorldGen.Convert`'s conversion types (1 = corruption, 4 = crimson,
/// 2 = hallow).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversionFlavor {
    Corruption,
    Crimson,
    Hallow,
}

/// `SpecialSeedFeatures.RainbowSandAndBlackSandWalls` (`SpecialSeedFeatures.cs:93`)
/// = `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`): drunk + tenth
/// anniversary, not remix/zenith/notTheBees (A06-0042).
fn rainbow_sand_walls(world: &World) -> bool {
    use crate::seeds::SeedFlags as F;
    world.seeds.contains(F::DRUNK)
        && world.seeds.contains(F::TENTH_ANNIVERSARY)
        && !world.seeds.intersects(F::REMIX | F::ZENITH | F::NOT_THE_BEES)
}

/// `Convert_ActuallyConvertTile`/`Torch`'s paint reset (`WorldGen.cs:56856-56860`,
/// `:56873-56877`): conversionType 1/2/4 on an onlyShimmerOceanWorlds world
/// calls `paintTile(x, y, 0)` then `paintCoatTile(x, y, 0)` before the frame
/// (A06-0042).
fn reset_converted_tile_paint(
    world: &mut World,
    x: i32,
    y: i32,
    mut rng: Option<&mut UnifiedRandom>,
) {
    if !rainbow_sand_walls(world) {
        return;
    }
    crate::edit::paint_tile(world, x, y, 0);
    match rng.as_deref_mut() {
        Some(r) => {
            crate::edit::paint_coat_tile(world, x, y, 0, r);
        }
        None => {
            let mut r = UnifiedRandom::new(world.seed as i32);
            crate::edit::paint_coat_tile(world, x, y, 0, &mut r);
        }
    }
}

/// `Convert_ActuallyConvertWall`'s paint reset (`WorldGen.cs:56889-56893`):
/// `paintWall(x, y, 0)` then `paintCoatWall(x, y, 0)` (A06-0042).
fn reset_converted_wall_paint(world: &mut World, x: i32, y: i32) {
    if !rainbow_sand_walls(world) {
        return;
    }
    crate::edit::paint_wall(world, x, y, 0);
    crate::edit::paint_coat_wall(world, x, y, 0);
}

/// Convert's `SquareTileFrame` tail (`WorldGen.cs:56861`/`:56878`/`:56894`):
/// the full `TileFrame` 3x3 dispatch (TileFrameImportant `Check*` arms incl.
/// `PlantCheck`, the non-solid `CheckCactus`/`CheckVines`/`CheckOnTable1x1`
/// arms, CheckTorch, and the cosmetic variant roll when not generating) on the
/// caller's `genRand` stream instead of the cosmetic-only `reframe_tiles_area`
/// (A06-0043). `rng = None` keeps the `world.seed` stand-in the streamless
/// wrappers use.
fn square_tile_frame_convert(
    world: &mut World,
    x: i32,
    y: i32,
    rng: Option<&mut UnifiedRandom>,
) {
    match rng {
        Some(r) => {
            crate::growth::square_tile_frame_runtime(world, x, y, true, r, None);
        }
        None => {
            let mut r = UnifiedRandom::new(world.seed as i32);
            crate::growth::square_tile_frame_runtime(world, x, y, true, &mut r, None);
        }
    }
}

/// `WorldGen.Convert(i, j, conversionType, tiles: true, walls)`'s
/// single-cell arm (`:55639-56840`): the flavor's tile/wall maps over the
/// cell. The SpreadGrass arms call it with `walls: false`.
///
/// This entry point has no caller stream: it seeds a private stream from the
/// world seed for the `ConvertTreeAndGround`/`KillTile` draws. Callers that
/// already hold the phase's `genRand` stream call [`convert_cell_flavor_rng`]
/// instead (a03-P1-2). The live worldgen/growth callers (`worldgen/
/// finish_remix.rs`'s infection loops + remix band and `growth/grass.rs`'s
/// SpreadGrass dispatch) all pass their stream; the remaining wrapper site is
/// the app's water-death splash (`projectile_ai_thrown.rs`), whose kill pass
/// holds an erased `&mut dyn DropRng` (the cross-file half).
pub fn convert_cell_flavor(world: &mut World, x: i32, y: i32, flavor: ConversionFlavor, walls: bool) {
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    convert_cell_flavor_rng(world, x, y, flavor, walls, &mut rng);
}

/// The stream-threaded form of [`convert_cell_flavor`]: the tree cross-kill /
/// wall frame roll ride the caller's `genRand` (`:56871`/`:56894`), matching
/// the C#'s `Convert_ActuallyConvertTile`/`Wall` draw accounting. Exported so the `tr-app`
/// callers can pass their live stream (a03-P1-2).
pub fn convert_cell_flavor_rng(
    world: &mut World,
    x: i32,
    y: i32,
    flavor: ConversionFlavor,
    walls: bool,
    rng: &mut UnifiedRandom,
) {
    // `:55641` — the InWorld(1) gate. `tiles` is always true for this
    // wrapper, so the both-halves-off refusal cannot trigger.
    if !in_world(world, x, y, 1) {
        return;
    }
    let (kind, wall, frame_y) = match world.tile(x, y) {
        Some(t) => (t.kind, t.wall, t.frame_y),
        None => return,
    };
    let active = world.tile(x, y).is_some_and(|t| t.active());
    if !active && wall == 0 {
        return;
    }
    match flavor {
        ConversionFlavor::Corruption | ConversionFlavor::Crimson => {
            let corruption = flavor == ConversionFlavor::Corruption;
            // `:55655-55689`/`:55816-55849` — the wall chain, gated on
            // `walls`; `Convert_ActuallyConvertWall` (`:56883-56897`) re-frames
            // through `SquareWallFrame` (`:56894`) on the caller's stream.
            if walls {
                if let Some(new_wall) = convert_wall(wall, corruption) {
                    if wall != 0 && wall != new_wall {
                        if let Some(t) = world.tile_mut(x, y) {
                            t.wall = new_wall;
                        }
                        // `Convert_ActuallyConvertWall` (`:56889-56893`):
                        // type 1/4 paint + coating reset on the seed feature.
                        reset_converted_wall_paint(world, x, y);
                        crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, rng);
                    }
                }
            }
            // `:55692-55694`/`:55853-55855` — the torch arm is the FIRST tile
            // arm of both evil cases: a convertible style restyles to 19
            // (crimson) / 18 (corruption) through `Convert_ActuallyConvertTorch`
            // (`:56841-56864`).
            let conversion_type = if corruption { 1 } else { 4 };
            if active && kind == 4 && torch_convertible(frame_y as i32 / 22, conversion_type) {
                let cur = frame_y as i32 / 22;
                let new_style: i16 = if corruption { 18 } else { 19 };
                if cur != i32::from(new_style) {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.frame_y = new_style * 22;
                    }
                    // `Convert_ActuallyConvertTorch` (`:56856-56860`): type
                    // 1/4 paint + coating reset, then the full `SquareTileFrame`.
                    reset_converted_tile_paint(world, x, y, Some(rng));
                    square_tile_frame_convert(world, x, y, Some(rng));
                }
            } else if let Some(new_kind) = convert_tile(kind, corruption) {
                // `:55696-55726`/`:55857-55888` — the tile ladder through
                // `Convert_ActuallyConvertTile` (`:56866-56881`): the active +
                // different gate, the tree-above validity kill and the re-frame.
                actually_convert_tile_flavor_rng(world, x, y, kind, active, new_kind, rng);
            }
        }
        // `:55730-55814` — the real type-2 cell (not the GERunner map).
        ConversionFlavor::Hallow => {
            convert_hallow_cell_halves_rng(world, x, y, true, walls, rng);
        }
    }
}

/// `CanChlorophyteGrow` (`:70224-70275`): the density gates — the
/// chlorophyte count in the ±35 box ≤ 40 and in the ±85 box ≤ 130. The
/// remix world widens both (`+5`, `×15`, `−4`, `−8`, `:70230-70236`);
/// otherwise a cell ABOVE the rock layer halves BOTH caps and widens BOTH
/// boxes ×1.5 (`:70237-70243`). The scans are half-open `[i−r, i+r)` with
/// the `InWorld` guard.
pub fn can_chlorophyte_grow(world: &World, x: i32, y: i32) -> bool {
    let (mut cap_small, mut cap_big, mut r_small, mut r_big) = (40i32, 130i32, 35i32, 85i32);
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        cap_small += 5;
        cap_big *= 15;
        r_small -= 4;
        r_big -= 8;
    } else if (y as f64) < world.rock_layer {
        cap_small /= 2;
        cap_big /= 2;
        r_small = (r_small as f64 * 1.5) as i32;
        r_big = (r_big as f64 * 1.5) as i32;
    }
    let count = |r: i32| -> i32 {
        let mut n = 0;
        for k in (x - r)..(x + r) {
            for l in (y - r)..(y + r) {
                if in_world(world, k, l, 0)
                    && world
                        .tile(k, l)
                        .is_some_and(|t| t.active() && t.kind == 211)
                {
                    n += 1;
                }
            }
        }
        n
    };
    if count(r_small) > cap_small {
        return false;
    }
    count(r_big) <= cap_big
}

/// `nearbyChlorophyte` (`:70277-70318`): the defence radius — the ±5 box
/// counts the 211 chlorophyte AND the 346 chlorophyte jungle grass; ≥3
/// always defends, 1-2 roll `Next(-1, 4) < count` (the remix world
/// `Next(-1, 3)`). The 10-tile border margin returns false without drawing.
fn nearby_chlorophyte(world: &World, x: i32, y: i32, rng: &mut UnifiedRandom) -> bool {
    let num2 = 5;
    if x <= num2 + 5 || x >= world.width - num2 - 5 {
        return false;
    }
    if y <= num2 + 5 || y >= world.height - num2 - 5 {
        return false;
    }
    let mut num = 0.0f64;
    for k in (x - num2)..=(x + num2) {
        for l in (y - num2)..=(y + num2) {
            if world
                .tile(k, l)
                .is_some_and(|t| t.active() && matches!(t.kind, 211 | 346))
            {
                num += 1.0;
                if num >= 3.0 {
                    return true;
                }
            }
        }
    }
    if num > 0.0 {
        if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
            if (rng.next_range(-1, 3) as f64) < num {
                return true;
            }
        } else if (rng.next_range(-1, 4) as f64) < num {
            return true;
        }
    }
    false
}

/// `ChlorophyteDefense` (`:70216-70222`): the remix worlds run the type-10
/// purge conversion on the defended cell; the normal worlds do nothing.
fn chlorophyte_defense(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        convert_chlorophyte_cell_rng(world, x, y, 10, rng);
    }
}

/// `CountNearBlocksTypes(i, j, radius, cap, tiletypes)` (`:70320-70358`):
/// the clamped-box count of the active matching tiles; a positive cap
/// returns early once the count reaches it.
fn count_near_blocks_types(world: &World, i: i32, j: i32, radius: i32, cap: i32, kinds: &[u16]) -> i32 {
    if kinds.is_empty() {
        return 0;
    }
    let x0 = (i - radius).clamp(0, world.width - 1);
    let x1 = (i + radius).clamp(0, world.width - 1);
    let y0 = (j - radius).clamp(0, world.height - 1);
    let y1 = (j + radius).clamp(0, world.height - 1);
    let mut num = 0;
    for k in x0..=x1 {
        for l in y0..=y1 {
            let Some(t) = world.tile(k, l) else {
                continue;
            };
            if !t.active() {
                continue;
            }
            if kinds.contains(&t.kind) {
                num += 1;
                if cap <= 0 || num < cap {
                    continue;
                }
                return num;
            }
        }
    }
    num
}

/// `WorldGen.hardUpdateWorld` (`WorldGen.cs:70360-70715`), verbatim: the
/// `hardModeWorldUpdates` gate (`:70362` — the caller passes the flag the
/// `UpdateWorld` head derives, `:72269`), the actuated-cell skip, the
/// crystal-shard arm, the chlorophyte arms (the 60-grass seeding
/// `:70412-70420`, the 211/346 growth + the single type-9 purge pick
/// `:70421-70460`), then the three infection loops (corruption `:70466`,
/// crimson `:70555`, hallow `:70644`) with the C# `while (flag)`-exit
/// semantics: each loop sets its flag false at the top, so an out-of-world
/// pick or a sunflower-blocked pick hits `continue` with flag2 already false
/// and ENDS the loop — it does not re-draw `Main.rand`. A defended cell, an
/// unconvertible target or a failed `Next(2)` re-roll ends the loop too.
///
/// Deviations: the C#'s `Main.rand` purge-pick draws (`:70453-70454`) ride
/// the same stream as `genRand` under the SwapRandom (the port's single
/// per-phase stream, the `update_growth` convention). The shared
/// `convert_cell_flavor` routes the evil flavors through the full type-1/4
/// ladder and the hallow flavor through the real type-2 cell
/// (`convert_hallow_cell_halves`); the loops' gates and draws stay verbatim.
pub fn hard_update_world(
    world: &mut World,
    x: i32,
    y: i32,
    downed_plant_boss: bool,
    allowed_to_spread: bool,
    rng: &mut UnifiedRandom,
) {
    hard_update_world_gated(world, x, y, true, downed_plant_boss, allowed_to_spread, rng);
}

/// The gated form — `hard_mode_world_updates` mirrors
/// `WorldGen.hardModeWorldUpdates` (`:72269`: `hardMode || (remix &&
/// getGood && !anniversary)`); the `UpdateWorld` callers pass the derived
/// flag, the direct callers (the tests, the legacy seams) pass true.
pub fn hard_update_world_gated(
    world: &mut World,
    x: i32,
    y: i32,
    hard_mode_world_updates: bool,
    downed_plant_boss: bool,
    allowed_to_spread: bool,
    rng: &mut UnifiedRandom,
) {
    // `:70362`: the gate + the actuated-cell skip.
    if !hard_mode_world_updates {
        return;
    }
    let Some(t) = world.tile(x, y) else {
        return;
    };
    if t.inactive() {
        return;
    }
    let kind = t.kind;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    // `:70367-70409`: the crystal-shard arm runs FIRST. The full condition
    // (the shard-stone kind, the rock-layer/remix depth, the `Next(5)`
    // roll) short-circuits here exactly like the C#'s `if`; the placement
    // body (`:70369-70408`) lives in `grow_crystal_shards`.
    if kind > 0
        && crate::growth::CAN_GROW_CRYSTAL_SHARDS.contains(&kind)
        && ((y as f64) > world.rock_layer || remix)
        && rng.next_max(5) == 0
    {
        crate::growth::grow_crystal_shards(world, x, y, rng);
    }
    // `:70410-70460`: the chlorophyte arms below the surface/rock midpoint
    // (or anywhere in the remix world).
    if (y as f64) > (world.world_surface + world.rock_layer) / 2.0 || remix {
        // The 60-grass seeding arm (`:70412-70420`): the 1/300 roll, the
        // ±10 target, the mud cell with a free (or non-tree) top, gated by
        // `CanChlorophyteGrow` — `Convert(…, 8)` grows the chlorophyte 211.
        if kind == 60 && rng.next_max(300) == 0 {
            let nx = x + rng.next_range(-10, 11);
            let ny = y + rng.next_range(-10, 11);
            let top_ok = !world.tile(nx, ny - 1).is_some_and(|t| {
                t.active() && matches!(t.kind, 5 | 236 | 702 | 238)
            });
            if in_world(world, nx, ny, 2)
                && world.tile(nx, ny).is_some_and(|t| t.active() && t.kind == 59)
                && top_ok
                && can_chlorophyte_grow(world, nx, ny)
            {
                convert_chlorophyte_cell_rng(world, nx, ny, 8, rng);
            }
        }
        // The 211/346 source arms (`:70421-70460`).
        if matches!(kind, 211 | 346) {
            // `Next(3) != 0`: the 4-dir neighbour growth into the mud/the
            // jungle grass, gated by `CanChlorophyteGrow`.
            if rng.next_max(3) != 0 {
                let (dx, dy) = match rng.next_max(4) {
                    0 => (1, 0),
                    1 => (-1, 0),
                    2 => (0, 1),
                    _ => (0, -1),
                };
                let (nx, ny) = (x + dx, y + dy);
                if in_world(world, nx, ny, 2)
                    && world
                        .tile(nx, ny)
                        .is_some_and(|t| t.active() && matches!(t.kind, 59 | 60))
                    && can_chlorophyte_grow(world, nx, ny)
                {
                    convert_chlorophyte_cell_rng(world, nx, ny, 8, rng);
                }
            }
            // The ±6 purge pick (`:70450-70459`): the C#'s `while (flag)`
            // sets `flag = false` at the top and NEVER re-arms it (no
            // `continue`, no `flag = true` in the body) — it runs EXACTLY
            // ONE iteration: one `Main.rand.Next(-6, 7)` pair, then
            // `Convert(…, 9)` on the pick iff it is an in-world ACTIVE cell
            // (the grasses jungle-ify, the dirt mud-ifies, the evil
            // stones/sands purify, the thorns die).
            let nx = x + rng.next_range(-6, 7);
            let ny = y + rng.next_range(-6, 7);
            if in_world(world, nx, ny, 2)
                && world.tile(nx, ny).is_some_and(|t| t.active())
            {
                convert_chlorophyte_cell_rng(world, nx, ny, 9, rng);
            }
        }
    }
    // `:70462-70465`: the post-PlantBoss worlds halve the spread; the
    // creative spread-stop gate.
    if downed_plant_boss && rng.next_max(2) != 0 {
        return;
    }
    if !allowed_to_spread {
        return;
    }
    // The corruption loop (`:70466-70554`).
    if SPREADS_CORRUPTION.contains(&kind) {
        spread_loop(world, x, y, 1, rng);
    }
    // The crimson loop (`:70555-70643`).
    if SPREADS_CRIMSON.contains(&kind) {
        spread_loop(world, x, y, 4, rng);
    }
    // The hallow loop (`:70644-70714`) — no chlorophyte defence, the
    // sunflower check shares the InWorld gate. `TileID.Sets.SpreadsHallow`
    // (`ID/TileID.cs:343`) is the generated bitset.
    if crate::tiledata::SET_SPREADS_HALLOW.has(kind) {
        spread_loop_hallow(world, x, y, rng);
    }
}

/// The evil infection loop (`WorldGen.cs:70466-70643`, the corruption and
/// crimson bodies are identical bar the conversion type): the ±3 pick, the
/// `InWorld(…, 10)` gate, the chlorophyte defence (the remix purge), the
/// sunflower gate, then the per-kind ladder — each convertible kind rolls
/// `Next(2) == 0` to re-draw and converts with `walls: false`. An
/// out-of-world pick, a sunflower-blocked pick, a defended cell and an
/// unconvertible target all END the loop (the C#'s `flag2` stays false, so
/// its `continue` hits the false condition).
fn spread_loop(world: &mut World, x: i32, y: i32, conversion_type: u8, rng: &mut UnifiedRandom) {
    loop {
        let tx = x + rng.next_range(-3, 4);
        let ty = y + rng.next_range(-3, 4);
        if !in_world(world, tx, ty, 10) {
            // `:70472-70477`: `continue` lands on the `while (flag2)` test,
            // and `flag2` was set false at the top (`:70471`) — the loop
            // EXITS, it does not re-draw.
            break;
        }
        if nearby_chlorophyte(world, tx, ty, rng) {
            chlorophyte_defense(world, tx, ty, rng);
            // The defended cell ends this iteration WITHOUT a re-roll
            // (the C#'s else-arm never runs, `flag2` stays false).
            break;
        }
        if count_near_blocks_types(world, tx, ty, 2, 1, &[27]) > 0 {
            // `:70484-70487`: same `continue`-with-flag2-false exit.
            break;
        }
        let Some(t) = world.tile(tx, ty) else {
            break;
        };
        let kind = t.kind;
        // The ladder (`:70488-70551` / `:70577-70640`): the grass family,
        // the stone + moss, the sand, the sandstone, the hardened sand, the
        // jungle grass, the sandstone-69 arm, the ice.
        let convertible = matches!(kind, 2 | 477 | 1 | 53 | 396 | 397 | 60 | 69 | 161)
            || crate::tiledata::TILE_MOSS.has(kind);
        if !convertible {
            break;
        }
        let reroll = rng.next_max(2) == 0;
        convert_cell_flavor_rng(
            world,
            tx,
            ty,
            if conversion_type == 1 {
                ConversionFlavor::Corruption
            } else {
                ConversionFlavor::Crimson
            },
            false,
            rng,
        );
        if !reroll {
            break;
        }
    }
}

/// The hallow infection loop (`WorldGen.cs:70644-70714`): the same shape
/// minus the chlorophyte defence; the ladder is the grass 2, the golf
/// grass 477, the stone + moss, the sand 53, the sandstone 396, the
/// hardened sand 397, the ice 161 — each converts with type 2.
fn spread_loop_hallow(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    loop {
        let tx = x + rng.next_range(-3, 4);
        let ty = y + rng.next_range(-3, 4);
        if !in_world(world, tx, ty, 10)
            || count_near_blocks_types(world, tx, ty, 2, 1, &[27]) > 0
        {
            // `:70654-70656`: `while (flag4)` with `flag4 = false` at the top
            // — an out-of-world/sunflower pick EXITS, no re-draw.
            break;
        }
        let Some(t) = world.tile(tx, ty) else {
            break;
        };
        let kind = t.kind;
        let convertible =
            matches!(kind, 2 | 477 | 1 | 53 | 396 | 397 | 161) || crate::tiledata::TILE_MOSS.has(kind);
        if !convertible {
            break;
        }
        let reroll = rng.next_max(2) == 0;
        convert_cell_flavor_rng(world, tx, ty, ConversionFlavor::Hallow, false, rng);
        if !reroll {
            break;
        }
    }
}

// W4-d103 POST FINAL PF-3 keep-one (research/12c, 12318e505): d103's
// `convert_purge_cell` (the P8 tiles-only approximation) DROPPED at the
// merge — f25 C5's `convert_chlorophyte_cell` is the survivor (the same
// `WorldGen.cs:56219-56317` window, plus the `Convert_ActuallyConvertTile`
// active+diff gate `:56868`, the `try_kill_invalid_tree_above` cross-kill
// and the reframe split). The three consumers rewired: the
// `:70418`/`:70446` type-8 growth arms + the `:70457` type-9 purge pick +
// the `:70220` type-10 ChlorophyteDefense.
//
// Draw accounting (a03-P5-1, fixed): the C#'s `Convert_ActuallyConvertTile`
// ends in `SquareTileFrame(x, y)` and `Convert_ActuallyConvertWall` in
// `SquareWallFrame(x, y)` (`WorldGen.cs:56878`/`:56894`); both re-roll the
// centre variant on the ambient `WorldGen.genRand` (`Main.rand` — the
// `TileFrameCosmetic` `genRand.Next(0, 3)` at `:83215-83219`, and
// `Framing.WallFrame` at `Framing.cs:319`). The Convert arms now call
// `framing::reframe_tiles_area_rng` / `reframe_walls_area_with_rng` with the
// caller's stream, so the reframe rolls advance the same `genRand` stream
// as the rest of the cell.

/// The tile half of `DoHallowOnSurface`'s conversion map (`WorldGen.cs:1943`):
/// the hallowed grass 109, the pearlstone 117, the hallowed sand 116, the
/// hallowed ice 164, the hallowed sandstone 403, the hallowed hardened sand
/// 402 — and the purify arm (the corrupt/crimson jungle grass 661/662 → the
/// jungle grass 60).
///
/// Its only production caller is `micro_surface::hallow_on_the_surface`,
/// which feeds only types {2, 161, 53, 396, 397} (+ 1 under `noSurface`,
/// `WorldGen.cs:1958-1981`). The `23 | 199 => 109` and `661 | 662 => 60`
/// rows are therefore unreachable from that caller; they are kept for parity
/// with GERunner's good tile ladder (`WorldGen.cs:77287-77290`, `:77282-77285`).
pub(crate) fn convert_tile_hallow(kind: u16) -> Option<u16> {
    Some(match kind {
        2 => 109,
        1 | 25 | 203 => 117,
        53 | 123 | 112 | 234 => 116,
        161 | 163 | 200 => 164,
        396 => 403,
        397 => 402,
        // The two rows DoHallowOnSurface never reaches (kept for GERunner
        // parity — see the doc above).
        23 | 199 => 109,
        661 | 662 => 60,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// `WorldGen.Convert` — the spray/cleanse entry (S1-D-4 unarmed styles, the
// aiStyle-31 Clentaminator arm's `WorldGen.Convert(point.X, point.Y, 0, size)`
// call, `Projectile.cs:26834`). Only conversion type 0 (the pure spray 145's
// `num245 = 0` default arm, `:26793-26795`) is ported here — the other rowed
// spray kinds (146-149, 1015-1017) have no `proj_data` rows yet.

/// `TileID.Sets.Conversion.Grass` (`ID/TileID.cs:18`).
const CONV_GRASS: [u16; 6] = [2, 23, 199, 109, 477, 492];
/// `TileID.Sets.Conversion.JungleGrass` (`ID/TileID.cs:14`).
const CONV_JUNGLE_GRASS: [u16; 3] = [60, 661, 662];
/// `TileID.Sets.Conversion.MushroomGrass` (`ID/TileID.cs:16`).
const CONV_MUSHROOM_GRASS: [u16; 1] = [70];
/// `TileID.Sets.Conversion.Snow` (`ID/TileID.cs:24`).
const CONV_SNOW: [u16; 1] = [147];
/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.TileIsExposedToAir(x, y)` (`WorldGen.cs:55336-55354`, W4-f25
/// helper C1): the 3x3 box around the cell holds an inactive tile, a
/// non-solid tile or a platform — any of the three reads "exposed to air".
/// The `InWorld(2)` gate refuses the border band. WIRED through the C4
/// type-7 purify cell's sand-family dirt arm (`:56066`) and the closeout's
/// Convert 15/18/19 cells (`:56585`/`:56725`/`:56776`); the c32
/// biome-dungeon rooms (`BiomeDungeonRoom.cs:230/:246`) are the other C#
/// callers (their bodies are c32's lane — the room port, not the cells).
pub fn tile_is_exposed_to_air(world: &World, x: i32, y: i32) -> bool {
    // `:55338-55341`.
    if !in_world(world, x, y, 2) {
        return false;
    }
    // `:55342-55352`: `tile != null && (!tile.active() ||
    // !Main.tileSolid[tile.type] || TileID.Sets.Platforms[tile.type])`.
    for i in (x - 1)..=(x + 1) {
        for j in (y - 1)..=(y + 1) {
            if let Some(t) = world.tile(i, j) {
                if !t.active()
                    || !crate::tiledata::TILE_SOLID.has(t.kind)
                    || crate::tiledata::SET_PLATFORMS.has(t.kind)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// `WorldGen.BlockBelowMakesSandConvertIntoHardenedSand(i, j)`
/// (`WorldGen.cs:88158-88179`): the cell BELOW is inactive
/// or an in-range non-solid kind — sand converting over such a floor hardens (397)
/// instead of staying loose (53). The bottom row refuses (no cell below).
/// WIRED through the C4 type-5 desertify cell's sand arm (`:55940`) and the
/// closeout's Convert 16 sand arm (`:56618`); `BiomeDungeonRoom.cs:264/:280`
/// (c32's lane — the room bodies) are the other C# callers.
pub fn block_below_makes_sand_convert_into_hardened_sand(
    world: &World,
    i: i32,
    j: i32,
) -> bool {
    // `:88161-88164`: `j >= Main.maxTilesY - 1` → false.
    if j >= world.height - 1 {
        return false;
    }
    // `:88165-88169`: the null tile → false.
    let Some(tile) = world.tile(i, j + 1) else {
        return false;
    };
    // `:88170-88178`: `!tile.nactive()` → true; else the in-range non-solid
    // kind → true. The `tile.type >= 0 && tile.type < TileID.Count` guard is
    // explicit at `:88174`: an active out-of-range kind falls through to
    // `result = false` (u16 kinds are never negative).
    // `nactive()` is `active() && !inactive()` (`Tile.cs:240-246`): an
    // actuated (wire-inactive) solid counts as absent here.
    !(tile.active() && !tile.inactive())
        || (tile.kind < crate::tiledata::TILE_COUNT as u16
            && !crate::tiledata::TILE_SOLID.has(tile.kind))
}

/// `WorldGen.Convert(i, j, conversionType, size)` (`WorldGen.cs:55621-55637`):
/// the square walk with the Manhattan `< 6` gate. The port carries the type-0
/// (cleanse) cell only — the spray's conversion type.
/// `rng` is the ACTIVE `genRand` stream of the caller's context (W4-g83
/// contract §2): the Clentaminator spray runs under the `UpdateProjectiles`
/// swap (`Main.cs:17775`), so the thorn/tree kills' framing dispatch draws
/// its seaweed tip re-rolls on that stream.
pub fn convert_cleanse(
    world: &mut World,
    i: i32,
    j: i32,
    size: i32,
    rng: &mut UnifiedRandom,
) {
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_cleanse_cell(world, k, l, rng, true, true);
            }
        }
    }
}

/// `Convert`'s type-0 arm (`WorldGen.cs:56081-56218`): the wall chain, then
/// the torch/grass/stone/sand/ice tile ladder, the mushroom grass and the
/// thorn kill. `Convert_ActuallyConvertTile`/`Wall` (`:56866-56897`) write
/// only when the cell differs, and re-frame through `SquareTileFrame` /
/// `SquareWallFrame` — the port's [`crate::framing::reframe_tiles_area_rng`] /
/// [`crate::framing::reframe_walls_area_with_rng`] split (the C# pair; a03-P5-2).
///
/// `tiles`/`walls` are the C# `Convert`'s per-cell flags (`:55639`): the wall
/// chain runs only under `walls`, the tile ladder only under `tiles`
/// (`:56166`). `no_infection` (`DoNoInfection`, `:1905-1948`) calls this with
/// its own flag pair (see `micro_surface::no_infection`).
///
/// Deviations (ANALYSIS "The unarmed projectile styles (S1-D-4)"): the wall
/// 69/70/81 surface roll and the wall-80 depth rolls now draw the caller's
/// `genRand` stream (`:56089`, `:56138`; H2-1). The tree cross-conversion
/// (`ConvertTreeAndGround`, `:55456-55606`) is unported — an invalid tree above a
/// converted cell is killed, never re-typed.
pub(crate) fn convert_cleanse_cell(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    tiles: bool,
    walls: bool,
) {
    // `Convert` head (`WorldGen.cs:55641`): `!InWorld(i2, j2, 1)` and
    // `!tiles && !walls` are both no-ops. The sized caller already gates, but
    // `micro_surface::no_infection` walks the FULL map, so the outer 1-tile
    // ring must be refused here too (C# refuses it).
    if !in_world(world, x, y, 1) || (!tiles && !walls) {
        return;
    }
    let Some(t) = world.tile(x, y) else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    if !active && wall == 0 {
        return;
    }
    if walls {
        // The wall half (`:56081-56165`). The 69/70/81 surface roll and the
        // wall-80 band arm (`:56136-56146`) are the two type-0 rows that need
        // world state (`worldSurface` + `Next(3)` / `maxTilesY` + `rockLayer`);
        // the shared `convert_wall_by_case` carries the rest (including the
        // 61/185/204-207 no-op cases).
        let new_wall = if matches!(wall, 69 | 70 | 81) {
            // `:56084-56091` — the surface roll draws `genRand.Next(10)` ONLY
            // when `j2 < Main.worldSurface` (the C# `if` gate; below it is 64).
            Some(if (y as f64) < world.world_surface {
                if rng.next_range(0, 10) != 0 {
                    63u16
                } else {
                    65
                }
            } else {
                64
            })
        } else if wall == 80 {
            // `:56136-56146` — the two band edges, each drawing `Next(3)`. The
            // C# `||` short-circuits, so the second roll happens only when the
            // first condition is false.
            if (y as f64) < world.world_surface + 4.0 + rng.next_range(0, 3) as f64 {
                Some(15u16)
            } else {
                let mid = (world.height as f64 + world.rock_layer) / 2.0 - 3.0
                    + rng.next_range(0, 3) as f64;
                Some(if (y as f64) > mid { 15 } else { 64 })
            }
        } else {
            crate::growth::convert_wall_by_case(wall, 0, y, world.world_surface, None)
        };
        if let Some(new_wall) = new_wall {
            // `Convert_ActuallyConvertWall` (`:56883-56897`): non-zero, different.
            if wall != 0 && wall != new_wall {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = new_wall;
                }
                crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, rng);
            }
        }
    }
    // `:56166` — `if (!tiles) break;` after the wall chain.
    if !tiles {
        return;
    }
    // The tile half (`:56170-56217`) — the else-if ladder in source order.
    let torch_style = if active && kind == 4 {
        // `TileID.Sets.Conversion.Torch(tile, 0)` (`ID/TileID.cs:51-56`): the
        // corrupt/crimson/hallow rows 18-20 and the mushroom row 22.
        let num = world.tile(x, y).map_or(0, |t| t.frame_y as i32 / 22);
        if (18..=20).contains(&num) || num == 22 {
            // `Convert_ActuallyConvertTorch` (`:56841-56864`): the type-0
            // mushroom quirk — style 22 lands on 21, not 0.
            Some(if num == 22 { 21i16 } else { 0 })
        } else {
            None
        }
    } else {
        None
    };
    if let Some(style) = torch_style {
        let cur = world.tile(x, y).map_or(0, |t| t.frame_y as i32 / 22);
        if cur != style as i32 {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_y = style * 22;
            }
            square_tile_frame_convert(world, x, y, Some(rng));
        }
        return;
    }
    let new_kind: Option<u16> = if kind == 492 {
        Some(477)
    } else if CONV_JUNGLE_GRASS.contains(&kind) && kind != 60 {
        Some(60)
    } else if CONV_GRASS.contains(&kind) && kind != 2 && kind != 477 {
        Some(2)
    } else if crate::tiledata::SET_CONVERSION_STONE.has(kind) && kind != 1 {
        Some(1)
    } else if crate::tiledata::SET_CONVERSION_SAND.has(kind) && kind != 53 {
        Some(53)
    } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind) && kind != 397 {
        Some(397)
    } else if crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind) && kind != 396 {
        Some(396)
    } else if crate::tiledata::SET_ICE.has(kind) && kind != 161 {
        // `TileID.Sets.Conversion.Ice` = {161, 163, 164, 200} (`ID/TileID.cs:28`)
        // — the generated Ice set carries the same four convertible ids.
        Some(161)
    } else if CONV_MUSHROOM_GRASS.contains(&kind) {
        Some(60)
    } else {
        None
    };
    if let Some(new_kind) = new_kind {
        // `Convert_ActuallyConvertTile` (`:56866-56881`): active, different,
        // the tree-above validity check, then the write + re-frame.
        if active && kind != new_kind {
            try_kill_invalid_tree_above(world, x, y, new_kind, rng);
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = new_kind;
            }
            square_tile_frame_convert(world, x, y, Some(rng));
        }
    } else if kind == 32 || kind == 352 {
        // `:56210-56216` — the thorn bushes die (the netMode arm is MP-only).
        // W4-g83: the cascade rides the caller's ACTIVE genRand stream.
        let _ = crate::edit::kill_tile(world, x, y, false, rng);
    }
}

// ---------------------------------------------------------------------------
// `WorldGen.Convert` — the powder entry (W4-d1, the aiStyle-6 arm's
// `WorldGen.Convert(x, y, 11/1/4, 1)` calls, `Projectile.cs:24193-24201`).
// Conversion types 1 (corruption) / 4 (crimson) / 11 (purify) join the
// type-0 cleanse port above; the cell arms are the C#'s own else-if ladders.

/// `TileID.Sets.Conversion.Thorn` (`ID/TileID.cs:36`).
const CONV_THORN: [u16; 4] = [32, 352, 69, 655];

/// `TileID.Sets.Conversion.Torch(tile, conversionType)` (`ID/TileID.cs:42-79`)
/// for the powder types: type 11 accepts the corrupt/crimson/hallow styles
/// 18-20 only (`:57-62`); types 1/4 take the default arm's style set
/// (`:63-77`). The type-0 arm lives in [`convert_cleanse_cell`].
fn torch_convertible(style: i32, conversion_type: u8) -> bool {
    match conversion_type {
        11 => (18..=20).contains(&style),
        _ => matches!(style, 0 | 9 | 16 | 18 | 19 | 20 | 21 | 22),
    }
}

/// `WorldGen.Convert(i, j, conversionType, size)` (`WorldGen.cs:55621-55637`)
/// for the powder types 1/4/11: the square walk with the Manhattan `< 6`
/// gate, each cell through [`convert_powder_cell`]. The aiStyle-6 arm calls
/// it with size 1 (`Projectile.cs:24193-24201`); size 0 isolates one cell.
/// Only types 1/4/11 are ported here — type 0 rides [`convert_cleanse`],
/// the other spray types have no ported callers yet (a no-op, not a
/// mis-conversion).
///
/// This entry point has no caller stream: types 1/4 draw the `genRand`
/// stream in the tree cross-kill (`ConvertTreeAndGround`, `:55456-55606`,
/// draws `:55577`/`:55582`, and the default `KillTile` arm `:55403`), and
/// type 11's wall 69/70/81 surface roll (`:56337`) draws `Next(10)`; the
/// streamless form keeps the no-rng 64 / `world.seed` stand-in. Live callers
/// must pass the caller's `WorldGen.genRand` stream through
/// [`convert_sized_rng`].
pub fn convert_sized(world: &mut World, i: i32, j: i32, conversion_type: u8, size: i32) {
    convert_sized_rng(world, i, j, conversion_type, size, None);
}

/// [`convert_sized`] with the caller's `genRand` stream: the types 1/4 tree
/// cross-kill (`:56871`, `:55356-55454`, `:55456-55606`) and thorn `KillTile` (`:55403`)
/// draw the passed stream, and the type-11 wall 69/70/81 arm above
/// `worldSurface` then rolls `Next(10)` → 63 (≠ 0) / 65 (0) exactly as
/// `WorldGen.cs:56330-56340`; the stream advances.
pub fn convert_sized_rng(
    world: &mut World,
    i: i32,
    j: i32,
    conversion_type: u8,
    size: i32,
    mut rng: Option<&mut UnifiedRandom>,
) {
    if !matches!(conversion_type, 1 | 4 | 11) {
        return;
    }
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_powder_cell(world, k, l, conversion_type, true, true, rng.as_deref_mut());
            }
        }
    }
}

/// `Convert`'s type-1/4/11 cell arms (`WorldGen.cs:55654-55728` crimson,
/// `:55815-55889` corruption, `:56318-56436` purify): the wall chain, then
/// the torch / moss-stone / jungle-grass / grass / ice / sand / hardened-
/// sand / sandstone / thorn tile ladder in source order.
/// `Convert_ActuallyConvertTile`/`Wall`/`Torch` (`:56841-56897`) write only
/// when the cell differs and re-frame through `SquareTileFrame` /
/// `SquareWallFrame` — the port's [`crate::framing::reframe_tiles_area_rng`] /
/// [`crate::framing::reframe_walls_area_rng`] split (a03-P5-2).
///
/// Deviations (ANALYSIS "The powder/fertilizer cloud (W4-d1)"): the type-11
/// wall 69/70/81 surface roll draws `WorldGen.genRand.Next(10)` (`:56337`).
/// The caller's stream is threaded through [`convert_sized_rng`] (the
/// `convert_cleanse_cell` precedent); the streamless [`convert_sized`]
/// wrapper keeps the no-rng 64 / `world.seed` stand-in (types 1/4's tree
/// cross-kill draws too — live tr-app callers pass the stream via
/// [`convert_sized_rng`]). The `RainbowSandAndBlackSandWalls`
/// paint arms (`:56856-56860`/`:56873-56877`/`:56889-56893`) gate on
/// `Main.onlyShimmerOceanWorlds`, which the port does generate
/// (`worldgen/pipeline.rs:2904`): types 1/4 clear the converted cell's paint
/// and coating before the re-frame (A06-0042); type 11 is outside the C#
/// `num` gate (`:56870`).
///
/// `tiles`/`walls` are the C# `Convert`'s per-cell flags (`:55639`, a03-P3-3):
/// the wall half runs only under `walls` (`:55655`/`:55816`, and type 11's own
/// `:56319` guard) and the evil tile halves only under `tiles`
/// (`:55690`/`:55851`; type 11 has no `if (tiles)` guard, `:56318-56436`).
/// [`convert_sized_rng`] passes the C# default pair `true, true`.
fn convert_powder_cell(
    world: &mut World,
    x: i32,
    y: i32,
    conversion_type: u8,
    tiles: bool,
    walls: bool,
    mut rng: Option<&mut UnifiedRandom>,
) {
    let Some(t) = world.tile(x, y) else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    // `:55641-55651` — the InWorld gate rides `convert_sized`; the empty
    // cell (no tile, no wall) converts nothing.
    if !active && wall == 0 {
        return;
    }
    // The wall half. Types 1/4 ride the shared flat ladder
    // (`convert_wall_by_case`'s Grass/Stone/HardenedSand/Sandstone/NewWall
    // chain, `:55655-55689`/`:55816-55849`). Type 11's 61/185/204-207 no-op
    // cases (`:56390-56395`) are carried by the shared function too.
    // `if (walls)` (`:55655`/`:55816`, and type 11's `:56319`): a walls-off
    // cell skips the whole wall chain.
    let new_wall = match conversion_type {
        _ if !walls => None,
        11 => {
            // `:56333-56340` — the 69/70/81 surface roll draws the caller
            // stream (`Next(10)`), else the no-rng 64.
            crate::growth::convert_wall_by_case(
                wall,
                11,
                y,
                world.world_surface,
                rng.as_deref_mut(),
            )
        }
        1 | 4 => {
            crate::growth::convert_wall_by_case(wall, conversion_type, y, world.world_surface, None)
        }
        _ => None,
    };
    if let Some(new_wall) = new_wall {
        // `Convert_ActuallyConvertWall` (`WorldGen.cs:56883-56897`): non-zero,
        // different; `SquareWallFrame` (`:56894`) rolls the caller's stream.
        if wall != 0 && wall != new_wall {
            if let Some(t) = world.tile_mut(x, y) {
                t.wall = new_wall;
            }
            // `Convert_ActuallyConvertWall` (`:56889-56893`): types 1/4 only
            // (type 11 purify is not in the C# `num` gate).
            if matches!(conversion_type, 1 | 4) {
                reset_converted_wall_paint(world, x, y);
            }
            let _ = match rng.as_deref_mut() {
                Some(r) => crate::framing::reframe_walls_area_rng(world, x, y, 1, true, r),
                None => crate::framing::reframe_walls_area(world, x, y, 1, true),
            };
        }
    }
    // `if (tiles)` (`:55690`/`:55851`): the evil cells skip the tile half when
    // the flag is off; the type-11 purify cell has NO such guard
    // (`:56318-56436`), so it always runs the ladder.
    if !tiles && matches!(conversion_type, 1 | 4) {
        return;
    }
    // The tile half — the else-if ladder in source order. The torch arm
    // short-circuits the ladder even when the style already matches
    // (`Convert_ActuallyConvertTorch`'s `num != newStyle` gate, `:56852`).
    let torch_style = if active && kind == 4 {
        let num = world.tile(x, y).map_or(0, |t| t.frame_y as i32 / 22);
        if torch_convertible(num, conversion_type) {
            Some(match conversion_type {
                11 => 0i16, // `:56402`
                1 => 18,    // `:55855`
                _ => 19,    // `:55694`
            })
        } else {
            None
        }
    } else {
        None
    };
    if let Some(style) = torch_style {
        let cur = world.tile(x, y).map_or(0, |t| t.frame_y as i32 / 22);
        if cur != style as i32 {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_y = style * 22;
            }
            // `Convert_ActuallyConvertTorch` (`:56856-56860`): types 1/4 only.
            if matches!(conversion_type, 1 | 4) {
                reset_converted_tile_paint(world, x, y, rng.as_deref_mut());
            }
            square_tile_frame_convert(world, x, y, rng.as_deref_mut());
        }
        return;
    }
    let new_kind: Option<u16> = match conversion_type {
        // The purify ladder (`:56400-56435`): jungle grass → 60, golf grass
        // → 477, grass → 2, stone → 1, ice → 161, sand → 53, hardened sand
        // → 397, sandstone → 396. NO thorn/mushroom arm.
        11 => {
            if CONV_JUNGLE_GRASS.contains(&kind) && kind != 60 {
                Some(60)
            } else if crate::tiledata::SET_GOLF_GRASS.has(kind) && kind != 477 {
                Some(477)
            } else if CONV_GRASS.contains(&kind) && kind != 2 && kind != 477 {
                Some(2)
            } else if crate::tiledata::SET_CONVERSION_STONE.has(kind) && kind != 1 {
                Some(1)
            } else if crate::tiledata::SET_ICES.has(kind) && kind != 161 {
                // `TileID.Sets.Ices` = {161, 200, 163, 164} (`ID/TileID.cs:293`).
                Some(161)
            } else if crate::tiledata::SET_CONVERSION_SAND.has(kind) && kind != 53 {
                Some(53)
            } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind) && kind != 397 {
                Some(397)
            } else if crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind) && kind != 396 {
                Some(396)
            } else {
                None
            }
        }
        // The evil ladders (`:55690-55728` crimson / `:55851-55889`
        // corruption): the moss OR stone arm first, then jungle grass,
        // grass, ice, sand, hardened sand, sandstone, thorn.
        1 | 4 => {
            let corruption = conversion_type == 1;
            if (crate::tiledata::SET_CONVERSION_MOSS.has(kind)
                || crate::tiledata::SET_CONVERSION_STONE.has(kind))
                && kind != if corruption { 25 } else { 203 }
            {
                Some(if corruption { 25 } else { 203 })
            } else if CONV_JUNGLE_GRASS.contains(&kind) && kind != if corruption { 661 } else { 662 }
            {
                Some(if corruption { 661 } else { 662 })
            } else if CONV_GRASS.contains(&kind) && kind != if corruption { 23 } else { 199 } {
                Some(if corruption { 23 } else { 199 })
            } else if crate::tiledata::SET_ICE.has(kind) && kind != if corruption { 163 } else { 200 }
            {
                Some(if corruption { 163 } else { 200 })
            } else if crate::tiledata::SET_CONVERSION_SAND.has(kind)
                && kind != if corruption { 112 } else { 234 }
            {
                Some(if corruption { 112 } else { 234 })
            } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind)
                && kind != if corruption { 398 } else { 399 }
            {
                Some(if corruption { 398 } else { 399 })
            } else if crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind)
                && kind != if corruption { 400 } else { 401 }
            {
                Some(if corruption { 400 } else { 401 })
            } else if CONV_THORN.contains(&kind) && kind != if corruption { 32 } else { 352 } {
                Some(if corruption { 32 } else { 352 })
            } else {
                None
            }
        }
        _ => None,
    };
    if let Some(new_kind) = new_kind {
        // `Convert_ActuallyConvertTile` (`:56866-56881`): active, different,
        // the tree-above validity check, then the write + re-frame.
        if active && kind != new_kind {
            // `:56871` — the tree cross-kill draws the caller's `genRand`
            // when the walk was given a stream; the streamless entry keeps
            // the seed stand-in (the tr-app caller seam).
            match rng.as_deref_mut() {
                Some(r) => try_kill_invalid_tree_above(world, x, y, new_kind, r),
                None => try_kill_invalid_tree_above_legacy(world, x, y, new_kind),
            }
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = new_kind;
            }
            // `Convert_ActuallyConvertTile` (`:56873-56877`): types 1/4 only.
            if matches!(conversion_type, 1 | 4) {
                reset_converted_tile_paint(world, x, y, rng.as_deref_mut());
            }
            square_tile_frame_convert(world, x, y, rng.as_deref_mut());
        }
    }
}

/// `Convert`'s type-3 cell (`WorldGen.cs:55891-55916`), the glowing-mushroom
/// flavour (W4-g42 G7): the wall arm (`WallID.Sets.
/// CanBeConvertedToGlowingMushroom` = {64, 67, 15, 247}, `WallID.cs:88`) →
/// 80 through `Convert_ActuallyConvertWall`'s non-zero+different gate
/// (`:56883-56897`), then the tile else-if ladder — the torch style-22 arm
/// (`TileID.Sets.Conversion.Torch(tile, 3)`'s default switch {0, 9, 16, 18,
/// 19, 20, 21, 22}, `ID/TileID.cs:63-77`), the jungle grass 60 → 70
/// (`Convert_ActuallyConvertTile`'s active+different + tree-above kill,
/// `:56866-56881`) and the thorn kill (`Conversion.Thorn` = {32, 352, 69,
/// 655}, `ID/TileID.cs:36`). The type-3 WALL/torch ladder draws nothing; the
/// 60→70 tree cross-kill draws the caller's `genRand` (`:56871`) through
/// [`convert_cell_mushroom_rng`], whose streamless wrapper keeps the
/// `world.seed` stand-in. The `SquareTileFrame` /
/// `SquareWallFrame` calls ride the port's `reframe_tiles_area_rng` /
/// `reframe_walls_area_rng` split (a03-P5-2); the netMode sends are MP-only.
pub fn convert_cell_mushroom(world: &mut World, x: i32, y: i32) {
    convert_cell_mushroom_rng(world, x, y, None);
}

/// The stream-threaded form of [`convert_cell_mushroom`]: the 60→70 tree
/// cross-kill rides the caller's `genRand` (`:56871`); the type-3 wall and
/// torch arms draw nothing (though their `SquareWallFrame`/`SquareTileFrame`
/// re-frame reset roll takes the caller stream as in C#).
fn convert_cell_mushroom_rng(
    world: &mut World,
    x: i32,
    y: i32,
    mut rng: Option<&mut UnifiedRandom>,
) {
    // `!InWorld(i2, j2, 1)` (`:55641`) — the size-0 walk's only cell gate.
    if !in_world(world, x, y, 1) {
        return;
    }
    let Some(t) = world.tile(x, y) else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    // `!theTile.active() && wall <= 0` (`:55648-55651`).
    if !active && wall == 0 {
        return;
    }
    // The wall half (`:55892-55898`): the shared type-3 ladder row.
    if let Some(new_wall) = crate::growth::convert_wall_by_case(wall, 3, y, world.world_surface, None)
    {
        // `Convert_ActuallyConvertWall`: non-zero, different.
        if wall != 0 && wall != new_wall {
            if let Some(t) = world.tile_mut(x, y) {
                t.wall = new_wall;
            }
            let _ = match rng.as_deref_mut() {
                Some(r) => crate::framing::reframe_walls_area_rng(world, x, y, 1, true, r),
                None => crate::framing::reframe_walls_area(world, x, y, 1, true),
            };
        }
    }
    // The tile half (`:55900-55916`) — the else-if ladder in source order.
    if active && kind == 4 {
        // `Conversion.Torch(tile, 3)` — the default-switch style set.
        let num = world.tile(x, y).map_or(0, |t| t.frame_y as i32 / 22);
        if matches!(num, 0 | 9 | 16 | 18 | 19 | 20 | 21 | 22) {
            // `Convert_ActuallyConvertTorch` (`:56841-56864`): style 22, the
            // type-0 mushroom quirk does not apply (conversionType 3).
            if num != 22 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.frame_y = 22 * 22;
                }
                square_tile_frame_convert(world, x, y, rng.as_deref_mut());
            }
            return;
        }
        // A torch outside the set falls through the C# else-if chain to the
        // 60/thorn tests (which a type-4 tile never matches) — a no-op.
        return;
    }
    if kind == 60 {
        // `Convert_ActuallyConvertTile`: active, different, the tree-above
        // validity check, then the write + re-frame.
        if active && kind != 70 {
            // `:56871` — the tree cross-kill draws the caller's `genRand`
            // when the walk was given a stream; the streamless entry keeps
            // the seed stand-in (the tr-app caller seam).
            match rng.as_deref_mut() {
                Some(r) => try_kill_invalid_tree_above(world, x, y, 70, r),
                None => try_kill_invalid_tree_above_legacy(world, x, y, 70),
            }
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = 70;
            }
            square_tile_frame_convert(world, x, y, rng.as_deref_mut());
        }
        return;
    }
    if matches!(kind, 32 | 352 | 69 | 655) {
        // `Conversion.Thorn[type]` → `KillTile` (`:55908-55915`; the netMode
        // send is MP-only). The cascade rides the caller's stream when the
        // walk was given one (`:55910`, a03-P4-5); the streamless entry keeps
        // the seed stand-in.
        let _ = match rng.as_deref_mut() {
            Some(r) => crate::edit::kill_tile(world, x, y, false, r),
            None => crate::edit::kill_tile_legacy(world, x, y, false),
        };
    }
}

/// `WorldGen.Convert(i, j, 3, size)` (`WorldGen.cs:55621-55637`) — the sized
/// mushroom walk for the Clentaminator's DarkBlueSolution spray (W4-g42
/// GROWTH SEAL: the FOURTH Convert(3) call site, `Projectile.cs:26834` —
/// the aiStyle-31 ladder `:26805-26808` maps projectile 148 → type 3, the
/// shoot math `Player.cs:53487-53490`: Clentaminator 779 shoot 145 +
/// DarkBlueSolution 783 shoot 3 = 148). The SAME square walk + Manhattan
/// `< 6` gate as [`convert_cleanse`] — only the per-cell arm differs
/// ([`convert_cell_mushroom`]; its wall/torch ladder draws nothing, the
/// 60→70 tree cross-kill takes the caller stream through
/// [`convert_sized_mushroom_rng`] or the seed stand-in otherwise).
///
/// MERGER CONTRACT (the projectile lane — d18 tip 8248a54b rowed the seven
/// solution kinds 146-149/1015-1017; f25 tip d587b128d wired the `ai_spray`
/// dispatch to `match conversion { 0 => convert_cleanse, 2 =>
/// convert_sized_hallow, 5|6|7 => convert_sized_spray, _ => {} }`): the
/// merger adds ONE arm — `3 => tr_core::spread::convert_sized_mushroom(
/// world, tx, ty, size)` — into f25's match (types 1/4 stay d1's
/// `convert_sized`). The 133 cap / `ai[0]++` / spin already run for every
/// kind — this arm is the only missing piece. f25's 12g ledger already
/// records "g42 owns 3".
pub fn convert_sized_mushroom(world: &mut World, i: i32, j: i32, size: i32) {
    convert_sized_mushroom_rng(world, i, j, size, None);
}

/// [`convert_sized_mushroom`] with the caller's `genRand` stream, threaded
/// into the per-cell tree cross-kill.
pub fn convert_sized_mushroom_rng(
    world: &mut World,
    i: i32,
    j: i32,
    size: i32,
    mut rng: Option<&mut UnifiedRandom>,
) {
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_cell_mushroom_rng(world, k, l, rng.as_deref_mut());
            }
        }
    }
}

/// `TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid`
/// (`WorldGen.cs:55356-55454`): the tree trunk (or palm 323) directly above
/// the converted cell dies when the new floor no longer fits its ground
/// test. The gem/vanity/ash profiles (`GrowTreeSettings.Profiles.
/// TryGetFromTreeId`, `:3898-3935`) override the vanilla test; the
/// `ConvertTreeAndGround` cross-conversion half is wired below (W4-f25).
/// [`try_kill_invalid_tree_above`] with the seed stand-in — the conversion
/// helpers below predate the W4-g83 stream threading (legacy-path stand-in).
fn try_kill_invalid_tree_above_legacy(world: &mut World, x: i32, y: i32, new_floor: u16) {
    let mut gen_rng = crate::UnifiedRandom::new(world.seed as i32);
    try_kill_invalid_tree_above(world, x, y, new_floor, &mut gen_rng);
}

fn try_kill_invalid_tree_above(
    world: &mut World,
    x: i32,
    y: i32,
    new_floor: u16,
    rng: &mut UnifiedRandom,
) {
    if !in_world(world, x, y, 2) {
        return;
    }
    // `:55366-55370` — the FLOOR cell must be active; `:55371-55375` — the
    // trunk above must be active too.
    if !world.tile(x, y).is_some_and(|t| t.active()) {
        return;
    }
    let Some(above) = world.tile(x, y - 1) else {
        return;
    };
    if !above.active() {
        return;
    }
    let tree = above.kind;
    // `TileID.Sets.IsATreeTrunk` (`ID/TileID.cs:161`) lists 72 and
    // `crate::torch::TREE_TRUNKS` includes 72 too — the sets match.
    let is_trunk = crate::torch::TREE_TRUNKS.contains(&tree);
    if !is_trunk && tree != 323 {
        return;
    }
    let grass_side = CONV_GRASS.contains(&new_floor)
        || CONV_JUNGLE_GRASS.contains(&new_floor)
        || CONV_SNOW.contains(&new_floor)
        || CONV_MUSHROOM_GRASS.contains(&new_floor);
    let sand_side = crate::tiledata::SET_CONVERSION_SAND.has(new_floor);
    let mut fits = true;
    match tree {
        5 => fits = grass_side,
        323 => fits = sand_side,
        _ => {}
    }
    // The profile override (`:55394-55397`): gem trees 583-589 take
    // `GemTreeGroundTest` (Stone | Moss, `:30606-30617`), the vanity trees
    // 596/616 `VanityTreeGroundTest` (Grass minus 23/199, `:30619-30630`),
    // the ash tree 634 `AshTreeGroundTest` (633, `:30632-30643`).
    if (583..=589).contains(&tree) {
        fits = crate::tiledata::SET_CONVERSION_STONE.has(new_floor)
            || crate::tiledata::SET_CONVERSION_MOSS.has(new_floor);
    } else if tree == 596 || tree == 616 {
        fits = CONV_GRASS.contains(&new_floor) && new_floor != 23 && new_floor != 199;
    } else if tree == 634 {
        fits = new_floor == 633;
    }
    if !fits {
        // The `!flag` switch (`:55398-55452`): the C7 `ConvertTreeAndGround`
        // cross-conversion arms run on the caller's ACTIVE genRand stream
        // (the C# `genRand == Main.rand`); the default arm kills. W4-f25
        // wiring over W4-g83's stream threading.
        let new_tree: Option<u16> = match tree {
            // `case 596: case 616:` (`:55409-55426`).
            596 | 616 => {
                if grass_side {
                    Some(5)
                } else if sand_side {
                    Some(323)
                } else {
                    None
                }
            }
            // `case 5:` (`:55427-55438`).
            5 => {
                if sand_side {
                    Some(323)
                } else {
                    None
                }
            }
            // `case 323:` (`:55439-55450`).
            323 => {
                if grass_side {
                    Some(5)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(new_tree) = new_tree {
            // The frame rolls draw the caller's stream, so the active RNG
            // advances exactly as in the C# (no genRand stand-in here).
            let mut rng = rng;
            crate::tree::convert_tree_and_ground(world, &mut rng, x, y - 1, new_floor, tree, new_tree, None);
        } else {
            let _ = crate::edit::kill_tile(world, x, y - 1, false, rng);
        }
    }
}

// ---------------------------------------------------------------------------
// `WorldGen.Convert` — the hallow cell (W4-f25 helper C3, conversion type 2).
// WIRING: the aiStyle-31 Clentaminator's 146 Blue Solution spray
// (`projectile_ai_misc::ai_spray`), the holy-water death splash
// (`projectile_ai_thrown::water_death`, `Projectile.cs:77635`) and
// SpreadGrass's 109 dispatch (`growth/grass.rs`, `:75218`, tiles-only via
// `convert_hallow_cell_halves`) call these cells. The gen-time consumers —
// DoHallowOnSurface's map approximation (`micro_surface.rs`), GERunner /
// initializeHardMode (d103's verbatim rewrite, pushed) and ConvertSkyIslands
// (unported) — keep their own copies; the ChlorophyteBolt death is unported.

/// `TileID.Sets.Conversion.Torch(tile, conversionType)`'s default arm
/// (`ID/TileID.cs:63-77`): the styles every non-0/non-11 conversion type accepts.
fn torch_convertible_default(style: i32) -> bool {
    matches!(style, 0 | 9 | 16 | 18 | 19 | 20 | 21 | 22)
}

/// `WorldGen.Convert(i, j, 2, size)` (`WorldGen.cs:55621-55637` walk +
/// `:55730-55814` cell): the square walk with the Manhattan `< 6` gate, each
/// cell through [`convert_hallow_cell`] (both halves). The callers that pass
/// `tiles: false`/`walls: false` ride [`convert_hallow_cell_halves`] directly.
pub fn convert_sized_hallow(world: &mut World, i: i32, j: i32, size: i32) {
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_hallow_cell(world, k, l);
            }
        }
    }
}

/// [`convert_sized_hallow`] with the caller's `WorldGen.genRand` stream: every
/// cell's tree cross-kill / frame rolls ride ONE continuously advancing stream
/// across the whole walk (`:56871`, a03-P4-1), matching the C# where
/// `Convert_ActuallyConvertTile` draws the ambient `genRand`. The streamless
/// [`convert_sized_hallow`] keeps the per-cell `world.seed` re-seed stand-in.
pub fn convert_sized_hallow_rng(
    world: &mut World,
    i: i32,
    j: i32,
    size: i32,
    rng: &mut UnifiedRandom,
) {
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_hallow_cell_rng(world, k, l, rng);
            }
        }
    }
}

/// `Convert`'s type-2 cell arm, both halves (`WorldGen.cs:55730-55814`) —
/// the single-cell overload's default `tiles: true, walls: true`.
pub fn convert_hallow_cell(world: &mut World, x: i32, y: i32) {
    convert_hallow_cell_halves(world, x, y, true, true);
}

/// [`convert_hallow_cell`] with the caller's stream (both halves) — the
/// entry the live callers that already hold a `UnifiedRandom` should use
/// instead of the seed-reseeding wrapper above (a03-P4-1).
pub fn convert_hallow_cell_rng(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    convert_hallow_cell_halves_rng(world, x, y, true, true, rng);
}

/// `Convert`'s type-2 single-cell overload (`WorldGen.cs:55639-55651` +
/// `:55730-55814`): the `InWorld(1)` gate, then the wall chain (the flat
/// Grass/Stone/HardenedSand/Sandstone/NewWall ladder → 70/28/219/222/200-203,
/// `:55731-55764`, gated on `walls`), then the torch → style 20 / moss-or-
/// stone → 117 / golf grass → 492 / grass → 109 / ice → 164 / sand → 116 /
/// hardened sand → 402 / sandstone → 403 / thorn-kill ladder in source order
/// and the INDEPENDENT mud arm (`:55810-55813`: a mud 59 cell with a hallow-
/// grass 109 4-neighbour → dirt 0), both gated on `tiles` (the C#'s
/// `if (!tiles) break;` at `:55766` sits before them).
/// `Convert_ActuallyConvertTile`/`Wall`/`Torch` (`:56841-56897`) write only
/// when the cell differs, clear the paint/coating on the
/// `RainbowSandAndBlackSandWalls` worlds (type 2, A06-0042), and run the
/// full `SquareTileFrame`/`SquareWallFrame` re-frame (A06-0043). The
/// genRand-free wall ladder takes `None` (type 2 draws nothing).
///
/// This wrapper re-seeds `UnifiedRandom::new(world.seed)` for EVERY cell
/// (a03-P4-1). A caller holding a live `WorldGen.genRand` stream calls
/// [`convert_hallow_cell_rng`] / [`convert_sized_hallow_rng`] /
/// [`convert_hallow_cell_halves_rng`] instead, so the tree cross-kill and
/// frame rolls advance one stream across the whole walk like the C#.
pub fn convert_hallow_cell_halves(world: &mut World, x: i32, y: i32, tiles: bool, walls: bool) {
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    convert_hallow_cell_halves_rng(world, x, y, tiles, walls, &mut rng);
}

/// The stream-threaded form of `convert_hallow_cell_halves`: the tree
/// cross-kill / frame rolls ride the caller's `genRand` (`:56871`/`:56878`/`:56894`) instead of
/// the per-cell `world.seed` re-seed (a03-P4-1). Exported for the callers
/// that already hold a live stream — `growth/grass.rs` (SpreadGrass's 109
/// dispatch), `worldgen/finish_seeds.rs` (ConvertSkyIslands) and the app's
/// solution sprays (`projectile_ai_misc` / `projectile_ai_thrown`).
pub fn convert_hallow_cell_halves_rng(
    world: &mut World,
    x: i32,
    y: i32,
    tiles: bool,
    walls: bool,
    rng: &mut UnifiedRandom,
) {
    // `:55641` — the InWorld(1) gate + the both-halves-off refusal.
    if !in_world(world, x, y, 1) || (!tiles && !walls) {
        return;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    // `:55648-55651` — the empty cell converts nothing.
    if !active && wall == 0 {
        return;
    }
    // The wall half (`:55731-55764`): the shared type-2 flat ladder.
    if walls {
        if let Some(new_wall) =
            crate::growth::convert_wall_by_case(wall, 2, y, world.world_surface, None)
        {
            // `Convert_ActuallyConvertWall` (`:56883-56897`): non-zero, different.
            if wall != 0 && wall != new_wall {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = new_wall;
                }
                // Type 2 is in the C# `num` gate (`:56887`): rainbow paint reset.
                reset_converted_wall_paint(world, x, y);
                crate::framing::reframe_walls_area_rng(world, x, y, 1, true, rng);
            }
        }
    }
    // `:55766-55769` — the tiles-off break skips the whole tile half.
    if !tiles {
        return;
    }
    // The tile half (`:55770-55809`) — the else-if ladder in source order.
    if active && kind == 4 && torch_convertible_default(t.frame_y as i32 / 22) {
        // `Convert_ActuallyConvertTorch(.., 20)` (`:55772`).
        let cur = t.frame_y as i32 / 22;
        if cur != 20 {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_y = 20 * 22;
            }
            // `Convert_ActuallyConvertTorch` (`:56856-56860`): type 2 reset.
            reset_converted_tile_paint(world, x, y, Some(rng));
            square_tile_frame_convert(world, x, y, Some(rng));
        }
    } else {
        // `Main.tileMoss[type] || Conversion.Stone[type]` (`:55774`) — the
        // generated TILE_MOSS set is Main.cs:7007-7047's eleven ids.
        let new_kind: Option<u16> = if (crate::tiledata::TILE_MOSS.has(kind)
            || crate::tiledata::SET_CONVERSION_STONE.has(kind))
            && kind != 117
        {
            Some(117)
        } else if crate::tiledata::SET_GOLF_GRASS.has(kind) && kind != 492 {
            Some(492)
        } else if CONV_GRASS.contains(&kind) && kind != 109 && kind != 492 {
            Some(109)
        } else if crate::tiledata::SET_ICE.has(kind) && kind != 164 {
            Some(164)
        } else if crate::tiledata::SET_CONVERSION_SAND.has(kind) && kind != 116 {
            Some(116)
        } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind) && kind != 402 {
            Some(402)
        } else if crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind) && kind != 403 {
            Some(403)
        } else {
            None
        };
        if let Some(new_kind) = new_kind {
            // `Convert_ActuallyConvertTile` (`:56866-56881`).
            if active && kind != new_kind {
                try_kill_invalid_tree_above(world, x, y, new_kind, rng);
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = new_kind;
                }
                // `Convert_ActuallyConvertTile` (`:56873-56877`): type 2 reset.
                reset_converted_tile_paint(world, x, y, Some(rng));
                square_tile_frame_convert(world, x, y, Some(rng));
            }
        } else if CONV_THORN.contains(&kind) {
            // `:55802-55809` — the thorn bushes die (the netMode arm is MP).
            // The cascade draws the caller's `genRand` (`:55804`, a03-P4-5).
            let _ = crate::edit::kill_tile(world, x, y, false, rng);
        }
    }
    // The independent mud arm (`:55810-55813`): the SNAPSHOT type 59 with a
    // live 109 4-neighbour → dirt 0 through the same actually-convert shape.
    if kind == 59
        && [
            world.tile(x - 1, y),
            world.tile(x + 1, y),
            world.tile(x, y - 1),
            world.tile(x, y + 1),
        ]
        .iter()
        .any(|t| t.is_some_and(|t| t.kind == 109))
    {
        if active && kind != 0 {
            try_kill_invalid_tree_above(world, x, y, 0, rng);
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = 0;
            }
            // `Convert_ActuallyConvertTile` (`:56873-56877`): type 2 reset.
            reset_converted_tile_paint(world, x, y, Some(rng));
            square_tile_frame_convert(world, x, y, Some(rng));
        }
    }
}

// ---------------------------------------------------------------------------
// `WorldGen.Convert` — the spray cells (W4-f25 helper C4, conversion types
// 5/6/7: desertify / snow / purify). WIRING: the aiStyle-31 Clentaminator's
// 1015 Sand / 1016 Snow / 1017 Purple Solution sprays
// (`projectile_ai_misc::ai_spray`, `Projectile.cs:26813-26823`) call
// `convert_sized_spray`. The C1 air-exposure + C2 hardening-floor tests ride
// the type-7/5 dirt/sand arms inside the cell (their only ported consumers).

/// `WorldGen.Convert(i, j, conversionType, size)` for the spray types 5/6/7
/// (`WorldGen.cs:55621-55637` walk): the square walk with the Manhattan
/// `< 6` gate, each cell through [`convert_spray_cell`].
///
/// This entry point has no caller stream: the tree cross-kill falls back to
/// the `world.seed` stand-in. Pass the caller's `WorldGen.genRand` stream
/// through [`convert_sized_spray_rng`] for the C# draw accounting (`:56871`).
pub fn convert_sized_spray(world: &mut World, i: i32, j: i32, conversion_type: u8, size: i32) {
    convert_sized_spray_rng(world, i, j, conversion_type, size, None);
}

/// [`convert_sized_spray`] with the caller's `genRand` stream, threaded into
/// the per-cell tree cross-kill.
pub fn convert_sized_spray_rng(
    world: &mut World,
    i: i32,
    j: i32,
    conversion_type: u8,
    size: i32,
    mut rng: Option<&mut UnifiedRandom>,
) {
    if !matches!(conversion_type, 5 | 6 | 7) {
        return;
    }
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_spray_cell_rng(world, k, l, conversion_type, rng.as_deref_mut());
            }
        }
    }
}

/// `Convert`'s type-5/6/7 cell arms (`WorldGen.cs:55917-55962` desertify,
/// `:55963-55999` snow, `:56000-56080` purify): the wall chain, then the
/// torch / tile ladder in source order.
///
/// Deviations (the `convert_cleanse_cell` / d1 precedent): the wall halves
/// ride the shared `convert_wall_by_case` (types 5/6 verbatim; type 7's
/// `:56019` `HardenedSand | Snow | Dirt` union now lives in that function).
/// Types 5/6/7 are outside the C# `num` gate (`:56870`), so the
/// `RainbowSandAndBlackSandWalls` paint arms never apply; the re-frame is the
/// full `SquareTileFrame` / `SquareWallFrame` split (A06-0043).
pub fn convert_spray_cell(world: &mut World, x: i32, y: i32, conversion_type: u8) {
    convert_spray_cell_rng(world, x, y, conversion_type, None);
}

/// The stream-threaded form of [`convert_spray_cell`]: the tree cross-kill
/// rides the caller's `genRand` (`:56871`); the wall ladder draws nothing.
fn convert_spray_cell_rng(
    world: &mut World,
    x: i32,
    y: i32,
    conversion_type: u8,
    mut rng: Option<&mut UnifiedRandom>,
) {
    // `Convert` head (`WorldGen.cs:55641`): `!InWorld(i2, j2, 1)` refuses the
    // border ring. The C# cell switch has no default arm, so an unhandled
    // conversion type is a no-op too (the public entry passes its u8
    // straight through; only 5/6/7 have a ladder here).
    if !in_world(world, x, y, 1) || !matches!(conversion_type, 5 | 6 | 7) {
        return;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    // `:55641-55651` — the empty cell converts nothing.
    if !active && wall == 0 {
        return;
    }
    // The wall half (`convert_wall_by_case` now carries the type-7
    // `HardenedSand | Snow | Dirt` union and the no-op cases).
    let new_wall =
        crate::growth::convert_wall_by_case(wall, conversion_type, y, world.world_surface, None);
    if let Some(new_wall) = new_wall {
        // `Convert_ActuallyConvertWall` (`:56883-56897`): non-zero, different.
        if wall != 0 && wall != new_wall {
            if let Some(t) = world.tile_mut(x, y) {
                t.wall = new_wall;
            }
            let _ = match rng.as_deref_mut() {
                Some(r) => crate::framing::reframe_walls_area_rng(world, x, y, 1, true, r),
                None => crate::framing::reframe_walls_area(world, x, y, 1, true),
            };
        }
    }
    // The torch arm (`:55933`/`:55979`/`:56047`): the default style set,
    // styles 16 / 9 / 0 per type.
    if active && kind == 4 && torch_convertible_default(t.frame_y as i32 / 22) {
        let style = match conversion_type {
            5 => 16i16,
            6 => 9,
            _ => 0,
        };
        let cur = t.frame_y as i32 / 22;
        if cur != style as i32 {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_y = style * 22;
            }
            square_tile_frame_convert(world, x, y, rng.as_deref_mut());
        }
        return;
    }
    // The tile ladders in source order. `Conversion.Dirt` = {0}
    // (`ID/TileID.cs:22`), `Conversion.Snow` = {147} (`:24`).
    let dirt = kind == 0;
    let snow = CONV_SNOW.contains(&kind);
    let moss_or = |k: u16| crate::tiledata::TILE_MOSS.has(k);
    let new_kind: Option<u16> = match conversion_type {
        // Desertify (`:55937-55953`): grass/sand/snow/dirt → 53 (397 over a
        // hardening floor), hardened sand → 397, moss/stone/ice/sandstone →
        // 396.
        5 => {
            if (CONV_GRASS.contains(&kind)
                || crate::tiledata::SET_CONVERSION_SAND.has(kind)
                || snow
                || dirt)
                && kind != 53
            {
                Some(if block_below_makes_sand_convert_into_hardened_sand(world, x, y) {
                    397
                } else {
                    53
                })
            } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind) && kind != 397 {
                Some(397)
            } else if (moss_or(kind)
                || crate::tiledata::SET_CONVERSION_STONE.has(kind)
                || crate::tiledata::SET_ICE.has(kind)
                || crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind))
                && kind != 396
            {
                Some(396)
            } else {
                None
            }
        }
        // Snow (`:55983-55990`): grass/sand/hardened/snow/dirt → 147,
        // moss/stone/ice/sandstone → 161.
        6 => {
            if (CONV_GRASS.contains(&kind)
                || crate::tiledata::SET_CONVERSION_SAND.has(kind)
                || crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind)
                || snow
                || dirt)
                && kind != 147
            {
                Some(147)
            } else if (moss_or(kind)
                || crate::tiledata::SET_CONVERSION_STONE.has(kind)
                || crate::tiledata::SET_ICE.has(kind)
                || crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind))
                && kind != 161
            {
                Some(161)
            } else {
                None
            }
        }
        // Purify (`:56051-56071`): stone/ice/sandstone → 1 (NO moss arm),
        // golf grass → 477, grass → 2, sand/hardened/snow/dirt → 0 (2 when
        // exposed to air).
        7 => {
            if (crate::tiledata::SET_CONVERSION_STONE.has(kind)
                || crate::tiledata::SET_ICE.has(kind)
                || crate::tiledata::SET_CONVERSION_SANDSTONE.has(kind))
                && kind != 1
            {
                Some(1)
            } else if crate::tiledata::SET_GOLF_GRASS.has(kind) && kind != 477 {
                Some(477)
            } else if CONV_GRASS.contains(&kind) && kind != 2 && kind != 477 {
                Some(2)
            } else if (crate::tiledata::SET_CONVERSION_SAND.has(kind)
                || crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind)
                || snow
                || dirt)
                && kind != 0
            {
                Some(if tile_is_exposed_to_air(world, x, y) { 2 } else { 0 })
            } else {
                None
            }
        }
        // The C# switch has no default arm; the head gate above makes this
        // unreachable.
        _ => None,
    };
    if let Some(new_kind) = new_kind {
        // `Convert_ActuallyConvertTile` (`:56866-56881`).
        if active && kind != new_kind {
            // `:56871` — the tree cross-kill draws the caller's `genRand`
            // when the walk was given a stream; the streamless entry keeps
            // the seed stand-in (the tr-app caller seam).
            match rng.as_deref_mut() {
                Some(r) => try_kill_invalid_tree_above(world, x, y, new_kind, r),
                None => try_kill_invalid_tree_above_legacy(world, x, y, new_kind),
            }
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = new_kind;
            }
            square_tile_frame_convert(world, x, y, rng.as_deref_mut());
        }
    } else if CONV_THORN.contains(&kind) && kind != 69 {
        // `:55954-55961`/`:55991-55998`/`:56072-56079` — the thorn kill
        // (`KillTile(i2, j2)` on the live `genRand`; the 69 corrupt-thorn
        // exemption is the C#'s own; the netMode arm is MP-only). The cascade
        // rides the caller's stream when the walk was given one, exactly as
        // the tree cross-kill above; the streamless entry keeps the
        // `world.seed` stand-in.
        let _ = match rng.as_deref_mut() {
            Some(r) => crate::edit::kill_tile(world, x, y, false, r),
            None => crate::edit::kill_tile_legacy(world, x, y, false),
        };
    }
}

// ---------------------------------------------------------------------------
// `WorldGen.Convert` — the chlorophyte cells (W4-f25 helper C5, conversion
// types 8/9/10). WIRED at the merge (W4-d103 POST FINAL PF-3 keep-one,
// research/12c): hardUpdateWorld's chlorophyte arms (`:70418`/`:70446`
// type 8, `:70457` type 9) and ChlorophyteDefense's remix-only type 10
// (`:70220`) ride `convert_chlorophyte_cell` — d103's tiles-only
// `convert_purge_cell` approximation dropped (the diff gate / the
// tree cross-kill / the reframe superset are the survivor's).

/// `WorldGen.Convert(i, j, conversionType, size)` for the chlorophyte types
/// 8/9/10 (`WorldGen.cs:55621-55637` walk): the square walk with the
/// Manhattan `< 6` gate, each cell through [`convert_chlorophyte_cell`].
/// The C# call sites all use the single-cell overload (size 0).
pub fn convert_sized_chlorophyte(
    world: &mut World,
    i: i32,
    j: i32,
    conversion_type: u8,
    size: i32,
) {
    if !matches!(conversion_type, 8 | 9 | 10) {
        return;
    }
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_chlorophyte_cell(world, k, l, conversion_type);
            }
        }
    }
}

/// `Convert`'s type-8/9/10 cell arms (`WorldGen.cs:56219-56224` /
/// `:56225-56274` / `:56275-56317`): tiles-only (no wall half in any of the
/// three), no torch arm.
/// - 8: the mud 59 / jungle grass 60 → the chlorophyte 211.
/// - 9: the FULL grass set (2/23/109/199/477/492/661/662) → 60, dirt 0 → 59,
///   the evil stone/sand/hardened/sandstone pairs → their pure kinds, the
///   six thorn/evil kinds (24/32/201/205/352/636) die.
/// - 10: the same WITHOUT the pure-grass/dirt rows (only the four infection
///   grasses 23/199/661/662 → 60) — the ChlorophyteDefense remix conversion.
/// `Convert_ActuallyConvertTile` (`:56866-56881`) writes only when the cell
/// differs; the re-frame is the `reframe_tiles_area` / `reframe_walls_area`
/// split (a03-P5-2).
pub fn convert_chlorophyte_cell(world: &mut World, x: i32, y: i32, conversion_type: u8) {
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    convert_chlorophyte_cell_rng(world, x, y, conversion_type, &mut rng);
}

/// The stream-threaded form of `convert_chlorophyte_cell`: the tree
/// cross-kill / frame rolls ride the caller's `genRand` (`:56871`).
fn convert_chlorophyte_cell_rng(
    world: &mut World,
    x: i32,
    y: i32,
    conversion_type: u8,
    rng: &mut UnifiedRandom,
) {
    // `Convert` head (`WorldGen.cs:55641`): `!InWorld(i2, j2, 1)` refuses the
    // border ring. The sized caller already gates; the public single-cell
    // entry must too.
    if !in_world(world, x, y, 1) {
        return;
    }
    // `Convert`'s switch has no arm outside the chlorophyte types 8/9/10
    // (`WorldGen.cs:55652`, cases at `:56219`/`:56225`/`:56275`): any other
    // conversion type has its own arm and must not run this cell's 9/10
    // ladder or the thorn kill.
    if !matches!(conversion_type, 8 | 9 | 10) {
        return;
    }
    let Some(t) = world.tile(x, y) else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    // `:55648-55651` — the empty cell converts nothing.
    if !active && wall == 0 {
        return;
    }
    // Type 8 (`:56219-56224`): `tiles && (type == 59 || type == 60)`.
    if conversion_type == 8 {
        if matches!(kind, 59 | 60) && active && kind != 211 {
            try_kill_invalid_tree_above(world, x, y, 211, rng);
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = 211;
            }
            square_tile_frame_convert(world, x, y, Some(rng));
        }
        return;
    }
    // Types 9/10 (`:56225-56274` / `:56275-56317`): the switch on type.
    let new_kind: Option<u16> = match kind {
        // The type-9-only pure rows (`:56232-56243`): the plain/golf/hallow
        // grasses and the dirt.
        2 | 109 | 477 | 492 if conversion_type == 9 => Some(60),
        0 if conversion_type == 9 => Some(59),
        // The shared infection-grass row (`:56232-56240` vs `:56282-56286`).
        23 | 199 | 661 | 662 => Some(60),
        25 | 203 => Some(1),
        112 | 234 => Some(53),
        398 | 399 => Some(397),
        400 | 401 => Some(396),
        _ => None,
    };
    if let Some(new_kind) = new_kind {
        if active && kind != new_kind {
            try_kill_invalid_tree_above(world, x, y, new_kind, rng);
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = new_kind;
            }
            square_tile_frame_convert(world, x, y, Some(rng));
        }
    } else if matches!(kind, 24 | 32 | 201 | 205 | 352 | 636) {
        // `:56261-56272` / `:56304-56315` — the thorn/evil kinds die (the
        // netMode arm is MP-only).
        let _ = crate::edit::kill_tile(world, x, y, false, rng);
    }
}

// ---------------------------------------------------------------------------
// `WorldGen.Convert` — the dungeon-biome cells (W4-f25 closeout, conversion
// types 15/16/18/19: glowing-mushroom / desert / pure / jungle, plus the
// ported 12/13/14/17/20: evil-II / hallow-II / crimson-II / snow / desert-II).
// The C# switch arms (`:56437-56560` / `:56562-56785` / `:56641-56677` /
// `:56786-56806`) exist but have ZERO call sites in the whole decompilation
// (the biome-dungeon rooms use `DungeonUtils.ChangeTileType` directly,
// `BiomeDungeonRoom.cs:232/:236/:248/:252/:266/:270/:282/:286` — c32's lane
// owns those room bodies; the Convert-family cells land here). UNWIRED: no
// executed step calls them, both world-hash pins unchanged. The C1/C2
// helpers ride the 15/18/19 exposure arms and the 16 hardening floor.

/// `WorldGen.Convert(i, j, conversionType, size)` for the converted cells
/// (`WorldGen.cs:55621-55637` walk): the square walk with
/// the Manhattan `< 6` gate, each cell through [`convert_biome_cell`].
/// The streamless entry seeds a per-walk stand-in; callers holding the
/// phase's `genRand` stream use [`convert_sized_biome_rng`] (a03-P6-2).
pub fn convert_sized_biome(world: &mut World, i: i32, j: i32, conversion_type: u8, size: i32) {
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    convert_sized_biome_rng(world, i, j, conversion_type, size, &mut rng);
}

/// [`convert_sized_biome`] with the caller's `genRand` stream: each cell's
/// tree cross-kill / frame rolls ride ONE advancing stream across the walk,
/// matching C#'s ambient `genRand` (`:56871`, a03-P6-2).
pub fn convert_sized_biome_rng(
    world: &mut World,
    i: i32,
    j: i32,
    conversion_type: u8,
    size: i32,
    rng: &mut UnifiedRandom,
) {
    if !matches!(conversion_type, 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20) {
        return;
    }
    for k in (i - size)..=(i + size) {
        for l in (j - size)..=(j + size) {
            if in_world(world, k, l, 1) && (k - i).abs() + (l - j).abs() < 6 {
                convert_biome_cell_rng(world, k, l, conversion_type, rng);
            }
        }
    }
}

/// `Convert`'s converted cell arms (`WorldGen.cs:56437-56806`: cases 12/13/14
/// at `:56437`/`:56477`/`:56517`, 15/16/17/18/19 at `:56562`/`:56595`/`:56641`/
/// `:56678`/`:56744`, 20 at `:56786`): the wall chain, the torch arm, the tile
/// ladder, then — unlike the spray / hallow / chlorophyte cells — the
/// INDEPENDENT `!tileFrameImportant[type]` catch-all
/// (`:56471`/`:56511`/`:56557`/`:56583`/`:56636`/`:56673`/`:56739`/`:56774`/`:56801`):
/// any non-frame-important tile converts to the biome's base kind (mushroom
/// 70/59 by exposure, sandstone 396, snow 147/161, 161, stone 1, jungle
/// 60/59 by exposure, corruption 25/203/117/226). The thorn arms differ per
/// type: 12/13/14/17/20/21 CONVERT the thorn (32/352/69), 15/18 KILL it, 16
/// kills it with the 69 exemption, 19 CONVERTS it to the jungle thorn 69.
///
/// Deviations (the `convert_cleanse_cell` / C3-C5 precedent): the wall
/// halves ride the cell-local chains below (the shared
/// `convert_wall_by_case` carries no 13/14/15/16/17/18/19/20 arm); the re-frame is the
/// full `SquareTileFrame`/`reframe_walls_area` split (A06-0043); types
/// 12-20 are outside the C# `num` gate (`:56870`), so the
/// `RainbowSandAndBlackSandWalls` paint arms (`:56873-56877`/`:56889-56893`)
/// never apply; the `NetMessage` tails are MP-only. The type-19 wall switch's
/// `case 15` no-op and the default 15 arm are verbatim (`:56745-56761`).
///
/// NOT PORTED: conversion type 21 (`WorldGen.cs:56807-56837`, the dungeon
/// brick style) needs `GenVars.CurrentDungeonGenVars.brickTileType`/
/// `brickWallType`, which `World` does not carry; its head gate refuses it
/// (like every other non-listed type) with no caller.
pub fn convert_biome_cell(world: &mut World, x: i32, y: i32, conversion_type: u8) {
    // The streamless entry keeps the per-cell `world.seed` stand-in; the
    // live callers holding the phase stream use [`convert_biome_cell_rng`]
    // (a03-P6-2).
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    convert_biome_cell_rng(world, x, y, conversion_type, &mut rng);
}

/// The stream-threaded form of [`convert_biome_cell`]: the tree cross-kill /
/// frame rolls ride the caller's `genRand` (`:56871`, a03-P6-2) instead of
/// the per-cell `world.seed` re-seed.
pub fn convert_biome_cell_rng(
    world: &mut World,
    x: i32,
    y: i32,
    conversion_type: u8,
    rng: &mut UnifiedRandom,
) {
    // `Convert` head (`WorldGen.cs:55641`): `!InWorld(i2, j2, 1)` refuses the
    // border ring (the sized caller gates too).
    if !in_world(world, x, y, 1) {
        return;
    }
    // `Convert`'s switch ported arms: 12/13/14 (`:56437`/`:56477`/`:56517`),
    // 15/16/17 (`:56562`/`:56595`/`:56641`), 18/19 (`:56678`/`:56744`), 20
    // (`:56786`). Anything else must not fall into the torch/tile ladders
    // below (the torch `_ => 21` arm in particular).
    if !matches!(conversion_type, 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20) {
        return;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return;
    };
    let (kind, wall, active) = (t.kind, t.wall, t.active());
    // `:55648-55651` — the empty cell converts nothing.
    if !active && wall == 0 {
        return;
    }
    // The wall half — each type's own chain.
    let new_wall: Option<u16> = match conversion_type {
        // `:56437-56459` — the NewWall family → 188-191, else non-zero
        // non-ebonstone → 3.
        12 => crate::growth::convert_wall_by_case(wall, 12, y, world.world_surface, None),
        // `:56477-56499` — the NewWall family → 192-195, else non-zero
        // non-83 → 83.
        13 => {
            if let Some(set) = crate::growth::conversion_new_wall_set(wall) {
                let target = 192 + set as u16;
                if wall != target {
                    Some(target)
                } else if wall != 0 && wall != 83 {
                    Some(83)
                } else {
                    None
                }
            } else if wall != 0 && wall != 83 {
                Some(83)
            } else {
                None
            }
        }
        // `:56517-56539` — the NewWall family → 200-203, else non-zero
        // non-28 → 28.
        14 => {
            if let Some(set) = crate::growth::conversion_new_wall_set(wall) {
                let target = 200 + set as u16;
                if wall != target {
                    Some(target)
                } else if wall != 0 && wall != 28 {
                    Some(28)
                } else {
                    None
                }
            } else if wall != 0 && wall != 28 {
                Some(28)
            } else {
                None
            }
        }
        // `:56565` — any wall → the mushroom wall 80.
        15 => Some(80),
        // `:56598-56605` — the HardenedSand/Dirt/Snow union → 216, else 187.
        16 => {
            if (crate::growth::conversion_hardened_sand_walls_contains(wall)
                || crate::growth::conversion_dirt_walls_contains(wall)
                || crate::growth::conversion_snow_walls_contains(wall))
                && wall != 216
            {
                Some(216)
            } else if wall != 187 {
                Some(187)
            } else {
                None
            }
        }
        // `:56644-56651` — the (Stone | NewWall1-4 | Ice | Sandstone) union
        // → 71, else non-40 → 40.
        17 => {
            let stone_side = crate::growth::conversion_stone_walls_contains(wall)
                || crate::growth::conversion_new_wall_set(wall).is_some()
                || crate::growth::conversion_ice_walls_contains(wall)
                || crate::growth::conversion_sandstone_walls_contains(wall);
            if stone_side && wall != 71 {
                Some(71)
            } else if wall != 40 {
                Some(40)
            } else {
                None
            }
        }
        // `:56681-56704` — the HardenedSand/Snow/Dirt union → 2, the NewWall
        // family → 212-215, else 349. The else-if fall-through is load-bearing:
        // a wall already at its union/NewWall target (2 / 212-215) falls to
        // the final `wall != 349` arm → 349 (the C# chain, verbatim).
        18 => {
            if (crate::growth::conversion_hardened_sand_walls_contains(wall)
                || crate::growth::conversion_snow_walls_contains(wall)
                || crate::growth::conversion_dirt_walls_contains(wall))
                && wall != 2
            {
                Some(2)
            } else if let Some(set) = crate::growth::conversion_new_wall_set(wall) {
                let target = 212 + set as u16;
                if wall != target {
                    Some(target)
                } else if wall != 349 {
                    Some(349)
                } else {
                    None
                }
            } else if wall != 349 {
                Some(349)
            } else {
                None
            }
        }
        // `:56745-56761` — the wall>0 switch: the grass family 63/69/70/81
        // → 64, the wall 15 no-op, the default → 15.
        19 => {
            if wall > 0 {
                match wall {
                    63 | 69 | 70 | 81 => Some(64),
                    15 => None,
                    _ => Some(15),
                }
            } else {
                None
            }
        }
        // `:56789` — any wall → 87.
        20 => Some(87),
        _ => None,
    };
    if let Some(new_wall) = new_wall {
        // `Convert_ActuallyConvertWall` (`:56883-56897`): non-zero, different.
        if wall != 0 && wall != new_wall {
            if let Some(t) = world.tile_mut(x, y) {
                t.wall = new_wall;
            }
            crate::framing::reframe_walls_area_rng(world, x, y, 1, true, rng);
        }
    }
    // `:56567-56569` etc. — the tiles-off break skips the whole tile half.
    // (The single-cell overload's `tiles` flag defaults true; the port's
    // callers all pass tiles, so the half always runs here.)
    // The torch arm (`:56463`/`:56503`/`:56545`/`:56571`/`:56611`/`:56657`/
    // `:56710`/`:56766`): the default style set, styles 18 / 19 / 20 / 22 /
    // 16 / 9 / 0 / 21 per type. The torch is frame-important, so the
    // catch-all below never re-types it.
    if active && kind == 4 && torch_convertible_default(t.frame_y as i32 / 22) {
        let style = match conversion_type {
            12 => 18i16,
            13 => 19,
            14 => 20,
            17 => 9,
            15 => 22i16,
            16 => 16,
            18 => 0,
            _ => 21,
        };
        let cur = t.frame_y as i32 / 22;
        if cur != style as i32 {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_y = style * 22;
            }
            square_tile_frame_convert(world, x, y, Some(rng));
        }
        return;
    }
    // The tile ladder in source order. `Conversion.Dirt` = {0}
    // (`ID/TileID.cs:22`), `Conversion.Snow` = {147} (`:24`).
    let dirt = kind == 0;
    let snow = CONV_SNOW.contains(&kind);
    let thorn = CONV_THORN.contains(&kind);
    // The frame-important read (`Main.tileFrameImportant[type]`) — the
    // catch-all's gate (a03-P6-1). `Main.tileFrameImportant` is the
    // always-populated boot table, but the port's per-world `frame_important`
    // vec is only a PARTIAL mirror: `boot_statics` resizes it to `TILE_COUNT`
    // and seeds ~120 framing-sensitive kinds, so `get(kind)` is
    // `Some(false)` for the rest of the 398-id boot truth (14-19, 29, 33, …)
    // in a generated / port-saved world and the old `.unwrap_or_else`
    // fallback never ran — the !tileFrameImportant gate then over-converted.
    // OR the boot truth in: a vanilla `.wld` import carries the full table
    // (`wld/mod.rs`), where the two agree and the OR is a no-op.
    let important = world
        .frame_important
        .get(kind as usize)
        .copied()
        .unwrap_or(false)
        || crate::tileobject::frame_important(kind);
    // The 15/19 catch-alls re-read the LIVE tile after the thorn arm: the
    // C#'s `theTile` is a `ref Tile`, so a thorn `KillTile` deactivates it
    // and `Convert_ActuallyConvertTile`'s `theTile.active()` gate then
    // refuses the catch-all write. `live_convert` models that re-read.
    let live_convert = |world: &mut World, rng: &mut UnifiedRandom, new_kind: u16| {
        if let Some(t) = world.tile(x, y) {
            let (k, a) = (t.kind, t.active());
            actually_convert_tile_rng(world, x, y, k, a, new_kind, rng);
        }
    };
    match conversion_type {
        // Type 12 (`:56461-56475`): thorn → 32 (unless 32), then the
        // non-25 catch-all → ebonstone 25.
        12 => {
            if thorn && kind != 32 {
                actually_convert_tile_rng(world, x, y, kind, active, 32, rng);
            } else if kind != 25 && !important {
                actually_convert_tile_rng(world, x, y, kind, active, 25, rng);
            }
        }
        // Type 13 (`:56501-56515`): thorn → 352 (unless 352), then the
        // non-203 catch-all → crimstone 203.
        13 => {
            if thorn && kind != 352 {
                actually_convert_tile_rng(world, x, y, kind, active, 352, rng);
            } else if kind != 203 && !important {
                actually_convert_tile_rng(world, x, y, kind, active, 203, rng);
            }
        }
        // Type 14 (`:56541-56560`): the thorn kill, then the non-117
        // catch-all → crimsand 117.
        14 => {
            if thorn {
                let _ = crate::edit::kill_tile(world, x, y, false, rng);
            } else if kind != 117 && !important {
                actually_convert_tile_rng(world, x, y, kind, active, 117, rng);
            }
        }
        // Type 15 (`:56575-56593`): the thorn kill
        // (`:56575-56582`), then the exposure
        // catch-all → mushroom grass 70 (air) / mud 59 (sealed).
        15 => {
            if thorn {
                let _ = crate::edit::kill_tile(world, x, y, false, rng);
            }
            if !important {
                let new_kind = if tile_is_exposed_to_air(world, x, y) { 70 } else { 59 };
                live_convert(world, rng, new_kind);
            }
        }
        // Type 16 (`:56615-56639`): grass/sand/snow/dirt → 53 (397 over a
        // hardening floor), hardened sand → 397, the thorn kill (69 exempt),
        // then the non-396 catch-all → sandstone 396.
        16 => {
            if (CONV_GRASS.contains(&kind)
                || crate::tiledata::SET_CONVERSION_SAND.has(kind)
                || snow
                || dirt)
                && kind != 53
            {
                let new_kind = if block_below_makes_sand_convert_into_hardened_sand(world, x, y) {
                    397
                } else {
                    53
                };
                actually_convert_tile_rng(world, x, y, kind, active, new_kind, rng);
            } else if crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind) && kind != 397 {
                actually_convert_tile_rng(world, x, y, kind, active, 397, rng);
            } else if thorn && kind != 69 {
                let _ = crate::edit::kill_tile(world, x, y, false, rng);
            } else if kind != 396 && !important {
                actually_convert_tile_rng(world, x, y, kind, active, 396, rng);
            }
        }
        // Type 17 (`:56657-56676`): the grass/sand/hardened-sand/snow/dirt
        // union → 147 (unless 147), the thorn kill (69 exempt), then the
        // non-161 catch-all → snow 161.
        17 => {
            if (CONV_GRASS.contains(&kind)
                || crate::tiledata::SET_CONVERSION_SAND.has(kind)
                || crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind)
                || snow
                || dirt)
                && kind != 147
            {
                actually_convert_tile_rng(world, x, y, kind, active, 147, rng);
            } else if thorn && kind != 69 {
                let _ = crate::edit::kill_tile(world, x, y, false, rng);
            } else if kind != 161 && !important {
                actually_convert_tile_rng(world, x, y, kind, active, 161, rng);
            }
        }
        // Type 18 (`:56714-56742`): golf grass → 477, grass → 2, the
        // sand/hardened/snow/dirt union → 0 (2 when exposed), the thorn kill,
        // then the non-1 catch-all → stone 1.
        18 => {
            if crate::tiledata::SET_GOLF_GRASS.has(kind) && kind != 477 {
                actually_convert_tile_rng(world, x, y, kind, active, 477, rng);
            } else if CONV_GRASS.contains(&kind) && kind != 2 && kind != 477 {
                actually_convert_tile_rng(world, x, y, kind, active, 2, rng);
            } else if (crate::tiledata::SET_CONVERSION_SAND.has(kind)
                || crate::tiledata::SET_CONVERSION_HARDENED_SAND.has(kind)
                || snow
                || dirt)
                && kind != 0
            {
                let new_kind = if tile_is_exposed_to_air(world, x, y) { 2 } else { 0 };
                actually_convert_tile_rng(world, x, y, kind, active, new_kind, rng);
            } else if thorn {
                let _ = crate::edit::kill_tile(world, x, y, false, rng);
            } else if kind != 1 && !important {
                actually_convert_tile_rng(world, x, y, kind, active, 1, rng);
            }
        }
        // Type 19 (`:56770-56784`): the thorn CONVERTS to the jungle thorn
        // 69 (not a kill), then the exposure catch-all → jungle grass 60
        // (air) / mud 59 (sealed). The catch-all re-reads the LIVE tile: a
        // thorn that just became 69 is still non-frame-important, so it
        // converts AGAIN to 60/59 (the C# `theTile.type` re-read, verbatim).
        19 => {
            if thorn {
                actually_convert_tile_rng(world, x, y, kind, active, 69, rng);
            }
            if !important {
                let new_kind = if tile_is_exposed_to_air(world, x, y) { 60 } else { 59 };
                live_convert(world, rng, new_kind);
            }
        }
        // Type 20 (`:56793-56804`): the thorn CONVERTS to 69 (unless 69),
        // then the independent catch-all → hardened sand 226.
        20 => {
            if kind != 69 && thorn {
                actually_convert_tile_rng(world, x, y, kind, active, 69, rng);
            }
            if !important {
                live_convert(world, rng, 226);
            }
        }
        _ => {}
    }
}

/// `Convert_ActuallyConvertTile` (`WorldGen.cs:56866-56881`): the active +
/// different gate, the tree-invalidity kill, the kind write, the paint reset
/// (type 1/4 only, see [`actually_convert_tile_flavor_rng`]), the full
/// `SquareTileFrame` re-frame ([`square_tile_frame_convert`], A06-0043).
/// The `NetMessage` tail is MP-only.
/// The tree cross-kill / frame-roll stream comes from the caller (`:56871`,
/// a03-P6-2): the biome cells thread the phase `genRand` here instead of
/// re-seeding from `world.seed`; conversion types 12-20 are outside the C#
/// `num` paint gate (`:56870`).
fn actually_convert_tile_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    active: bool,
    new_kind: u16,
    rng: &mut UnifiedRandom,
) {
    actually_convert_tile_inner_rng(world, x, y, kind, active, new_kind, false, rng);
}

/// The conversion-type 1/4 flavor form of [`actually_convert_tile_rng`]:
/// `Convert_ActuallyConvertTile`'s `RainbowSandAndBlackSandWalls` paint reset
/// (`:56873-56877`) applies because types 1/2/4 are in the `num` gate
/// (`:56870`) — A06-0042.
fn actually_convert_tile_flavor_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    active: bool,
    new_kind: u16,
    rng: &mut UnifiedRandom,
) {
    actually_convert_tile_inner_rng(world, x, y, kind, active, new_kind, true, rng);
}

#[allow(clippy::too_many_arguments)]
fn actually_convert_tile_inner_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    active: bool,
    new_kind: u16,
    paint_reset: bool,
    rng: &mut UnifiedRandom,
) {
    if active && kind != new_kind {
        try_kill_invalid_tree_above(world, x, y, new_kind, rng);
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = new_kind;
        }
        if paint_reset {
            // `:56873-56877` — paintTile(x, y, 0) + paintCoatTile(x, y, 0).
            reset_converted_tile_paint(world, x, y, Some(rng));
        }
        square_tile_frame_convert(world, x, y, Some(rng));
    }
}

/// `GERunner`'s wall arms (`:77241-77255`): the grass-wall family
/// {63, 65, 66, 68, 69, 81} → the hallowed grass wall 70, the hardened-sand
/// wall 216 → 219, the sandstone wall 187 → 222, the ebonstone/crimstone
/// walls 3/83 → the hallowed stone wall 28. (The pre-tail port carried only
/// the 187/3/83 slice; the family arms landed with the GERunner rewrite.)
pub(crate) fn convert_wall_hallow(wall: u16) -> Option<u16> {
    Some(match wall {
        63 | 65 | 66 | 68 | 69 | 81 => 70,
        216 => 219,
        187 => 222,
        3 | 83 => 28,
        _ => return None,
    })
}

/// `GERunner`'s crimson wall arms (`:77322-77367`): the grass-wall family
/// {63, 65, 66, 68} → the crimson grass wall 81, the hardened-sand wall
/// 216 → 218, the sandstone wall 187 → 221.
pub(crate) fn convert_wall_crimson(wall: u16) -> Option<u16> {
    Some(match wall {
        63 | 65 | 66 | 68 => 81,
        216 => 218,
        187 => 221,
        _ => return None,
    })
}

/// `GERunner`'s corruption wall arms (`:77382-77426`): the grass-wall family
/// {63, 65, 66, 68} → the ebonstone/grass wall 69, the hardened-sand wall
/// 216 → 217, the sandstone wall 187 → 220.
pub(crate) fn convert_wall_corruption(wall: u16) -> Option<u16> {
    Some(match wall {
        63 | 65 | 66 | 68 => 69,
        216 => 217,
        187 => 220,
        _ => return None,
    })
}

/// `GERunner`'s crimson tile ladder (`:77322-77367`).
pub(crate) fn convert_tile_crimson(kind: u16) -> Option<u16> {
    Some(match kind {
        60 | 661 => 662,
        2 | 109 => 199,
        1 | 117 => 203,
        53 | 123 | 116 => 234,
        161 | 164 => 200,
        396 => 401,
        397 => 399,
        _ => return None,
    })
}

/// `GERunner`'s corruption tile ladder (`:77382-77426`).
pub(crate) fn convert_tile_corruption(kind: u16) -> Option<u16> {
    Some(match kind {
        60 | 662 => 661,
        2 | 109 => 23,
        1 | 117 => 25,
        53 | 123 | 116 => 112,
        161 | 164 => 163,
        396 => 400,
        397 => 398,
        _ => return None,
    })
}

/// `WorldGen.GERunner` (`WorldGen.cs:77155-77445`): the V-shaped strip
/// walker, verbatim. The shimmer pre-scan (`:77177-77192`) counts the
/// active shimmer 225 tiles in the 20-margin box — over 200000 the `flag`
/// arms convert the shimmer/honey family too. The disc radius
/// `num2 = (int)(Next(200, 250) · maxTilesX/4200)` (`:77193-77196`), the
/// position starts at `(i, j)` and the velocity at the two
/// `Next(-10, 11) · 0.1` draws UNLESS a speed was passed (`:77200-77207`).
/// Each step converts the Manhattan disc (the per-cell
/// `Next(-10, 11) · 0.015` rim wobble, `:77235`), then drifts
/// `vx += Next(-10, 11) · 0.05` clamped to `speedX ± 1` (`:77430-77439`);
/// the walk ends when the position leaves the `±num2` band around the world
/// (`:77440-77443`).
///
/// `Skyblock.lowTiles`' early-return (`:77173-77176`) rides
/// `World::skyblock_low_tiles` (the f24 runtime twin), so a low-tile
/// skyblock world skips the runner entirely. The per-conversion
/// `SquareTileFrame` (`:77256` etc.) is tile-only with the default
/// `resetFrame: true`, so the port calls `framing::reframe_tiles_area`
/// (never the wall half).
pub fn gerunner(
    world: &mut World,
    i: i32,
    j: i32,
    speed_x: f64,
    speed_y: f64,
    good: bool,
    corruption: bool,
    rng: &mut UnifiedRandom,
) {
    // `:77173-77176` — the skyblock low-tiles early-return.
    if world.skyblock_low_tiles {
        return;
    }
    // The shimmer pre-scan (`:77177-77192`).
    let mut shimmer_count = 0;
    for k in 20..world.width - 20 {
        for l in 20..world.height - 20 {
            if world.tile(k, l).is_some_and(|t| t.active() && t.kind == 225) {
                shimmer_count += 1;
            }
        }
    }
    let flag = shimmer_count > 200000;
    // `:77193-77207`.
    let num2 = (rng.next_range(200, 250) as f64 * (world.width as f64 / 4200.0)) as i32;
    let num3 = num2 as f64;
    let (mut px, mut py) = (i as f64, j as f64);
    let (mut vx, mut vy) = (
        rng.next_range(-10, 11) as f64 * 0.1,
        rng.next_range(-10, 11) as f64 * 0.1,
    );
    if speed_x != 0.0 || speed_y != 0.0 {
        vx = speed_x;
        vy = speed_y;
    }
    loop {
        // The clamped box (`:77211-77230`).
        let x0 = ((px - num3 * 0.5) as i32).max(0);
        let x1 = ((px + num3 * 0.5) as i32).min(world.width);
        let y0 = ((py - num3 * 0.5) as i32).max(0);
        let y1 = ((py + num3 * 0.5) as i32).min(world.height - 5);
        for m in x0..x1 {
            for n in y0..y1 {
                // The Manhattan gate with the per-cell wobble draw
                // (`:77235`) — the draw happens for EVERY box cell.
                let manhattan = (m as f64 - px).abs() + (n as f64 - py).abs();
                let wobble = 1.0 + rng.next_range(-10, 11) as f64 * 0.015;
                if manhattan >= num2 as f64 * 0.5 * wobble {
                    continue;
                }
                let Some(t) = world.tile(m, n) else {
                    continue;
                };
                let (kind, wall) = (t.kind, t.wall);
                if good {
                    // The hallow wall ladder (`:77241-77255`).
                    let new_wall = convert_wall_hallow(wall);
                    if let Some(w) = new_wall {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.wall = w;
                        }
                    }
                    // The hallow tile ladder (`:77257-77307`).
                    let new_kind = if flag && kind == 225 {
                        Some(117)
                    } else if flag && kind == 230 {
                        Some(402)
                    } else {
                        convert_tile_hallow(kind)
                    };
                    if let Some(k) = new_kind {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.kind = k;
                        }
                        square_tile_frame_convert(world, m, n, Some(rng));
                    }
                } else if !corruption {
                    // The crimson ladder (`:77322-77367`).
                    let new_wall = convert_wall_crimson(wall);
                    if let Some(w) = new_wall {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.wall = w;
                        }
                    }
                    let new_kind = if flag && kind == 225 {
                        Some(203)
                    } else if flag && kind == 230 {
                        Some(399)
                    } else {
                        convert_tile_crimson(kind)
                    };
                    if let Some(k) = new_kind {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.kind = k;
                        }
                        square_tile_frame_convert(world, m, n, Some(rng));
                    }
                } else {
                    // The corruption ladder (`:77382-77426`).
                    let new_wall = convert_wall_corruption(wall);
                    if let Some(w) = new_wall {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.wall = w;
                        }
                    }
                    let new_kind = if flag && kind == 225 {
                        Some(25)
                    } else if flag && kind == 230 {
                        Some(398)
                    } else {
                        convert_tile_corruption(kind)
                    };
                    if let Some(k) = new_kind {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.kind = k;
                        }
                        square_tile_frame_convert(world, m, n, Some(rng));
                    }
                }
            }
        }
        // The drift + clamp (`:77430-77439`).
        px += vx;
        py += vy;
        vx += rng.next_range(-10, 11) as f64 * 0.05;
        if vx > speed_x + 1.0 {
            vx = speed_x + 1.0;
        }
        if vx < speed_x - 1.0 {
            vx = speed_x - 1.0;
        }
        // The exit band (`:77440-77443`).
        if px < -(num2 as f64)
            || py < -(num2 as f64)
            || px > (world.width + num2) as f64
            || py > (world.height + num2) as f64
        {
            break;
        }
    }
}

/// `WorldGen.initializeHardMode` (`WorldGen.cs:31879-32009`), verbatim:
/// the three head draws (`Next(300, 400)`, `Next(200, 300)`, `Next(2)`), the
/// dungeon-side anchor bias, the remix hallow band / the two `GERunner` V
/// arms (skipped on the `dualDungeons` seeds), then the moss-wall tail.
///
/// W4-g69 retire sweep: the evil flavour is `WorldGen.crimson` read LIVE
/// inside `GERunner` (`WorldGen.cs:77308`) — the port reads `world.crimson`
/// (the persisted/UI-picked field) instead of the old `corruption` bool the
/// callers re-derived from the seed's high bit (the `roll_crimson` stand-in,
/// which ignored the UI pick and the drunk dawn flip).
pub fn initialize_hard_mode(world: &mut World, rng: &mut UnifiedRandom) {
    // `flag = !dualDungeonsSeed` (`:31885-31889`): the dual-dungeon seeds
    // skip the V runners (and the remix band) entirely.
    let runners = !world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    // The head draws (`:31890-31900`), verbatim order: num, num2, the flip.
    let num = rng.next_range(300, 400) as f64 * 0.001;
    let num2 = rng.next_range(200, 300) as f64 * 0.001;
    let width = world.width as f64;
    let (mut num3, mut num4, mut num5) = (
        (width * num) as i32,
        (width * (1.0 - num)) as i32,
        1i32,
    );
    if rng.next_max(2) == 0 {
        num4 = (width * num) as i32;
        num3 = (width * (1.0 - num)) as i32;
        num5 = -1;
    }
    // The dungeon-side bias (`:31901-31924`): num6 = -1 when the dungeon sits
    // left of the middle, +1 otherwise; the dungeon-OPPOSITE anchor takes the
    // num2 fraction.
    let mut num6 = 1;
    if world.dungeon_x < world.width / 2 {
        num6 = -1;
    }
    if num6 < 0 {
        if num4 < num3 {
            num4 = (width * num2) as i32;
        } else {
            num3 = (width * num2) as i32;
        }
    } else if num4 > num3 {
        num4 = (width * (1.0 - num2)) as i32;
    } else {
        num3 = (width * (1.0 - num2)) as i32;
    }
    let corruption = !world.crimson;
    if runners {
        if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
            // The remix hallow band (`:31927-31964`): the dungeon-OPPOSITE
            // edge takes `width/7` full hallow columns, the `width/14` band
            // beside it only hallows its crimson/corrupt cells. Each column's
            // start is jittered by `Next(-1, 2)` off the surface.
            let band = world.width / 7;
            let half = world.width / 14;
            let surface = world.world_surface as i32;
            let bottom = world.height - 10;
            if world.dungeon_x < world.width / 2 {
                for i in (world.width - band - half)..world.width {
                    let start = surface + rng.next_range(-1, 2);
                    for j in start..bottom {
                        let hallow_direct = i > world.width - band;
                        let recruit = !hallow_direct
                            && world.tile(i, j).is_some_and(|t| {
                                crate::tiledata::SET_CRIMSON.has(t.kind)
                                    || crate::tiledata::SET_CORRUPT.has(t.kind)
                            });
                        if hallow_direct || recruit {
                            convert_cell_flavor_rng(
                                world,
                                i,
                                j,
                                ConversionFlavor::Hallow,
                                true,
                                rng,
                            );
                        }
                    }
                }
            } else {
                for k in 0..(band + half) {
                    let start = surface + rng.next_range(-1, 2);
                    for l in start..bottom {
                        let hallow_direct = k < band;
                        let recruit = !hallow_direct
                            && world.tile(k, l).is_some_and(|t| {
                                crate::tiledata::SET_CRIMSON.has(t.kind)
                                    || crate::tiledata::SET_CORRUPT.has(t.kind)
                            });
                        if hallow_direct || recruit {
                            convert_cell_flavor_rng(
                                world,
                                k,
                                l,
                                ConversionFlavor::Hallow,
                                true,
                                rng,
                            );
                        }
                    }
                }
            }
        } else {
            // `GERunner`'s two arms (`:31968-31969`): the hallow runner east
            // of the middle, the evil runner west, both `num5`-signed.
            gerunner(world, num3, 0, 3.0 * num5 as f64, 5.0, true, corruption, rng);
            gerunner(world, num4, 0, -3.0 * num5 as f64, 5.0, false, corruption, rng);
        }
    }
    // The moss-wall tail (`:31972-32008`, W4-d103 P5).
    hardmode_moss_walls(world, rng);
}

/// `initializeHardMode`'s moss-wall tail (`WorldGen.cs:31972-32008`):
/// `(int)(25 · maxTilesX/4200)` wall-ring placements. Each attempt draws a
/// `RandomWorldPoint(worldSurface − 100, 1, 190, 1)` (the `worldSurface <=
/// 100` arm uses top 20, `:31982`); a crimson/corrupt/hallowed floor tile
/// with air above rolls the unsafe-wall family (`192 + Next(4)` crimson,
/// `188 + Next(4)` corrupt, `200 + Next(4)` hallow, `:31986-31997`), then
/// floods the pocket above through `ShapeFloodFill(1000)` carrying
/// `IsNotSolid → OnlyWalls(the 31-wall natural set) → Blank.Output`
/// (`:32000`). A drained pocket over 50 cells takes the wall ring
/// (`OuterOutline(useDiagonals, useInterior)` + `PlaceWall`, `:32003`);
/// every 15000th failed attempt burns one placement (`:31978-31981`).
///
/// The shape/action framework is ported inline (the `wall_variety.rs`
/// precedent): the `OnlyWalls` list verbatim (the duplicated 71 kept), the
/// `PlaceWall` `SquareWallFrame` self + 4 neighbours per written cell on the
/// pass `genRand` (the `wall_variety.rs::place_wall_skip` precedent).
fn hardmode_moss_walls(world: &mut World, rng: &mut UnifiedRandom) {
    let mut num9 = (25.0 * (world.width as f64 / 4200.0)) as i32;
    let mut shape = MossShape::default();
    let mut num10 = 0;
    while num9 > 0 {
        num10 += 1;
        if num10 % 15000 == 0 {
            num9 -= 1;
        }
        // `RandomWorldPoint` (`:27111-27114`): X first, then Y.
        let top = if world.world_surface > 100.0 {
            world.world_surface as i32 - 100
        } else {
            20
        };
        let px = rng.next_range(1, world.width - 1);
        let py = rng.next_range(top, world.height - 190);
        let Some(tile) = world.tile(px, py) else {
            continue;
        };
        let kind = tile.kind;
        let mut num11: u16 = 0;
        if crate::tiledata::SET_CRIMSON.has(kind) {
            num11 = 192 + rng.next_max(4) as u16;
        } else if crate::tiledata::SET_CORRUPT.has(kind) {
            num11 = 188 + rng.next_max(4) as u16;
        } else if crate::tiledata::SET_HALLOW.has(kind) {
            num11 = 200 + rng.next_max(4) as u16;
        }
        let above_active = world.tile(px, py - 1).is_some_and(|t| t.active());
        if tile.active() && num11 != 0 && !above_active {
            let flag2 = moss_pocket_fill(world, (px, py - 1), &mut shape);
            if shape.count() > 50 && flag2 {
                moss_outline_place(world, (px, py), &shape, num11, rng);
                num9 -= 1;
            }
            shape.clear();
        }
    }
}

/// The `OnlyWalls` list of the hardmode moss chain (`WorldGen.cs:32000`) —
/// the natural unsafe-wall families; the duplicated 71 is the C#'s own.
const MOSS_POCKET_WALLS: [u16; 31] = [
    0, 54, 55, 56, 57, 58, 59, 61, 185, 212, 213, 214, 215, 2, 196, 197, 198, 199, 15, 40, 71,
    64, 204, 205, 206, 207, 208, 209, 210, 211, 71,
];

/// `ShapeData` (`ShapeData.cs:9-114`) — the relative cell set, insertion
/// order beside the membership set (the `wall_variety.rs` precedent).
#[derive(Default)]
struct MossShape {
    points: Vec<(i32, i32)>,
    set: std::collections::HashSet<(i32, i32)>,
}

impl MossShape {
    fn add(&mut self, x: i32, y: i32) {
        if self.set.insert((x, y)) {
            self.points.push((x, y));
        }
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        self.set.contains(&(x, y))
    }
    fn count(&self) -> usize {
        self.set.len()
    }
    fn clear(&mut self) {
        self.points.clear();
        self.set.clear();
    }
}

/// `ShapeFloodFill(1000)` (`ShapeFloodFill.cs:17-58`) carrying
/// `Chain(IsNotSolid, OnlyWalls(MOSS_POCKET_WALLS), Blank.Output(shape))`
/// (`WorldGen.cs:32000`): a cell passes only when it is not solid-or-sloped
/// AND its wall is in the natural set; a pass records the relative cell and
/// enqueues the 4 neighbours (the 1-tile border guards). Returns the C#
/// `queue.Count == 0` after the drain loop — true only when the pocket
/// drained within the 1000-action budget.
fn moss_pocket_fill(world: &World, origin: (i32, i32), shape: &mut MossShape) -> bool {
    use std::collections::{HashSet, VecDeque};
    let (ox, oy) = origin;
    let mut queue: VecDeque<(i32, i32)> = VecDeque::new();
    let mut visited: HashSet<(i32, i32)> = HashSet::new();
    queue.push_back(origin);
    let mut num = 1000;
    while !queue.is_empty() && num > 0 {
        let (x, y) = queue.pop_front().unwrap();
        if visited.contains(&(x, y)) {
            continue;
        }
        // `Modifiers.IsNotSolid` (`Modifiers.cs:563-573`) — inactive or not
        // solid-or-sloped (`WorldGen.SolidOrSlopedTile`, `WorldGen.cs:70745-70770`:
        // tileSolid, not tileSolidTop, not wired-inactive; slopes/half-bricks pass).
        let not_solid = !world.tile(x, y).is_some_and(|t| {
            t.active()
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
                && (t.flags & crate::tile::FLAG_INACTIVE) == 0
        });
        // `Modifiers.OnlyWalls` (`Modifiers.cs:220-230`).
        let wall_ok = world
            .tile(x, y)
            .is_some_and(|t| MOSS_POCKET_WALLS.contains(&t.wall));
        if !not_solid || !wall_ok {
            continue;
        }
        shape.add(x - ox, y - oy);
        visited.insert((x, y));
        num -= 1;
        if x + 1 < world.width - 1 {
            queue.push_back((x + 1, y));
        }
        if x - 1 >= 1 {
            queue.push_back((x - 1, y));
        }
        if y + 1 < world.height - 1 {
            queue.push_back((x, y + 1));
        }
        if y - 1 >= 1 {
            queue.push_back((x, y - 1));
        }
    }
    // The drain loop (`:48-57`).
    while let Some(item) = queue.pop_front() {
        if !visited.contains(&item) {
            queue.push_front(item);
            break;
        }
    }
    queue.is_empty()
}

/// `ModShapes.OuterOutline(shape, useDiagonals: true, useInterior: true)` +
/// `Actions.PlaceWall(num11)` (`WorldGen.cs:32003`, `ModShapes.cs:43-61`):
/// every recorded cell plus its 8-neighbour ring cells NOT in the set, in
/// discovery order. The origin is the FLOOR cell while the data was
/// recorded relative to the air cell above — the ring lands one row lower,
/// verbatim. `Actions.PlaceWall`'s `SquareWallFrame` self + 4 neighbours
/// (`Actions.cs:536-547`) runs per written cell as five 3×3
/// `framing::reframe_walls_area_with_rng` calls with the centre reset roll,
/// on the pass `genRand` (the `wall_variety.rs::place_wall_skip` precedent).
fn moss_outline_place(
    world: &mut World,
    origin: (i32, i32),
    shape: &MossShape,
    wall: u16,
    rng: &mut UnifiedRandom,
) {
    const OFFSETS: [(i32, i32); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ];
    fn place(world: &mut World, x: i32, y: i32, wall: u16, rng: &mut UnifiedRandom) {
        if let Some(t) = world.tile_mut(x, y) {
            t.wall = wall;
        }
        crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, rng);
        crate::framing::reframe_walls_area_with_rng(world, x + 1, y, 1, true, rng);
        crate::framing::reframe_walls_area_with_rng(world, x - 1, y, 1, true, rng);
        crate::framing::reframe_walls_area_with_rng(world, x, y - 1, 1, true, rng);
        crate::framing::reframe_walls_area_with_rng(world, x, y + 1, 1, true, rng);
    }
    let (ox, oy) = origin;
    for &(dx, dy) in &shape.points {
        place(world, ox + dx, oy + dy, wall, rng);
        for (px, py) in OFFSETS {
            if !shape.contains(dx + px, dy + py) {
                place(world, ox + dx + px, oy + dy + py, wall, rng);
            }
        }
    }
}

#[cfg(test)]
mod runner_tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        let mut w = World::new("t".into(), 800, 600);
        w.rock_layer = 300.0;
        // The ground band: the grass over the stone.
        for x in 0..800 {
            for y in 300..340 {
                put(&mut w, x, y, if y == 300 { 2 } else { 1 });
            }
            for y in 340..600 {
                put(&mut w, x, y, 1);
            }
        }
        w
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_hallow_map_is_verbatim() {
        // `GERunner`'s good arms (`WorldGen.cs:77239-77307`): the hallowed
        // grass 109, the pearlstone 117, the hallowed sand 116, the
        // hallowed ice 164, 403, 402 — and the purify arm (661/662 → 60).
        assert_eq!(convert_tile_hallow(2), Some(109));
        assert_eq!(convert_tile_hallow(1), Some(117));
        assert_eq!(convert_tile_hallow(25), Some(117));
        assert_eq!(convert_tile_hallow(203), Some(117));
        assert_eq!(convert_tile_hallow(53), Some(116));
        assert_eq!(convert_tile_hallow(112), Some(116));
        assert_eq!(convert_tile_hallow(234), Some(116));
        assert_eq!(convert_tile_hallow(161), Some(164));
        assert_eq!(convert_tile_hallow(163), Some(164));
        assert_eq!(convert_tile_hallow(396), Some(403));
        assert_eq!(convert_tile_hallow(397), Some(402));
        assert_eq!(convert_tile_hallow(23), Some(109));
        assert_eq!(convert_tile_hallow(199), Some(109));
        assert_eq!(convert_tile_hallow(661), Some(60), "the purify arm");
        assert_eq!(convert_tile_hallow(662), Some(60));
        assert_eq!(convert_tile_hallow(211), None);
        // The walls (`:77241-77255`): the grass family → 70, 216 → 219,
        // 187 → 222, 3/83 → 28.
        assert_eq!(convert_wall_hallow(63), Some(70));
        assert_eq!(convert_wall_hallow(69), Some(70));
        assert_eq!(convert_wall_hallow(81), Some(70));
        assert_eq!(convert_wall_hallow(216), Some(219));
        assert_eq!(convert_wall_hallow(187), Some(222));
        assert_eq!(convert_wall_hallow(3), Some(28));
        assert_eq!(convert_wall_hallow(83), Some(28));
    }

    /// The `GERunner` good arms through the executed walker itself (c29063):
    /// one source cell at the runner's start maps to its C# target
    /// (`WorldGen.cs:77241-77307`), wall ladder and tile ladder alike.
    #[test]
    fn the_gerunner_single_cell_ladders_are_verbatim() {
        let run = |kind: u16, wall: u16| {
            let mut w = World::new("t".into(), 60, 120);
            let i = w.index(30, 30);
            w.tiles[i] = Tile {
                kind,
                wall,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            let mut rng = UnifiedRandom::new(1);
            gerunner(&mut w, 30, 30, 3.0, 5.0, true, false, &mut rng);
            let t = w.tile(30, 30).unwrap();
            (t.kind, t.wall)
        };
        for (src, dst) in [
            (2u16, 109u16),
            (1, 117),
            (25, 117),
            (203, 117),
            (53, 116),
            (123, 116),
            (112, 116),
            (234, 116),
            (661, 60),
            (662, 60),
            (23, 109),
            (199, 109),
            (161, 164),
            (163, 164),
            (200, 164),
            (396, 403),
            (397, 402),
        ] {
            assert_eq!(run(src, 0).0, dst, "gerunner kind {src}");
        }
        for (src, dst) in [
            (63u16, 70u16),
            (65, 70),
            (66, 70),
            (68, 70),
            (69, 70),
            (81, 70),
            (216, 219),
            (187, 222),
            (3, 28),
            (83, 28),
        ] {
            assert_eq!(run(0, src).1, dst, "gerunner wall {src}");
        }
    }

    #[test]
    fn the_gerunner_carves_the_v_strip() {
        let mut w = world();
        let mut rng = UnifiedRandom::new(9);
        gerunner(&mut w, 400, 0, 2.0, 5.0, true, false, &mut rng);
        // The strip: the hallowed grass/pearlstone along the V from the
        // sky to the bottom.
        let hallowed = w
            .tiles
            .iter()
            .filter(|t| t.active() && matches!(t.kind, 109 | 117))
            .count();
        assert!(hallowed > 300, "the hallowed tiles ({hallowed})");
        // The V spans the ground band's full depth: the hallowed tiles at
        // the top (300-340) and at the bottom (560-599) of the band.
        let top = (300..340).any(|y| {
            (0..800).any(|x| {
                w.tile(x, y)
                    .is_some_and(|t| t.active() && matches!(t.kind, 109 | 117))
            })
        });
        let bottom = (560..600).any(|y| {
            (0..800).any(|x| {
                w.tile(x, y)
                    .is_some_and(|t| t.active() && matches!(t.kind, 109 | 117))
            })
        });
        assert!(top, "the V top");
        assert!(bottom, "the V bottom");
    }

    #[test]
    fn the_evil_runner_uses_the_flavour() {
        // The evil runner with the corruption: the grass → the corrupt
        // grass 23, the stone → the ebonstone 25.
        let mut w = world();
        let mut rng = UnifiedRandom::new(10);
        gerunner(&mut w, 400, 0, -2.0, 5.0, false, true, &mut rng);
        let corrupt = w
            .tiles
            .iter()
            .filter(|t| t.active() && matches!(t.kind, 23 | 25))
            .count();
        assert!(corrupt > 300, "the corrupted tiles ({corrupt})");
    }

    #[test]
    fn initialize_hard_mode_runs_both_runners() {
        // The corruption world (the crimson world swaps the evil kinds).
        let mut w = world();
        w.crimson = false;
        let mut rng = UnifiedRandom::new(11);
        initialize_hard_mode(&mut w, &mut rng);
        let hallowed = w
            .tiles
            .iter()
            .filter(|t| t.active() && matches!(t.kind, 109 | 117 | 116 | 164))
            .count();
        let corrupt = w
            .tiles
            .iter()
            .filter(|t| t.active() && matches!(t.kind, 23 | 25 | 112))
            .count();
        assert!(hallowed > 200, "the hallow V ({hallowed})");
        assert!(corrupt > 200, "the evil V ({corrupt})");
        // The crimson world: the evil kinds swap (199/203/234).
        let mut w2 = world();
        w2.crimson = true;
        let mut rng = UnifiedRandom::new(11);
        initialize_hard_mode(&mut w2, &mut rng);
        let crimson = w2
            .tiles
            .iter()
            .filter(|t| t.active() && matches!(t.kind, 199 | 203 | 234))
            .count();
        assert!(crimson > 200, "the crimson V ({crimson})");
    }

    /// W4-d103 tail (P2): `initializeHardMode`'s head draws
    /// (`WorldGen.cs:31890-31900`) — `Next(300, 400)`, `Next(200, 300)`,
    /// `Next(2)` — precede the runners' draws. The mirror consumes exactly
    /// the three head draws, then a twin world runs ONLY the two GERunner
    /// calls from that state: equal streams prove the head drew exactly
    /// three words in the cited order (the runners are deterministic given
    /// the same anchors, which the twin re-derives from the same draws).
    #[test]
    fn w4_d103_p2_the_hardmode_head_draws_three_before_the_runners() {
        let mut w = World::new("t".into(), 60, 60);
        w.dungeon_x = 45; // the right side: num6 = +1
        let mut rng = UnifiedRandom::new(7);
        initialize_hard_mode(&mut w, &mut rng);
        // The three head draws, verbatim order, then the anchor maths.
        let mut mirror = UnifiedRandom::new(7);
        let num = mirror.next_range(300, 400) as f64 * 0.001;
        let num2 = mirror.next_range(200, 300) as f64 * 0.001;
        let width = 60.0;
        let (mut num3, mut num4, mut num5) =
            ((width * num) as i32, (width * (1.0 - num)) as i32, 1);
        if mirror.next_max(2) == 0 {
            num4 = (width * num) as i32;
            num3 = (width * (1.0 - num)) as i32;
            num5 = -1;
        }
        // num6 = +1 (dungeon right): the `else if num4 > num3` arm.
        if num4 > num3 {
            num4 = (width * (1.0 - num2)) as i32;
        } else {
            num3 = (width * (1.0 - num2)) as i32;
        }
        // The runners from the post-head state.
        let mut twin = World::new("t".into(), 60, 60);
        twin.dungeon_x = 45;
        gerunner(&mut twin, num3, 0, 3.0 * num5 as f64, 5.0, true, true, &mut mirror);
        gerunner(&mut twin, num4, 0, -3.0 * num5 as f64, 5.0, false, true, &mut mirror);
        assert_eq!(rng, mirror, "exactly the three head draws + the runners");
        assert_eq!(w.tiles, twin.tiles, "the same conversions landed");
    }

    /// W4-d103 tail (P2): the dungeon-side bias (`:31901-31924`) — a LEFT
    /// dungeon pulls the dungeon-opposite anchor to the `num2` fraction.
    /// The two worlds differ ONLY in `dungeon_x`; the head draws are the
    /// same stream prefix, so the divergence proves the bias reads it.
    #[test]
    fn w4_d103_p2_the_dungeon_side_biases_the_anchors() {
        let mut left = world();
        left.dungeon_x = 100; // < 400: num6 = -1
        let mut right = world();
        right.dungeon_x = 700; // >= 400: num6 = +1
        let mut rng_a = UnifiedRandom::new(21);
        let mut rng_b = UnifiedRandom::new(21);
        initialize_hard_mode(&mut left, &mut rng_a);
        initialize_hard_mode(&mut right, &mut rng_b);
        assert_ne!(
            left.tiles, right.tiles,
            "the dungeon side moves the V anchors"
        );
        // Exact pin (audit a03-P8-5): replay the head draws and assert each
        // world's TILE KINDS equal a twin run from the derived anchors
        // (`WorldGen.cs:31890-31924`). The moss-wall tail only writes walls,
        // so the kind vectors must match byte for byte.
        let width = 800.0f64;
        let run_twin = |dungeon_left: bool| {
            let mut mirror = UnifiedRandom::new(21);
            let num = mirror.next_range(300, 400) as f64 * 0.001;
            let num2 = mirror.next_range(200, 300) as f64 * 0.001;
            let (mut n3, mut n4, mut n5) =
                ((width * num) as i32, (width * (1.0 - num)) as i32, 1i32);
            if mirror.next_max(2) == 0 {
                n4 = (width * num) as i32;
                n3 = (width * (1.0 - num)) as i32;
                n5 = -1;
            }
            if dungeon_left {
                if n4 < n3 {
                    n4 = (width * num2) as i32;
                } else {
                    n3 = (width * num2) as i32;
                }
            } else if n4 > n3 {
                n4 = (width * (1.0 - num2)) as i32;
            } else {
                n3 = (width * (1.0 - num2)) as i32;
            }
            let mut twin = world();
            gerunner(&mut twin, n3, 0, 3.0 * n5 as f64, 5.0, true, true, &mut mirror);
            gerunner(&mut twin, n4, 0, -3.0 * n5 as f64, 5.0, false, true, &mut mirror);
            twin
        };
        let kinds = |w: &World| w.tiles.iter().map(|t| t.kind).collect::<Vec<u16>>();
        assert_eq!(kinds(&left), kinds(&run_twin(true)), "the left anchors");
        assert_eq!(kinds(&right), kinds(&run_twin(false)), "the right anchors");
    }

    /// W4-d103 tail (P3): the remix arm (`:31927-31964`) paints the hallow
    /// band on the dungeon-opposite edge — a RIGHT dungeon puts the band
    /// on the LEFT `width/7 + width/14` columns, each column's start
    /// jittered by `Next(-1, 2)`.
    #[test]
    fn w4_d103_p3_the_remix_band_hallows_the_opposite_edge() {
        let mut w = world();
        w.seeds = crate::seeds::SeedFlags::none();
        w.seeds.insert(crate::seeds::SeedFlags::REMIX);
        w.dungeon_x = 700; // the right side: the band lands left
        let mut rng = UnifiedRandom::new(5);
        initialize_hard_mode(&mut w, &mut rng);
        // The left band (0..width/7 = 0..114) carries hallowed stone.
        let left_hallow = (0..114).any(|x| {
            (300..590).any(|y| {
                w.tile(x, y)
                    .is_some_and(|t| t.active() && matches!(t.kind, 109 | 117))
            })
        });
        assert!(left_hallow, "the remix hallow band on the left edge");
        // The far right (past width - width/7 - width/14) stays untouched
        // by the band arm (no evil tiles there to recruit).
        let right_hallow = (700..800).any(|x| {
            (300..590).any(|y| {
                w.tile(x, y)
                    .is_some_and(|t| t.active() && matches!(t.kind, 109 | 117))
            })
        });
        assert!(!right_hallow, "the band stays on the dungeon-opposite edge");
    }

    /// Audit a03-P8-5: the LEFT-dungeon remix case (`WorldGen.cs:31931-31947`,
    /// the `dungeonX < maxTilesX / 2` branch) — the band lands on the RIGHT
    /// `width/7 + width/14` columns, mirroring the right-dungeon test above.
    #[test]
    fn w4_d103_p3_the_remix_band_hallows_the_right_edge_for_a_left_dungeon() {
        let mut w = world();
        w.seeds = crate::seeds::SeedFlags::none();
        w.seeds.insert(crate::seeds::SeedFlags::REMIX);
        w.dungeon_x = 100; // the left side: the band lands right
        let mut rng = UnifiedRandom::new(5);
        initialize_hard_mode(&mut w, &mut rng);
        // The right band starts at width - width/7 - width/14 = 629; the
        // direct-hallow columns are i > width - width/7 = 686.
        let right_hallow = (690..800).any(|x| {
            (300..590).any(|y| {
                w.tile(x, y)
                    .is_some_and(|t| t.active() && matches!(t.kind, 109 | 117))
            })
        });
        assert!(right_hallow, "the remix hallow band on the right edge");
        // The left edge (0..629) is outside the band arm.
        let left_hallow = (0..629).any(|x| {
            (300..590).any(|y| {
                w.tile(x, y)
                    .is_some_and(|t| t.active() && matches!(t.kind, 109 | 117))
            })
        });
        assert!(!left_hallow, "the band stays on the dungeon-opposite edge");
    }

    /// W4-d103 tail (P2): the dual-dungeons seed skips the V runners
    /// (`:31885-31889`) — the head still draws, the tiles stay untouched.
    #[test]
    fn w4_d103_p2_dual_dungeons_skips_the_runners() {
        let mut w = world();
        w.micro_seeds = crate::seeds::MicroSeedFlags::from(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let before = w.tiles.clone();
        let mut rng = UnifiedRandom::new(3);
        let pristine = rng.clone();
        initialize_hard_mode(&mut w, &mut rng);
        assert_eq!(w.tiles, before, "no V conversions");
        assert_ne!(rng, pristine, "the head still drew");
    }

    /// W4-d103 tail (P5): the moss-wall tail (`:31972-32008`) — a corrupt
    /// floor tile with a drained wall-0 pocket above takes the 188-191
    /// unsafe-wall ring (the outline lands one row lower than the pocket,
    /// the floor-cell origin quirk). The fixture: a stone ceiling at row
    /// 180, stone dividers every 10 columns, the corrupt floor at row 198 —
    /// each 10x17 air pocket (>50 cells) drains within the 1000 budget, and
    /// EVERY non-divider floor column qualifies, so the drawn point lands
    /// one within the 15000-attempt burn budget.
    #[test]
    fn w4_d103_p5_the_moss_wall_ring_paints_the_pocket_rim() {
        fn fixture() -> World {
            let mut w = World::new("t".into(), 200, 400);
            w.world_surface = 150.0;
            // The stone ground from row 198 down + the ceiling at 180.
            for x in 0..200 {
                for y in 198..400 {
                    put(&mut w, x, y, 1);
                }
                put(&mut w, x, 180, 1);
            }
            // The dividers every 10 columns (rows 181..197).
            for x in (0..200).step_by(10) {
                for y in 181..198 {
                    put(&mut w, x, y, 1);
                }
            }
            // The corrupt floor row.
            for x in 0..200 {
                put(&mut w, x, 198, 25);
            }
            w
        }
        let mut w = fixture();
        let mut rng = UnifiedRandom::new(17);
        hardmode_moss_walls(&mut w, &mut rng);
        // Some ring cell took a 188-191 wall (the placement point is drawn,
        // so the exact cell varies — the family is the assertion).
        let painted = w
            .tiles
            .iter()
            .filter(|t| (188..=191).contains(&t.wall))
            .count();
        assert!(painted > 0, "the corrupt unsafe-wall ring ({painted})");
        // a == b: the same seed replays byte-identical.
        let mut w2 = fixture();
        let mut rng2 = UnifiedRandom::new(17);
        hardmode_moss_walls(&mut w2, &mut rng2);
        assert_eq!(w.tiles, w2.tiles, "a == b");
        assert_eq!(rng, rng2, "a == b stream");
    }

    /// W4-d103 P5 / c29061: `Actions.PlaceWall` frames each written wall cell
    /// and its 4 neighbours (`Actions.cs:536-547`) — the `SquareWallFrame`
    /// reset rolls (`Framing.cs:388-396`) advance the pass stream.
    #[test]
    fn w4_d103_p5_the_moss_place_runs_the_place_wall_frames() {
        let mut w = World::new("t".into(), 60, 60);
        let mut shape = MossShape::default();
        shape.add(0, 0);
        let before = UnifiedRandom::new(7);
        let mut rng = UnifiedRandom::new(7);
        moss_outline_place(&mut w, (30, 30), &shape, 189, &mut rng);
        assert_eq!(w.tile(30, 30).unwrap().wall, 189, "the centre wall written");
        assert_ne!(
            rng, before,
            "the PlaceWall SquareWallFrame rolls advance the pass stream"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `hardUpdateWorld`'s first arm is the crystal shards (`:70367-70409`):
    /// a shard-capable stone below the rock layer grows tile 129 through
    /// `hard_update_world`, at the vanilla gates (the `Next(5)` roll, the
    /// radius-6 density).
    #[test]
    fn hard_update_world_grows_the_crystal_shards_first() {
        // 117 = Pearlstone (`CAN_GROW_CRYSTAL_SHARDS`), below the rock layer.
        let mut w = World::new("t".into(), 60, 120);
        w.rock_layer = 40.0;
        for x in 0..60 {
            for y in 20..120 {
                let i = w.index(x, y);
                w.tiles[i] = crate::tile::Tile {
                    kind: 117,
                    ..Default::default()
                };
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        // Air around the source so the 4-dir pick has somewhere to plant.
        for (dx, dy) in [(-1, 0), (1, 0), (0, 1)] {
            let i = w.index(30 + dx, 80 + dy);
            w.tiles[i] = crate::tile::Tile::default();
        }
        // Sweep seeds: over enough picks the 1/5 gate and the 4-dir roll land.
        let mut grew = 0;
        let mut runs = 0;
        for seed in 1u64..400 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            hard_update_world(&mut w, 30, 80, false, true, &mut rng);
            runs += 1;
            grew += w
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == 129)
                .count();
        }
        assert!(grew > 0, "the shard arm plants 129 ({grew} over {runs} picks)");
    }

    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        // Wide enough for the convert transcripts' x up to 452 (the signs
        // ran against a 400-wide fixture whose cells past 399 never existed).
        let mut w = World::new("t".into(), 800, 400);
        w.rock_layer = 200.0;
        w
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_convert_map_is_verbatim() {
        // `:55815-55890` (corruption) / `:55654-55729` (crimson): the corruption targets (the ebonstone 25, the
        // corrupt grass 23, the ebonsand 112, the purple ice 163, 398, 400)
        // and the crimson twins (203, 199, 234, 200, 399, 401).
        // The corruption (type 1): the ebonstone 25, the jungle grass 661
        // (`Conversion.JungleGrass` is the 661 arm, `:55861-55863`), the
        // corrupt grass 23, the ebonsand 112, the purple ice 163, 398, 400.
        // The crimson (type 4): the crimstone 203, the crimson grass 199,
        // the jungle grass 662, the crimsand 234, the red ice 200, 399, 401.
        assert_eq!(convert_tile(1, true), Some(25));
        assert_eq!(convert_tile(2, true), Some(23));
        assert_eq!(convert_tile(60, true), Some(661));
        assert_eq!(convert_tile(53, true), Some(112));
        assert_eq!(convert_tile(161, true), Some(163));
        assert_eq!(convert_tile(397, true), Some(398));
        assert_eq!(convert_tile(396, true), Some(400));
        assert_eq!(convert_tile(1, false), Some(203));
        assert_eq!(convert_tile(2, false), Some(199));
        assert_eq!(convert_tile(60, false), Some(662));
        assert_eq!(convert_tile(53, false), Some(234));
        assert_eq!(convert_tile(161, false), Some(200));
        assert_eq!(convert_tile(396, false), Some(401));
        assert_eq!(convert_tile(399, false), None, "the already-corrupt tile");
        // The walls (`:55816-55850` corruption / `:55655-55689` crimson): the
        // stone 1 → 3 / 83 — the C#'s chain has no dirt-wall row, so the old
        // natural-slice 2 → 69/193 pair was the deviation M5-SPREAD-2c
        // replaces (the dirt-wall arm lands on conversion types 0/7/11).
        assert_eq!(convert_wall(1, true), Some(3));
        assert_eq!(convert_wall(1, false), Some(83));
        assert_eq!(convert_wall(2, true), None);
        assert_eq!(convert_wall(2, false), None);
    }

    /// M5-SPREAD-2c: the extended conversion types' wall chains are the C#
    /// verbatim (`:56318+` purify type 11, `:55963+` snow, `:55917+` desert,
    /// `:55891+` glowing mushroom, `:56437+` corruption-II).
    #[test]
    fn m5_spread_2c_the_wall_chains_are_verbatim_across_the_types() {
        // Purify (7): the natural walls → 349, the sand/dirt family → 2, the
        // NewWall family → 212-215, the 262/274 switch.
        assert_eq!(growth_wall(1, 7), Some(349));
        // Wall 2 is the Dirt set's own target (`wall != 2` guard, `:56361`) —
        // the second dirt wall 16 converts.
        assert_eq!(growth_wall(2, 7), None);
        assert_eq!(growth_wall(16, 7), Some(2));
        assert_eq!(growth_wall(188, 7), Some(212));
        assert_eq!(growth_wall(262, 7), Some(61));
        assert_eq!(growth_wall(274, 7), Some(185));
        // Snow (6): the stone side → 71, the sand/dirt side → 40.
        assert_eq!(growth_wall(1, 6), Some(71));
        assert_eq!(growth_wall(2, 6), Some(40));
        // Desert (5): 187 / 216.
        assert_eq!(growth_wall(1, 5), Some(187));
        assert_eq!(growth_wall(2, 5), Some(216));
        // Glowing mushroom (3): the four mushroom-safe walls → 80.
        assert_eq!(growth_wall(15, 3), Some(80));
        assert_eq!(growth_wall(2, 3), None);
        // Corruption-II (12): the NewWall family → the corruption analog, else
        // any live non-ebonstone wall → 3.
        // The guards make the set's own members fall through to the ebonstone
        // arm (188 ∈ NewWall1, so `wall != 188` fails and 3 wins).
        assert_eq!(growth_wall(192, 12), Some(188));
        assert_eq!(growth_wall(188, 12), Some(3));
        assert_eq!(growth_wall(187, 12), Some(3));
        // Cleanse (0): the 262/274/292-295 switch.
        assert_eq!(growth_wall(292, 0), Some(204));
        assert_eq!(growth_wall(2, 0), None, "the dirt wall has no type-0 arm");
        // The 69/70/81 grass family's 64 fallback is the BELOW-surface arm
        // only (`WorldGen.cs:56084-56091`: `64` then `if (j2 < worldSurface)`
        // rolls `Next(10)`), so pin it at a real below-surface coordinate
        // (the old call used y=0 with worldSurface=1e9, i.e. the OTHER arm).
        assert_eq!(
            crate::growth::convert_wall_by_case(69, 0, 100, 1.0, None),
            Some(64),
            "the below-surface cell"
        );
        // Above the surface the same wall draws `Next(10)` → 63 (≠ 0) / 65 (0).
        let mut rng = UnifiedRandom::new(0);
        let rolled = crate::growth::convert_wall_by_case(69, 0, 0, 1.0e9, Some(&mut rng));
        assert!(
            matches!(rolled, Some(63 | 65)),
            "the surface roll ({rolled:?})"
        );
    }

    /// The growth module's wall-chain entry, straight from the test.
    fn growth_wall(wall: u16, conversion_type: u8) -> Option<u16> {
        crate::growth::convert_wall_by_case(wall, conversion_type, 0, 1.0e9, None)
    }

    /// W4-g42 G7: the type-3 cell (`WorldGen.cs:55891-55916`) — the four
    /// mushroom-safe walls → 80, the jungle grass 60 → 70, the torch
    /// default-switch styles → 22, the thorn set dies, and the
    /// inactive+wall-0 cell early-outs. RNG-free by construction.
    #[test]
    fn w4_g42_the_mushroom_conversion_cell_is_verbatim() {
        let mut w = world();
        // The wall set {64, 67, 15, 247} (`WallID.cs:88`) — each converts
        // to 80 on an INACTIVE cell (the wall arm runs before the tile
        // ladder, gated only by `!active && wall <= 0`).
        for (x, wall) in [(10i32, 64u16), (12, 67), (14, 15), (16, 247)] {
            let i = w.index(x, 100);
            w.tiles[i] = Tile { wall, ..Default::default() };
            convert_cell_mushroom(&mut w, x, 100);
            assert_eq!(w.tile(x, 100).unwrap().wall, 80, "wall {wall} → 80");
        }
        // A non-set wall stands (the type-3 ladder has no other row).
        let i = w.index(18, 100);
        w.tiles[i] = Tile { wall: 2, ..Default::default() };
        convert_cell_mushroom(&mut w, 18, 100);
        assert_eq!(w.tile(18, 100).unwrap().wall, 2, "the dirt wall stands");
        // The inactive + wall-0 cell early-outs (`:55648-55651`).
        let i = w.index(20, 100);
        w.tiles[i] = Tile { kind: 60, ..Default::default() }; // stored 60, inactive
        convert_cell_mushroom(&mut w, 20, 100);
        assert_eq!(w.tile(20, 100).unwrap().kind, 60, "the dead cell stands");
        // The jungle grass 60 → 70 (`:55904-55906`).
        put(&mut w, 22, 100, 60);
        convert_cell_mushroom(&mut w, 22, 100);
        assert_eq!(w.tile(22, 100).unwrap().kind, 70, "60 → 70");
        // The torch default-switch set (`ID/TileID.cs:63-77`): styles
        // {0, 9, 16, 18, 19, 20, 21, 22} convert to 22; style 5 does not.
        // `Main.tileFrameImportant[4] = true`: the real table marks torches
        // frame-important, so the trailing `SquareTileFrame` runs `CheckTorch`
        // (frameX only) and the style column survives.
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[4] = true;
        for (x, style) in [(24i32, 0i16), (26, 9), (28, 16), (30, 21)] {
            put(&mut w, x, 100, 4);
            put(&mut w, x, 101, 1); // the floor the torch stands on
            let i = w.index(x, 100);
            w.tiles[i].frame_y = style * 22;
            convert_cell_mushroom(&mut w, x, 100);
            assert_eq!(w.tile(x, 100).unwrap().frame_y, 22 * 22, "torch {style} → 22");
        }
        put(&mut w, 32, 100, 4);
        put(&mut w, 32, 101, 1);
        let i = w.index(32, 100);
        w.tiles[i].frame_y = 5 * 22;
        convert_cell_mushroom(&mut w, 32, 100);
        assert_eq!(w.tile(32, 100).unwrap().frame_y, 5 * 22, "style 5 stands");
        // The thorn set {32, 352, 69, 655} (`ID/TileID.cs:36`) dies.
        for (x, kind) in [(34i32, 32u16), (36, 352), (38, 69), (40, 655)] {
            put(&mut w, x, 100, kind);
            convert_cell_mushroom(&mut w, x, 100);
            assert!(!w.tile(x, 100).unwrap().active(), "thorn {kind} dies");
        }
    }

    /// W4-g42 G7: the 60 → 70 write runs `TryConvertingOrKillingTreesAbove…`
    /// (`:55356-55454`): the mushroom grass 70 is in the grass-family union,
    /// so a palm 323 above is CONVERTED to a vanilla tree 5 (`case 323:` →
    /// `ConvertTreeAndGround(…, 323, 5)` `:55439-55443`), while a tile-5
    /// tree above passes its own grass test and simply survives.
    #[test]
    fn w4_g42_the_mushroom_conversion_converts_the_invalid_tree_above() {
        let mut w = world();
        put(&mut w, 50, 100, 60);
        put(&mut w, 50, 99, 323); // the palm trunk
        convert_cell_mushroom(&mut w, 50, 100);
        assert_eq!(w.tile(50, 100).unwrap().kind, 70);
        assert_eq!(
            w.tile(50, 99).unwrap().kind,
            5,
            "the palm converts to a tree on 70 (not a kill)"
        );
        let mut w2 = world();
        put(&mut w2, 50, 100, 60);
        put(&mut w2, 50, 99, 5); // the vanilla tree trunk
        convert_cell_mushroom(&mut w2, 50, 100);
        assert!(w2.tile(50, 99).unwrap().active(), "the tree survives on 70");
        assert_eq!(w2.tile(50, 99).unwrap().kind, 5, "the tree stays a tree");
    }

    /// W4-g42 GROWTH SEAL: the sized type-3 walk (`WorldGen.cs:55621-55637`,
    /// the Clentaminator DarkBlueSolution 148 site `Projectile.cs:26834`) —
    /// the SAME square + Manhattan `< 6` gate as the cleanse walk: at
    /// size 2 every (±2, ±2) cell sits inside (max Manhattan 4); the gate
    /// only bites at size 3 (the solution spray), where the (±3, ±3)
    /// corners (Manhattan 6) refuse. Every 60 in the diamond becomes 70;
    /// the out-of-diamond 60 stands. RNG-free — the a == b halves compare
    /// the full tile state.
    #[test]
    fn w4_g42_seal_the_sized_mushroom_walk_matches_the_convert_gate() {
        let run = |size: i32| {
            let mut w = world();
            for dx in -3..=3i32 {
                for dy in -3..=3i32 {
                    put(&mut w, 100 + dx, 100 + dy, 60);
                }
            }
            convert_sized_mushroom(&mut w, 100, 100, size);
            w
        };
        let w2 = run(2);
        for dx in -2..=2i32 {
            for dy in -2..=2i32 {
                assert_eq!(w2.tile(100 + dx, 100 + dy).unwrap().kind, 70,
                    "size 2: ({dx},{dy}) inside the walk");
            }
        }
        assert_eq!(w2.tile(103, 100).unwrap().kind, 60, "size 2: the ring outside stands");
        let w3 = run(3);
        assert_eq!(w3.tile(103, 103).unwrap().kind, 60,
            "size 3: the Manhattan-6 corner refuses");
        assert_eq!(w3.tile(103, 102).unwrap().kind, 70,
            "size 3: Manhattan 5 converts");
        assert_eq!(run(3).tiles, run(3).tiles, "a == b — the full tile state");
    }

    #[test]
    fn the_spread_converts_the_neighbours() {
        // The ebonstone source: the grass neighbours convert to the corrupt
        // grass, the stone to the ebonstone.
        let mut w = world();
        put(&mut w, 200, 200, 25); // the ebonstone source
        put(&mut w, 201, 200, 2); // the grass
        put(&mut w, 199, 200, 1); // the stone
        put(&mut w, 200, 199, 53); // the sand
        put(&mut w, 200, 201, 161); // the ice
        // The stone's wall set before the spread — the C#'s infection
        // Convert calls are ALL `walls: false` (`:70494`, `:70502`, …), so
        // the wall stays natural even as the tile corrupts.
        let i = w.index(199, 200);
        w.tiles[i].wall = 1;
        let mut rng = UnifiedRandom::new(1);
        for _ in 0..200 {
            hard_update_world(&mut w, 200, 200, false, true, &mut rng);
        }
        assert_eq!(w.tile(201, 200).unwrap().kind, 23, "the grass corrupted");
        assert_eq!(w.tile(199, 200).unwrap().kind, 25, "the stone corrupted");
        assert_eq!(w.tile(200, 199).unwrap().kind, 112, "the sand corrupted");
        assert_eq!(w.tile(200, 201).unwrap().kind, 163, "the ice corrupted");
        assert_eq!(
            w.tile(199, 200).unwrap().wall,
            1,
            "the wall stays — the spread Convert is walls: false"
        );
    }

    #[test]
    fn the_sunflower_and_chlorophyte_defend() {
        // The sunflower (27) within 2 tiles stops the spread. The C#
        // `continue` at `:70484-70487` lands on a false `while (flag2)`, so a
        // sunflower-blocked pick ENDS the iteration without converting and
        // without a re-draw; the guarded cell stays natural across seeds.
        let mut guarded_hits = 0;
        let mut open_hits = 0;
        for seed in 1u64..60 {
            let mut w = world();
            put(&mut w, 200, 200, 25);
            put(&mut w, 201, 200, 2);
            put(&mut w, 204, 200, 27); // the sunflower two tiles out
            put(&mut w, 203, 200, 2);
            let mut rng = UnifiedRandom::new(seed as i32);
            for _ in 0..100 {
                hard_update_world(&mut w, 200, 200, false, true, &mut rng);
            }
            if w.tile(203, 200).unwrap().kind == 23 {
                guarded_hits += 1;
            }
            if w.tile(201, 200).unwrap().kind == 23 {
                open_hits += 1;
            }
        }
        assert!(
            guarded_hits < open_hits,
            "the sunflower guards ({guarded_hits} vs {open_hits})"
        );
        // The chlorophyte defence (`ChlorophyteDefense` is the remix-only
        // conversion — the normal worlds just stop the spread): the
        // corrupt grass next to THREE chlorophytes (the >=3 short-circuit)
        // stays put across the seeds.
        let mut defended_hits = 0;
        for seed in 1u64..60 {
            let mut w = world();
            put(&mut w, 199, 199, 211);
            put(&mut w, 200, 199, 211);
            put(&mut w, 201, 199, 211);
            put(&mut w, 202, 200, 23); // the corrupt grass in the defence box
            put(&mut w, 203, 200, 2); // the grass beside it
            let mut rng = UnifiedRandom::new(seed as i32);
            for _ in 0..100 {
                hard_update_world(&mut w, 202, 200, false, true, &mut rng);
            }
            if w.tile(203, 200).unwrap().kind == 23 {
                defended_hits += 1;
            }
        }
        assert!(
            defended_hits < 30,
            "the >=3 defence holds most picks ({defended_hits}/60)"
        );
    }

    /// W4 audit a03-P8-2: the two defence GATES pinned exactly instead of via
    /// a hit counter. The sunflower gate is `CountNearBlocksTypes(i, j, 2, 1,
    /// 27) > 0` (`WorldGen.cs:70484-70486`); the chlorophyte gate is
    /// `nearbyChlorophyte`'s `num >= 3` short-circuit and its 1-2
    /// `Next(-1, 4) < num` roll (`WorldGen.cs:70277-70318`).
    #[test]
    fn w4_p8_2_the_sunflower_and_chlorophyte_gates_are_exact() {
        // A sunflower at Manhattan 2 sits inside the radius-2 box …
        let mut w2 = world();
        put(&mut w2, 202, 200, 27);
        assert_eq!(
            count_near_blocks_types(&w2, 200, 200, 2, 1, &[27]),
            1,
            "a sunflower at +2 blocks"
        );
        // … at Manhattan 3 it is outside it.
        let mut w3 = world();
        put(&mut w3, 203, 200, 27);
        assert_eq!(
            count_near_blocks_types(&w3, 200, 200, 2, 1, &[27]),
            0,
            "a sunflower at +3 does not"
        );
        // Three chlorophytes short-circuit BEFORE any draw.
        let mut w5 = world();
        for x in 199..=201 {
            put(&mut w5, x, 199, 211);
        }
        let mut rng = UnifiedRandom::new(3);
        let before = rng.clone();
        assert!(nearby_chlorophyte(&w5, 200, 200, &mut rng));
        assert_eq!(rng, before, "the >=3 gate draws nothing");
        // Two chlorophytes take exactly one roll: true iff Next(-1, 4) < 2.
        let mut w2c = world();
        put(&mut w2c, 199, 199, 211);
        put(&mut w2c, 200, 199, 211);
        let mut rng = UnifiedRandom::new(3);
        let mut mirror = UnifiedRandom::new(3);
        let got = nearby_chlorophyte(&w2c, 200, 200, &mut rng);
        let draw = mirror.next_range(-1, 4);
        assert_eq!(got, (draw as f64) < 2.0, "the 1-2 roll at draw {draw}");
        assert_eq!(rng, mirror, "exactly one draw");
        // No source: false and no draw.
        let w0 = world();
        let mut rng = UnifiedRandom::new(3);
        let before = rng.clone();
        assert!(!nearby_chlorophyte(&w0, 200, 200, &mut rng));
        assert_eq!(rng, before, "no draw without a source");
    }

    #[test]
    fn the_chlorophyte_grows_into_the_mud() {
        // The 211 source: the mud neighbours convert, gated by
        // `CanChlorophyteGrow` (the local density ≤ 40).
        let mut w = world();
        for x in 190..210 {
            for y in 190..210 {
                put(&mut w, x, y, 59); // the mud field
            }
        }
        put(&mut w, 200, 200, 211);
        let mut rng = UnifiedRandom::new(5);
        let mut grew = false;
        for _ in 0..200 {
            hard_update_world(&mut w, 200, 200, false, true, &mut rng);
            if w.tile(201, 200).unwrap().kind == 211 {
                grew = true;
                break;
            }
        }
        assert!(grew, "the chlorophyte spreads into the mud");
    }

    #[test]
    fn the_spread_gates_respect_the_inputs() {
        // `allowed_to_spread = false` freezes the spread.
        let mut w = world();
        put(&mut w, 200, 200, 25);
        put(&mut w, 201, 200, 2);
        let mut rng = UnifiedRandom::new(6);
        for _ in 0..100 {
            hard_update_world(&mut w, 200, 200, false, false, &mut rng);
        }
        assert_eq!(w.tile(201, 200).unwrap().kind, 2, "the spread frozen");
    }

    // W4-d1 — the powder Convert types (the aiStyle-6 arm's calls,
    // `Projectile.cs:24193-24201`). WRITTEN NOT RUN (code-only round).

    #[test]
    fn w4_d1_the_purify_ladder_is_verbatim() {
        // `WorldGen.cs:56318-56436` — the type-11 case (tile ladder 56400-56436).
        let mut w = world();
        let rows = [
            (23, 2), (109, 2), (199, 2), (662, 60), (661, 60), (492, 477),
            (25, 1), (117, 1), (203, 1), (200, 161), (163, 161), (164, 161),
            (112, 53), (116, 53), (234, 53), (398, 397), (399, 397),
            (402, 397), (400, 396), (401, 396), (403, 396),
        ];
        for (i, (src, _)) in rows.iter().enumerate() {
            put(&mut w, 400 + i as i32, 200, *src);
        }
        // The already-pure cells stay (the `!= target` gates).
        put(&mut w, 450, 200, 2);
        put(&mut w, 451, 200, 477);
        put(&mut w, 452, 200, 60);
        for (i, _) in rows.iter().enumerate() {
            convert_sized(&mut w, 400 + i as i32, 200, 11, 0);
        }
        convert_sized(&mut w, 450, 200, 11, 0);
        convert_sized(&mut w, 451, 200, 11, 0);
        convert_sized(&mut w, 452, 200, 11, 0);
        for (i, (src, dst)) in rows.iter().enumerate() {
            assert_eq!(w.tile(400 + i as i32, 200).unwrap().kind, *dst, "{src} purifies");
        }
        assert_eq!(w.tile(450, 200).unwrap().kind, 2);
        assert_eq!(w.tile(451, 200).unwrap().kind, 477);
        assert_eq!(w.tile(452, 200).unwrap().kind, 60);
    }

    #[test]
    fn w4_d1_the_evil_ladders_are_verbatim() {
        // `WorldGen.cs:55654-55729` (crimson) / `:55815-55890` (corruption):
        // the moss-or-stone arm first, then the grass/ice/sand ladder.
        let mut w = world();
        let corrupt = [
            (2, 23), (60, 661), (1, 25), (179, 25), (161, 163), (53, 112),
            (397, 398), (396, 400), (352, 32),
        ];
        let crimson = [
            (2, 199), (60, 662), (1, 203), (179, 203), (161, 200), (53, 234),
            (397, 399), (396, 401), (32, 352),
        ];
        for (i, (src, _)) in corrupt.iter().enumerate() {
            put(&mut w, 400 + i as i32, 200, *src);
        }
        for (i, (src, _)) in crimson.iter().enumerate() {
            put(&mut w, 400 + i as i32, 210, *src);
        }
        for (i, _) in corrupt.iter().enumerate() {
            convert_sized(&mut w, 400 + i as i32, 200, 1, 0);
            convert_sized(&mut w, 400 + i as i32, 210, 4, 0);
        }
        for (i, (_, dst)) in corrupt.iter().enumerate() {
            assert_eq!(w.tile(400 + i as i32, 200).unwrap().kind, *dst, "corrupt");
        }
        for (i, (_, dst)) in crimson.iter().enumerate() {
            assert_eq!(w.tile(400 + i as i32, 210).unwrap().kind, *dst, "crimson");
        }
    }

    #[test]
    fn w4_d1_the_powder_wall_chains() {
        // Type 1/4 flat ladder (`:55816-55850`/`:55655-55689`); type 11's
        // stone → 349 (`:56322-56324`), the 262/274/292 switch (`:56342-56350`),
        // the 69/70/81 64-or-roll (`:56330-56340`) and the
        // 61/185/204-207 no-op cases (`:56390-56395`).
        let mut w = world();
        let cases: [(u16, u8, u16); 10] = [
            (1, 1, 3), (63, 1, 69), (63, 4, 81), (3, 11, 349), (69, 11, 64),
            (262, 11, 61), (274, 11, 185), (292, 11, 204), (61, 11, 61),
            (204, 11, 204),
        ];
        for (i, (wall, _, _)) in cases.iter().enumerate() {
            put(&mut w, 400 + i as i32, 200, 1);
            w.tile_mut(400 + i as i32, 200).unwrap().wall = *wall;
        }
        for (i, (_, ty, _)) in cases.iter().enumerate() {
            convert_sized(&mut w, 400 + i as i32, 200, *ty, 0);
        }
        for (i, (src, ty, dst)) in cases.iter().enumerate() {
            assert_eq!(
                w.tile(400 + i as i32, 200).unwrap().wall, *dst,
                "wall {src} type {ty}"
            );
        }
    }

    #[test]
    fn w4_d1_the_powder_torch_styles() {
        // `ID/TileID.cs:42-79` - type 11 takes styles 18-20 only → 0
        // (`:56400-56403`); types 1/4 take the default set → 18/19
        // (`:55853-55856`/`:55692-55695`).
        let mut w = world();
        // `Main.tileFrameImportant[4] = true`: the real table marks torches
        // frame-important, so the trailing `SquareTileFrame` runs `CheckTorch`
        // (frameX only) instead of re-deriving the style column.
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[4] = true;
        for (i, (style, ty, want)) in [(18, 11u8, 0i16), (0, 1, 18), (9, 4, 19)]
            .iter()
            .enumerate()
        {
            let x = 400 + i as i32;
            put(&mut w, x, 200, 4);
            put(&mut w, x, 201, 1); // the floor the torch stands on
            w.tile_mut(x, 200).unwrap().frame_y = style * 22;
            convert_sized(&mut w, x, 200, *ty, 0);
            assert_eq!(
                w.tile(x, 200).unwrap().frame_y,
                want * 22,
                "torch style {style} type {ty}"
            );
        }
        // A non-convertible style stays (type 11's 18-20 gate).
        put(&mut w, 410, 200, 4);
        put(&mut w, 410, 201, 1);
        w.tile_mut(410, 200).unwrap().frame_y = 9 * 22;
        convert_sized(&mut w, 410, 200, 11, 0);
        assert_eq!(w.tile(410, 200).unwrap().frame_y, 9 * 22);
    }

    #[test]
    fn w4_d1_the_sized_walk_carries_the_manhattan_gate() {
        // `WorldGen.cs:55621-55637` — the (2·size+1)² square walk keeps
        // only the cells with `|k-i| + |l-j| < 6`.
        let mut w = world();
        for x in 397..=403 {
            for y in 197..=203 {
                put(&mut w, x, y, 2);
            }
        }
        convert_sized(&mut w, 400, 200, 1, 3);
        assert_eq!(w.tile(400, 200).unwrap().kind, 23, "the centre");
        assert_eq!(w.tile(400, 197).unwrap().kind, 23, "Manhattan 3");
        assert_eq!(w.tile(397, 197).unwrap().kind, 2, "Manhattan 6 skips");
        assert_eq!(w.tile(403, 203).unwrap().kind, 2, "the far corner skips");
    }

    /// `WorldGen.cs:55954-55961` — the spray thorn kill is `KillTile(i2, j2)`
    /// on the live `genRand`: the cascade draws the caller stream (the
    /// seaweed tip re-roll proves the stream reached `kill_tile`).
    #[test]
    fn c3150_the_spray_thorn_kill_rides_the_passed_stream() {
        let setup = || {
            let mut w = world();
            let (x, y) = (400, 200);
            put(&mut w, x, y, 32); // the thorn the spray kills
            // The 549 column at x + 1: the cell at y has an above 549 with
            // column 0, so `CheckUnderwaterPlant` re-rolls it with
            // `Next(1, 8) * 18` (`vine_checks.rs:349`); the other two cells
            // carry columns already inside their branch ranges (no draws).
            for yy in [y - 2, y - 1, y, y + 1] {
                put(&mut w, x + 1, yy, 549);
                let i = w.index(x + 1, yy);
                w.tiles[i].liquid = 255; // water (the grow gate wants 3 cells)
            }
            put(&mut w, x + 1, y + 2, 549); // the below support of y + 1
            let i = w.index(x + 1, y - 3);
            w.tiles[i] = Tile { liquid: 255, ..Default::default() };
            w.tile_mut(x + 1, y - 1).unwrap().frame_x = 7 * 18;
            w.tile_mut(x + 1, y + 1).unwrap().frame_x = 3 * 18;
            w
        };
        let mut w = setup();
        let mut rng = UnifiedRandom::new(12345);
        let mut mirror = UnifiedRandom::new(12345);
        convert_spray_cell_rng(&mut w, 400, 200, 5, Some(&mut rng));
        assert!(!w.tile(400, 200).unwrap().active(), "the thorn dies");
        let want = (mirror.next_range(1, 8) * 18) as i16;
        assert_eq!(
            w.tile(401, 200).unwrap().frame_x,
            want,
            "the tip re-roll read the passed stream"
        );
        assert_eq!(rng, mirror, "exactly the one tip draw");
        // The live stream replays byte-identical: the C# `KillTile` path has
        // no `world.seed` reseed.
        let mut w2 = setup();
        let mut rng2 = UnifiedRandom::new(12345);
        convert_spray_cell_rng(&mut w2, 400, 200, 5, Some(&mut rng2));
        assert_eq!(w2.tiles, w.tiles, "a == b");
        assert_eq!(rng2, rng, "a == b stream");
    }

    #[test]
    fn w4_d1_the_empty_cell_converts_nothing() {
        // `:55648-55651` — `!active && wall <= 0` returns; the size-0 walk
        // over open air writes no tile.
        let mut w = world();
        convert_sized(&mut w, 400, 200, 11, 0);
        assert!(!w.tile(400, 200).unwrap().active());
        assert_eq!(w.tile(400, 200).unwrap().wall, 0);
    }

    /// `WorldGen.cs:70469-70477` / `:70654-70656`: the C# `while (flag2)`
    /// sets `flag2 = false` before the body, so an out-of-world pick's
    /// `continue` EXITS the loop. The Rust must consume exactly the two pick
    /// draws — the old `continue` re-drew (and looped forever at a border
    /// source).
    #[test]
    fn the_out_of_world_pick_ends_the_infection_loop_without_redraw() {
        // Source in the corner band: every ±3 pick (3..9) is inside the
        // `InWorld(…, 10)` margin, so the first pick always exits.
        let mut w = world();
        put(&mut w, 6, 6, 25);
        let mut rng = UnifiedRandom::new(7);
        spread_loop(&mut w, 6, 6, 1, &mut rng);
        let mut expected = UnifiedRandom::new(7);
        expected.next_range(-3, 4);
        expected.next_range(-3, 4);
        assert_eq!(rng, expected, "evil: exactly the pick draws, no retry");

        let mut rng = UnifiedRandom::new(7);
        spread_loop_hallow(&mut w, 6, 6, &mut rng);
        let mut expected = UnifiedRandom::new(7);
        expected.next_range(-3, 4);
        expected.next_range(-3, 4);
        assert_eq!(rng, expected, "hallow: exactly the pick draws, no retry");
    }

    /// `WorldGen.cs:70484-70487` / `:70654-70656`: a sunflower-blocked pick
    /// also `continue`s into the false `while (flag)` condition — it exits
    /// rather than re-drawing a new target.
    #[test]
    fn the_sunflower_pick_ends_the_infection_loop_without_redraw() {
        let mut w = world();
        put(&mut w, 200, 200, 25);
        // Ring the ±3 pick box with sunflowers; every pick sees one within
        // the radius-2 count, so the first pick always exits.
        for x in 197..=203 {
            for y in 197..=203 {
                if (x, y) != (200, 200) {
                    put(&mut w, x, y, 27);
                }
            }
        }
        let mut rng = UnifiedRandom::new(11);
        spread_loop(&mut w, 200, 200, 1, &mut rng);
        let mut expected = UnifiedRandom::new(11);
        expected.next_range(-3, 4);
        expected.next_range(-3, 4);
        assert_eq!(rng, expected, "evil: exactly the pick draws");

        let mut rng = UnifiedRandom::new(11);
        spread_loop_hallow(&mut w, 200, 200, &mut rng);
        let mut expected = UnifiedRandom::new(11);
        expected.next_range(-3, 4);
        expected.next_range(-3, 4);
        assert_eq!(rng, expected, "hallow: exactly the pick draws");
    }

    #[test]
    fn c3148_block_below_keeps_out_of_range_kinds_non_converting() {
        // `WorldGen.cs:88158-88179` (`BlockBelowMakesSandConvertIntoHardenedSand`):
        // `!nactive()` → true; else
        // `tile.type >= 0 && tile.type < TileID.Count && !Main.tileSolid[tile.type]`
        // → true. An ACTIVE out-of-range kind falls through to `result = false`
        // (the explicit range guard at `:88174`).
        let mut w = world();
        let (x, y) = (40, 200);
        // Air below: `!nactive()` → true.
        assert!(block_below_makes_sand_convert_into_hardened_sand(&w, x, y));
        // Solid stone below → false.
        put(&mut w, x, y + 1, 1);
        assert!(!block_below_makes_sand_convert_into_hardened_sand(&w, x, y));
        // Non-solid in-range kind (torch 4) below → true.
        put(&mut w, x, y + 1, 4);
        assert!(
            block_below_makes_sand_convert_into_hardened_sand(&w, x, y),
            "a non-solid kind below hardens"
        );
        // Active out-of-range kind: `type < TileID.Count` fails → false.
        put(&mut w, x, y + 1, crate::tiledata::TILE_COUNT as u16);
        assert!(
            !block_below_makes_sand_convert_into_hardened_sand(&w, x, y),
            "out-of-range kinds stay false"
        );
        // The bottom row refuses before reading the tile (`j >= maxTilesY - 1`).
        assert!(!block_below_makes_sand_convert_into_hardened_sand(
            &w,
            x,
            w.height - 1
        ));
    }

    #[test]
    fn c3151_unsupported_conversion_types_are_noops_per_cell() {
        // `WorldGen.cs:55652` — `Convert` dispatches on `conversionType`
        // through a `switch` whose arms belong to specific types (chlorophyte
        // 8/9/10, dungeon-biome 15/16/18/19); the single-cell entries must
        // refuse every other type at the head instead of running an arm's
        // ladder.
        let mut w = world();
        // Chlorophyte: type 2 is not 8/9/10; the 9/10 grass row (23 → 60)
        // must not fire for it.
        put(&mut w, 400, 200, 23);
        convert_chlorophyte_cell(&mut w, 400, 200, 2);
        assert_eq!(
            w.tile(400, 200).unwrap().kind,
            23,
            "type 2 is not a chlorophyte cell"
        );
        // Type 9 still runs the row.
        convert_chlorophyte_cell(&mut w, 400, 200, 9);
        assert_eq!(
            w.tile(400, 200).unwrap().kind,
            60,
            "type 9 converts the grass"
        );
        // Biome: type 2 is not 15/16/18/19; the torch arm's fallback
        // `_ => 21` must not run for it (`:55770-55773` gives type 2 the
        // style 20, not 21).
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[4] = true;
        put(&mut w, 401, 200, 4);
        put(&mut w, 401, 201, 1);
        w.tile_mut(401, 200).unwrap().frame_y = 0;
        convert_biome_cell(&mut w, 401, 200, 2);
        assert_eq!(
            w.tile(401, 200).unwrap().frame_y,
            0,
            "type 2 is not a biome cell"
        );
        // Type 15 still maps the default torch set to style 22.
        convert_biome_cell(&mut w, 401, 200, 15);
        assert_eq!(
            w.tile(401, 200).unwrap().frame_y,
            22 * 22,
            "type 15 → style 22"
        );
    }

    /// A06-0042 (`WorldGen.cs:56856-56860`, `:56873-56877`, `:56889-56893`):
    /// conversion types 1/2/4 on a `RainbowSandAndBlackSandWalls`
    /// (onlyShimmerOceanWorlds) world clear the converted cell's tile/wall
    /// paint + coating before the re-frame; type 11 purify and other worlds
    /// leave them alone.
    #[test]
    fn a06_0042_rainbow_world_convert_clears_paint_and_coating() {
        use crate::seeds::SeedFlags as F;
        let mut w = world();
        w.seeds = F::from(F::DRUNK | F::TENTH_ANNIVERSARY);
        // Corruption (type 1) on stone 1 → ebonstone 25, wall 1 → evil wall.
        put(&mut w, 400, 200, 1);
        {
            let t = w.tile_mut(400, 200).unwrap();
            t.set_paint(9);
            t.flags |= crate::tile::FLAG_FULLBRIGHT;
            t.wall = 1;
        }
        w.set_wall_paint(400, 200, 7);
        w.set_fullbright_wall(400, 200, true);
        let mut rng = UnifiedRandom::new(5);
        convert_cell_flavor_rng(&mut w, 400, 200, ConversionFlavor::Corruption, true, &mut rng);
        let t = *w.tile(400, 200).unwrap();
        assert_eq!(t.kind, 25, "stone converts");
        assert_eq!(t.paint(), 0, "tile paint cleared (paintTile 0)");
        assert!(!t.fullbright_block(), "tile Glow cleared (paintCoatTile 0)");
        assert_ne!(t.wall, 1, "wall converts");
        assert_eq!(w.wall_paint(400, 200), 0, "wall paint cleared");
        assert!(!w.fullbright_wall(400, 200), "wall Glow cleared");

        // Hallow (type 2) torch 4 style 0 → style 20; tile paint + Echo reset.
        put(&mut w, 410, 200, 4);
        put(&mut w, 410, 201, 1); // floor the torch stands on
        w.tile_mut(410, 200).unwrap().set_paint(4);
        w.set_invisible_block(410, 200, true);
        let mut rng = UnifiedRandom::new(5);
        convert_hallow_cell_rng(&mut w, 410, 200, &mut rng);
        let t = *w.tile(410, 200).unwrap();
        assert_eq!(t.frame_y, 20 * 22, "torch restyled");
        assert_eq!(t.paint(), 0, "torch paint cleared");
        assert!(!w.invisible_block(410, 200), "torch Echo cleared");

        // Hallow (type 2) grass 2 → 109; tile paint + Glow reset.
        put(&mut w, 420, 200, 2);
        {
            let t = w.tile_mut(420, 200).unwrap();
            t.set_paint(11);
            t.flags |= crate::tile::FLAG_FULLBRIGHT;
        }
        let mut rng = UnifiedRandom::new(5);
        convert_hallow_cell_rng(&mut w, 420, 200, &mut rng);
        let t = *w.tile(420, 200).unwrap();
        assert_eq!(t.kind, 109, "hallow grass");
        assert_eq!(t.paint(), 0, "hallow tile paint cleared");
        assert!(!t.fullbright_block(), "hallow Glow cleared");

        // Type 11 purify is outside the C# `num` gate (`:56870`): paint stays.
        put(&mut w, 430, 200, 109);
        w.tile_mut(430, 200).unwrap().set_paint(3);
        let mut rng = UnifiedRandom::new(5);
        convert_powder_cell(&mut w, 430, 200, 11, true, true, Some(&mut rng));
        let t = *w.tile(430, 200).unwrap();
        assert_eq!(t.kind, 2, "purify grass 109 → 2");
        assert_eq!(t.paint(), 3, "type 11 never clears paint");

        // Off the seed feature the paint/coating survive the conversion.
        let mut plain = world();
        put(&mut plain, 400, 200, 1);
        {
            let t = plain.tile_mut(400, 200).unwrap();
            t.set_paint(9);
            t.wall = 1;
        }
        plain.set_wall_paint(400, 200, 7);
        let mut rng = UnifiedRandom::new(5);
        convert_cell_flavor_rng(&mut plain, 400, 200, ConversionFlavor::Corruption, true, &mut rng);
        let t = *plain.tile(400, 200).unwrap();
        assert_eq!(t.kind, 25);
        assert_eq!(t.paint(), 9, "non-rainbow world keeps tile paint");
        assert_eq!(plain.wall_paint(400, 200), 7, "non-rainbow world keeps wall paint");
    }

    /// A06-0043 (`WorldGen.cs:82862-82866`, `:86740-86751`, `:82050-82115`):
    /// Convert's `SquareTileFrame` runs the full `TileFrame` dispatch, so the
    /// `TileFrameImportant` `PlantCheck` arm re-flavours / kills plants whose
    /// ground was just converted (the old cosmetic-only reframe ignored them).
    #[test]
    fn a06_0043_convert_square_frame_runs_plant_check() {
        let mut w = world();
        // Flower 73 on grass 2: hallow 2 → 109 re-flavours the plant 73 → 113
        // (`WorldGen.cs:82162-82171`).
        put(&mut w, 420, 200, 2);
        put(&mut w, 420, 199, 73);
        let mut rng = UnifiedRandom::new(9);
        convert_hallow_cell_rng(&mut w, 420, 200, &mut rng);
        assert_eq!(w.tile(420, 200).unwrap().kind, 109);
        assert_eq!(
            w.tile(420, 199).unwrap().kind,
            113,
            "PlantCheck re-flavours 73 → 113 on hallowed grass"
        );
        // Flower 3 on grass 2: corruption 2 → 23 re-flavours 3 → 24
        // (`WorldGen.cs:82139-82146`).
        put(&mut w, 440, 200, 2);
        put(&mut w, 440, 199, 3);
        let mut rng = UnifiedRandom::new(9);
        convert_cell_flavor_rng(&mut w, 440, 200, ConversionFlavor::Corruption, false, &mut rng);
        assert_eq!(w.tile(440, 200).unwrap().kind, 23);
        assert_eq!(
            w.tile(440, 199).unwrap().kind,
            24,
            "PlantCheck re-flavours 3 → 24 on corrupt grass"
        );
        // Flower 3 on stone 1: corruption 1 → 25 leaves no matching ground
        // row, so PlantCheck kills the plant (`WorldGen.cs:82109-82114`).
        put(&mut w, 460, 200, 1);
        put(&mut w, 460, 199, 3);
        let mut rng = UnifiedRandom::new(9);
        convert_cell_flavor_rng(&mut w, 460, 200, ConversionFlavor::Corruption, false, &mut rng);
        assert_eq!(w.tile(460, 200).unwrap().kind, 25);
        assert!(
            !w.tile(460, 199).unwrap().active(),
            "PlantCheck kills the plant on invalid ground"
        );
    }
}
