//! `WorldGen`'s "Living Trees" pass (`WorldGen.cs:15562-15802`) and
//! `GrowLivingTree` (`WorldGen.cs:28254-28897`): the big hollow trees built
//! from living wood (tile 191) and leaf blocks (tile 192), with wall 244
//! (`LivingWoodUnsafe`) lining the interiors, the descending passage and the
//! wood-tree walls.
//!
//! Simplifications against the source, all recorded here:
//! * The skyblock ground relocation (`:28269-28283`) and the remix room-chest
//!   arm (`:29609-29639`) are modelled; the remaining seed layout legs are
//!   not. The tree-count ladder
//!   (`WorldGen.cs:15580-15601`) and the per-side patch-count ladder
//!   (`:15706-15725`) carry every C# arm: `extraLivingTrees`, bees +
//!   tenth-anniversary, drunk, tenth-anniversary, remix and the patch ladder's
//!   1.4.5 micro seed `error`. The `Main.wallDungeon` checks are modelled (canopy,
//!   upper trunk and taper writes). The M5-SEED-1 drunk arms are the
//!   tree-count ladder (`WorldGen.cs:15590`, `num4 += (int)(2.0 * num3)`) and
//!   the per-side patch count (`:15714`, `num8 += genRand.Next(2, 5)`); the
//!   M5-SEED-2 `extraLivingTrees` arms (`:15580-15585`, `:15674-15678`,
//!   `:15706-15709`) are the `num4 += 30*num3` / `3*num3` count ladder with the
//!   `Variations.extraLivingTreesReducedAmount` switch (`:217-231`), the
//!   `num = 150` spawn-exclusion half-width, the cloud tiles
//!   (189/196/460/717/718/719) no longer invalidating a site, the
//!   `GenVars.numMCaves` ±50 veto being skipped, and the per-side patch count
//!   `num8 += genRand.Next(5, 11)`. They are flag-gated on
//!   [`crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES`], so a classic world
//!   (and a drunk world) keeps exactly its M5-SEED-1 draws.
//! * `WorldGen.cs:15640` / `:15710` — drunk's other two "arms" are pure
//!   exclusions: drunk is barred from the `notTheBees && tenthAnniversaryWorldGen`
//!   branches of the anchor ground-type test (`:15640`'s
//!   `(notTheBees && type == 60) || (notTheBees && anniversary && !drunk)`)
//!   and of `GrowLivingTree`'s trunk widening (`:28322`, `:28348`). The
//!   `GrowLivingTree` widening arms ARE carried (A4-1): `extraLivingTrees`
//!   spends `Next(0, 3)` twice per trunk and `notTheBees && !drunk` spends
//!   `Next(0, 2)` twice. The anchor ground-type test arm (`:15640`) is
//!   carried by [`anchor_ground_ok`].
//! * The hollow room's furniture rides direct tile/frame writes (no
//!   `TileObjectData` chain): the style-7 doors go through the `PlaceDoor`
//!   arm (`:32083-32113` — three rows, one `Next(3)` frame roll per row, and
//!   the occupied-cell refusal the C# gets from `Collision.EmptyTile`), the
//!   style-5 chairs through `Place1x2` (`:47108-47136`: rows `Y-1`/`Y`, the
//!   `style * 40` / `+18` frame pair and the `SolidTile2` floor gate), the
//!   Living Loom 304 through `Place3x3`'s `num = -2` arm (`:54074-54174`:
//!   the 3×3 `style * 54` grid over `Y-2..=Y`) and the style-12 Living Wood
//!   Chest through `place_room_chest`. The chest's slot-0 main and loot go
//!   through the shared `stock_placed_chest` seam.
//! * `GrowLivingTree_HorizontalTunnel`'s door placement and the spike/wall
//!   aborts are reduced to the plain tunnel (no tile 48 spikes exist in this
//!   generator).
//! * The passage-floor platforms (tile 19) ride the C#'s bare frame write
//!   ([`place_platform`]: `frameY = 18 * style`, no RNG) — the passage
//!   entrance step and the reserved six-row block strip.
//! * The `dualDungeons` gates (`WorldGen.cs:29197-29200` passage clamp,
//!   `:28952`/`:29016` tunnel-scan refusal, `:29470` room abort) read the
//!   live `GenVars.dual_dungeons` outer bounds via
//!   [`potential_dungeon_overlap`] (threaded from the pipeline); a classic
//!   world passes `None` and draws nothing extra.
use super::chest_stock::{stock_placed_chest_plain, ChestStockHook};
use super::dungeon_bounds::Rect;
use super::dungeon_genvars::DualDungeonSetup;
use super::noise::Rng;
use crate::{tiledata as td, World};

/// `DungeonUtils.IntersectsAnyPotentialDungeonBounds` (`DungeonUtils.cs`):
/// the index of the first potential-dungeon OUTER rect that overlaps the box
/// `(x, y, w, h)`, or `None` (classic world / no dual setup / no hitbox).
/// `WorldGen.cs:29197`, `:28952`, `:29016`, `:29470` gate on this.
fn potential_dungeon_overlap(
    dual: Option<&DualDungeonSetup>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Option<usize> {
    let setup = dual?;
    let r = Rect::new(x, y, w, h);
    setup
        .dungeons
        .iter()
        .position(|d| d.outer.intersects(r))
}

pub(crate) const TILE_LIVING_WOOD: u16 = 191;
pub(crate) const TILE_LEAVES: u16 = 192;
pub(crate) const WALL_LIVING_WOOD: u16 = 244;

/// `SecretSeed.Variations.extraLivingTreesReducedAmount`
/// (`WorldGen.cs:217-231`): the halved count when the seed list is crowded —
/// `activeSecretSeedCount < 6` reads `noSurface.Enabled`, otherwise `true`:
///
/// ```text
/// if (SecretSeed.extraLivingTrees.Enabled) {
///     if (SecretSeed.activeSecretSeedCount < 6) return SecretSeed.noSurface.Enabled;
///     return true;
/// }
/// return false;
/// ```
///
/// `activeSecretSeedCount` is bumped only by the registered micro SecretSeeds
/// (`SecretSeed.activeSecretSeedCount` — the classic `WorldSeedOption` flags
/// never touch it), so the port passes only `world.micro_seeds` to
/// [`crate::seeds::active_secret_seed_count`]. The `activeSecretSeedCount < 6`
/// branch reads the [`crate::seeds::MicroSeedFlags::NO_SURFACE`] bit —
/// `SecretSeed.noSurface.Enabled` verbatim; the `>= 6` branch is exact.
fn extra_living_trees_reduced_amount(world: &World) -> bool {
    if crate::seeds::active_secret_seed_count(world.micro_seeds) < 6 {
        // `SecretSeed.noSurface.Enabled` — the port's `NO_SURFACE` bit. The
        // seed's *behaviour* (M5-SEED-2's `noSurface` body) is another
        // agent's file; the flag itself is registered here.
        world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
    } else {
        true
    }
}

/// `WorldGen.cs:15570-15601`: the full-tree count — `num3` (the world-width
/// unit), the base roll, the zero rescue and the seed-count ladder's arms.
/// The draws stay in vanilla's order (the base roll, then the rescue, then
/// the ladder's own addition) so a classic world's stream is untouched.
///
/// The ladder is an if/else-if chain in the C# (`extraLivingTrees` `:15580` /
/// `notTheBees && anniversary && !drunk` `:15586` / `drunk` `:15590` /
/// `tenthAnniversaryWorld` `:15594` / `remixWorldGen` `:15598`); the port
/// carries every arm. None of these arms draw from `rng`.
fn living_tree_count(world: &World, rng: &mut Rng) -> i32 {
    let num3 = world.width as f64 / 4200.0;
    let mut count = rng.range(0, (2.0 * num3) as i32 + 1);
    if count == 0 && rng.chance(2) {
        count += 1;
    }
    // `WorldGen.cs:15580-15585`: the extraLivingTrees arm —
    // `num4 += (int)(30.0 * num3)`, or `+ (int)(3.0 * num3)` under
    // `Variations.extraLivingTreesReducedAmount`. Flag-gated (and ahead of the
    // drunk arm, exactly as the C# chain orders it), so a classic and a drunk
    // world take the same two draws above and nothing more.
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES)
    {
        let per_tree = if extra_living_trees_reduced_amount(world) {
            3.0
        } else {
            30.0
        };
        count += (per_tree * num3) as i32;
    } else if world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES)
        && world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
    {
        // `WorldGen.cs:15586-15589`: the bees + tenth-anniversary arm —
        // `num4 += (int)(10.0 * num3)`.
        count += (10.0 * num3) as i32;
    } else if world.seeds.contains(crate::seeds::SeedFlags::DRUNK) {
        // `WorldGen.cs:15590-15593`: the drunk arm — `num4 += (int)(2.0 * num3)`,
        // two extra trees per 4200-column world-width unit.
        count += (2.0 * num3) as i32;
    } else if world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY) {
        // `WorldGen.cs:15594-15597`: `num4 += (int)(3.0 * num3)`.
        count += (3.0 * num3) as i32;
    } else if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        // `WorldGen.cs:15598-15601`: `num4 += (int)(2.0 * num3)`.
        count += (2.0 * num3) as i32;
    }
    count
}

/// `WorldGen.cs:15705-15725`: the per-side patch-tree count — `num8 =
/// genRand.Next(4)`, then the ladder's arms. Same chain as the count above
/// (`extraLivingTrees` +`Next(5, 11)` `:15706`, `notTheBees && anniversary &&
/// !drunk` +`Next(3, 7)` `:15710`, `drunk || anniversary` +`Next(2, 5)`
/// `:15714`, `remixWorldGen` +`Next(1, 6)` `:15718`, `errorWorld`
/// +`Next(1, 4)` `:15722`); the port carries every arm, so each side costs
/// exactly one ladder draw (`Next(4)` plus the matching arm).
fn patch_tree_count(world: &World, rng: &mut Rng) -> i32 {
    let mut attempts = rng.range(0, 4);
    // `WorldGen.cs:15706-15709`: `if (SecretSeed.extraLivingTrees.Enabled)
    // num8 += genRand.Next(5, 11)` — six extra attempts per side.
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES)
    {
        attempts += rng.range(5, 11);
    } else if world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES)
        && world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
    {
        // `WorldGen.cs:15710-15713`: `else if (WorldGen.notTheBees &&
        // WorldGen.tenthAnniversaryWorldGen && !WorldGen.drunkWorldGen)
        // num8 += genRand.Next(3, 7)`.
        attempts += rng.range(3, 7);
    } else if world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        // `WorldGen.cs:15714-15717`: `else if (drunkWorldGen ||
        // Main.tenthAnniversaryWorld) num8 += genRand.Next(2, 5)`.
        attempts += rng.range(2, 5);
    } else if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        // `WorldGen.cs:15718-15721`: `else if (WorldGen.remixWorldGen)
        // num8 += genRand.Next(1, 6)`.
        attempts += rng.range(1, 6);
    } else if world.micro_seeds.contains(crate::seeds::MicroSeedFlags::ERROR_WORLD) {
        // `WorldGen.cs:15722-15725`: `else if (SecretSeed.errorWorld.Enabled)
        // num8 += genRand.Next(1, 4)`.
        attempts += rng.range(1, 4);
    }
    attempts
}

/// `WorldGen.cs:15568` / `:15583`: the spawn-area exclusion half-width,
/// `num = 200` — narrowed to `num = 150` under `extraLivingTrees`. Factored
/// out of the pass so the arm is directly testable; the anchor and the patch
/// gate both read it.
fn living_tree_exclusion(world: &World) -> i32 {
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES)
    {
        150
    } else {
        200
    }
}

/// `WorldGen.FindLowestCloud` (`WorldGen.cs:25636-25660`): the lowest row that
/// holds an active cloud tile, or `150` under `noSurface` (`:25638-25641`).
///
/// Mirrors [`super::micro_surface`]'s private `find_lowest_cloud` — that helper
/// serves the desert finish only; the two callers here read the same scan for
/// the `extraLivingTrees`/`extraFloatingIslands` start-row arms.
fn find_lowest_cloud(world: &World, no_surface: bool) -> i32 {
    if no_surface {
        return 150;
    }
    let mut lowest = 0i32;
    let mut i = 20i32;
    while (i as f64) < world.world_surface && i < world.height {
        for j in 20..world.width - 20 {
            if world
                .tile(j, i)
                .is_some_and(|t| t.active() && crate::tiledata::SET_CLOUDS.has(t.kind))
            {
                lowest = i;
                break;
            }
        }
        i += 1;
    }
    lowest
}

/// The "Living Trees" pass (`WorldGen.cs:15562-15802`). The beach anchors
/// are the vanilla GenVars pair (`GenVars.cs:90-92`): placements stay inland
/// of both beaches.
pub(crate) fn plant_living_trees(
    world: &mut World,
    rng: &mut Rng,
    _surface: &[i32],
    left_beach_end: i32,
    right_beach_start: i32,
    _desert: (i32, i32),
    stock: Option<&mut ChestStockHook<'_>>,
) {
    let mut hell_chest = 0usize;
    plant_living_trees_ctx(
        world,
        rng,
        _surface,
        left_beach_end,
        right_beach_start,
        _desert,
        stock,
        0,
        &[],
        None,
        None,
        &mut hell_chest,
        &[],
    );
}

/// [`plant_living_trees`] with the `GenVars` inputs the vanilla pass reads:
/// the Mount Caves anchors (`GenVars.mCaveX`/`numMCaves`, the classic ±50 X
/// veto) and `GenVars.shimmerPosition` (the `extraLivingTrees` passage abort).
/// The public wrapper keeps the empty/`None` values for the seed-less callers.
pub(crate) fn plant_living_trees_ctx(
    world: &mut World,
    rng: &mut Rng,
    _surface: &[i32],
    left_beach_end: i32,
    right_beach_start: i32,
    _desert: (i32, i32),
    mut stock: Option<&mut ChestStockHook<'_>>,
    num_m_caves: i32,
    m_cave_x: &[i32],
    shimmer_position: Option<(i32, i32)>,
    dual_dungeons: Option<&DualDungeonSetup>,
    hell_chest: &mut usize,
    hell_chest_item: &[u16],
) {
    let count = living_tree_count(world, rng);
    let exclusion = living_tree_exclusion(world);
    #[cfg(test)]
    let mut placed_trees = 0u32;
    let half = world.width / 2;
    // `WorldGen.cs:15618`: the vanilla anchor is
    // `genRand.Next(WorldGen.beachDistance, Main.maxTilesX - WorldGen.beachDistance)`
    // with `beachDistance = 380` — NOT the actual beach-end anchors (those are
    // only used to place the ocean; the audit's A4-2). The sub-vanilla fallback
    // keeps the old ordered span for the pin worlds where `380..width-380`
    // would be empty (vanilla never generates below 4200).
    let (anchor_lo, anchor_hi) = if world.width > 760 {
        (380, world.width - 380)
    } else if left_beach_end <= right_beach_start {
        (left_beach_end, right_beach_start)
    } else {
        (right_beach_start, left_beach_end)
    };
    let anchor_hi = anchor_hi.max(anchor_lo + 1);
    // `WorldGen.cs:15629-15694`: the anchor loop closes with the 50×50 site
    // scan (the ebonstone/cloud switch) and the `GenVars.numMCaves` ±50
    // proximity veto. The anchors come from `pass_mount_caves` via
    // [`plant_living_trees_ctx`]; a site within ±50 of an `mCaveX` is rejected
    // unless `extraLivingTrees` is on (`:15684-15694`).
    let extra_living = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES);
    let extra_floating = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_FLOATING_ISLANDS);
    let no_surface = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    let error_world = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD);
    for _ in 0..count {
        // `WorldGen.cs:15609-15617`: `bool flag = false; int num5 = 0;
        // while (!flag) { num5++; if (num5 > Main.maxTilesX / 2) flag = true;
        // ... }`. The cap raises `flag` at the TOP of the over-limit iteration,
        // so every early `continue` / skipped tail leaves `flag` true and the
        // `while (!flag)` closes; only `flag = GrowLivingTree(num6, j)`
        // (`:15697`) overwrites it — a GrowLivingTree refusal on the capped
        // iteration sets `flag` back to false and the loop keeps drawing
        // candidates until a filter rejects one (closing the loop) or a tree
        // grows.
        let mut anchor = None;
        let mut flag = false;
        let mut num5 = 0i32;
        while !flag {
            num5 += 1;
            if num5 > world.width / 2 {
                flag = true;
            }
            let x = rng.range(anchor_lo, anchor_hi);
            // `WorldGen.cs:15618-15622`: the base draw above is unconditional;
            // `tenthAnniversaryWorldGen && !remixWorldGen` then spends a SECOND
            // draw that narrows the anchor into the 15%..85% band.
            let x = if world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
                && !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
            {
                rng.range(
                    (world.width as f64 * 0.15) as i32,
                    (world.width as f32 * 0.85) as i32,
                )
            } else {
                x
            };
            // `WorldGen.cs:15623`: grow OUTSIDE the spawn plateau (the anchor
            // must satisfy `x <= half - num || x >= half + num`).
            if x > half - exclusion && x < half + exclusion {
                continue;
            }
            // `WorldGen.cs:15625-15629`: `j = num2`, or under
            // `SecretSeed.noSurface` `j = genRand.Next(200, Main.UnderworldLayer
            // - 200)` where `UnderworldLayer = maxTilesY - 200` (`Main.cs:3000`),
            // so the band is `[200, height - 400)`; a height at/below 600 has
            // an empty band.
            let mut y: i32;
            if no_surface {
                if world.height <= 600 {
                    continue;
                }
                y = rng.range(200, world.height - 400);
            } else {
                // `WorldGen.cs:15569` / `:15576-15585` / `:15602-15605`: `num2`
                // starts at 0, then `FindLowestCloud() + 1` under
                // `extraFloatingIslands` or `extraLivingTrees`; `skyblockWorldGen`
                // then forces it to `50` (overriding those). The walk down
                // latches the ground row.
                y = if world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK) {
                    50
                } else if extra_living || extra_floating {
                    find_lowest_cloud(world, no_surface) + 1
                } else {
                    0
                };
                while y < world.height
                    && (y as f64) < world.world_surface
                    && world.tile(x, y).is_none_or(|t| !t.active())
                {
                    y += 1;
                }
                if (y as f64) >= world.world_surface {
                    continue;
                }
            }
            // `WorldGen.cs:15640`: the anchor ground must be DIRT (0), or
            // jungle grass 60 under `notTheBees`, or — under
            // `notTheBees && tenthAnniversaryWorldGen && !drunkWorldGen` — any
            // ground kind (the predicate is [`anchor_ground_ok`]).
            if !anchor_ground_ok(world, x, y) {
                continue;
            }
            // `WorldGen.cs:15642-15643`: step up into the air cell above the
            // ground; `if (j > 150)`.
            y -= 1;
            if y <= 150 {
                continue;
            }
            // `WorldGen.cs:15646-15649`: no living wood/leaves within 10 tiles.
            if nearby_living(world, x, y, 10) {
                continue;
            }
            // `WorldGen.cs:15650-15683`: the anchor site's 50×50 scan (skipped
            // under `errorWorld`). It runs BEFORE `GrowLivingTree` and rejects
            // the site when an active cell is spider-wall/jungle-mud
            // (41/43/44/481/482/483) or — unless `extraLivingTrees` — a
            // cloud-family tile (189/196/460/717/718/719). The predicate is
            // shared with the witness below.
            if !error_world && !living_tree_site_ok(world, x, y, extra_living) {
                continue;
            }
            // `WorldGen.cs:15684-15694`: the Mount Caves X veto.
            let mut site_ok = true;
            if !extra_living {
                for &cave_x in m_cave_x.iter().take(num_m_caves.max(0) as usize) {
                    if x > cave_x - 50 && x < cave_x + 50 {
                        site_ok = false;
                        break;
                    }
                }
            }
            if !site_ok {
                continue;
            }
            // `WorldGen.cs:15697`: `flag = GrowLivingTree(num6, j)` — the
            // assignment overwrites the cap's `flag = true`, so a refusal
            // keeps the `while (!flag)` alive and retries the next candidate.
            flag = grow_living_tree_ctx(
                world,
                rng,
                x,
                y,
                false,
                stock.as_deref_mut(),
                shimmer_position,
                dual_dungeons,
                &mut *hell_chest,
                hell_chest_item,
            );
            if flag {
                anchor = Some((x, y));
            }
        }
        let Some((x, y)) = anchor else {
            continue;
        };
        // `WorldGen.cs:15698-15793`: the patch trees step outward from the
        // anchor, `Next(4)` attempts per side plus the seed ladder's arm
        // ([`patch_tree_count`]), `Next(13, 31)` tiles apart.
        for side in [-1i32, 1] {
            let attempts = patch_tree_count(world, rng);
            let mut px = x;
            for _ in 0..attempts {
                px += rng.range(13, 31) * side;
                if px > half - exclusion && px < half + exclusion {
                    continue;
                }
                // `WorldGen.cs:15731-15749`: start from the parent anchor's
                // row; if the cell is solid walk UP to the open cell, else walk
                // DOWN to the first solid and step back one.
                let mut patch_y = y;
                if no_surface {
                    patch_y += rng.range(-10, 11);
                } else if world.tile(px, patch_y).is_some_and(|t| t.active()) {
                    while patch_y > 0 && world.tile(px, patch_y).is_some_and(|t| t.active()) {
                        patch_y -= 1;
                    }
                } else {
                    while patch_y < world.height - 1
                        && world.tile(px, patch_y).is_none_or(|t| !t.active())
                    {
                        patch_y += 1;
                    }
                    patch_y -= 1;
                }
                // `WorldGen.cs:15750-15788`: the patch tree re-runs the anchor's
                // 50×50 site scan around the PARENT anchor (`num6, j` = `(x, y)`)
                // unless `errorWorld` — active 41/43/44/481/482/483 always
                // reject, cloud family (189/196/460/717/718/719) only when
                // `extraLivingTrees` is off; `GrowLivingTree(..., patch: true)`
                // runs only when the scan passes (`flag2`).
                if error_world || living_tree_site_ok(world, x, y, extra_living) {
                    grow_living_tree_ctx(
                        world,
                        rng,
                        px,
                        patch_y,
                        true,
                        stock.as_deref_mut(),
                        shimmer_position,
                        dual_dungeons,
                        &mut *hell_chest,
                        hell_chest_item,
                    );
                }
            }
        }
    }
    // `:15800` — the Living Trees pass tail clears `Main.tileSolid[192]`
    // (LeafBlock); Remove Water From Sand restores it (`:16335`).
    world.tile_solid_192 = false;
}

/// `WorldGen.cs:15640`: the living-tree anchor's ground-type test —
/// `type == 0 || (notTheBees && type == 60) || (notTheBees &&
/// tenthAnniversaryWorldGen && !drunkWorldGen)`. The type-60 arm is the plain
/// `notTheBees` flag (the C# does NOT gate it on `!drunkWorldGen`, unlike the
/// third arm / `:28322`/`:28348`).
fn anchor_ground_ok(world: &World, x: i32, y: i32) -> bool {
    let kind = world.tile(x, y).map(|t| t.kind);
    let not_the_bees = world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    kind == Some(0)
        || (not_the_bees && kind == Some(60))
        || (not_the_bees && tenth && !drunk)
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:24373`): any active `kind` within the
/// square radius around the point.
fn nearby_living(world: &World, x: i32, y: i32, radius: i32) -> bool {
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if world
                .tile(x + dx, y + dy)
                .is_some_and(|t| t.active() && (t.kind == 191 || t.kind == 192))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8862-8884`): any active `kind` within
/// the Chebyshev `distance` box. The remix living-tree chest veto checks the
/// 53/147/59 family at distance 20 (`:29624-29631`).
fn tile_nearby_kind(world: &World, x: i32, y: i32, kind: u16, distance: i32) -> bool {
    for dx in -distance..=distance {
        for dy in -distance..=distance {
            if world
                .tile(x + dx, y + dy)
                .is_some_and(|t| t.active() && t.kind == kind)
            {
                return true;
            }
        }
    }
    false
}

/// The anchor site's 50×50 scan (`WorldGen.cs:15566-15596`): an active
/// spider-wall/jungle-mud cell (41/43/44/481/482/483) always rejects the
/// site; the cloud family (189/196/460/717/718/719) rejects it only when
/// `extraLivingTrees` is off. Runs BEFORE `GrowLivingTree` — the separate
/// clearance scan (`:28359-28386`) rejects any active cell unconditionally.
fn living_tree_site_ok(world: &World, x: i32, y: i32, extra_living: bool) -> bool {
    for k in (x - 50)..(x + 50) {
        for l in (y - 50)..(y + 50) {
            if let Some(t) = world.tile(k, l) {
                if !t.active() {
                    continue;
                }
                if matches!(t.kind, 41 | 43 | 44 | 481 | 482 | 483) {
                    return false;
                }
                if !extra_living && matches!(t.kind, 189 | 196 | 460 | 717 | 718 | 719) {
                    return false;
                }
            }
        }
    }
    true
}

/// `WorldGen.cs:28310-28354`: the trunk width. Two `Next(2, 3)` draws (always
/// 2) give a four-tile base; the seed arms then widen it, a 1-in-5 taper
/// widens one side once, and `flag = num5 >= 4` is captured BEFORE the patch
/// pair reassigns the edges (so a patch tree still keeps the hollow passage).
///
/// The draw ledger, in C# order:
/// * `Next(2, 3)` ×2 — unconditional, **before** the taper.
/// * the skyblock arm widens one tile a side and draws nothing; otherwise the
///   `extraLivingTrees` `Next(0, 3)`×2 or the `notTheBees && !drunk`
///   `Next(0, 2)`×2 arm.
/// * `Next(5)` and, inside it, `Next(2)` — the taper.
/// * patch only: `Next(1, 3)`×2 **after** the taper (the old port drew this
///   pair both before and after), plus the not-the-bees pair again.
fn living_tree_trunk_edges(
    world: &World,
    rng: &mut Rng,
    i: i32,
    patch: bool,
) -> (i32, i32, bool, i32) {
    let mut left = i - rng.range(2, 3);
    let mut right = i + rng.range(2, 3);
    let skyblock = world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
    let extra_living = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES);
    let not_the_bees = world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES)
        && !world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    if skyblock {
        // `WorldGen.cs:28312-28316`: skyblock widens by one on each side,
        // drawing nothing.
        left -= 1;
        right += 1;
    } else if extra_living {
        // `WorldGen.cs:28317-28321`.
        left -= rng.range(0, 3);
        right += rng.range(0, 3);
    } else if not_the_bees {
        // `WorldGen.cs:28322-28326`.
        left -= rng.range(0, 2);
        right += rng.range(0, 2);
    }
    if rng.chance(5) {
        if rng.chance(2) {
            left -= 1;
        } else {
            right += 1;
        }
    }
    let width_pre = right - left;
    let mut hollow = width_pre >= 4;
    if patch {
        // `WorldGen.cs:28342-28353`: the patch pair is drawn AFTER the taper
        // and overwrites the edges; `flag` is re-read from the pre-patch width.
        left = i - rng.range(1, 3);
        right = i + rng.range(1, 3);
        if not_the_bees {
            left -= rng.range(0, 2);
            right += rng.range(0, 2);
        }
        hollow = width_pre >= 4;
    }
    if skyblock {
        hollow = false;
    }
    (left, right, hollow, width_pre)
}

/// `WorldGen.GrowLivingTree` (`WorldGen.cs:28254-28897`).
pub(crate) fn grow_living_tree(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    patch: bool,
    stock: Option<&mut ChestStockHook<'_>>,
) -> bool {
    let mut hell_chest = 0usize;
    grow_living_tree_ctx(
        world,
        rng,
        i,
        j,
        patch,
        stock,
        None,
        None,
        &mut hell_chest,
        &[],
    )
}

/// [`grow_living_tree`] with `GenVars.shimmerPosition` for the
/// `extraLivingTrees` passage abort (`WorldGen.cs:29222-29226`).
fn grow_living_tree_ctx(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    patch: bool,
    mut stock: Option<&mut ChestStockHook<'_>>,
    shimmer_position: Option<(i32, i32)>,
    dual_dungeons: Option<&DualDungeonSetup>,
    hell_chest: &mut usize,
    hell_chest_item: &[u16],
) -> bool {
    // `WorldGen.cs:28269-28294`: the ground check. Under `skyblockWorldGen`
    // the row RELOCATES first (`:28269-28282`: walk down to the first active,
    // abort past `maxTilesY - 30`, then walk up through the solid) and the
    // normal ground gates are skipped; otherwise `SolidTile(i, j + 1)` and
    // the occupied-anchor rejection apply. The ground whitelist `{0, 2, 1, 40}`
    // or `TileID.Sets.Ore`, the not-the-bees 60/59 arm and the
    // not-the-bees + tenth-anniversary admission (`:28295-28305`) run only
    // when neither `errorWorld` nor skyblock is set.
    let skyblock = world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
    let error_world = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD);
    let mut j = j;
    if skyblock {
        // `:28269-28282`.
        while j < world.height - 1 && world.tile(i, j).is_none_or(|t| !t.active()) {
            j += 1;
        }
        if j > world.height - 30 {
            return false;
        }
        while j > 0 && world.tile(i, j).is_some_and(|t| t.active()) {
            j -= 1;
        }
    } else {
        if !solid_at(world, i, j + 1) {
            return false;
        }
        if world.tile(i, j).is_some_and(|t| t.active()) {
            return false;
        }
    }
    let ground_kind = world.tile(i, j + 1).map_or(0, |t| t.kind);
    let not_the_bees = world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    // `WorldGen.cs:28295-28305`: the base whitelist `{0, 2, 1, 40}` or
    // `TileID.Sets.Ore`; `notTheBees` adds the jungle ground kinds 60/59; a
    // guard hit is otherwise refused unless `notTheBees &&
    // tenthAnniversaryWorldGen && !drunkWorldGen`, which admits every ground
    // except the tree family 191/192/383/384.
    let ground_ok = matches!(ground_kind, 0 | 2 | 1 | 40)
        || crate::tiledata::SET_ORE.has(ground_kind)
        || (not_the_bees && matches!(ground_kind, 60 | 59));
    if !error_world && !skyblock && !ground_ok {
        if !not_the_bees || !tenth || drunk {
            return false;
        }
        if matches!(ground_kind, 191 | 192 | 383 | 384) {
            return false;
        }
    }
    if j < 150 && !skyblock {
        return false;
    }

    // `WorldGen.cs:28310-28354`: the trunk edges and the hollow flag (the RNG
    // ledger lives in [`living_tree_trunk_edges`]).
    let (left, right, hollow, width) = living_tree_trunk_edges(world, rng, i, patch);

    // `WorldGen.cs:28359-28386`: the clearance scan. `num8 = 5`, or
    // `FindLowestCloud() + 1` under `extraLivingTrees`/`extraFloatingIslands`
    // (`:28360-28365`), rows `num8..j-5`. A non-patch tree
    // rejects ANY active cell; a patch tree permits the surface/leaf family
    // `2,0,1,191,192,383,384` (the audit's A4-3 missing 383/384). The scan is
    // skipped entirely under `noSurface` (`:28366`) and, for parity with
    // `:28359`, under skyblock. The cloud family is rejected here
    // UNCONDITIONALLY — the `extraLivingTrees` cloud exemption belongs to the
    // separate anchor site scan (`:15577-15592`), which
    // `plant_living_trees_ctx` runs.
    let no_surface = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    let cloud_start = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::EXTRA_FLOATING_ISLANDS);
    let scan_top = if cloud_start {
        find_lowest_cloud(world, no_surface) + 1
    } else {
        5
    };
    if !no_surface && !skyblock {
        let (x0, x1) = if patch { (i - 20, i + 20) } else { (i - 50, i + 50) };
        for k in x0..=x1 {
            for l in scan_top..j - 5 {
                if let Some(t) = world.tile(k, l) {
                    if t.active()
                        && (!patch || !matches!(t.kind, 2 | 0 | 1 | 191 | 192 | 383 | 384))
                    {
                        return false;
                    }
                }
            }
        }
    }

    // `WorldGen.cs:28388`: spikes go non-solid for the whole `GrowLivingTree`
    // call (`Main.tileSolid[48] = false`, restored at `:28895`); the body's
    // `SolidTile` probes below read through [`body_solid_at`].

    // `WorldGen.cs:28395-28404`: the branch cadence, the taper odds and the
    // wide-tree arm (`SecretSeed.extraLivingTrees && width >= 7` sets
    // `maxValue = 7`; the arm also moves the taper counters only on a
    // successful taper).
    let mut branch_timer = rng.range(-8, -4);
    let mut branch_dir = rng.range(0, 2);
    let mut branch_every = rng.range(5, 15);
    let extra_living = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES);
    let skyblock = world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
    let wide = !skyblock && extra_living && right - left >= 7;
    let mut max_value = if wide { 7 } else { 2 };
    let mut base_records: Vec<(i32, i32, i32, i32)> = Vec::new();
    // `array5/6/7`: the canopy centres and whether they are the round-blob
    // family (`array7`).
    let mut canopies: Vec<(i32, i32, bool)> = Vec::new();

    // `WorldGen.cs:28405-28519`: the upward tapering trunk, in C# order: the
    // branch bookkeeping runs BEFORE the row is painted, `num3`/`num4` are
    // not reassigned after the arm, and `num9`/`num10` (the taper counters)
    // are what `num9 == num10` compares — NOT the row edges.
    let (mut minl, mut minr) = (left, right);
    let (mut taper_l, mut taper_r) = (left, right);
    let mut row = j;
    let mut flag2 = true;
    while flag2
        && (skyblock
            || !extra_living
            || (row as f64) >= world.world_surface
            || !clouds_near(world, (minl + minr) / 2, row - 35, 10))
    {
        if wide {
            if row < 130 {
                max_value = 1;
            } else if row < 180 {
                max_value = 2;
            }
        }
        branch_timer += 1;
        if branch_timer > branch_every {
            branch_every = rng.range(5, 15);
            branch_timer = 0;
            // `WorldGen.cs:28423`: `array2[num] = num11 + Next(5)`.
            let base_row = row + rng.range(0, 5);
            if rng.chance(5) {
                branch_dir = 1 - branch_dir;
            }
            if branch_dir == 0 {
                // `array3[num] = -1`, `array = num3`, `array4 = num4 - num3`.
                base_records.push((minl, base_row, -1, minr - minl));
                if rng.range(0, max_value) == 0 {
                    minl += 1;
                    if wide {
                        taper_l += 1;
                    }
                    if extra_living && !wall_dungeon_at(world, minl, row + 1) {
                        // `WorldGen.cs:28440-28445`: this taper write also
                        // clears `.wall` (and, unlike `place_wood`, keeps the
                        // half-brick bit).
                        place_wood_clear_wall(world, minl, row + 1);
                    }
                }
                if !wide {
                    taper_l += 1;
                }
                branch_dir = 1;
            } else {
                base_records.push((minr, base_row, 1, minr - minl));
                if rng.range(0, max_value) == 0 {
                    minr -= 1;
                    if wide {
                        taper_r -= 1;
                    }
                    // `WorldGen.cs:28465` probes the LEFT edge (`num3`) even in
                    // the right-taper arm; the write still lands on `num4`.
                    if extra_living && !wall_dungeon_at(world, minl, row + 1) {
                        // `WorldGen.cs:28467-28469`: clears `.wall` too.
                        place_wood_clear_wall(world, minr, row + 1);
                    }
                }
                if !wide {
                    taper_r -= 1;
                }
                branch_dir = 0;
            }
            if taper_l == taper_r {
                flag2 = false;
            }
        }
        // `WorldGen.cs:28484-28518`: paint the row (still executes on the
        // iteration that just set `flag2 = false`).
        for m in minl..=minr {
            if extra_living && !skyblock && (minr - minl) > 2 {
                if m == minl || m == minr {
                    if !wall_dungeon_at(world, m, row) {
                        place_wood(world, m, row);
                    }
                } else if !wall_dungeon_at(world, m, row) {
                    // Interior: background wall, cleared, with a platform when
                    // the centre column has 6+ air rows below.
                    let i = world.index(m, row);
                    world.tiles[i].wall = WALL_LIVING_WOOD;
                    world.tiles[i].flags &= !crate::tile::FLAG_ACTIVE;
                    let mut n = 1;
                    while world
                        .tile((minl + minr) / 2, row + n)
                        .is_some_and(|t| !t.active())
                    {
                        n += 1;
                    }
                    if n >= 6 {
                        // `WorldGen.cs:28507-28508`: `PlaceTile(m, row, 19, ...,
                        // 23)` — frameY = 18 * 23 = 414.
                        place_platform(world, m, row, 23);
                    }
                }
            } else if !wall_dungeon_at(world, m, row) {
                place_wood(world, m, row);
            }
        }
        row -= 1;
        if row <= 0 {
            break;
        }
    }
    let top_row = row;

    // `WorldGen.cs:28521-28592`: the side branches off every recorded base
    // EXCEPT the last (`num15 < num - 1`). Each step moves either vertically
    // (`Next(10) == 0`) or horizontally; the thicken blob records the leaf
    // centre at the CURRENT cell.
    let branch_count = base_records.len().saturating_sub(1);
    for &(base_x, base_y, dir, edge_width) in base_records.iter().take(branch_count) {
        // `num18 = (int)(array4[num15] * (1.0 + Next(20,30) * 0.1))`.
        let mut length =
            ((edge_width as f64) * (1.0 + rng.range(20, 30) as f64 * 0.1)) as i32;
        let mut bx = base_x + dir;
        let mut by = base_y;
        if !wall_dungeon_at(world, bx, by + 1) {
            place_wood(world, bx, by + 1);
        }
        let mut thicken = rng.range(3, 5);
        while length > 0 {
            length -= 1;
            if !wall_dungeon_at(world, bx, by) {
                place_wood(world, bx, by);
            }
            if rng.chance(10) {
                // `:28544`: `(Next(2) != 0) ? +1 : -1`.
                by += if rng.chance(2) { -1 } else { 1 };
            } else {
                bx += dir;
            }
            if thicken > 0 {
                thicken -= 1;
            } else if rng.chance(2) {
                thicken = rng.range(2, 5);
                if !wall_dungeon_at(world, bx, by) {
                    place_wood(world, bx, by);
                    if rng.chance(2) {
                        place_wood(world, bx, by - 1);
                    } else {
                        place_wood(world, bx, by + 1);
                    }
                    canopies.push((bx, by, false));
                }
            }
            if length == 0 {
                canopies.push((bx, by, false));
            }
        }
    }

    // `WorldGen.cs:28593-28701`: the upper trunk and its two big-branch
    // canopies. Every row also records `(num20, num21)` with `array7 = false`
    // (the flattened-canopy family the old port never stored).
    let mut up_left_timer = 0;
    let mut up_right_timer = 0;
    let mut cx = (minl + minr) / 2;
    let mut cy = top_row;
    let mut upper = rng.range(width * 3, width * 5);
    while upper > 0 && cy >= 30 {
        upper -= 1;
        if !wall_dungeon_at(world, cx, cy) {
            place_wood(world, cx, cy);
        }
        if up_left_timer > 0 {
            up_left_timer -= 1;
        }
        if up_right_timer > 0 {
            up_right_timer -= 1;
        }
        // `num25 = -1..1`; only the two sides can branch, and the `Next(2)`
        // is drawn only when that side's timer is zero.
        for side in [-1i32, 1] {
            if (side < 0 && up_left_timer != 0)
                || (side > 0 && up_right_timer != 0)
                || !rng.chance(2)
            {
                continue;
            }
            let (mut bx, mut by) = (cx, cy);
            let mut length = rng.range(width, width * 3);
            if side < 0 {
                up_left_timer = rng.range(3, 5);
            } else {
                up_right_timer = rng.range(3, 5);
            }
            let mut wobble = 0;
            while length > 0 {
                length -= 1;
                bx += side;
                if !wall_dungeon_at(world, bx, by) {
                    place_wood(world, bx, by);
                }
                if length == 0 {
                    canopies.push((bx, by, true));
                }
                if rng.chance(5) {
                    // `:28366`: `(Next(2) != 0) ? +1 : -1`.
                    by += if rng.chance(2) { -1 } else { 1 };
                    if !wall_dungeon_at(world, bx, by) {
                        place_wood(world, bx, by);
                    }
                }
                if wobble > 0 {
                    wobble -= 1;
                } else if rng.chance(3) {
                    wobble = rng.range(2, 4);
                    let wx = bx;
                    let mut wy = by;
                    // `:28383`: `(Next(2) != 0) ? +1 : -1`.
                    wy += if rng.chance(2) { -1 } else { 1 };
                    if !wall_dungeon_at(world, wx, wy) {
                        place_wood(world, wx, wy);
                    }
                    // `array7[num2] = true` for the blob AND its jittered twin.
                    canopies.push((wx, wy, true));
                    let jx = wx + rng.range(-5, 6);
                    let jy = wy + rng.range(-5, 6);
                    canopies.push((jx, jy, true));
                }
            }
        }
        // `WorldGen.cs:28686-28688`: the trunk-centre push, `array7 = false`.
        canopies.push((cx, cy, false));
        // `WorldGen.cs:28689-28698`: the one-in-four trunk lean.
        if rng.chance(4) {
            // `:28691`: `(Next(2) != 0) ? +1 : -1`.
            cx += if rng.chance(2) { -1 } else { 1 };
            if !wall_dungeon_at(world, cx, cy) {
                place_wood(world, cx, cy);
            }
        }
        cy -= 1;
    }

    // `WorldGen.cs:28702-28772`: the roots. The C# iterates the FIXED
    // `minl/minr` (:28391-28392), not the tapered `num3/num4`.
    for trunk_x in left..=right {
        // `num33 = Next(1, 6)` rows of wood straight down.
        let mut depth = rng.range(1, 6);
        let mut ry = j + 1;
        while depth > 0 {
            if body_solid_at(world, trunk_x, ry) {
                depth -= 1;
            }
            place_wood(world, trunk_x, ry);
            ry += 1;
        }
        // `num36 = Next(2, num5 + 1)` root arms per column.
        let arms = rng.range(2, width + 1);
        for _ in 0..arms {
            let mut length = rng.range((width as f64 * 3.5) as i32, width * 6);
            let centre = (left + right) / 2;
            let mut dx = if trunk_x >= centre { 1 } else { -1 };
            if trunk_x == centre || (width > 6 && (trunk_x == centre - 1 || trunk_x == centre + 1))
            {
                dx = 0;
            }
            let base_dx = dx;
            let mut dy = 1;
            let mut rx = trunk_x;
            let mut ryy = ry;
            while length > 0 {
                length -= 1;
                rx += dx;
                if world.tile(rx, ryy).is_none_or(|t| t.wall != WALL_LIVING_WOOD) {
                    place_wood(world, rx, ryy);
                }
                ryy += dy;
                if world.tile(rx, ryy).is_none_or(|t| t.wall != WALL_LIVING_WOOD) {
                    place_wood(world, rx, ryy);
                }
                if world.tile(rx, ryy + 1).is_none_or(|t| !t.active()) {
                    dx = 0;
                    dy = 1;
                }
                if rng.chance(3) {
                    dx = if base_dx < 0 {
                        if dx == 0 { -1 } else { 0 }
                    } else if base_dx <= 0 {
                        rng.range(-1, 2)
                    } else if dx == 0 {
                        1
                    } else {
                        0
                    };
                }
                if rng.chance(3) {
                    dy = if dy == 0 { 1 } else { 0 };
                }
            }
        }
    }

    // `WorldGen.cs:28777-28821`: the canopy blobs. `array7` entries (the
    // upper-trunk branch endpoints) get the SECOND radius draw
    // `Next(6,12) + num5` and the round distance test; the flattened
    // (trunk-centre and side-branch) entries keep the first radius and the
    // Manhattan-with-squash test.
    let extra_canopy_wall = extra_living;
    // `WorldGen.cs:28780-28783`: `errorWorld` re-rolls the radius with an
    // EXTRA `Next(3, 12)` draw that overrides the base `Next(5, 8)`.
    let error_canopy = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD);
    // `WorldGen.cs:28773-28776`: `if (remixWorldGen) num2 = 0;` — a remix world
    // skips every canopy blob (and therefore every canopy draw and 187 pile).
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        canopies.clear();
    }
    for &(centre_x, centre_y, is_round) in &canopies {
        let mut radius = rng.range(5, 8);
        if error_canopy {
            radius = rng.range(3, 12);
        }
        radius = ((radius as f64) * (1.0 + width as f64 * 0.05)) as i32;
        if is_round {
            radius = rng.range(6, 12) + width;
        }
        let squash = 2.0 - rng.range(0, 5) as f64 * 0.1;
        let y0 = centre_y - radius * 2;
        let y1 = centre_y + radius * 2;
        for x in (centre_x - radius * 2)..=(centre_x + radius * 2) {
            for y in y0..=y1 {
                if !can_place_leaves(world, x, y) {
                    continue;
                }
                if is_round {
                    let d = Vec2::new(centre_x - x, centre_y - y);
                    let dist = d.length();
                    if dist < radius as f64 * 0.9 {
                        place_leaves(world, x, y);
                    }
                    if extra_canopy_wall && dist < radius as f64 * 0.7 {
                        if let Some(t) = world.tile_mut(x, y) {
                            t.wall = 60;
                        }
                    }
                } else if (centre_x - x).abs() as f64 + (centre_y - y).abs() as f64 * squash
                    < radius as f64
                {
                    place_leaves(world, x, y);
                }
            }
            // `WorldGen.cs:28534-28547`: the TOP-row 187 pile. `Next(30)`
            // runs on every column of every canopy; the `Next(50, 52)` style
            // is argument-evaluated only when the branch takes the place.
            if rng.range(0, 30) == 0 {
                let top = y0;
                if in_world_fluff(world, x, top, 5)
                    && !world.tile(x, top).is_some_and(|t| t.active())
                {
                    let mut yy = top;
                    while yy < y1
                        && !world.tile(x, yy + 1).is_some_and(|t| t.active())
                    {
                        yy += 1;
                    }
                    if kind_at(world, x, yy + 1) == TILE_LEAVES {
                        super::evil::place_3x2(world, x, yy, 187, rng.range(50, 52));
                    }
                }
            }
            // `WorldGen.cs:28548-28573`: the BOTTOM-row 187/185 piles. The
            // round canopies short-circuit before the `Next(15)` draw.
            if is_round || rng.range(0, 15) != 0 {
                continue;
            }
            let bottom = y1;
            if world.tile(x, bottom).is_some_and(|t| t.active()) {
                continue;
            }
            let mut yy = bottom;
            let limit = bottom + 100;
            while yy < limit && !world.tile(x, yy + 1).is_some_and(|t| t.active()) {
                yy += 1;
            }
            if kind_at(world, x, yy + 1) == TILE_LEAVES {
                continue;
            }
            if rng.range(0, 2) == 0 {
                super::evil::place_3x2(world, x, yy, 187, rng.range(47, 50));
                continue;
            }
            let pile_size = rng.range(0, 2);
            let pile_style = if pile_size == 1 {
                rng.range(59, 62)
            } else {
                72
            };
            super::structures::place_small_pile_window(world, x, yy, pile_style, pile_size);
        }
    }

    // `WorldGen.cs:28575-28600`: the hollow passage for wide trunks.
    if hollow {
        // The open-sky check over rows j..j+20: a gap means the trunk hangs
        // over air and the passage is skipped.
        let mut open_sky = false;
        'outer: for yy in j..j + 20 {
            if yy as f64 >= world.world_surface - 2.0 {
                break;
            }
            for xx in left..=right {
                if world
                    .tile(xx, yy)
                    .is_none_or(|t| t.wall == 0 && !is_solid(world, xx, yy))
                {
                    open_sky = true;
                    break 'outer;
                }
            }
        }
        if !open_sky {
            make_passage(
                world,
                rng,
                j,
                width,
                left,
                right,
                patch,
                stock.as_deref_mut(),
                shimmer_position,
                dual_dungeons,
                &mut *hell_chest,
                hell_chest_item,
            );
        }
    }
    true
}

struct Vec2 {
    x: f64,
    y: f64,
}

impl Vec2 {
    fn new(x: i32, y: i32) -> Self {
        Self {
            x: x as f64,
            y: y as f64,
        }
    }
    fn length(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

fn place_wood(world: &mut World, x: i32, y: i32) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = TILE_LIVING_WOOD;
    t.flags |= crate::tile::FLAG_ACTIVE;
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
}

/// The `extraLivingTrees` taper writes (`WorldGen.cs:28440-28445` /
/// `:28467-28469`): active, type 191, `wall = 0`, half-brick left untouched.
fn place_wood_clear_wall(world: &mut World, x: i32, y: i32) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = TILE_LIVING_WOOD;
    t.flags |= crate::tile::FLAG_ACTIVE;
    t.wall = 0;
}

fn place_leaves(world: &mut World, x: i32, y: i32) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = TILE_LEAVES;
    t.flags |= crate::tile::FLAG_ACTIVE;
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
}

fn solid_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && td::TILE_SOLID.has(t.kind)
            && !td::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
            && (t.flags & crate::tile::FLAG_INACTIVE) == 0
    })
}

fn is_solid(world: &World, x: i32, y: i32) -> bool {
    // Inside `GrowLivingTree`, `Main.tileSolid[48]` is flipped false
    // (`WorldGen.cs:28388`, restored `:28895`); no other `solid_at` caller
    // lives outside that call tree.
    body_solid_at(world, x, y)
}

/// `SolidTile` with the `GrowLivingTree` spike flip: tile 48 reads non-solid
/// for the whole call (`WorldGen.cs:28388`/`:28895`).
fn body_solid_at(world: &World, x: i32, y: i32) -> bool {
    solid_at(world, x, y) && kind_at(world, x, y) != 48
}

/// `Main.wallDungeon` (`Main.cs:10598-10606`): the nine dungeon wall ids.
fn wall_dungeon_at(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| matches!(t.wall, 7 | 8 | 9 | 94 | 95 | 96 | 97 | 98 | 99))
}

fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.kind)
}

fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.wall)
}

/// A raw `.type` write (the C# grass-40 → dirt-0 conversions).
fn set_kind_raw(world: &mut World, x: i32, y: i32, kind: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = kind;
    }
}

/// `WorldGen.InWorld(x, y, fluff)`.
fn in_world_fluff(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// A bare `kind` write (the C# `PlaceTile(...)` call where the frame does not
/// affect the tree's own RNG ledger).
fn put_kind(world: &mut World, x: i32, y: i32, kind: u16) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = kind;
    t.flags |= crate::tile::FLAG_ACTIVE;
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
}

/// `WorldGen.AreAnyTilesInSetNearby(x, y, TileID.Sets.Clouds, radius)`: the
/// square radius scan over the cloud family (`WorldGen.cs:28120`).
fn clouds_near(world: &World, x: i32, y: i32, radius: i32) -> bool {
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if world
                .tile(x + dx, y + dy)
                .is_some_and(|t| t.active() && matches!(t.kind, 189 | 196 | 460 | 717 | 718 | 719))
            {
                return true;
            }
        }
    }
    false
}

/// `GrowLivingTree_CanPlaceLeaves` (`WorldGen.cs:28899-28919`).
fn can_place_leaves(world: &World, x: i32, y: i32) -> bool {
    if x < 5 || y < 5 || x >= world.width - 5 || y >= world.height - 5 {
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.wall == WALL_LIVING_WOOD || t.wall == 78 || wall_dungeon_at(world, x, y) {
        return false;
    }
    if !t.active() {
        return true;
    }
    !(t.kind == TILE_LIVING_WOOD || matches!(t.kind, 189 | 196 | 460 | 717 | 718 | 719))
}

/// `GrowLivingTree_MakePassage` (`WorldGen.cs:29164-29434`): the 3-wide hollow
/// passage with wall 244 lining, drifting left/right, ending at the underworld.
/// The secret room's furniture/chest are placed by
/// [`grow_living_tree_passage_room`] with the C#'s full RNG ledger; the
/// passage-floor platforms (tile 19) ride [`place_platform`] as the C#'s bare
/// `frameY = 18 * style` writes. The RNG
/// that drives the drift, the Underworld stop and the horizontal-tunnel
/// retrigger is verbatim (the audit's A4-8/A4-9).
fn make_passage(
    world: &mut World,
    rng: &mut Rng,
    j: i32,
    w: i32,
    minl: i32,
    minr: i32,
    patch: bool,
    mut stock: Option<&mut ChestStockHook<'_>>,
    shimmer_position: Option<(i32, i32)>,
    dual_dungeons: Option<&DualDungeonSetup>,
    hell_chest: &mut usize,
    hell_chest_item: &[u16],
) {
    // `WorldGen.cs:29168-29193`: the locals, the seed arms and the one-shot
    // tunnel countdown. `noSecretRoom = patch`.
    let start_minl = minl;
    let start_minr = minr;
    let mut minl = minl;
    let mut minr = minr;
    let mut no_room = patch;
    let num3 = 5;
    let mut num4 = j - 6;
    let mut num5 = 50;
    let mut num6 = rng.range(400, 700);
    let extra_living = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES);
    let not_bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let skyblock = world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
    if extra_living {
        // `WorldGen.cs:29179`: `float num7 = Main.maxTilesY / 1200;` — the
        // `int` division truncates BEFORE widening (medium 1800 -> 1, not 1.5).
        let scale = (world.height / 1200) as f64;
        num6 *= 5;
        if rng.chance(3) {
            num5 = (rng.range(200, 1500) as f64 * scale) as i32;
        } else if rng.chance(2) {
            num5 = (rng.range(50, 400) as f64 * scale) as i32;
        }
    } else if not_bees && tenth && !drunk {
        num6 *= 5;
    }
    let mut num8 = 0;
    let mut flag3 = true;
    let mut num9 = rng.range(5, 16);
    // `WorldGen.cs:29197-29200` — a dual-dungeon overlap clamps the passage
    // length to the dungeon's OUTER top (stop 2 tiles above it).
    if let Some(idx) = potential_dungeon_overlap(
        dual_dungeons,
        minl,
        num4,
        (minr - minl).max(1),
        num6,
    ) {
        if let Some(dual) = dual_dungeons {
            num6 = dual.dungeons[idx].outer.top() - num4 - 2;
        }
    }
    let mut dungeon_seen = false;
    while num6 > 0 {
        // `WorldGen.cs:29203-29225`: the skyblock arm resets the countdown
        // while the passage stays above the last 20 rows and stops past them;
        // the Underworld stop and the shimmer abort live in the else arm only.
        if skyblock {
            if num4 < world.height - 20 {
                num6 = 100;
                num5 = 100;
            } else {
                num6 = 0;
                num5 = 0;
            }
        } else {
            // `WorldGen.cs:29218`: the Underworld stop draws `Next(15, 31)` on
            // EVERY row.
            if num4 > world.height - 200 + rng.range(15, 31) {
                num6 = 0;
            }
            // `WorldGen.cs:29222-29226`: the extraLivingTrees passage abort when
            // the passage centre comes within 120 px of `GenVars.shimmerPosition`.
            if extra_living {
                if let Some((shimmer_x, shimmer_y)) = shimmer_position {
                    let dx = ((minl + minr) / 2 - shimmer_x) as f64;
                    let dy = (num4 - shimmer_y) as f64;
                    if (dx * dx + dy * dy).sqrt() < 120.0 {
                        num5 = 0;
                        num6 = 0;
                    }
                }
            }
        }
        num4 += 1;
        num6 -= 1;
        num5 -= 1;
        let num10 = (minl + minr) / 2;
        // `WorldGen.cs:29232`: both wall-244 edge columns open → stop.
        let edge_open = |world: &World, x: i32, y: i32| {
            world.tile(x, y).is_none_or(|t| !t.active()) && wall_at(world, x, y) == WALL_LIVING_WOOD
        };
        if edge_open(world, minl, num4) && edge_open(world, minr, num4) {
            num6 = 0;
            break;
        }
        let mut num11 = 1;
        if num4 > j && w <= 4 {
            num11 += 1;
        }
        for i in (minl - num11)..=(minr + num11) {
            if wall_dungeon_at(world, i, num4) {
                no_room = true;
                dungeon_seen = true;
            }
            if i > num10 - 2 && i <= num10 + 1 {
                // `WorldGen.cs:29249-29280`: the 3-wide interior carve.
                if num4 > j - 4 {
                    let above_kind = kind_at(world, i, num4 - 1);
                    let below_kind = kind_at(world, i, num4 + 1);
                    let kind = kind_at(world, i, num4);
                    if !matches!(kind, 19 | 15 | 304 | 21 | 10)
                        && !matches!(above_kind, 15 | 304 | 21 | 10)
                        && below_kind != 10
                    {
                        if let Some(t) = world.tile_mut(i, num4) {
                            t.flags &= !crate::tile::FLAG_ACTIVE;
                        }
                    }
                    if !wall_dungeon_at(world, i, num4)
                        && !matches!(wall_at(world, i, num4), 3 | 83)
                    {
                        if let Some(t) = world.tile_mut(i, num4) {
                            t.wall = WALL_LIVING_WOOD;
                        }
                    }
                    if !wall_dungeon_at(world, i - 1, num4)
                        && (wall_at(world, i - 1, num4) > 0
                            || (num4 as f64) >= world.world_surface)
                    {
                        if let Some(t) = world.tile_mut(i - 1, num4) {
                            t.wall = WALL_LIVING_WOOD;
                        }
                    }
                    if !wall_dungeon_at(world, i + 1, num4)
                        && (wall_at(world, i + 1, num4) > 0
                            || (num4 as f64) >= world.world_surface)
                    {
                        if let Some(t) = world.tile_mut(i + 1, num4) {
                            t.wall = WALL_LIVING_WOOD;
                        }
                    }
                    // `WorldGen.cs:29274-29278`: the passage entrance step.
                    // `flag4` is clear when the cell one row under the carve is
                    // an air cell over wall 34; otherwise `num4 == j` lays the
                    // tile-19 platform at the entrance row.
                    let flag4 = !(world
                        .tile(i, num4 + 1)
                        .is_none_or(|t| !t.active())
                        && wall_at(world, i, num4 + 1) == 34);
                    if num4 == j && flag4 {
                        if let Some(t) = world.tile_mut(i, num4 + 1) {
                            t.flags &= !crate::tile::FLAG_ACTIVE;
                        }
                        place_platform(world, i, num4 + 1, 23);
                    }
                }
            } else {
                // `WorldGen.cs:29281-29304`: the shell wall and the wall-244
                // band just under the trunk.
                let kind = kind_at(world, i, num4);
                let left_kind = kind_at(world, i - 1, num4);
                let right_kind = kind_at(world, i + 1, num4);
                if !matches!(kind, 15 | 304 | 21 | 10)
                    && left_kind != 10
                    && right_kind != 10
                {
                    if !wall_dungeon_at(world, i, num4)
                        && !matches!(wall_at(world, i, num4), 3 | 83)
                        && (world.tile(i, num4).is_some_and(|t| t.active())
                            || wall_at(world, i, num4) != 34)
                    {
                        place_wood(world, i, num4);
                    }
                    if left_kind == 40 {
                        set_kind_raw(world, i - 1, num4, 0);
                    }
                    if right_kind == 40 {
                        set_kind_raw(world, i + 1, num4, 0);
                    }
                }
                if num4 <= j && num4 > j - 4 && i > minl - num11 && i <= minr + num11 - 1 {
                    if let Some(t) = world.tile_mut(i, num4) {
                        t.wall = WALL_LIVING_WOOD;
                    }
                }
            }
        }
        // `WorldGen.cs:29311-29361`: the six-row drift + tunnel retrigger.
        num8 += 1;
        if num8 >= 6 {
            num8 = 0;
            let mut num12 = rng.range(0, 3);
            if num12 == 0 {
                num12 = -1;
            }
            if flag3 {
                num12 = 2;
            }
            if num12 == -1 && wall_at(world, minl - num3, num4) == WALL_LIVING_WOOD {
                num12 = 1;
            } else if num12 == 1 && wall_at(world, minr + num3, num4) == WALL_LIVING_WOOD {
                num12 = -1;
            }
            if num12 == 2 {
                // The first six-row block reserves the secret room; the
                // room body lands later via `grow_living_tree_passage_room`.
                flag3 = false;
                // `WorldGen.cs:29335-29347`: the reserved block's tile-19
                // platform strip — style 12 inside a dungeon, else 23.
                let style = if wall_dungeon_at(world, minl, num4 + 1)
                    || wall_dungeon_at(world, minl + 1, num4 + 1)
                    || wall_dungeon_at(world, minl + 2, num4 + 1)
                {
                    12
                } else {
                    23
                };
                for k in minl..=minr {
                    if k > num10 - 2 && k <= num10 + 1 {
                        if let Some(t) = world.tile_mut(k, num4 + 1) {
                            t.flags &= !crate::tile::FLAG_ACTIVE;
                        }
                        place_platform(world, k, num4 + 1, style);
                    }
                }
            } else {
                minl += num12;
                minr += num12;
            }
            if patch {
                num9 -= 1;
                if num9 <= 0 {
                    let tunnel_ok = horizontal_tunnel(world, rng, num10, num4, dual_dungeons);
                    num9 = if tunnel_ok {
                        rng.range(5, 21)
                    } else {
                        rng.range(2, 11)
                    };
                }
            }
            // The secret-room trigger (`:29362-29366`): carve the room at
            // the first six-row block after the countdown hits zero.
            if num5 <= 0 && !no_room {
                no_room = true;
                grow_living_tree_passage_room(
                    world,
                    rng,
                    minl,
                    minr,
                    num4,
                    stock.as_deref_mut(),
                    dual_dungeons,
                    &mut *hell_chest,
                    hell_chest_item,
                );
            }
        }
        // The C# has two stop tests: `flag2` (dungeon wall seen) uses the
        // `num4+1..num4+2` band, otherwise `num5>0` continues and the
        // `num4+1..num4+4` band is checked.
        let band_open = |world: &World, lo: i32, hi: i32| {
            for x in minl..=minr {
                for y in (num4 + lo)..=(num4 + hi) {
                    if body_solid_at(world, x, y) {
                        return false;
                    }
                }
            }
            true
        };
        if dungeon_seen {
            if band_open(world, 1, 2) {
                num6 = 0;
            }
        } else if num5 <= 0 {
            if band_open(world, 1, 4) {
                num6 = 0;
            }
        }
    }
    // `WorldGen.cs:29409-29433`: restore the refs and fill the entrance room
    // walls (the 3×3-solid inner cells only).
    minl = start_minl;
    minr = start_minr;
    for x in minl..=minr {
        for y in (j - 3)..=j {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags &= !crate::tile::FLAG_ACTIVE;
            }
            let mut flag7 = true;
            for xx in (x - 1)..=(x + 1) {
                for yy in (y - 1)..=(y + 1) {
                    if world.tile(xx, yy).is_some_and(|t| !t.active() && t.wall == 0) {
                        flag7 = false;
                    }
                }
            }
            if flag7 && !wall_dungeon_at(world, x, y) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = WALL_LIVING_WOOD;
                }
            }
        }
    }
}

/// `GrowLivingTreePassageRoom` (`WorldGen.cs:29436-29644`): the wide
/// furniture room the passage carves once the `num5` countdown expires. The
/// RNG ledger is verbatim:
///
/// * `Next(2)` — the direction (`0 -> -1`);
/// * `Next(15, 30)` — the first chamber's half-width;
/// * `Next(5, 9)` + `Next(4, 6)` — the second chamber's expansion;
/// * `Next(2)` (`num9`) and, on success, a second `Next(4)` — the two chairs;
/// * `Next(3)` — the chest's main item (832, or 4281).
///
/// The furniture writes are simplified to the tile/frame fields the port
/// carries (no `TileObjectData` chain); the chest rides the same
/// `stock_placed_chest` seam as every other placement site.
fn grow_living_tree_passage_room(
    world: &mut World,
    rng: &mut Rng,
    minl: i32,
    minr: i32,
    y: i32,
    mut stock: Option<&mut ChestStockHook<'_>>,
    dual_dungeons: Option<&DualDungeonSetup>,
    hell_chest: &mut usize,
    hell_chest_item: &[u16],
) {
    let mut dir = rng.range(0, 2);
    if dir == 0 {
        dir = -1;
    }
    let floor = y - 2;
    let center = (minl + minr) / 2;
    let mut left = center;
    if dir < 0 {
        left -= 1;
    }
    if dir > 0 {
        left += 1;
    }
    let half = rng.range(15, 30);
    let mut right = left + half;
    if dir < 0 {
        right = left;
        left -= half;
    }
    // `:29460-29469`: an open sky cell above the world surface aborts the
    // room (the passage hangs in the open).
    for i in left..right {
        for j in (y - 20)..(y + 10) {
            if world.tile(i, j).is_none_or(|t| t.wall == 0 && !t.active())
                && (j as f64) < world.world_surface
            {
                return;
            }
        }
    }
    // `WorldGen.cs:29470` — a potential-dungeon overlap aborts the room
    // (the C# `Rectangle(left, y-20, right, y+10)`).
    if potential_dungeon_overlap(dual_dungeons, left, y - 20, right, y + 10).is_some() {
        return;
    }
    // `:29474-29507`: the first chamber.
    for k in left..=right {
        for l in (floor - 2)..=(y + 2) {
            grass_to_dirt_ring(world, k, l);
            if wall_at(world, k, l) != WALL_LIVING_WOOD && kind_at(world, k, l) != 19 {
                place_wood(world, k, l);
            }
            if l >= floor && l <= y {
                if let Some(t) = world.tile_mut(k, l) {
                    t.liquid = 0;
                    t.wall = WALL_LIVING_WOOD;
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                }
            }
        }
    }
    // `:29508-29509`: the entrance door — `PlaceTile(…, 10, …, 7)` runs `PlaceDoor`
    // (three rows, one `Next(3)` frame roll per row).
    place_door(world, rng, center + 3 * dir, y, 7);
    // `:29510-29522`: the second chamber's expansion.
    let extra = rng.range(5, 9);
    let depth = rng.range(4, 6);
    if dir < 0 {
        right = left + extra;
        left -= extra;
    } else {
        left = right - extra;
        right += extra;
    }
    let floor2 = y - depth;
    for m in (left - 2)..=(right + 2) {
        for n in (floor2 - 2)..=(y + 2) {
            if wall_at(world, m, n) != WALL_LIVING_WOOD && kind_at(world, m, n) != 19 {
                place_wood(world, m, n);
            }
            if n >= floor2 && n <= y && m >= left && m <= right {
                if let Some(t) = world.tile_mut(m, n) {
                    t.liquid = 0;
                    t.wall = WALL_LIVING_WOOD;
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                }
            }
        }
    }
    // `:29557-29562`: the second door. Its column already sits inside the
    // first chamber's cleared band (`:29474-29506` writes wall 244 and clears
    // rows `Y-2..=Y`), so the second loop's `place_wood` skips it and
    // `PlaceTile`'s `Collision.EmptyTile` gate passes — the door lands and
    // spends its three `Next(3)` rolls.
    let door_x = if dir < 0 { right + 2 } else { left - 2 };
    place_door(world, rng, door_x, y, 7);
    // `:29563-29578`: the first chair (`Next(2)`; on success `num9 = 4`).
    // `PlaceTile(num8, Y, 15, ..., 5)` → `Place1x2`; the `dir < 0` frame bump
    // is the C# caller's own write after the placement call (it runs even
    // when the `Place1x2` gate refuses).
    let mut num9 = 2;
    let mut chair_x = if dir < 0 { left } else { right };
    if rng.range(0, num9) == 0 {
        num9 += 2;
        place_1x2(world, chair_x, y, 15, 5);
        if dir < 0 {
            bump_frame_x(world, chair_x, y - 1, 18);
            bump_frame_x(world, chair_x, y, 18);
        }
    }
    // `:29579-29584`: the Living Loom (`PlaceTile(..., 304, style 0)` →
    // `Place3x3`'s `num = -2` 3×3 arm).
    chair_x = if dir < 0 { left + 2 } else { right - 2 };
    place_3x3(world, chair_x, y, 304, 0);
    // `:29585-29598`: the second chair (same `num9`, so `Next(4)` after a
    // successful first chair).
    chair_x = if dir < 0 { left + 4 } else { right - 4 };
    if rng.range(0, num9) == 0 {
        place_1x2(world, chair_x, y, 15, 5);
        if dir > 0 {
            bump_frame_x(world, chair_x, y - 1, 18);
            bump_frame_x(world, chair_x, y, 18);
        }
    }
    // `:29599-29608`: the chest's main item, then the buried-chest place.
    let chest_x = if dir < 0 { left + 8 } else { right - 7 };
    let main = if rng.range(0, 3) == 0 { 4281 } else { 832 };
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        // `:29609-29643`: the remix arm — `Next(1, 3)` extra buried chests at
        // random sites (53/147/59 vetoes, 1000 attempts each), each style 12
        // with the same main item, then the room chest with main 0 and the
        // crimson/corruption style (14/7).
        let count = rng.range(1, 3);
        for _ in 0..count {
            let mut tries = 1000;
            let mut placed = false;
            while !placed {
                tries -= 1;
                if tries <= 0 {
                    break;
                }
                let cx = rng.range(world.width / 8, world.width - world.width / 8);
                let cy = rng.range(world.rock_layer as i32, world.height - 350);
                if !tile_nearby_kind(world, cx, cy, 53, 20)
                    && !tile_nearby_kind(world, cx, cy, 147, 20)
                    && !tile_nearby_kind(world, cx, cy, 59, 20)
                {
                    let flags = room_chest_flags(world);
                    if let Some(p) = super::buried_chest::add_buried_chest(
                        world,
                        cx,
                        cy,
                        main,
                        false,
                        12,
                        false,
                        0,
                        world.world_surface,
                        world.rock_layer,
                        flags,
                        0,
                        0,
                        &mut *hell_chest,
                        hell_chest_item,
                        rng,
                    ) {
                        super::chest_stock::stock_placed_chest_resolved(
                            world,
                            stock.as_deref_mut(),
                            rng,
                            p.x,
                            p.y,
                            // A10-0078 / WorldGen.cs:36439,36505,36531: chest_style
                            // is the caller's ARGUMENT (`12`), not resolved num9.
                            12,
                            p.style,
                            p.kind,
                            p.main_item,
                            false,
                            Some(p.plain_wood),
                            p.flag12,
                            // A10-0040: carry the core-resolved flag2 too.
                            p.flag2,
                        );
                        placed = true;
                    }
                }
            }
        }
        let style = if world.crimson { 14 } else { 7 };
        let flags = room_chest_flags(world);
        if let Some(p) = super::buried_chest::add_buried_chest(
            world,
            chest_x,
            y,
            0,
            false,
            style,
            false,
            0,
            world.world_surface,
            world.rock_layer,
            flags,
            0,
            0,
            &mut *hell_chest,
            hell_chest_item,
            rng,
        ) {
            super::chest_stock::stock_placed_chest_resolved(
                world,
                stock.as_deref_mut(),
                rng,
                p.x,
                p.y,
                // A10-0078 / WorldGen.cs:36439,36505,36531: chest_style is the
                // caller's ARGUMENT (`style` = 14/7), not the resolved num9.
                style,
                p.style,
                p.kind,
                p.main_item,
                false,
                Some(p.plain_wood),
                p.flag12,
                // A10-0040: carry the core-resolved flag2 too.
                p.flag2,
            );
        }
    } else {
        place_room_chest(
            world,
            rng,
            chest_x,
            y,
            main,
            stock.as_deref_mut(),
            &mut *hell_chest,
            hell_chest_item,
        );
    }
}

/// The 40 ⇄ 0 ring conversions the room does around every cell
/// (`WorldGen.cs:29478-29493` / `:29527-29542`).
fn grass_to_dirt_ring(world: &mut World, x: i32, y: i32) {
    if kind_at(world, x - 1, y) == 40 {
        set_kind_raw(world, x - 1, y, 0);
    }
    if kind_at(world, x + 1, y) == 40 {
        set_kind_raw(world, x + 1, y, 0);
    }
    if kind_at(world, x, y - 1) == 40 {
        set_kind_raw(world, x, y - 1, 0);
    }
    if kind_at(world, x, y + 1) == 40 {
        set_kind_raw(world, x, y + 1, 0);
    }
}

/// `Main.tileSolid` as the plain array read the door probes use — no
/// `SolidTile` slope/top/half-brick exclusions (`WorldGen.cs:60466`, `:32091`).
/// `GrowLivingTree` flips `Main.tileSolid[48] = false` for the whole call
/// (`WorldGen.cs:28388`, restored `:28895`), so spikes read non-solid.
fn solid_kind_at(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| td::TILE_SOLID.has(t.kind) && t.kind != 48)
}

/// `SolidTile2` with the `GrowLivingTree` spike flip (`WorldGen.cs:28388`).
fn body_solid_tile2(world: &World, x: i32, y: i32) -> bool {
    crate::edit::solid_tile2(world, x, y) && kind_at(world, x, y) != 48
}

/// `PlaceTile`'s pre-dispatch `Tile.Clear(Tile | TilePaint | Slope)`
/// (`WorldGen.cs:60070-60073`, `Tile.cs:744-777`): an inactive target cell
/// loses kind/frames, block paint, Glow/Echo coatings and slope/half-brick
/// before the tile arm runs.
fn clear_place_tile_target(world: &mut World, x: i32, y: i32) {
    if active_at(world, x, y) {
        return;
    }
    world.set_invisible_block(x, y, false);
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 0;
        t.flags &= !(crate::tile::FLAG_ACTIVE
            | crate::tile::FLAG_HALF_BRICK
            | crate::tile::FLAG_FULLBRIGHT);
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.set_slope(0);
    }
}

/// `Main.tile[].active()` (the plain flag, not `nactive()`).
fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `PlaceTile`'s tile-10 arm + `PlaceDoor` (`WorldGen.cs:60440-60479` /
/// `:32083-32113`). `Collision.EmptyTile(i, j) || !Main.tileSolid[10]`
/// (`:59970`) makes an occupied cell refuse the door before any probe, so a
/// refused door writes nothing and draws nothing. Otherwise the anchor is one
/// row above `y` under a two-cell air gap and a solid ceiling, else one row
/// below; `PlaceDoor` then needs a solid ceiling two rows above the anchor and
/// `SolidTile` two rows below, and a landed door writes its three rows with
/// one `Next(3)` frame roll per row (`:32096-32104`).
fn place_door(world: &mut World, rng: &mut Rng, x: i32, y: i32, style: i32) -> bool {
    // `:59970`: `Collision.EmptyTile` (tile 10 is solid, so nothing bypasses).
    if active_at(world, x, y) {
        return false;
    }
    clear_place_tile_target(world, x, y);
    // `:60466-60478`: the anchor probe.
    let anchor = if !active_at(world, x, y - 1)
        && !active_at(world, x, y - 2)
        && active_at(world, x, y - 3)
        && solid_kind_at(world, x, y - 3)
    {
        y - 1
    } else if active_at(world, x, y + 1)
        || active_at(world, x, y + 2)
        || !active_at(world, x, y + 3)
        || !solid_kind_at(world, x, y + 3)
    {
        return false;
    } else {
        y + 1
    };
    // `PlaceDoor` (`WorldGen.cs:32091`): `nactive && tileSolid` two rows above
    // the anchor, `SolidTile` two rows below.
    let ceiling_ok = world
        .tile(x, anchor - 2)
        .is_some_and(|t| t.active() && !t.inactive() && td::TILE_SOLID.has(t.kind) && t.kind != 48);
    if !ceiling_ok || !body_solid_at(world, x, anchor + 2) {
        return false;
    }
    let frame_x_base = 54 * (style / 36);
    let frame_y_base = 54 * (style % 36);
    for row in 0..3 {
        let frame_x = (frame_x_base + rng.range(0, 3) * 18) as i16;
        if let Some(t) = world.tile_mut(x, anchor - 1 + row) {
            t.kind = 10;
            t.frame_x = frame_x;
            t.frame_y = (frame_y_base + 18 * row) as i16;
            t.flags |= crate::tile::FLAG_ACTIVE;
        }
    }
    true
}

/// `WorldGen.Place1x2(x, y, type, style)` (`WorldGen.cs:47109-47136`), the
/// arm `PlaceTile` dispatches for tile 15 (`:60624-60638`): the two-tile
/// furniture occupies `(x, y - 1)` and `(x, y)` when `SolidTile2(x, y + 1)`
/// and `!tile[x, y - 1].active()`, with `frameY = style * 40` on the upper
/// cell and `style * 40 + 18` on the lower, `frameX = 0` on both. The C#
/// `&` reads both operands before the test.
fn place_1x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32) -> bool {
    clear_place_tile_target(world, x, y);
    let floor_ok = body_solid_tile2(world, x, y + 1);
    let top_free = !active_at(world, x, y - 1);
    if !(floor_ok && top_free) {
        return false;
    }
    let base = (style * 40) as i16;
    for (row_y, frame_y) in [(y - 1, base), (y, base + 18)] {
        if let Some(t) = world.tile_mut(x, row_y) {
            t.kind = kind;
            t.frame_x = 0;
            t.frame_y = frame_y;
            t.flags |= crate::tile::FLAG_ACTIVE;
        }
    }
    true
}

/// `WorldGen.Place3x3(x, y, type, style)` (`WorldGen.cs:54074-54174`) for the
/// `type ∈ 300..=308` family (`num = -2`, rows `y - 2..=y`), the arm
/// `PlaceTile` dispatches for the Living Loom 304 (`:60564-60568`): the gate
/// is all nine cells inactive plus `SolidTile2(k, y + 1)` under each of the
/// three columns; the write fills the 3×3 with
/// `frameX = style * 54 + col * 18` (for columns `x-1`, `x`, `x+1` at
/// `col = 0, 1, 2`) and `frameY = row * 18` (for rows `y-2`, `y-1`, `y` at
/// `row = 0, 1, 2`).
fn place_3x3(world: &mut World, x: i32, y: i32, kind: u16, style: i32) -> bool {
    clear_place_tile_target(world, x, y);
    for dx in -1..=1 {
        for dy in -2..=0 {
            if active_at(world, x + dx, y + dy) {
                return false;
            }
        }
    }
    for k in (x - 1)..=(x + 1) {
        if !body_solid_tile2(world, k, y + 1) {
            return false;
        }
    }
    let base_x = style * 18 * 3;
    for row in 0..3i32 {
        for col in 0..3i32 {
            if let Some(t) = world.tile_mut(x + col - 1, y - 2 + row) {
                t.kind = kind;
                t.frame_x = (base_x + col * 18) as i16;
                t.frame_y = (row * 18) as i16;
                t.flags |= crate::tile::FLAG_ACTIVE;
            }
        }
    }
    true
}

/// `PlaceTile`'s tile-19 (platform) arm (`WorldGen.cs:60818-60821`): the only
/// write is `frameY = 18 * style` plus the type/active flags — platform cells
/// are not solid, so the caller's `active(false)` is all `PlaceTile`'s
/// `EmptyTile` gate needs, and no RNG is spent.
fn place_platform(world: &mut World, x: i32, y: i32, style: i32) {
    clear_place_tile_target(world, x, y);
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.frame_y = (18 * style) as i16;
    t.kind = 19;
    t.flags |= crate::tile::FLAG_ACTIVE;
}

fn bump_frame_x(world: &mut World, x: i32, y: i32, by: i16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.frame_x = t.frame_x.saturating_add(by);
    }
}

/// The per-world `ChestSeedFlags` the C# `AddBuriedChest` reads from the game
/// statics (`Main.tenthAnniversaryWorld`, `remixWorldGen`, `crimson`,
/// `SecretSeed.*`): the same wiring as `dungeon::chest_flags`
/// (`dungeon.rs:2104-2118`), kept local because that builder is module-private.
fn room_chest_flags(world: &World) -> super::buried_chest::ChestSeedFlags {
    use crate::seeds::{MicroSeedFlags, SeedFlags};
    super::buried_chest::ChestSeedFlags {
        remix: world.seeds.contains(SeedFlags::REMIX),
        get_good: world.seeds.contains(SeedFlags::FOR_THE_WORTHY),
        drunk: world.seeds.contains(SeedFlags::DRUNK),
        anniversary: world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY),
        not_the_bees: world.seeds.contains(SeedFlags::NOT_THE_BEES),
        dont_starve: world.seeds.contains(SeedFlags::DONT_STARVE),
        no_traps: world.seeds.contains(SeedFlags::NO_TRAPS),
        error_world: world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD),
        crimson: world.crimson,
        crimson_left: world.crimson_left,
        dual_dungeons: world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS),
    }
}

/// `AddBuriedChest(chest_x, y, main, …, 12, …)` from the room
/// (`WorldGen.cs:29627-29642`): the shared core scans down to the first solid
/// floor, applies the shimmer / planter's-bulb and boulder/altar vetoes, the
/// style-12 living-tree wall probe, and places the 2×2 chest; the site then
/// rides the stocking seam. The core draws no RNG for the classic style-12 arm.
fn place_room_chest(
    world: &mut World,
    rng: &mut Rng,
    x: i32,
    y: i32,
    main: u16,
    mut stock: Option<&mut ChestStockHook<'_>>,
    hell_chest: &mut usize,
    hell_chest_item: &[u16],
) {
    let world_surface = world.world_surface;
    let rock_layer = world.rock_layer;
    let flags = room_chest_flags(world);
    let placed = super::buried_chest::add_buried_chest(
        world,
        x,
        y,
        main,
        false,
        12,
        false,
        0,
        world_surface,
        rock_layer,
        flags,
        0,
        0,
        hell_chest,
        hell_chest_item,
        rng,
    );
    if let Some(p) = placed {
        super::chest_stock::stock_placed_chest_resolved(
            world,
            stock.as_deref_mut(),
            rng,
            p.x,
            p.y,
            // A10-0078 / WorldGen.cs:36439,36505,36531: chest_style is the
            // caller's ARGUMENT (`12`), not the core-resolved num9.
            12,
            p.style,
            p.kind,
            p.main_item,
            false,
            Some(p.plain_wood),
            p.flag12,
            // A10-0040: carry the core-resolved flag2 too.
            p.flag2,
        );
    }
}

/// `GrowLivingTree_HorizontalTunnel` (`WorldGen.cs:28921-29162`): scans both
/// directions for a wall-244 exit or an open 3×3 pocket, then carves the
/// 3-wide tunnel between them. Returns `false` when no exit was found (the
/// caller then draws `Next(2,11)` instead of `Next(5,21)`).
fn horizontal_tunnel(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    dual_dungeons: Option<&DualDungeonSetup>,
) -> bool {
    let mut num = i;
    let mut num2 = i;
    let mut num3 = 80;
    let extra_living = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES);
    let not_bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    if extra_living {
        num3 = if rng.chance(5) {
            rng.range(400, 600)
        } else if !rng.chance(2) {
            // `WorldGen.cs:28926-28936`: `(Next(2) != 0) ? Next(80, 200) : Next(200, 400)`.
            rng.range(80, 200)
        } else {
            rng.range(200, 400)
        };
    } else if not_bees && !drunk {
        num3 *= 3;
    }
    let mut num4 = 1;
    if rng.chance(2) {
        num4 = -1;
    }
    for _k in 0..2 {
        let mut found = false;
        // `WorldGen.cs:28947-29012`: the right scan.
        if num == i && num4 > 0 {
            // `WorldGen.cs:28952` — a potential-dungeon overlap refuses the
            // rightward scan (the C# `Rectangle(i+5, j-7, i+num3, j+7)`).
            if potential_dungeon_overlap(dual_dungeons, i + 5, j - 7, i + num3, j + 7)
                .is_some()
            {
                return false;
            }
            for l in (i + 5)..(i + num3) {
                if !in_world_fluff(world, l, j, 10) {
                    return false;
                }
                if kind_at(world, l, j) == 48 {
                    break;
                }
                if kind_at(world, l, j) == TILE_LIVING_WOOD {
                    let mut flag = false;
                    for n in (j - 2)..=j {
                        if wall_at(world, l + 2, n) != WALL_LIVING_WOOD {
                            flag = true;
                        }
                    }
                    if !flag {
                        num2 = l + 2;
                    }
                    break;
                }
                if world.tile(l, j).is_some_and(|t| t.active()) {
                    continue;
                }
                let mut flag2 = true;
                for n in (j - 2)..=j {
                    if (j as f64) < world.world_surface + 3.0
                        && (wall_at(world, l + 1, n) == 0
                            || wall_at(world, l + 2, n) == 0
                            || wall_at(world, l + 3, n) == 0)
                    {
                        return false;
                    }
                    if world.tile(l, n).is_some_and(|t| t.active())
                        || world.tile(l + 1, n).is_some_and(|t| t.active())
                        || world.tile(l + 2, n).is_some_and(|t| t.active())
                    {
                        flag2 = false;
                    }
                }
                if flag2 {
                    num2 = l;
                    break;
                }
            }
            found = num2 != i;
        }
        // `WorldGen.cs:29013-29075`: the left scan.
        if num2 == i && num4 < 0 {
            // `WorldGen.cs:29016` — a potential-dungeon overlap refuses the
            // leftward scan (the C# `Rectangle(i-num3, j-7, i-5, j+7)`).
            if potential_dungeon_overlap(dual_dungeons, i - num3, j - 7, i - 5, j + 7)
                .is_some()
            {
                return false;
            }
            let mut l = i - 5;
            while l > i - num3 {
                if !in_world_fluff(world, l, j, 10) {
                    return false;
                }
                if kind_at(world, l, j) == 48 {
                    break;
                }
                if kind_at(world, l, j) == TILE_LIVING_WOOD {
                    let mut flag = false;
                    for n in (j - 2)..=j {
                        if wall_at(world, l - 3, n) != WALL_LIVING_WOOD {
                            flag = true;
                        }
                    }
                    if !flag {
                        num = l - 2;
                    }
                    break;
                }
                if !world.tile(l, j).is_some_and(|t| t.active()) {
                    let mut flag3 = true;
                    for n in (j - 2)..=j {
                        if (j as f64) < world.world_surface + 3.0
                            && (wall_at(world, l - 1, n) == 0
                                || wall_at(world, l - 2, n) == 0
                                || wall_at(world, l - 3, n) == 0)
                        {
                            return false;
                        }
                        if world.tile(l, n).is_some_and(|t| t.active())
                            || world.tile(l - 1, n).is_some_and(|t| t.active())
                            || world.tile(l - 2, n).is_some_and(|t| t.active())
                        {
                            flag3 = false;
                        }
                    }
                    if flag3 {
                        num = l;
                        break;
                    }
                }
                l -= 1;
            }
            found = num != i;
        }
        num4 *= -1;
        if found {
            break;
        }
    }
    if num == num2 {
        return false;
    }
    // `WorldGen.cs:29082-29160`: the carve.
    let mut flag4 = false;
    let mut flag5 = false;
    for yy in (j - 5)..=(j + 1) {
        for xx in num..=num2 {
            let mut band = 2;
            if (xx - num2).abs() > 3 && (xx - num).abs() > 3 {
                band = 4;
            }
            let kind = kind_at(world, xx, yy);
            if wall_at(world, xx, yy) != WALL_LIVING_WOOD
                && !matches!(kind, 19 | 15 | 304 | 21 | 10)
            {
                if !wall_dungeon_at(world, xx, yy)
                    && (!world.tile(xx, yy).is_some_and(|t| t.active())
                        || (!wall_dungeon_at(world, xx, yy - 1)
                            && !wall_dungeon_at(world, xx, yy + 1)))
                    && (world.tile(xx, yy).is_some_and(|t| t.active())
                        || wall_at(world, xx, yy) != 34)
                {
                    place_wood(world, xx, yy);
                }
                if kind_at(world, xx, yy - 1) == 40 {
                    set_kind_raw(world, xx, yy - 1, 0);
                }
                if kind_at(world, xx, yy + 1) == 40 {
                    set_kind_raw(world, xx, yy + 1, 0);
                }
            }
            if yy >= j - band
                && yy <= j
                && !matches!(kind, 19 | 15 | 304 | 21 | 10)
                && !matches!(kind_at(world, xx, yy - 1), 15 | 304 | 21 | 10)
                && kind_at(world, xx, yy + 1) != 10
            {
                if !wall_dungeon_at(world, xx, yy) {
                    if let Some(t) = world.tile_mut(xx, yy) {
                        t.wall = WALL_LIVING_WOOD;
                    }
                }
                if let Some(t) = world.tile_mut(xx, yy) {
                    t.liquid = 0;
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                }
            }
            if yy != j {
                continue;
            }
            let style = if wall_dungeon_at(world, xx, yy)
                || wall_dungeon_at(world, xx, yy - 1)
                || wall_dungeon_at(world, xx, yy - 2)
            {
                13
            } else {
                7
            };
            if xx <= num + 4 && !flag4 {
                if kind_at(world, xx - 1, yy) == 10 || kind_at(world, xx + 1, yy) == 10 {
                    flag4 = true;
                } else if rng.chance(3) {
                    // `:29134-29141`: `PlaceTile(..., 10, ..., style)`; flag4
                    // latches on the post-call cell type (`type == 10`).
                    place_door(world, rng, xx, yy, style);
                    if kind_at(world, xx, yy) == 10 {
                        flag4 = true;
                    }
                }
            }
            if xx >= num2 - 4 && !flag5 {
                if kind_at(world, xx - 1, yy) == 10 || kind_at(world, xx + 1, yy) == 10 {
                    flag5 = true;
                } else if rng.chance(3) {
                    // `:29151-29158`: the mirrored call, same post-call type test.
                    place_door(world, rng, xx, yy, style);
                    if kind_at(world, xx, yy) == 10 {
                        flag5 = true;
                    }
                }
            }
        }
    }
    true
}

// --- Wood Tree Walls (W4-g36 A4) ----------------------------------------------

/// The Wood Tree Walls pass (`GenPassNameID.LivingTreeWalls`,
/// `WorldGen.cs:15803-15835`): the living-wood wall fill — every surface
/// cell in `[25, maxTilesX - 25) × [25, worldSurface)` whose 5-cell cross
/// touches a living-wood tile (191) gets wall 244 when all four DIAGONAL
/// neighbours are living wood or already wall 244. RNG-free (the C# body
/// draws nothing — the `progress.Set` fractions are bookkeeping). The
/// `Skyblock.denyAllGeneration` gate (`:15805`) is the caller's.
///
/// The diagonal gate is the C#'s `k != i && l != j` (`:15821`) — BOTH
/// offsets non-zero, i.e. the four corners only (the edge-adjacent cells
/// are exempt). The cross test reads `.type` WITHOUT an active gate
/// (`:15814`), the corner test WITH one (`:15821`) — both verbatim.
pub(crate) fn wood_tree_walls(world: &mut World, world_surface: f64) {
    let kind_at = |world: &World, x: i32, y: i32| world.tile(x, y).map_or(0, |t| t.kind);
    for i in 25..world.width - 25 {
        let mut j = 25i32;
        while (j as f64) < world_surface {
            // The 5-cell cross (`:15814`).
            if kind_at(world, i, j) == TILE_LIVING_WOOD
                || kind_at(world, i, j - 1) == TILE_LIVING_WOOD
                || kind_at(world, i - 1, j) == TILE_LIVING_WOOD
                || kind_at(world, i + 1, j) == TILE_LIVING_WOOD
                || kind_at(world, i, j + 1) == TILE_LIVING_WOOD
            {
                let mut ok = true;
                for k in (i - 1)..=(i + 1) {
                    for l in (j - 1)..=(j + 1) {
                        // `k != i && l != j` — the four corners only.
                        if k != i && l != j {
                            let corner = world.tile(k, l);
                            let is_wood = corner.is_some_and(|t| t.active() && t.kind == TILE_LIVING_WOOD);
                            let wall = corner.map_or(0, |t| t.wall);
                            if !is_wood && wall != WALL_LIVING_WOOD {
                                ok = false;
                            }
                        }
                    }
                }
                if ok {
                    if let Some(t) = world.tile_mut(i, j) {
                        t.wall = WALL_LIVING_WOOD;
                    }
                }
            }
            j += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-g36 A4: a living-wood cross with four wood corners gets wall
    /// 244; a missing corner refuses; the edge-adjacent cells are exempt
    /// from the corner gate (`WorldGen.cs:15821`).
    #[test]
    fn a4_the_wall_fill_needs_four_wood_corners() {
        let mut w = World::new("wtw".into(), 80, 80);
        let put = |w: &mut World, x: i32, y: i32| {
            let i = w.index(x, y);
            w.tiles[i].kind = TILE_LIVING_WOOD;
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        };
        // The cross at (40, 40) + the four corners.
        for (x, y) in [(40, 40), (40, 39), (39, 40), (41, 40), (40, 41)] {
            put(&mut w, x, y);
        }
        for (x, y) in [(39, 39), (41, 39), (39, 41), (41, 41)] {
            put(&mut w, x, y);
        }
        wood_tree_walls(&mut w, 60.0);
        assert_eq!(w.tile(40, 40).unwrap().wall, WALL_LIVING_WOOD);
        // Remove one corner (make it inactive air): the fill refuses.
        let mut w2 = w.clone();
        let i = w2.index(41, 41);
        w2.tiles[i] = crate::tile::Tile::default();
        // Clear the wall the first run wrote so the second run re-tests.
        let __bi = w2.index(40, 40);
        w2.tiles[__bi].wall = 0;
        wood_tree_walls(&mut w2, 60.0);
        assert_eq!(w2.tile(40, 40).unwrap().wall, 0, "a missing corner refuses");
    }

    /// W4-g36 A4: an existing wall-244 corner counts as wood for the gate
    /// (`:15821`'s `wall != 244` disjunct), and the pass is RNG-free
    /// (two runs are tile-identical).
    #[test]
    fn a4_wall_244_corners_count_and_the_pass_is_rng_free() {
        let mut w = World::new("wtw".into(), 80, 80);
        let i = w.index(40, 40);
        w.tiles[i].kind = TILE_LIVING_WOOD;
        w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        // The four corners carry wall 244 but no tiles.
        for (x, y) in [(39, 39), (41, 39), (39, 41), (41, 41)] {
            let __bi = w.index(x, y);
            w.tiles[__bi].wall = WALL_LIVING_WOOD;
        }
        wood_tree_walls(&mut w, 60.0);
        assert_eq!(w.tile(40, 40).unwrap().wall, WALL_LIVING_WOOD);
        let before = w.tiles.clone();
        wood_tree_walls(&mut w, 60.0);
        assert_eq!(w.tiles, before, "the pass is idempotent and RNG-free");
    }

    /// A tree-friendly grassland: the empty sky `GrowLivingTree`'s clearance
    /// scan wants (50 wide, 20 tall), DIRT from row 200 down (the C#
    /// `TerrainPass` leaves the surface as dirt; `Spreading Grass` converts it
    /// later, AFTER Living Trees — so at anchor time `type == 0` is exact),
    /// and `world_surface = 225` (the terrain anchor's `max height + 25`).
    fn grassland(w: i32, h: i32) -> World {
        let mut world = World::new("lt".into(), w, h);
        world.world_surface = 225.0;
        for x in 0..w {
            for y in 200..h {
                let i = world.index(x, y);
                world.tiles[i].kind = 0;
                world.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        world
    }

    fn flat_surface(w: i32) -> Vec<i32> {
        vec![200; w as usize]
    }

    fn living_wood(world: &World) -> usize {
        world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_LIVING_WOOD)
            .count()
    }

    #[test]
    fn the_drunk_count_ladder_adds_two_per_world_unit() {
        // `WorldGen.cs:15590-15593`: `num4 += (int)(2.0 * num3)` — the
        // 4200-wide vanilla world (num3 = 1.0) grows exactly two more trees.
        let classic = World::new("lt".into(), 4200, 1200);
        let mut drunk = World::new("lt".into(), 4200, 1200);
        drunk.seeds |= crate::seeds::SeedFlags::DRUNK;
        for seed in [1u64, 7, 42, 5162020] {
            let mut a = Rng(seed);
            let mut b = Rng(seed);
            let base = living_tree_count(&classic, &mut a);
            let added = living_tree_count(&drunk, &mut b);
            assert_eq!(added, base + 2, "seed {seed}");
        }
        // And the narrower world scales with num3: the 2100 pin world adds
        // one (the `(int)` truncation of 2.0 * 0.5).
        let narrow = World::new("lt".into(), 2100, 1200);
        let mut narrow_drunk = World::new("lt".into(), 2100, 1200);
        narrow_drunk.seeds |= crate::seeds::SeedFlags::DRUNK;
        for seed in [3u64, 11] {
            let base = living_tree_count(&narrow, &mut Rng(seed));
            let added = living_tree_count(&narrow_drunk, &mut Rng(seed));
            assert_eq!(added, base + 1, "seed {seed}");
        }
    }

    #[test]
    fn the_drunk_patch_ladder_adds_two_to_four_attempts() {
        // `WorldGen.cs:15714-15717`: `num8 += genRand.Next(2, 5)` on top of
        // the `Next(4)` per-side count.
        let classic = World::new("lt".into(), 4200, 1200);
        let mut drunk = World::new("lt".into(), 4200, 1200);
        drunk.seeds |= crate::seeds::SeedFlags::DRUNK;
        for seed in [1u64, 5, 9] {
            let base = patch_tree_count(&classic, &mut Rng(seed));
            let added = patch_tree_count(&drunk, &mut Rng(seed));
            assert!(
                (2..=4).contains(&(added - base)),
                "seed {seed}: {base} + {added}"
            );
        }
    }

    #[test]
    fn the_tenth_bees_remix_and_error_ladders_add_their_own_arms() {
        // The remaining arms of both ladders (`WorldGen.cs:15576-15601` count,
        // `:15705-15725` patch): bees + tenth-anniversary, tenth-anniversary,
        // remix and the `error` micro seed. The `error` seed draws no count
        // arm — the count ladder has four arms, not five.
        let classic = World::new("lt".into(), 4200, 1200);
        for seed in [1u64, 7, 42] {
            let base = living_tree_count(&classic, &mut Rng(seed));
            let mut bees = World::new("lt".into(), 4200, 1200);
            bees.seeds |= crate::seeds::SeedFlags::NOT_THE_BEES;
            bees.seeds |= crate::seeds::SeedFlags::TENTH_ANNIVERSARY;
            assert_eq!(
                living_tree_count(&bees, &mut Rng(seed)),
                base + 10,
                "bees + tenth-anniversary count at seed {seed}"
            );
            let mut tenth = World::new("lt".into(), 4200, 1200);
            tenth.seeds |= crate::seeds::SeedFlags::TENTH_ANNIVERSARY;
            assert_eq!(
                living_tree_count(&tenth, &mut Rng(seed)),
                base + 3,
                "tenth-anniversary count at seed {seed}"
            );
            let mut remix = World::new("lt".into(), 4200, 1200);
            remix.seeds |= crate::seeds::SeedFlags::REMIX;
            assert_eq!(
                living_tree_count(&remix, &mut Rng(seed)),
                base + 2,
                "remix count at seed {seed}"
            );
            // Patch attempts: the same base `Next(4)` plus the arm's draw.
            let patch_base = patch_tree_count(&classic, &mut Rng(seed));
            let bees_added = patch_tree_count(&bees, &mut Rng(seed));
            assert!(
                (3..=6).contains(&(bees_added - patch_base)),
                "bees + tenth-anniversary patches at seed {seed}: {patch_base} + {bees_added}"
            );
            let tenth_added = patch_tree_count(&tenth, &mut Rng(seed));
            assert!(
                (2..=4).contains(&(tenth_added - patch_base)),
                "tenth-anniversary patches at seed {seed}: {patch_base} + {tenth_added}"
            );
            let remix_added = patch_tree_count(&remix, &mut Rng(seed));
            assert!(
                (1..=5).contains(&(remix_added - patch_base)),
                "remix patches at seed {seed}: {patch_base} + {remix_added}"
            );
            let mut error = World::new("lt".into(), 4200, 1200);
            error.micro_seeds |= crate::seeds::MicroSeedFlags::ERROR_WORLD;
            assert_eq!(
                living_tree_count(&error, &mut Rng(seed)),
                base,
                "the error seed draws no count arm at seed {seed}"
            );
            let error_added = patch_tree_count(&error, &mut Rng(seed));
            assert!(
                (1..=3).contains(&(error_added - patch_base)),
                "error patches at seed {seed}: {patch_base} + {error_added}"
            );
        }
    }

    #[test]
    fn the_classic_ladders_draw_nothing_extra() {
        // The golden rule: the classic path spends exactly vanilla's draws —
        // the base roll (+ the zero rescue) for the count, the single
        // `Next(4)` per side for the patches. Each helper's stream is
        // replayed against an independent ledger below.
        let world = World::new("lt".into(), 4200, 1200);
        for seed in [1u64, 7, 42] {
            let mut a = Rng(seed);
            let count = living_tree_count(&world, &mut a);
            let after_count = a.next_u32();
            let mut b = Rng(seed);
            let mut replay = b.range(0, 3);
            if replay == 0 && b.chance(2) {
                replay += 1;
            }
            assert_eq!(count, replay, "count at seed {seed}");
            assert_eq!(after_count, b.next_u32(), "count draws at seed {seed}");

            let mut c = Rng(seed);
            let attempts = patch_tree_count(&world, &mut c);
            let after_attempts = c.next_u32();
            let mut d = Rng(seed);
            let replay2 = d.range(0, 4);
            assert_eq!(attempts, replay2, "attempts at seed {seed}");
            assert_eq!(
                after_attempts,
                d.next_u32(),
                "attempts draws at seed {seed}"
            );
        }
    }

    #[test]
    fn the_drunk_world_grows_more_living_wood() {
        // Both ladders wired into the pass: over a seed sweep the drunk
        // worlds grow strictly more living wood than the classic ones on the
        // same seeds (the classic runs are the control).
        let mut classic_total = 0usize;
        let mut drunk_total = 0usize;
        let surface = flat_surface(4200);
        for seed in 1..=8u64 {
            let mut classic = grassland(4200, 1200);
            plant_living_trees(&mut classic, &mut Rng(seed), &surface, 320, 3880, (0, 0), None);
            classic_total += living_wood(&classic);

            let mut drunk = grassland(4200, 1200);
            drunk.seeds |= crate::seeds::SeedFlags::DRUNK;
            plant_living_trees(&mut drunk, &mut Rng(seed), &surface, 320, 3880, (0, 0), None);
            drunk_total += living_wood(&drunk);
        }
        assert!(
            drunk_total > classic_total,
            "drunk {drunk_total} wood tiles vs classic {classic_total}"
        );
    }

    /// A 4200-wide world (num3 = 1.0) carrying the `extraLivingTrees` micro
    /// seed and nothing else — the port stands in for `activeSecretSeedCount`.
    fn extra_trees_world() -> World {
        let mut world = World::new("lt".into(), 4200, 1200);
        world.micro_seeds |= crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES;
        world
    }

    #[test]
    fn the_extra_living_trees_count_ladder_adds_thirty_per_world_unit() {
        // `WorldGen.cs:15580-15585`: `num4 += (int)(30.0 * num3)` when
        // `!Variations.extraLivingTreesReducedAmount`. A lone
        // `extraLivingTrees` world has count 1 (< 6), and the port's noSurface
        // bit is clear, so the variation is FALSE — the 30 arm.
        let classic = World::new("lt".into(), 4200, 1200);
        let extra = extra_trees_world();
        for seed in [1u64, 7, 42, 5162020] {
            let base = living_tree_count(&classic, &mut Rng(seed));
            let added = living_tree_count(&extra, &mut Rng(seed));
            assert_eq!(added, base + 30, "seed {seed}");
        }
        // The reduced arm (3 per world unit) when the seed list is crowded:
        // the port reaches `activeSecretSeedCount >= 6` with five more micro
        // bits beside `extraLivingTrees`.
        let mut crowded = extra_trees_world();
        crowded.micro_seeds |= crate::seeds::MicroSeedFlags::PAINT_EVERYTHING_GRAY
            | crate::seeds::MicroSeedFlags::ERROR_WORLD
            | crate::seeds::MicroSeedFlags::RAINS_FOR_A_YEAR
            | crate::seeds::MicroSeedFlags::RANDOM_SPAWN
            | crate::seeds::MicroSeedFlags::ADD_TELEPORTERS;
        assert_eq!(crowded.micro_seeds.count(), 6);
        for seed in [1u64, 7, 42, 5162020] {
            let base = living_tree_count(&classic, &mut Rng(seed));
            let reduced = living_tree_count(&crowded, &mut Rng(seed));
            assert_eq!(reduced, base + 3, "seed {seed}");
        }
    }

    #[test]
    fn the_extra_living_trees_patch_ladder_adds_five_to_ten() {
        // `WorldGen.cs:15706-15709`: `num8 += genRand.Next(5, 11)` on top of
        // the `Next(4)` per-side count.
        let classic = World::new("lt".into(), 4200, 1200);
        let extra = extra_trees_world();
        for seed in [1u64, 5, 9] {
            let base = patch_tree_count(&classic, &mut Rng(seed));
            let added = patch_tree_count(&extra, &mut Rng(seed));
            assert!(
                (5..=10).contains(&(added - base)),
                "seed {seed}: {base} + {added}"
            );
        }
    }

    #[test]
    fn the_extra_living_trees_exclusion_band_narrows_to_150() {
        // `WorldGen.cs:15568` / `:15583`: `num = 200` → `num = 150`. The band
        // gate itself, read directly (the classic world is the control), plus
        // the pass-level effect: a canopy can hang 50 tiles over the band, so
        // the invariant window is `half - (exclusion - 50)` — columns
        // 2000..2200 for the flagged 150 band and 1950..2250 for the classic
        // 200 band. The assertions below check the inner core of each window
        // (flagged 2050..2150 above the surface, classic 2000..2200 over all
        // rows), keeping a further 50-column margin from that edge.
        let classic = World::new("lt".into(), 4200, 1200);
        let extra = extra_trees_world();
        assert_eq!(living_tree_exclusion(&classic), 200);
        assert_eq!(living_tree_exclusion(&extra), 150);
        let surface = flat_surface(4200);
        let wood_in_band = |world: &World, lo: i32, hi: i32| -> usize {
            (lo..hi)
                .flat_map(|x| {
                    (0..1200).filter_map(move |y| {
                        world
                            .tile(x, y)
                            .filter(|t| t.active() && matches!(t.kind, 191 | 192))
                    })
                })
                .count()
        };
        let wood_above_surface = |world: &World, lo: i32, hi: i32| -> usize {
            (lo..hi)
                .flat_map(|x| {
                    (0..199).filter_map(move |y| {
                        world
                            .tile(x, y)
                            .filter(|t| t.active() && matches!(t.kind, 191 | 192))
                    })
                })
                .count()
        };
        for seed in 1..=8u64 {
            let mut flagged = grassland(4200, 1200);
            flagged.micro_seeds |= crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES;
            plant_living_trees(&mut flagged, &mut Rng(seed), &surface, 320, 3880, (0, 0), None);
            // The gate is about ANCHORS (and their above-ground canopy): the
            // extraLivingTrees horizontal tunnel can run 600 tiles sideways
            // UNDER the surface, so only the trunk/canopy band is asserted.
            assert_eq!(
                wood_above_surface(&flagged, 2050, 2151),
                0,
                "seed {seed}: living wood above the surface inside the flagged 150 band"
            );
            let mut classic_world = grassland(4200, 1200);
            plant_living_trees(&mut classic_world, &mut Rng(seed), &surface, 320, 3880, (0, 0), None);
            assert_eq!(
                wood_in_band(&classic_world, 2000, 2201),
                0,
                "seed {seed}: living wood inside the classic 200 band"
            );
        }
    }

    #[test]
    fn the_extra_living_trees_world_grows_more_living_wood() {
        // Both ladders wired into the pass, with the classic worlds as the
        // control on the same seeds.
        let mut classic_total = 0usize;
        let mut extra_total = 0usize;
        let surface = flat_surface(4200);
        for seed in 1..=8u64 {
            let mut classic = grassland(4200, 1200);
            plant_living_trees(&mut classic, &mut Rng(seed), &surface, 320, 3880, (0, 0), None);
            classic_total += living_wood(&classic);

            let mut extra = grassland(4200, 1200);
            extra.micro_seeds |= crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES;
            plant_living_trees(&mut extra, &mut Rng(seed), &surface, 320, 3880, (0, 0), None);
            extra_total += living_wood(&extra);
        }
        assert!(
            extra_total > classic_total,
            "extraLivingTrees {extra_total} wood tiles vs classic {classic_total}"
        );
    }

    #[test]
    fn the_cloud_family_no_longer_blocks_an_extra_trees_site() {
        // `WorldGen.cs:15658-15679` (1.4.6.2 tree): the anchor site scan's
        // `case 189/196/460/717/718/719` arm stops rejecting when
        // `extraLivingTrees` is on. The scan runs BEFORE `GrowLivingTree`
        // (`:28359-28385`), whose clearance sweep has no cloud exemption; this
        // witness pins both halves. The strip sits 48 columns left of the
        // anchor, inside the site's 50-wide scan window.
        let mut classic = grassland(4200, 1200);
        let mut extra = grassland(4200, 1200);
        extra.micro_seeds |= crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES;
        for l in 150..190 {
            let i = classic.index(1150, l);
            classic.tiles[i].kind = 189;
            classic.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            let j = extra.index(1150, l);
            extra.tiles[j].kind = 189;
            extra.tiles[j].flags |= crate::tile::FLAG_ACTIVE;
        }
        let (x, anchor_y) = (1200, 199);
        // `WorldGen.cs:15658-15679`: the SITE scan exempts the cloud family
        // under `extraLivingTrees`; a classic site is rejected.
        assert!(
            !living_tree_site_ok(&classic, x, anchor_y, false),
            "the classic site must be rejected by the cloud strip"
        );
        assert!(
            living_tree_site_ok(&extra, x, anchor_y, true),
            "the extraLivingTrees site must accept the cloud strip"
        );
        // `WorldGen.cs:28362-28365`: the start row, pinned directly — the
        // lowest active cloud is row 189, so `num8 = FindLowestCloud() + 1` =
        // 190.
        assert_eq!(find_lowest_cloud(&extra, false), 189);
        // The separate `GrowLivingTree` clearance scan (`:28359-28385`) still
        // rejects any active cell — the exemption is site-only and the
        // clearance has no cloud arm. Its start row differs though: the
        // classic scan is `num8 = 5` (`:28361`), so it sees the strip, while
        // `extraLivingTrees` moves it to `num8 = FindLowestCloud() + 1`
        // (`:28362-28365`). The strip's lowest row is 189, so the extra scan
        // starts at 190 and the strip sits below that window — the grow
        // proceeds. (Any active cloud tile would itself BE the lowest cloud
        // and push `num8` past itself, so the extra clearance can never scan
        // a cloud cell; a plain active cell inside the window is what still
        // rejects it, and that is the arm pinned below.)
        assert!(
            !grow_living_tree(&mut classic, &mut Rng(1), x, anchor_y, false, None),
            "the classic grow must still reject the cloud-blocked clearance"
        );
        let mut blocked = extra.clone();
        let b = blocked.index(1205, 192);
        blocked.tiles[b].kind = 0;
        blocked.tiles[b].flags |= crate::tile::FLAG_ACTIVE;
        assert!(
            !grow_living_tree(&mut blocked, &mut Rng(1), x, anchor_y, false, None),
            "the extra clearance still rejects a non-cloud active cell inside num8..j-5"
        );
        assert!(
            grow_living_tree(&mut extra, &mut Rng(1), x, anchor_y, false, None),
            "the extra clearance starts at FindLowestCloud()+1 = 190, below the strip"
        );
    }

    /// A4-1 witness: the trunk-width block must spend the C# ledger — two
    /// `Next(2, 3)` draws BEFORE the taper, then (patch only) the `Next(1, 3)`
    /// pair AFTER it. The pre-fix port drew no base pair and drew the patch
    /// pair twice around the taper, so both the resulting edges and the
    /// post-block stream position diverge here (the reference below is the
    /// literal `WorldGen.cs:28310-28354` classic ledger).
    #[test]
    fn a4_1_the_trunk_edges_consume_the_csharp_width_ledger() {
        let w = World::new("lt".into(), 4200, 1200);
        for seed in [1u64, 7, 42, 5162020] {
            for patch in [false, true] {
                let mut got = Rng(seed);
                let (l, r, hollow, width) = living_tree_trunk_edges(&w, &mut got, 2100, patch);

                // The C# ledger, draw for draw, for a flag-free (classic) world.
                let mut want = Rng(seed);
                let mut wl = 2100 - want.range(2, 3);
                let mut wr = 2100 + want.range(2, 3);
                if want.chance(5) {
                    if want.chance(2) {
                        wl -= 1;
                    } else {
                        wr += 1;
                    }
                }
                let width_pre = wr - wl;
                let mut whollow = width_pre >= 4;
                if patch {
                    wl = 2100 - want.range(1, 3);
                    wr = 2100 + want.range(1, 3);
                    whollow = width_pre >= 4;
                }

                assert_eq!(
                    (l, r, hollow),
                    (wl, wr, whollow),
                    "seed {seed} patch {patch}: the edges"
                );
                assert_eq!(width, width_pre, "seed {seed} patch {patch}: pre-patch width");
                assert_eq!(
                    got, want,
                    "seed {seed} patch {patch}: the width block's stream ledger"
                );
            }
        }
    }

    /// A4 leaf-piles / `GrowLivingTreePassageRoom`: the room consumes the
    /// C# ledger — `Next(2)`, `Next(15,30)`, `Next(5,9)`, `Next(4,6)`, the
    /// two chair gates (`Next(2)` then `Next(4)` on success) and the chest
    /// main `Next(3)`. Wall 244 everywhere keeps the open-sky abort from
    /// firing, so the replay walks the full body.
    #[test]
    fn a4_the_passage_room_spends_the_csharp_ledger() {
        for seed in [1u64, 7, 42, 5162020] {
            let mut w = World::new("room".into(), 120, 300);
            w.world_surface = 1000.0;
            for t in &mut w.tiles {
                t.wall = WALL_LIVING_WOOD;
            }
            let mut got = Rng(seed);
            let mut hell = 0usize;
            grow_living_tree_passage_room(&mut w, &mut got, 30, 60, 100, None, None, &mut hell, &[]);

            let mut want = Rng(seed);
            let mut dir = want.range(0, 2);
            if dir == 0 {
                dir = -1;
            }
            let _ = want.range(15, 30);
            let _ = want.range(5, 9);
            let _ = want.range(4, 6);
            let chairs = want.range(0, 2);
            // The second chair gate is ALWAYS drawn, with `num9` = 4 after a
            // successful first chair and 2 otherwise.
            let _ = want.range(0, if chairs == 0 { 4 } else { 2 });
            let _ = want.range(0, 3);
            assert_eq!(
                got, want,
                "seed {seed}: the room ledger (dir {dir}, chairs {chairs})"
            );
        }
    }

    /// `WorldGen.cs:28295-28305`: the ground whitelist's not-the-bees /
    /// tenth-anniversary arms. A 60 jungle-grass floor is refused on a classic
    /// world (drawing nothing), admitted by `notTheBees`; a non-whitelisted
    /// floor (53 sand) is admitted only by `notTheBees && tenthAnniversary &&
    /// !drunk`, and the tree family 191 stays refused by the inner arm.
    #[test]
    fn ground_whitelist_accepts_not_the_bees_and_tenth_anniversary_arms() {
        let ground = |kind: u16| {
            let mut w = grassland(300, 1200);
            for x in 0..300 {
                let i = w.index(x, 200);
                w.tiles[i].kind = kind;
            }
            w
        };
        let not_bees = crate::seeds::SeedFlags::NOT_THE_BEES;
        let tenth = crate::seeds::SeedFlags::TENTH_ANNIVERSARY;
        let drunk_flag = crate::seeds::SeedFlags::DRUNK;

        // 60 / 59: the notTheBees arm.
        for kind in [60u16, 59] {
            let mut classic = ground(kind);
            let mut rng = Rng(1);
            assert!(
                !grow_living_tree(&mut classic, &mut rng, 150, 199, false, None),
                "classic refuses ground {kind}"
            );
            assert_eq!(
                rng.0,
                Rng(1).0,
                "the classic ground gate on {kind} draws nothing"
            );
            let mut bees = ground(kind);
            bees.seeds |= not_bees;
            assert!(
                grow_living_tree(&mut bees, &mut Rng(1), 150, 199, false, None),
                "notTheBees admits ground {kind}"
            );
        }

        // The inner guard: 53 sand is rejected unless bees + tenth + !drunk.
        let mut bees_only = ground(53);
        bees_only.seeds |= not_bees;
        assert!(!grow_living_tree(&mut bees_only, &mut Rng(1), 150, 199, false, None));
        let mut bees_tenth = ground(53);
        bees_tenth.seeds |= not_bees | tenth;
        assert!(
            grow_living_tree(&mut bees_tenth, &mut Rng(1), 150, 199, false, None),
            "notTheBees + tenthAnniversary admits the 53 sand ground"
        );
        let mut drunk = ground(53);
        drunk.seeds |= not_bees | tenth | drunk_flag;
        assert!(
            !grow_living_tree(&mut drunk, &mut Rng(1), 150, 199, false, None),
            "drunkWorldGen closes the tenth-anniversary arm"
        );

        // 191 living wood is refused by the inner 191/192/383/384 check.
        let mut wood = ground(TILE_LIVING_WOOD);
        wood.seeds |= not_bees | tenth;
        assert!(!grow_living_tree(&mut wood, &mut Rng(1), 150, 199, false, None));
    }

    /// `WorldGen.cs:29203-29215`: the skyblock arm of
    /// `GrowLivingTree_MakePassage` keeps the passage descending (resetting
    /// `num6 = 100; num5 = 100` every row) while above `height - 20`, and
    /// stops past it; the classic arm stops at the Underworld line
    /// (`height - 200 + Next(15, 31)`).
    #[test]
    fn make_passage_keeps_the_skyblock_descent_arm() {
        let build = |skyblock: bool| {
            let mut w = World::new("lt".into(), 80, 400);
            w.world_surface = 140.0;
            for y in 0..400 {
                for x in 0..80 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
                }
            }
            if skyblock {
                w.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
            }
            let mut hell = 0usize;
            make_passage(&mut w, &mut Rng(7), 150, 2, 38, 42, false, None, None, None, &mut hell, &[]);
            w
        };
        let classic = build(false);
        let sky = build(true);
        // Classic stop: 400 - 200 + Next(15, 31) = rows 215..230; row 300 is
        // untouched stone.
        assert!(
            classic.tile(40, 300).unwrap().active(),
            "the classic passage stops at the Underworld line"
        );
        // Skyblock keeps going to height - 19 = 381: row 300 is carved.
        // The passage drifts left/right every six rows (`WorldGen.cs:29311-29353`),
        // so the 3-wide interior at row 300 is not pinned to the entry columns
        // 38..=42; witness the carved wall-244 air cells somewhere on the row.
        let carved = (0..80)
            .filter(|&x| {
                sky.tile(x, 300)
                    .is_some_and(|t| !t.active() && t.wall == WALL_LIVING_WOOD)
            })
            .count();
        assert!(
            carved > 0,
            "the skyblock passage carves row 300 (no inactive wall-244 cell)"
        );
        let classic_carved = (0..80)
            .filter(|&x| {
                classic.tile(x, 300).is_some_and(|t| t.wall == WALL_LIVING_WOOD)
            })
            .count();
        assert_eq!(
            classic_carved, 0,
            "the classic passage never reaches row 300"
        );
    }

    /// c3280 (`WorldGen.cs:15640`): the living-tree anchor's ground-type test
    /// carries both not-the-bees arms — type 60 under `notTheBees` alone, and
    /// ANY type under `notTheBees && tenthAnniversaryWorldGen &&
    /// !drunkWorldGen`. The type-60 arm is the plain `notTheBees` flag (the
    /// C# does not gate it on `!drunkWorldGen`).
    #[test]
    fn anchor_ground_ok_carries_the_not_the_bees_arms() {
        use crate::seeds::SeedFlags;
        let (DRUNK, NOT_THE_BEES, TENTH_ANNIVERSARY) =
            (SeedFlags::DRUNK, SeedFlags::NOT_THE_BEES, SeedFlags::TENTH_ANNIVERSARY);
        let make = |kind: u16, flags: u16| {
            let mut w = World::new("lt".into(), 40, 40);
            let i = w.index(10, 10);
            w.tiles[i].kind = kind;
            w.seeds |= crate::seeds::SeedFlags::from(flags);
            w
        };
        // Classic: only dirt 0.
        assert!(anchor_ground_ok(&make(0, 0), 10, 10));
        assert!(!anchor_ground_ok(&make(60, 0), 10, 10));
        assert!(!anchor_ground_ok(&make(53, 0), 10, 10));
        // notTheBees: dirt 0 and jungle grass 60, nothing else.
        assert!(anchor_ground_ok(&make(0, NOT_THE_BEES), 10, 10));
        assert!(anchor_ground_ok(&make(60, NOT_THE_BEES), 10, 10));
        assert!(!anchor_ground_ok(&make(53, NOT_THE_BEES), 10, 10));
        // notTheBees + tenthAnniversary: any ground type.
        assert!(anchor_ground_ok(
            &make(53, NOT_THE_BEES | TENTH_ANNIVERSARY),
            10,
            10
        ));
        assert!(anchor_ground_ok(
            &make(191, NOT_THE_BEES | TENTH_ANNIVERSARY),
            10,
            10
        ));
        // tenthAnniversary alone: still only dirt 0.
        assert!(!anchor_ground_ok(&make(60, TENTH_ANNIVERSARY), 10, 10));
        assert!(!anchor_ground_ok(&make(53, TENTH_ANNIVERSARY), 10, 10));
        // + drunk: the third arm closes; the plain notTheBees type-60 arm
        // stays (WorldGen.cs:15640 has no `!drunkWorldGen` there).
        assert!(!anchor_ground_ok(
            &make(53, NOT_THE_BEES | TENTH_ANNIVERSARY | DRUNK),
            10,
            10
        ));
        assert!(anchor_ground_ok(
            &make(60, NOT_THE_BEES | TENTH_ANNIVERSARY | DRUNK),
            10,
            10
        ));
        assert!(!anchor_ground_ok(&make(60, DRUNK), 10, 10));
    }

    /// c3283 (`WorldGen.cs:29572-29598`, `:60624-60638`, `:47124-47135`,
    /// `:60564-60568`, `:54136-54173`): the passage-room style-5 chairs land
    /// as the two-cell `Place1x2` column `(x, Y-1)`/`(x, Y)` with `frameY`
    /// 200/218, plus the caller's `frameX += 18` bump for the `dir < 0` first
    /// chair / `dir > 0` second; the Living Loom 304 is the 3×3 `Place3x3`
    /// block over rows `Y-2..=Y` with the `style * 54 + col * 18` / `row * 18`
    /// frame grid.
    #[test]
    fn passage_room_chairs_and_loom_use_place1x2_and_place3x3() {
        let mut chair1_hits = 0;
        let mut chair2_hits = 0;
        for seed in 0..64u64 {
            let mut w = World::new("room".into(), 120, 300);
            w.world_surface = 1000.0;
            for t in &mut w.tiles {
                t.wall = WALL_LIVING_WOOD;
            }
            // A solid floor row just below the room (Y = 100 → Y + 1 = 101).
            for x in 0..120 {
                let i = w.index(x, 101);
                w.tiles[i].kind = TILE_LIVING_WOOD;
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
            let mut hell = 0usize;
            grow_living_tree_passage_room(&mut w, &mut Rng(seed), 30, 60, 100, None, None, &mut hell, &[]);

            // Replay the room's shape/gate ledger to locate the furniture.
            let mut want = Rng(seed);
            let mut dir = want.range(0, 2);
            if dir == 0 {
                dir = -1;
            }
            let center = (30 + 60) / 2;
            let mut left = center;
            if dir < 0 {
                left -= 1;
            }
            if dir > 0 {
                left += 1;
            }
            let half = want.range(15, 30);
            let mut right = left + half;
            if dir < 0 {
                right = left;
                left -= half;
            }
            let extra = want.range(5, 9);
            let _depth = want.range(4, 6);
            if dir < 0 {
                right = left + extra;
                left -= extra;
            } else {
                left = right - extra;
                right += extra;
            }
            let chair1_x = if dir < 0 { left } else { right };
            let loom_x = if dir < 0 { left + 2 } else { right - 2 };
            let chair2_x = if dir < 0 { left + 4 } else { right - 4 };
            let chair1 = want.range(0, 2) == 0;
            let num9 = if chair1 { 4 } else { 2 };
            let chair2 = want.range(0, num9) == 0;
            let _ = want.range(0, 3); // the chest's main-item roll
            if chair1 {
                chair1_hits += 1;
            }
            if chair2 {
                chair2_hits += 1;
            }

            // The Living Loom: 3×3 active 304 cells over Y-2..=Y.
            for row in 0..3 {
                for col in 0..3 {
                    let t = w.tile(loom_x + col - 1, 100 - 2 + row).unwrap();
                    assert!(
                        t.active() && t.kind == 304,
                        "seed {seed}: loom cell ({row},{col}) is {:?}",
                        (t.active(), t.kind)
                    );
                    assert_eq!(t.frame_x, (col * 18) as i16, "seed {seed}: loom frameX");
                    assert_eq!(t.frame_y, (row * 18) as i16, "seed {seed}: loom frameY");
                }
            }
            // The chairs: 2-cell columns, bumped frameX on the flipped side.
            let check_chair = |x: i32, hit: bool, bump: bool, label: &str| {
                for (row_y, frame_y) in [(99i32, 200i16), (100, 218)] {
                    let t = w.tile(x, row_y).unwrap();
                    if hit {
                        assert!(
                            t.active() && t.kind == 15,
                            "seed {seed}: {label} cell at y {row_y} is {:?}",
                            (t.active(), t.kind)
                        );
                        assert_eq!(
                            t.frame_x,
                            if bump { 18 } else { 0 },
                            "seed {seed}: {label} frameX at y {row_y}"
                        );
                        assert_eq!(t.frame_y, frame_y, "seed {seed}: {label} frameY");
                    } else {
                        assert!(
                            !t.active(),
                            "seed {seed}: {label} must stay empty when its gate misses"
                        );
                    }
                }
            };
            check_chair(chair1_x, chair1, dir < 0, "first chair");
            check_chair(chair2_x, chair2, dir > 0, "second chair");
        }
        assert!(chair1_hits > 0 && chair2_hits > 0, "both chair gates fire");
    }

    /// c3279: the anchor retry loop is the C# `while (!flag)` with
    /// `num5 > Main.maxTilesX / 2` raising `flag` at the top
    /// (`WorldGen.cs:15611-15617`) and `flag = GrowLivingTree(num6, j)`
    /// (`:15697`) overwriting it: a GrowLivingTree refusal on the capped
    /// iteration sets `flag` back to false and the loop keeps trying, while
    /// every early filter exit (`continue`) leaves `flag` true and closes it.
    ///
    /// Fixture: width 420 (`half = 210`, exclusion 200 → the spawn plateau
    /// accepts `x <= 10` and rejects `x = 11`), anchor range `[5, 12)`, dirt
    /// ground at row 200, `world_surface = 225`, and one active stone blocker
    /// at (55, 100) — column 55 is outside every candidate's own column walk
    /// but inside every accepted candidate's `x-50..=x+50` clearance scan
    /// (`5 + 50 = 55`), so every accepted `x` reaches `GrowLivingTree` (drawing
    /// the classic trunk-edge ledger) and is refused there; only `x = 11`
    /// exits via the plateau filter. Seed 1: the count rescue yields one
    /// tree, iteration 211 (the capped one) draws `x = 10` → GrowLivingTree
    /// refuses → `flag = false` → iteration 212 draws `x = 11` → plateau
    /// exit. The pass consumes 783 samples; the retired
    /// `for _ in 0..=width/2` loop stopped after 782.
    #[test]
    fn c3279_anchor_retry_continues_past_the_cap_after_a_grow_refusal() {
        let mut w = grassland(420, 400);
        let blocker = w.index(55, 100);
        w.tiles[blocker].kind = 1;
        w.tiles[blocker].flags |= crate::tile::FLAG_ACTIVE;
        let mut got = Rng(1);
        let mut hell = 0usize;
        plant_living_trees_ctx(
            &mut w,
            &mut got,
            &[],
            5,
            12,
            (0, 0),
            None,
            0,
            &[],
            None,
            None,
            &mut hell,
            &[],
        );
        assert_eq!(living_wood(&w), 0, "every candidate is refused");
        let mut want = Rng(1);
        for _ in 0..783 {
            let _ = want.next();
        }
        assert_eq!(
            got, want,
            "iteration 211 refused at GrowLivingTree, 212 exited at x = 11"
        );
        let mut old_cap = Rng(1);
        for _ in 0..782 {
            let _ = old_cap.next();
        }
        assert_ne!(
            got, old_cap,
            "the capped for-loop stops one draw before the C# retry"
        );
    }
}
