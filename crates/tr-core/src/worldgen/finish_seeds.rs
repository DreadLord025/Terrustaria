//! The seed `Finish*` passes — the tail work `GenerateWorld` runs after the
//! whole chain (`WorldGen.cs:22621-22645`): `FinishDrunkGen` (`:26500`),
//! `FinishGetGoodWorld` (`:26073`), `FinishTenthAnniversaryWorld`
//! (`:24506`). Each is gated on its seed flag, so a classic world's
//! pipeline is unchanged (M5-SEED-1's seam — the pipeline hook is
//! `pipeline.rs`'s `step_seed_finish`).
//!
//! What each pass ports, arm by arm:
//!
//! - [`finish_drunk_gen`] — the dungeon palette re-roll (`:26502-26534`),
//!   the sweep over the dungeon bricks/walls with the jungle-grass mud
//!   smoothing (`:26535-26590`) and the `b = 16` temple/Lihzahrd band.
//! - [`finish_get_good_world`] — the cloud-row scan (`:26075-26086`), the
//!   same palette re-roll with its `color() == 14` arm (`:26087-26127`),
//!   the sweep at paint 17 (`:26128-26167`), the ash-lava arm (`:26172`),
//!   the surface-grass conversion with the plant kills (`:26181-26235`).
//! - [`finish_tenth_anniversary_world`] — [`convert_sky_islands`]
//!   (`ConvertSkyIslands(2, growTrees: true)`, `:24512` — the hallow
//!   conversion of the island grass above the cloud line, W4-f25 closeout),
//!   the six `PaintThe*` sweeps (dungeon 24/24, living trees 12/12, temple
//!   10/5, clouds 12/12, sand 7/7, pyramids 12/12 — `:24514-24528`) and the
//!   1-in-4 boulder 138 → 665 conversion (`:24530-24546`).
//!
//! Deviations from the C#, all deliberate and pinned here rather than at
//! the call sites:
//!
//! - **Chest add-on loot rides the `World.chests` record list.** The
//!   `Main.chest[num3]` loops of `FinishDrunkGen` (`:26591-26621`, the
//!   5001/678 add-ons) and `FinishGetGoodWorld` (`:26238-26257`, the 678
//!   drop) draw their unconditional per-chest rolls (`Next(15)` + `Next(30)`
//!   / `Next(10)`) on the shared FinalCleanup stream, exactly like the C#,
//!   and — when the roll fired and `chest.item[1].stack != 0` — write
//!   `SetDefaults(5001)` / `SetDefaults(678)` into the first empty slot from
//!   index 1 ([`chest_addon_write`], on the record's `slots`).
//!   `ImproveAllChestContents` (`:24547-24550`, body `:24987-25005` —
//!   `GiveItemGoodPrefixes`) is still deferred (a02-FS1-2).
//! - **The add-on loops' CHEST COUNT is the stock-record list, not the tile
//!   grid** (a02-FS1-3). Vanilla's count is `Main.chest[0..8000]` walked to
//!   the first null (`:26591-26597`, `:26238-26244`); the entries are dense
//!   from index 0 because `Chest.FindEmptyChest` hands out the first null
//!   slot (`Chest.cs:518-537`) and worldgen never unsets one (`RemoveChest`
//!   is the runtime break path, `Chest.cs:128-136`). The port's `World.chests`
//!   is that list: every placement with the stock hook installed (production,
//!   `app/worldgen_job.rs` / `app/mod.rs`) pushes exactly one record, so its
//!   length is the placement count. Only the hook-less tr-core test path
//!   (`chest_stock.rs:358-360`) records nothing. Both loops cap at 8000 —
//!   the C# `Main.chest` array bound.
//! - **`ConvertSkyIslands(2, growTrees: true)`** (`:24512`, body
//!   `:24945-24985`) IS ported (W4-f25 closeout — the C3 hallow cell
//!   `spread::convert_hallow_cell` landed): [`convert_sky_islands`]. It
//!   draws on the SAME `genRand` stream as its caller — the shared
//!   FinalCleanup `fc_rng` (`&mut rng.0`, a02-FS1-1) — so the 1-in-3
//!   growth roll and `growth::grow_tree`'s draws land where the C# puts
//!   them (`grow_tree` is generic over `WorldGenRand`, which
//!   `UnifiedRandom` implements). Classic worlds never run the
//!   anniversary pass, so both world-hash pins stay unchanged.
//! - The vanilla guards: `Main.onlyShimmerOceanWorldsGeneration` has no port
//!   state and reads false, so `PaintTheClouds` (`:24520-24523`) and
//!   `PaintThePyramids` (`:24525-24528`) run. `SecretSeed.noSurface.Enabled`
//!   IS modelled — `GenOptions.micro_flags` carries
//!   `MicroSeedFlags::NO_SURFACE` — so `PaintTheLivingTrees`
//!   (`:24515-24518`) is skipped under it, exactly as the C# guard
//!   (`!onlyShimmerOceanWorldsGeneration && !SecretSeed.noSurface.Enabled`).
//!   Every other seed static maps onto the port's own state: `GenOptions
//!   .flags` carries `notTheBees` / `drunkWorldGen` / `remixWorldGen` /
//!   `tenthAnniversaryWorldGen` / `getGoodWorldGen`, and `crimson` is
//!   `GenOptions.crimson`.

use crate::edit::kill_tile;
use crate::seeds::SeedFlags;
use crate::tile::{FLAG_ACTIVE, LiquidKind};
use crate::tiledata as td;
use crate::world::World;
use super::noise::Rng;
use super::pipeline::Streams;
use super::{
    GenOptions, TILE_ASH, TILE_GRASS, TILE_HARDENED_SAND, TILE_ICE, TILE_SAND, TILE_SANDSTONE,
    TILE_SNOW,
};

// --- the tile/wall ids and sets the sweeps read ---------------------------

/// `Main.tileDungeon` (`Main.cs:7992-7997`) — the six dungeon bricks: the
/// blue/green/pink 41/43/44 (the three named below carry the per-brick
/// colour bands) plus the ancient 677/678/679.
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];
/// `Main.wallDungeon` (`Main.cs:10598-10606`) — the nine dungeon walls.
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];
/// The per-brick colour bands of both Finish* palette re-rolls: the blue
/// 41 (`WorldGen.cs:26525-26528` / `:26117-26121`), the green 43
/// (`:26521-26524` / `:26112-26116`) and the pink 44 (`:26513-26520` /
/// `:26103-26111`).
const TILE_BLUE_BRICK: u16 = 41;
const TILE_GREEN_BRICK: u16 = 43;
const TILE_PINK_BRICK: u16 = 44;

/// `TileID.Mud` (`TileID.cs:747`) — the drunk smoothing's target
/// (`WorldGen.cs:26556`).
const TILE_MUD: u16 = 59;
/// `TileID.JungleGrass` (`:749`) — the drunk smoothing's seed tile and one
/// arm of the temple band in all three sweeps (`WorldGen.cs:26549`,
/// `:26568`, `:26147`, `:24814`).
const TILE_JUNGLE_GRASS: u16 = 60;
/// `TileID.JunglePlants` (`:751`) — the temple band's other arm, the
/// jungle plant standing on the Lihzahrd brick (`WorldGen.cs:24814`).
const TILE_JUNGLE_PLANTS: u16 = 61;
/// `TileID.Plants` (`:635`) and `Plants2` (`:675`) — the FTW grass arm's
/// two deactivate-only cases (`WorldGen.cs:26191-26198`).
const TILE_PLANTS: u16 = 3;
const TILE_PLANTS2: u16 = 73;
/// `TileID.Sunflower` (`:683`), `ImmatureHerbs` (`:793`), `MatureHerbs`
/// (`:795`), `SmallPiles` (`:999`), `LargePiles` (`:1001`), `LargePiles2`
/// (`:1003`), `DyePlants` (`:1083`), `VanityTreeSakura` (`:1821`) and
/// `VanityTreeYellowWillow` (`:1861`) — the FTW grass arm's nine
/// `KillTile` cases (`WorldGen.cs:26199-26235`).
const TILE_SUNFLOWER: u16 = 27;
const TILE_IMMATURE_HERBS: u16 = 82;
const TILE_MATURE_HERBS: u16 = 83;
const TILE_SMALL_PILES: u16 = 185;
const TILE_LARGE_PILES: u16 = 186;
const TILE_LARGE_PILES2: u16 = 187;
const TILE_DYE_PLANTS: u16 = 227;
const TILE_VANITY_SAKURA: u16 = 596;
const TILE_VANITY_WILLOW: u16 = 616;
/// `TileID.Platforms` (`:667`) — the anniversary dungeon sweep's frame
/// band 6-12 (`WorldGen.cs:24878-24885`).
const TILE_PLATFORM: u16 = 19;
/// `TileID.CorruptGrass` (`:675`) / `CrimsonGrass` (`:1027`) — the FTW
/// grass conversion's two targets (`WorldGen.cs:26183-26189`).
const TILE_CORRUPT_GRASS: u16 = 23;
const TILE_CRIMSON_GRASS: u16 = 199;
/// `TileID.Vines` (`:733`) / `VineFlowers` (`:1393`) — the living-tree
/// sweep's vine arm (`WorldGen.cs:24912-24921`).
const TILE_VINES: u16 = 52;
const TILE_VINE_FLOWERS: u16 = 382;
/// `TileID.LivingWood` (`:1011`) / `LeafBlock` (`:1013`) — the living-tree
/// sweep's two painted kinds (`WorldGen.cs:24908`, `:24912`, `:24922`).
const TILE_LIVING_WOOD: u16 = 191;
const TILE_LEAF_BLOCK: u16 = 192;
/// `TileID.Traps` (`:905`) — the framed trap brick, frames 1-4
/// (`WorldGen.cs:26572-26579`, `:26151-26158`, `:24818-24824`).
const TILE_TRAPS: u16 = 137;
/// `TileID.Boulder` (`TileID.cs:905`) — the 1-in-4 conversion's source
/// (`WorldGen.cs:24537`).
const TILE_BOULDER: u16 = 138;
/// `TileID.LifeCrystalBoulder` (`:1959`) — its target (`WorldGen.cs:24539`).
const TILE_LIFE_CRYSTAL_BOULDER: u16 = 665;
/// `TileID.LihzahrdBrick` (`:1081`) — the temple brick the temple band and
/// the wall-87 override hang off (`WorldGen.cs:26564`, `:26143`, `:24814`).
const TILE_LIHZAHRD_BRICK: u16 = 226;
/// `TileID.SandstoneBrick` (`:931`) — `PaintThePyramids`'s tile
/// (`WorldGen.cs:24788`).
const TILE_SANDSTONE_BRICK: u16 = 151;
/// `TileID.Stalactite` (`:959`) — `PaintTheSand`'s neighbour check
/// (`WorldGen.cs:24666-24680`).
const TILE_STALACTITE: u16 = 165;

/// `WallID.LihzahrdBrickUnsafe` (`WallID.cs:279`) — wall 87, repainted to
/// 25 (FTW) or to the band colour (drunk, temple) (`WorldGen.cs:26164`,
/// `:26585`, `:24838`).
const WALL_LIHZAHRD_BRICK: u16 = 87;
/// `WallID.Cloud` (`:251`) — `PaintTheClouds`'s wall (`WorldGen.cs:24857`).
const WALL_CLOUD: u16 = 73;
/// `WallID.LivingWoodUnsafe` (`:593`) — the living-tree sweep's wall
/// (`WorldGen.cs:24904`, `:24937`).
const WALL_LIVING_WOOD: u16 = 244;
/// `WallID.Sandstone` (`:479`) / `HardenedSand` (`:537`) —
/// `PaintTheSand`'s walls, both painted with the TILE colour
/// (`WorldGen.cs:24684-24686`).
const WALL_SANDSTONE: u16 = 187;
const WALL_HARDENED_SAND: u16 = 216;
/// `WallID.SandstoneBrick` (`:173`) — `PaintThePyramids`'s wall
/// (`WorldGen.cs:24792`).
const WALL_SANDSTONE_BRICK: u16 = 34;

// --- the pass bodies ------------------------------------------------------

/// `Item.SetDefaults(5001)` / `SetDefaults(678)` into the first empty chest
/// slot (`WorldGen.cs:26598-26619`, `:26245-26256`): gated on
/// `chest.item[1].stack != 0`, the loops scan `for (int num = 1; num <
/// chest.maxItems; num++)` and write the item into the first slot with
/// `stack == 0`, breaking (`:26600-26607`, `:26613-26619`, `:26249-26255`).
/// Both defaults set `stack = 1` and prefix 0 (`Item.SetDefaults`). The
/// record's `slots` are the implicit-air compressed `chest.item[]`
/// (`save::ChestRecord`), so an out-of-range index reads air and the gap is
/// materialized on write (the `micro_surface::world_is_frozen_finish` idiom).
fn chest_addon_write(chest: &mut crate::save::ChestRecord, kind: u16) {
    // `chest.item[1].stack != 0` (`:26598`, `:26609`, `:26245`).
    if chest.slots.get(1).is_none_or(|s| s.stack == 0) {
        return;
    }
    let max_items = crate::wld::sections::chests::DEFAULT_MAX_ITEMS as usize;
    let empty = (1..max_items).find(|&k| chest.slots.get(k).is_none_or(|s| s.stack == 0));
    if let Some(k) = empty {
        if k >= chest.slots.len() {
            chest.slots.resize(
                k + 1,
                crate::save::ChestItem {
                    stack: 0,
                    kind: 0,
                    prefix: 0,
                },
            );
        }
        chest.slots[k] = crate::save::ChestItem {
            stack: 1,
            kind,
            prefix: 0,
        };
    }
}

/// `WorldGen.FinishDrunkGen` (`WorldGen.cs:26500-26622`): the drunk world's
/// whole-map repaint — the dungeon's monochrome re-roll, the jungle-grass
/// mud smoothing, the temple/Lihzahrd band at the fixed colour 16 and the
/// Lihzahrd wall-87 override.
pub(crate) fn finish_drunk_gen(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    let (width, height) = (world.width, world.height);

    // The palette re-roll (`:26502-26534`): the opener `Next(13, 25)`, then
    // one re-roll per dungeon brick of the full-world column-major scan.
    // The C#'s `flag`/`break` pair (`:26506`, `:26530`) is dead code —
    // `flag` is never set inside this loop — so the scan runs the whole map
    // and `color` leaves it on the LAST brick's roll: the sweep below paints
    // every dungeon brick with that single colour (a monochrome dungeon).
    let mut color = rng.range(13, 25) as u8;
    for x in 0..width {
        for y in 0..height {
            let Some(t) = world.tile(x, y) else {
                continue;
            };
            if !t.active() || !TILE_DUNGEON.contains(&t.kind) {
                continue;
            }
            if t.kind == TILE_PINK_BRICK {
                color = rng.range(13, 15) as u8;
                if rng.range(0, 2) == 0 {
                    color = rng.range(23, 25) as u8;
                }
            }
            if t.kind == TILE_GREEN_BRICK {
                color = rng.range(15, 19) as u8;
            }
            if t.kind == TILE_BLUE_BRICK {
                color = rng.range(19, 23) as u8;
            }
        }
    }

    // The fixed band colour (`:26503`) — the temple/Lihzahrd tiles and the
    // wall-87 override both take it.
    let b = 16u8;
    for k in 10..width - 10 {
        for l in 10..height - 10 {
            let i = world.index(k, l);
            let (kind, active, wall, frame_y) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall, t.frame_y)
            };
            if active && (TILE_DUNGEON.contains(&kind) || td::SET_CRACKED_BRICKS.has(kind)) {
                world.tiles[i].set_paint(color);
            }
            if WALL_DUNGEON.contains(&wall) {
                world.set_wall_paint(k, l, 25);
            }
            if active {
                // The jungle-grass mud smoothing (`:26549-26562`): the snow
                // 147 and ice 161 cells of the 3x3 around a jungle-grass 60
                // tile become mud 59.
                if kind == TILE_JUNGLE_GRASS {
                    for m in k - 1..=k + 1 {
                        for n in l - 1..=l + 1 {
                            let Some(u) = world.tile(m, n) else {
                                continue;
                            };
                            if u.kind == TILE_SNOW || u.kind == TILE_ICE {
                                let i = world.index(m, n);
                                world.tiles[i].kind = TILE_MUD;
                            }
                        }
                    }
                }
                // The temple band (`:26563-26583`): the Lihzahrd brick 226,
                // the jungle grass 60 standing on it, and the trap frames
                // 1-4, all at the fixed colour — gated on not-the-bees.
                let mut flag2 = false;
                if kind == TILE_LIHZAHRD_BRICK {
                    flag2 = true;
                }
                if kind == TILE_JUNGLE_GRASS
                    && world
                        .tile(k, l + 1)
                        .is_some_and(|u| u.kind == TILE_LIHZAHRD_BRICK)
                {
                    flag2 = true;
                }
                if kind == TILE_TRAPS && (1..=4).contains(&(frame_y as i32 / 18)) {
                    flag2 = true;
                }
                if flag2 && !opts.flags.contains(SeedFlags::NOT_THE_BEES) {
                    world.tiles[i].set_paint(b);
                }
            }
            // The Lihzahrd wall override (`:26585-26588`) sits OUTSIDE the
            // active block — an inactive cell with wall 87 repaints too.
            if wall == WALL_LIHZAHRD_BRICK {
                world.set_wall_paint(k, l, b);
            }
        }
    }
    // The chest add-ons (`WorldGen.cs:26591-26621`): vanilla walks the
    // 8000-slot sparse `Main.chest` array up to the first null (`:26591-26597`)
    // and per entry draws `Next(15)` then `Next(30)` UNCONDITIONALLY (the
    // `item[1].stack` tests only gate the writes):
    //   if (genRand.Next(15) == 0 && chest.item[1].stack != 0) → SetDefaults(5001)
    //   if (genRand.Next(30) == 0 && chest.item[1].stack != 0) → SetDefaults(678)
    // each into the first empty slot from index 1 ([`chest_addon_write`]).
    //
    // a02-FS1-3 — the count seam is the RECORD LIST, not the tile grid. In the
    // C# one entry exists per successful `PlaceChest` (`Chest.cs:518-537`
    // allocates the first null slot, `:555-567` creates the chest) and
    // worldgen never unsets one, so the count is exactly the placement count,
    // even when a later pass overwrites the chest's tiles. `world.chests` is
    // that list in the port, but only `chest_stock::stock_placed_chest` pushes
    // to it and it early-returns on the no-hook arm (`chest_stock.rs:341-343`):
    // a hook-less `generate()` records zero chests, so this loop draws ZERO
    // times where the C# would draw twice per placed chest. The draw count here
    // is only as faithful as the record list; the fix belongs at the placement
    // primitive (record the anchor — a `ChestRecord` or a `World` counter —
    // before the hook early-return). Do NOT substitute a tile scan: a chest
    // whose tiles a later pass overwrote still has a `Main.chest` entry, so a
    // tile count would undercount. The C# bound is `Main.maxChests` = 8000
    // (`Main.cs:1116`): `FindEmptyChest` returns -1 once the array is full, so
    // no entry exists past index 7999. a02-FS1-3: production always installs
    // the stock hook (`app/worldgen_job.rs` / `app/mod.rs`), so `world.chests`
    // is the placement-count record list the C# walks; the bound below is the
    // `Main.chest` array cap.
    for chest in world.chests.iter_mut().take(8000) {
        let roll_5001 = rng.range(0, 15);
        let roll_678 = rng.range(0, 30);
        if roll_5001 == 0 {
            chest_addon_write(chest, 5001);
        }
        if roll_678 == 0 {
            chest_addon_write(chest, 678);
        }
    }
}

/// `WorldGen.FinishGetGoodWorld` (`WorldGen.cs:26073-26258`): the For The
/// Worthy tail — the same dungeon palette re-roll (with its
/// `color() == 14` arm), the sweep at paint 17, the ash-lava arm and the
/// surface-grass conversion with its plant kills.
pub(crate) fn finish_get_good_world(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    // The plant kills' framing dispatch threads the pass's own genRand stream
    // (`Main.rand` = the shared FinalCleanup `fc_rng`, `finish_seeds.rs`'s
    // header): `kill_tile` takes the same `UnifiedRandom`, so pass `rng`
    // directly (B1/F4) instead of a fresh world-seeded stand-in.
    let (width, height) = (world.width, world.height);

    // The cloud-row scan (`:26075-26086`): vanilla walks the rows under the
    // surface and keeps the LAST row that holds a cloud (the inner `break`
    // only leaves the column loop), so `num` is the deepest cloud row below
    // the surface — the conversion arm below only rewrites the grass ABOVE
    // that line (`n < num`).
    let mut num = 0i32;
    let mut i = 20i32;
    while (i as f64) < world.world_surface {
        for j in 20..width - 20 {
            if world
                .tile(j, i)
                .is_some_and(|t| t.active() && td::SET_CLOUDS.has(t.kind))
            {
                num = i;
                break;
            }
        }
        i += 1;
    }

    // The palette re-roll (`:26087-26127`): the opener, then the column
    // scan that stops at the first column holding a dungeon brick — the
    // `flag`/`break` pair here is live code, unlike the drunk twin. The
    // `color() == 14` arm pins `b = 14` and skips the type rolls.
    let mut b = rng.range(13, 25) as u8;
    for k in 0..width {
        let mut flag = false;
        for l in 0..height {
            let (kind, active, paint) = {
                let t = &world.tiles[world.index(k, l)];
                (t.kind, t.active(), t.paint())
            };
            if !active || !TILE_DUNGEON.contains(&kind) {
                continue;
            }
            if paint == 14 {
                flag = true;
                b = 14;
                continue;
            }
            if kind == TILE_PINK_BRICK {
                flag = true;
                b = rng.range(13, 15) as u8;
                if rng.range(0, 2) == 0 {
                    b = rng.range(23, 25) as u8;
                }
            }
            if kind == TILE_GREEN_BRICK {
                flag = true;
                b = rng.range(15, 19) as u8;
            }
            if kind == TILE_BLUE_BRICK {
                flag = true;
                b = rng.range(19, 23) as u8;
            }
        }
        if flag {
            break;
        }
    }

    for m in 10..width - 10 {
        for n in 10..height - 10 {
            let i = world.index(m, n);
            let (kind, active, wall, frame_y) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall, t.frame_y)
            };
            if active && (TILE_DUNGEON.contains(&kind) || td::SET_CRACKED_BRICKS.has(kind)) {
                world.tiles[i].set_paint(b);
            }
            // `:26136-26139` — the dungeon walls keep the drunk pass's own
            // paint (it ran first) and not-the-bees worlds skip them.
            if WALL_DUNGEON.contains(&wall)
                && !opts.flags.contains(SeedFlags::DRUNK)
                && !opts.flags.contains(SeedFlags::NOT_THE_BEES)
            {
                world.set_wall_paint(m, n, b);
            }
            if active {
                // The temple band (`:26140-26163`) — paint 17, the same
                // three tile arms as the drunk pass.
                let mut flag2 = false;
                if kind == TILE_LIHZAHRD_BRICK {
                    flag2 = true;
                }
                if kind == TILE_JUNGLE_GRASS
                    && world
                        .tile(m, n + 1)
                        .is_some_and(|u| u.kind == TILE_LIHZAHRD_BRICK)
                {
                    flag2 = true;
                }
                if kind == TILE_TRAPS && (1..=4).contains(&(frame_y as i32 / 18)) {
                    flag2 = true;
                }
                if flag2 && !opts.flags.contains(SeedFlags::NOT_THE_BEES) {
                    world.tiles[i].set_paint(17);
                }
            }
            if wall == WALL_LIHZAHRD_BRICK {
                world.set_wall_paint(m, n, 25);
            }
            // The two world-shaping arms are active-only (`:26168`).
            if !active {
                continue;
            }
            // The ash-lava arm (`:26172-26180`): an ash tile whose 1-in-15
            // roll fires floods itself with lava — and deactivates itself
            // when the tile ABOVE it is ash too (the C# deactivates
            // `Main.tile[m, n]`, the ash cell itself, not the neighbour).
            if !opts.flags.contains(SeedFlags::REMIX) && kind == TILE_ASH && rng.range(0, 15) == 0 {
                if world.tile(m, n - 1).is_some_and(|u| u.kind == TILE_ASH) {
                    if let Some(t) = world.tile_mut(m, n) {
                        t.flags &= !FLAG_ACTIVE;
                    }
                }
                if let Some(t) = world.tile_mut(m, n) {
                    t.liquid = u8::MAX;
                    t.set_liquid_kind(LiquidKind::Lava);
                }
            }
            // The surface-grass conversion (`:26181-26235`).
            if !opts.flags.contains(SeedFlags::TENTH_ANNIVERSARY)
                && !opts.flags.contains(SeedFlags::NOT_THE_BEES)
                && n < num
                && kind == TILE_GRASS
            {
                let above = world.tile(m, n - 1).map(|u| u.kind).unwrap_or(0);
                if let Some(t) = world.tile_mut(m, n) {
                    t.kind = if opts.crimson {
                        TILE_CRIMSON_GRASS
                    } else {
                        TILE_CORRUPT_GRASS
                    };
                }
                // The two deactivate-only cases and the nine `KillTile`
                // cases — the above tile's kind decides, and `KillTile`
                // keeps it, so the cases stay mutually exclusive.
                if above == TILE_PLANTS || above == TILE_PLANTS2 {
                    if let Some(t) = world.tile_mut(m, n - 1) {
                        t.flags &= !FLAG_ACTIVE;
                    }
                }
                if matches!(
                    above,
                    TILE_SUNFLOWER
                        | TILE_VANITY_SAKURA
                        | TILE_VANITY_WILLOW
                        | TILE_IMMATURE_HERBS
                        | TILE_MATURE_HERBS
                        | TILE_SMALL_PILES
                        | TILE_LARGE_PILES
                        | TILE_LARGE_PILES2
                        | TILE_DYE_PLANTS
                ) {
                    kill_tile(world, m, n - 1, true, &mut rng.0);
                }
            }
        }
    }
    // The chest sweep (`WorldGen.cs:26238-26257`): one unconditional
    // `Next(10)` per `Main.chest` entry (`:26238-26244` walks the sparse array
    // to the first null); on roll 0 with `chest.item[1].stack != 0` the C#
    // writes `SetDefaults(678)` into the first empty slot from index 1
    // (`:26245-26256`, [`chest_addon_write`]).
    //
    // Same count seam as the drunk arm above (a02-FS1-3): production always
    // installs the stock hook, so `world.chests` is the placement-count record
    // list; the `min(8000)` is the C# `Main.chest` cap.
    for chest in world.chests.iter_mut().take(8000) {
        if rng.range(0, 10) == 0 {
            chest_addon_write(chest, 678);
        }
    }
}

/// `WorldGen.FinishTenthAnniversaryWorld` (`WorldGen.cs:24506-24551`): the
/// tenth-anniversary repaint — the six `PaintThe*` sweeps and the 1-in-4
/// boulder 138 → 665 conversion.
pub(crate) fn finish_tenth_anniversary_world(
    world: &mut World,
    rng: &mut Rng,
    opts: &GenOptions,
    sweep: Option<&mut super::chest_stock::ChestPrefixSweepHook<'_>>,
) {
    let (width, height) = (world.width, world.height);

    // The guard (`:24508`) — the C#'s
    // `(remix || (!notTheBees && !dontStarve)) && !remix` wording reduces
    // to `!remix && !notTheBees && !dontStarve`.
    if !opts.flags.contains(SeedFlags::REMIX)
        && !opts.flags.contains(SeedFlags::NOT_THE_BEES)
        && !opts.flags.contains(SeedFlags::DONT_STARVE)
    {
        // `:24510-24513` — the sky-island hallow conversion, gated on
        // `!getGoodWorldGen && !drunkWorldGen` (the anniversary world is
        // never drunk/getGood in vanilla; the port reads the flags the
        // same way). It draws on the shared FinalCleanup `genRand`
        // (`fc_rng`), exactly like the C# — the same stream the boulder
        // sweep below continues.
        if !opts.flags.contains(SeedFlags::FOR_THE_WORTHY)
            && !opts.flags.contains(SeedFlags::DRUNK)
        {
            convert_sky_islands(world, 2, true, &mut rng.0); // :24512
        }
        paint_the_dungeon(world, 24, 24); // :24514
        // `Main.onlyShimmerOceanWorldsGeneration` (`Main.cs:2885-2895`):
        // `drunkWorldGen && tenthAnniversaryWorldGen && !remixWorldGen &&
        // !everythingWorldGen && !notTheBees` — the same flag test as
        // `pipeline::only_shimmer_ocean_worlds` / `audio::
        // shimmer_ocean_generation`. On that mode C# skips the living-tree,
        // cloud and pyramid paints (`:24515-24528`).
        let shimmer_ocean = opts.flags.contains(SeedFlags::DRUNK)
            && opts.flags.contains(SeedFlags::TENTH_ANNIVERSARY)
            && !opts.flags.contains(SeedFlags::REMIX)
            && !opts.flags.contains(SeedFlags::ZENITH)
            && !opts.flags.contains(SeedFlags::NOT_THE_BEES);
        // `:24515-24518` — `!onlyShimmerOceanWorldsGeneration && !SecretSeed
        // .noSurface.Enabled`.
        if !shimmer_ocean
            && !opts
                .micro_flags
                .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
        {
            paint_the_living_trees(world, 12, 12); // :24517
        }
        paint_the_temple(world, 10, 5, opts); // :24519
        if !shimmer_ocean {
            paint_the_clouds(world, 12, 12); // :24520-24523
        }
        paint_the_sand(world, 7, 7); // :24524
        if !shimmer_ocean {
            paint_the_pyramids(world, 12, 12); // :24525-24528
        }
    }

    // The 1-in-4 boulder conversion (`:24530-24546`) — the C#'s `&&` chain
    // draws `Next(4)` first, so the port draws for every cell of the
    // interior whether or not the tile checks pass.
    if !opts.flags.contains(SeedFlags::FOR_THE_WORTHY) {
        for x in 50..width - 50 {
            for y in 50..height - 50 {
                if rng.range(0, 4) != 0 {
                    continue;
                }
                let i = world.index(x, y);
                let (kind, active, frame_x, frame_y) = {
                    let t = &world.tiles[i];
                    (t.kind, t.active(), t.frame_x, t.frame_y)
                };
                if active && kind == TILE_BOULDER && frame_x == 0 && frame_y == 0 {
                    for &(dx, dy) in &[(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
                        if let Some(t) = world.tile_mut(x + dx, y + dy) {
                            t.kind = TILE_LIFE_CRYSTAL_BOULDER;
                        }
                    }
                }
            }
        }
    }
    // `ImproveAllChestContents` (`:24547-24550`, body `:24987-25005` —
    // `GiveItemGoodPrefixes` `:25007-25029`, `PrefixItemFromOptions`
    // `:25031-25051`): on the anniversary world and `!getGoodWorldGen` the
    // sweep takes the class "good" prefixes. Its draws are DATA-DEPENDENT and
    // its metadata (`item.accessory`/`item.melee`/`PrefixLegacy.ItemSets`,
    // `CanHavePrefixes`, `TryGetPrefixStatMultipiers`) lives in tr-app, so
    // the app hands the faithful sweep in as `sweep`
    // (`chest_gen::chest_prefix_sweep_hook`); it runs here, after the boulder
    // loop, on the same FinalCleanup `genRand` stream (`rng`).
    if !opts.flags.contains(SeedFlags::FOR_THE_WORTHY) {
        if let Some(sweep) = sweep {
            sweep(&mut world.chests, rng);
        }
    }
}

/// `WorldGen.ConvertSkyIslands` (`WorldGen.cs:24945-24985`): the
/// anniversary world's sky-island conversion — every grass tile ABOVE the
/// deepest cloud row converts through `WorldGen.Convert(k, l, convertType)`
/// (the single-cell overload — the C3 hallow cell at type 2), its vanity
/// trees and surface plants die, and a 1-in-3 roll re-grows a forest tree
/// (`TryGrowingTreeByType(5, …)` = `GrowTree`, the `growth::grow_tree`
/// port). The caller passes `(2, growTrees: true)` (`:24512`).
///
/// The cloud-row scan (`:24947-24959`) keeps the LAST row holding a cloud
/// (the inner `break` only leaves the column loop — the FTW twin's
/// documented reading, `:26075-26086`); the conversion walk (`:24960-24984`)
/// runs `k` INCLUSIVE to `maxTilesX - 20` and `l` strictly below that row.
/// The above-cell kind is re-read AFTER the Convert (`:24973` — the C#
/// re-reads `tile3.type`), and the plant kill set is the C#'s three unsigned
/// ranges: 82-83 herbs, 185-187 piles, 227 dye plants (`:24974`).
/// `KillTile`'s gen-time `noItem` (`:64174-64177`) rides `no_item: true`
/// (the `finish_get_good_world` precedent).
fn convert_sky_islands(
    world: &mut World,
    convert_type: u8,
    grow_trees: bool,
    rng: &mut crate::UnifiedRandom,
) {
    // The cloud-row scan (`:24947-24959`).
    let mut num = 0i32;
    let mut i = 20i32;
    while (i as f64) < world.world_surface {
        for j in 20..world.width - 20 {
            if world
                .tile(j, i)
                .is_some_and(|t| t.active() && td::SET_CLOUDS.has(t.kind))
            {
                num = i;
                break;
            }
        }
        i += 1;
    }
    // The conversion walk (`:24960-24984`) — `k <= maxTilesX - 20`.
    for k in 20..=world.width - 20 {
        for l in 20..num {
            let grass = world
                .tile(k, l)
                .is_some_and(|t| t.active() && t.kind == TILE_GRASS);
            if !grass {
                continue;
            }
            // `:24968-24971` — the vanity sakura/willow above dies first.
            let above = world.tile(k, l - 1).map(|u| u.kind).unwrap_or(0);
            if above == TILE_VANITY_SAKURA || above == TILE_VANITY_WILLOW {
                kill_tile(world, k, l - 1, true, rng);
            }
            // `:24972` — the single-cell Convert. The caller's type 2 is
            // the C3 hallow cell; any other type is unported here (the
            // only C# call site passes 2).
            if convert_type == 2 {
                // `:24972` — the single-cell Convert; every cell's tree
                // cross-kill / frame rolls ride the ONE caller `genRand`
                // (`:56317`), not a per-cell `world.seed` re-seed (a03-P4-1).
                crate::spread::convert_hallow_cell_rng(world, k, l, rng);
            }
            // `:24973-24977` — the plant kills, on the POST-Convert read.
            let above = world.tile(k, l - 1).map(|u| u.kind).unwrap_or(0);
            if matches!(above, 82 | 83 | 185 | 186 | 187 | 227) {
                kill_tile(world, k, l - 1, true, rng);
            }
            // `:24978-24981` — the 1-in-3 forest-tree roll
            // (`TryGrowingTreeByType(5, …)`'s case-5 arm, `:30650-30652`).
            if grow_trees && rng.next_max(3) == 0 {
                crate::growth::grow_tree(world, k, l, rng);
            }
        }
    }
}

// --- the PaintThe* sweeps ------------------------------------------------

/// `WorldGen.PaintTheDungeon` (`WorldGen.cs:24865-24893`): the dungeon
/// bricks + the cracked ones and every dungeon wall, plus the platform
/// frames 6-12 band.
fn paint_the_dungeon(world: &mut World, tile_paint: u8, wall_paint: u8) {
    for x in 0..world.width {
        for y in 0..world.height {
            let i = world.index(x, y);
            let (kind, active, wall, frame_y) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall, t.frame_y)
            };
            if active {
                if TILE_DUNGEON.contains(&kind) || td::SET_CRACKED_BRICKS.has(kind) {
                    world.tiles[i].set_paint(tile_paint);
                }
                if kind == TILE_PLATFORM && (6..=12).contains(&(frame_y as i32 / 18)) {
                    world.tiles[i].set_paint(tile_paint);
                }
            }
            if WALL_DUNGEON.contains(&wall) {
                world.set_wall_paint(x, y, wall_paint);
            }
        }
    }
}

/// `WorldGen.GetVineTop` (`WorldGen.cs:64049-64062`): the first non-vine
/// cell above a vine column (the walk stops at row 20). The port's
/// out-of-bounds read is air, exactly like `Framing.GetTileSafely`, so a
/// vine column running to the map edge stops at the edge.
fn vine_top(world: &World, x: i32, y: i32) -> (i32, i32) {
    let vx = x;
    let mut vy = y;
    if world
        .tile(vx, vy)
        .is_some_and(|t| td::SET_IS_VINE.has(t.kind))
    {
        while vy > 20
            && world
                .tile(vx, vy)
                .is_some_and(|t| t.active() && td::SET_IS_VINE.has(t.kind))
        {
            vy -= 1;
        }
    }
    (vx, vy)
}

/// `WorldGen.PaintTheLivingTrees` (`WorldGen.cs:24895-24943`): the
/// living-wood wall, the wood 191 and leaf 192, the vines whose top cell is
/// a leaf block and the 187 run walking down to a leaf block.
fn paint_the_living_trees(world: &mut World, tree_paint: u8, wall_paint: u8) {
    for x in 0..world.width {
        for y in 0..world.height {
            let i = world.index(x, y);
            let (kind, active, wall) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall)
            };
            if active {
                // The chain order is the C#'s (`:24907-24923`) — the wall
                // arm wins over the tile arms.
                if wall == WALL_LIVING_WOOD {
                    world.tiles[i].set_paint(tree_paint);
                } else if kind == TILE_LEAF_BLOCK || kind == TILE_LIVING_WOOD {
                    world.tiles[i].set_paint(tree_paint);
                } else if kind == TILE_VINES || kind == TILE_VINE_FLOWERS {
                    let (tx, ty) = vine_top(world, x, y);
                    if world.tile(tx, ty).is_some_and(|u| u.kind == TILE_LEAF_BLOCK) {
                        world.tiles[i].set_paint(tree_paint);
                    }
                } else if kind == TILE_LARGE_PILES2 {
                    // The walk down the 187 run: the first non-187 cell
                    // below decides (out of bounds reads are air).
                    let mut num = 0i32;
                    let mut below = kind;
                    while below == TILE_LARGE_PILES2 {
                        num += 1;
                        below = world.tile(x, y + num).map(|u| u.kind).unwrap_or(0);
                    }
                    if below == TILE_LEAF_BLOCK {
                        world.tiles[i].set_paint(tree_paint);
                    }
                }
            }
            if wall == WALL_LIVING_WOOD {
                world.set_wall_paint(x, y, wall_paint);
            }
        }
    }
}

/// `WorldGen.PaintTheTemple` (`WorldGen.cs:24800-24844`): the Lihzahrd
/// brick 226, the jungle plants 61 standing on it and the trap frames 1-4,
/// plus the Lihzahrd wall 87. The C#'s not-the-bees branch paints 0
/// (`:24828-24835`); the whole sweep is already gated on it (`:24508`), so
/// the branch is dead inside the port's pipeline and is kept only for
/// fidelity.
fn paint_the_temple(world: &mut World, tile_paint: u8, wall_paint: u8, opts: &GenOptions) {
    for x in 10..world.width - 10 {
        for y in 10..world.height - 10 {
            let i = world.index(x, y);
            let (kind, active, wall, frame_y) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall, t.frame_y)
            };
            if active {
                let mut flag = false;
                if kind == TILE_LIHZAHRD_BRICK {
                    flag = true;
                }
                if kind == TILE_JUNGLE_PLANTS
                    && world
                        .tile(x, y + 1)
                        .is_some_and(|u| u.kind == TILE_LIHZAHRD_BRICK)
                {
                    flag = true;
                }
                if kind == TILE_TRAPS && (1..=4).contains(&(frame_y as i32 / 18)) {
                    flag = true;
                }
                if flag {
                    let paint = if opts.flags.contains(SeedFlags::NOT_THE_BEES) {
                        0
                    } else {
                        tile_paint
                    };
                    world.tiles[i].set_paint(paint);
                }
            }
            if wall == WALL_LIHZAHRD_BRICK {
                world.set_wall_paint(x, y, wall_paint);
            }
        }
    }
}

/// `WorldGen.PaintTheClouds` (`WorldGen.cs:24846-24864`): the cloud tiles
/// and the cloud walls.
fn paint_the_clouds(world: &mut World, tile_paint: u8, wall_paint: u8) {
    for x in 0..world.width {
        for y in 0..world.height {
            let i = world.index(x, y);
            let (kind, active, wall) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall)
            };
            if active && td::SET_CLOUDS.has(kind) {
                world.tiles[i].set_paint(tile_paint);
            }
            if wall == WALL_CLOUD {
                world.set_wall_paint(x, y, wall_paint);
            }
        }
    }
}

/// `WorldGen.PaintTheSand` (`WorldGen.cs:24654-24690`): the sand triple and
/// — below the surface — their stalactite/pile neighbours, plus the
/// sandstone/hardened-sand walls. `_wall_paint` is the C#'s unused
/// parameter: every wall takes the TILE colour.
fn paint_the_sand(world: &mut World, tile_paint: u8, _wall_paint: u8) {
    for x in 20..world.width - 20 {
        for y in 20..world.height - 20 {
            let i = world.index(x, y);
            let (kind, active, wall) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall)
            };
            if active && (kind == TILE_SAND || kind == TILE_SANDSTONE || kind == TILE_HARDENED_SAND) {
                world.tiles[i].set_paint(tile_paint);
                if (y as f64) > world.world_surface {
                    let up1 = world.tile(x, y - 1).map(|u| u.kind).unwrap_or(0);
                    let up2 = world.tile(x, y - 2).map(|u| u.kind).unwrap_or(0);
                    let down1 = world.tile(x, y + 1).map(|u| u.kind).unwrap_or(0);
                    let down2 = world.tile(x, y + 2).map(|u| u.kind).unwrap_or(0);
                    let (i_up1, i_up2) = (world.index(x, y - 1), world.index(x, y - 2));
                    let (i_dn1, i_dn2) = (world.index(x, y + 1), world.index(x, y + 2));
                    if matches!(up1, 165 | 185 | 186 | 187) {
                        world.tiles[i_up1].set_paint(tile_paint);
                    }
                    if matches!(up2, 165 | 185 | 186 | 187) {
                        world.tiles[i_up2].set_paint(tile_paint);
                    }
                    if down1 == TILE_STALACTITE {
                        world.tiles[i_dn1].set_paint(tile_paint);
                    }
                    if down2 == TILE_STALACTITE {
                        world.tiles[i_dn2].set_paint(tile_paint);
                    }
                }
            }
            if wall == WALL_SANDSTONE || wall == WALL_HARDENED_SAND {
                world.set_wall_paint(x, y, tile_paint);
            }
        }
    }
}

/// `WorldGen.PaintThePyramids` (`WorldGen.cs:24781-24798`): the sandstone
/// brick 151 and the sandstone-brick wall 34.
fn paint_the_pyramids(world: &mut World, tile_paint: u8, wall_paint: u8) {
    for x in 0..world.width {
        for y in 0..world.height {
            let i = world.index(x, y);
            let (kind, active, wall) = {
                let t = &world.tiles[i];
                (t.kind, t.active(), t.wall)
            };
            if active && kind == TILE_SANDSTONE_BRICK {
                world.tiles[i].set_paint(tile_paint);
            }
            if wall == WALL_SANDSTONE_BRICK {
                world.set_wall_paint(x, y, wall_paint);
            }
        }
    }
}

/// `WorldGen.FinishTenthAnniversaryWorldPaintTreesAndMushrooms`
/// (`WorldGen.cs:24500-24505`): `PaintTheTrees()` then `PaintTheMushrooms()`,
/// called between `FinalizeSecretSeeds` and `ShimmerCleanUp` on the shared
/// FinalCleanup stream (`:22668`).
pub(crate) fn finish_tenth_anniversary_world_paint_trees_and_mushrooms(
    world: &mut World,
    rng: &mut Rng,
) {
    paint_the_trees(world, rng);
    paint_the_mushrooms(world, rng);
}

/// `WorldGen.PaintTheTrees` (`WorldGen.cs:24620-24653`).
fn paint_the_trees(world: &mut World, rng: &mut Rng) {
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let start = if remix { world.world_surface as i32 } else { 20 };
    let (width, height) = (world.width, world.height);
    let mut b = rng.range(1, 13) as u8;
    let mut flag = false;
    for x in 20..width - 20 {
        let mut flag2 = false;
        for y in start..height - 20 {
            if let Some(t) = world.tile_mut(x, y) {
                if t.active() && matches!(t.kind, 5 | 323 | 596 | 616) {
                    t.set_paint(b);
                    flag2 = true;
                    flag = true;
                }
            }
        }
        if flag && !flag2 {
            flag = false;
            b += 1;
            if b > 12 {
                b = 1;
            }
        }
    }
}

/// `WorldGen.PaintTheMushrooms` (`WorldGen.cs:24553-24619`).
fn paint_the_mushrooms(world: &mut World, rng: &mut Rng) {
    let (width, height) = (world.width, world.height);
    let mut num = height - 20;
    let mut b = rng.range(1, 13) as u8;
    if world.seeds.contains(SeedFlags::REMIX) {
        b = 2;
        num = height - 500;
        let mut num2 = rng.range(5, 31);
        if rng.range(0, 2) == 0 {
            num2 = rng.range(5, 16);
        }
        for i in 20..width - 20 {
            if num2 > 0 && i % num2 == 0 {
                b += 1;
                if b > 12 {
                    b = 1;
                }
            }
            for j in (height - 450).max(0)..height - 20 {
                paint_mushroom_cell(world, i, j, b);
            }
        }
    }
    b = rng.range(1, 13) as u8;
    let mut num3 = 0i32;
    for k in 20..width - 20 {
        for l in 20..num {
            if paint_mushroom_cell(world, k, l, b) {
                num3 = 10;
            }
        }
        num3 -= 1;
        if num3 == 0 {
            b += rng.range(1, 3) as u8;
            if b > 12 {
                b = 1;
            }
        }
    }
}

/// One cell of `PaintTheMushrooms`: the six mushroom kinds (plus the
/// `519`/`frameY == 90` arm) take the tile paint; walls 80/74 take the wall
/// paint. Returns whether anything was painted.
fn paint_mushroom_cell(world: &mut World, x: i32, y: i32, b: u8) -> bool {
    let (is_mushroom, is_wall) = match world.tile(x, y) {
        Some(t) => (
            t.active()
                && (matches!(t.kind, 70 | 578 | 190 | 71 | 528)
                    || (t.kind == 519 && t.frame_y == 90)),
            t.wall == 80 || t.wall == 74,
        ),
        None => return false,
    };
    if is_mushroom {
        if let Some(t) = world.tile_mut(x, y) {
            t.set_paint(b);
        }
    }
    if is_wall {
        world.set_wall_paint(x, y, b);
    }
    is_mushroom || is_wall
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::SeedFlags;
    use crate::tile::FLAG_ACTIVE;
    use crate::world::World;

    /// A small all-air test world with the surface row pinned.
    fn air(width: i32, height: i32, surface: f64) -> World {
        let mut world = World::new("t".into(), width, height);
        world.world_surface = surface;
        world
    }

    /// Places an active tile of `kind` with the given frame at `(x, y)`.
    fn put(world: &mut World, x: i32, y: i32, kind: u16) {
        let i = world.index(x, y);
        world.tiles[i].kind = kind;
        world.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// Puts the wall `wall` at `(x, y)` (a wall exists on an inactive cell).
    fn wall(world: &mut World, x: i32, y: i32, wall: u16) {
        let i = world.index(x, y);
        world.tiles[i].wall = wall;
    }

    fn opts(flags: u16, crimson: bool) -> GenOptions {
        GenOptions {
            flags: SeedFlags::from(flags),
            crimson,
            ..Default::default()
        }
    }

    fn streams(seed: u64) -> Streams<'static> {
        Streams::new(seed)
    }

    /// The drunk world's dungeon is monochrome: the sweep paints every
    /// dungeon brick with the LAST re-roll's colour, whichever brick rolled
    /// it, and the fixed band colour takes over the temple/Lihzahrd side.
    #[test]
    fn drunk_dungeon_bricks_and_walls_carry_the_band_paint() {
        let mut world = air(200, 140, 100.0);
        put(&mut world, 100, 60, TILE_BLUE_BRICK);
        put(&mut world, 120, 70, TILE_PINK_BRICK);
        wall(&mut world, 120, 70, 7); // a dungeon wall rides the pink brick
        wall(&mut world, 130, 80, WALL_LIHZAHRD_BRICK); // inactive cell + wall 87
        put(&mut world, 140, 90, TILE_TRAPS);
        let i = world.index(140, 90);
        world.tiles[i].frame_y = 18; // frame 1
        put(&mut world, 150, 100, TILE_JUNGLE_GRASS);
        put(&mut world, 151, 100, TILE_SNOW);
        let flags = opts(SeedFlags::DRUNK, false);
        let streams = &mut streams(5);
        finish_drunk_gen(&mut world, &mut streams.pass_rng(), &flags);

        let blue = world.tiles[world.index(100, 60)].paint();
        let pink = world.tiles[world.index(120, 70)].paint();
        assert_eq!(blue, pink, "the drunk dungeon is one colour");
        assert!(
            (13..=24).contains(&blue),
            "dungeon paint {blue} is outside the 13..25 band"
        );
        assert_eq!(world.wall_paint(120, 70), 25, "wallDungeon paints 25");
        assert_eq!(
            world.wall_paint(130, 80),
            16,
            "the Lihzahrd wall 87 paints the band colour"
        );
        assert_eq!(
            world.tiles[world.index(140, 90)].paint(),
            16,
            "the trap frame-1 band paints 16"
        );
        assert_eq!(
            world.tiles[world.index(151, 100)].kind,
            TILE_MUD,
            "the snow neighbour of a jungle-grass tile turns to mud"
        );
    }

    /// The FTW surface conversion: grass above the cloud row becomes the
    /// evil grass (23 corruption / 199 crimson), its plant tiles above go
    /// with it, and grass below the cloud row is untouched.
    #[test]
    fn ftw_surface_grass_converts_above_the_cloud_row() {
        for (crimson, want) in [(false, TILE_CORRUPT_GRASS), (true, TILE_CRIMSON_GRASS)] {
            let mut world = air(200, 140, 70.0);
            put(&mut world, 100, 55, 189); // a cloud tile: `num` lands on 55
            put(&mut world, 50, 40, TILE_GRASS);
            put(&mut world, 50, 39, TILE_PLANTS);
            put(&mut world, 60, 40, TILE_GRASS);
            put(&mut world, 60, 39, TILE_SUNFLOWER);
            put(&mut world, 70, 65, TILE_GRASS); // below `num`: untouched
            let flags = opts(SeedFlags::FOR_THE_WORTHY, crimson);
            let streams = &mut streams(9);
            finish_get_good_world(&mut world, &mut streams.pass_rng(), &flags);

            assert_eq!(world.tiles[world.index(50, 40)].kind, want);
            assert!(
                !world.tiles[world.index(50, 39)].active(),
                "the plant above the converted grass deactivates"
            );
            assert_eq!(
                world.tiles[world.index(60, 40)].kind,
                want,
                "the sunflower arm converts the grass too"
            );
            assert!(
                !world.tiles[world.index(60, 39)].active(),
                "KillTile removed the sunflower above the converted grass"
            );
            assert_eq!(
                world.tiles[world.index(70, 65)].kind,
                TILE_GRASS,
                "grass below the cloud row stays grass"
            );
        }
    }

    /// The ash-lava arm: an ash tile whose 1-in-15 roll fires floods itself
    /// with lava (and stays ash); a bulk patch guarantees the roll fires at
    /// least once.
    #[test]
    fn ftw_ash_tiles_flood_with_lava() {
        let mut world = air(200, 140, 70.0);
        for x in 20..180 {
            for y in 20..60 {
                put(&mut world, x, y, TILE_ASH);
            }
        }
        let flags = opts(SeedFlags::FOR_THE_WORTHY, false);
        let streams = &mut streams(11);
        finish_get_good_world(&mut world, &mut streams.pass_rng(), &flags);

        let lava = world
            .tiles
            .iter()
            .filter(|t| t.liquid == u8::MAX)
            .count();
        assert!(lava > 0, "no ash tile took the 1-in-15 lava roll");
        for (idx, t) in world.tiles.iter().enumerate() {
            if t.liquid == u8::MAX {
                let x = (idx % world.width as usize) as i32;
                let y = (idx / world.width as usize) as i32;
                assert_eq!(t.kind, TILE_ASH, "lava flooded a non-ash tile at {x},{y}");
                assert_eq!(t.liquid_kind(), LiquidKind::Lava);
                // The ash under ash deactivates; the top row (air above)
                // stays active.
                let ash_above = world.tile(x, y - 1).is_some_and(|u| u.kind == TILE_ASH);
                assert_eq!(
                    t.active(),
                    !ash_above,
                    "the ash/lava activation at {x},{y} does not match the C# arm"
                );
            }
        }
    }

    /// The tenth-anniversary sweeps repaint each family with its own pair:
    /// the dungeon 24/24, the temple 10/5, the clouds 12/12, the sand 7/7
    /// and the pyramids 12/12 (tiles and walls alike).
    #[test]
    fn anniversary_sweeps_paint_each_family() {
        let mut world = air(200, 140, 100.0);
        put(&mut world, 100, 60, TILE_BLUE_BRICK);
        wall(&mut world, 100, 60, 7);
        put(&mut world, 110, 80, TILE_LIHZAHRD_BRICK);
        wall(&mut world, 110, 80, WALL_LIHZAHRD_BRICK);
        put(&mut world, 120, 100, TILE_SAND);
        wall(&mut world, 120, 100, WALL_SANDSTONE);
        put(&mut world, 130, 50, 189); // cloud tile
        wall(&mut world, 130, 50, WALL_CLOUD);
        put(&mut world, 140, 110, TILE_SANDSTONE_BRICK);
        wall(&mut world, 140, 110, WALL_SANDSTONE_BRICK);
        put(&mut world, 150, 60, TILE_LEAF_BLOCK);
        wall(&mut world, 150, 60, WALL_LIVING_WOOD);
        put(&mut world, 150, 61, TILE_VINES);
        put(&mut world, 150, 62, TILE_VINES);
        let flags = opts(SeedFlags::TENTH_ANNIVERSARY, false);
        let streams = &mut streams(13);
        finish_tenth_anniversary_world(&mut world, &mut streams.pass_rng(), &flags, None);

        assert_eq!(world.tiles[world.index(100, 60)].paint(), 24);
        assert_eq!(world.wall_paint(100, 60), 24);
        assert_eq!(world.tiles[world.index(110, 80)].paint(), 10);
        assert_eq!(world.wall_paint(110, 80), 5);
        assert_eq!(world.tiles[world.index(120, 100)].paint(), 7);
        assert_eq!(world.wall_paint(120, 100), 7);
        assert_eq!(world.tiles[world.index(130, 50)].paint(), 12);
        assert_eq!(world.wall_paint(130, 50), 12);
        assert_eq!(world.tiles[world.index(140, 110)].paint(), 12);
        assert_eq!(world.wall_paint(140, 110), 12);
        assert_eq!(world.tiles[world.index(150, 60)].paint(), 12);
        assert_eq!(world.wall_paint(150, 60), 12);
        // The vine arm: both vine cells walk up to the leaf block and take
        // the living-tree paint.
        assert_eq!(world.tiles[world.index(150, 61)].paint(), 12);
        assert_eq!(world.tiles[world.index(150, 62)].paint(), 12);
    }

    /// The 1-in-4 boulder conversion: every anchored 2x2 group either stays
    /// 138 or turns 665 wholesale, and a struck anchor never leaves its
    /// group half-converted.
    #[test]
    fn anniversary_converts_boulders_in_whole_2x2_groups() {
        let mut world = air(400, 200, 100.0);
        for bx in (60..340).step_by(4) {
            for by in (80..160).step_by(4) {
                for &(dx, dy) in &[(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
                    let i = world.index(bx + dx, by + dy);
                    world.tiles[i].kind = TILE_BOULDER;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                    world.tiles[i].frame_x = (dx * 18) as i16;
                    world.tiles[i].frame_y = (dy * 18) as i16;
                }
            }
        }
        let flags = opts(SeedFlags::TENTH_ANNIVERSARY, false);
        let streams = &mut streams(17);
        finish_tenth_anniversary_world(&mut world, &mut streams.pass_rng(), &flags, None);

        let mut converted = 0usize;
        for bx in (60..340).step_by(4) {
            for by in (80..160).step_by(4) {
                let struck = world.tiles[world.index(bx, by)].kind == TILE_LIFE_CRYSTAL_BOULDER;
                if struck {
                    converted += 1;
                }
                // A group is all-or-nothing: the struck anchors take their
                // four cells, the untouched ones leave all four as boulders.
                for &(dx, dy) in &[(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
                    let kind = world.tiles[world.index(bx + dx, by + dy)].kind;
                    let want = if struck {
                        TILE_LIFE_CRYSTAL_BOULDER
                    } else {
                        TILE_BOULDER
                    };
                    assert_eq!(
                        kind, want,
                        "the group at {bx},{by} did not convert wholesale"
                    );
                }
            }
        }
        assert!(converted > 0, "no boulder group took the 1-in-4 roll");
    }

    // --- ConvertSkyIslands (W4-f25 closeout, WRITTEN NOT RUN) --------------

    /// The conversion walk: grass above the deepest cloud row becomes 109
    /// (the C3 single-cell hallow), grass at/below the row stays 2, the
    /// vanity tree and the herb above a converted cell die (`:24968-24977`),
    /// and the grass wall 63 converts to 70 (`:55733-55736`,
    /// `WallID.cs:11`'s Conversion.Grass). `grow_trees` is off so the
    /// witness pins the conversion, not the growth roll.
    #[test]
    fn sky_islands_hallow_the_grass_above_the_cloud_row() {
        let mut world = air(200, 140, 100.0);
        put(&mut world, 100, 55, 189); // the cloud tile: `num` lands on 55
        put(&mut world, 60, 40, TILE_GRASS);
        wall(&mut world, 60, 40, 63); // the grass wall rides the grass cell
        put(&mut world, 60, 39, TILE_VANITY_SAKURA);
        put(&mut world, 70, 40, TILE_GRASS);
        put(&mut world, 70, 39, TILE_IMMATURE_HERBS);
        put(&mut world, 80, 40, TILE_GRASS);
        put(&mut world, 80, 39, TILE_DYE_PLANTS);
        put(&mut world, 90, 55, TILE_GRASS); // AT the cloud row: l < num skips it
        let mut rng = crate::UnifiedRandom::new(3);
        convert_sky_islands(&mut world, 2, false, &mut rng);

        assert_eq!(world.tiles[world.index(60, 40)].kind, 109);
        assert_eq!(world.tiles[world.index(60, 40)].wall, 70, "the wall half");
        assert!(
            !world.tiles[world.index(60, 39)].active(),
            "the sakura above the converted grass dies first (:24968-24971)"
        );
        assert_eq!(world.tiles[world.index(70, 40)].kind, 109);
        assert!(
            !world.tiles[world.index(70, 39)].active(),
            "the herb 82 dies on the post-Convert read (:24973-24977)"
        );
        assert_eq!(world.tiles[world.index(80, 40)].kind, 109);
        assert!(
            !world.tiles[world.index(80, 39)].active(),
            "the dye plant 227 is the third kill-range member"
        );
        assert_eq!(
            world.tiles[world.index(90, 55)].kind,
            TILE_GRASS,
            "grass AT the cloud row is outside l < num"
        );
    }

    /// The growTrees arm: a wide grass field above the cloud row guarantees
    /// 1-in-3 hits; a hit's `GrowTree` plants kind-5 trunk cells in the air
    /// above the converted 109 ground (the flat stone row 41 is the ground
    /// check's soil — `grow_tree` walks only saplings, so the grass row 40
    /// itself is the ground `j`), and the field itself is fully hallowed.
    #[test]
    fn sky_islands_grow_trees_on_the_one_in_three_roll() {
        let mut world = air(200, 140, 100.0);
        put(&mut world, 100, 55, 189);
        for x in 30..170 {
            put(&mut world, x, 40, TILE_GRASS);
            put(&mut world, x, 41, 1); // the flat stone soil row
        }
        let mut rng = crate::UnifiedRandom::new(7);
        convert_sky_islands(&mut world, 2, true, &mut rng);

        let mut trunks = 0usize;
        for x in 30..170 {
            assert_eq!(
                world.tiles[world.index(x, 40)].kind,
                109,
                "the whole field hallow-converts"
            );
            for y in 20..40 {
                if world.tiles[world.index(x, y)].kind == 5 {
                    trunks += 1;
                }
            }
        }
        assert!(trunks > 0, "no 1-in-3 GrowTree roll fired over 140 columns");
    }

    /// The anniversary wrapper's gate: the plain anniversary world runs the
    /// conversion (grass above the cloud row → 109 before the paint sweeps);
    /// the anniversary+drunk and anniversary+getGood combos skip it
    /// (`:24510-24512`'s `!getGoodWorldGen && !drunkWorldGen`).
    #[test]
    fn anniversary_gate_runs_sky_islands_but_drunk_and_get_good_skip_it() {
        for (extra, converts) in [
            (0u16, true),
            (SeedFlags::DRUNK, false),
            (SeedFlags::FOR_THE_WORTHY, false),
        ] {
            let mut world = air(200, 140, 100.0);
            put(&mut world, 100, 55, 189);
            put(&mut world, 60, 40, TILE_GRASS);
            let flags = opts(SeedFlags::TENTH_ANNIVERSARY | extra, false);
            let streams = &mut streams(23);
            finish_tenth_anniversary_world(&mut world, &mut streams.pass_rng(), &flags, None);
            let kind = world.tiles[world.index(60, 40)].kind;
            if converts {
                assert_eq!(kind, 109, "the plain anniversary world converts");
            } else {
                assert_eq!(kind, TILE_GRASS, "the combo seeds skip :24512");
            }
        }
    }

    // --- the chest add-on count seam (a02-FS1-3) ---------------------------

    /// One `World.chests` record for a chest anchored at `(x, y)` with an
    /// empty slot list — slot 1 reads air, so the `item[1].stack != 0`
    /// add-on gate refuses both writes and only the draws advance.
    fn chest_record(x: i32, y: i32) -> crate::save::ChestRecord {
        crate::save::ChestRecord {
            x,
            y,
            name: String::new(),
            slots: Vec::new(),
            max_items: 40,
        }
    }

    /// The two chest add-on loops draw over `World.chests.len()`:
    /// `finish_drunk_gen` takes `Next(15)` + `Next(30)` per record
    /// (`:26591-26621`) and `finish_get_good_world` one `Next(10)`
    /// (`:26238-26257`). An all-air world makes every other draw of those
    /// passes vanish except their palette opener `range(13, 25)`, so two
    /// identical streams must stay exactly `1` draw apart with no records and
    /// `1 + 2n` / `1 + n` apart with `n` records. The records here carry no
    /// slots, so the `item[1].stack != 0` write gate stays closed and the
    /// streams are the draw-only comparison.
    ///
    /// This pins the SEAM (the loop count is the record count), not the
    /// pipeline: a hook-less `generate()` leaves `world.chests` empty
    /// (`chest_stock.rs:341-343`), which is why both loops draw nothing there
    /// — the documented a02-FS1-3 limitation in the module header.
    #[test]
    fn chest_addon_loops_draw_per_recorded_chest() {
        for count in [0usize, 3] {
            // The drunk arm: `Next(15)` + `Next(30)` per chest.
            let mut world = air(200, 140, 100.0);
            for n in 0..count {
                world.chests.push(chest_record(50 + 3 * n as i32, 60));
            }
            let flags = opts(SeedFlags::DRUNK, false);
            let mut got = streams(5).pass_rng();
            finish_drunk_gen(&mut world, &mut got, &flags);

            let mut want = streams(5).pass_rng();
            let _ = want.range(13, 25); // the palette opener
            for _ in 0..count {
                let _ = want.range(0, 15);
                let _ = want.range(0, 30);
            }
            assert_eq!(got, want, "drunk arm: {count} chests line up");

            // The For the Worthy arm: one `Next(10)` per chest.
            let mut world = air(200, 140, 100.0);
            for n in 0..count {
                world.chests.push(chest_record(50 + 3 * n as i32, 60));
            }
            let flags = opts(SeedFlags::FOR_THE_WORTHY, false);
            let mut got = streams(5).pass_rng();
            finish_get_good_world(&mut world, &mut got, &flags);

            let mut want = streams(5).pass_rng();
            let _ = want.range(13, 25); // the palette opener
            for _ in 0..count {
                let _ = want.range(0, 10);
            }
            assert_eq!(got, want, "FTW arm: {count} chests line up");
        }
    }

    /// c3272: `FinishDrunkGen` chest add-ons (`WorldGen.cs:26591-26621`):
    /// unconditional `Next(15)` then `Next(30)` per record, and on roll 0 with
    /// `chest.item[1].stack != 0` `SetDefaults(5001)` / `SetDefaults(678)`
    /// into the first empty slot from index 1 (`:26598-26620`). The stream
    /// values below are `UnifiedRandom` draws after the `range(13, 25)`
    /// opener: seed 730 → 14, 0, 0 (both inserts, 5001 then 678); seed 11 →
    /// 18, 0, 13 (5001 only); seed 39 → 14, 3, 0 (678 only); seed 0 →
    /// 21, 12, 23 (neither).
    #[test]
    fn c3272_drunk_chest_addons_write_5001_and_678() {
        let item = |kind: u16| crate::save::ChestItem {
            stack: 1,
            kind,
            prefix: 0,
        };
        let empty = crate::save::ChestItem {
            stack: 0,
            kind: 0,
            prefix: 0,
        };
        let run = |seed: u64, slots: Vec<crate::save::ChestItem>| {
            let mut world = air(200, 140, 100.0);
            world.chests.push(crate::save::ChestRecord {
                x: 50,
                y: 60,
                name: String::new(),
                slots,
                max_items: 40,
            });
            let flags = opts(SeedFlags::DRUNK, false);
            let mut rng = streams(seed).pass_rng();
            finish_drunk_gen(&mut world, &mut rng, &flags);
            world.chests.remove(0)
        };

        // Seed 730: both rolls fire — 5001 at slot 2, 678 at slot 3 (the
        // second C# `item[1].stack` re-read still sees the filled slot 1).
        let got = run(730, vec![item(10), item(11)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11), item(5001), item(678)],
            "seed 730: Next(15) == 0 and Next(30) == 0"
        );
        // Seed 11: Next(15) == 0, Next(30) == 13 → 5001 only.
        let got = run(11, vec![item(10), item(11)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11), item(5001)],
            "seed 11: 5001 only"
        );
        // Seed 39: Next(15) == 3, Next(30) == 0 → 678 only.
        let got = run(39, vec![item(10), item(11)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11), item(678)],
            "seed 39: 678 only"
        );
        // Seed 0: both rolls miss → no write and no slot materialized.
        let got = run(0, vec![item(10), item(11)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11)],
            "seed 0: neither roll fires"
        );
        // The `item[1].stack != 0` gate: an absent or explicitly empty slot 1
        // refuses both inserts even when both rolls fire (seed 730).
        let got = run(730, vec![item(10)]);
        assert_eq!(got.slots, vec![item(10)], "slot 1 absent: no write");
        let got = run(730, vec![item(10), empty, item(12)]);
        assert_eq!(
            got.slots,
            vec![item(10), empty, item(12)],
            "slot 1 empty: no write"
        );
        // The scan starts at index 1 and takes the first empty slot: the gap
        // at 2 takes 5001 and 678 skips the filled 3 to the gap at 4.
        let got = run(730, vec![item(10), item(11), empty, item(12)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11), item(5001), item(12), item(678)],
            "interior gap: 5001 at 2, 678 at the next empty slot"
        );
        // The `num < chest.maxItems` bound (40): with slot 39 the only empty
        // slot 5001 lands there; 678 then finds no empty slot to fill.
        let mut full = vec![item(10); 39];
        full[0] = item(1);
        full[1] = item(2);
        let got = run(730, full);
        assert_eq!(got.slots.len(), 40, "slot 39 materialized for 5001");
        assert_eq!(got.slots[39], item(5001), "5001 fills the last slot");
    }

    /// c3273: `FinishGetGoodWorld` chest sweep (`WorldGen.cs:26238-26257`):
    /// one unconditional `Next(10)` per record, then on roll 0 with
    /// `chest.item[1].stack != 0` `SetDefaults(678)` into the first empty
    /// slot from index 1 (`:26245-26256`). Seed 11: opener 18, `Next(10)` ==
    /// 0; seed 0: opener 21, `Next(10)` == 2.
    #[test]
    fn c3273_ftw_chest_addon_writes_678() {
        let item = |kind: u16| crate::save::ChestItem {
            stack: 1,
            kind,
            prefix: 0,
        };
        let empty = crate::save::ChestItem {
            stack: 0,
            kind: 0,
            prefix: 0,
        };
        let run = |seed: u64, slots: Vec<crate::save::ChestItem>| {
            let mut world = air(200, 140, 100.0);
            world.chests.push(crate::save::ChestRecord {
                x: 50,
                y: 60,
                name: String::new(),
                slots,
                max_items: 40,
            });
            let flags = opts(SeedFlags::FOR_THE_WORTHY, false);
            let mut rng = streams(seed).pass_rng();
            finish_get_good_world(&mut world, &mut rng, &flags);
            world.chests.remove(0)
        };

        let got = run(11, vec![item(10), item(11)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11), item(678)],
            "seed 11: Next(10) == 0 writes 678 into slot 2"
        );
        let got = run(0, vec![item(10), item(11)]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11)],
            "seed 0: Next(10) == 2 misses"
        );
        // The `item[1].stack != 0` gate refuses the write on an absent or
        // explicitly empty slot 1.
        let got = run(11, vec![item(10)]);
        assert_eq!(got.slots, vec![item(10)], "slot 1 absent: no write");
        let got = run(11, vec![item(10), empty, item(12)]);
        assert_eq!(
            got.slots,
            vec![item(10), empty, item(12)],
            "slot 1 empty: no write"
        );
        // The first empty slot from index 1 is the gap at 3.
        let got = run(11, vec![item(10), item(11), item(12), empty]);
        assert_eq!(
            got.slots,
            vec![item(10), item(11), item(12), item(678)],
            "the gap at slot 3 takes 678"
        );
    }
}
